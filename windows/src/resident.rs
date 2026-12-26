use crate::{data, log, shell, system};
use anyhow::{ensure, Context, Result};
use std::{
    env,
    io::{self, BufRead, BufReader, Write},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{
                SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
                QUNS_RUNNING_D3D_FULL_SCREEN,
            },
            WindowsAndMessaging::*,
        },
    },
};

const TRAY: PCWSTR = w!("Lanyu.Tray");
pub const WINDOW: PCWSTR = w!("Lanyu.Gallery");
const CALLBACK: u32 = WM_APP + 1;
const TRAY_EVENT: u32 = WM_APP + 13;
const OPEN: u32 = WM_APP + 2;
pub const RELOAD: u32 = WM_APP + 3;
pub const CHANGE: u32 = WM_APP + 4;
const DONE: u32 = WM_APP + 5;
pub const EXIT: u32 = WM_APP + 6;
const RESUME: u32 = WM_APP + 7;
pub const SHOW: u32 = WM_APP + 8;
pub const UPDATED: u32 = WM_APP + 9;
const REFRESH_ICONS: u32 = WM_APP + 10;
pub const READY: u32 = WM_APP + 11;
pub const IPC_ROTATE_STARTED: u32 = WM_APP + 12;
pub const SHOW_CURRENT: u32 = WM_APP + 14;

pub fn post(hwnd: HWND, msg: u32, value: usize) {
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, msg, value, 0);
        }
    }
}
pub fn tray_command(msg: u32) {
    post(unsafe { FindWindowW(TRAY, null()) }, msg, 0);
}
fn tell_ui(msg: u32, value: usize) {
    post(unsafe { FindWindowW(WINDOW, null()) }, msg, value);
}

pub struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn instance(name: PCWSTR) -> Result<Option<Instance>> {
    unsafe {
        let h = CreateMutexW(null(), 0, name);
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        ensure!(!h.is_null(), "创建单实例锁失败");
        let handle = Instance(h);
        Ok((!exists).then_some(handle))
    }
}
pub fn wait_exit(pid: u32) {
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, 30_000);
            CloseHandle(h);
        }
    }
}
pub unsafe fn create(
    class: PCWSTR,
    proc: WNDPROC,
    style: u32,
    ex: u32,
    bounds: [i32; 4],
) -> Result<HWND> {
    let module = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: module,
        lpszClassName: class,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    ensure!(RegisterClassW(&wc) != 0, "注册窗口类失败");
    let [x, y, width, height] = bounds;
    let hwnd = CreateWindowExW(
        ex,
        class,
        w!("岚屿"),
        style,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        module,
        null(),
    );
    ensure!(!hwnd.is_null(), "创建窗口失败");
    Ok(hwnd)
}

