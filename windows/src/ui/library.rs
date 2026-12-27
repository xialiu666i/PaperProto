use super::*;
use crate::{
    cloud,
    menu::{Menu, MenuItem},
    vault,
};

#[derive(Clone, Copy)]
pub(super) enum Field {
    Group,
    Rename,
    Plan,
    Search,
    Server,
    Account,
    Password,
    Device,
    Keyword,
    Edge,
}

pub(super) struct Prompt {
    pub edit: HWND,
    field: Field,
    label: &'static str,
    hint: &'static str,
}

impl Drop for Prompt {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.edit);
        }
    }
}

impl Ui {
    pub(super) fn ask(&mut self, field: Field, initial: &str) -> Result<()> {
        let label = match field {
            Field::Plan => "保存当前图库和轮换规则 · 方案名称",
            Field::Edge => "自定义最小长边（像素，0 表示不限）",
            Field::Group => "新建收藏夹",
            Field::Rename => "重命名收藏夹",
            Field::Search => "搜索标题、作者、分辨率或来源",
            Field::Server => "WebDAV 或岚屿服务 · HTTPS 目录地址",
            Field::Account => "同步账号",
            Field::Password => "应用密码",
            Field::Device => "本机名称",
            Field::Keyword => "搜索壁纸关键词",
        };
        let hint = match field {
            Field::Keyword => "输入主题、作者或风格，留空并确定可恢复混搭图库",
            Field::Search => "匹配标题、作者、分辨率或来源，留空显示全部",
            Field::Edge => "输入 0 表示不限制最小长边",
            _ => "",
        };
        unsafe {
            let style = WS_CHILD
                | WS_VISIBLE
                | ES_AUTOHSCROLL as u32
                | if matches!(field, Field::Password) {
                    ES_PASSWORD as u32
                } else {
                    0
                };
            let edit = CreateWindowExW(
                0,
                w!("EDIT"),
                wide(initial).as_ptr(),
                style,
                0,
                0,
                1,
                1,
                self.hwnd,
                null_mut(),
                null_mut(),
                null(),
            );
            ensure!(!edit.is_null(), "输入框创建失败");
            SendMessageW(
                edit,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                1,
            );
            SendMessageW(
                edit,
                windows_sys::Win32::UI::Controls::EM_SETSEL,
                usize::MAX,
                -1,
            );
            SetFocus(edit);
            self.prompt = Some(Prompt {
                edit,
                field,
                label,
                hint,
            });
        }
        Ok(())
    }

