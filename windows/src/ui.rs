mod library;
mod settings;
use crate::vault;
use library::Field;
mod view;
mod window;
use crate::{
    data::*,
    draw::{Canvas, Hits, Palette, Rect, Surface},
    gallery::{self, Page},
    layout::{self, Cell},
    log,
    pictures::{self, Bitmap},
    resident::*,
    shell,
    system::{self, wide},
    update::{self, Release},
};
use anyhow::{ensure, Result};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc,
    },
    time::{Duration, Instant},
};
pub use window::run;
use window::{browse, confirm, folder, save_path};
pub(crate) use window::{custom_menu, menu};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::Com::*,
        UI::{
            Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Tab(usize),
    Format(usize),
    Topic(usize),
    Hd,
    Latest,
    Refresh,
    ClearSearch,
    ClearFilter,
    Random,
    Sources(bool),
    Select(usize),
    ApplySources,
    Probe,
    Cancel,
    Follow,
    Open(usize),
    Favorite(usize),
    Set(usize),
    Prev,
    Next,
    Close,
    Save,
    Link,
    Appearance(usize),
    RandomSource(bool),
    Auto,
    Pause,
    Interval,
    RotationFormat(usize),
    Multi,
    Now,
    Startup,
    Sync,
    Extract,
    MoveCache,
    ResetCache,
    ClearCache,
    ClearFavorites,
    Update,
    ReleasePage,
    Batch,
    ShelfMenu,
    Similar,
    Usage,
    Organize,
    ShelfSearch,
    Cloud,
    CloseCode,
    RetryDetail,
    Import,
    PreviousWallpaper,
    Keyword,
    FineFilter,
    Smart,
    DesktopTools,
    Crop,
    DragCrop(bool, i32),
    SaveCrop(u8),
    Answer(bool),
}
use Action::*;
enum Event {
    Page(u64, u32, Result<Page>),
    Thumb(String, Result<Bitmap>),
    Detail(u64, Result<Bitmap>),
    DetailPreview(u64, Result<Bitmap>),
    Random(Result<Box<Photo>>),
    Action(Result<String>),
    Synced(bool, Result<()>),
    Similar(HashSet<String>),
    Applied(Result<()>),
    Probed(Vec<&'static str>),
    Color(system::Wallpaper, [u8; 3]),
    ColorError(String),
    Update(Result<Option<Release>>),
    Progress(u64),
    Downloaded(Result<PathBuf>),
    CacheSize(u64),
}
#[derive(Clone)]
struct SenderUi {
    hwnd: usize,
    tx: Sender<Event>,
}
impl SenderUi {
    fn send(&self, event: Event) {
        if self.tx.send(event).is_ok() {
            post(self.hwnd as HWND, READY, 0);
        }
    }
    fn work(&self, job: impl FnOnce() -> Event + Send + 'static) {
        let tx = self.clone();
        std::thread::spawn(move || tx.send(job()));
    }
}

struct Picker {
    rotation: bool,
    chosen: Vec<&'static str>,
}
struct CropDrag {
    horizontal: bool,
    overflow: i32,
    start: i32,
    initial: u8,
    position: u8,
}

struct Detail {
    drag: Option<CropDrag>,
    photo: Photo,
    index: Option<usize>,
    image: Option<Bitmap>,
    error: bool,
    loading: bool,
    deadline: Instant,
    usage: Option<String>,
}
struct Ui {
    hwnd: HWND,
    send: SenderUi,
    palette: Palette,
    settings: Settings,
    wallpaper: Option<system::Wallpaper>,
    tab: usize,
    feed: Vec<Photo>,
    favorites: Vec<Photo>,
    selection: Option<HashSet<String>>,
    shelf: String,
    shelf_photos: Vec<Photo>,
    similar: HashSet<String>,
    search: String,
    syncing: bool,
    sync_pending: Option<bool>,
    prompt: Option<library::Prompt>,
    connection: Option<crate::cloud::Config>,
    code: Option<qrcode::QrCode>,
    cache: Vec<Photo>,
    cells: Vec<Cell>,
    layout_width: i32,
    extent: i32,
    offset: i32,
    max_scroll: i32,
    feed_offset: i32,
    page: u32,
    generation: u64,
    more: bool,
    loading: bool,
    animation: u32,
    error: String,
    thumbs: HashMap<String, Bitmap>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    detail: Option<Detail>,
    detail_id: u64,
    picker: Option<Picker>,
    available: Option<Vec<&'static str>>,
    last_probe: Option<Instant>,
    probing: bool,
    working: bool,
    rotating: bool,
    toast: String,
    mouse: (i32, i32),
    hits: Hits,
    release: Option<Release>,
    update_status: String,
    checking: bool,
    download: Option<Arc<AtomicBool>>,
    cache_size: u64,
}

impl Ui {
    fn new(hwnd: HWND, send: SenderUi) -> Result<Self> {
        let s = settings()?;
        let page = s
            .start_cursor
            .as_ref()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let mut app = Self {
            hwnd,
            send,
            palette: Palette::new(system::dark(&s), [214, 255, 41]),
            settings: s,
            wallpaper: None,
            tab: 0,
            feed: vec![],
            favorites: favorites()?,
            selection: None,
            shelf: "全部".into(),
            shelf_photos: vec![],
            similar: HashSet::new(),
            search: String::new(),
            syncing: false,
            sync_pending: None,
            prompt: None,
            connection: None,
            code: None,
            cache: vec![],
            cells: vec![],
            layout_width: 0,
            extent: 0,
            offset: 0,
            max_scroll: 0,
            feed_offset: 0,
            page: 1,
            generation: 0,
            more: false,
            loading: false,
            animation: 0,
            error: String::new(),
            thumbs: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            detail: None,
            detail_id: 0,
            picker: None,
            available: None,
            last_probe: None,
            probing: false,
            working: false,
            rotating: false,
            toast: String::new(),
            mouse: (-1, -1),
            hits: vec![],
            release: None,
            update_status: String::new(),
            checking: false,
            download: None,
            cache_size: 0,
        };
        app.theme();
        app.start_page(page, false);
        app.check();
        app.start_sync(false);
        app.extract(false);
        Ok(app)
    }
    fn theme(&mut self) {
        let dark = system::dark(&self.settings);
        self.palette = Palette::new(
            dark,
            self.palette.accent.to_be_bytes()[1..].try_into().unwrap(),
        );
        let toggle = i32::from(dark);
        unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&toggle as *const i32).cast(),
                4,
            );
        }
    }
    fn extract(&mut self, force: bool) {
        // 一次系统配色广播可能触发多次激活和主题变更，只对新壁纸取色一次。
        let source = system::current_wallpaper();
        if !force && source == self.wallpaper {
            return;
        }
        self.wallpaper = source.clone();
        let sync = self.settings.sync_system_accent || force;
        let tx = self.send.clone();
        std::thread::spawn(move || {
            let rgb = source.as_ref().and_then(|s| pictures::color(&s.path).ok());
            if let (Some(wallpaper), Some(color)) = (&source, rgb) {
                tx.send(Event::Color(wallpaper.clone(), color));
            }
            if sync {
                if let Err(e) = system::sync(source.as_ref(), rgb) {
                    log(&format!("图库同步系统主题色失败：{e:#}"));
                    tx.send(Event::ColorError(e.to_string()));
                }
            }
        });
    }
    fn save(&mut self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        self.settings = change(f)?;
        tray_command(RELOAD);
        Ok(())
    }
    fn notify(&mut self, text: impl Into<String>) {
        self.toast = text.into();
        unsafe {
            SetTimer(self.hwnd, 80, 3000, None);
        }
    }
    fn check(&mut self) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.update_status = "正在检查更新…".into();
        self.send.work(|| Event::Update(update::check()));
    }
    fn photos(&self) -> &[Photo] {
        match self.tab {
            1 => &self.shelf_photos,
            2 => &self.cache,
            _ => &self.feed,
        }
    }
    fn photo(&self, index: usize) -> Option<&Photo> {
        if index == usize::MAX {
            self.detail.as_ref().map(|d| &d.photo)
        } else {
            self.photos().get(index)
        }
    }
    fn start_page(&mut self, number: u32, append: bool) {
        if append && (self.loading || !self.more) {
            return;
        }
        if !append {
            self.generation += 1;
            self.feed.clear();
            self.feed_offset = 0;
            self.offset = 0;
            self.layout_width = 0;
            self.failed.clear();
        }
        self.set_loading(true);
        self.error.clear();
        let generation = self.generation;
        let filter = self.settings.gallery.clone();
        let format = self.settings.feed_orientation.clone();
        let mut sources = filter.sources();
        if self
            .last_probe
            .is_some_and(|when| when.elapsed() < Duration::from_secs(600))
        {
            if let Some(ids) = &self.available {
                sources.retain(|id| ids.contains(id));
            }
        }
        self.send.work(move || {
            let mut n = number.clamp(1, 1_000_000);
            let mut result = gallery::online(&filter, &format, n, &sources);
            for _ in 0..3 {
                match &result {
                    Ok(batch) if batch.photos.is_empty() && batch.more => n += 1,
                    Ok(batch) if batch.photos.is_empty() && !append && n != 1 => n = 1,
                    _ => break,
                }
                result = gallery::online(&filter, &format, n, &sources);
            }
            Event::Page(generation, n, result)
        });
    }
    fn refresh_library(&mut self) {
        self.cache = cached()
            .unwrap_or_default()
            .into_iter()
            .map(|v| v.photo)
            .filter(|p| p.file(&self.settings.root(), false).is_file())
            .collect();
        if self.tab == 2 {
            self.layout_width = 0;
        }
        if self.tab == 3 {
            let root = self.settings.root();
            self.send.work(move || {
                Event::CacheSize(
                    cache_files(&root)
                        .filter_map(|p| p.metadata().ok())
                        .map(|m| m.len())
                        .sum(),
                )
            });
        }
    }
    fn open(&mut self, photo: Photo, index: Option<usize>) {
        self.detail_id += 1;
        let id = self.detail_id;
        let usage = vault::load().ok().and_then(|v| v.usage(&photo));
        let deadline = Instant::now() + Duration::from_secs(35);
        self.detail = Some(Detail {
            drag: None,
            photo: photo.clone(),
            index,
            image: None,
            error: false,
            loading: true,
            deadline,
            usage,
        });
        let preview = photo.clone();
        self.send
            .work(move || Event::DetailPreview(id, pictures::thumbnail(&preview, 1600, 900)));
        self.send.work(move || {
            Event::Detail(
                id,
                pictures::original(&photo)
                    .and_then(|file| pictures::decode(&file, 3200, 1800, false)),
            )
        });
        unsafe {
            SetTimer(self.hwnd, 82, 100, None);
        }
    }
    fn retry_detail(&mut self) -> Result<()> {
        let Some(detail) = &mut self.detail else {
            return Ok(());
        };
        detail.loading = true;
        detail.error = false;
        detail.deadline = Instant::now() + Duration::from_secs(35);
        let photo = detail.photo.clone();
        let id = self.detail_id;
        if detail.image.is_none() {
            let preview = photo.clone();
            self.send
                .work(move || Event::DetailPreview(id, pictures::thumbnail(&preview, 1600, 900)));
        }
        self.send.work(move || {
            Event::Detail(
                id,
                pictures::original(&photo)
                    .and_then(|file| pictures::decode(&file, 3200, 1800, false)),
            )
        });
        unsafe {
            SetTimer(self.hwnd, 82, 100, None);
        }
        Ok(())
    }
    fn check_detail_timeout(&mut self) {
        let finished = if let Some(detail) = &mut self.detail {
            if detail.loading && Instant::now() >= detail.deadline {
                detail.loading = false;
                detail.error = true;
                log("详情原图加载超时");
            }
            !detail.loading
        } else {
            true
        };
        if finished {
            unsafe {
                KillTimer(self.hwnd, 82);
            }
        }
    }
    fn probe(&mut self) {
        if self.probing {
            return;
        }
        self.probing = true;
        self.send.work(|| {
            let tasks: Vec<_> = SOURCES
                .iter()
                .map(|&(s, _)| std::thread::spawn(move || gallery::probe(s).then_some(s)))
                .collect();
            Event::Probed(
                tasks
                    .into_iter()
                    .filter_map(|h| h.join().ok().flatten())
                    .collect(),
            )
        });
    }
    fn task(&mut self, job: impl FnOnce() -> Result<String> + Send + 'static) {
        if self.working {
            return;
        }
        self.working = true;
        self.send.work(move || Event::Action(job()));
    }
    fn event(&mut self, event: Event) {
        match event {
            Event::Page(id, n, result) if id == self.generation => {
                self.set_loading(false);
                match result {
                    Ok(page) => {
                        let mut ids: HashSet<_> = self.feed.iter().map(|p| p.id.clone()).collect();
                        let before = self.feed.len();
                        self.feed
                            .extend(page.photos.into_iter().filter(|p| ids.insert(p.id.clone())));
                        self.page = n;
                        self.more = page.more && self.feed.len() != before;
                        if self.tab == 0 {
                            self.layout_width = 0;
                        }
                        if self.feed.is_empty() {
                            self.error = "暂无符合筛选条件的壁纸".into();
                        }
                        if before == 0 && !self.feed.is_empty() {
                            let cursor = (n > 1).then(|| n.to_string());
                            if self.settings.start_cursor != cursor {
                                match change(|s| s.start_cursor = cursor) {
                                    Ok(s) => self.settings = s,
                                    Err(e) => log(&e.to_string()),
                                }
                            }
                        }
                    }
                    Err(e) => {
                        self.more = false;
                        self.error = e.to_string();
                        if !self.feed.is_empty() {
                            self.notify(self.error.clone());
                        }
                    }
                }
            }
            Event::Thumb(id, result) => {
                self.pending.remove(&id);
                if self.tab == 3 {
                    return;
                }
                match result {
                    Ok(b) => {
                        self.thumbs.insert(id, b);
                    }
                    Err(e) => {
                        log(&format!("缩略图失败 {id}：{e}"));
                        self.failed.insert(id);
                    }
                }
            }
            Event::Detail(id, result) if id == self.detail_id => {
                if let Some(detail) = &mut self.detail {
                    detail.loading = false;
                    match result {
                        Ok(b) => {
                            detail.image = Some(b);
                            detail.error = false;
                        }
                        Err(e) => {
                            detail.error = true;
                            log(&format!("详情失败：{e}"));
                        }
                    }
                    unsafe {
                        KillTimer(self.hwnd, 82);
                    }
                }
            }
            Event::DetailPreview(id, result) if id == self.detail_id => {
                if let Some(detail) = &mut self.detail {
                    if detail.image.is_none() {
                        if let Ok(bitmap) = result {
                            detail.image = Some(bitmap);
                        }
                    }
                }
            }
            Event::Random(result) => {
                self.working = false;
                match result {
                    Ok(p) => self.open(*p, None),
                    Err(e) => self.notify(e.to_string()),
                }
            }
            Event::Similar(ids) => {
                self.working = false;
                if self.shelf == "相似" {
                    self.similar = ids;
                    if let Err(e) = self.update_shelf() {
                        self.notify(e.to_string());
                    } else {
                        self.notify(format!(
                            "本机收藏中找到 {} 张疑似相似图片",
                            self.shelf_photos.len()
                        ));
                    }
                }
            }
            Event::Synced(manual, result) => {
                self.syncing = false;
                if let Err(e) = self.update_shelf() {
                    log(&format!("更新壁纸库失败：{e}"));
                }
                match result {
                    Ok(()) if manual => self.notify("同步完成"),
                    Err(e) => {
                        log(&format!("同步失败：{e}"));
                        if manual {
                            self.notify(e.to_string())
                        }
                    }
                    _ => {}
                }
                if let Some(manual) = self.sync_pending.take() {
                    self.start_sync(manual);
                }
            }
            Event::Applied(result) => {
                self.working = false;
                match result {
                    Ok(()) => {
                        self.notify("已设为桌面壁纸");
                        self.refresh_wallpaper(true);
                        self.start_sync(false);
                    }
                    Err(e) => {
                        log(&format!("设置壁纸失败：{e:#}"));
                        self.notify(format!("设置壁纸失败：{e}"));
                    }
                }
            }
            Event::Action(result) => {
                self.working = false;
                match result {
                    Ok(message) => {
                        self.notify(message);
                        self.reload();
                        self.start_sync(false);
                        tray_command(RELOAD);
                    }
                    Err(e) => {
                        log(&format!("操作失败：{e:#}"));
                        self.notify(format!("操作失败：{e}"));
                    }
                }
            }
            Event::Probed(ids) => {
                self.probing = false;
                self.last_probe = Some(Instant::now());
                self.available = Some(ids);
            }
            Event::ColorError(error) => self.notify(format!("同步系统主题色失败：{error}")),
            Event::Color(source, rgb) if Some(&source) == self.wallpaper.as_ref() => {
                self.palette = Palette::new(system::dark(&self.settings), rgb)
            }
            Event::Update(result) => {
                self.checking = false;
                match result {
                    Ok(release) => {
                        self.update_status = release
                            .as_ref()
                            .map(|r| {
                                format!(
                                    "新版本 {} · {:.1} MiB",
                                    r.version,
                                    r.size as f64 / 1048576.0
                                )
                            })
                            .unwrap_or_else(|| "已是最新版本".into());
                        self.release = release;
                    }
                    Err(e) => {
                        log(&format!("检查更新失败：{e}"));
                        self.update_status = "检查失败，请重试或查看发布页".into();
                    }
                }
            }
            Event::Progress(p) => self.update_status = format!("正在下载 {p}%"),
            Event::Downloaded(result) => {
                let canceled = self
                    .download
                    .take()
                    .is_some_and(|c| c.load(Ordering::Relaxed));
                let result = result.and_then(|path| {
                    if canceled {
                        let _ = fs::remove_file(path);
                        anyhow::bail!("已取消更新");
                    }
                    update::install(path, crate::resident::tray_pid())
                });
                match result {
                    Ok(()) => {
                        tray_command(EXIT);
                        post(self.hwnd, WM_CLOSE, 0);
                    }
                    Err(e) => {
                        log(&format!("更新中止：{e}"));
                        self.update_status = e.to_string();
                    }
                }
            }
            Event::CacheSize(n) => self.cache_size = n,
            _ => {}
        }
    }
    fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
        unsafe {
            if loading {
                self.animation = 0;
                SetTimer(self.hwnd, 81, 70, None);
            } else {
                KillTimer(self.hwnd, 81);
            }
        }
    }
    fn reload(&mut self) {
        if let Ok(s) = settings() {
            let changed = s.gallery != self.settings.gallery;
            self.settings = s;
            if changed {
                self.start_page(1, false);
            }
        }
        self.theme();
        if let Err(e) = self.update_shelf() {
            log(&format!("读取壁纸库失败：{e}"));
        }
        if self.tab >= 2 {
            self.refresh_library();
        }
    }
    fn execute(&mut self, action: Action) -> Result<()> {
        match action {
            FineFilter => self.fine_filter()?,
            Smart => self.smart_menu()?,
            DesktopTools => self.desktop_menu()?,
            Crop => self.crop_menu()?,
            DragCrop(..) => {}
            SaveCrop(value) => {
                if let Some(detail) = &self.detail {
                    let key = format!("crop.{}", detail.photo.id);
                    self.save(|s| {
                        s.extra.insert(key, serde_json::json!(value));
                    })?;
                }
            }
            Organize => self.organize()?,
            RetryDetail => self.retry_detail()?,
            ShelfMenu => self.shelf_menu()?,
            Similar => self.scan_similar()?,
            Usage => self.show_usage()?,
            ShelfSearch => self.ask(Field::Search, &self.search.clone())?,
            Keyword => self.ask(Field::Keyword, &self.settings.gallery.keyword.clone())?,
            Answer(accept) => self.answer(accept)?,
            Import => self.import_folder(),
            Cloud => self.cloud_menu()?,
            CloseCode => self.code = None,
            PreviousWallpaper => {
                let state = vault::load()?;
                let items = state.photos(&format!("h:{}:", state.device), true);
                if let Some(photo) = items.get(1) {
                    self.open(photo.clone(), None);
                    self.execute(Set(usize::MAX))?;
                } else {
                    self.notify("还没有上一张壁纸")
                }
            }
            Batch => self.batch()?,
            Tab(tab) => {
                self.selection = None;
                if self.tab == 0 {
                    self.feed_offset = self.offset;
                }
                if tab == 3 {
                    self.thumbs.clear();
                }
                self.tab = tab;
                self.offset = if tab == 0 { self.feed_offset } else { 0 };
                self.layout_width = 0;
                self.failed.clear();
                if tab == 1 {
                    self.update_shelf()?;
                }
                if tab >= 2 {
                    self.refresh_library();
                }
            }
            Format(i) => {
                let page = self.page.max(1);
                self.save(|s| {
                    s.feed_orientation = FORMATS[i].0.into();
                    s.start_cursor = None;
                })?;
                self.start_page(page, false);
            }
            Topic(_) | Hd | Latest => {
                self.save(|s| {
                    match action {
                        Topic(i) => s.gallery.topic = TOPICS[i].0.into(),
                        Hd => s.gallery.high_resolution = !s.gallery.high_resolution,
                        _ => s.gallery.latest = !s.gallery.latest,
                    }
                    if matches!(action, Topic(_)) {
                        s.gallery.keyword.clear();
                    }
                    s.start_cursor = None;
                })?;
                self.start_page(1, false);
            }
            Refresh => self.start_page(
                if self.error.is_empty() {
                    fastrand::u32(1..=24)
                } else {
                    1
                },
                false,
            ),
            ClearSearch => {
                self.save(|s| {
                    s.gallery.keyword.clear();
                    s.start_cursor = None;
                })?;
                self.start_page(1, false);
            }
            ClearFilter => {
                self.save(|s| {
                    s.gallery = Filter::default();
                    s.start_cursor = None;
                })?;
                self.start_page(1, false);
            }
            Random if !self.working => {
                self.working = true;
                let s = self.settings.clone();
                self.send
                    .work(move || Event::Random(gallery::pick(&s, false, 0.0).map(Box::new)));
            }
            Sources(rotation) => {
                let source = if rotation {
                    self.settings
                        .auto_sources
                        .as_ref()
                        .unwrap_or(&self.settings.gallery.source)
                } else {
                    &self.settings.gallery.source
                };
                self.picker = Some(Picker {
                    rotation,
                    chosen: selected(source),
                });
                if self
                    .last_probe
                    .is_none_or(|v| v.elapsed() >= Duration::from_secs(600))
                {
                    self.probe();
                }
            }
            Select(i) => {
                let Some(picker) = self.picker.as_mut() else {
                    return Ok(());
                };
                let key = SOURCES[i].0;
                if picker.chosen.contains(&key) {
                    picker.chosen.retain(|id| *id != key);
                } else {
                    picker.chosen.push(key);
                }
            }
            Probe => self.probe(),
            ApplySources => {
                let Some(picker) = self.picker.as_ref() else {
                    return Ok(());
                };
                ensure!(!self.probing, "请等待检测完成");
                ensure!(
                    self.available
                        .as_ref()
                        .is_some_and(|ids| ids.iter().any(|id| picker.chosen.contains(id))),
                    "请至少选择一个可用图库"
                );
                let ids = picker.chosen.join(",");
                ensure!(!ids.is_empty(), "请至少选择一个图库");
                let rotation = picker.rotation;
                if rotation {
                    self.save(|s| s.auto_sources = Some(ids))?;
                } else {
                    self.save(|s| {
                        s.gallery.source = ids;
                        s.gallery.topic.clear();
                        s.gallery.keyword.clear();
                        s.gallery.color.clear();
                        s.start_cursor = None;
                    })?;
                    self.start_page(1, false);
                }
                self.picker = None;
            }
            Cancel => self.picker = None,
            Follow => {
                self.save(|s| s.auto_sources = None)?;
                self.picker = None;
            }
            Open(i) if self.selection.is_some() => {
                if let Some(id) = self.photos().get(i).map(|photo| photo.id.clone()) {
                    if let Some(selected) = &mut self.selection {
                        if !selected.insert(id.clone()) {
                            selected.remove(&id);
                        }
                    }
                }
            }
            Open(i) => {
                if let Some(p) = self.photos().get(i) {
                    self.open(p.clone(), Some(i));
                }
            }
            Close => {
                self.detail = None;
                self.detail_id += 1;
                if self.tab == 2 {
                    self.refresh_library();
                }
            }
            Prev | Next => {
                let len = self.photos().len();
                if let Some(index) = self
                    .detail
                    .as_ref()
                    .and_then(|d| d.index)
                    .filter(|_| len > 0)
                {
                    let i = if action == Prev {
                        (index + len - 1) % len
                    } else {
                        (index + 1) % len
                    };
                    self.open(self.photos()[i].clone(), Some(i));
                }
            }
            Favorite(i) => {
                if let Some(photo) = self.photo(i).cloned() {
                    let key = format!("f:{}", photo.id);
                    self.edit_library(|v| v.mark(key.clone(), !v.active(&key), Some(&photo), ""))?;
                    if self.tab == 1 {
                        self.layout_width = 0;
                    }
                }
            }
            Set(i) if !self.working => {
                if let Some(photo) = self.photo(i).cloned() {
                    self.working = true;
                    self.send
                        .work(move || Event::Applied(apply_selected(&photo)));
                }
            }
            Save => {
                if let Some(p) = self.photo(usize::MAX).cloned() {
                    if let Some(dest) = save_path(self.hwnd, &p) {
                        self.task(move || {
                            let file = pictures::original(&p)?;
                            if file != dest {
                                fs::copy(file, dest)?;
                            }
                            Ok("已保存原图".into())
                        });
                    }
                }
            }
            Link => {
                if let Some(link) = self.photo(usize::MAX).and_then(|p| p.link.clone()) {
                    browse(self.hwnd, &link)?;
                }
            }
            Appearance(i) => {
                self.save(|s| s.appearance = ["system", "light", "dark"][i].into())?;
                self.theme();
            }
            RandomSource(fav) => {
                self.save(|s| s.random_source = if fav { "favorites" } else { "online" }.into())?
            }
            Auto => self.save(|s| {
                s.auto_change.enabled = !s.auto_change.enabled;
                s.auto_change_paused = false;
            })?,
            Pause => self.save(|s| s.auto_change_paused = !s.auto_change_paused)?,
            Interval => {
                let options = [30, 60, 120, 240, 360, 720, 1440];
                let current = self.settings.auto_change.interval_minutes;
                let labels: Vec<_> = options.iter().map(|n| period(*n)).collect();
                if let Some(i) = menu(
                    self.hwnd,
                    &labels,
                    options.iter().position(|n| *n == current),
                ) {
                    self.save(|s| s.auto_change.interval_minutes = options[i])?;
                }
            }
            RotationFormat(i) => self.save(|s| s.auto_change.orientation = FORMATS[i].0.into())?,
            Multi => self.save(|s| {
                s.auto_change.multi_monitor_single = !s.auto_change.multi_monitor_single
            })?,
            Now if !self.rotating => {
                self.rotating = true;
                tray_command(CHANGE);
            }
            Startup => {
                let enabled = !self.settings.auto_start;
                system::startup(enabled)?;
                if let Err(e) = self.save(|s| s.auto_start = enabled) {
                    let _ = system::startup(!enabled);
                    return Err(e);
                }
            }
            Sync => {
                self.save(|s| s.sync_system_accent = !s.sync_system_accent)?;
                self.extract(true);
            }
            Extract => self.extract(true),
            MoveCache | ResetCache => {
                let path = if action == ResetCache {
                    Some(default_cache())
                } else {
                    folder(self.hwnd)
                };
                if let Some(p) = path {
                    self.task(move || {
                        move_cache(&p)?;
                        Ok("缓存目录已更新".into())
                    });
                }
            }
            ClearCache if confirm(self.hwnd, "清除已缓存的壁纸和缩略图？收藏会保留。") =>
            {
                self.thumbs.clear();
                self.task(|| {
                    clear_cache()?;
                    Ok("缓存已清除".into())
                });
            }
            ClearFavorites if confirm(self.hwnd, "确定清空全部收藏？") => {
                self.edit_library(|v| {
                    for p in v.photos("f:", true) {
                        v.mark(format!("f:{}", p.id), false, Some(&p), "");
                    }
                })?;
            }
            ReleasePage => browse(self.hwnd, update::PAGE)?,
            Update => {
                if let Some(c) = &self.download {
                    c.store(true, Ordering::Relaxed);
                    return Ok(());
                }
                if let Some(r) = self.release.clone() {
                    if confirm(
                        self.hwnd,
                        &format!("下载岚屿 {}，校验后替换当前程序并重启？", r.version),
                    ) {
                        let cancel = Arc::new(AtomicBool::new(false));
                        self.download = Some(cancel.clone());
                        let tx = self.send.clone();
                        self.send.work(move || {
                            Event::Downloaded(update::download(r, &cancel, |p| {
                                tx.send(Event::Progress(p))
                            }))
                        });
                    }
                } else {
                    self.check();
                }
            }
            _ => {}
        }
        Ok(())
    }
}
fn period(n: u32) -> String {
    if n.is_multiple_of(60) {
        format!("{} 小时", n / 60)
    } else {
        format!("{n} 分钟")
    }
}
