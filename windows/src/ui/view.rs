use super::*;
use crate::draw::mix;

pub(super) fn content_top(tab: usize) -> i32 {
    if tab <= 1 {
        146
    } else {
        92
    }
}

fn crop_position(position: u8) -> &'static str {
    match position {
        0..=12 => "最左或最上",
        13..=37 => "偏左或偏上",
        38..=62 => "居中",
        63..=87 => "偏右或偏下",
        _ => "最右或最下",
    }
}

fn filter_summary(filter: &Filter) -> String {
    let mut active = Vec::new();
    if !filter.topic.is_empty() {
        let topic = TOPICS
            .iter()
            .find(|(key, _)| *key == filter.topic)
            .map(|(_, label)| *label)
            .unwrap_or(&filter.topic);
        active.push(topic.to_owned());
    }
    if !filter.keyword.is_empty() {
        active.push(format!("关键词“{}”", filter.keyword));
    }
    if !filter.color.is_empty() {
        let color = match filter.color.as_str() {
            "000000" => "黑色",
            "ffffff" => "白色",
            "0066cc" => "蓝色",
            "339900" => "绿色",
            "cc0000" => "红色",
            "ff9900" => "橙色",
            "663399" => "紫色",
            _ => &filter.color,
        };
        active.push(color.to_owned());
    }
    if filter.fit {
        active.push("保留画面".to_owned());
    }
    if filter.native {
        active.push("无需放大".to_owned());
    }
    if filter.min_edge > 0 {
        active.push(format!("长边 ≥ {}", filter.min_edge));
    }
    if filter.high_resolution {
        active.push("4K+".to_owned());
    }
    if filter.latest {
        active.push("最新".to_owned());
    }
    active.join(" · ")
}

