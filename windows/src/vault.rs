use crate::data::{home, lock, read, selected, write, Photo, Settings, Urls};
use anyhow::{ensure, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub at: i64,
    pub by: String,
    pub on: bool,
    pub photo: Option<Photo>,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub records: BTreeMap<String, Record>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            records: BTreeMap::new(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Vault {
    pub device: String,
    pub doc: Document,
    #[serde(skip)]
    clock: i64,
}

impl Vault {
    pub fn active(&self, key: &str) -> bool {
        self.doc.records.get(key).is_some_and(|r| r.on)
    }
    pub fn rows(&self, prefix: &str, on: bool) -> Vec<(&str, &Record)> {
        let mut items: Vec<_> = self
            .doc
            .records
            .iter()
            .filter(|(k, r)| k.starts_with(prefix) && r.on == on)
            .map(|(k, r)| (k.as_str(), r))
            .collect();
        items.sort_by_key(|(_, r)| std::cmp::Reverse(r.at));
        items
    }
    pub fn photos(&self, prefix: &str, on: bool) -> Vec<Photo> {
        let mut ids = HashSet::new();
        self.rows(prefix, on)
            .into_iter()
            .filter_map(|(_, r)| r.photo.as_ref())
            .filter(|p| ids.insert(&p.id) && available(p))
            .cloned()
            .collect()
    }
    pub fn groups(&self) -> Vec<String> {
        self.rows("g:", true)
            .into_iter()
            .map(|(k, _)| k[2..].to_owned())
            .collect()
    }
    pub fn rename(&mut self, old: &str, new: Option<&str>) {
        if let Some(name) = new {
            let cover = self
                .doc
                .records
                .get(&format!("cover:{old}"))
                .map(|r| r.text.clone())
                .unwrap_or_default();
            self.mark(format!("g:{name}"), true, None, "");
            self.mark(
                format!("r:{name}"),
                self.active(&format!("r:{old}")),
                None,
                "",
            );
            self.mark(format!("cover:{name}"), true, None, &cover);
        }
        // 改名必须带上未下载的云端成员，否则下一台设备同步后会丢失分组。
        let members: Vec<_> = self
            .rows(&format!("m:{old}:"), true)
            .into_iter()
            .filter_map(|(_, r)| r.photo.clone())
            .collect();
        for photo in members {
            if let Some(name) = new {
                self.mark(format!("m:{name}:{}", photo.id), true, Some(&photo), "");
            }
            self.mark(format!("m:{old}:{}", photo.id), false, Some(&photo), "");
        }
        for prefix in ["g", "r", "cover"] {
            self.mark(format!("{prefix}:{old}"), false, None, "");
        }
    }
    pub fn blocked(&self, p: &Photo) -> bool {
        self.active(&format!("b:{}", p.id))
    }
    // 每个选中的图库至少一票，前四张未屏蔽的在线收藏各加一票，本地导入不算摄影图库。
    pub fn votes(&self, source: &str) -> usize {
        1 + self
            .doc
            .records
            .iter()
            .filter(|(key, row)| {
                key.starts_with("f:")
                    && row.on
                    && row.photo.as_ref().is_some_and(|p| {
                        !p.id.starts_with("local-") && p.source() == source && !self.blocked(p)
                    })
            })
            .take(4)
            .count()
    }
    pub fn usage(&self, photo: &Photo) -> Option<String> {
        let mut applied = 0;
        let mut outputs = 0;
        let mut duration = 0;
        let mut latest = None;
        let mut next = BTreeMap::new();
        for (_, row) in self.rows("h:", true) {
            // 只统计同一设备与屏幕上相邻两次已确认的设置，遇到快捷指令输出便中断计时。
            let key = (&row.by, row.text == "Lock");
            let end = if row.text == "output" {
                next.remove(&key)
            } else {
                next.insert(key, row.at)
            };
            if row.photo.as_ref().is_none_or(|p| p.id != photo.id) {
                continue;
            }
            latest.get_or_insert(row.at);
            if row.text == "output" {
                outputs += 1;
            } else {
                applied += 1;
                if let Some(at) = end {
                    duration += at - row.at;
                }
            }
        }
        let date = chrono::DateTime::from_timestamp_millis(latest?)?.with_timezone(&chrono::Local);
        let mut label = format!("{} · 设置 {applied} 次", date.format("%m-%d %H:%M"));
        if outputs > 0 {
            label.push_str(&format!(" · 取图 {outputs} 次"));
        }
        if duration >= 60_000 {
            label.push_str(&format!(" · 约 {} 分钟", duration / 60_000));
        }
        Some(label)
    }

    pub fn pool(&self) -> Vec<Photo> {
        let groups: Vec<_> = self
            .groups()
            .into_iter()
            .filter(|g| self.active(&format!("r:{g}")))
            .collect();
        self.photos("f:", true)
            .into_iter()
            .filter(|p| {
                !self.blocked(p)
                    && (groups.is_empty()
                        || groups
                            .iter()
                            .any(|g| self.active(&format!("m:{g}:{}", p.id))))
            })
            .collect()
    }
    pub fn mark(&mut self, key: String, on: bool, photo: Option<&Photo>, text: &str) {
        self.clock = (self.clock + 1).max(Utc::now().timestamp_millis());
        self.doc.records.insert(
            key,
            Record {
                by: self.device.clone(),
                at: self.clock,
                on,
                photo: photo.cloned(),
                text: text.to_owned(),
            },
        );
    }
    pub fn record(&mut self, p: &Photo) {
        self.mark(
            format!("h:{}:{:016x}", self.device, fastrand::u64(..)),
            true,
            Some(p),
            "applied",
        );
    }
    pub fn merge(&mut self, remote: Document) -> Result<()> {
        ensure!(remote.version == 1, "云端壁纸库版本不兼容");
        let latest = Utc::now().timestamp_millis() + 86_400_000;
        ensure!(
            remote
                .records
                .values()
                .all(|r| (0..=latest).contains(&r.at)),
            "云端时间异常"
        );
        // 逐条比较时间和设备，保留取消收藏的记录，防止旧设备再次上传。
        for (key, row) in remote.records {
            if self
                .doc
                .records
                .get(&key)
                .is_none_or(|old| (old.at, &old.by) < (row.at, &row.by))
            {
                self.clock = self.clock.max(row.at);
                self.doc.records.insert(key, row);
            }
        }
        Ok(())
    }
}

const FILE: &str = "library-v1.json";
pub fn load() -> Result<Vault> {
    if !home().join(FILE).is_file() {
        return edit(|_| {});
    }
    load_unlocked()
}
fn load_unlocked() -> Result<Vault> {
    let mut vault: Vault = read(FILE)?;
    if vault.device.is_empty() {
        vault.device = format!("{:032x}", fastrand::u128(..));
        let old: Vec<Photo> = read("favorites.json")?;
        for (i, p) in old.into_iter().rev().enumerate() {
            vault.doc.records.insert(
                format!("f:{}", p.id),
                Record {
                    at: i as i64 + 1,
                    by: vault.device.clone(),
                    on: true,
                    photo: Some(p),
                    text: String::new(),
                },
            );
        }
    }
    vault.clock = vault.doc.records.values().map(|r| r.at).max().unwrap_or(0);
    Ok(vault)
}
pub fn edit(f: impl FnOnce(&mut Vault)) -> Result<Vault> {
    let _guard = lock("library.lock")?;
    let mut vault = load_unlocked()?;
    f(&mut vault);
    let overflow: Vec<_> = vault
        .rows("h:", true)
        .into_iter()
        .skip(300)
        .map(|(k, _)| k.to_owned())
        .collect();
    for key in overflow {
        vault.doc.records.remove(&key);
    }
    write(FILE, &vault)?;
    Ok(vault)
}
pub fn imported(p: &Photo) -> Option<std::path::PathBuf> {
    let hash = p.id.strip_prefix("local-")?;
    (hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| home().join("imports").join(format!("{}.jpg", p.id)))
}
pub fn available(p: &Photo) -> bool {
    !p.id.starts_with("local-") || imported(p).is_some_and(|file| file.is_file())
}
pub fn import(path: &Path) -> Result<Photo> {
    let (w, h) = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_dimensions()?;
    ensure!(
        u64::from(w) * u64::from(h) <= 100_000_000 && path.metadata()?.len() <= 64 << 20,
        "图片过大"
    );
    let bytes = fs::read(path)?;
    let id = format!("local-{:x}", Sha256::digest(&bytes));
    let full = Some(format!("https://local.lanyu.invalid/{id}"));
    let p = Photo {
        id,
        width: Some(w),
        height: Some(h),
        heading: Some("本地图片".into()),
        urls: Urls {
            thumb: full.clone(),
            full,
            ..Default::default()
        },
        ..Default::default()
    };
    let dest = imported(&p).unwrap();
    fs::create_dir_all(home().join("imports"))?;
    if !dest.is_file() {
        let temp = dest.with_extension(format!("{:016x}.part", fastrand::u64(..)));
        fs::write(&temp, bytes)?;
        if let Err(e) = fs::rename(&temp, dest) {
            let _ = fs::remove_file(temp);
            return Err(e.into());
        }
    }
    Ok(p)
}

const MODES: [&str; 5] = ["", "time", "week", "dark", "preference"];
pub fn plan(s: &Settings) -> String {
    let f = &s.gallery;
    serde_json::json!({
        "sources":selected(&f.source).join(","),
        "rotation":s.auto_sources.as_deref().map(|v|selected(v).join(",")).unwrap_or_default(),
        "mode":MODES.iter().position(|k|*k==s.smart).unwrap_or(0),
        "days":s.avoid_days,"favorites":s.random_source=="favorites",
        "keyword":f.keyword,"color":f.color,"edge":f.min_edge,"hd":f.high_resolution,"topic":f.topic
    })
    .to_string()
}
pub fn apply_plan(s: &mut Settings, text: &str) -> Result<()> {
    let value: serde_json::Value = serde_json::from_str(text)?;
    let string = |k: &str| value[k].as_str().unwrap_or("").to_owned();
    let sources = selected(&string("sources"));
    let rotation = selected(&string("rotation"));
    let mode = value["mode"].as_u64().unwrap_or_default() as usize;
    let days = value["days"].as_i64().unwrap_or_default();
    ensure!(
        !sources.is_empty() && mode < MODES.len() && matches!(days, 0 | 7 | 30),
        "方案内容无效"
    );
    s.gallery.source = sources.join(",");
    s.auto_sources = (!rotation.is_empty()).then(|| rotation.join(","));
    s.smart = MODES[mode].into();
    s.avoid_days = days;
    s.random_source = if value["favorites"] == true {
        "favorites"
    } else {
        "online"
    }
    .into();
    s.gallery.keyword = string("keyword");
    s.gallery.topic = string("topic");
    if s.gallery.topic == "all" {
        s.gallery.topic.clear();
    }
    s.gallery.color = string("color");
    s.gallery.high_resolution = value["hd"] == true;
    s.gallery.min_edge = value["edge"].as_u64().unwrap_or_default().min(99999) as u32;
    Ok(())
}
#[test]
fn plan_does_not_replace_local_screen_or_timer() {
    let mut s = Settings {
        feed_orientation: "ultrawide".into(),
        smart: "week".into(),
        ..Default::default()
    };
    s.auto_change.interval_minutes = 360;
    let text = plan(&s);
    s.smart.clear();
    apply_plan(&mut s, &text).unwrap();
    assert_eq!(s.smart, "week");
    assert_eq!(s.auto_change.interval_minutes, 360);
    assert_eq!(s.feed_orientation, "ultrawide");
}
#[test]
fn duration_excludes_other_devices_and_unconfirmed_shortcuts() {
    let mut v = Vault::default();
    let photo = Photo {
        id: "first".into(),
        ..Default::default()
    };
    for (i, (device, action)) in [
        ("a", "Home"),
        ("b", "Home"),
        ("a", "Lock"),
        ("a", "Home"),
        ("a", "output"),
        ("a", "Home"),
    ]
    .into_iter()
    .enumerate()
    {
        v.doc.records.insert(
            format!("h:{device}:{i}"),
            Record {
                at: i as i64 * 60_000,
                by: device.into(),
                on: true,
                photo: Some(photo.clone()),
                text: action.into(),
            },
        );
    }
    let label = v.usage(&photo).unwrap();
    assert!(label.contains("设置 5 次 · 取图 1 次 · 约 3 分钟"));
}
#[test]
fn preference_keeps_new_sources_and_caps_favorites() {
    let mut v = Vault::default();
    for i in 0..7 {
        let p = Photo {
            id: format!("wh-{i}"),
            ..Default::default()
        };
        v.mark(format!("f:{}", p.id), true, Some(&p), "");
    }
    assert_eq!(v.votes("wallhaven"), 5);
    for i in 0..5 {
        v.mark(format!("b:wh-{i}"), true, None, "");
    }
    assert_eq!(v.votes("wallhaven"), 3);
    assert_eq!(v.votes("eso"), 1);
}
#[test]
fn offline_changes_merge_and_deletions_survive() {
    let mut local = Vault::default();
    let mut remote = Vault::default();
    local.mark("f:a".into(), true, None, "");
    let old = local.doc.clone();
    local.mark("f:a".into(), false, None, "");
    remote.mark("f:b".into(), true, None, "");
    remote.merge(local.doc).unwrap();
    remote.merge(old).unwrap();
    assert!(!remote.active("f:a"));
    assert!(remote.active("f:b"));
}
