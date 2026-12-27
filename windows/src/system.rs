use crate::{data::*, gallery, log, pictures};
use anyhow::{bail, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    env,
    ffi::{c_void, OsStr},
    fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, GUID},
    Win32::{System::Com::*, UI::WindowsAndMessaging::*},
};
use winreg::{enums::*, RegKey, RegValue};

const DESKTOP: &str = r"Control Panel\Desktop";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const BACKUP: &str = "system-accent-backup.json";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
fn remove(key: &RegKey, name: &str) -> io::Result<()> {
    match key.delete_value(name) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}
pub fn startup(enabled: bool) -> Result<()> {
    let (key, _) = user().create_subkey(RUN)?;
    if enabled {
        let command = format!("\"{}\" --startup", env::current_exe()?.display());
        if key.get_value::<String, _>("PaperProto").ok() != Some(command.clone()) {
            key.set_value("PaperProto", &command)?;
            log("已登记轻量托盘自启");
        }
    } else {
        remove(&key, "PaperProto")?;
    }
    Ok(())
}
pub fn proxy() -> Option<ureq::Proxy> {
    if ["https_proxy", "HTTPS_PROXY", "ALL_PROXY"]
        .iter()
        .any(|key| env::var_os(key).is_some())
    {
        return None;
    }
    let key = user()
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    let raw = key.get_value::<String, _>("ProxyServer").ok()?;
    let address = raw
        .split(';')
        .find_map(|v| v.strip_prefix("https="))
        .unwrap_or(&raw);
    ureq::Proxy::new(address).ok()
}
pub fn dark(settings: &Settings) -> bool {
    match settings.appearance.as_str() {
        "dark" => true,
        "light" => false,
        _ => {
            user()
                .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
                .unwrap_or(1)
                == 0
        }
    }
}
fn current() -> Option<PathBuf> {
    user()
        .open_subkey(DESKTOP)
        .and_then(|k| k.get_value::<String, _>("Wallpaper"))
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let t = home()
                .parent()?
                .join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
            t.is_file().then_some(t)
        })
}

#[derive(Clone, PartialEq)]
pub struct Wallpaper {
    pub path: PathBuf,
    modified: Option<std::time::SystemTime>,
    change_at: Option<String>,
}

impl Wallpaper {
    fn from_path(path: PathBuf, change_at: Option<String>) -> Self {
        let modified = path.metadata().and_then(|m| m.modified()).ok();
        Self {
            path,
            modified,
            change_at,
        }
    }
}

pub fn current_wallpaper() -> Option<Wallpaper> {
    let path = current()?;
    // 裁剪后的桌面副本会交替复用文件名，路径相同也可能已经换过图。
    Some(Wallpaper::from_path(path, None))
}

const COLORS: [(&str, &str, &str); 7] = [
    (DWM, "AccentColor", "accentColor"),
    (DWM, "ColorizationColor", "colorizationColor"),
    (DWM, "ColorizationAfterglow", "colorizationAfterglow"),
    (DWM, "AutoColorization", "autoColorization"),
    (EXPLORER, "AccentColorMenu", "accentColorMenu"),
    (EXPLORER, "StartColorMenu", "startColorMenu"),
    (DESKTOP, "AutoColorization", "desktopAutoColorization"),
];

