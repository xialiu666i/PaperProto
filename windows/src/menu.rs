use crate::draw::{mix, Canvas, Palette, Rect, Surface};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
};

const ITEM_HEIGHT: i32 = 38;
const SEPARATOR_HEIGHT: i32 = 9;
const PADDING: i32 = 6;
const TEXT_SIZE: i32 = 14;
const MIN_WIDTH: i32 = 184;
const MAX_WIDTH: i32 = 460;

#[derive(Clone, Copy, Debug)]
pub enum MenuIcon {
    Open,
    Preview,
    Previous,
    Next,
    Plan,
    Pause,
    Play,
    Exit,
}

#[derive(Clone)]
pub struct MenuItem {
    id: usize,
    label: String,
    checked: bool,
    danger: bool,
    icon: Option<MenuIcon>,
}

impl MenuItem {
    pub fn new(id: usize, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            checked: false,
            danger: false,
            icon: None,
        }
    }

    pub fn checked(mut self) -> Self {
        self.checked = true;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.checked = selected;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn icon(mut self, icon: MenuIcon) -> Self {
        self.icon = Some(icon);
        self
    }
}

#[derive(Clone)]
enum Row {
    Item(MenuItem),
    Separator,
}

#[derive(Clone)]
pub struct Menu {
    rows: Vec<Row>,
}

impl Menu {
    pub fn new() -> Self {
        Self { rows: Vec::new() }
    }

    pub fn from_labels(labels: &[String], chosen: Option<usize>) -> Self {
        let mut menu = Self::new();
        for (index, label) in labels.iter().enumerate() {
            let raw = label.trim_start();
            let checked = raw.starts_with('✓');
            let text = raw.strip_prefix('✓').unwrap_or(raw).trim_start();
            let item = MenuItem::new(index, text);
            menu.rows
                .push(Row::Item(if checked || chosen == Some(index) {
                    item.checked()
                } else {
                    item
                }));
        }
        menu
    }

    pub fn push(&mut self, item: MenuItem) {
        self.rows.push(Row::Item(item));
    }

    pub fn separator(&mut self) {
        self.rows.push(Row::Separator);
    }
}

struct RowLayout {
    top: i32,
    height: i32,
    id: Option<usize>,
}

struct MenuState {
    menu: Menu,
    palette: Palette,
    width: i32,
    text_x: i32,
    height: i32,
    content_height: i32,
    scroll: i32,
    max_scroll: i32,
    hover: Option<usize>,
    rows: Vec<RowLayout>,
}