impl Canvas<'_> {
    pub(super) fn segments(&mut self, r: Rect, options: &[(&str, bool, Action)]) {
        let p = self.p;
        self.boxed(r, if p.dark { 0x15161a } else { 0xe9ecf0 }, 9);
        let width = (r.2 - 6) / options.len() as i32;
        for (i, &(label, selected, action)) in options.iter().enumerate() {
            let tab = Rect(r.0 + 3 + i as i32 * width, r.1 + 3, width, r.3 - 6);
            if selected {
                self.boxed(tab, if p.dark { 0x393c43 } else { 0xffffff }, 7);
            } else if tab.has(self.mouse) {
                self.boxed(tab, p.hover, 7);
            }
            self.text(
                tab,
                label,
                14,
                selected,
                if selected { p.fg } else { p.muted },
                true,
            );
            self.hits.push((tab, action));
        }
    }
}
impl Ui {
    fn batch_label(&self) -> String {
        self.selection
            .as_ref()
            .map(|items| format!("已选 {} 项 · 操作", items.len()))
            .unwrap_or_else(|| "批量管理".to_string())
    }
    pub(super) fn render(&mut self, c: &mut Canvas, maximized: bool) {
        crate::menu::set_palette(self.palette);
        if self.detail.is_some() {
            self.detail_page(c);
        } else {
            let (side, margin) = if c.w >= 1080 { (184, 32) } else { (154, 22) };
            let mut width = c.w - side - 2 * margin;
            if self.tab == 3 {
                width = width.min(960);
            }
            let left = side + (c.w - side - width) / 2;
            let top = content_top(self.tab);
            if self.tab == 3 {
                self.settings_page(c, left, width, top);
            } else {
                self.grid(c, left, top, width);
            }
            // 固定栏最后绘制，覆盖滚出视口的内容。命中范围按同一边界裁切。
            for (rect, _) in &mut *c.hits {
                if rect.1 < top {
                    rect.3 -= top - rect.1;
                    rect.1 = top;
                }
            }
            c.boxed(Rect(0, 0, c.w, top), c.p.bg, 0);
            self.navigation(c, side, left, width);
        }
        window::draw_caption(c, maximized);
        if self.picker.is_some() {
            self.source_page(c);
        }
        // 系统切换显示模式时可能短暂报告很小的客户区，等尺寸恢复再绘制换图提示。
        if self.prompt.is_some() {
            self.draw_prompt(c);
        }
        if let Some(code) = &self.code {
            c.hits.clear();
            c.overlay(Rect(0, 0, c.w, c.h), 0x08090d, 0, 160);
            let (x, y) = (c.w / 2 - 191, c.h / 2 - 222);
            c.boxed(Rect(x, y, 382, 444), c.p.panel, 18);
            c.text(
                Rect(x, y + 14, 382, 32),
                "用手机相机扫码连接",
                19,
                true,
                c.p.fg,
                true,
            );
            c.text(
                Rect(x, y + 49, 382, 22),
                "确认服务地址后，在手机上填写应用密码",
                13,
                false,
                c.p.muted,
                true,
            );
            c.boxed(Rect(x + 42, y + 81, 298, 298), 0xffffff, 12);
            let n = code.width() as i32;
            let cell = 298 / (n + 8);
            let offset = 149 - cell * n / 2;
            for row in 0..n {
                for col in 0..n {
                    if code[(col as usize, row as usize)] == qrcode::Color::Dark {
                        c.boxed(
                            Rect(
                                x + 42 + offset + col * cell,
                                y + 81 + offset + row * cell,
                                cell,
                                cell,
                            ),
                            0x000000,
                            0,
                        );
                    }
                }
            }
            c.button(Rect(x + 131, y + 392, 120, 36), "完成", true, CloseCode);
        }
        if !self.toast.is_empty() && c.w >= 250 {
            let width = (self.toast.chars().count() as i32 * 15 + 44).clamp(180, c.w - 70);
            let r = Rect((c.w - width) / 2, c.h - 70, width, 42);
            c.boxed(r, c.p.fg, 10);
            c.text(r.inset(7), &self.toast, 14, false, c.p.bg, true);
        }
    }
    fn navigation(&self, c: &mut Canvas, side: i32, left: i32, width: i32) {
        let p = c.p;
        c.gradient(
            Rect(0, 0, side, c.h),
            0,
            mix(p.sidebar, p.accent, if p.dark { 5 } else { 7 }),
            p.sidebar,
        );
        c.boxed(Rect(side - 1, 0, 1, c.h), p.line, 0);
        c.logo(Rect(24, 34, 40, 40));
        c.text(Rect(76, 32, side - 80, 44), "岚屿", 23, true, p.fg, false);
        let names = ["发现", "壁纸库", "已缓存", "设置"];
        for (index, title) in names.iter().enumerate() {
            let y = if index == 3 {
                c.h - 68
            } else {
                108 + index as i32 * 51
            };
            let r = Rect(12, y, side - 24, 43);
            let selected = self.tab == index;
            let bg = if selected {
                p.tint
            } else if r.has(c.mouse) {
                p.hover
            } else {
                p.sidebar
            };
            if selected || r.has(c.mouse) {
                c.boxed(r, bg, 10);
            }
            let fg = if selected || r.has(c.mouse) {
                p.fg
            } else {
                p.muted
            };
            let icon = if selected && p.dark { p.active } else { fg };
            c.nav(28, y + 12, index, icon, bg);
            c.text(Rect(60, y, side - 72, 43), title, 15, selected, fg, false);
            if index == 3 && self.release.is_some() {
                c.boxed(Rect(side - 36, y + 18, 8, 8), p.active, 4);
            }
            c.hits.push((r, Tab(index)));
        }
        c.text(
            Rect(left, 35, 128, 44),
            names[self.tab],
            27,
            true,
            p.fg,
            false,
        );
        if self.tab == 0 {
            let orientation = &self.settings.feed_orientation;
            let formats = std::array::from_fn::<_, 4, _>(|i| {
                (FORMATS[i].1, orientation == FORMATS[i].0, Format(i))
            });
            let segment_width = (width - 527).clamp(210, 270);
            c.segments(Rect(left + 85, 40, segment_width, 38), &formats);
            let right = left + width;
            c.button(
                Rect(right - 430, 42, 104, 36),
                &self.batch_label(),
                self.selection.is_some(),
                Batch,
            );
            c.button(
                Rect(right - 318, 42, 92, 36),
                if self.loading && !self.settings.gallery.keyword.is_empty() {
                    "搜索中…"
                } else {
                    "搜索"
                },
                !self.settings.gallery.keyword.is_empty(),
                Keyword,
            );
            c.button(Rect(right - 216, 42, 94, 36), "换一批", false, Refresh);
            c.button(
                Rect(right - 112, 42, 112, 36),
                if self.working {
                    "加载中…"
                } else {
                    "随机看看"
                },
                true,
                Random,
            );
            let filter = &self.settings.gallery;
            let step = ((width - 323) / 8).clamp(48, 64);
            c.button(
                Rect(right - 317, 96, 67, 33),
                "筛选",
                filter.fit || filter.native || filter.min_edge > 0 || !filter.color.is_empty(),
                FineFilter,
            );
            for (i, (key, label)) in TOPICS.iter().enumerate() {
                let tab = Rect(left + i as i32 * step - 9, 96, 48, 32);
                let chosen = filter.topic == *key;
                if tab.has(c.mouse) {
                    c.boxed(tab, p.hover, 7);
                }
                c.text(
                    tab,
                    label,
                    15,
                    chosen,
                    if chosen || tab.has(c.mouse) {
                        p.fg
                    } else {
                        p.muted
                    },
                    true,
                );
                if chosen {
                    c.boxed(Rect(tab.0 + 12, 130, 24, 3), p.active, 2);
                }
                c.hits.push((tab, Topic(i)));
            }
            let sources_label = if !filter.topic.is_empty()
                || !filter.keyword.is_empty()
                || !filter.color.is_empty()
            {
                "主题图库".to_owned()
            } else {
                format!("混搭图库  {}", selected(&filter.source).len())
            };
            c.button(
                Rect(right - 242, 96, 116, 33),
                &sources_label,
                false,
                Sources(false),
            );
            c.button(
                Rect(right - 118, 96, 55, 33),
                "4K+",
                filter.high_resolution,
                Hd,
            );
            c.button(Rect(right - 55, 96, 55, 33), "最新", filter.latest, Latest);
        } else if self.tab == 3 {
            let right = left + width;
            c.button(Rect(right - 324, 42, 100, 36), "轮换方案", false, Smart);
            c.button(
                Rect(right - 214, 42, 102, 36),
                "桌面工具",
                false,
                DesktopTools,
            );
            c.button(Rect(right - 102, 42, 102, 36), "云端同步", false, Cloud);
        } else if self.tab == 1 {
            let right = left + width;
            c.button(Rect(left + 92, 42, 138, 36), &self.shelf, false, ShelfMenu);
            c.button(
                Rect(right - 216, 42, 104, 36),
                &self.batch_label(),
                self.selection.is_some(),
                Batch,
            );
            c.button(
                Rect(right - 104, 42, 104, 36),
                if self.syncing {
                    "同步中…"
                } else {
                    "云端同步"
                },
                false,
                Cloud,
            );
            c.text(
                Rect(left, 94, 240, 36),
                &format!("共 {} 张壁纸", self.photos().len()),
                14,
                false,
                p.muted,
                false,
            );
            if self.shelf == "历史" {
                c.button(
                    Rect(right - 418, 94, 78, 36),
                    "上一张",
                    false,
                    PreviousWallpaper,
                );
            }
            c.button(
                Rect(right - 332, 94, 88, 36),
                if self.shelf == "相似" && self.working {
                    "筛查中…"
                } else {
                    "相似筛查"
                },
                self.shelf == "相似",
                Similar,
            );
            c.button(Rect(right - 236, 94, 88, 36), "使用统计", false, Usage);
            c.button(Rect(right - 140, 94, 66, 36), "导入", false, Import);
            c.button(
                Rect(right - 66, 94, 66, 36),
                "筛选",
                !self.search.is_empty(),
                ShelfSearch,
            );
        } else if self.tab == 2 {
            let right = left + width;
            c.button(
                Rect(right - 104, 42, 104, 36),
                &self.batch_label(),
                self.selection.is_some(),
                Batch,
            );
            c.text(
                Rect(left + 100, 43, 220, 36),
                &format!("{} 张壁纸", self.photos().len()),
                14,
                false,
                p.muted,
                false,
            );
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
                if let Some(selection) = self.selection.as_ref() {
                    if selection.contains(&id) {
                        c.overlay(r, 0x090a10, 14, 104);
                        let check = Rect(r.0 + r.2 - 38, r.1 + 10, 26, 26);
                        c.boxed(check, c.p.active, 13);
                        c.line(check.0, check.1, &[(6, 13), (11, 18), (20, 8)], c.p.ink);
                    }
                }
                let hover = self.selection.is_none() && hit.has(c.mouse);
                let fav = self.favorites.iter().any(|p| p.id == photo.id);
                let quality = match photo.longest() {
                    5120.. => "5K",
                    3840.. => "4K",
                    _ => "",
                };
                let format = if photo.ratio() >= 2.3 {
                    photo.family()
                } else {
                    ""
                };
                let label = [quality, format]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                if !label.is_empty() {
                    let width = if quality.is_empty() || format.is_empty() {
                        47
                    } else {
                        86
                    };
                    let badge = Rect(r.0 + 11, r.1 + 11, width, 23);
                    c.overlay(badge, 0x090b10, 6, 155);
                    c.text(badge, &label, 12, true, 0xffffff, true);
                }
                if self.selection.is_none() && (fav || hover) {
                    let heart = Rect(r.0 + r.2 - 44, r.1 + 9, 34, 34);
                    c.overlay(
                        heart,
                        0x101116,
                        17,
                        if heart.has(c.mouse) { 210 } else { 140 },
                    );
                    c.heart(
                        heart.0 + 8,
                        heart.1 + 8,
                        fav,
                        if fav { 0xff6576 } else { 0xffffff },
                    );
                    c.hits.push((heart, Favorite(index)));
                }
                if hover {
                    let y = r.1 + r.3 - 48;
                    let area = Rect(r.0 + 9, y + 5, r.2 - 116, 32);
                    let caption = photo
                        .creator
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .or_else(|| photo.heading.as_deref().filter(|s| !s.is_empty()))
                        .map(str::to_owned)
                        .unwrap_or_else(|| photo.resolution());
                    let w = caption
                        .chars()
                        .map(|ch| if ch.is_ascii() { 8 } else { 14 })
                        .sum::<i32>()
                        + 22;
                    let tag = Rect(area.0, area.1, w.min(area.2), area.3);
                    c.overlay(tag, 0x090b10, 8, 168);
                    c.text(
                        Rect(tag.0 + 9, tag.1, tag.2 - 18, tag.3),
                        &caption,
                        13,
                        false,
                        0xffffff,
                        false,
                    );
                    c.button(
                        Rect(r.0 + r.2 - 98, y + 5, 88, 32),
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
        self.thumbs.retain(|id, _| keep.contains(id));
        if self.photos().is_empty() {
            let empty_library = self.tab == 1
                && self.shelf == "全部"
                && self.favorites.is_empty()
                && self.search.is_empty();
            let strong_filter = !self.settings.gallery.topic.is_empty()
                || !self.settings.gallery.keyword.is_empty()
                || !self.settings.gallery.color.is_empty()
                || self.settings.gallery.fit
                || self.settings.gallery.native
                || self.settings.gallery.min_edge > 0;
            let no_results = self.error == "暂无符合筛选条件的壁纸";
            let empty_search = self.tab == 0
                && !self.loading
                && no_results
                && !self.settings.gallery.keyword.is_empty();
            let only_search = empty_search
                && self.settings.gallery.topic.is_empty()
                && self.settings.gallery.color.is_empty()
                && !self.settings.gallery.fit
                && !self.settings.gallery.native
                && self.settings.gallery.min_edge == 0;
            let empty_filter = self.tab == 0
                && !self.loading
                && !only_search
                && no_results
                && (strong_filter
                    || self.settings.gallery.high_resolution
                    || self.settings.gallery.latest);
            let filter_text = filter_summary(&self.settings.gallery);
            let label = if empty_library {
                "还没有收藏的壁纸".to_owned()
            } else if only_search {
                format!("没有找到“{}”的壁纸", self.settings.gallery.keyword)
            } else if empty_filter {
                "没有符合当前筛选条件的壁纸".to_owned()
            } else {
                match self.tab {
                    1 if self.shelf == "相似" && self.working => {
                        "正在检查本机已有图片的收藏…".to_owned()
                    }
                    1 if self.shelf == "相似" => "未找到疑似相似的收藏".to_owned(),
                    1 => "这里还没有匹配的壁纸".to_owned(),
                    2 => "还没有缓存的壁纸".to_owned(),
                    _ if self.loading => "正在加载壁纸…".to_owned(),
                    _ => self.error.clone(),
                }
            };
            if self.tab == 0 && self.loading {
                c.spinner(
                    left + width / 2,
                    top + height / 3 - 28,
                    self.animation,
                    c.p.active,
                );
            }
            c.text(
                Rect(left, top + height / 3, width, 42),
                &label,
                16,
                true,
                c.p.muted,
                true,
            );
            if empty_library {
                c.text(
                    Rect(left, top + height / 3 + 39, width, 32),
                    "在发现页点亮心形，收藏的壁纸会出现在这里",
                    13,
                    false,
                    c.p.muted,
                    true,
                );
            } else if only_search {
                c.text(
                    Rect(left, top + height / 3 + 39, width, 32),
                    "试试更换关键词，或清空搜索恢复混搭图库",
                    13,
                    false,
                    c.p.muted,
                    true,
                );
            } else if empty_filter {
                c.text(
                    Rect(left, top + height / 3 + 39, width, 32),
                    &format!("当前条件：{filter_text}"),
                    13,
                    false,
                    c.p.muted,
                    true,
                );
            }
            if only_search {
                c.button(
                    Rect(left + width / 2 - 56, top + height / 3 + 82, 112, 36),
                    "清空搜索",
                    true,
                    ClearSearch,
                );
            } else if empty_filter {
                c.button(
                    Rect(left + width / 2 - 56, top + height / 3 + 82, 112, 36),
                    "重置筛选",
                    true,
                    ClearFilter,
                );
            } else if self.tab == 0 && !self.loading {
                c.button(
                    Rect(left + width / 2 - 56, top + height / 3 + 57, 112, 36),
                    "重新加载",
                    true,
                    Refresh,
                );
            }
        }
        if self.tab == 0 && self.loading && !self.feed.is_empty() {
            let pill = Rect(c.w / 2 - 88, c.h - 68, 176, 42);
            let shadow = if c.p.dark { 70 } else { 24 };
            c.overlay(
                Rect(pill.0 - 2, pill.1 + 3, pill.2 + 4, pill.3 + 4),
                0x000000,
                23,
                shadow,
            );
            c.boxed(pill, mix(c.p.panel, c.p.bg, 18), 21);
            c.overlay(pill, c.p.fg, 21, 10);
            c.spinner(pill.0 + 28, pill.1 + 21, self.animation, c.p.active);
            c.text(
                Rect(pill.0 + 46, pill.1, pill.2 - 54, pill.3),
                "正在加载更多…",
                13,
                false,
                c.p.fg,
                false,
            );
        }
        self.scrollbar(c, top);
    }
    pub(super) fn scrollbar(&self, c: &mut Canvas, top: i32) {
        if self.max_scroll == 0 {
            return;
        }
        let h = c.h - top;
        let thumb = (h * h / (self.max_scroll + h)).clamp(25, h.max(25));
        let y = top
            + (i64::from(h - thumb) * i64::from(self.offset) / i64::from(self.max_scroll)) as i32;
        c.boxed(Rect(c.w - 10, y, 4, thumb), mix(c.p.bg, c.p.fg, 26), 2);
    }
    fn detail_page(&self, c: &mut Canvas) {
        let d = self.detail.as_ref().unwrap();
        c.hits.clear();
        c.boxed(Rect(0, 0, c.w, c.h), c.p.bg, 0);
        if let Some(b) = d.image.as_ref().or_else(|| self.thumbs.get(&d.photo.id)) {
            let area = Rect(24, 64, c.w - 48, c.h - 164);
            if let Some(pos) = self
                .settings
                .extra
                .get(&format!("crop.{}", d.photo.id))
                .and_then(|n| n.as_u64())
            {
                let (sw, sh) = display_size();
                let scale = (area.2 as f64 / sw as f64).min(area.3 as f64 / sh as f64);
                let w = (sw as f64 * scale) as i32;
                let h = (sh as f64 * scale) as i32;
                let screen = Rect((c.w - w) / 2, area.1 + (area.3 - h) / 2, w, h);
                let pos = d
                    .drag
                    .as_ref()
                    .map(|v| v.position)
                    .unwrap_or(pos.min(100) as u8);
                let factor = (w as f64 / b.width as f64).max(h as f64 / b.height as f64);
                let dx = (b.width as f64 * factor).round() as i32 - w;
                let dy = (b.height as f64 * factor).round() as i32 - h;
                if dx.max(dy) > 1 {
                    c.hits.push((screen, DragCrop(dx > dy, dx.max(dy))));
                }
                c.focus_image(screen, b, true, 12, pos as f32 / 100.);
                c.overlay(
                    screen,
                    0x000000,
                    12,
                    (u32::from(self.settings.dim) * 255 / 100).min(255) as u8,
                );
                c.overlay(Rect(screen.0, screen.1 + h - 34, w, 34), 0x181a1d, 9, 199);
                c.text(
                    Rect(screen.0, screen.1 + h - 34, w, 34),
                    &if dx.max(dy) > 1 {
                        format!("拖动调整构图   ·   {}", crop_position(pos))
                    } else {
                        "桌面预览".into()
                    },
                    13,
                    false,
                    0xffffff,
                    true,
                );
            } else {
                c.image(area, b, false, 12);
            }
        }
        let status = if d.loading {
            Some(if d.image.is_some() {
                "正在加载高清原图…"
            } else {
                "正在加载预览…"
            })
        } else if d.error {
            Some(if d.image.is_some() {
                "高清原图加载失败"
            } else {
                "图片加载失败"
            })
        } else {
            None
        };
        if let Some(status) = status {
            if d.error && !d.loading {
                c.button(Rect(412, 13, 78, 36), "重试", false, RetryDetail);
            }
            if d.loading {
                c.spinner(424, 31, self.animation, c.p.active);
            }
            c.text(
                if d.loading {
                    Rect(448, 13, c.w - 600, 36)
                } else if d.error {
                    Rect(500, 13, c.w - 652, 36)
                } else {
                    Rect(412, 13, c.w - 564, 36)
                },
                status,
                14,
                true,
                c.p.muted,
                true,
            );
        }
        c.button(Rect(124, 13, 116, 36), "图片操作", false, Organize);
        c.button(Rect(254, 13, 132, 36), "构图与裁剪", false, Crop);
        let back = Rect(24, 13, 88, 36);
        if back.has(c.mouse) {
            c.boxed(back, c.p.hover, 8);
        }
        c.line(36, 25, &[(6, 0), (0, 6), (6, 12)], c.p.fg);
        c.text(Rect(52, 13, 54, 36), "返回", 15, false, c.p.fg, false);
        c.hits.push((back, Close));
        if d.index.is_some() && self.photos().len() > 1 {
            c.button(Rect(20, c.h / 2 - 32, 46, 46), "", false, Prev);
            c.line(38, c.h / 2 - 18, &[(9, 0), (0, 9), (9, 18)], c.p.fg);
            c.button(Rect(c.w - 66, c.h / 2 - 32, 46, 46), "", false, Next);
            c.line(c.w - 47, c.h / 2 - 18, &[(0, 0), (9, 9), (0, 18)], c.p.fg);
        }
        let y = c.h - 86;
        c.boxed(Rect(0, y, c.w, 86), c.p.panel, 0);
        c.text(
            Rect(28, y + 10, c.w - 495, 32),
            d.photo.label(),
            17,
            true,
            c.p.fg,
            false,
        );
        let mut metadata = format!(
            "{}    {}",
            d.photo.resolution(),
            d.photo.creator.as_deref().unwrap_or("")
        );
        if let Some(usage) = &d.usage {
            metadata.push_str("    ·    ");
            metadata.push_str(usage);
        }
        c.text(
            Rect(28, y + 43, c.w - 495, 27),
            &metadata,
            13,
            false,
            c.p.muted,
            false,
        );
        let fav = self.favorites.iter().any(|p| p.id == d.photo.id);
        if d.photo.linkable != Some(false) && d.photo.link.is_some() {
            c.button(Rect(c.w - 460, y + 24, 80, 38), "查看来源", false, Link);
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
    fn source_page(&self, c: &mut Canvas) {
        let picker = self.picker.as_ref().unwrap();
        let p = c.p;
        let count = self.available.as_ref().map_or(0, Vec::len);
        let h = 158 + count.max(2) as i32 * 48;
        let x = (c.w - 460) / 2;
        let y = (c.h - h) / 2;
        c.hits.clear();
        c.overlay(Rect(0, 0, c.w, c.h), 0x07080c, 0, 148);
        c.boxed(Rect(x - 1, y - 1, 462, h + 2), p.line, 19);
        c.boxed(Rect(x, y, 460, h), p.panel, 18);
        c.text(
            Rect(x + 26, y + 18, 205, 38),
            if picker.rotation {
                "轮换图库"
            } else {
                "混搭图库"
            },
            21,
            true,
            p.fg,
            false,
        );
        c.button(
            Rect(x + 334, y + 21, 100, 33),
            if self.probing {
                "检测中…"
            } else {
                "重新检测"
            },
            false,
            Probe,
        );
        let mut yy = y + 70;
        for (index, (id, title)) in SOURCES.iter().enumerate() {
            if self.available.as_ref().is_none_or(|ids| !ids.contains(id)) {
                continue;
            }
            let chosen = picker.chosen.contains(id);
            let r = Rect(x + 16, yy, 428, 45);
            if r.has(c.mouse) {
                c.boxed(r, p.hover, 9);
            }
            c.text(Rect(x + 28, yy, 330, 45), title, 15, false, p.fg, false);
            let check = Rect(x + 412, yy + 13, 20, 20);
            if chosen {
                c.boxed(check, p.active, 6);
                c.line(check.0, check.1, &[(5, 10), (9, 14), (16, 6)], p.ink);
            } else {
                c.boxed(check, p.muted, 6);
                c.boxed(check.inset(1), p.panel, 5);
            }
            c.hits.push((r, Select(index)));
            yy += 48;
        }
        if count == 0 {
            c.text(
                Rect(x, yy, 460, 88),
                if self.probing {
                    "正在检测预览图和原图…"
                } else {
                    "暂时没有可用图库，请重新检测"
                },
                15,
                false,
                p.muted,
                true,
            );
        }
        let footer = y + h - 61;
        c.boxed(Rect(x + 25, footer - 17, 410, 1), p.line, 0);
        if picker.rotation {
            c.button(Rect(x + 25, footer, 120, 36), "跟随发现页", false, Follow);
        }
        c.button(Rect(x + 247, footer, 88, 36), "取消", false, Cancel);
        c.button(Rect(x + 346, footer, 88, 36), "应用", true, ApplySources);
    }
}
