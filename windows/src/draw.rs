mod labels;

use crate::{pictures::Bitmap, ui::Action};
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path,
    PathBuilder, Pattern, Pixmap, PixmapPaint, PixmapRef, Point, SpreadMode, Stroke, Transform,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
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
    pub dark: bool,
    pub bg: u32,
    pub sidebar: u32,
    pub panel: u32,
    pub hover: u32,
    pub fg: u32,
    pub muted: u32,
    pub line: u32,
    pub accent: u32,
    pub tint: u32,
    pub active: u32,
    pub ink: u32,
}

pub fn mix(base: u32, tint: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        let a = (base >> shift) & 255;
        let b = (tint >> shift) & 255;
        ((a * (100 - percent) + b * percent) / 100) << shift
    };
    channel(16) | channel(8) | channel(0)
}

impl Palette {
    pub fn new(dark: bool, rgb: [u8; 3]) -> Self {
        let [r, g, b] = rgb;
        let accent = u32::from_be_bytes([0, r, g, b]);
        let (bg, panel, hover, fg, muted, line) = if dark {
            (0x141518, 0x1e2024, 0x2d3036, 0xf4f5f7, 0xaaadb6, 0x323439)
        } else {
            (0xf7f8fa, 0xffffff, 0xebedf0, 0x191b21, 0x626975, 0xe1e4ea)
        };
        // 原始色用于色样和系统同步，交互色单独提亮或压暗，避免贴近底色。
        let brightness = u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b);
        let active = if dark && brightness < 1700 {
            mix(accent, 0xffffff, 16 + (1700 - brightness) / 35)
        } else if !dark && brightness > 2100 {
            mix(accent, 0x333333, 10)
        } else {
            accent
        };
        let ink = if brightness >= 1430 || dark {
            0x101115
        } else {
            0xffffff
        };
        Self {
            dark,
            bg,
            panel,
            hover,
            fg,
            muted,
            line,
            accent,
            active,
            ink,
            sidebar: mix(if dark { 0x191a1e } else { 0xeff1f4 }, accent, 3),
            tint: mix(panel, active, if dark { 15 } else { 19 }),
        }
    }
}

pub type Hits = Vec<(Rect, Action)>;
pub fn scale(hwnd: HWND) -> f64 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f64 / 96.0 }
}

pub fn text_width(text: &str, size: i32, bold: bool) -> i32 {
    let mut labels = labels::Labels::default();
    labels
        .get(text, size, bold, 4096, 0xffffff)
        .map(|map| map.width() as i32)
        .unwrap_or_else(|| text.chars().count() as i32 * size)
}

fn info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}

// 所有画笔和图像统一使用 Windows DIB 的 BGRA 字节顺序，提交帧时无需全屏换色。
fn color(rgb: u32, alpha: u8) -> Color {
    let [b, g, r, _] = rgb.to_le_bytes();
    Color::from_rgba8(b, g, r, alpha)
}

