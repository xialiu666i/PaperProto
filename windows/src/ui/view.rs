use super::*;

impl Ui {
    pub(super) fn render(&mut self, c: &mut Canvas) {
        let side = if c.w >= 1080 { 176 } else { 144 };
        let left = side + 24;
        let width = c.w - left - 24;
        let p = c.p;
        c.boxed(Rect(0, 0, side, c.h), p.sidebar, 0);
        c.boxed(Rect(side - 1, 0, 1, c.h), p.line, 0);
        c.icon(Rect(19, 22, 40, 40), self.icon);
        c.text(Rect(70, 22, side - 78, 40), "岚屿", 23, true, p.fg, false);
        let names = ["发现", "我的收藏", "已缓存", "设置"];
        for (index, title) in names.iter().enumerate() {
            let y = if index == 3 {
                c.h - 65
            } else {
                95 + index as i32 * 52
            };
            let row = Rect(12, y, side - 24, 43);
            if self.tab == index || row.has(c.mouse) {
                c.boxed(row, p.hover, 12);
            }
            if self.tab == index {
                c.boxed(Rect(12, y + 9, 4, 25), p.accent, 2);
            }
            let ink = if self.tab == index { p.fg } else { p.muted };
            c.nav(28, y + 12, index, ink);
            c.text(Rect(60, y, side - 69, 43), title, 14, true, ink, false);
            if index == 3 && self.release.is_some() {
                c.boxed(Rect(side - 33, y + 17, 8, 8), p.accent, 4);
            }
            c.hits.push((row, Tab(index)));
        }
        c.text(
            Rect(left, 20, 120, 42),
            names[self.tab],
            26,
            true,
            p.fg,
            false,
        );
        if self.tab == 3 {
            self.settings_page(c, left, width);
        } else {
            let top = if self.tab == 0 {
                for (i, (key, label)) in FORMATS.iter().enumerate() {
                    let x = left + 80 + i as i32 * 65;
                    c.button(
                        Rect(x, 24, 63, 33),
                        label,
                        self.settings.feed_orientation == *key,
                        Format(i),
                    );
                }
                c.button(Rect(c.w - 240, 23, 95, 35), "换一批", false, Refresh);
                c.button(
                    Rect(c.w - 134, 23, 110, 35),
                    if self.working {
                        "加载中…"
                    } else {
                        "随机一张"
                    },
                    true,
                    Random,
                );
                let filter = &self.settings.gallery;
                let step = ((width - 254) / 8).clamp(47, 64);
                for (i, (key, label)) in TOPICS.iter().enumerate() {
                    let r = Rect(left + i as i32 * step, 77, step - 3, 30);
                    let chosen = filter.topic == *key;
                    if chosen || r.has(c.mouse) {
                        c.boxed(r, p.hover, 15);
                    }
                    c.text(
                        r,
                        label,
                        13,
                        chosen,
                        if chosen { p.fg } else { p.muted },
                        true,
                    );
                    if chosen {
                        c.boxed(Rect(r.0 + 12, 109, r.2 - 24, 2), p.accent, 0);
                    }
                    c.hits.push((r, Topic(i)));
                }
                c.button(
                    Rect(c.w - 267, 76, 114, 32),
                    &format!("混搭图库 · {}", filter.sources().len()),
                    false,
                    Sources(false),
                );
                c.button(
                    Rect(c.w - 147, 76, 58, 32),
                    "4K+",
                    filter.high_resolution,
                    Hd,
                );
                c.button(Rect(c.w - 83, 76, 59, 32), "最新", filter.latest, Latest);
                130
            } else {
                c.text(
                    Rect(left + 135, 24, 250, 35),
                    &format!("{} 张壁纸", self.photos().len()),
                    14,
                    false,
                    p.muted,
                    false,
                );
                82
            };
            self.grid(c, left, top, width);
        }
        if self.detail.is_some() {
            self.detail_page(c);
        }
        if self.picker.is_some() {
            self.source_page(c);
        }
        if !self.toast.is_empty() {
            let width = (self.toast.chars().count() as i32 * 15 + 44).clamp(180, c.w - 70);
            let r = Rect((c.w - width) / 2, c.h - 68, width, 42);
            c.boxed(r, 0x262932, 20);
            c.text(r.inset(7), &self.toast, 14, true, 0xffffff, true);
        }
    }
    fn grid(&mut self, c: &mut Canvas, left: i32, top: i32, width: i32) {
        let height = c.h - top;
        if self.layout_width != width || self.cells.len() != self.photos().len() {
            self.cells = self
                .photos()
                .iter()
                .map(|p| Cell {
                    aspect: p
                        .ratio()
                        .clamp(0.62, if p.ratio() >= 2.3 { 3.6 } else { 1.78 }),
                    ..Default::default()
                })
                .collect();
            self.extent = layout::layout(&mut self.cells, width as f64, 2.3).ceil() as i32;
            self.layout_width = width;
        }
        self.max_scroll = (self.extent + 24 - height).max(0);
        self.offset = self.offset.clamp(0, self.max_scroll);
        if self.tab == 0 && self.offset + height > self.extent - 650 && self.more && !self.loading {
            self.start_page(self.page + 1, true);
        }
        let view = layout::viewport(&self.cells, self.offset as f64, height as f64);
        let from = view.first as usize;
        let end = view.end as usize;
        let mut keep = HashSet::new();
        let state = c.clip(Rect(left, top, width, height));
        for index in from..end {
            let cell = self.cells[index];
            let r = Rect(
                left + cell.x.round() as i32,
                top + cell.y.round() as i32 - self.offset,
                cell.width.round() as i32,
                cell.height as i32,
            );
            let photo = &self.photos()[index];
            let id = photo.id.clone();
            keep.insert(id.clone());
            if r.1 + r.3 > top && r.1 < c.h {
                let hit = Rect(r.0, r.1.max(top), r.2, r.3 - (top - r.1).max(0));
                c.hits.push((hit, Open(index)));
                if let Some(b) = self.thumbs.get(&id) {
                    c.image(r, b, true, 14);
                } else {
                    let bg = photo
                        .color
                        .as_deref()
                        .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
                        .unwrap_or(c.p.panel);
                    c.boxed(r, bg, 14);
                    if self.failed.contains(&id) {
                        c.text(r, "预览不可用", 13, false, c.p.muted, true);
                    }
                }
                let mut x = r.0 + 10;
                if photo.longest() >= 3840 {
                    let badge = Rect(x, r.1 + 10, 35, 22);
                    c.boxed(badge, 0x181a21, 7);
                    c.text(
                        badge,
                        if photo.longest() >= 5120 { "5K" } else { "4K" },
                        12,
                        true,
                        if photo.longest() >= 5120 {
                            0xdaff53
                        } else {
                            0xffffff
                        },
                        true,
                    );
                    x += 40;
                }
                if photo.ratio() >= 2.3 {
                    let badge = Rect(x, r.1 + 10, 49, 22);
                    c.boxed(badge, 0x181a21, 7);
                    c.text(badge, photo.family(), 12, true, 0xffffff, true);
                }
                let fav = self.favorites.iter().any(|p| p.id == photo.id);
                let heart = Rect(r.0 + r.2 - 43, r.1 + 9, 34, 34);
                c.boxed(
                    heart,
                    if heart.has(c.mouse) {
                        0x444451
                    } else {
                        0x22242a
                    },
                    17,
                );
                c.heart(
                    heart.0 + 8,
                    heart.1 + 8,
                    fav,
                    if fav { 0xff5363 } else { 0xffffff },
                );
                if heart.1 >= top {
                    c.hits.push((heart, Favorite(index)));
                }
                let hover = hit.has(c.mouse);
                let text = photo
                    .creator
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| photo.resolution());
                let maxw = r.2 - if hover { 118 } else { 20 };
                let caption_width: i32 = text
                    .chars()
                    .map(|c| if c.is_ascii() { 7 } else { 13 })
                    .sum();
                let tag = Rect(r.0 + 9, r.1 + r.3 - 36, (caption_width + 20).min(maxw), 26);
                c.boxed(tag, 0x171920, 9);
                c.text(
                    Rect(tag.0 + 8, tag.1, tag.2 - 16, 26),
                    &text,
                    12,
                    true,
                    0xfafafa,
                    false,
                );
                if hover && tag.1 >= top {
                    c.button(
                        Rect(r.0 + r.2 - 102, tag.1 - 2, 92, 30),
                        "设为壁纸",
                        true,
                        Set(index),
                    );
                }
            }
            // 只有在视口附近才请求图片。并发上限同时约束网络连接和解码峰值。
            if !self.thumbs.contains_key(&id)
                && !self.failed.contains(&id)
                && self.pending.len() < 4
                && !self.pending.contains(&id)
            {
                let p = photo.clone();
                self.pending.insert(id.clone());
                let (w, h) = (c.px(r.2), c.px(r.3));
                self.send
                    .work(move || Event::Thumb(id, pictures::thumbnail(&p, w, h)));
            }
        }
        c.restore(state);
        self.thumbs.retain(|id, _| keep.contains(id));
        if self.photos().is_empty() {
            let label = match self.tab {
                1 => "还没有收藏的壁纸",
                2 => "还没有缓存的壁纸",
                _ if self.loading => "正在加载壁纸…",
                _ => &self.error,
            };
            c.text(
                Rect(left, top + height / 3, width, 42),
                label,
                16,
                true,
                c.p.muted,
                true,
            );
            if self.tab == 0 && !self.loading {
                c.button(
                    Rect(left + width / 2 - 56, top + height / 3 + 57, 112, 36),
                    "重新加载",
                    true,
                    Refresh,
                );
            }
        }
        self.scrollbar(c, top);
    }
    fn scrollbar(&self, c: &Canvas, top: i32) {
        if self.max_scroll == 0 {
            return;
        }
        let h = c.h - top;
        let thumb = (h * h / (self.max_scroll + h)).clamp(25, h.max(25));
        let y = top
            + (i64::from(h - thumb) * i64::from(self.offset) / i64::from(self.max_scroll)) as i32;
        c.boxed(Rect(c.w - 9, y, 4, thumb), c.p.muted, 2);
    }
    fn detail_page(&self, c: &mut Canvas) {
        let d = self.detail.as_ref().unwrap();
        c.hits.clear();
        c.boxed(Rect(0, 0, c.w, c.h), 0x090a0d, 0);
        if let Some(b) = d.image.as_ref().or_else(|| self.thumbs.get(&d.photo.id)) {
            c.image(Rect(0, 0, c.w, c.h - 86), b, false, 0);
        }
        if d.image.is_none() {
            c.text(
                Rect(0, 22, c.w, 36),
                if d.error {
                    "原图加载失败"
                } else {
                    "正在加载原图…"
                },
                14,
                true,
                0xffffff,
                true,
            );
        }
        c.button(Rect(24, 22, 80, 36), "‹  返回", false, Close);
        if d.index.is_some() && self.photos().len() > 1 {
            c.button(Rect(20, c.h / 2 - 32, 46, 46), "", false, Prev);
            c.line(38, c.h / 2 - 18, &[(9, 0), (0, 9), (9, 18)], c.p.fg);
            c.button(Rect(c.w - 66, c.h / 2 - 32, 46, 46), "", false, Next);
            c.line(c.w - 47, c.h / 2 - 18, &[(0, 0), (9, 9), (0, 18)], c.p.fg);
        }
        let y = c.h - 86;
        c.boxed(Rect(0, y, c.w, 86), c.p.sidebar, 0);
        c.text(
            Rect(28, y + 10, c.w - 495, 32),
            d.photo.label(),
            17,
            true,
            c.p.fg,
            false,
        );
        c.text(
            Rect(28, y + 43, c.w - 495, 27),
            &format!(
                "{}    {}",
                d.photo.resolution(),
                d.photo.creator.as_deref().unwrap_or("")
            ),
            13,
            false,
            c.p.muted,
            false,
        );
        let fav = self.favorites.iter().any(|p| p.id == d.photo.id);
        if d.photo.linkable != Some(false) && d.photo.link.is_some() {
            c.button(Rect(c.w - 460, y + 24, 80, 38), "来源 ↗", false, Link);
        }
        c.button(
            Rect(c.w - 370, y + 24, 92, 38),
            if fav { "取消收藏" } else { "收藏" },
            false,
            Favorite(usize::MAX),
        );
        c.button(Rect(c.w - 268, y + 24, 102, 38), "保存原图", false, Save);
        c.button(
            Rect(c.w - 156, y + 24, 130, 38),
            if self.working {
                "处理中…"
            } else {
                "设为桌面壁纸"
            },
            true,
            Set(usize::MAX),
        );
    }
    fn settings_page(&mut self, c: &mut Canvas, left: i32, width: i32) {
        let s = &self.settings;
        let p = c.p;
        let top = 76;
        self.max_scroll = (top + 15 * 58 + 57 - c.h).max(0);
        self.offset = self.offset.clamp(0, self.max_scroll);
        let state = c.clip(Rect(left, top, width, c.h - top));
        let right = left + width - 16;
        let mut y = top - self.offset;
        let mut row =
            |c: &mut Canvas, title: &str, desc: &str, buttons: Vec<(String, bool, Action)>| {
                if y + 54 > top && y < c.h {
                    c.boxed(Rect(left, y, width, 54), p.panel, 12);
                    let mut x = right;
                    for (label, selected, action) in buttons.into_iter().rev() {
                        if matches!(action, Sync | Auto | Multi | Startup) {
                            x -= 48;
                            let r = Rect(x, y + 14, 48, 26);
                            c.boxed(r, if selected { p.accent } else { p.line }, 13);
                            c.boxed(
                                Rect(x + if selected { 25 } else { 3 }, y + 17, 20, 20),
                                if selected { p.ink } else { p.muted },
                                10,
                            );
                            if r.1 >= top {
                                c.hits.push((r.inset(-4), action));
                            }
                            continue;
                        }
                        let w = (label.chars().count() as i32 * 14 + 24).max(66);
                        x -= w;
                        let r = Rect(x, y + 10, w, 34);
                        c.boxed(r, if selected { p.accent } else { p.hover }, 17);
                        c.text(
                            r,
                            &label,
                            13,
                            true,
                            if selected { p.ink } else { p.fg },
                            true,
                        );
                        if r.1 >= top {
                            c.hits.push((r, action));
                        }
                        x -= 7;
                    }
                    let available = x - left - 24;
                    if desc.is_empty() {
                        c.text(
                            Rect(left + 18, y, available, 54),
                            title,
                            14,
                            true,
                            p.fg,
                            false,
                        );
                    } else {
                        c.text(
                            Rect(left + 18, y + 4, available, 24),
                            title,
                            14,
                            true,
                            p.fg,
                            false,
                        );
                        c.text(
                            Rect(left + 18, y + 27, available, 22),
                            desc,
                            12,
                            false,
                            p.muted,
                            false,
                        );
                    }
                }
                y += 58;
            };
        let toggle = |b, a| vec![(if b { "已开启" } else { "已关闭" }.to_string(), b, a)];
        row(
            c,
            "外观",
            "",
            ["跟随系统", "浅色", "深色"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    (
                        name.to_string(),
                        s.appearance == ["system", "light", "dark"][i],
                        Appearance(i),
                    )
                })
                .collect(),
        );
        row(
            c,
            "壁纸主题色",
            &format!("#{:06X}", p.accent),
            vec![("重新提取".into(), false, Extract)],
        );
        row(
            c,
            "同步 Windows 主题色",
            "关闭后恢复原系统配色",
            toggle(s.sync_system_accent, Sync),
        );
        row(
            c,
            "随机来源",
            "",
            vec![
                (
                    "在线图库".into(),
                    s.random_source != "favorites",
                    RandomSource(false),
                ),
                (
                    "我的收藏".into(),
                    s.random_source == "favorites",
                    RandomSource(true),
                ),
            ],
        );
        let sources = if s.auto_sources.is_some() {
            format!("独立混搭 · {} 个图库", s.rotation_filter().sources().len())
        } else {
            "跟随发现页".into()
        };
        row(
            c,
            "轮换图库",
            if s.random_source == "favorites" {
                "当前仅使用收藏"
            } else {
                &sources
            },
            vec![("选择图库".into(), false, Sources(true))],
        );
        let status = if s.auto_change_paused {
            "已暂停".to_string()
        } else if let Some(left) = s.delay(chrono::Utc::now().timestamp()) {
            format!(
                "预计下次更换 {}",
                (chrono::Local::now() + left).format("%H:%M")
            )
        } else {
            "已关闭".into()
        };
        row(
            c,
            "定时换壁纸",
            &status,
            toggle(s.auto_change.enabled, Auto),
        );
        row(
            c,
            "更换间隔",
            "",
            vec![(
                format!("{}  ▾", period(s.auto_change.interval_minutes)),
                false,
                Interval,
            )],
        );
        row(
            c,
            "轮换比例",
            "超宽屏自动匹配 21:9 或 32:9",
            FORMATS
                .iter()
                .enumerate()
                .map(|(i, (key, name))| {
                    (
                        name.to_string(),
                        s.auto_change.orientation == *key,
                        RotationFormat(i),
                    )
                })
                .collect(),
        );
        row(
            c,
            "多屏统一壁纸",
            "",
            toggle(s.auto_change.multi_monitor_single, Multi),
        );
        row(
            c,
            "开机自启",
            "登录后只启动轻量托盘，按需打开窗口",
            toggle(s.auto_start, Startup),
        );
        row(
            c,
            "轮换控制",
            "",
            vec![
                (
                    if s.auto_change_paused {
                        "恢复轮换"
                    } else {
                        "暂停轮换"
                    }
                    .into(),
                    false,
                    Pause,
                ),
                (
                    if self.rotating {
                        "更换中…"
                    } else {
                        "立即换一张"
                    }
                    .into(),
                    true,
                    Now,
                ),
            ],
        );
        row(
            c,
            "缓存位置",
            &s.root().display().to_string(),
            vec![
                ("恢复默认".into(), false, ResetCache),
                ("更改目录".into(), false, MoveCache),
            ],
        );
        row(
            c,
            "图片缓存",
            &format!(
                "{} 张原图 · {:.1} MiB",
                self.cache.len(),
                self.cache_size as f64 / 1048576.0
            ),
            vec![
                ("查看缓存".into(), false, Tab(2)),
                ("清除缓存".into(), false, ClearCache),
            ],
        );
        row(
            c,
            "我的收藏",
            &format!("{} 张", self.favorites.len()),
            vec![
                ("查看收藏".into(), false, Tab(1)),
                ("清空收藏".into(), false, ClearFavorites),
            ],
        );
        let update = if self.download.is_some() {
            "取消下载"
        } else if self.release.is_some() {
            "立即更新"
        } else {
            "检查更新"
        };
        row(
            c,
            &format!("岚屿 {} · Windows", update::VERSION),
            &self.update_status,
            vec![
                ("发布页".into(), false, ReleasePage),
                (update.into(), true, Update),
            ],
        );
        c.text(
            Rect(left + 12, y + 6, width - 24, 34),
            "详情页保留作品署名及来源，图片版权归原作者所有。",
            12,
            false,
            p.muted,
            false,
        );
        c.restore(state);
        self.scrollbar(c, top);
    }
    fn source_page(&self, c: &mut Canvas) {
        let picker = self.picker.as_ref().unwrap();
        let x = c.w / 2 - 222;
        let y = (c.h - 434) / 2;
        c.hits.clear();
        c.shade(Rect(0, 0, c.w, c.h), 145);
        c.boxed(Rect(x - 1, y - 1, 446, 436), c.p.line, 19);
        c.boxed(Rect(x, y, 444, 434), c.p.sidebar, 18);
        c.text(
            Rect(x + 24, y + 15, 200, 38),
            if picker.rotation {
                "轮换图库"
            } else {
                "混搭图库"
            },
            20,
            true,
            c.p.fg,
            false,
        );
        c.button(
            Rect(x + 314, y + 19, 106, 32),
            if self.probing {
                "检测中…"
            } else {
                "重新检测"
            },
            false,
            Probe,
        );
        let mut yy = y + 68;
        for (index, (id, title)) in SOURCES.iter().enumerate() {
            if self
                .available
                .as_ref()
                .is_none_or(|list| !list.contains(id))
            {
                continue;
            }
            let chosen = picker.chosen.contains(id);
            c.button(
                Rect(x + 23, yy, 398, 37),
                &format!("{}  {title}", if chosen { "✓" } else { "＋" }),
                chosen,
                Select(index),
            );
            yy += 45;
        }
        if yy == y + 68 {
            c.text(
                Rect(x, y + 118, 444, 48),
                if self.probing {
                    "正在检测预览图和原图…"
                } else {
                    "暂时没有可用图库，请重新检测"
                },
                15,
                false,
                c.p.muted,
                true,
            );
        }
        if picker.rotation {
            c.button(Rect(x + 24, y + 364, 124, 38), "跟随发现页", false, Follow);
        }
        c.button(Rect(x + 230, y + 364, 88, 38), "取消", false, Cancel);
        c.button(Rect(x + 330, y + 364, 90, 38), "应用", true, ApplySources);
    }
}
