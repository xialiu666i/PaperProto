use std::slice;

#[derive(Clone, Copy, Default)]
struct Bucket {
    weight: f64,
    rgb: [f64; 3],
}

/// # Safety
/// pixels 是 WPF 在调用期间固定的 BGRA32 缓冲区，length 为实际像素字节数。
#[no_mangle]
pub unsafe extern "C" fn lanyu_accent(pixels: *const u8, length: i32) -> u32 {
    if pixels.is_null() || length < 4 || length % 4 != 0 {
        return 0;
    }
    let bytes = unsafe { slice::from_raw_parts(pixels, length as usize) };
    let [red, green, blue] = accent(bytes);
    u32::from_be_bytes([255, red, green, blue])
}

// 保持原有的 12 个色相桶、饱和度权重和亮度范围。所有统计量都在栈上，按 BGRA 顺序一次扫描。
fn accent(bytes: &[u8]) -> [u8; 3] {
    let mut buckets = [Bucket::default(); 12];
    let mut brightness = 0.0;
    let mut total_weight = 0.0;
    for pixel in bytes.chunks_exact(4) {
        if pixel[3] < 128 {
            continue;
        }
        let rgb = [pixel[2], pixel[1], pixel[0]].map(|v| f64::from(v) / 255.0);
        let [r, g, b] = rgb;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        brightness += (max + min) / 2.0;
        let saturation = (max - min) / max;
        if max < 0.12 || saturation < 0.12 {
            continue;
        }
        let weight = saturation * max * (0.35 + 0.65 * saturation);
        let index = (hue(rgb, max, min) / 30.0) as usize;
        let bucket = &mut buckets[index.min(11)];
        bucket.weight += weight;
        for (sum, value) in bucket.rgb.iter_mut().zip(rgb) {
            *sum += value * weight;
        }
        total_weight += weight;
    }

    let count = (bytes.len() / 4) as f64;
    if total_weight / count < 0.008 {
        return [channel((brightness / count).clamp(0.42, 0.68)); 3];
    }
    let mut best = &buckets[0];
    for bucket in &buckets[1..] {
        if bucket.weight > best.weight {
            best = bucket;
        }
    }
    let rgb = best.rgb.map(|sum| sum / best.weight);
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let light = (max + min) / 2.0;
    let saturation = if max == min {
        0.0
    } else if light > 0.5 {
        (max - min) / (2.0 - max - min)
    } else {
        (max - min) / (max + min)
    };

    let light = light.clamp(0.56, 0.68);
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * saturation.clamp(0.52, 0.92);
    let sector = hue(rgb, max, min) / 60.0;
    let mid = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let channels = match sector as u8 {
        0 => [chroma, mid, 0.0],
        1 => [mid, chroma, 0.0],
        2 => [0.0, chroma, mid],
        3 => [0.0, mid, chroma],
        4 => [mid, 0.0, chroma],
        _ => [chroma, 0.0, mid],
    };
    channels.map(|value| channel(value + (light - chroma / 2.0)))
}

fn hue([r, g, b]: [f64; 3], max: f64, min: f64) -> f64 {
    let delta = max - min;
    let sector = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta) % 6.0
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (60.0 * sector).rem_euclid(360.0)
}

fn channel(value: f64) -> u8 {
    (value * 255.0).round_ties_even() as u8
}

#[test]
fn handles_gray_and_ignores_transparent_pixels() {
    assert_eq!(accent(&[160, 160, 160, 255]), [160; 3]);
    assert_eq!(accent(&[0, 0, 0, 255]), [107; 3]);
    let [r, g, b] = accent(&[255, 0, 0, 0, 0, 0, 255, 255]);
    assert!(r > g && r > b);
}