// Explorer 通过同步广播通知托盘重建，转成队列消息后再和计时器一起处理。
static RECREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_POWERBROADCAST | WM_TIMECHANGE => post(hwnd, RESUME, 0),
        WM_DISPLAYCHANGE | WM_DPICHANGED => post(hwnd, REFRESH_ICONS, 0),
        WM_CLOSE => post(hwnd, EXIT, 0),
        WM_ENDSESSION if wp != 0 => post(hwnd, EXIT, 0),
        id if RECREATED.get() == Some(&id) && id != 0 => post(hwnd, REFRESH_ICONS, 0),
        CALLBACK => {
            PostMessageW(hwnd, TRAY_EVENT, wp, lp);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
fn open_ui() {
    let hwnd = unsafe { FindWindowW(WINDOW, null()) };
    if hwnd.is_null() {
        if let Err(e) = env::current_exe().and_then(|exe| Command::new(exe).arg("--ui").spawn()) {
            log(&format!("打开界面失败：{e}"));
        }
    } else {
        post(hwnd, SHOW, 0);
    }
}

// 常驻端只保留窗口句柄和一次到期时间。定时器未开启或暂停时不设任何周期性唤醒。
struct Scheduler {
    hwnd: HWND,
    running: bool,
    retry: Option<Instant>,
}
impl Scheduler {
    fn schedule(&self) {
        unsafe {
            KillTimer(self.hwnd, 1);
        }
        if self.running {
            return;
        }
        let now = chrono::Utc::now().timestamp();
        let delay = match data::settings() {
            Ok(s) => s.delay(now),
            Err(e) => {
                log(&format!("读取轮换设置失败：{e}"));
                Some(Duration::from_secs(120))
            }
        };
        if let Some(mut delay) = delay {
            if let Some(retry) = self.retry {
                delay = delay.max(retry.saturating_duration_since(Instant::now()));
            }
            let ms = delay.as_millis().clamp(1000, 0x7fff_ffff) as u32;
            if unsafe { SetTimer(self.hwnd, 1, ms, None) } == 0 {
                log("设置轮换定时器失败");
            }
        }
    }
    fn start(&mut self, manual: bool) {
        if self.running {
            tell_ui(IPC_ROTATE_STARTED, 0);
            return;
        }
        unsafe {
            KillTimer(self.hwnd, 1);
        }
        if !manual {
            let due = data::settings()
                .ok()
                .and_then(|s| s.delay(chrono::Utc::now().timestamp()));
            if due != Some(Duration::ZERO) {
                self.schedule();
                return;
            }
        }
        // 下载、原图解码和取色在短任务完成后由系统整体回收。只有任务运行时需要等待线程。
        let mode = if manual { "--now" } else { "--rotate" };
        match env::current_exe().and_then(|exe| Command::new(exe).arg(mode).spawn()) {
            Ok(mut child) => {
                self.running = true;
                tell_ui(IPC_ROTATE_STARTED, 0);
                let hwnd = self.hwnd as usize;
                std::thread::spawn(move || {
                    let ok = child.wait().is_ok_and(|s| s.success());
                    post(hwnd as HWND, DONE, usize::from(ok));
                });
            }
            Err(e) => {
                log(&format!("启动轮换失败：{e}"));
                self.finish(false);
            }
        }
    }
    fn finish(&mut self, ok: bool) {
        self.running = false;
        self.retry = (!ok).then(|| Instant::now() + Duration::from_secs(120));
        tell_ui(UPDATED, if ok { 1 } else { 2 });
        if !ok {
            log("轮换未完成，已设置两分钟退避");
        }
        self.schedule();
    }
}

unsafe fn register_keys(hwnd: HWND, enabled: bool) {
    for (id, key) in [(101, VK_RIGHT), (102, VK_LEFT)] {
        UnregisterHotKey(hwnd, id);
        if enabled
            && RegisterHotKey(hwnd, id, MOD_ALT | MOD_CONTROL | MOD_NOREPEAT, key as u32) == 0
        {
            log("全局快捷键已被占用");
        }
    }
}
unsafe fn sync_timer(hwnd: HWND) {
    KillTimer(hwnd, 3);
    // 默认没有轮询。开启设备遥控后只定时唤起独立短任务，托盘无需常驻网络客户端。
    if crate::cloud::config().is_ok_and(|c| c.receive) {
        SetTimer(hwnd, 3, 30_000, None);
    }
}
struct FolderWatch {
    directory: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    handle: HANDLE,
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE {
            unsafe {
                FindCloseChangeNotification(self.handle);
            }
        }
    }
}

impl FolderWatch {
    unsafe fn open(hwnd: HWND, path: Option<std::path::PathBuf>) -> Option<Self> {
        KillTimer(hwnd, 5);
        KillTimer(hwnd, 4);
        let directory = path?;
        // 映射目录和部分兼容层会接受监听请求却不报告新文件。仅在用户启用监听后核对目录时间。
        SetTimer(hwnd, 5, 15_000, None);
        let modified = directory.metadata().and_then(|m| m.modified()).ok();
        let handle = FindFirstChangeNotificationW(
            system::wide(&directory).as_ptr(),
            0,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE,
        );
        if handle == INVALID_HANDLE_VALUE {
            log("系统目录通知不可用，改为检查目录时间");
        }
        SetTimer(hwnd, 4, 1500, None);
        Some(Self {
            directory,
            modified,
            handle,
        })
    }
}

