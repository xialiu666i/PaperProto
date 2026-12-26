use crate::{accent, data::*, gallery, layout, log};
use anyhow::{bail, ensure, Context, Result};
use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader};
use std::{
    fs,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

pub fn decode(path: &Path, width: i32, height: i32, fill: bool) -> Result<Bitmap> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let kind = reader.format();
    let (w, h) = reader.into_dimensions()?;
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 100_000_000,
        "图片尺寸异常"
    );
    let target = layout::decode_width(w as i32, h as i32, width, height, fill) as u32;
    let target_h =
        ((u64::from(h) * u64::from(target) + u64::from(w) / 2) / u64::from(w)).max(1) as u32;
    let mut image = if kind == Some(ImageFormat::Jpeg) {
        // JPEG 在逆变换阶段先降采样，取色和预览不需要把整张 8K 图解码成 RGBA。
        let mut decoder = jpeg_decoder::Decoder::new(BufReader::new(fs::File::open(path)?));
        let (sw, sh) = decoder.scale(target as u16, target_h as u16)?;
        let raw = decoder.decode()?;
        let (sw, sh) = (u32::from(sw), u32::from(sh));
        match decoder.info().context("无效 JPEG")?.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => DynamicImage::ImageRgb8(
                image::RgbImage::from_raw(sw, sh, raw).context("RGB 解码失败")?,
            ),
            jpeg_decoder::PixelFormat::L8 => DynamicImage::ImageLuma8(
                image::GrayImage::from_raw(sw, sh, raw).context("灰度解码失败")?,
            ),
            _ => ImageReader::open(path)?.with_guessed_format()?.decode()?,
        }
    } else {
        ImageReader::open(path)?.with_guessed_format()?.decode()?
    };
    if image.dimensions() != (target, target_h) {
        image = image.thumbnail_exact(target, target_h);
    }
    let mut pixels = image.into_rgba8().into_raw();
    // 缩略图可包含透明 PNG，交给图形库之前预乘透明度。原图已转 JPEG，取色仍用原始分量。
    to_bgra(&mut pixels, fill);
    Ok(Bitmap {
        width: target as i32,
        height: target_h as i32,
        pixels,
    })
}
pub fn to_bgra(pixels: &mut [u8], premultiply: bool) {
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if premultiply && pixel[3] != 255 {
            let alpha = u16::from(pixel[3]);
            for value in &mut pixel[..3] {
                *value = (u16::from(*value) * alpha / 255) as u8;
            }
        }
    }
}
pub fn color(path: &Path) -> Result<[u8; 3]> {
    Ok(accent::accent(&decode(path, 64, 128, false)?.pixels))
}

struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn download(p: &Photo, root: &Path, thumb: bool) -> Result<PathBuf> {
    let url = p.url(thumb).context("没有图片链接")?;
    prepare(root)?;
    let dest = p.file(root, thumb);
    let tmp = Partial(dest.with_extension(format!("{:016x}.part", fastrand::u64(..))));
    let response = gallery::http()
        .get(url)
        .timeout(Duration::from_secs(if thumb { 20 } else { 90 }))
        .call()?;
    let limit = 128 * 1024 * 1024;
    let mut output = fs::File::create(&tmp.0)?;
    let size = io::copy(&mut response.into_reader().take(limit + 1), &mut output)?;
    drop(output);
    ensure!(size > 0 && size <= limit, "图片大小异常");
    let reader = ImageReader::open(&tmp.0)?.with_guessed_format()?;
    let format = reader.format();
    let (w, h) = reader.into_dimensions()?;
    ensure!(u64::from(w) * u64::from(h) <= 100_000_000, "原图过大");
    if !thumb && format != Some(ImageFormat::Jpeg) {
        let image = ImageReader::open(&tmp.0)?.with_guessed_format()?.decode()?;
        let mut jpeg =
            image::codecs::jpeg::JpegEncoder::new_with_quality(fs::File::create(&tmp.0)?, 92);
        jpeg.encode_image(&image.into_rgb8())?;
    }
    let _guard = lock("cache.lock")?;
    ensure!(root == settings()?.root(), "缓存目录已更改");
    if !dest.is_file() {
        fs::rename(&tmp.0, &dest)?;
    }
    Ok(dest)
}

