use std::{mem::size_of, os::windows::ffi::OsStrExt, ptr::null};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, POINT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub fn init_shell(updated: bool) -> i32 {
    // 单文件覆盖更新及改名下载时保持相同的任务栏分组。只刷新本次替换的 EXE。
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(w!("Xialiu.Lanyu.Desktop")) };
    if updated {
        if let Ok(exe) = std::env::current_exe() {
            let path: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
            unsafe {
                SHChangeNotify(
                    SHCNE_UPDATEITEM as i32,
                    SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
                    path.as_ptr().cast(),
                    null(),
                );
            }
        }
    }
    result
}

pub struct Icons {
    pub small: HICON,
    pub large: HICON,
}

unsafe fn load_icon(size: i32) -> HICON {
    // 可执行文件的图标组是 32512。必须传 EXE 的模块句柄，否则相同编号指向系统默认图标。
    let module = GetModuleHandleW(null());
    let icon = LoadImageW(
        module,
        IDI_APPLICATION,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    );
    if !icon.is_null() {
        return icon;
    }
    let png = include_bytes!("../assets/appicon.png");
    CreateIconFromResourceEx(
        png.as_ptr(),
        png.len() as u32,
        1,
        0x30000,
        size,
        size,
        LR_DEFAULTCOLOR,
    )
}

/// # Safety
/// hwnd 属于当前 UI 线程。返回的两个独立句柄由窗口持有，替换后或窗口销毁时各释放一次。
pub unsafe fn window_icons(hwnd: HWND) -> Icons {
    let dpi = GetDpiForWindow(hwnd);
    let small = load_icon(GetSystemMetricsForDpi(SM_CXSMICON, dpi));
    let large = load_icon(GetSystemMetricsForDpi(SM_CXICON, dpi));
    if small.is_null() || large.is_null() {
        if !small.is_null() {
            DestroyIcon(small);
        }
        if !large.is_null() {
            DestroyIcon(large);
        }
        return Icons {
            small: std::ptr::null_mut(),
            large: std::ptr::null_mut(),
        };
    }
    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
    SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, large as isize);
    Icons { small, large }
}

fn notification(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

/// # Safety
/// icon 是由当前窗口持有的有效 HICON。删除托盘项时传空指针。
pub unsafe fn tray(hwnd: HWND, icon: HICON, message: u32) -> u32 {
    let mut data = notification(hwnd);
    if icon.is_null() {
        Shell_NotifyIconW(NIM_DELETE, &data);
        return 0;
    }
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.hIcon = icon;
    data.uCallbackMessage = message;
    for (slot, ch) in data.szTip.iter_mut().zip("岚屿 · 桌面壁纸".encode_utf16()) {
        *slot = ch;
    }
    if Shell_NotifyIconW(NIM_ADD, &data) == 0 && Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
        return 0;
    }
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    if Shell_NotifyIconW(NIM_SETVERSION, &data) != 0 {
        NOTIFYICON_VERSION_4
    } else {
        1 // 兼容只提供鼠标消息的旧版托盘。
    }
}

pub unsafe fn balloon(hwnd: HWND, title: &str, text: &str) -> bool {
    let mut data = notification(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    for (slot, unit) in data.szInfoTitle[..63].iter_mut().zip(title.encode_utf16()) {
        *slot = unit;
    }
    for (slot, unit) in data.szInfo[..255].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
    Shell_NotifyIconW(NIM_MODIFY, &data) != 0
}

/// # Safety
/// 在拥有 hwnd 的 UI 线程同步弹出菜单，选择命令后即释放菜单。
pub unsafe fn tray_menu(hwnd: HWND, paused: bool) -> i32 {
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 {
        return 0;
    }
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    AppendMenuW(menu, MF_STRING, 1, w!("打开岚屿"));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 6, w!("预览当前壁纸"));
    AppendMenuW(menu, MF_STRING, 5, w!("恢复上一张"));
    AppendMenuW(menu, MF_STRING, 2, w!("立即换一张"));
    AppendMenuW(menu, MF_STRING, 7, w!("切换轮换方案…"));
    AppendMenuW(
        menu,
        if paused { MF_CHECKED } else { MF_STRING },
        3,
        w!("暂停自动换壁纸"),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 4, w!("退出"));
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    command
}

impl Drop for Icons {
    fn drop(&mut self) {
        unsafe {
            if !self.large.is_null() {
                DestroyIcon(self.large);
            }
            if !self.small.is_null() {
                DestroyIcon(self.small);
            }
        }
    }
}