fn select_plan(hwnd: HWND) -> Result<()> {
    let vault = crate::vault::load()?;
    let plans = vault.rows("p:", true);
    ensure!(!plans.is_empty(), "请先在设置中保存轮换方案");
    let names: Vec<_> = plans.iter().map(|(key, _)| key[2..].to_owned()).collect();
    if let Some(index) = crate::ui::menu(hwnd, &names, None) {
        let mut result = Ok(());
        data::change(|settings| {
            result = crate::vault::apply_plan(settings, &plans[index].1.text);
            if result.is_ok() {
                settings.start_cursor = None;
            }
        })?;
        result?;
        post(hwnd, RELOAD, 0);
        unsafe {
            shell::balloon(hwnd, "已切换轮换方案", &names[index]);
        }
    }
    Ok(())
}

fn previous() {
    if let Err(e) = env::current_exe().and_then(|exe| Command::new(exe).arg("--previous").spawn()) {
        log(&format!("恢复上一张失败：{e}"));
    }
}
pub fn run(background: bool) -> Result<()> {
    let Some(_guard) = instance(w!("Local\\PaperProto.Windows.SingleInstance"))? else {
        if !background {
            for _ in 0..30 {
                let hwnd = unsafe { FindWindowW(TRAY, null()) };
                if !hwnd.is_null() {
                    post(hwnd, OPEN, 0);
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        return Ok(());
    };
    let mut s = data::settings()?;
    if s.auto_start {
        if let Err(e) = system::startup(true) {
            log(&format!("自启路径同步失败：{e}"));
        }
    }
    let login = s.login_change && !s.auto_change_paused;
    let keys = s.hotkeys;
    let folder = s.watch.take();
    drop(s);
    unsafe {
        let hwnd = create(
            TRAY,
            Some(tray_proc),
            WS_OVERLAPPED,
            WS_EX_TOOLWINDOW,
            [0; 4],
        )?;
        let mut icons = shell::window_icons(hwnd);
        let mut version = shell::tray(hwnd, icons.small, CALLBACK);
        let recreated = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = RECREATED.set(recreated);
        if version == 0 {
            log("托盘尚未就绪，等待任务栏重建");
            SetTimer(hwnd, 2, 5000, None);
        }
        let mut scheduler = Scheduler {
            hwnd,
            running: false,
            retry: None,
        };
        scheduler.schedule();
        register_keys(hwnd, keys);
        sync_timer(hwnd);
        if background && login {
            scheduler.start(true);
        }
        if !background {
            open_ui();
        }
        log(if background {
            "托盘轻量启动"
        } else {
            "托盘已启动"
        });
        let mut msg = MSG::default();
        let mut watch = FolderWatch::open(hwnd, folder);
        loop {
            // 复用托盘消息线程等待系统目录通知。空闲时不扫描文件，也不额外常驻解码线程。
            if let Some(active) = watch.as_ref().filter(|w| w.handle != INVALID_HANDLE_VALUE) {
                let status = MsgWaitForMultipleObjectsEx(
                    1,
                    &active.handle,
                    INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
                if status == WAIT_OBJECT_0 {
                    SetTimer(hwnd, 4, 1500, None);
                    if FindNextChangeNotification(active.handle) == 0 {
                        watch = None;
                    }
                    continue;
                }
                if status == WAIT_FAILED {
                    log("系统目录通知失效，轮换时重新检查");
                    watch = None;
                    continue;
                }
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    continue;
                }
                if msg.message == WM_QUIT {
                    break;
                }
            } else if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            // Shell 可能在本线程创建自己的窗口，私有消息编号只在各自窗口内有效。
            if msg.hwnd != hwnd {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            match msg.message {
                WM_HOTKEY if msg.wParam == 101 => scheduler.start(true),
                WM_HOTKEY if msg.wParam == 102 => previous(),
                WM_TIMER if msg.wParam == 1 => {
                    let mut state = 0;
                    if data::settings().is_ok_and(|s| s.pause_fullscreen)
                        && SHQueryUserNotificationState(&mut state) >= 0
                        && matches!(
                            state,
                            QUNS_BUSY | QUNS_PRESENTATION_MODE | QUNS_RUNNING_D3D_FULL_SCREEN
                        )
                    {
                        SetTimer(hwnd, 1, 120_000, None);
                        log("全屏应用使用中，两分钟后重新检查");
                    } else {
                        scheduler.start(false);
                    }
                }
                WM_TIMER if msg.wParam == 2 => {
                    KillTimer(hwnd, 2);
                    version = shell::tray(hwnd, icons.small, CALLBACK);
                    if version == 0 {
                        log("托盘图标暂时不可用");
                    }
                }
                WM_TIMER if msg.wParam == 5 => {
                    if let Some(active) = &watch {
                        let modified = active.directory.metadata().and_then(|m| m.modified()).ok();
                        if modified.is_some() && modified != active.modified {
                            SetTimer(hwnd, 4, 1500, None);
                        }
                    }
                }
                WM_TIMER if msg.wParam == 4 => {
                    KillTimer(hwnd, 4);
                    if let Some(active) = &mut watch {
                        active.modified =
                            active.directory.metadata().and_then(|m| m.modified()).ok();
                    }
                    if let Err(e) =
                        env::current_exe().and_then(|exe| Command::new(exe).arg("--scan").spawn())
                    {
                        log(&format!("启动文件夹检查失败：{e}"));
                    }
                }
                WM_TIMER if msg.wParam == 3 => {
                    // 自建服务长轮询期间复用现有接收进程，网络中断后由下一次定时器重启。
                    if !matches!(instance(w!("Local\\Lanyu.Sync")), Ok(Some(_))) {
                        continue;
                    }
                    if let Ok(exe) = env::current_exe() {
                        if let Err(e) = Command::new(exe).arg("--sync").spawn() {
                            log(&format!("启动同步失败：{e}"));
                        }
                    }
                }
                OPEN => open_ui(),
                RELOAD => {
                    sync_timer(hwnd);
                    if let Ok(s) = data::settings() {
                        register_keys(hwnd, s.hotkeys);
                        if s.watch.as_ref() != watch.as_ref().map(|w| &w.directory) {
                            watch = FolderWatch::open(hwnd, s.watch);
                        }
                    }
                    scheduler.schedule();
                    tell_ui(UPDATED, 0);
                }
                RESUME => scheduler.schedule(),
                CHANGE => scheduler.start(true),
                DONE => {
                    scheduler.finish(msg.wParam == 1);
                    if FindWindowW(WINDOW, null()).is_null() {
                        shell::balloon(
                            hwnd,
                            "岚屿",
                            if msg.wParam == 1 {
                                "已更换桌面壁纸"
                            } else {
                                "暂时没有可用的匹配壁纸"
                            },
                        );
                    }
                }
                CALLBACK | TRAY_EVENT => {
                    let event = msg.lParam as u32 & 0xffff;
                    if matches!(event, WM_LBUTTONDBLCLK | 0x401 | 0x405) {
                        open_ui();
                    }
                    if event
                        == if version == 4 {
                            WM_CONTEXTMENU
                        } else {
                            WM_RBUTTONUP
                        }
                    {
                        let paused = data::settings().is_ok_and(|s| s.auto_change_paused);
                        match shell::tray_menu(hwnd, paused) {
                            1 => open_ui(),
                            2 => scheduler.start(true),
                            3 => {
                                if let Err(e) =
                                    data::change(|s| s.auto_change_paused = !s.auto_change_paused)
                                {
                                    log(&e.to_string());
                                }
                                post(hwnd, RELOAD, 0);
                            }
                            4 => break,
                            5 => previous(),
                            7 => {
                                if let Err(e) = select_plan(hwnd) {
                                    shell::balloon(hwnd, "岚屿", &e.to_string());
                                }
                            }
                            6 => {
                                if FindWindowW(WINDOW, null()).is_null() {
                                    if let Ok(exe) = env::current_exe() {
                                        let _ = Command::new(exe).args(["--ui", "current"]).spawn();
                                    }
                                } else {
                                    open_ui();
                                    tell_ui(SHOW_CURRENT, 0);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                id if id == REFRESH_ICONS || id == recreated => {
                    icons = shell::window_icons(hwnd);
                    version = shell::tray(hwnd, icons.small, CALLBACK);
                }
                EXIT => break,
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        tell_ui(WM_CLOSE, 0);
        KillTimer(hwnd, 1);
        shell::tray(hwnd, null_mut(), CALLBACK);
        DestroyWindow(hwnd);
    }
    Ok(())
}
// 与定时轮换一样，手动换图也在短进程中调用桌面和配色 API。
// 通过匿名管道传递这次选中的照片，避免命令行截断长 URL 或复用过期的缓存记录。
pub fn apply_selected(photo: &data::Photo) -> Result<()> {
    let mut child = Command::new(env::current_exe()?)
        .arg("--apply")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = child.stdin.take().context("无法连接换图任务")?;
    serde_json::to_writer(input, photo)?;
    // 只等本次换图的确认行。等待管道关闭或进程退出还会等到系统配色广播结束。
    let output = child.stdout.take().context("无法读取换图结果")?;
    let mut reply = String::new();
    if BufReader::new(output).read_line(&mut reply)? == 0 {
        anyhow::bail!("换图任务异常退出（{}）", child.wait()?);
    }
    serde_json::from_str::<Result<(), String>>(&reply)?.map_err(anyhow::Error::msg)
}

pub fn start() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("");
    if mode == "--next" {
        if tray_pid() != 0 {
            tray_command(CHANGE);
            return Ok(());
        }
        return system::rotate(false);
    }
    if mode == "--scan" {
        if system::scan_folder()? > 0 {
            tell_ui(UPDATED, 0);
            if crate::cloud::config()?.auto {
                crate::cloud::sync()?;
            }
        }
        return Ok(());
    }
    if mode == "--sync" {
        let Some(_sync) = instance(w!("Local\\Lanyu.Sync"))? else {
            return Ok(());
        };
        if crate::cloud::config()?.receive {
            crate::cloud::poll()?;
            tell_ui(UPDATED, 0);
        }
        return Ok(());
    }
    if mode == "--previous" {
        system::previous()?;
        tray_command(RELOAD);
        return Ok(());
    }
    if mode == "--apply" {
        let photo = serde_json::from_reader(io::stdin().lock())?;
        let applied = system::apply_photo(&photo, None);
        let reply = applied.as_ref().map(|_| ()).map_err(ToString::to_string);
        // 图库可能在下载期间已关闭，回传失败也要继续更新托盘和配色。
        let mut output = io::stdout().lock();
        let _ = writeln!(output, "{}", serde_json::json!(reply));
        let _ = output.flush();
        let wallpaper = applied?;
        // 即便用户已在下载过程中关窗，托盘仍需按手动换图时间重新计时。
        tray_command(RELOAD);
        log(&format!(
            "手动换图完成 {} {}",
            photo.source(),
            photo.resolution()
        ));
        system::sync_applied(wallpaper);
        return Ok(());
    }
    if matches!(mode, "--rotate" | "--now") {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        unsafe {
            SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        }
        return system::rotate(mode == "--rotate");
    }
    let updated = mode == "--after-update";
    if updated {
        for arg in args.iter().skip(2).take(2) {
            if let Ok(pid) = arg.parse() {
                wait_exit(pid);
            }
        }
    }
    shell::init_shell(updated);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if mode == "--ui" {
        return crate::ui::run();
    }
    run(mode == "--startup")
}
pub fn tray_pid() -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(FindWindowW(TRAY, null()), &mut pid);
    }
    pid
}