fn snapshot() -> Result<Value> {
    let mut state = json!({"hasDesktopSettings":true});
    for (path, name, field) in COLORS {
        let key = user().create_subkey(path)?.0;
        state[field] = match key.get_value::<u32, _>(name) {
            Ok(value) => json!(value),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(e.into()),
        };
    }
    let explorer = user().open_subkey(EXPLORER)?;
    state["accentPalette"] = match explorer.get_raw_value("AccentPalette") {
        Ok(v) => json!(STANDARD.encode(v.bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(e.into()),
    };
    Ok(state)
}
fn write_colors(state: &Value) -> Result<()> {
    let extended = state["hasDesktopSettings"].as_bool() == Some(true);
    for (path, name, field) in COLORS {
        if path == DESKTOP && !extended {
            continue;
        }
        let key = user().open_subkey_with_flags(path, KEY_SET_VALUE)?;
        if let Some(v) = state[field].as_u64() {
            key.set_value(name, &(v as u32))?;
        } else {
            remove(&key, name)?;
        }
    }
    if extended {
        let explorer = user().open_subkey_with_flags(EXPLORER, KEY_SET_VALUE)?;
        if let Some(s) = state["accentPalette"].as_str() {
            explorer.set_raw_value(
                "AccentPalette",
                &RegValue {
                    vtype: REG_BINARY,
                    bytes: STANDARD.decode(s)?,
                },
            )?;
        } else {
            remove(&explorer, "AccentPalette")?;
        }
    }
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            w!("ImmersiveColorSet") as isize,
            SMTO_ABORTIFHUNG,
            500,
            null_mut(),
        );
        if let Some(argb) = state["colorizationColor"].as_u64() {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_DWMCOLORIZATIONCOLORCHANGED,
                argb as usize,
                0,
                SMTO_ABORTIFHUNG,
                500,
                null_mut(),
            );
        }
    }
    Ok(())
}
pub fn sync(source: Option<&Wallpaper>, color: Option<[u8; 3]>) -> Result<()> {
    let _guard = lock("colors.lock")?;
    let current = settings()?;
    let restore = !current.sync_system_accent;
    // 等待上一轮系统广播时用户可能已经换图，拿到锁后再核对取色来源。
    // 本程序刚应用的壁纸用换图时间确认；系统注册表可能稍后才写入新路径。
    let source_valid = source.is_some_and(|source| {
        source
            .change_at
            .as_ref()
            .is_some_and(|change_at| current.last_change_at.as_ref() == Some(change_at))
            || (source.change_at.is_none() && current_wallpaper().as_ref() == Some(source))
    });
    if !restore && !source_valid {
        return Ok(());
    }
    let exists = home().join(BACKUP).exists();
    if (restore && !exists) || (!restore && color.is_none()) {
        return Ok(());
    }
    let before = snapshot()?;
    let mut original = if exists {
        read(BACKUP)?
    } else {
        before.clone()
    };
    ensure!(original.get("accentColor").is_some(), "配色备份不完整");
    let mut next = original.clone();
    if !restore {
        // 沿用旧版首次同步时保存的原值，升级备份时只补录从未写过的桌面项。
        if !exists || original["hasDesktopSettings"] != true {
            original["desktopAutoColorization"] = before["desktopAutoColorization"].clone();
            original["accentPalette"] = before["accentPalette"].clone();
            original["hasDesktopSettings"] = json!(true);
            write(BACKUP, &original)?;
        }
        next = before.clone();
        let [r, g, b] = color.unwrap();
        for key in ["accentColor", "accentColorMenu", "startColorMenu"] {
            next[key] = json!(u32::from_le_bytes([r, g, b, 255]));
        }
        for key in ["colorizationColor", "colorizationAfterglow"] {
            next[key] = json!(u32::from_be_bytes([196, r, g, b]));
        }
        next["desktopAutoColorization"] = json!(0);
        let mut palette = before["accentPalette"]
            .as_str()
            .and_then(|v| STANDARD.decode(v).ok())
            .unwrap_or_default();
        palette.resize(32, 0);
        for i in 0usize..7 {
            let mix = i.abs_diff(3) as f64 * 0.2;
            for (j, c) in [r, g, b].iter().enumerate() {
                palette[4 * i + j] =
                    (*c as f64 * (1.0 - mix) + if i < 3 { 255.0 * mix } else { 0.0 }).round() as u8;
            }
        }
        next["accentPalette"] = json!(STANDARD.encode(palette));
        // 图库收到桌面变化时也会取色。换图任务已经同步过相同颜色时，避免再次广播。
        if next == before {
            return Ok(());
        }
    }
    if let Err(e) = write_colors(&next) {
        if let Err(err) = write_colors(&before) {
            log(&format!("配色回滚失败：{err}"));
        }
        return Err(e);
    }
    if restore {
        fs::remove_file(home().join(BACKUP))?;
    }
    Ok(())
}

