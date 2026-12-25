use crate::{pictures::Bitmap, system::wide, ui::Action};
use std::{collections::HashMap, mem::size_of, ptr::null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
impl Rect {
    pub fn has(self, p: (i32, i32)) -> bool {
        p.0 >= self.0 && p.1 >= self.1 && p.0 < self.0 + self.2 && p.1 < self.1 + self.3
    }
    pub fn inset(self, n: i32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - 2 * n, self.3 - 2 * n)
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub sidebar: u32,
    pub panel: u32,
    pub hover: u32,
    pub fg: u32,
    pub muted: u32,
    pub line: u32,
    pub accent: u32,
    pub ink: u32,
}
impl Palette {
    pub fn new(dark: bool, rgb: [u8; 3]) -> Self {
        let [r, g, b] = rgb;
        let accent = u32::from_be_bytes([0, r, g, b]);
        let ink = if u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) > 1430 {
            0x101216
        } else {
            0xffffff
        };
        if dark {
            Self {
                bg: 0x101114,
                sidebar: 0x17191d,
                panel: 0x1f2126,
                hover: 0x2f3339,
                fg: 0xf5f6f9,
                muted: 0xb0b4be,
                line: 0x33353c,
                accent,
                ink,
            }
        } else {
            Self {
                bg: 0xf4f5f6,
                sidebar: 0xffffff,
                panel: 0xffffff,
                hover: 0xe7e9ed,
                fg: 0x17191b,
                muted: 0x626970,
                line: 0xdfe1e5,
                accent,
                ink,
            }
        }
    }
}
pub type Hits = Vec<(Rect, Action)>;
fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
pub fn scale(hwnd: HWND) -> f64 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f64 / 96.0 }
}