impl MenuState {
    fn new(menu: Menu, palette: Palette, max_height: i32) -> Self {
        let has_icons = menu
            .rows
            .iter()
            .any(|row| matches!(row, Row::Item(MenuItem { icon: Some(_), .. })));
        let has_checks = menu
            .rows
            .iter()
            .any(|row| matches!(row, Row::Item(MenuItem { checked: true, .. })));
        let widest = menu
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Item(item) => Some(crate::draw::text_width(&item.label, TEXT_SIZE, false)),
                Row::Separator => None,
            })
            .max()
            .unwrap_or(0);
        let trailing = if has_checks { 34 } else { 16 };
        let text_x = if has_icons || has_checks { 42 } else { 18 };
        let width = (text_x + widest + trailing).clamp(MIN_WIDTH, MAX_WIDTH);
        let mut y = PADDING;
        let mut rows = Vec::with_capacity(menu.rows.len());
        for row in &menu.rows {
            let (height, id) = match row {
                Row::Item(item) => (ITEM_HEIGHT, Some(item.id)),
                Row::Separator => (SEPARATOR_HEIGHT, None),
            };
            rows.push(RowLayout { top: y, height, id });
            y += height;
        }
        let content_height = y + PADDING;
        let height = content_height
            .min(max_height)
            .max(ITEM_HEIGHT + PADDING * 2);
        let max_scroll = (content_height - height).max(0);
        Self {
            menu,
            palette,
            width,
            text_x,
            height,
            content_height,
            scroll: 0,
            max_scroll,
            hover: None,
            rows,
        }
    }

    fn row_at(&self, y: i32) -> Option<usize> {
        let y = y + self.scroll;
        self.rows
            .iter()
            .position(|row| row.id.is_some() && y >= row.top && y < row.top + row.height)
    }

    fn move_hover(&mut self, direction: i32) -> bool {
        let count = self.rows.len() as i32;
        if count == 0 {
            return false;
        }
        let start = self
            .hover
            .unwrap_or(if direction > 0 { count as usize } else { 0 });
        let mut index = start as i32;
        for _ in 0..count {
            index = (index + direction).rem_euclid(count);
            if self.rows[index as usize].id.is_some() {
                self.hover = Some(index as usize);
                self.reveal_hover();
                return true;
            }
        }
        false
    }

    fn reveal_hover(&mut self) {
        let Some(row) = self.hover.and_then(|index| self.rows.get(index)) else {
            return;
        };
        if row.top < self.scroll + PADDING {
            self.scroll = (row.top - PADDING).max(0);
        } else if row.top + row.height > self.scroll + self.height - PADDING {
            self.scroll = row.top + row.height - self.height + PADDING;
        }
        self.scroll = self.scroll.clamp(0, self.max_scroll);
    }

    fn selected(&self) -> Option<usize> {
        self.hover
            .and_then(|index| self.rows.get(index))
            .and_then(|row| row.id)
    }

    fn paint(&self, c: &mut Canvas) {
        let p = self.palette;
        c.boxed(Rect(0, 0, c.w, c.h), p.panel, 0);
        c.boxed(Rect(0, 0, c.w, 1), mix(p.panel, p.fg, 10), 0);
        for (index, row) in self.menu.rows.iter().enumerate() {
            let layout = &self.rows[index];
            let y = layout.top - self.scroll;
            if y + layout.height <= 0 || y >= c.h {
                continue;
            }
            match row {
                Row::Separator => {
                    c.boxed(
                        Rect(14, y + SEPARATOR_HEIGHT / 2, self.width - 28, 1),
                        p.line,
                        0,
                    );
                }
                Row::Item(item) => {
                    let hovered = self.hover == Some(index);
                    let danger = if p.dark { 0xff7080 } else { 0xb42332 };
                    if hovered {
                        c.boxed(
                            Rect(6, y + 2, self.width - 12, ITEM_HEIGHT - 4),
                            if item.danger {
                                mix(p.panel, danger, if p.dark { 22 } else { 12 })
                            } else {
                                mix(p.hover, p.active, if p.dark { 10 } else { 6 })
                            },
                            8,
                        );
                    } else if item.checked {
                        c.boxed(Rect(6, y + 2, self.width - 12, ITEM_HEIGHT - 4), p.tint, 8);
                    }
                    let color = if item.danger {
                        danger
                    } else if hovered || item.checked {
                        p.fg
                    } else {
                        mix(p.fg, p.muted, 24)
                    };
                    if item.checked {
                        c.line(18, y + 12, &[(0, 5), (4, 9), (11, 1)], p.active);
                    }
                    if let Some(icon) = item.icon {
                        draw_icon(c, icon, 16, y + 11, color);
                    }
                    let right = if item.checked { 34 } else { 16 };
                    c.text(
                        Rect(
                            self.text_x,
                            y,
                            self.width - self.text_x - right,
                            ITEM_HEIGHT,
                        ),
                        &item.label,
                        TEXT_SIZE,
                        false,
                        color,
                        false,
                    );
                }
            }
        }
        if self.max_scroll > 0 {
            let track = Rect(self.width - 6, 8, 2, self.height - 16);
            c.boxed(track, mix(p.panel, p.line, 55), 1);
            let thumb_height = (track.3 * self.height / self.content_height).max(26);
            let thumb_y = track.1 + (track.3 - thumb_height) * self.scroll / self.max_scroll.max(1);
            c.boxed(
                Rect(track.0, thumb_y, track.2, thumb_height),
                mix(p.panel, p.fg, 38),
                1,
            );
        }
    }
}