// IDesktopWallpaper 的前八个方法按 Windows SDK 的 vtable 顺序声明。
#[repr(C)]
struct DesktopMethods {
    query: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    set: unsafe extern "system" fn(*mut c_void, *const u16, *const u16) -> i32,
    get: *const c_void,
    monitor: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u16) -> i32,
    count: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
    rect: unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        *mut windows_sys::Win32::Foundation::RECT,
    ) -> i32,
}
fn desktop_api<T>(call: impl FnOnce(&DesktopMethods, *mut c_void) -> Result<T>) -> Result<T> {
    let cls = windows_sys::Win32::UI::Shell::DesktopWallpaper;
    let iid = GUID::from_u128(0xb92b56a9_8b55_4e14_9a89_0199bbb6f93b);
    unsafe {
        let hr = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let mut object = null_mut();
        let status = CoCreateInstance(&cls, null_mut(), CLSCTX_ALL, &iid, &mut object);
        let result = if status >= 0 && !object.is_null() {
            let methods = &**(object as *const *const DesktopMethods);
            let result = call(methods, object);
            (methods.release)(object);
            result
        } else {
            Err(anyhow::anyhow!("系统未提供独立显示器设置"))
        };
        if hr >= 0 {
            CoUninitialize();
        }
        result
    }
}
pub fn displays() -> Result<Vec<(String, u32, u32)>> {
    desktop_api(|api, object| unsafe {
        let mut count = 0;
        ensure!((api.count)(object, &mut count) >= 0, "读取显示器失败");
        let mut list = vec![];
        for i in 0..count {
            let mut id = null_mut();
            if (api.monitor)(object, i, &mut id) < 0 || id.is_null() {
                continue;
            }
            let mut rect = windows_sys::Win32::Foundation::RECT::default();
            // S_FALSE 指已断开的显示器，不能沿用上次连接时的序号。
            if (api.rect)(object, id, &mut rect) == 0
                && rect.right > rect.left
                && rect.bottom > rect.top
            {
                let mut len = 0;
                while *id.add(len) != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(id, len));
                list.push((
                    name,
                    (rect.right - rect.left) as u32,
                    (rect.bottom - rect.top) as u32,
                ));
            }
            CoTaskMemFree(id.cast());
        }
        ensure!(!list.is_empty(), "找不到已连接的显示器");
        Ok(list)
    })
}
fn set_monitor(id: Option<&str>, path: &Path) -> Result<()> {
    let target = id.map(wide);
    desktop_api(|api, object| {
        ensure!(
            unsafe {
                (api.set)(
                    object,
                    target.as_ref().map_or(null(), |v| v.as_ptr()),
                    wide(path).as_ptr(),
                )
            } >= 0,
            "独立设置显示器失败"
        );
        Ok(())
    })
}
pub fn monitor_photo(photo: &Photo, monitor: &str) -> Result<()> {
    let path = pictures::original(photo)?;
    let _guard = lock("cache.lock")?;
    set_monitor(Some(monitor), &path)?;
    log("已单独设置选定显示器");
    Ok(())
}