// 只保留当前窗口的一块双缓冲画布，尺寸改变时释放旧 GDI 对象。
#[derive(Default)]
pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    width: i32,
    height: i32,
    fonts: HashMap<(i32, bool), HFONT>,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                SelectObject(self.dc, self.original);
                DeleteObject(self.bitmap);
                DeleteDC(self.dc);
            }
            for f in self.fonts.values() {
                DeleteObject(*f);
            }
        }
    }
}
impl Surface {
    pub fn paint(
        &mut self,
        hwnd: HWND,
        mouse: (i32, i32),
        palette: Palette,
        hits: &mut Hits,
        paint: impl FnOnce(&mut Canvas),
    ) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            let (width, height) = (rect.right, rect.bottom);
            if width > 0 && height > 0 {
                if (width, height) != (self.width, self.height) {
                    *self = Self::default();
                    self.width = width;
                    self.height = height;
                    self.dc = CreateCompatibleDC(dc);
                    self.bitmap = CreateCompatibleBitmap(dc, width, height);
                    self.original = SelectObject(self.dc, self.bitmap);
                    SetBkMode(self.dc, TRANSPARENT as i32);
                    SelectObject(self.dc, GetStockObject(NULL_PEN));
                    SetStretchBltMode(self.dc, HALFTONE);
                }
                let dpi = scale(hwnd);
                hits.clear();
                let mut c = Canvas {
                    surface: self,
                    dpi,
                    w: (width as f64 / dpi).ceil() as i32,
                    h: (height as f64 / dpi).ceil() as i32,
                    p: palette,
                    mouse,
                    hits,
                };
                c.boxed(Rect(0, 0, c.w, c.h), palette.bg, 0);
                paint(&mut c);
                BitBlt(dc, 0, 0, width, height, self.dc, 0, 0, SRCCOPY);
            }
            EndPaint(hwnd, &ps);
        }
    }
}
pub struct Canvas<'a> {
    surface: &'a mut Surface,
    pub dpi: f64,
    pub w: i32,
    pub h: i32,
    pub p: Palette,
    pub mouse: (i32, i32),
    pub hits: &'a mut Hits,
}
impl Canvas<'_> {
    pub fn px(&self, n: i32) -> i32 {
        (n as f64 * self.dpi).round() as i32
    }
    fn rect(&self, Rect(x, y, w, h): Rect) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }
    pub fn clip(&self, r: Rect) -> i32 {
        unsafe {
            let dc = self.surface.dc;
            let old = SaveDC(dc);
            let d = self.rect(r);
            IntersectClipRect(dc, d.left, d.top, d.right, d.bottom);
            old
        }
    }
    pub fn restore(&self, state: i32) {
        unsafe {
            RestoreDC(self.surface.dc, state);
        }
    }
    pub fn boxed(&self, r: Rect, rgb: u32, radius: i32) {
        if r.2 <= 0 || r.3 <= 0 {
            return;
        }
        let d = self.rect(r);
        unsafe {
            let dc = self.surface.dc;
            let brush = GetStockObject(DC_BRUSH);
            SelectObject(dc, brush);
            SetDCBrushColor(dc, color(rgb));
            if radius == 0 {
                FillRect(dc, &d, brush);
            } else {
                let diameter = self.px(radius * 2);
                RoundRect(dc, d.left, d.top, d.right, d.bottom, diameter, diameter);
            }
        }
    }
    pub fn text(&mut self, r: Rect, text: &str, size: i32, bold: bool, rgb: u32, center: bool) {
        if r.2 <= 0 || text.is_empty() {
            return;
        }
        let mut rect = self.rect(r);
        let font_size = self.px(size);
        unsafe {
            let dc = self.surface.dc;
            let font = self
                .surface
                .fonts
                .entry((font_size, bold))
                .or_insert_with(|| {
                    CreateFontW(
                        -font_size,
                        0,
                        0,
                        0,
                        if bold { 600 } else { 400 },
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        0,
                        0,
                        CLEARTYPE_QUALITY as u32,
                        0,
                        w!("Microsoft YaHei UI"),
                    )
                });
            let old = SelectObject(dc, *font);
            SetTextColor(dc, color(rgb));
            DrawTextW(
                dc,
                wide(text).as_ptr(),
                -1,
                &mut rect,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | DT_END_ELLIPSIS
                    | if center { DT_CENTER } else { DT_LEFT },
            );
            SelectObject(dc, old);
        }
    }
    pub fn button(&mut self, r: Rect, label: &str, active: bool, action: Action) {
        let hover = r.has(self.mouse);
        self.boxed(
            r,
            if active {
                self.p.accent
            } else if hover {
                self.p.hover
            } else {
                self.p.panel
            },
            r.3 / 2,
        );
        if !label.is_empty() {
            self.text(
                r,
                label,
                13,
                true,
                if active { self.p.ink } else { self.p.fg },
                true,
            );
        }
        self.hits.push((r, action));
    }
    pub fn icon(&self, r: Rect, icon: HICON) {
        unsafe {
            DrawIconEx(
                self.surface.dc,
                self.px(r.0),
                self.px(r.1),
                icon,
                self.px(r.2),
                self.px(r.3),
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    pub fn image(&self, r: Rect, b: &Bitmap, fill: bool, radius: i32) {
        let d = self.rect(r);
        let (dw, dh) = (d.right - d.left, d.bottom - d.top);
        let x_scale = dw as f64 / b.width as f64;
        let y_scale = dh as f64 / b.height as f64;
        let factor = if fill {
            x_scale.max(y_scale)
        } else {
            x_scale.min(y_scale)
        };
        let w = (b.width as f64 * factor).round() as i32;
        let h = (b.height as f64 * factor).round() as i32;
        unsafe {
            let dc = self.surface.dc;
            let old = SaveDC(dc);
            if radius > 0 {
                let diameter = self.px(radius * 2);
                let region = CreateRoundRectRgn(
                    d.left,
                    d.top,
                    d.right + 1,
                    d.bottom + 1,
                    diameter,
                    diameter,
                );
                ExtSelectClipRgn(dc, region, RGN_AND);
                DeleteObject(region);
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: b.width,
                    biHeight: -b.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            StretchDIBits(
                dc,
                d.left + (dw - w) / 2,
                d.top + (dh - h) / 2,
                w,
                h,
                0,
                0,
                b.width,
                b.height,
                b.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            RestoreDC(dc, old);
        }
    }
}

// 图标用固定几何路径，避免不同系统的中文字体缺少收藏、设置等符号。
impl Canvas<'_> {
    pub fn line(&self, x: i32, y: i32, points: &[(i32, i32)], rgb: u32) {
        unsafe {
            let dc = self.surface.dc;
            let pen = CreatePen(PS_SOLID, self.px(2), color(rgb));
            let old = SelectObject(dc, pen);
            for (i, (a, b)) in points.iter().enumerate() {
                if i == 0 {
                    MoveToEx(dc, self.px(x + a), self.px(y + b), null_mut());
                } else {
                    LineTo(dc, self.px(x + a), self.px(y + b));
                }
            }
            SelectObject(dc, old);
            DeleteObject(pen);
        }
    }
    pub fn heart(&self, x: i32, y: i32, filled: bool, rgb: u32) {
        let points = [
            (9, 16),
            (6, 13),
            (0, 9),
            (1, 5),
            (2, 0),
            (7, 0),
            (9, 4),
            (11, 0),
            (16, 0),
            (17, 5),
            (18, 9),
            (12, 13),
            (9, 16),
        ]
        .map(|(a, b)| POINT {
            x: self.px(x + a),
            y: self.px(y + b),
        });
        unsafe {
            let dc = self.surface.dc;
            let pen = CreatePen(PS_SOLID, self.px(2), color(rgb));
            let old = SelectObject(dc, pen);
            SetDCBrushColor(dc, color(rgb));
            BeginPath(dc);
            PolyBezier(dc, points.as_ptr(), points.len() as u32);
            EndPath(dc);
            if filled {
                StrokeAndFillPath(dc);
            } else {
                StrokePath(dc);
            }
            SelectObject(dc, old);
            DeleteObject(pen);
        }
    }
    pub fn nav(&self, x: i32, y: i32, index: usize, rgb: u32) {
        match index {
            0 => {
                for i in 0..4 {
                    let cell = Rect(x + i % 2 * 10, y + i / 2 * 10, 8, 8);
                    self.boxed(cell, rgb, 2);
                }
            }
            1 => self.heart(x, y, false, rgb),
            2 => {
                self.line(x, y, &[(9, 1), (9, 12)], rgb);
                self.line(x, y, &[(4, 7), (9, 12), (14, 7)], rgb);
                self.line(x, y, &[(1, 12), (1, 17), (17, 17), (17, 12)], rgb);
            }
            _ => {
                for (dy, dx) in [(5, 6), (14, 12)] {
                    self.line(x, y + dy, &[(0, 0), (18, 0)], rgb);
                    self.boxed(Rect(x + dx - 3, y + dy - 3, 7, 7), rgb, 4);
                }
            }
        }
    }
    pub fn shade(&self, r: Rect, opacity: u8) {
        unsafe {
            let dc = self.surface.dc;
            let black = CreateCompatibleDC(dc);
            let pixel = CreateCompatibleBitmap(dc, 1, 1);
            let old = SelectObject(black, pixel);
            PatBlt(black, 0, 0, 1, 1, BLACKNESS);
            GdiAlphaBlend(
                dc,
                self.px(r.0),
                self.px(r.1),
                self.px(r.2),
                self.px(r.3),
                black,
                0,
                0,
                1,
                1,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: opacity,
                    AlphaFormat: 0,
                },
            );
            SelectObject(black, old);
            DeleteObject(pixel);
            DeleteDC(black);
        }
    }
}
