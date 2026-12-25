mod accent;
#[cfg(windows)]
mod shell;

use std::slice;

// 与 WPF 的 LayoutCell 顺序一致。布局只借用这段内存，窗口滚动时复用同一个数组。
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Cell {
    aspect: f64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    // 到该项为止的最远底边，用于定位仍然跨入视口的长图。
    max_bottom: f64,
}

#[repr(C)]
#[derive(Default)]
pub struct Viewport {
    first: i32,
    end: i32,
}

/// # Safety
/// cells 指向由调用方独占的 count 个连续 Cell，仅在本次调用内有效。
#[no_mangle]
pub unsafe extern "C" fn lanyu_layout(
    cells: *mut Cell,
    count: i32,
    width: f64,
    wide_ratio: f64,
) -> f64 {
    if count <= 0 || cells.is_null() || !width.is_finite() || width <= 0.0 {
        return 0.0;
    }
    let cells = unsafe { slice::from_raw_parts_mut(cells, count as usize) };
    layout(cells, width, wide_ratio)
}

fn layout(cells: &mut [Cell], width: f64, wide_ratio: f64) -> f64 {
    const GAP: f64 = 14.0;
    const MAX_COLUMNS: usize = 6;
    // 整页超宽图保留原有的宽列，避免 32:9 卡片上的操作按钮被挤掉。
    let minimum = if cells.iter().all(|cell| cell.aspect >= wide_ratio) {
        390.0
    } else {
        220.0
    };
    let columns =
        (((width + GAP) / (minimum + GAP)) as usize).clamp(1, MAX_COLUMNS.min(cells.len()));
    let column_width = (width - GAP * (columns - 1) as f64) / columns as f64;
    let mut tails = [0.0; MAX_COLUMNS];
    let mut extent: f64 = 0.0;
    for cell in cells {
        let mut column = 0;
        for i in 1..columns {
            if tails[i] < tails[column] - 0.01 {
                column = i;
            }
        }
        cell.x = column as f64 * (column_width + GAP);
        cell.y = tails[column];
        cell.width = column_width;
        cell.height = (column_width / cell.aspect.clamp(0.45, 3.6))
            .round_ties_even()
            .max(96.0);
        let edge = cell.y + cell.height;
        tails[column] = edge + GAP;
        extent = extent.max(edge);
        cell.max_bottom = extent;
    }
    extent
}

/// # Safety
/// cells 是最近一次 lanyu_layout 填充的 count 个 Cell，查询期间保持只读。
#[no_mangle]
pub unsafe extern "C" fn lanyu_viewport(
    cells: *const Cell,
    count: i32,
    top: f64,
    height: f64,
) -> Viewport {
    if count <= 0 || cells.is_null() || height <= 0.0 {
        return Viewport::default();
    }
    let cells = unsafe { slice::from_raw_parts(cells, count as usize) };
    viewport(cells, top, height)
}

fn viewport(cells: &[Cell], top: f64, height: f64) -> Viewport {
    // 每次选择最短列，起点单调递增。底边本身不单调，改用前缀最大值后可以各做一次二分。
    let margin = height * 0.3;
    let first = cells.partition_point(|cell| cell.max_bottom <= top - margin);
    let end = cells.partition_point(|cell| cell.y < top + height + margin);
    Viewport {
        first: first as i32,
        end: end as i32,
    }
}

/// 返回缩放宽度。缩略图按填充裁切、详情按完整显示计算。限制极端长图的总像素，并禁止放大原文件。
#[no_mangle]
pub extern "C" fn lanyu_decode_width(
    width: i32,
    height: i32,
    target_width: i32,
    target_height: i32,
    fill: bool,
) -> i32 {
    if width <= 0 || height <= 0 || target_width <= 0 || target_height <= 0 {
        return 0;
    }
    let w = f64::from(width);
    let h = f64::from(height);
    let x = f64::from(target_width) / w;
    let y = f64::from(target_height) / h;
    let scale = if fill { x.max(y) } else { x.min(y) };
    let max_pixels = if fill {
        720.0 * 1280.0
    } else {
        2400.0 * 1600.0
    };
    let limit = (max_pixels / (w * h)).sqrt();
    (w * scale.min(limit).min(1.0)).round().max(1.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(count: usize, aspect: f64) -> Vec<Cell> {
        vec![
            Cell {
                aspect,
                ..Cell::default()
            };
            count
        ]
    }

    #[test]
    fn keeps_tall_cards_and_limits_the_active_range() {
        let mut items = cells(2000, 1.7);
        items[0].aspect = 0.62;
        let extent = layout(&mut items, 1400.0, 2.3);
        let view = viewport(&items, 300.0, 100.0);
        assert_eq!(view.first, 0);
        assert!(view.end < 30);
        let end = viewport(&items, extent - 800.0, 800.0);
        assert_eq!(end.end, 2000);
        assert!(end.first > 1900);
        let hidden = unsafe { lanyu_viewport(items.as_ptr(), items.len() as i32, 0.0, 0.0) };
        assert_eq!(hidden.end, 0);
    }

    #[test]
    fn viewport_matches_a_full_scan_across_column_boundaries() {
        let mut items = cells(800, 1.0);
        for (index, item) in items.iter_mut().enumerate() {
            item.aspect = [0.62, 3.55, 1.8, 1.1, 2.37][index % 5];
        }
        for width in [410.0, 962.0, 2480.0] {
            let extent = layout(&mut items, width, 2.3);
            for offset in (0..extent as usize).step_by(179) {
                let top = offset as f64;
                let range = viewport(&items, top, 600.0);
                let intersects =
                    |cell: &Cell| cell.y + cell.height > top - 180.0 && cell.y < top + 780.0;
                assert_eq!(
                    range.first as usize,
                    items.iter().position(intersects).unwrap()
                );
                assert_eq!(
                    range.end as usize,
                    items.iter().rposition(intersects).unwrap() + 1
                );
            }
        }
    }

    #[test]
    fn keeps_panorama_columns_wide() {
        let mut items = cells(20, 32.0 / 9.0);
        layout(&mut items, 1400.0, 2.3);
        assert!(items[0].width >= 390.0);
        assert_eq!(items[2].y, 0.0);
        assert!(items[3].y > 0.0);
    }

    #[test]
    fn fits_detail_and_bounds_cropped_thumbnails() {
        assert_eq!(lanyu_decode_width(2160, 3840, 2400, 1080, false), 608);
        assert_eq!(lanyu_decode_width(160, 90, 720, 405, true), 160);
        assert_eq!(lanyu_decode_width(2560, 1440, 320, 180, true), 320);
        assert!(lanyu_decode_width(1200, 12000, 640, 960, true) <= 304);
    }
}
