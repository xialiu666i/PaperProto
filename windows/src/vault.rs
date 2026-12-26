use crate::data::{home, lock, read, write, Photo, Urls};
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
            .filter(|p| ids.insert(&p.id))
            .cloned()
            .collect()
    }
    pub fn groups(&self) -> Vec<String> {
        self.rows("g:", true)
            .into_iter()
            .map(|(k, _)| k[2..].to_owned())
            .collect()
    }
    pub fn blocked(&self, p: &Photo) -> bool {
        self.active(&format!("b:{}", p.id))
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
pub fn import(path: &Path) -> Result<Photo> {
    let (w, h) = image::image_dimensions(path)?;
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