    pub(super) fn draw_prompt(&self, c: &mut Canvas) {
        let Some(prompt) = &self.prompt else { return };
        c.hits.clear();
        let x = (c.w - 460) / 2;
        let y = (c.h - 190) / 2;
        c.overlay(Rect(0, 0, c.w, c.h), 0x050608, 0, 158);
        c.boxed(Rect(x, y, 460, 190), c.p.panel, 16);
        c.text(
            Rect(x + 24, y + 15, 410, 36),
            prompt.label,
            16,
            true,
            c.p.fg,
            false,
        );
        let input = crate::draw::mix(c.p.panel, c.p.bg, if c.p.dark { 45 } else { 15 });
        c.overlay(Rect(x + 22, y + 56, 416, 42), c.p.fg, 10, 16);
        c.boxed(Rect(x + 23, y + 57, 414, 40), input, 9);
        unsafe {
            SetWindowPos(
                prompt.edit,
                null_mut(),
                c.px(x + 26),
                c.px(y + 60),
                c.px(408),
                c.px(34),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        if !prompt.hint.is_empty() {
            c.text(
                Rect(x + 26, y + 99, 408, 22),
                prompt.hint,
                12,
                false,
                c.p.muted,
                false,
            );
        }
        c.button(Rect(x + 239, y + 126, 90, 38), "取消", false, Answer(false));
        c.button(Rect(x + 340, y + 126, 96, 38), "确定", true, Answer(true));
    }
    pub(super) fn answer(&mut self, accept: bool) -> Result<()> {
        let Some(prompt) = self.prompt.take() else {
            return Ok(());
        };
        let mut data = vec![0u16; 4097];
        let n = unsafe { GetWindowTextW(prompt.edit, data.as_mut_ptr(), data.len() as i32) };
        let field = prompt.field;
        drop(prompt);
        unsafe {
            SetFocus(self.hwnd);
        }
        if !accept {
            self.connection = None;
            return Ok(());
        }
        let raw = String::from_utf16_lossy(&data[..n as usize]);
        let value = raw.trim();
        match field {
            Field::Rename => {
                ensure!(
                    !value.is_empty() && value.chars().count() <= 40 && !value.contains(':'),
                    "名称无效"
                );
                ensure!(!vault::load()?.active(&format!("g:{value}")), "名称已使用");
                if let Some(group) = self.shelf.strip_prefix("夹 · ").map(str::to_owned) {
                    self.shelf = format!("夹 · {value}");
                    self.edit_library(|v| v.rename(&group, Some(value)))?;
                    self.save(|s| {
                        for name in s.monitors.values_mut() {
                            if name == &group {
                                *name = value.to_owned();
                            }
                        }
                    })?;
                }
            }
            Field::Group => {
                ensure!(
                    !value.is_empty() && value.chars().count() <= 40 && !value.contains(':'),
                    "请输入 1–40 个字且不含冒号"
                );
                let photo = self.detail.as_ref().map(|d| d.photo.clone());
                self.shelf = format!("夹 · {value}");
                self.edit_library(|v| {
                    v.mark(format!("g:{value}"), true, None, "");
                    if let Some(p) = photo {
                        v.mark(format!("f:{}", p.id), true, Some(&p), "");
                        v.mark(format!("m:{value}:{}", p.id), true, Some(&p), "");
                    }
                })?;
                self.offset = 0;
            }
            Field::Search => {
                self.search = value.to_lowercase();
                self.update_shelf()?;
                self.offset = 0;
            }
            Field::Plan => {
                ensure!(
                    !value.is_empty() && value.chars().count() <= 40,
                    "请输入 1–40 个字"
                );
                let key = format!("p:{value}");
                if vault::load()?.active(&key) && !confirm(self.hwnd, "覆盖同名方案？") {
                    return Ok(());
                }
                let text = crate::vault::plan(&self.settings);
                self.edit_library(|v| v.mark(key, true, None, &text))?;
            }
            Field::Edge => {
                let edge = value
                    .parse::<u32>()
                    .map_err(|_| anyhow::anyhow!("请输入像素数"))?;
                self.save(|s| s.gallery.min_edge = edge)?;
                self.start_page(1, false);
            }
            Field::Keyword => {
                self.save(|s| {
                    s.gallery.keyword = value.to_owned();
                    s.start_cursor = None;
                })?;
                self.start_page(1, false);
            }
            Field::Server => {
                let cfg = cloud::config()?;
                self.connection = Some(cloud::Config {
                    address: value.trim_end_matches('/').to_owned(),
                    ..Default::default()
                });
                self.ask(Field::Account, &cfg.account)?;
            }
            Field::Account => {
                if let Some(c) = &mut self.connection {
                    c.account = value.into();
                }
                self.ask(Field::Device, &cloud::config()?.label)?;
            }
            Field::Device => {
                if let Some(c) = &mut self.connection {
                    c.label = if value.is_empty() {
                        "Windows".into()
                    } else {
                        value.into()
                    };
                }
                self.ask(Field::Password, "")?;
            }
            Field::Password => {
                if let Some(cfg) = self.connection.take() {
                    cfg.save(Some(&raw))?;
                    self.start_sync(true);
                }
            }
        }
        Ok(())
    }
    pub(super) fn start_sync(&mut self, manual: bool) {
        if self.syncing {
            // 同步过程中手动发送的命令，不能被后续收藏触发的自动请求降级。
            self.sync_pending = Some(manual || self.sync_pending.unwrap_or(false));
            return;
        }
        if !manual && !cloud::config().is_ok_and(|cfg| cfg.auto) {
            return;
        }
        self.syncing = true;
        self.send.work(move || Event::Synced(manual, cloud::sync()));
    }
    pub(super) fn update_shelf(&mut self) -> Result<()> {
        let v = vault::load()?;
        self.favorites = v.photos("f:", true);
        self.feed.retain(|p| !v.blocked(p));
        let mut list = match self.shelf.as_str() {
            "今日精选" => {
                use sha2::{Digest, Sha256};
                let day = chrono::Local::now().date_naive();
                let mut ids = HashSet::new();
                let mut photos: Vec<_> = self
                    .favorites
                    .iter()
                    .chain(&self.feed)
                    .filter(|p| {
                        !v.blocked(p)
                            && ids.insert(&p.id)
                            && p.matches(
                                &self.settings.gallery,
                                &self.settings.feed_orientation,
                                0.0,
                            )
                    })
                    .cloned()
                    .collect();
                photos.sort_by_cached_key(|p| Sha256::digest(format!("{day}:{}", p.id)));
                photos.truncate(12);
                photos
            }
            "相似" => self
                .favorites
                .iter()
                .filter(|p| self.similar.contains(&p.id))
                .cloned()
                .collect(),
            "待换" => v.photos(&format!("q:{}:", v.device), true),
            "常用" => {
                let mut photos = v.photos("h:", true);
                let history = v.rows("h:", true);
                photos.sort_by_cached_key(|p| {
                    std::cmp::Reverse(
                        history
                            .iter()
                            .filter(|(_, r)| r.photo.as_ref().is_some_and(|h| h.id == p.id))
                            .count(),
                    )
                });
                photos
            }
            "历史" => v.photos("h:", true),
            "屏蔽" => v.photos("b:", true),
            "最近删除" => v.photos("f:", false),
            "本地" => self
                .favorites
                .iter()
                .filter(|p| vault::imported(p).is_some())
                .cloned()
                .collect(),
            group if group.starts_with("夹 · ") => v
                .photos(&format!("m:{}:", group.trim_start_matches("夹 · ")), true)
                .into_iter()
                .filter(|p| v.active(&format!("f:{}", p.id)))
                .collect(),
            _ => self.favorites.clone(),
        };
        if !self.search.is_empty() {
            list.retain(|p| {
                format!(
                    "{} {} {} {} {}",
                    p.label(),
                    p.creator.as_deref().unwrap_or_default(),
                    p.source(),
                    p.resolution(),
                    p.id
                )
                .to_lowercase()
                .contains(&self.search)
            });
        }
        if let Some(group) = self.shelf.strip_prefix("夹 · ") {
            if let Some(cover) = v.doc.records.get(&format!("cover:{group}")) {
                list.sort_by_key(|p| p.id != cover.text);
            }
        }
        self.shelf_photos = list;
        self.layout_width = 0;
        Ok(())
    }
    pub(super) fn edit_library(&mut self, f: impl FnOnce(&mut vault::Vault)) -> Result<()> {
        vault::edit(f)?;
        self.update_shelf()?;
        self.start_sync(false);
        Ok(())
    }
    pub(super) fn shelf_menu(&mut self) -> Result<()> {
        let v = vault::load()?;
        let mut labels: Vec<String> = [
            "全部",
            "今日精选",
            "历史",
            "常用",
            "待换",
            "本地",
            "屏蔽",
            "最近删除",
        ]
        .map(String::from)
        .into();
        labels.extend(v.groups().into_iter().map(|name| format!("夹 · {name}")));
        let count = labels.len();
        labels.push("新建收藏夹…".into());
        let group = self.shelf.strip_prefix("夹 · ").map(str::to_owned);
        if let Some(g) = &group {
            labels.push(
                if v.active(&format!("r:{g}")) {
                    "移出自动轮换"
                } else {
                    "加入自动轮换"
                }
                .into(),
            );
            labels.push("重命名…".into());
            labels.push("删除分组…".into());
        }
        let Some(index) = menu(
            self.hwnd,
            &labels,
            labels.iter().position(|s| s == &self.shelf),
        ) else {
            return Ok(());
        };
        if index < count {
            self.selection = None;
            self.shelf = labels[index].clone();
            self.offset = 0;
            self.update_shelf()?;
        } else if index == count {
            self.ask(Field::Group, "")?;
        } else if let Some(g) = group {
            let key = format!("r:{g}");
            if index == count + 1 {
                let selected = !v.active(&key);
                self.edit_library(|v| v.mark(key, selected, None, ""))?;
                if selected {
                    self.save(|s| s.random_source = "favorites".into())?;
                }
            } else if index == count + 2 {
                self.ask(Field::Rename, &g)?;
            } else if confirm(self.hwnd, "删除分组并保留其中的收藏？") {
                self.shelf = "全部".into();
                self.edit_library(|v| v.rename(&g, None))?;
                self.save(|s| s.monitors.retain(|_, name| name != &g))?;
            }
        }
        Ok(())
    }
    pub(super) fn scan_similar(&mut self) -> Result<()> {
        ensure!(!self.working, "请等待上一个任务完成");
        self.working = true;
        self.selection = None;
        self.shelf = "相似".into();
        self.offset = 0;
        self.similar.clear();
        self.update_shelf()?;
        self.notify("正在检查本机已有图片的收藏…");
        let items = self.favorites.clone();
        let root = self.settings.root();
        self.send
            .work(move || Event::Similar(pictures::similar(items, &root)));
        Ok(())
    }
    pub(super) fn show_usage(&mut self) -> Result<()> {
        let v = vault::load()?;
        self.usage_menu(&v)
    }
    fn usage_menu(&mut self, v: &vault::Vault) -> Result<()> {
        let mut days = std::collections::BTreeMap::new();
        let mut authors = HashMap::new();
        let mut outputs = 0;
        let rows = v.rows("h:", true);
        for (_, row) in &rows {
            if let Some(date) = chrono::DateTime::from_timestamp_millis(row.at) {
                let day = date.with_timezone(&chrono::Local).date_naive();
                days.entry(day).or_insert_with(Vec::new).push(*row);
                if row.text == "output" {
                    outputs += 1;
                }
            }
        }
        for author in self
            .favorites
            .iter()
            .filter_map(|p| p.creator.as_deref())
            .filter(|a| !a.is_empty())
        {
            *authors.entry(author).or_insert(0) += 1;
        }
        let choices = [
            format!(
                "各日记录 · 设置 {} 次 / 快捷指令取图 {outputs} 次",
                rows.len() - outputs
            ),
            format!("按收藏作者查看 · {} 人", authors.len()),
        ];
        match menu(self.hwnd, &choices, None) {
            Some(0) => {
                ensure!(!days.is_empty(), "暂无使用记录");
                let days: Vec<_> = days.iter().rev().collect();
                let labels: Vec<_> = days
                    .iter()
                    .map(|(day, records)| format!("{day} · {} 次", records.len()))
                    .collect();
                if let Some(day) = menu(self.hwnd, &labels, None) {
                    let photos: Vec<_> = days[day]
                        .1
                        .iter()
                        .filter_map(|r| r.photo.as_ref())
                        .collect();
                    let names: Vec<_> = photos.iter().map(|p| p.label().to_owned()).collect();
                    if let Some(i) = menu(self.hwnd, &names, None) {
                        ensure!(vault::available(photos[i]), "请先同步本地原图");
                        self.open(photos[i].clone(), None);
                    }
                }
            }
            Some(1) => {
                ensure!(!authors.is_empty(), "暂无署名作者");
                let mut authors: Vec<_> = authors.into_iter().collect();
                authors.sort_by_key(|(name, n)| (std::cmp::Reverse(*n), *name));
                let labels: Vec<_> = authors
                    .iter()
                    .map(|(name, n)| format!("{name} · {n} 张"))
                    .collect();
                if let Some(i) = menu(self.hwnd, &labels, None) {
                    self.search = authors[i].0.to_lowercase();
                    self.shelf = "全部".into();
                    self.selection = None;
                    self.offset = 0;
                    self.update_shelf()?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn organize(&mut self) -> Result<()> {
        let Some(photo) = self.detail.as_ref().map(|d| d.photo.clone()) else {
            return Ok(());
        };
        let v = vault::load()?;
        let groups = v.groups();
        let mut actions = Menu::new();
        actions.push(MenuItem::new(
            0,
            if v.blocked(&photo) {
                "取消屏蔽"
            } else {
                "不感兴趣"
            },
        ));
        actions.push(MenuItem::new(1, "新建收藏夹并加入…"));
        actions.push(MenuItem::new(2, "发送到设备…"));
        actions.push(MenuItem::new(3, "查找相似壁纸"));
        actions.push(MenuItem::new(4, "备份这张原图"));
        actions.separator();
        actions.push(MenuItem::new(5, "设为指定显示器壁纸…"));
        actions.push(MenuItem::new(6, "设为收藏夹封面…"));
        actions.push(MenuItem::new(7, "查看使用统计…"));
        actions.separator();
        for (index, group) in groups.iter().enumerate() {
            actions.push(MenuItem::new(
                8 + index,
                format!(
                    "{} {group}",
                    if v.active(&format!("m:{group}:{}", photo.id))
                        && v.active(&format!("f:{}", photo.id))
                    {
                        "移出"
                    } else {
                        "加入"
                    }
                ),
            ));
        }
        match custom_menu(self.hwnd, &actions) {
            Some(0) => self.edit_library(|v| {
                v.mark(
                    format!("b:{}", photo.id),
                    !v.blocked(&photo),
                    Some(&photo),
                    "",
                )
            })?,
            Some(1) => self.ask(Field::Group, "")?,
            Some(2) => self.send_device(Some(photo))?,
            Some(3) => {
                ensure!(photo.id.starts_with("wh-"), "当前图库不支持相似搜索");
                self.execute(Close)?;
                self.execute(Tab(0))?;
                self.save(|s| {
                    s.gallery.keyword = format!("like:{}", &photo.id[3..]);
                    s.gallery.topic.clear();
                })?;
                self.start_page(1, false);
            }
            Some(4) => self.task(move || {
                let path = pictures::original(&photo)?;
                let item = vault::import(&path)?;
                vault::edit(|v| v.mark(format!("f:{}", item.id), true, Some(&item), ""))?;
                Ok("已保存本地副本，开启原图同步可上传".into())
            }),
            Some(5) => self.monitor_menu(Some(photo))?,
            Some(6) => {
                let targets: Vec<_> = groups
                    .iter()
                    .filter(|g| {
                        v.active(&format!("m:{g}:{}", photo.id))
                            && v.active(&format!("f:{}", photo.id))
                    })
                    .cloned()
                    .collect();
                ensure!(!targets.is_empty(), "先将图片加入收藏夹");
                if let Some(i) = menu(self.hwnd, &targets, None) {
                    self.edit_library(|v| {
                        v.mark(format!("cover:{}", targets[i]), true, None, &photo.id)
                    })?;
                }
            }
            Some(7) => self.usage_menu(&v)?,
            Some(i) => self.edit_library(|v| {
                let key = format!("m:{}:{}", groups[i - 8], photo.id);
                let favorite = format!("f:{}", photo.id);
                let selected = v.active(&key) && v.active(&favorite);
                if !selected {
                    v.mark(favorite, true, Some(&photo), "");
                }
                v.mark(key, !selected, Some(&photo), "");
            })?,
            None => {}
        }
        Ok(())
    }
    pub(super) fn cloud_menu(&mut self) -> Result<()> {
        ensure!(!self.syncing, "正在同步");
        let mut cfg = cloud::config()?;
        if cfg.address.is_empty() {
            return self.ask(Field::Server, "https://");
        }
        let labels = vec![
            format!("立即同步   {}", cfg.last),
            if cfg.auto {
                "关闭自动同步"
            } else {
                "开启自动同步"
            }
            .into(),
            "更换连接…".into(),
            "断开同步…".into(),
            option(cfg.images, "同步本地原图"),
            option(cfg.receive, "接收遥控 · 自建服务监听 / WebDAV 每 30 秒"),
            "我的设备…".into(),
            "手机扫码连接…".into(),
        ];
        match menu(self.hwnd, &labels, None) {
            Some(0) => self.start_sync(true),
            Some(1) => {
                cfg.auto = !cfg.auto;
                cfg.save(None)?;
                self.start_sync(false);
            }
            Some(2) => self.ask(Field::Server, &cfg.address)?,
            Some(3) if confirm(self.hwnd, "断开同步并删除本机保存的凭据？") => {
                cfg.disconnect()?;
                tray_command(RELOAD);
            }
            Some(4) => {
                cfg.images = !cfg.images;
                cfg.save(None)?;
                self.start_sync(true);
            }
            Some(5) => {
                cfg.receive = !cfg.receive;
                cfg.tag.clear();
                cfg.save(None)?;
                self.start_sync(true);
                tray_command(RELOAD);
            }
            Some(6) => self.send_device(None)?,
            Some(7) => {
                let mut url = url::Url::parse("lanyu-wallpaper://pair")?;
                url.query_pairs_mut()
                    .append_pair("server", &cfg.address)
                    .append_pair("user", &cfg.account);
                self.code = Some(
                    qrcode::QrCode::new(url.as_str().replace('+', "%20"))
                        .map_err(|_| anyhow::anyhow!("目录地址过长"))?,
                );
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn import_folder(&mut self) {
        let Some(dir) = folder(self.hwnd) else { return };
        self.task(move || {
            let mut items = Vec::new();
            for entry in fs::read_dir(dir)?.flatten() {
                if entry.file_type().is_ok_and(|k| k.is_file()) {
                    if let Ok(p) = vault::import(&entry.path()) {
                        items.push(p);
                    }
                }
            }
            ensure!(!items.is_empty(), "目录中没有可导入的图片");
            vault::edit(|v| {
                for p in &items {
                    v.mark(format!("f:{}", p.id), true, Some(p), "");
                }
            })?;
            Ok(format!("已导入 {} 张本地壁纸", items.len()))
        });
    }
}

fn option(active: bool, label: &str) -> String {
    format!("{}  {label}", if active { "✓" } else { "  " })
}

impl Ui {
    pub(super) fn fine_filter(&mut self) -> Result<()> {
        let f = &self.settings.gallery;
        let (w, h) = display_size();
        let mut choices = Menu::new();
        choices.push(MenuItem::new(0, format!("保留至少 90% 画面 · {w} × {h}")).selected(f.fit));
        choices.push(MenuItem::new(1, "原图无需放大").selected(f.native));
        choices.separator();
        let limits = [0, 2048, 3840, 5120, 7680];
        for (index, (limit, label)) in limits
            .iter()
            .zip(["不限分辨率", "2K+", "4K+", "5K+", "8K+"])
            .enumerate()
        {
            choices.push(
                MenuItem::new(2 + index, label)
                    .selected(*limit == f.min_edge && !f.high_resolution),
            );
        }
        choices.push(MenuItem::new(
            7,
            if f.min_edge == 0 {
                "自定义最小长边… 当前不限".to_owned()
            } else {
                format!("自定义最小长边… 当前 {} px", f.min_edge)
            },
        ));
        choices.separator();
        let colors = [
            ("", "不限颜色"),
            ("000000", "黑色"),
            ("ffffff", "白色"),
            ("0066cc", "蓝色"),
            ("339900", "绿色"),
            ("cc0000", "红色"),
            ("ff9900", "橙色"),
            ("663399", "紫色"),
        ];
        for (index, (value, label)) in colors.into_iter().enumerate() {
            choices.push(MenuItem::new(8 + index, label).selected(value == f.color));
        }
        choices.separator();
        let styles = [
            ("", "不限风格"),
            ("photography", "摄影"),
            ("illustration", "插画"),
            ("minimalism", "极简"),
            ("abstract", "抽象"),
            ("art", "艺术"),
            ("dark", "暗色"),
            ("light", "亮色"),
            ("low light", "低亮度"),
        ];
        for (index, (value, label)) in styles.into_iter().enumerate() {
            choices.push(MenuItem::new(16 + index, label).selected(value == f.keyword));
        }
        let Some(i) = custom_menu(self.hwnd, &choices) else {
            return Ok(());
        };
        if i == 7 {
            return self.ask(Field::Edge, &f.min_edge.to_string());
        }
        self.save(|s| {
            let f = &mut s.gallery;
            match i {
                0 => f.fit = !f.fit,
                1 => f.native = !f.native,
                2..=6 => {
                    f.min_edge = limits[i - 2];
                    f.high_resolution = false;
                }
                8..=15 => f.color = colors[i - 8].0.to_owned(),
                _ => f.keyword = styles[i - 16].0.to_owned(),
            }
            s.start_cursor = None;
        })?;
        self.start_page(1, false);
        Ok(())
    }
    pub(super) fn smart_menu(&mut self) -> Result<()> {
        let s = &self.settings;
        let mut choices = Menu::new();
        choices.push(MenuItem::new(0, "按已有图库轮换").selected(s.smart.is_empty()));
        choices
            .push(MenuItem::new(1, "分时 · 晨光 / 极简 / 日落 / 星空").selected(s.smart == "time"));
        choices.push(MenuItem::new(2, "工作日极简，周末自然").selected(s.smart == "week"));
        choices.push(MenuItem::new(3, "跟随系统深浅色").selected(s.smart == "dark"));
        choices.separator();
        choices.push(MenuItem::new(4, "优先避开最近 50 张").selected(s.avoid_days == 0));
        choices.push(MenuItem::new(5, "7 天内不重复").selected(s.avoid_days == 7));
        choices.push(MenuItem::new(6, "30 天内不重复").selected(s.avoid_days == 30));
        choices.separator();
        choices.push(MenuItem::new(7, "每次登录换一张").selected(s.login_change));
        choices.push(MenuItem::new(8, "游戏全屏或演示时暂停").selected(s.pause_fullscreen));
        choices.push(MenuItem::new(9, "离线时使用缓存").selected(s.offline));
        choices.push(MenuItem::new(10, "预下载下一张").selected(s.prefetch));
        choices.separator();
        choices.push(MenuItem::new(11, "轮换指定收藏夹…"));
        choices.push(MenuItem::new(12, "保存当前方案…"));
        choices.push(MenuItem::new(13, "按收藏偏好混搭").selected(s.smart == "preference"));
        choices.separator();
        let plan_start = 14;
        let vault = vault::load()?;
        let plans = vault.rows("p:", true);
        for (index, (key, _)) in plans.iter().enumerate() {
            choices.push(MenuItem::new(
                plan_start + index,
                format!("方案 · {}", &key[2..]),
            ));
        }
        let Some(i) = custom_menu(self.hwnd, &choices) else {
            return Ok(());
        };
        if i == 12 {
            return self.ask(Field::Plan, "");
        }
        if i == 13 {
            return self.save(|s| {
                s.smart = "preference".into();
                s.random_source = "online".into();
            });
        }
        if i >= plan_start {
            let (key, row) = plans[i - plan_start];
            match menu(self.hwnd, &["应用到本机".into(), "删除方案".into()], None) {
                Some(0) => {
                    let mut current = self.settings.clone();
                    crate::vault::apply_plan(&mut current, &row.text)?;
                    self.save(|s| {
                        s.gallery = current.gallery;
                        s.auto_sources = current.auto_sources;
                        s.smart = current.smart;
                        s.avoid_days = current.avoid_days;
                        s.random_source = current.random_source;
                        s.start_cursor = None;
                    })?;
                    self.start_page(1, false);
                    self.notify("已应用轮换方案");
                }
                Some(1) => self.edit_library(|v| v.mark(key.to_owned(), false, None, ""))?,
                _ => {}
            }
            return Ok(());
        }
        if i == 11 {
            self.execute(Tab(1))?;
            return self.shelf_menu();
        }
        self.save(|s| match i {
            0..=3 => {
                s.smart = ["", "time", "week", "dark"][i].into();
                if i > 0 {
                    s.random_source = "online".into();
                }
            }
            4..=6 => s.avoid_days = [0, 7, 30][i - 4],
            7 => s.login_change = !s.login_change,
            8 => s.pause_fullscreen = !s.pause_fullscreen,
            9 => s.offline = !s.offline,
            _ => s.prefetch = !s.prefetch,
        })
    }
    pub(super) fn desktop_menu(&mut self) -> Result<()> {
        let s = &self.settings;
        let mut choices = Menu::new();
        choices.push(MenuItem::new(0, "Ctrl + Alt + → / ← 切换壁纸").selected(s.hotkeys));
        choices.push(MenuItem::new(1, "柔焦模糊").selected(s.blur));
        choices.separator();
        choices.push(MenuItem::new(2, "原始亮度").selected(s.dim == 0));
        choices.push(MenuItem::new(3, "调暗 20%").selected(s.dim == 20));
        choices.push(MenuItem::new(4, "调暗 40%").selected(s.dim == 40));
        choices.separator();
        choices.push(MenuItem::new(5, "监听本地文件夹并导入…").selected(s.watch.is_some()));
        if s.watch.is_some() {
            choices.push(MenuItem::new(6, "停止监听文件夹"));
        }
        choices.push(MenuItem::new(7, "桌面右键菜单 · 下一张").selected(system::context_enabled()));
        choices.separator();
        choices.push(MenuItem::new(8, "为每台显示器分配轮换收藏夹…"));
        let Some(i) = custom_menu(self.hwnd, &choices) else {
            return Ok(());
        };
        if i == 7 {
            return system::context(!system::context_enabled());
        }
        if i == 8 {
            return self.monitor_menu(None);
        }
        if i == 5 {
            if let Some(dir) = folder(self.hwnd) {
                self.save(|s| s.watch = Some(dir))?;
            }
            return Ok(());
        }
        self.save(|s| match i {
            0 => s.hotkeys = !s.hotkeys,
            1 => s.blur = !s.blur,
            2..=4 => s.dim = (i - 2) as u8 * 20,
            _ => s.watch = None,
        })
    }
    pub(super) fn crop_menu(&mut self) -> Result<()> {
        let Some(d) = &self.detail else { return Ok(()) };
        let key = format!("crop.{}", d.photo.id);
        let selected = self
            .settings
            .extra
            .get(&key)
            .and_then(|n| n.as_u64())
            .unwrap_or(50);
        let names = [
            "最左或最上",
            "偏左或偏上",
            "居中",
            "偏右或偏下",
            "最右或最下",
            "恢复完整预览",
        ]
        .map(String::from);
        if let Some(i) = menu(self.hwnd, &names, Some(selected as usize / 25)) {
            self.save(|s| {
                if i == 5 {
                    s.extra.remove(&key);
                } else {
                    s.extra.insert(key, serde_json::json!(i * 25));
                }
            })?;
        }
        Ok(())
    }
}

impl Ui {
    fn send_device(&mut self, photo: Option<Photo>) -> Result<()> {
        let v = vault::load()?;
        let devices: Vec<_> = v
            .rows("d:", true)
            .into_iter()
            .filter(|(k, _)| k[2..] != v.device)
            .collect();
        ensure!(!devices.is_empty(), "请先在另一台设备连接同一目录并同步");
        let labels: Vec<_> = devices
            .iter()
            .map(|(_, row)| {
                format!(
                    "{}    {} 分钟前同步",
                    row.text,
                    (chrono::Utc::now().timestamp_millis() - row.at).max(0) / 60000
                )
            })
            .collect();
        let Some(i) = menu(self.hwnd, &labels, None) else {
            return Ok(());
        };
        let (key, row) = devices[i];
        let target = &key[2..];
        let can_receive = v.active(&format!("cap:{target}"));
        let mut choices = if photo.is_some() {
            vec!["加入待换队列".into()]
        } else {
            vec!["查看该设备最近壁纸".into()]
        };
        if can_receive {
            if photo.is_some() {
                choices.push("远程设置壁纸".into());
            } else {
                choices.extend(["下一张".into(), "上一张".into()]);
            }
        }
        if photo.is_none() {
            choices.push("从设备列表移除".into());
        }
        let Some(action) = menu(self.hwnd, &choices, None) else {
            return Ok(());
        };
        if photo.is_none() && action == choices.len() - 1 {
            if confirm(self.hwnd, "从列表移除？该设备再次同步后会重新出现。") {
                vault::edit(|v| v.mark(key.to_owned(), false, None, ""))?;
                self.start_sync(true);
            }
            return Ok(());
        }
        if photo.is_none() && action == 0 {
            let current = row
                .photo
                .clone()
                .ok_or_else(|| anyhow::anyhow!("设备尚未记录壁纸"))?;
            ensure!(vault::available(&current), "请先同步本地原图");
            self.open(current, None);
            return Ok(());
        }
        if photo.as_ref().is_some_and(|p| vault::imported(p).is_some()) {
            ensure!(cloud::config()?.images, "先启用本地原图同步");
        }
        let kind = if action == 0 { "q" } else { "c" };
        let text = if photo.is_some() {
            "set"
        } else if action == 1 {
            "next"
        } else {
            "previous"
        };
        vault::edit(|v| {
            v.mark(
                format!("{kind}:{target}:{:032x}", fastrand::u128(..)),
                true,
                photo.as_ref(),
                text,
            )
        })?;
        self.start_sync(true);
        Ok(())
    }
}

impl Ui {
    pub(super) fn batch(&mut self) -> Result<()> {
        let Some(selected) = &self.selection else {
            self.selection = Some(HashSet::new());
            self.notify("点选图片后，再点顶部操作");
            return Ok(());
        };
        let items: Vec<_> = self
            .photos()
            .iter()
            .filter(|p| selected.contains(&p.id))
            .cloned()
            .collect();
        let vault = vault::load()?;
        let groups = vault.groups();
        let favorite = |photo: &Photo| vault.active(&format!("f:{}", photo.id));
        let any_favorite = items.iter().any(favorite);
        let any_not_favorite = items.iter().any(|photo| !favorite(photo));
        let any_blocked = items.iter().any(|photo| vault.blocked(photo));
        let any_unblocked = items.iter().any(|photo| !vault.blocked(photo));
        let mut actions = Menu::new();
        actions.push(MenuItem::new(0, "全选"));
        actions.push(MenuItem::new(1, "结束选择"));
        actions.separator();
        if any_not_favorite {
            actions.push(MenuItem::new(2, "加入收藏"));
        }
        if any_favorite {
            actions.push(MenuItem::new(3, "移至最近删除").danger());
        }
        if any_unblocked {
            actions.push(MenuItem::new(4, "屏蔽"));
        }
        if any_blocked {
            actions.push(MenuItem::new(5, "解除屏蔽"));
        }
        actions.separator();
        actions.push(MenuItem::new(6, "批量保存到文件夹…"));
        for (index, name) in groups.iter().enumerate() {
            actions.push(MenuItem::new(7 + index, format!("移至 {name}")));
        }
        let Some(index) = custom_menu(self.hwnd, &actions) else {
            return Ok(());
        };
        if index == 0 {
            self.selection = Some(self.photos().iter().map(|p| p.id.clone()).collect());
            return Ok(());
        }
        if index == 1 {
            self.selection = None;
            return Ok(());
        }
        ensure!(!items.is_empty(), "请先选择壁纸");
        if index == 6 {
            let Some(dir) = folder(self.hwnd) else {
                return Ok(());
            };
            self.task(move || {
                let mut saved = 0;
                for photo in &items {
                    let Ok(src) = pictures::original(photo) else {
                        continue;
                    };
                    let dest = photo.file(&dir, false);
                    let Some(name) = dest.file_name() else {
                        continue;
                    };
                    let target = dir.join(name);
                    let Ok(mut from) = fs::File::open(src) else {
                        continue;
                    };
                    if let Ok(mut out) = fs::File::create_new(&target) {
                        if std::io::copy(&mut from, &mut out).is_ok() {
                            saved += 1;
                        } else {
                            drop(out);
                            let _ = fs::remove_file(target);
                        }
                    }
                }
                Ok(format!(
                    "已保存 {saved} / {} 张，跳过已存在和失败的文件",
                    items.len()
                ))
            });
        } else {
            let current = self.shelf.strip_prefix("夹 · ").map(str::to_owned);
            self.edit_library(|v| {
                for photo in &items {
                    let id = &photo.id;
                    match index {
                        2 | 3 => v.mark(format!("f:{id}"), index == 2, Some(photo), ""),
                        4 | 5 => v.mark(format!("b:{id}"), index == 4, Some(photo), ""),
                        _ => {
                            if let Some(old) = &current {
                                v.mark(format!("m:{old}:{id}"), false, Some(photo), "");
                            }
                            v.mark(format!("f:{id}"), true, Some(photo), "");
                            v.mark(
                                format!("m:{}:{id}", groups[index - 7]),
                                true,
                                Some(photo),
                                "",
                            );
                        }
                    }
                }
            })?;
        }
        self.selection = None;
        Ok(())
    }
}

impl Ui {
    fn monitor_menu(&mut self, photo: Option<Photo>) -> Result<()> {
        let displays = system::displays()?;
        let names: Vec<_> = displays
            .iter()
            .enumerate()
            .map(|(index, (id, w, h))| {
                let group = self.settings.monitors.get(id).map_or("", String::as_str);
                format!("显示器 {} · {w} × {h}  {group}", index + 1)
            })
            .collect();
        let Some(index) = menu(self.hwnd, &names, None) else {
            return Ok(());
        };
        let id = displays[index].0.clone();
        if let Some(item) = photo {
            self.task(move || {
                system::monitor_photo(&item, &id)?;
                Ok("已设置选中的显示器".into())
            });
        } else {
            let mut choices = vec!["移除轮换规则".into()];
            choices.extend(vault::load()?.groups());
            if let Some(selected) = menu(self.hwnd, &choices, None) {
                self.save(|s| {
                    if selected == 0 {
                        s.monitors.remove(&id);
                    } else {
                        s.monitors.insert(id, choices[selected].clone());
                        s.auto_change.multi_monitor_single = false;
                    }
                })?;
            }
        }
        Ok(())
    }
}