pub fn thumbnail(p: &Photo, w: i32, h: i32) -> Result<Bitmap> {
    let root = settings()?.root();
    if let Some(local) = crate::vault::imported(p) {
        return decode(&local, w, h, true);
    }
    let dest = p.file(&root, true);
    if dest.is_file() {
        match decode(&dest, w, h, true) {
            Ok(bitmap) => return Ok(bitmap),
            Err(_) => {
                log("缩略图缓存损坏，重新下载");
                let _ = fs::remove_file(&dest);
            }
        }
    }
    let original = p.file(&root, false);
    if original.is_file() {
        return decode(&original, w, h, true);
    }
    decode(&download(p, &root, true)?, w, h, true)
}

pub fn original(p: &Photo) -> Result<PathBuf> {
    let root = settings()?.root();
    if let Some(local) = crate::vault::imported(p) {
        ensure!(local.is_file(), "本地原图不可用");
        return Ok(local);
    }
    let path = p.file(&root, false);
    if path.is_file() && image::image_dimensions(&path).is_err() {
        log("原图缓存损坏，重新获取");
        fs::remove_file(&path)?;
    }
    for attempt in 1..=3 {
        if path.is_file() {
            break;
        }
        match download(p, &root, false) {
            Ok(_) => break,
            Err(e) => {
                log(&format!("原图下载失败 {attempt}/3：{e}"));
                if attempt == 3 {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(500 * attempt));
            }
        }
    }
    if !path.exists() {
        bail!("未找到已下载的原图");
    }
    remember(p)?;
    Ok(path)
}

// 只检查已有文件。将画面缩成 9×8，每行相邻亮度比较组成 64 位差异哈希，
// 再用平均颜色排除轮廓相似但色调完全不同的图片。结果仅供用户复核。
struct Signature {
    edges: u64,
    color: [u32; 3],
}
impl Signature {
    fn sample(image: &Bitmap) -> Self {
        let mut edges = 0;
        let mut color = [0; 3];
        for y in 0..8 {
            let mut previous = 0;
            for x in 0..9 {
                let row = (2 * y + 1) * image.height / 16;
                let col = (2 * x + 1) * image.width / 18;
                let offset = ((row * image.width + col) * 4) as usize;
                let pixel = &image.pixels[offset..offset + 3];
                let light = u32::from(pixel[0]) + 6 * u32::from(pixel[1]) + 3 * u32::from(pixel[2]);
                if x > 0 {
                    edges = (edges << 1) | u64::from(light > previous);
                }
                previous = light;
                for (channel, value) in color.iter_mut().zip(pixel) {
                    *channel += u32::from(*value);
                }
            }
        }
        Self { edges, color }
    }
    fn matches(&self, other: &Self) -> bool {
        (self.edges ^ other.edges).count_ones() <= 5
            && self
                .color
                .iter()
                .zip(other.color)
                .all(|(x, y)| x.abs_diff(y) <= 72 * 24)
    }
}
pub fn similar(photos: Vec<Photo>, root: &Path) -> std::collections::HashSet<String> {
    let mut seen: Vec<(String, Signature)> = Vec::new();
    let mut matches = std::collections::HashSet::new();
    for p in photos {
        let path = crate::vault::imported(&p).unwrap_or_else(|| {
            let original = p.file(root, false);
            if original.is_file() {
                original
            } else {
                p.file(root, true)
            }
        });
        let Ok(image) = decode(&path, 128, 128, false) else {
            continue;
        };
        let signature = Signature::sample(&image);
        for (id, other) in &seen {
            if signature.matches(other) {
                matches.insert(id.clone());
                matches.insert(p.id.clone());
            }
        }
        seen.push((p.id, signature));
    }
    log(&format!(
        "检查本机收藏 {} 张，疑似相似 {} 张",
        seen.len(),
        matches.len()
    ));
    matches
}

#[test]
fn similarity_uses_both_color_and_edges() {
    let bitmap = |color: [u8; 4]| Bitmap {
        width: 9,
        height: 8,
        pixels: color.repeat(72),
    };
    let dark = Signature::sample(&bitmap([8, 8, 8, 255]));
    assert!(dark.matches(&Signature::sample(&bitmap([10, 7, 6, 255]))));
    assert!(!dark.matches(&Signature::sample(&bitmap([8, 8, 200, 255]))));
    let mut changed = Signature::sample(&bitmap([8, 8, 8, 255]));
    changed.edges = 0xffff;
    assert!(!dark.matches(&changed));
}
