use super::*;
use crate::draw::mix;
use tiny_skia::PathBuilder;

const ROW: i32 = 68;
const HEADING: i32 = 48;
const GAP: i32 = 19;
const PREVIEW: i32 = 124;

impl Canvas<'_> {
    // 三种外观共用山形轮廓，以晨光、白昼和月夜区分系统、浅色和深色。
    fn appearance(&mut self, r: Rect, index: usize, selected: bool) {
        let p = self.p;
        let (sky, horizon, sun, ridges) = match index {
            0 => (0x50558c, 0xffbd91, 0xffebbd, [0xb47980, 0x784f71, 0x383652]),
            1 => (0x7ebde2, 0xffefcd, 0xfff8d0, [0x94bbc3, 0x548d9f, 0x235871]),
            _ => (0x101732, 0x546baf, 0xe2eeff, [0x415493, 0x263968, 0x101c38]),
        };
        let border = if selected {
            p.active
        } else if r.has(self.mouse) {
            p.muted
        } else {
            p.line
        };
        self.boxed(r, border, 14);
        let inner = r.inset(if selected { 2 } else { 1 });
        self.boxed(inner, if selected { p.tint } else { p.panel }, 12);
        let view = Rect(r.0 + 7, r.1 + 7, r.2 - 14, PREVIEW - 51);
        self.gradient(view, 9, sky, horizon);
        let disk = Rect(view.0 + view.2 * 68 / 100 - 11, view.1 + 16, 22, 22);
        self.boxed(disk, sun, 11);
        if index != 1 {
            for (x, y) in [(13, 17), (22, 9), (37, 23), (54, 11), (83, 19), (90, 10)] {
                self.overlay(
                    Rect(view.0 + view.2 * x / 100, view.1 + y, 2, 2),
                    sun,
                    1,
                    190,
                );
            }
        }
        let w = view.2 as f32;
        for (i, &rgb) in ridges.iter().enumerate() {
            let mut ridge = PathBuilder::new();
            match i {
                0 => {
                    ridge.move_to(0., 47.);
                    ridge.cubic_to(w * 0.18, 42., w * 0.24, 18., w * 0.36, 32.);
                    ridge.cubic_to(w * 0.65, 66., w * 0.61, 28., w, 37.);
                }
                1 => {
                    ridge.move_to(0., 32.);
                    ridge.cubic_to(w * 0.21, 20., w * 0.32, 66., w * 0.57, 47.);
                    ridge.cubic_to(w * 0.8, 30., w * 0.87, 29., w, 21.);
                }
                _ => {
                    ridge.move_to(0., 49.);
                    ridge.cubic_to(w * 0.24, 35., w * 0.39, 68., w * 0.68, 52.);
                    ridge.cubic_to(w * 0.85, 45., w * 0.89, 35., w, 39.);
                }
            }
            let h = view.3 as f32;
            ridge.line_to(w, h - 9.);
            ridge.quad_to(w, h, w - 9., h);
            ridge.line_to(9., h);
            ridge.quad_to(0., h, 0., h - 9.);
            ridge.close();
            self.shape(&ridge.finish().unwrap(), view.0, view.1, rgb, 0.);
        }
        self.text(
            Rect(r.0 + 16, r.1 + 80, r.2 - 56, 42),
            ["跟随系统", "浅色", "深色"][index],
            15,
            selected,
            p.fg,
            false,
        );
        let check = Rect(r.0 + r.2 - 34, r.1 + 92, 18, 18);
        if selected {
            self.boxed(check, p.active, 9);
            self.line(check.0, check.1, &[(5, 9), (8, 12), (13, 6)], p.ink);
        } else {
            self.boxed(check, p.muted, 9);
            self.boxed(check.inset(1), p.panel, 8);
        }
        self.hits.push((r, Appearance(index)));
    }
    fn group(&mut self, area: Rect, title: &str, rows: i32) {
        let Rect(x, y, w, _) = area;
        if !title.is_empty() {
            self.text(Rect(x, y, w, HEADING), title, 17, true, self.p.fg, false);
        }
        if rows > 0 {
            let panel = Rect(x, y + HEADING, w, rows * ROW);
            self.boxed(panel, self.p.line, 14);
            self.boxed(panel.inset(1), self.p.panel, 13);
            for i in 1..rows {
                self.boxed(Rect(x + 21, panel.1 + i * ROW, w - 42, 1), self.p.line, 0);
            }
        }
    }
    fn setting(&mut self, r: Rect, title: &str, desc: &str, buttons: &[(&str, bool, Action)]) {
        if r.1 >= self.h || r.1 + ROW <= 0 {
            return;
        }
        let p = self.p;
        let mut x = r.0 + r.2 - 21;
        let mid = r.1 + ROW / 2;
        match buttons {
            [(_, on, action @ (Sync | Auto | Multi | Startup))] => {
                x -= 42;
                let track = Rect(x, mid - 12, 42, 24);
                let bg = if *on {
                    p.active
                } else {
                    mix(p.panel, p.fg, 29)
                };
                let hover = track.inset(-5).has(self.mouse);
                self.boxed(track, if hover { mix(bg, p.fg, 10) } else { bg }, 12);
                self.boxed(
                    Rect(x + if *on { 21 } else { 3 }, mid - 9, 18, 18),
                    if *on { p.ink } else { 0xffffff },
                    9,
                );
                self.hits.push((track.inset(-5), *action));
            }
            [(_, _, RandomSource(_) | RotationFormat(_)), ..] => {
                let width = if buttons.len() == 2 { 200 } else { 286 };
                x -= width;
                self.segments(Rect(x, mid - 19, width, 38), buttons);
            }
            [(label, _, Interval)] => {
                x -= 138;
                let r = Rect(x, mid - 18, 138, 36);
                self.button(r, "", false, Interval);
                self.text(Rect(x + 14, r.1, 96, r.3), label, 14, false, p.fg, false);
                self.line(x + 110, mid - 2, &[(0, 0), (5, 5), (10, 0)], p.fg);
            }
            _ => {
                for &(label, primary, action) in buttons.iter().rev() {
                    let w = (label.chars().count() as i32 * 15 + 31).max(84);
                    x -= w;
                    self.button(Rect(x, mid - 18, w, 36), label, primary, action);
                    x -= 9;
                }
            }
        }
        if matches!(buttons, [(_, _, Extract)]) {
            x -= 112;
            self.boxed(Rect(x, mid - 10, 20, 20), p.accent, 10);
            self.text(
                Rect(x + 28, mid - 15, 80, 30),
                &format!("#{:06X}", p.accent),
                14,
                false,
                p.muted,
                false,
            );
        }
        let width = x - r.0 - 38;
        if desc.is_empty() {
            self.text(
                Rect(r.0 + 21, r.1, width, ROW),
                title,
                15,
                false,
                p.fg,
                false,
            );
        } else {
            self.text(
                Rect(r.0 + 21, mid - 24, width, 26),
                title,
                15,
                false,
                p.fg,
                false,
            );
            self.text(
                Rect(r.0 + 21, mid + 2, width, 22),
                desc,
                13,
                false,
                p.muted,
                false,
            );
        }
    }
}
impl Ui {
    pub(super) fn settings_page(&mut self, c: &mut Canvas, left: i32, width: i32, top: i32) {
        let s = &self.settings;
        // 高度与分组共用同一组行数，滚动到末尾时更新按钮和版权说明都能完整显示。
        let theme_rows = 2;
        let rotation_rows = 7;
        let storage_rows = 4;
        let total = 3 * HEADING
            + PREVIEW
            + 14
            + 2 * GAP
            + ROW * (theme_rows + rotation_rows + storage_rows)
            + 128;
        self.max_scroll = (top + total - c.h).max(0);
        self.offset = self.offset.clamp(0, self.max_scroll);
        let mut y = top - self.offset;
        let group = |y| Rect(left, y, width, 0);
        let row = |y, i| Rect(left, y + HEADING + i * ROW, width, ROW);
        c.group(group(y), "外观", 0);
        let step = (width + 14) / 3;
        for (i, key) in ["system", "light", "dark"].iter().enumerate() {
            let x = left + i as i32 * step;
            let w = if i == 2 { left + width - x } else { step - 14 };
            c.appearance(Rect(x, y + HEADING, w, PREVIEW), i, s.appearance == *key);
        }
        y += PREVIEW + 14;
        c.group(group(y), "", theme_rows);
        c.setting(row(y, 0), "壁纸主题色", "", &[("重新提取", false, Extract)]);
        c.setting(
            row(y, 1),
            "同步 Windows 主题色",
            "关闭后恢复原来的系统配色",
            &[("", s.sync_system_accent, Sync)],
        );
        y += HEADING + theme_rows * ROW + GAP;
        c.group(group(y), "自动换壁纸", rotation_rows);
        let status = if !s.auto_change.enabled {
            "已关闭".to_owned()
        } else if s.auto_change_paused {
            "已暂停".to_owned()
        } else if let Some(delay) = s.delay(chrono::Utc::now().timestamp()) {
            format!(
                "预计下次更换 {}",
                (chrono::Local::now() + delay).format("%H:%M")
            )
        } else {
            "已开启".to_owned()
        };
        c.setting(
            row(y, 0),
            "定时轮换",
            &status,
            &[("", s.auto_change.enabled, Auto)],
        );
        c.setting(
            row(y, 1),
            "更换间隔",
            "",
            &[(&period(s.auto_change.interval_minutes), false, Interval)],
        );
        let fav = s.random_source == "favorites";
        c.setting(
            row(y, 2),
            "随机来源",
            "",
            &[
                ("在线图库", !fav, RandomSource(false)),
                ("我的收藏", fav, RandomSource(true)),
            ],
        );
        let sources = if fav {
            "当前仅使用收藏".into()
        } else if s.auto_sources.is_some() {
            format!("独立混搭 · {} 个图库", s.rotation_filter().sources().len())
        } else {
            "跟随发现页".into()
        };
        c.setting(
            row(y, 3),
            "轮换图库",
            &sources,
            &[("选择图库", false, Sources(true))],
        );
        let formats = std::array::from_fn::<_, 4, _>(|i| {
            (
                FORMATS[i].1,
                s.auto_change.orientation == FORMATS[i].0,
                RotationFormat(i),
            )
        });
        c.setting(
            row(y, 4),
            "轮换比例",
            "超宽屏自动匹配 21:9 或 32:9",
            &formats,
        );
        c.setting(
            row(y, 5),
            "多屏统一壁纸",
            "",
            &[("", s.auto_change.multi_monitor_single, Multi)],
        );
        let pause = if s.auto_change_paused {
            "恢复轮换"
        } else {
            "暂停轮换"
        };
        let now = if self.rotating {
            "更换中…"
        } else {
            "立即换一张"
        };
        c.setting(
            row(y, 6),
            "轮换控制",
            "",
            &[(pause, false, Pause), (now, true, Now)],
        );
        y += HEADING + rotation_rows * ROW + GAP;
        c.group(group(y), "应用与存储", storage_rows);
        c.setting(
            row(y, 0),
            "开机自启",
            "登录后仅启动托盘，打开图库时再加载界面",
            &[("", s.auto_start, Startup)],
        );
        c.setting(
            row(y, 1),
            "缓存位置",
            &s.root().display().to_string(),
            &[
                ("恢复默认", false, ResetCache),
                ("更改目录", false, MoveCache),
            ],
        );
        c.setting(
            row(y, 2),
            "图片缓存",
            &format!(
                "{} 张原图 · {:.1} MiB",
                self.cache.len(),
                self.cache_size as f64 / 1048576.
            ),
            &[("查看缓存", false, Tab(2)), ("清除缓存", false, ClearCache)],
        );
        c.setting(
            row(y, 3),
            "我的收藏",
            &format!("{} 张", self.favorites.len()),
            &[
                ("查看收藏", false, Tab(1)),
                ("清空收藏", false, ClearFavorites),
            ],
        );
        y += HEADING + storage_rows * ROW;
        let update = if self.download.is_some() {
            "取消下载"
        } else if self.release.is_some() {
            "立即更新"
        } else {
            "检查更新"
        };
        c.setting(
            Rect(left - 20, y + 10, width + 40, ROW),
            &format!("岚屿 {} · Windows", update::VERSION),
            &self.update_status,
            &[
                ("发布页", false, ReleasePage),
                (update, self.release.is_some(), Update),
            ],
        );
        c.text(
            Rect(left, y + 84, width, 24),
            "详情页保留作品署名及来源，图片版权归原作者所有。",
            12,
            false,
            c.p.muted,
            false,
        );
        self.scrollbar(c, top);
    }
}
