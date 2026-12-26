use anyhow::{bail, Context, Result};
use chrono::{DateTime, Local};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

pub const SOURCES: [(&str, &str); 6] = [
    ("photography", "精选摄影"),
    ("wallhaven", "Wallhaven"),
    ("commons", "维基精选"),
    ("nasa", "NASA"),
    ("eso", "ESO 星空"),
    ("met", "大都会艺术"),
];
pub const FORMATS: [(&str, &str); 4] = [
    ("any", "全部"),
    ("landscape", "横屏"),
    ("portrait", "竖屏"),
    ("ultrawide", "超宽屏"),
];
pub const TOPICS: [(&str, &str); 8] = [
    ("", "全部"),
    ("nature", "自然"),
    ("city", "城市"),
    ("ocean", "海洋"),
    ("space", "星空"),
    ("animals", "动物"),
    ("minimalism", "极简"),
    ("anime", "动漫"),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Filter {
    pub source: String,
    pub topic: String,
    pub keyword: String,
    pub min_edge: u32,
    pub fit: bool,
    pub native: bool,
    pub color: String,
    pub high_resolution: bool,
    pub latest: bool,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            source: "all".into(),
            topic: String::new(),
            keyword: String::new(),
            min_edge: 0,
            fit: false,
            native: false,
            color: String::new(),
            high_resolution: false,
            latest: false,
        }
    }
}
impl Filter {
    pub fn sources(&self) -> Vec<&'static str> {
        if !self.topic.is_empty() || !self.keyword.is_empty() || !self.color.is_empty() {
            return vec!["wallhaven"];
        }
        selected(&self.source)
    }
}