#[derive(Default)]
pub struct Surface {
    frame: Option<Pixmap>,
    labels: labels::Labels,
    logo: Option<Pixmap>,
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
                if self
                    .frame
                    .as_ref()
                    .is_none_or(|p| (p.width(), p.height()) != (width as u32, height as u32))
                {
                    self.frame = Pixmap::new(width as u32, height as u32);
                }
                if let Some(frame) = &mut self.frame {
                    let dpi = scale(hwnd);
                    hits.clear();
                    frame.fill(color(palette.bg, 255));
                    let mut c = Canvas {
                        frame,
                        labels: &mut self.labels,
                        logo: &mut self.logo,
                        dpi,
                        w: (width as f64 / dpi).ceil() as i32,
                        h: (height as f64 / dpi).ceil() as i32,
                        p: palette,
                        mouse,
                        hits,
                    };
                    paint(&mut c);
                    SetDIBitsToDevice(
                        dc,
                        0,
                        0,
                        width as u32,
                        height as u32,
                        0,
                        0,
                        0,
                        height as u32,
                        frame.data().as_ptr().cast(),
                        &info(width, height),
                        DIB_RGB_COLORS,
                    );
                }
            }
            EndPaint(hwnd, &ps);
        }
    }
}
pub struct Canvas<'a> {
    frame: &'a mut Pixmap,
    labels: &'a mut labels::Labels,
    logo: &'a mut Option<Pixmap>,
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
    fn path(&self, Rect(x, y, w, h): Rect, radius: i32) -> Path {
        let (left, top, right, bottom) = (
            self.px(x) as f32,
            self.px(y) as f32,
            self.px(x + w) as f32,
            self.px(y + h) as f32,
        );
        let r = (radius as f32 * self.dpi as f32)
            .min((right - left) * 0.5)
            .min((bottom - top) * 0.5);
        if r == 0.0 {
            return PathBuilder::from_rect(
                tiny_skia::Rect::from_ltrb(left, top, right, bottom).unwrap(),
            );
        }
        // 四段三次曲线逼近四分之一圆。图片和底色共用路径，边缘仅做一次覆盖率混合。
        let d = r * 0.447715;
        let mut path = PathBuilder::new();
        path.move_to(left + r, top);
        path.line_to(right - r, top);
        path.cubic_to(right - d, top, right, top + d, right, top + r);
        path.line_to(right, bottom - r);
        path.cubic_to(right, bottom - d, right - d, bottom, right - r, bottom);
        path.line_to(left + r, bottom);
        path.cubic_to(left + d, bottom, left, bottom - d, left, bottom - r);
        path.line_to(left, top + r);
        path.cubic_to(left, top + d, left + d, top, left + r, top);
        path.close();
        path.finish().unwrap()
    }
    fn fill(&mut self, r: Rect, radius: i32, paint: &Paint) {
        if r.2 <= 0 || r.3 <= 0 || r.1 >= self.h || r.1 + r.3 <= 0 {
            return;
        }
        self.frame.fill_path(
            &self.path(r, radius),
            paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    pub fn overlay(&mut self, r: Rect, rgb: u32, radius: i32, alpha: u8) {
        let mut paint = Paint::default();
        paint.set_color(color(rgb, alpha));
        self.fill(r, radius, &paint);
    }
    pub fn boxed(&mut self, r: Rect, rgb: u32, radius: i32) {
        self.overlay(r, rgb, radius, 255);
    }
    pub fn gradient(&mut self, r: Rect, radius: i32, start: u32, end: u32) {
        let shader = LinearGradient::new(
            Point::from_xy(0.0, self.px(r.1) as f32),
            Point::from_xy(0.0, self.px(r.1 + r.3) as f32),
            vec![
                GradientStop::new(0.0, color(start, 255)),
                GradientStop::new(1.0, color(end, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        self.fill(
            r,
            radius,
            &Paint {
                shader,
                ..Default::default()
            },
        );
    }
    pub fn text(&mut self, r: Rect, text: &str, size: i32, bold: bool, rgb: u32, center: bool) {
        if r.2 <= 0 || text.is_empty() || r.1 >= self.h || r.1 + r.3 <= 0 {
            return;
        }
        let (x, y, w, h) = (self.px(r.0), self.px(r.1), self.px(r.2), self.px(r.3));
        if let Some(map) = self.labels.get(text, self.px(size), bold, w, rgb) {
            let left = if center {
                x + (w - map.width() as i32) / 2
            } else {
                x
            };
            self.frame.draw_pixmap(
                left,
                y + (h - map.height() as i32) / 2,
                map.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    pub fn button(&mut self, r: Rect, label: &str, primary: bool, action: Action) {
        let p = self.p;
        let hover = r.has(self.mouse);
        let (bg, fg) = if primary {
            (
                if hover {
                    mix(p.active, p.ink, 8)
                } else {
                    p.active
                },
                p.ink,
            )
        } else {
            (
                if hover {
                    mix(p.hover, p.fg, 7)
                } else {
                    p.hover
                },
                p.fg,
            )
        };
        self.boxed(r, bg, 8);
        self.text(r, label, 14, primary, fg, true);
        self.hits.push((r, action));
    }
    pub fn logo(&mut self, r: Rect) {
        let size = self.px(r.2) as u32;
        if self.logo.as_ref().is_none_or(|p| p.width() != size) {
            let Ok(icon) = image::load_from_memory(include_bytes!("../assets/appicon.png")) else {
                return;
            };
            let mut buf = icon
                .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
                .into_rgba8()
                .into_raw();
            crate::pictures::to_bgra(&mut buf, true);
            *self.logo = Pixmap::from_vec(buf, tiny_skia::IntSize::from_wh(size, size).unwrap());
        }
        if let Some(logo) = self.logo.as_ref() {
            self.frame.draw_pixmap(
                self.px(r.0),
                self.px(r.1),
                logo.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    pub fn image(&mut self, r: Rect, b: &Bitmap, fill: bool, radius: i32) {
        self.focus_image(r, b, fill, radius, 0.5);
    }
    pub fn focus_image(&mut self, r: Rect, b: &Bitmap, fill: bool, radius: i32, focus: f32) {
        let Some(pixmap) = PixmapRef::from_bytes(&b.pixels, b.width as u32, b.height as u32) else {
            return;
        };
        let sx = r.2 as f32 / b.width as f32;
        let sy = r.3 as f32 / b.height as f32;
        let factor = if fill { sx.max(sy) } else { sx.min(sy) };
        let width = (b.width as f32 * factor).round() as i32;
        let height = (b.height as f32 * factor).round() as i32;
        let dest = Rect(
            r.0 + ((r.2 - width) as f32 * focus).round() as i32,
            r.1 + ((r.3 - height) as f32 * focus).round() as i32,
            width,
            height,
        );
        let transform = Transform::from_row(
            self.px(width) as f32 / b.width as f32,
            0.0,
            0.0,
            self.px(height) as f32 / b.height as f32,
            self.px(dest.0) as f32,
            self.px(dest.1) as f32,
        );
        let shader = Pattern::new(
            pixmap,
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            transform,
        );
        self.fill(
            if fill { r } else { dest },
            radius,
            &Paint {
                shader,
                ..Default::default()
            },
        );
    }
    pub fn shape(&mut self, path: &Path, x: i32, y: i32, rgb: u32, stroke: f32) {
        let scale = self.dpi as f32;
        let transform = Transform::from_scale(scale, scale)
            .post_translate(self.px(x) as f32, self.px(y) as f32);
        let mut paint = Paint::default();
        paint.set_color(color(rgb, 255));
        if stroke == 0.0 {
            self.frame
                .fill_path(path, &paint, FillRule::Winding, transform, None);
        } else {
            let style = Stroke {
                width: stroke,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            self.frame
                .stroke_path(path, &paint, &style, transform, None);
        }
    }
    pub fn line(&mut self, x: i32, y: i32, points: &[(i32, i32)], rgb: u32) {
        let mut path = PathBuilder::new();
        path.move_to(points[0].0 as f32, points[0].1 as f32);
        for &(a, b) in &points[1..] {
            path.line_to(a as f32, b as f32);
        }
        self.shape(&path.finish().unwrap(), x, y, rgb, 1.7);
    }
    pub fn spinner(&mut self, x: i32, y: i32, phase: u32, rgb: u32) {
        const DOTS: i32 = 8;
        let active = (phase % DOTS as u32) as i32;
        for i in 0..DOTS {
            let distance = (active - i + DOTS) % DOTS;
            let alpha = (255 - distance * 25).max(65) as u8;
            let angle = std::f32::consts::TAU * i as f32 / DOTS as f32;
            let radius = if distance == 0 { 3 } else { 2 };
            let px = x + (angle.cos() * 10.0).round() as i32;
            let py = y + (angle.sin() * 10.0).round() as i32;
            self.overlay(
                Rect(px - radius, py - radius, radius * 2, radius * 2),
                rgb,
                radius,
                alpha,
            );
        }
    }
    pub fn heart(&mut self, x: i32, y: i32, filled: bool, rgb: u32) {
        let mut path = PathBuilder::new();
        path.move_to(9.0, 16.5);
        path.cubic_to(6.0, 14.0, 0.5, 10.0, 0.5, 6.0);
        path.cubic_to(0.5, 1.0, 6.0, -0.5, 9.0, 3.8);
        path.cubic_to(12.0, -0.5, 17.5, 1.0, 17.5, 6.0);
        path.cubic_to(17.5, 10.0, 12.0, 14.0, 9.0, 16.5);
        path.close();
        self.shape(
            &path.finish().unwrap(),
            x,
            y,
            rgb,
            if filled { 0.0 } else { 1.7 },
        );
    }
    pub fn nav(&mut self, x: i32, y: i32, index: usize, rgb: u32, bg: u32) {
        match index {
            0 => {
                for i in 0..4 {
                    let r = Rect(x + i % 2 * 11, y + i / 2 * 11, 8, 8);
                    self.boxed(r, rgb, 2);
                    self.boxed(r.inset(2), bg, 1);
                }
            }
            1 => self.heart(x, y, false, rgb),
            2 => {
                self.line(x, y, &[(9, 1), (9, 12)], rgb);
                self.line(x, y, &[(4, 7), (9, 12), (14, 7)], rgb);
                self.line(x, y, &[(1, 13), (1, 17), (17, 17), (17, 13)], rgb);
            }
            _ => {
                for (dy, dx) in [(5, 6), (14, 12)] {
                    self.line(x, y + dy, &[(0, 0), (18, 0)], rgb);
                    self.boxed(Rect(x + dx - 3, y + dy - 3, 6, 6), rgb, 3);
                }
            }
        }
    }
}