fn draw_icon(c: &mut Canvas, icon: MenuIcon, x: i32, y: i32, color: u32) {
    match icon {
        MenuIcon::Open => {
            c.line(x, y, &[(0, 0), (12, 0), (12, 11), (0, 11), (0, 0)], color);
            c.line(x, y, &[(0, 4), (12, 4)], color);
        }
        MenuIcon::Preview => {
            c.line(x, y, &[(0, 0), (13, 0), (13, 11), (0, 11), (0, 0)], color);
            c.line(x, y, &[(2, 8), (5, 5), (8, 8), (10, 6), (12, 8)], color);
            c.boxed(Rect(x + 9, y + 2, 2, 2), color, 1);
        }
        MenuIcon::Previous => {
            c.line(x, y, &[(11, 1), (3, 6), (11, 11)], color);
        }
        MenuIcon::Next => {
            c.line(x, y, &[(2, 1), (10, 6), (2, 11)], color);
        }
        MenuIcon::Plan => {
            for offset in [2, 6, 10] {
                c.boxed(Rect(x, y + offset, 2, 2), color, 1);
                c.line(x, y + offset + 1, &[(5, 0), (13, 0)], color);
            }
        }
        MenuIcon::Pause => {
            c.boxed(Rect(x + 2, y + 1, 3, 10), color, 1);
            c.boxed(Rect(x + 8, y + 1, 3, 10), color, 1);
        }
        MenuIcon::Play => {
            c.line(x, y, &[(3, 1), (11, 6), (3, 11), (3, 1)], color);
        }
        MenuIcon::Exit => {
            c.line(x, y, &[(5, 0), (1, 0), (1, 11), (5, 11)], color);
            c.line(x, y, &[(5, 6), (13, 6)], color);
            c.line(x, y, &[(10, 3), (13, 6), (10, 9)], color);
        }
    }
}

thread_local! {
    static SURFACE: RefCell<Surface> = RefCell::new(Surface::default());
    static STATE: RefCell<Option<MenuState>> = const { RefCell::new(None) };
    static RESULT: Cell<Option<usize>> = const { Cell::new(None) };
    static ACTIVE_PALETTE: Cell<Option<Palette>> = const { Cell::new(None) };
}
static CLASS: OnceLock<bool> = OnceLock::new();

pub fn set_palette(palette: Palette) {
    ACTIVE_PALETTE.set(Some(palette));
}

pub fn palette() -> Option<Palette> {
    ACTIVE_PALETTE.get()
}

fn redraw(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}

fn point(lp: isize, dpi: f64) -> (i32, i32) {
    (
        (lp as i16 as f64 / dpi) as i32,
        ((lp >> 16) as i16 as f64 / dpi) as i32,
    )
}