pub fn selected(ids: &str) -> Vec<&'static str> {
    let ids = if ids == "mixed" {
        "photography,wallhaven"
    } else {
        ids
    };
    SOURCES
        .iter()
        .map(|s| s.0)
        .filter(|s| ids == "all" || ids.split(',').any(|id| id == *s))
        .collect()
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Rotation {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub orientation: String,
    pub multi_monitor_single: bool,
}
impl Default for Rotation {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: 60,
            orientation: "any".into(),
            multi_monitor_single: true,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub random_source: String,
    pub appearance: String,
    pub auto_sources: Option<String>,
    pub gallery: Filter,
    pub feed_orientation: String,
    pub auto_change: Rotation,
    pub auto_start: bool,
    pub login_change: bool,
    pub hotkeys: bool,
    pub pause_fullscreen: bool,
    pub smart: String,
    pub avoid_days: i64,
    pub offline: bool,
    pub prefetch: bool,
    pub dim: u8,
    pub blur: bool,
    pub watch: Option<PathBuf>,
    pub monitors: std::collections::BTreeMap<String, String>,
    pub start_cursor: Option<String>,
    pub window_bounds: Option<Bounds>,
    pub last_change_at: Option<String>,
    pub history: Vec<String>,
    pub auto_change_paused: bool,
    pub cache_dir: Option<PathBuf>,
    pub sync_system_accent: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            random_source: "online".into(),
            appearance: "system".into(),
            auto_sources: None,
            gallery: Filter::default(),
            feed_orientation: "any".into(),
            auto_change: Rotation::default(),
            auto_start: false,
            hotkeys: false,
            login_change: false,
            pause_fullscreen: false,
            smart: String::new(),
            avoid_days: 0,
            offline: false,
            prefetch: false,
            dim: 0,
            blur: false,
            watch: None,
            monitors: Default::default(),
            start_cursor: None,
            window_bounds: None,
            last_change_at: None,
            history: vec![],
            auto_change_paused: false,
            cache_dir: None,
            sync_system_accent: true,
            extra: Default::default(),
        }
    }
}
impl Settings {
    pub fn rotation_filter(&self) -> Filter {
        let mut filter = self.gallery.clone();
        if let Some(source) = &self.auto_sources {
            filter.source = source.clone();
            filter.topic.clear();
            filter.keyword.clear();
            filter.color.clear();
        }
        filter
    }
    pub fn delay(&self, now: i64) -> Option<Duration> {
        if !self.auto_change.enabled || self.auto_change_paused {
            return None;
        }
        let last = self
            .last_change_at
            .as_ref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok());
        // 用上次实际成功的时刻而不是开机时刻计时。睡眠跨过多个周期也只补换一次。
        let seconds = i64::from(self.auto_change.interval_minutes.max(1)) * 60;
        let left = last
            .map(|v| v.timestamp() + seconds - now)
            .unwrap_or(0)
            .clamp(0, seconds);
        Some(Duration::from_secs(left as u64))
    }
    pub fn record_change(&mut self, id: &str) {
        self.last_change_at = Some(Local::now().to_rfc3339());
        self.history.retain(|v| v != id);
        self.history.insert(0, id.to_owned());
        self.history.truncate(50);
    }
    pub fn root(&self) -> PathBuf {
        self.cache_dir.clone().unwrap_or_else(default_cache)
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Urls {
    pub full: Option<String>,
    pub raw: Option<String>,
    pub small: Option<String>,
    pub thumb: Option<String>,
    pub wp: Option<String>,
}
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Photo {
    pub id: String,
    pub color: Option<String>,
    pub heading: Option<String>,
    pub creator: Option<String>,
    pub link: Option<String>,
    pub linkable: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub urls: Urls,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Photo {
    pub fn ratio(&self) -> f64 {
        match (self.width, self.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => w as f64 / h as f64,
            _ => 1.0,
        }
    }
    pub fn resolution(&self) -> String {
        match (self.width, self.height) {
            (Some(w), Some(h)) => format!("{w} × {h}"),
            _ => String::new(),
        }
    }
    pub fn longest(&self) -> u32 {
        self.width.max(self.height).unwrap_or(0)
    }
    pub fn label(&self) -> &str {
        self.heading
            .as_deref()
            .or(self.creator.as_deref())
            .unwrap_or("未命名壁纸")
    }
    pub fn family(&self) -> &'static str {
        if self.ratio() >= 3.0 {
            "32:9"
        } else {
            "21:9"
        }
    }
    pub fn retention(&self, sw: u32, sh: u32) -> f64 {
        let ratio = self.ratio() * f64::from(sh.max(1)) / f64::from(sw.max(1));
        ratio.min(1.0 / ratio)
    }
    pub fn fits(&self, filter: &Filter, sw: u32, sh: u32) -> bool {
        self.longest() >= filter.min_edge
            && (!filter.fit || self.retention(sw, sh) >= 0.9)
            && (!filter.native || (self.width.unwrap_or(0) >= sw && self.height.unwrap_or(0) >= sh))
    }
    pub fn matches(&self, filter: &Filter, format: &str, screen: f64) -> bool {
        let (sw, sh) = display_size();
        if !self.fits(filter, sw, sh) {
            return false;
        }
        if filter.high_resolution && self.longest() < 3840 {
            return false;
        }
        match format {
            "ultrawide" => {
                self.ratio() >= 2.3 && (screen < 2.3 || (screen >= 3.0) == (self.ratio() >= 3.0))
            }
            "landscape" => self.ratio() >= 1.0 && self.width.is_some() && self.height.is_some(),
            "portrait" => self.ratio() < 1.0,
            _ => true,
        }
    }
    pub fn source(&self) -> &'static str {
        match self.id.split('-').next().unwrap_or("") {
            "wh" => "wallhaven",
            "wiki" => "commons",
            "nasa" => "nasa",
            "met" => "met",
            "eso" => "eso",
            _ => "photography",
        }
    }
    pub fn url(&self, thumb: bool) -> Option<&str> {
        let u = &self.urls;
        let order = if thumb {
            [&u.thumb, &u.small, &u.full, &u.wp, &u.raw]
        } else {
            [&u.full, &u.wp, &u.raw, &u.small, &u.thumb]
        };
        order
            .into_iter()
            .filter_map(|v| v.as_deref())
            .find(|s| s.starts_with("https://") || s.starts_with("http://"))
    }
    pub fn file(&self, root: &Path, thumb: bool) -> PathBuf {
        let id: String = self
            .id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if thumb {
            root.join("thumbs").join(format!("{id}-thumb.jpg"))
        } else {
            root.join("wallpapers").join(format!("{id}.jpg"))
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Cached {
    pub photo: Photo,
    pub time: String,
}

pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").expect("APPDATA")).join("PaperProto")
}
pub fn default_cache() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("PaperProto")
}
pub fn lock(name: &str) -> Result<File> {
    fs::create_dir_all(home())?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(home().join(name))?;
    file.lock()?;
    Ok(file)
}
pub fn read<T: DeserializeOwned + Default>(name: &str) -> Result<T> {
    match fs::read(home().join(name)) {
        Ok(bytes) => Ok(serde_json::from_slice(
            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
        )
        .with_context(|| format!("读取 {name} 失败"))?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}
pub fn write(name: &str, value: &impl Serialize) -> Result<()> {
    let path = home().join(name);
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(value)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
pub fn settings() -> Result<Settings> {
    let mut s: Settings = read("settings.json")?;
    if s.extra.remove("portraitOnly").and_then(|v| v.as_bool()) == Some(true) {
        s.feed_orientation = "portrait".into();
    }
    if selected(&s.gallery.source).is_empty() {
        s.gallery.source = "all".into();
    }
    if s.auto_sources
        .as_ref()
        .is_some_and(|v| selected(v).is_empty())
    {
        s.auto_sources = None;
    }
    if s.auto_change.interval_minutes == 0 {
        s.auto_change.interval_minutes = 60;
    }
    if s.cache_dir.as_ref().is_some_and(|p| !p.is_absolute()) {
        s.cache_dir = None;
    }
    Ok(s)
}
// 前台、托盘和轮换任务共用同一份旧版 JSON。持锁后重读，仅修改当前操作涉及的字段。
pub fn change(f: impl FnOnce(&mut Settings)) -> Result<Settings> {
    let _guard = lock("settings.lock")?;
    let mut current = settings()?;
    f(&mut current);
    write("settings.json", &current)?;
    Ok(current)
}
pub fn favorites() -> Result<Vec<Photo>> {
    Ok(crate::vault::load()?.photos("f:", true))
}
pub fn cached() -> Result<Vec<Cached>> {
    read("cached.json")
}
pub fn remember(photo: &Photo) -> Result<()> {
    let _guard = lock("records.lock")?;
    let mut list = cached()?;
    list.retain(|e| e.photo.id != photo.id);
    list.insert(
        0,
        Cached {
            photo: photo.clone(),
            time: Local::now().to_rfc3339(),
        },
    );
    list.truncate(300);
    write("cached.json", &list)
}
pub fn prepare(root: &Path) -> Result<()> {
    for dir in ["thumbs", "wallpapers"] {
        fs::create_dir_all(root.join(dir))?;
    }
    Ok(())
}
pub fn move_cache(new: &Path) -> Result<()> {
    let _guard = lock("cache.lock")?;
    let old = settings()?.root();
    if old == new {
        return Ok(());
    }
    if new.starts_with(&old) || old.starts_with(new) {
        bail!("请选择独立的缓存目录");
    }
    prepare(new)?;
    // 跨盘先完整复制，再切换配置。失败时旧目录仍可继续使用。
    let mut moved = vec![];
    for sub in ["wallpapers", "thumbs"] {
        let source = old.join(sub);
        if !source.exists() {
            continue;
        }
        for item in fs::read_dir(source)? {
            let file = item?;
            if !file.file_type()?.is_file() || file.path().extension().is_none_or(|x| x != "jpg") {
                continue;
            }
            let dest = new.join(sub).join(file.file_name());
            if dest.exists() && fs::read(&dest)? != fs::read(file.path())? {
                bail!("目标已有不同的同名文件，请选择空目录");
            }
            if !dest.exists() {
                fs::copy(file.path(), &dest)?;
            }
            moved.push(file.path());
        }
    }
    change(|s| s.cache_dir = (new != default_cache()).then(|| new.to_owned()))?;
    #[cfg(windows)]
    crate::system::retarget(&old, new)?;
    for file in moved {
        let _ = fs::remove_file(file);
    }
    Ok(())
}
pub fn cache_files(root: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    ["wallpapers", "thumbs"]
        .into_iter()
        .flat_map(|name| {
            fs::read_dir(root.join(name))
                .into_iter()
                .flatten()
                .flatten()
        })
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jpg") && p.is_file())
}
pub fn clear_cache() -> Result<()> {
    let _guard = lock("cache.lock")?;
    let root = settings()?.root();
    for p in cache_files(&root) {
        fs::remove_file(p)?;
    }
    let _records = lock("records.lock")?;
    write("cached.json", &Vec::<Cached>::new())
}
#[cfg(windows)]
pub fn display_size() -> (u32, u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
        )
    }
}
#[cfg(not(windows))]
pub fn display_size() -> (u32, u32) {
    (1920, 1080)
}

#[test]
fn ultrawide_fit_checks_cropping_and_actual_pixels() {
    let mut f = Filter {
        fit: true,
        native: true,
        ..Default::default()
    };
    let photo = |w, h| Photo {
        width: Some(w),
        height: Some(h),
        ..Default::default()
    };
    assert!(photo(3840, 1600).fits(&f, 3440, 1440));
    assert!(!photo(3840, 2160).fits(&f, 3440, 1440));
    assert!(!photo(1720, 720).fits(&f, 3440, 1440));
    f.native = false;
    assert!(photo(1720, 720).fits(&f, 3440, 1440));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_disabled_and_history() {
        let mut s = Settings::default();
        assert_eq!(s.delay(0), None);
        s.auto_change.enabled = true;
        assert_eq!(s.delay(0), Some(Duration::ZERO));
        for n in 0..65 {
            s.record_change(&n.to_string());
        }
        s.record_change("40");
        assert_eq!(s.history.len(), 50);
        assert_eq!(s.history[0], "40");
        assert_eq!(s.history.iter().filter(|v| *v == "40").count(), 1);
        let now = DateTime::parse_from_rfc3339(s.last_change_at.as_ref().unwrap())
            .unwrap()
            .timestamp();
        assert_eq!(s.delay(now), Some(Duration::from_secs(3600)));
        s.auto_change_paused = true;
        assert_eq!(s.delay(now + 7200), None);
    }

    #[test]
    fn upgrade_and_schedule() {
        let mut s:Settings=serde_json::from_str(r#"{"autoChange":{"enabled":true,"intervalMinutes":60},"gallery":{"source":"mixed","topic":"anime"},"lastChangeAt":"2026-01-01T08:00:00+08:00","extension":123}"#).unwrap();
        let now = 1767225600;
        assert_eq!(s.delay(now + 60), Some(Duration::from_secs(3540)));
        assert_eq!(s.delay(now + 9000), Some(Duration::ZERO));
        s.auto_change_paused = true;
        assert_eq!(s.delay(now), None);
        assert_eq!(serde_json::to_value(&s).unwrap()["extension"], 123);
        s.auto_sources = Some("mixed".into());
        assert_eq!(s.rotation_filter().sources(), ["photography", "wallhaven"]);
    }
}
