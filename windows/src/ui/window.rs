use super::*;
pub(super) fn browse(hwnd: HWND, url: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://") || url.starts_with("http://"),
        "来源地址无效"
    );
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            w!("open"),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOW,
        )
    };
    ensure!(result as isize > 32, "打开浏览器失败");
    Ok(())
}
pub(super) fn confirm(hwnd: HWND, text: &str) -> bool {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            w!("岚屿"),
            MB_OKCANCEL | MB_ICONQUESTION,
        ) == IDOK
    }
}
fn path_from(buffer: &[u16]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    std::ffi::OsString::from_wide(
        &buffer[..buffer.iter().position(|u| *u == 0).unwrap_or(buffer.len())],
    )
    .into()
}
pub(super) fn save_path(hwnd: HWND, p: &Photo) -> Option<PathBuf> {
    let mut buffer = wide(format!("{}.jpg", p.id));
    buffer.resize(32768, 0);
    let mut dlg = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: w!("JPEG 图片\0*.jpg\0\0"),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: w!("jpg"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    (unsafe { GetSaveFileNameW(&mut dlg) } != 0).then(|| path_from(&buffer))
}
pub(super) fn folder(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let mut display = [0u16; 260];
        let mut path = [0u16; 260];
        let info = BROWSEINFOW {
            hwndOwner: hwnd,
            pszDisplayName: display.as_mut_ptr(),
            lpszTitle: w!("选择壁纸缓存目录"),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            ..Default::default()
        };
        let pid = SHBrowseForFolderW(&info);
        if pid.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(pid, path.as_mut_ptr());
        CoTaskMemFree(pid.cast());
        (ok != 0).then(|| path_from(&path))
    }
}
pub(super) fn menu(hwnd: HWND, labels: &[String], chosen: Option<usize>) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu();
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        for (i, label) in labels.iter().enumerate() {
            AppendMenuW(
                popup,
                if Some(i) == chosen {
                    MF_CHECKED
                } else {
                    MF_STRING
                },
                i + 1,
                wide(label).as_ptr(),
            );
        }
        let selected = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(popup);
        (selected > 0).then(|| selected as usize - 1)
    }
}
thread_local! {
    static APP:RefCell<Option<Ui>>=const{RefCell::new(None)};
    static SURFACE:RefCell<Surface>=RefCell::new(Surface::default());
}
const THEME: u32 = WM_APP + 20;
const DPI: u32 = WM_APP + 21;
fn redraw(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let painted = APP.with(|slot| {
                let Ok(mut app) = slot.try_borrow_mut() else {
                    return false;
                };
                let Some(ui) = app.as_mut() else { return false };
                let mut hits = std::mem::take(&mut ui.hits);
                SURFACE.with(|surface| {
                    surface
                        .borrow_mut()
                        .paint(hwnd, ui.mouse, ui.palette, &mut hits, |canvas| {
                            ui.render(canvas)
                        })
                });
                ui.hits = hits;
                true
            });
            if painted {
                return 0;
            }
        }
        WM_GETMINMAXINFO => {
            let scale = crate::draw::scale(hwnd);
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize.x = (940.0 * scale) as i32;
            info.ptMinTrackSize.y = (625.0 * scale) as i32;
            return 0;
        }
        WM_DPICHANGED => {
            let b = &*(lp as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                b.left,
                b.top,
                b.right - b.left,
                b.bottom - b.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            post(hwnd, DPI, 0);
            return 0;
        }
        WM_ACTIVATE if wp & 0xffff != 0 => post(hwnd, THEME, 0),
        WM_SETTINGCHANGE | WM_THEMECHANGED => post(hwnd, THEME, 0),
        WM_SIZE => redraw(hwnd),
        WM_CLOSE => {
            post(hwnd, EXIT, 0);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
fn point(lp: isize, scale: f64) -> (i32, i32) {
    (
        (lp as i16 as f64 / scale) as i32,
        ((lp >> 16) as i16 as f64 / scale) as i32,
    )
}

impl Ui {
    fn hit(&self, p: (i32, i32)) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(p))
            .map(|(_, a)| *a)
    }
    fn drag_scroll(&mut self, y: i32) {
        let top = if self.tab == 0 { 130 } else { 82 };
        let mut client = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut client);
        }
        let h = (client.bottom as f64 / crate::draw::scale(self.hwnd)) as i32 - top;
        let thumb = (h * h / (self.max_scroll + h).max(1)).max(25);
        self.offset = ((y - top - thumb / 2) as f64 / (h - thumb).max(1) as f64
            * self.max_scroll as f64)
            .clamp(0.0, self.max_scroll as f64) as i32;
        redraw(self.hwnd);
    }
    fn input(&mut self, msg: &MSG) -> Option<Action> {
        match msg.message {
            WM_LBUTTONDOWN if self.picker.is_none() && self.detail.is_none() => {
                let pos = point(msg.lParam, crate::draw::scale(self.hwnd));
                let mut bounds = RECT::default();
                unsafe {
                    GetClientRect(self.hwnd, &mut bounds);
                }
                if pos.0 >= (bounds.right as f64 / crate::draw::scale(self.hwnd)) as i32 - 14
                    && self.max_scroll > 0
                {
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.drag_scroll(pos.1);
                }
            }
            WM_LBUTTONUP if unsafe { GetCapture() } == self.hwnd => unsafe {
                ReleaseCapture();
            },
            WM_LBUTTONUP => {
                self.mouse = point(msg.lParam, crate::draw::scale(self.hwnd));
                return self.hit(self.mouse);
            }
            WM_MOUSEMOVE => {
                let pos = point(msg.lParam, crate::draw::scale(self.hwnd));
                if unsafe { GetCapture() } == self.hwnd {
                    self.drag_scroll(pos.1);
                    return None;
                }
                let changed = self.hit(pos) != self.hit(self.mouse);
                self.mouse = pos;
                if changed {
                    redraw(self.hwnd);
                }
                if self.hit(pos).is_some() {
                    unsafe {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                }
            }
            WM_MOUSEWHEEL if self.picker.is_none() && self.detail.is_none() => {
                let delta = (msg.wParam >> 16) as i16 as i32;
                self.offset = (self.offset - delta).clamp(0, self.max_scroll);
                redraw(self.hwnd);
            }
            WM_KEYDOWN => {
                let key = msg.wParam as u16;
                if self.picker.is_some() {
                    return (key == VK_ESCAPE).then_some(Cancel);
                }
                if self.detail.is_some() {
                    return match key {
                        VK_ESCAPE => Some(Close),
                        VK_LEFT => Some(Prev),
                        VK_RIGHT => Some(Next),
                        _ => None,
                    };
                }
                if key == VK_R && self.tab == 0 && unsafe { GetKeyState(VK_CONTROL as i32) } < 0 {
                    return Some(Refresh);
                }
                let delta = match key {
                    VK_UP => -96,
                    VK_DOWN => 96,
                    VK_PRIOR => -480,
                    VK_NEXT => 480,
                    VK_HOME => -self.offset,
                    VK_END => self.max_scroll,
                    _ => 0,
                };
                self.offset = (self.offset + delta).clamp(0, self.max_scroll);
                redraw(self.hwnd);
            }
            _ => {}
        }
        None
    }
}

