use super::*;
use std::collections::HashMap;
use windows_sys::core::w;

#[derive(Eq, Hash, PartialEq)]
struct Label {
    text: String,
    size: i32,
    bold: bool,
    max_width: i32,
    color: u32,
}

#[derive(Default)]
pub(super) struct Labels {
    cache: HashMap<Label, Pixmap>,
    bytes: usize,
    failed: bool,
}

impl Labels {
    pub fn get(
        &mut self,
        text: &str,
        size: i32,
        bold: bool,
        max_width: i32,
        color: u32,
    ) -> Option<&Pixmap> {
        let key = Label {
            text: text.into(),
            size,
            bold,
            max_width,
            color,
        };
        // 长时间浏览或调整窗口时，旧的作者名和省略宽度不能无限累积。
        if self.bytes >= 3 * 1024 * 1024 || self.cache.len() >= 256 {
            self.cache.clear();
            self.bytes = 0;
        }
        Some(match self.cache.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let Some(bitmap) = rasterize(e.key()) else {
                    if !self.failed {
                        self.failed = true;
                        crate::log("文字缓冲区创建失败，跳过当前标签");
                    }
                    return None;
                };
                self.bytes += bitmap.data().len();
                e.insert(bitmap)
            }
        })
    }
}

fn rasterize(label: &Label) -> Option<Pixmap> {
    // 仅在标签首次出现时放大栅格化，绕开小字号中文的内嵌点阵。
    // 使用灰度覆盖率，避免在不同底色、缩放比例和子像素排列上出现彩边。
    let scale = if label.size < 22 { 3 } else { 2 };
    let text = crate::system::wide(&label.text);
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontW(
            -label.size * scale,
            0,
            0,
            0,
            if label.bold { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_TT_ONLY_PRECIS as u32,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            w!("Microsoft YaHei UI"),
        );
        let old_font = SelectObject(dc, font);
        let mut extent = SIZE::default();
        GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut extent);
        let width = ((extent.cx + scale - 1) / scale + 1).min(label.max_width);
        let height = (extent.cy + scale - 1) / scale;
        let mut bounds = RECT {
            right: width * scale,
            bottom: height * scale,
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(
            dc,
            &info(bounds.right, bounds.bottom),
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let mut result = None;
        if !dib.is_null() {
            let old = SelectObject(dc, dib);
            PatBlt(dc, 0, 0, bounds.right, bounds.bottom, BLACKNESS);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0xffffff);
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut bounds,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            GdiFlush();
            // DIB 在整个采样期间保持选入，像素为顶向下的 32 位 BGRX。
            let data = std::slice::from_raw_parts(
                bits.cast::<u8>(),
                (width * height * scale * scale * 4) as usize,
            );
            result = downsample(
                data,
                width as usize,
                height as usize,
                scale as usize,
                label.color,
            );
            SelectObject(dc, old);
            DeleteObject(dib);
        }
        SelectObject(dc, old_font);
        DeleteObject(font);
        DeleteDC(dc);
        result
    }
}

fn downsample(data: &[u8], width: usize, height: usize, scale: usize, rgb: u32) -> Option<Pixmap> {
    let mut map = Pixmap::new(width as u32, height as u32)?;
    let stride = width * scale * 4;
    let [b, g, r, _] = rgb.to_le_bytes();
    for (y, row) in map.data_mut().chunks_exact_mut(width * 4).enumerate() {
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let start = y * scale * stride + x * scale * 4;
            let mut sum = 0;
            for j in 0..scale {
                for i in 0..scale {
                    sum += data[start + j * stride + i * 4] as usize;
                }
            }
            let alpha = sum / (scale * scale);
            let channel = |c: u8| ((c as usize * alpha + 127) / 255) as u8;
            pixel.copy_from_slice(&[channel(b), channel(g), channel(r), alpha as u8]);
        }
    }
    Some(map)
}