unsafe extern "system" fn menu_proc(hwnd: HWND, message: u32, wp: usize, lp: isize) -> isize {
    let dpi = crate::draw::scale(hwnd);
    match message {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let painted = STATE.with(|slot| {
                let Ok(state) = slot.try_borrow() else {
                    return false;
                };
                let Some(state) = state.as_ref() else {
                    return false;
                };
                SURFACE.with(|surface| {
                    let mut hits = Vec::new();
                    surface.borrow_mut().paint(
                        hwnd,
                        (-1, -1),
                        state.palette,
                        &mut hits,
                        |canvas| state.paint(canvas),
                    );
                });
                true
            });
            if painted {
                return 0;
            }
        }
        WM_MOUSEMOVE => {
            let cursor = point(lp, dpi);
            let changed = STATE.with(|slot| {
                let Ok(mut state) = slot.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = state.as_mut() else {
                    return false;
                };
                let next = state.row_at(cursor.1);
                let changed = next != state.hover;
                state.hover = next;
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tracking);
                changed
            });
            if changed {
                redraw(hwnd);
            }
            return 0;
        }
        WM_MOUSELEAVE => {
            let changed = STATE.with(|slot| {
                let Ok(mut state) = slot.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = state.as_mut() else {
                    return false;
                };
                let changed = state.hover.is_some();
                state.hover = None;
                changed
            });
            if changed {
                redraw(hwnd);
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let selected = STATE.with(|slot| {
                let Ok(mut state) = slot.try_borrow_mut() else {
                    return None;
                };
                let state = state.as_mut()?;
                let cursor = point(lp, dpi);
                state.hover = state.row_at(cursor.1);
                state.selected()
            });
            if let Some(id) = selected {
                RESULT.set(Some(id));
                DestroyWindow(hwnd);
            }
            return 0;
        }
        WM_MOUSEWHEEL => {
            let delta = (wp >> 16) as i16 as i32;
            let changed = STATE.with(|slot| {
                let Ok(mut state) = slot.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = state.as_mut() else {
                    return false;
                };
                let before = state.scroll;
                state.scroll = (state.scroll - delta * 72 / 120).clamp(0, state.max_scroll);
                state.scroll != before
            });
            if changed {
                redraw(hwnd);
            }
            return 0;
        }
        WM_KEYDOWN => {
            let key = wp as u16;
            let mut choose = false;
            let mut close = false;
            let changed = STATE.with(|slot| {
                let Ok(mut state) = slot.try_borrow_mut() else {
                    return false;
                };
                let Some(state) = state.as_mut() else {
                    return false;
                };
                match key {
                    VK_ESCAPE => {
                        close = true;
                        false
                    }
                    VK_UP => state.move_hover(-1),
                    VK_DOWN => state.move_hover(1),
                    VK_HOME => {
                        state.hover = None;
                        state.scroll = 0;
                        state.move_hover(1)
                    }
                    VK_END => {
                        state.hover = None;
                        state.scroll = state.max_scroll;
                        state.move_hover(-1)
                    }
                    VK_RETURN => {
                        choose = state.selected().is_some();
                        state.selected().is_some()
                    }
                    _ => false,
                }
            });
            if choose {
                let id = STATE.with(|slot| {
                    slot.try_borrow()
                        .ok()
                        .and_then(|state| state.as_ref().and_then(MenuState::selected))
                });
                if let Some(id) = id {
                    RESULT.set(Some(id));
                    DestroyWindow(hwnd);
                }
            } else if close {
                DestroyWindow(hwnd);
            } else if changed {
                redraw(hwnd);
            }
            return 0;
        }
        WM_ACTIVATE if wp & 0xffff == 0 => {
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DPICHANGED | WM_CLOSE => {
            DestroyWindow(hwnd);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, message, wp, lp)
}

pub fn open(owner: HWND, menu: &Menu, palette: Palette) -> Option<usize> {
    if menu.rows.is_empty() {
        return None;
    }
    let registered = *CLASS.get_or_init(|| unsafe {
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(menu_proc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("Lanyu.Menu"),
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    });
    if !registered {
        return None;
    }
    unsafe {
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor) == 0 {
            return None;
        }
        let dpi = GetDpiForWindow(owner).max(96) as f64 / 96.0;
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let display = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(display, &mut monitor) == 0 {
            return None;
        }
        let max_height =
            (((monitor.rcWork.bottom - monitor.rcWork.top) as f64 / dpi).round() as i32 - 16)
                .clamp(120, 640);
        let state = MenuState::new(menu.clone(), palette, max_height);
        let width = (f64::from(state.width) * dpi).round() as i32;
        let height = (f64::from(state.height) * dpi).round() as i32;
        let mut x = cursor.x;
        let mut y = cursor.y;
        if x + width > monitor.rcWork.right {
            x = cursor.x - width;
        }
        if y + height > monitor.rcWork.bottom {
            y = cursor.y - height;
        }
        x = x.clamp(
            monitor.rcWork.left,
            (monitor.rcWork.right - width).max(monitor.rcWork.left),
        );
        y = y.clamp(
            monitor.rcWork.top,
            (monitor.rcWork.bottom - height).max(monitor.rcWork.top),
        );
        let popup = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("Lanyu.Menu"),
            w!("岚屿菜单"),
            WS_POPUP,
            x,
            y,
            width,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if popup.is_null() {
            return None;
        }
        let preference = DWMWCP_ROUND;
        let dark = i32::from(palette.dark);
        let border =
            (palette.line & 0xff) << 16 | (palette.line & 0xff00) | (palette.line >> 16 & 0xff);
        DwmSetWindowAttribute(
            popup,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&preference) as u32,
        );
        DwmSetWindowAttribute(
            popup,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const i32).cast(),
            std::mem::size_of_val(&dark) as u32,
        );
        DwmSetWindowAttribute(
            popup,
            DWMWA_BORDER_COLOR as u32,
            (&border as *const u32).cast(),
            std::mem::size_of_val(&border) as u32,
        );
        RESULT.set(None);
        STATE.with(|slot| *slot.borrow_mut() = Some(state));
        SetForegroundWindow(owner);
        ShowWindow(popup, SW_SHOWNORMAL);
        SetForegroundWindow(popup);
        SetFocus(popup);
        UpdateWindow(popup);
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if message.message == WM_QUIT {
                    PostQuitMessage(message.wParam as i32);
                    STATE.with(|slot| *slot.borrow_mut() = None);
                    return None;
                }
                if message.hwnd == popup {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            if IsWindow(popup) == 0 {
                break;
            }
            WaitMessage();
        }
        STATE.with(|slot| *slot.borrow_mut() = None);
        PostMessageW(owner, WM_NULL, 0, 0);
        RESULT.get()
    }
}