pub fn run() -> Result<()> {
    let Some(_instance) = instance(w!("Local\\Lanyu.Gallery"))? else {
        post(unsafe { FindWindowW(WINDOW, null()) }, SHOW, 0);
        return Ok(());
    };
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let dpi = f64::from(GetDpiForSystem()) / 96.0;
        let s = settings()?;
        let mut bounds = [
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (1200.0 * dpi) as i32,
            (800.0 * dpi) as i32,
        ];
        let mut show = SW_SHOW;
        if let Some(b) = s.window_bounds {
            let pos =
                [b.left, b.top, b.width.max(940.0), b.height.max(625.0)].map(|x| (x * dpi) as i32);
            let rect = RECT {
                left: pos[0],
                top: pos[1],
                right: pos[0].saturating_add(pos[2]),
                bottom: pos[1].saturating_add(pos[3]),
            };
            if !MonitorFromRect(&rect, MONITOR_DEFAULTTONULL).is_null() {
                bounds = pos;
            }
            if b.maximized {
                show = SW_SHOWMAXIMIZED;
            }
        }
        let hwnd = create(
            WINDOW,
            Some(window_proc),
            WS_OVERLAPPEDWINDOW,
            WS_EX_APPWINDOW,
            bounds,
        )?;
        let mut icons = shell::window_icons(hwnd);
        let (tx, rx) = mpsc::channel();
        let ui = Ui::new(
            hwnd,
            icons.large,
            SenderUi {
                hwnd: hwnd as usize,
                tx,
            },
        )?;
        APP.with(|slot| *slot.borrow_mut() = Some(ui));
        ShowWindow(hwnd, show);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == EXIT {
                break;
            }
            if msg.message == SHOW {
                ShowWindow(
                    hwnd,
                    if IsIconic(hwnd) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    },
                );
                SetForegroundWindow(hwnd);
                continue;
            }
            if matches!(
                msg.message,
                WM_MOUSEMOVE
                    | WM_LBUTTONDOWN
                    | WM_LBUTTONUP
                    | WM_MOUSEWHEEL
                    | WM_KEYDOWN
                    | READY
                    | THEME
                    | UPDATED
                    | IPC_ROTATE_STARTED
                    | DPI
                    | WM_TIMER
            ) {
                APP.with(|slot| {
                    let mut borrow = slot.borrow_mut();
                    let ui = borrow.as_mut().unwrap();
                    match msg.message {
                        READY => {
                            while let Ok(event) = rx.try_recv() {
                                ui.event(event);
                            }
                        }
                        THEME => {
                            ui.theme();
                            ui.extract(false);
                        }
                        UPDATED => {
                            if msg.wParam != 0 {
                                ui.rotating = false;
                                ui.notify(if msg.wParam == 1 {
                                    "已更换桌面壁纸"
                                } else {
                                    "未能更换壁纸，请检查筛选条件或网络"
                                });
                            }
                            ui.reload();
                            ui.extract(false);
                        }
                        IPC_ROTATE_STARTED => ui.rotating = true,
                        DPI => {
                            icons = shell::window_icons(hwnd);
                            ui.icon = icons.large;
                            ui.thumbs.clear();
                        }
                        WM_TIMER => {
                            if msg.wParam == 80 {
                                KillTimer(hwnd, 80);
                                ui.toast.clear();
                            }
                        }
                        _ => {
                            if let Some(action) = ui.input(&msg) {
                                if let Err(e) = ui.execute(action) {
                                    log(&format!("界面操作失败：{e:#}"));
                                    ui.notify(e.to_string());
                                }
                            } else {
                                return;
                            }
                        }
                    }
                    redraw(hwnd);
                });
            } else {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut placement) != 0 {
            let b = placement.rcNormalPosition;
            let dpi = crate::draw::scale(hwnd);
            let _ = change(|s| {
                s.window_bounds = Some(Bounds {
                    left: b.left as f64 / dpi,
                    top: b.top as f64 / dpi,
                    width: (b.right - b.left) as f64 / dpi,
                    height: (b.bottom - b.top) as f64 / dpi,
                    maximized: placement.showCmd == SW_SHOWMAXIMIZED as u32,
                })
            });
        }
        DestroyWindow(hwnd);
        APP.with(|slot| slot.borrow_mut().take());
        CoUninitialize();
    }
    Ok(())
}