const MENU: &str = r"Software\Classes\DesktopBackground\Shell\LanyuNext";
pub fn context_enabled() -> bool {
    user().open_subkey(MENU).is_ok()
}
pub fn context(enabled: bool) -> Result<()> {
    if enabled {
        let (item, _) = user().create_subkey(MENU)?;
        item.set_value("", &"岚屿 · 下一张壁纸")?;
        let (cmd, _) = item.create_subkey("command")?;
        cmd.set_value("", &format!("\"{}\" --next", env::current_exe()?.display()))?;
    } else if context_enabled() {
        user().delete_subkey_all(MENU)?;
    }
    log("已更新桌面右键菜单");
    Ok(())
}
fn apply(path: &Path, multi: bool) -> Result<()> {
    ensure!(path.is_file(), "壁纸文件已移走");
    let desktop = user().open_subkey_with_flags(DESKTOP, KEY_SET_VALUE)?;
    desktop.set_value("WallpaperStyle", &"10")?;
    desktop.set_value("TileWallpaper", &"0")?;
    let wide = wide(path);
    for _ in 0..2 {
        let ok = unsafe {
            (multi && set_monitor(None, path).is_ok())
                || SystemParametersInfoW(
                    SPI_SETDESKWALLPAPER,
                    0,
                    wide.as_ptr() as *mut _,
                    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                ) != 0
        };
        if ok {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    bail!("Windows 未能应用壁纸")
}
pub fn retarget(old: &Path, new: &Path) -> Result<()> {
    if let Some(path) = current() {
        if let Ok(relative) = path.strip_prefix(old) {
            apply(
                &new.join(relative),
                settings()?.auto_change.multi_monitor_single,
            )?;
        }
    }
    Ok(())
}
pub fn set_photo(photo: &Photo, expected: Option<(&Settings, bool)>) -> Result<()> {
    let wallpaper = apply_photo(photo, expected)?;
    sync_applied(wallpaper);
    Ok(())
}

pub fn apply_photo(
    photo: &Photo,
    expected: Option<(&Settings, bool)>,
) -> Result<Option<Wallpaper>> {
    let file = pictures::original(photo)?;
    let _guard = lock("cache.lock")?;
    let s = settings()?;
    if let Some((old, automatic)) = expected {
        // 下载期间用户可能暂停或手动换图，丢弃过期结果，避免延迟覆盖。
        ensure!(
            crate::resident::tray_pid() != 0
                || (!automatic && env::args().nth(1).as_deref() == Some("--next")),
            "托盘已退出，放弃本次轮换"
        );
        ensure!(
            old.rotation_filter() == s.rotation_filter()
                && old.random_source == s.random_source
                && old.auto_change == s.auto_change
                && old.last_change_at == s.last_change_at
                && (!automatic || (s.auto_change.enabled && !s.auto_change_paused)),
            "轮换条件已变更"
        );
    }
    let prepared = prepare_desktop(photo, &file, &s)?;
    apply(&prepared, s.auto_change.multi_monitor_single)?;
    let saved = change(|v| v.record_change(&photo.id))?;
    if let Err(e) = crate::vault::edit(|v| v.record(photo)) {
        log(&format!("记录壁纸历史失败：{e}"));
    }
    Ok(if saved.sync_system_accent {
        Some(Wallpaper::from_path(prepared, saved.last_change_at))
    } else {
        None
    })
}

// 配色可能等待多个窗口处理广播，不能在此期间持有缓存锁。
pub fn sync_applied(wallpaper: Option<Wallpaper>) {
    if let Some(source) = wallpaper {
        if let Err(e) = pictures::color(&source.path).and_then(|c| sync(Some(&source), Some(c))) {
            log(&format!("同步配色失败：{e}"));
        }
    }
}

// 生成单独的桌面副本，保留原图；交替使用两个文件，避免覆盖正在显示的文件。
fn prepare_desktop(photo: &Photo, file: &Path, s: &Settings) -> Result<PathBuf> {
    let focus = s
        .extra
        .get(&format!("crop.{}", photo.id))
        .and_then(Value::as_u64)
        .unwrap_or(50)
        .min(100);
    // 导入文件以内容 ID 命名。PNG / WebP 可能也用 .jpg 后缀，按文件头解码并生成桌面副本。
    let reader = image::ImageReader::open(file)?.with_guessed_format()?;
    let jpeg = reader.format() == Some(image::ImageFormat::Jpeg);
    if jpeg && focus == 50 && !s.blur && s.dim == 0 {
        return Ok(file.into());
    }
    let (sw, sh) = display_size();
    let (w, h) = reader.into_dimensions()?;
    ensure!(
        u64::from(w) * u64::from(h) <= 60_000_000,
        "处理的图片尺寸过大"
    );
    let cw = (u64::from(h) * u64::from(sw) / u64::from(sh)).clamp(1, w as u64) as u32;
    let ch = (u64::from(w) * u64::from(sh) / u64::from(sw)).clamp(1, h as u64) as u32;
    let offset = |gap: u32| (u64::from(gap) * focus / 100) as u32;
    let image = image::ImageReader::open(file)?
        .with_guessed_format()?
        .decode()?;
    let mut image = if focus == 50 && !s.blur && s.dim == 0 {
        image
    } else {
        image.crop_imm(offset(w - cw), offset(h - ch), cw, ch)
    };
    if s.dim > 0 {
        image = image.brighten(-i32::from(s.dim) * 255 / 100);
    }
    if s.blur {
        image = image.blur(10.);
    }
    let mut dest = home().join("desktop-a.jpg");
    if current().as_ref() == Some(&dest) {
        dest = home().join("desktop-b.jpg");
    }
    image.into_rgb8().save(&dest)?;
    Ok(dest)
}

// 文件系统通知可能在复制进行中连续到达。按大小和修改时间跳过未变化的文件，
// 只记录已成功导入的版本，下次通知或轮换时仍可重试未写完的图片。
pub fn scan_folder() -> Result<usize> {
    use std::{collections::BTreeMap, time::SystemTime};
    let _guard = lock("scan.lock")?;
    let Some(dir) = settings()?.watch.filter(|path| path.is_dir()) else {
        return Ok(0);
    };
    let index = "watch-index.json";
    let old: BTreeMap<PathBuf, (u64, SystemTime, String)> = read(index).unwrap_or_default();
    let mut next = BTreeMap::new();
    let mut photos = Vec::new();
    for entry in fs::read_dir(&dir)?.flatten() {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(time) = meta.modified() else { continue };
        if !meta.is_file() {
            continue;
        }
        if let Some(row) = old.get(&path) {
            if row.0 == meta.len()
                && row.1 == time
                && home()
                    .join("imports")
                    .join(format!("{}.jpg", row.2))
                    .is_file()
            {
                next.insert(path, row.clone());
                continue;
            }
        }
        if let Ok(p) = crate::vault::import(&path) {
            next.insert(path, (meta.len(), time, p.id.clone()));
            photos.push(p);
        }
    }
    if settings()?.watch.as_ref() != Some(&dir) {
        return Ok(0);
    }
    let mut added = 0;
    if !photos.is_empty() {
        crate::vault::edit(|v| {
            for photo in &photos {
                let key = format!("f:{}", photo.id);
                // 用户移除的图片不能因为文件仍在目录中又自动加入收藏。
                if !v.doc.records.contains_key(&key) {
                    v.mark(key, true, Some(photo), "");
                    added += 1;
                }
            }
        })?;
    }
    if next != old {
        write(index, &next)?;
    }
    if added > 0 {
        log(&format!("监听文件夹导入 {added} 张新壁纸"));
    }
    Ok(added)
}

pub fn previous() -> Result<()> {
    let state = crate::vault::load()?;
    let history = state.photos(&format!("h:{}:", state.device), true);
    let item = history
        .get(1)
        .ok_or_else(|| anyhow::anyhow!("还没有上一张壁纸"))?;
    set_photo(item, None)
}

pub fn rotate(automatic: bool) -> Result<()> {
    if crate::cloud::config().is_ok_and(|cfg| cfg.auto) {
        if let Err(e) = crate::cloud::sync() {
            log(&format!("轮换前同步失败，使用本机库：{e}"));
        }
    }
    rotate_local(automatic)
}

// 接收“下一张”时已经持有同步锁，直接使用刚合并的库，避免再次同步造成递归等待。
pub fn rotate_local(automatic: bool) -> Result<()> {
    let _single = lock("rotation.lock")?;
    let s = settings()?;
    if automatic && s.delay(chrono::Utc::now().timestamp()) != Some(std::time::Duration::ZERO) {
        return Ok(());
    }
    let screen = unsafe {
        GetSystemMetrics(SM_CXSCREEN) as f64 / GetSystemMetrics(SM_CYSCREEN).max(1) as f64
    };
    if s.watch.is_some() {
        if let Err(e) = scan_folder() {
            log(&format!("检查本地文件夹失败：{e}"));
        }
    }
    if !s.auto_change.multi_monitor_single && !s.monitors.is_empty() {
        let library = crate::vault::load()?;
        let filter = s.rotation_filter();
        let mut used = Vec::new();
        for (id, w, h) in displays()? {
            let Some(group) = s.monitors.get(&id) else {
                continue;
            };
            let mut candidates = library.photos(&format!("m:{group}:"), true);
            candidates.retain(|p| {
                library.active(&format!("f:{}", p.id))
                    && !library.blocked(p)
                    && p.fits(&filter, w, h)
                    && (!filter.high_resolution || p.longest() >= 3840)
            });
            fastrand::shuffle(&mut candidates);
            candidates.sort_by_key(|p| {
                (
                    s.history.contains(&p.id),
                    used.contains(&p.id),
                    std::cmp::Reverse((p.retention(w, h) * 100.) as u32),
                )
            });
            if let Some(p) = candidates.first() {
                let current = settings()?;
                ensure!(
                    current.monitors == s.monitors
                        && current.last_change_at == s.last_change_at
                        && (!automatic
                            || current.auto_change.enabled && !current.auto_change_paused),
                    "轮换条件已变更"
                );
                if let Err(e) = monitor_photo(p, &id) {
                    log(&format!("独立轮换失败：{e}"));
                    continue;
                }
                used.push(p.id.clone());
                crate::vault::edit(|v| v.record(p))?;
            }
        }
        ensure!(!used.is_empty(), "已连接显示器没有可轮换的图片");
        change(|cfg| {
            for id in used {
                cfg.record_change(&id)
            }
        })?;
        return Ok(());
    }
    let queued: Option<(Settings, Photo)> = read("upcoming.json").unwrap_or_default();
    let valid = |old: &Settings| {
        old.rotation_filter() == s.rotation_filter()
            && old.random_source == s.random_source
            && old.auto_change == s.auto_change
            && old.smart == s.smart
            && old.avoid_days == s.avoid_days
            && old.last_change_at == s.last_change_at
    };
    let library = crate::vault::load()?;
    let incoming = library
        .rows(&format!("q:{}:", library.device), true)
        .into_iter()
        .rev()
        .find_map(|(k, r)| {
            r.photo
                .as_ref()
                .filter(|p| {
                    crate::vault::available(p)
                        && !library.blocked(p)
                        && p.matches(&s.rotation_filter(), &s.auto_change.orientation, screen)
                })
                .map(|p| (k, p))
        });
    let photo = match queued {
        _ if incoming.is_some() => incoming.unwrap().1.clone(),
        Some((old, p))
            if s.prefetch
                && valid(&old)
                && !library.blocked(&p)
                && (s.random_source != "favorites"
                    || library.pool().iter().any(|item| item.id == p.id))
                && p.matches(&s.rotation_filter(), &s.auto_change.orientation, screen)
                && p.file(&s.root(), false).is_file() =>
        {
            p
        }
        _ => gallery::pick(&s, true, screen)?,
    };
    set_photo(&photo, Some((&s, automatic)))?;
    if let Some((key, _)) = incoming {
        crate::vault::edit(|v| v.mark(key.to_string(), false, None, "done"))?;
    }
    if s.prefetch && s.auto_change.enabled {
        let next_settings = settings()?;
        if let Ok(next) = gallery::pick(&next_settings, true, screen) {
            if pictures::original(&next).is_ok() {
                write("upcoming.json", &(next_settings, next))?;
            }
        }
    }
    log(&format!(
        "轮换完成 {} {}",
        photo.source(),
        photo.resolution()
    ));
    Ok(())
}
