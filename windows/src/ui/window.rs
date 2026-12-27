use super::*;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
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
    let raw = p
        .heading
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            p.creator
                .as_deref()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or("岚屿壁纸");
    let stem: String = raw
        .chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .take(56)
        .collect();
    let stem = stem.trim().trim_end_matches('.').trim();
    let filename = if stem.is_empty() {
        "岚屿壁纸.jpg".to_owned()
    } else {
        format!("{stem}.jpg")
    };
    let mut buffer = wide(filename);
    buffer.resize(32768, 0);
    let mut pictures = [0u16; 260];
    let has_pictures = unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_MYPICTURES as i32,
            null_mut(),
            0,
            pictures.as_mut_ptr(),
        ) >= 0
    };
    let mut dlg = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: w!("JPEG 图片\0*.jpg\0\0"),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: w!("jpg"),
        lpstrInitialDir: if has_pictures {
            pictures.as_ptr()
        } else {
            null()
        },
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
            lpszTitle: w!("选择图片目录"),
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
fn menu_palette() -> Palette {
    crate::menu::palette().unwrap_or_else(|| {
        let settings = crate::data::settings().unwrap_or_default();
        Palette::new(crate::system::dark(&settings), [214, 255, 41])
    })
}
pub(crate) fn custom_menu(hwnd: HWND, menu: &crate::menu::Menu) -> Option<usize> {
    crate::menu::open(hwnd, menu, menu_palette())
}
pub(crate) fn menu(hwnd: HWND, labels: &[String], chosen: Option<usize>) -> Option<usize> {
    custom_menu(hwnd, &crate::menu::Menu::from_labels(labels, chosen))
}
thread_local! {
    static CAPTION_HOVER:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
    static CAPTION_PRESS:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
    static CLIP_CORNERS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static APP:RefCell<Option<Ui>>=const{RefCell::new(None)};
    static SURFACE:RefCell<Surface>=RefCell::new(Surface::default());
    static EDIT_BRUSH:RefCell<(u32, HBRUSH)>=const{RefCell::new((0, null_mut()))};
}
fn colorref(rgb: u32) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16
}
const THEME: u32 = WM_APP + 20;
const DPI: u32 = WM_APP + 21;
fn redraw(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
const BUTTONS: [u32; 3] = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
fn caption_rect(width: i32, i: usize) -> Rect {
    Rect(width - 46 * (3 - i as i32), 0, 46, 36)
}
pub(super) fn draw_caption(c: &mut Canvas, maximized: bool) {
    let hover = CAPTION_HOVER.get();
    for (i, &id) in BUTTONS.iter().enumerate() {
        let r = caption_rect(c.w, i);
        let mut fg = c.p.fg;
        if hover == id {
            if id == HTCLOSE {
                c.boxed(r, 0xc42b35, 0);
                fg = 0xffffff;
            } else {
                c.boxed(r, c.p.hover, 0);
            }
        }
        let x = r.0 + 18;
        let y = 13;
        match id {
            HTMINBUTTON => c.boxed(Rect(x, y + 5, 10, 1), fg, 0),
            HTMAXBUTTON => {
                let size = if maximized { 8 } else { 10 };
                let bg = if hover == id { c.p.hover } else { c.p.bg };
                if maximized {
                    c.boxed(Rect(x + 2, y, 9, 9), fg, 2);
                    c.boxed(Rect(x + 3, y + 1, 7, 7), bg, 1);
                }
                let front = Rect(x, y + 10 - size, size + 1, size + 1);
                c.boxed(front, fg, 2);
                c.boxed(front.inset(1), bg, 1);
            }
            _ => {
                c.line(x, y, &[(0, 0), (10, 10)], fg);
                c.line(x, y, &[(10, 0), (0, 10)], fg);
            }
        }
    }
}
fn hover_caption(hwnd: HWND, button: u32) {
    if CAPTION_HOVER.replace(button) != button {
        redraw(hwnd);
    }
}
unsafe fn frame_hit(hwnd: HWND, pt: POINT) -> u32 {
    let mut bounds = RECT::default();
    GetClientRect(hwnd, &mut bounds);
    let dpi = crate::draw::scale(hwnd);
    let width = (bounds.right as f64 / dpi).ceil() as i32;
    let pos = (
        (pt.x as f64 / dpi).floor() as i32,
        (pt.y as f64 / dpi).floor() as i32,
    );
    // 非客户区使用屏幕坐标，先转客户区再换算 DPI，兼容主屏左侧的负坐标显示器。
    if IsZoomed(hwnd) == 0 {
        let border = (6.0 * dpi).round() as i32;
        let left = pt.x < border;
        let right = pt.x >= bounds.right - border;
        if pt.y < border {
            return if left {
                HTTOPLEFT
            } else if right {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
        if pt.y >= bounds.bottom - border {
            return if left {
                HTBOTTOMLEFT
            } else if right {
                HTBOTTOMRIGHT
            } else {
                HTBOTTOM
            };
        }
        if left {
            return HTLEFT;
        }
        if right {
            return HTRIGHT;
        }
    }
    // 返回 HTMAXBUTTON 让 Windows 11 识别贴靠布局，按钮按下和移出仍按自绘区域处理。
    for (i, &id) in BUTTONS.iter().enumerate() {
        if caption_rect(width, i).has(pos) {
            return id;
        }
    }
    if pos.1 >= 40 {
        return HTCLIENT;
    }
    // 详情页返回按钮和标题区重叠，优先让可点击控件收到消息。
    if APP.with(|slot| {
        slot.try_borrow()
            .is_ok_and(|ui| ui.as_ref().is_some_and(|ui| ui.hit(pos).is_some()))
    }) {
        HTCLIENT
    } else {
        HTCAPTION
    }
}
unsafe fn init_corners(hwnd: HWND) {
    let preference = DWMWCP_ROUND;
    let hr = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
        (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
        std::mem::size_of_val(&preference) as u32,
    );
    // 部分兼容层对设置请求返回成功，却没有实现 Win11 的窗口合成能力。
    // 用同一版本提供的可读边框属性检测，原生圆角路径保留系统阴影和抗锯齿。
    let mut thickness = 0u32;
    let fallback = hr < 0
        || DwmGetWindowAttribute(
            hwnd,
            DWMWA_VISIBLE_FRAME_BORDER_THICKNESS as u32,
            (&mut thickness as *mut u32).cast(),
            std::mem::size_of_val(&thickness) as u32,
        ) == E_NOTIMPL;
    CLIP_CORNERS.set(fallback);
    if fallback {
        log("系统未提供原生圆角，按窗口尺寸裁切");
        clip_corners(hwnd);
    }
}

unsafe fn clip_corners(hwnd: HWND) {
    if !CLIP_CORNERS.get() || IsIconic(hwnd) != 0 {
        return;
    }
    if IsZoomed(hwnd) != 0 {
        SetWindowRgn(hwnd, null_mut(), 1);
        return;
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return;
    }
    let diameter = (20.0 * crate::draw::scale(hwnd)).round() as i32;
    let region = CreateRoundRectRgn(
        0,
        0,
        rect.right - rect.left + 1,
        rect.bottom - rect.top + 1,
        diameter,
        diameter,
    );
    // 成功后区域归系统所有，失败才由本进程释放。
    if region.is_null() || SetWindowRgn(hwnd, region, 1) == 0 {
        if !region.is_null() {
            DeleteObject(region);
        }
        CLIP_CORNERS.set(false);
        SetWindowRgn(hwnd, null_mut(), 1);
        log("窗口圆角裁切失败，恢复完整窗口");
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_NCCALCSIZE => {
            // 最大化的窗口外框通常超出工作区。仅裁掉这部分，避免任务栏遮住内容。
            if IsZoomed(hwnd) != 0 {
                let rect = &mut *(lp as *mut RECT);
                let mut monitor = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(
                    MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) != 0
                {
                    let work = monitor.rcWork;
                    rect.left = rect.left.max(work.left);
                    rect.top = rect.top.max(work.top);
                    rect.bottom = rect.bottom.min(work.bottom);
                    rect.right = rect.right.min(work.right);
                }
            }
            return 0;
        }
        WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, wp, -1),
        WM_CTLCOLOREDIT => {
            let palette = APP.with(|slot| {
                slot.try_borrow()
                    .ok()
                    .and_then(|app| app.as_ref().map(|ui| ui.palette))
            });
            let palette = palette.unwrap_or_else(|| Palette::new(true, [214, 255, 41]));
            let background = crate::draw::mix(
                palette.panel,
                palette.bg,
                if palette.dark { 45 } else { 15 },
            );
            unsafe {
                SetTextColor(wp as HDC, colorref(palette.fg));
                SetBkColor(wp as HDC, colorref(background));
                let brush = EDIT_BRUSH.with(|cell| {
                    let mut brush = cell.borrow_mut();
                    if brush.0 != background {
                        if !brush.1.is_null() {
                            DeleteObject(brush.1);
                        }
                        brush.0 = background;
                        brush.1 = CreateSolidBrush(colorref(background));
                    }
                    brush.1
                });
                return brush as isize;
            }
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: lp as i16 as i32,
                y: (lp >> 16) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            return frame_hit(hwnd, pt) as isize;
        }
        WM_NCMOUSEMOVE => {
            let button = wp as u32;
            if BUTTONS.contains(&button) {
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tracking);
                hover_caption(hwnd, button);
            } else {
                hover_caption(hwnd, 0);
            }
        }
        WM_NCMOUSELEAVE => hover_caption(hwnd, 0),
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if BUTTONS.contains(&(wp as u32)) => {
            SetCapture(hwnd);
            CAPTION_PRESS.set(wp as u32);
            return 0;
        }
        WM_CAPTURECHANGED => {
            if CAPTION_PRESS.replace(0) != 0 {
                hover_caption(hwnd, 0);
            }
        }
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
                            ui.render(canvas, IsZoomed(hwnd) != 0);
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
        WM_SIZE => {
            clip_corners(hwnd);
            redraw(hwnd);
        }
        WM_CLOSE => {
            // 只有主窗口自身的关闭请求才结束图库循环。EXIT 仅供托盘使用。
            log("收到图库关闭请求，保存窗口位置");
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
    pub(super) fn refresh_wallpaper(&mut self, changed: bool) {
        // 桌面刷新有时会隐藏窗口。仅恢复现有图库的可见性，保留当前页面、
        // 最大化状态和前台焦点。用户主动最小化或关窗后，后台任务继续静默运行。
        unsafe {
            if changed && IsWindowVisible(self.hwnd) == 0 && IsIconic(self.hwnd) == 0 {
                log("换图后恢复已隐藏的图库窗口");
                ShowWindow(self.hwnd, SW_SHOWNA);
            }
        }
        self.reload();
        self.extract(false);
    }

    fn hit(&self, p: (i32, i32)) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(p))
            .map(|(_, a)| *a)
    }
    fn drag_scroll(&mut self, y: i32) {
        let top = view::content_top(self.tab);
        let mut client = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut client);
        }
        let h = (client.bottom as f64 / crate::draw::scale(self.hwnd)).ceil() as i32 - top;
        let thumb = (h * h / (self.max_scroll + h).max(1)).max(25);
        self.offset = ((y - top - thumb / 2) as f64 / (h - thumb).max(1) as f64
            * self.max_scroll as f64)
            .clamp(0.0, self.max_scroll as f64) as i32;
        redraw(self.hwnd);
    }
    fn input(&mut self, msg: &MSG) -> Option<Action> {
        // 非客户区按下后已捕获鼠标，释放时收到的是客户区消息。拖出按钮再松开应取消点击。
        if self.code.is_some() {
            return match msg.message {
                WM_KEYDOWN if msg.wParam as u16 == VK_ESCAPE => Some(CloseCode),
                WM_LBUTTONUP => self
                    .hit(point(msg.lParam, crate::draw::scale(self.hwnd)))
                    .filter(|a| matches!(a, CloseCode)),
                _ => None,
            };
        }
        if self.prompt.is_some() {
            if msg.message == WM_LBUTTONUP {
                return self
                    .hit(point(msg.lParam, crate::draw::scale(self.hwnd)))
                    .filter(|a| matches!(a, Answer(_)));
            }
            if msg.message == WM_KEYDOWN && msg.wParam as u16 == VK_ESCAPE {
                return Some(Answer(false));
            }
            return None;
        }
        let pressed = CAPTION_PRESS.get();
        if pressed != 0 && matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONUP) {
            let (x, y) = point(msg.lParam, 1.0);
            unsafe {
                let hit = frame_hit(self.hwnd, POINT { x, y });
                hover_caption(self.hwnd, if hit == pressed { hit } else { 0 });
                if msg.message == WM_LBUTTONUP {
                    ReleaseCapture();
                    if hit == pressed {
                        let cmd = match hit {
                            HTMINBUTTON => SC_MINIMIZE,
                            HTCLOSE => SC_CLOSE,
                            _ if IsZoomed(self.hwnd) != 0 => SC_RESTORE,
                            _ => SC_MAXIMIZE,
                        };
                        PostMessageW(self.hwnd, WM_SYSCOMMAND, cmd as usize, 0);
                    }
                }
            }
            return None;
        }
        if let Some(detail) = &mut self.detail {
            if let Some(drag) = &mut detail.drag {
                if unsafe { GetCapture() } != self.hwnd || msg.message == WM_KEYDOWN {
                    if unsafe { GetCapture() } == self.hwnd {
                        unsafe {
                            ReleaseCapture();
                        }
                    }
                    detail.drag = None;
                    redraw(self.hwnd);
                    return None;
                }
                if matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONUP) {
                    let (x, y) = point(msg.lParam, crate::draw::scale(self.hwnd));
                    let cursor = if drag.horizontal { x } else { y };
                    // 按超出显示器边界的像素量换算焦点，拖动只更新预览，释放时才写入配置。
                    let pos = drag.initial as f64
                        + f64::from(drag.start - cursor) * 100.0 / f64::from(drag.overflow);
                    drag.position = pos.round().clamp(0.0, 100.0) as u8;
                    redraw(self.hwnd);
                    if msg.message == WM_LBUTTONUP {
                        unsafe {
                            ReleaseCapture();
                        }
                        return detail.drag.take().map(|v| SaveCrop(v.position));
                    }
                    return None;
                }
            }
        }
        match msg.message {
            WM_LBUTTONDOWN if self.detail.is_some() => {
                let (x, y) = point(msg.lParam, crate::draw::scale(self.hwnd));
                if let Some(DragCrop(horizontal, overflow)) = self.hit((x, y)) {
                    let detail = self.detail.as_mut().unwrap();
                    let key = format!("crop.{}", detail.photo.id);
                    let initial = self
                        .settings
                        .extra
                        .get(&key)
                        .and_then(|pos| pos.as_u64())
                        .unwrap_or(50)
                        .min(100) as u8;
                    detail.drag = Some(CropDrag {
                        horizontal,
                        overflow,
                        start: if horizontal { x } else { y },
                        initial,
                        position: initial,
                    });
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                }
            }
            WM_LBUTTONDOWN if self.picker.is_none() && self.detail.is_none() => {
                let pos = point(msg.lParam, crate::draw::scale(self.hwnd));
                let mut bounds = RECT::default();
                unsafe {
                    GetClientRect(self.hwnd, &mut bounds);
                }
                if pos.1 >= view::content_top(self.tab)
                    && pos.0 >= (bounds.right as f64 / crate::draw::scale(self.hwnd)) as i32 - 14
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
                if self.mouse == (-1, -1) {
                    let mut tracking = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        TrackMouseEvent(&mut tracking);
                    }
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
            WM_MOUSELEAVE => {
                self.mouse = (-1, -1);
                redraw(self.hwnd);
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
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            WS_EX_APPWINDOW,
            bounds,
        )?;
        let mut _icons = shell::window_icons(hwnd);
        // 窗口保留原生缩放、阴影和系统菜单，仅把标题栏区域交给图库绘制。
        let border = DWMWA_COLOR_NONE;
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&border as *const u32).cast(),
            4,
        );
        if hr < 0 {
            log(&format!("系统保留默认外框颜色：{hr:#x}"));
        }
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        init_corners(hwnd);
        let (tx, rx) = mpsc::channel();
        let ui = Ui::new(
            hwnd,
            SenderUi {
                hwnd: hwnd as usize,
                tx,
            },
        )?;
        APP.with(|slot| *slot.borrow_mut() = Some(ui));
        ShowWindow(hwnd, show);
        if std::env::args().nth(2).as_deref() == Some("current") {
            post(hwnd, SHOW_CURRENT, 0);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            // GetMessage 同时取出 COM 辅助窗口和线程消息，避免把同号消息当成图库操作。
            let key = msg.wParam as u16;
            if msg.message == WM_KEYDOWN
                && matches!(key, VK_RETURN | VK_ESCAPE)
                && APP.with(|slot| {
                    slot.borrow().as_ref().is_some_and(|ui| {
                        ui.prompt
                            .as_ref()
                            .is_some_and(|prompt| prompt.edit == msg.hwnd)
                    })
                })
            {
                APP.with(|slot| {
                    let mut app = slot.borrow_mut();
                    let ui = app.as_mut().unwrap();
                    if let Err(e) = ui.answer(key == VK_RETURN) {
                        ui.notify(e.to_string());
                    }
                });
                redraw(hwnd);
                continue;
            }
            if msg.hwnd != hwnd {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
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
                    | WM_MOUSELEAVE
                    | WM_LBUTTONDOWN
                    | WM_LBUTTONUP
                    | WM_MOUSEWHEEL
                    | WM_KEYDOWN
                    | SHOW_CURRENT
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
                        SHOW_CURRENT => {
                            if let Ok(v) = vault::load() {
                                if let Some(photo) =
                                    v.photos(&format!("h:{}:", v.device), true).first()
                                {
                                    ui.open(photo.clone(), None);
                                } else {
                                    ui.notify("还没有换图记录");
                                }
                            }
                        }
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
                            ui.refresh_wallpaper(msg.wParam == 1);
                        }
                        IPC_ROTATE_STARTED => ui.rotating = true,
                        DPI => {
                            clip_corners(hwnd);
                            log(&format!(
                                "图库切换至 {} DPI，重新加载窗口图标与缩略图",
                                GetDpiForWindow(hwnd)
                            ));
                            _icons = shell::window_icons(hwnd);
                            ui.thumbs.clear();
                        }
                        WM_TIMER => {
                            if msg.wParam == 80 {
                                KillTimer(hwnd, 80);
                                ui.toast.clear();
                            } else if msg.wParam == 81 {
                                ui.animation = ui.animation.wrapping_add(1);
                            } else if msg.wParam == 82 {
                                ui.animation = ui.animation.wrapping_add(1);
                                ui.check_detail_timeout();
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
