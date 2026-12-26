use crate::{data::*, log};
use anyhow::{anyhow, bail, ensure, Result};
use serde_json::{json, Value};
use std::{io::Read, sync::OnceLock, time::Duration};

pub fn http() -> &'static ureq::Agent {
    static CLIENT: OnceLock<ureq::Agent> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let builder = ureq::AgentBuilder::new()
            .user_agent(concat!(
                "Lanyu/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/xialiu666i/PaperProto)"
            ))
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(18));
        #[cfg(windows)]
        let builder = match crate::system::proxy() {
            Some(proxy) => builder.proxy(proxy),
            None => builder,
        };
        builder.build()
    })
}

fn string(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}
fn number(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|x| x.try_into().ok())
}
fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| anyhow!("图库数据格式异常"))
}

pub struct Page {
    pub photos: Vec<Photo>,
    pub more: bool,
}
fn photography(filter: &Filter, format: &str, page: u32, random: bool) -> Result<Page> {
    let fields =
        "id type color creator width height heading link linkable urls { full raw thumb small wp }";
    let query = if random {
        format!("query RandomPhotos($count: Int) {{ randomPhotos(count: $count) {{ {fields} }} }}")
    } else {
        format!("query Photos($after: String, $listId: ID, $filters: PhotosFiltersInput) {{ photos(after: $after, listId: $listId, filters: $filters) {{ after entries {{ {fields} }} }} }}")
    };
    for (url, discover, latest) in [
        (
            "https://api.paperapp.net/graphql",
            "37cbb42f-c0e0-4a62-8232-9c1bbdc757fe",
            "f91f9660-4168-4ca0-91dd-690e170a8b49",
        ),
        (
            "https://paper.nsns.in/graphql",
            "2244936390884196352",
            "2416408299759992832",
        ),
    ] {
        let mut variables = if random {
            json!({"count":24})
        } else {
            json!({"listId":if filter.latest{latest}else{discover}})
        };
        if !random && page > 1 {
            variables["after"] = json!(page.to_string());
        }
        if !random && format == "portrait" {
            variables["filters"] = json!({"orien":"portrait"});
        }
        let reply = http()
            .post(url)
            .send_json(json!({"query":query,"variables":variables}));
        if let Some(doc) = reply.ok().and_then(|r| r.into_json::<Value>().ok()) {
            let data = &doc["data"];
            let entries = if random {
                &data["randomPhotos"]
            } else {
                &data["photos"]["entries"]
            };
            if let Some(items) = entries.as_array() {
                let photos = items
                    .iter()
                    .filter_map(|p| serde_json::from_value(p.clone()).ok())
                    .collect();
                return Ok(Page {
                    photos,
                    more: !data["photos"]["after"].is_null(),
                });
            }
        }
        log("摄影接口不可用，尝试备用线路");
    }
    bail!("摄影图库暂时不可用")
}
fn wallhaven(filter: &Filter, format: &str, page: u32, random: bool, screen: f64) -> Result<Page> {
    let mut req = http()
        .get("https://wallhaven.cc/api/v1/search")
        .query("purity", "100")
        .query("page", &page.to_string())
        .query(
            "sorting",
            if random {
                "random"
            } else if filter.latest {
                "date_added"
            } else {
                "favorites"
            },
        );
    let ratio = match format {
        "ultrawide" if screen >= 3.0 => "32x9",
        "ultrawide" if screen >= 2.3 => "21x9",
        "ultrawide" => "21x9,32x9",
        "landscape" | "portrait" => format,
        _ => "",
    };
    if !ratio.is_empty() {
        req = req.query("ratios", ratio);
    }
    if !filter.color.is_empty() {
        req = req.query("colors", &filter.color);
    }
    if !filter.keyword.is_empty() {
        req = req.query("q", &filter.keyword);
    } else if filter.topic == "anime" {
        req = req.query("categories", "010");
    } else if !filter.topic.is_empty() {
        req = req.query("q", &filter.topic);
    }
    let doc: Value = req.call()?.into_json()?;
    let photos = array(&doc["data"])?
        .iter()
        .filter_map(|v| {
            if v["purity"] != "sfw" {
                return None;
            }
            let id = v["id"].as_str()?;
            Some(Photo {
                id: format!("wh-{id}"),
                heading: Some(format!("Wallhaven · {id}")),
                color: string(&v["colors"][0]),
                link: string(&v["url"]),
                width: number(&v["dimension_x"]),
                height: number(&v["dimension_y"]),
                urls: Urls {
                    full: string(&v["path"]),
                    thumb: string(&v["thumbs"]["original"])
                        .or_else(|| string(&v["thumbs"]["large"])),
                    ..Default::default()
                },
                ..Default::default()
            })
        })
        .collect();
    Ok(Page {
        photos,
        more: page < number(&doc["meta"]["last_page"]).unwrap_or(1),
    })
}
fn commons(page: u32, latest: bool) -> Result<Page> {
    let mut req=http().get("https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=filetype%3Abitmap%20incategory%3A%22Featured_pictures_of_landscapes%22&gsrnamespace=6&gsrlimit=40&prop=imageinfo&iiprop=size%7Curl%7Cextmetadata%7Cmime&iiurlwidth=500&iiextmetadatafilter=Artist%7CLicenseShortName&format=json&formatversion=2")
        .query("gsroffset",&((page-1)*40).to_string());
    if latest {
        req = req.query("gsrsort", "create_timestamp_desc");
    }
    let doc: Value = req.call()?.into_json()?;
    let photos = array(&doc["query"]["pages"])?
        .iter()
        .filter_map(|file| {
            let info = &file["imageinfo"][0];
            let width = number(&info["width"])?;
            let height = number(&info["height"])?;
            if !matches!(info["mime"].as_str()?, "image/jpeg" | "image/png")
                || info["size"].as_u64()? > 32_000_000
                || u64::from(width) * u64::from(height) > 60_000_000
            {
                return None;
            }
            let meta = &info["extmetadata"];
            let artist = meta["Artist"]["value"]
                .as_str()
                .unwrap_or("Wikimedia Commons");
            let mut inside = false;
            let artist: String = artist
                .chars()
                .filter(|&c| match c {
                    '<' => {
                        inside = true;
                        false
                    }
                    '>' => {
                        inside = false;
                        false
                    }
                    _ => !inside,
                })
                .collect();
            let license = meta["LicenseShortName"]["value"].as_str()?;
            Some(Photo {
                id: format!("wiki-{}", file["pageid"].as_u64()?),
                width: Some(width),
                height: Some(height),
                creator: Some(format!(
                    "{} · {license}",
                    artist.trim().replace("&amp;", "&")
                )),
                heading: Some(file["title"].as_str()?.trim_start_matches("File:").into()),
                link: string(&info["descriptionurl"]),
                urls: Urls {
                    thumb: string(&info["thumburl"]),
                    full: string(&info["url"]),
                    ..Default::default()
                },
                ..Default::default()
            })
        })
        .collect();
    Ok(Page {
        photos,
        more: !doc["continue"].is_null(),
    })
}
fn nasa(page: u32) -> Result<Page> {
    let doc: Value = http()
        .get("https://images-api.nasa.gov/search?q=nebula&media_type=image&page_size=80")
        .query("page", &page.to_string())
        .call()?
        .into_json()?;
    let collection = &doc["collection"];
    let photos = array(&collection["items"])?
        .iter()
        .filter_map(|file| {
            let info = &file["data"][0];
            let id = info["nasa_id"].as_str()?;
            let links = file["links"].as_array()?;
            let full = links
                .iter()
                .filter(|item| {
                    let url = item["href"].as_str().unwrap_or("").to_lowercase();
                    let pixels = item["width"]
                        .as_u64()
                        .unwrap_or(0)
                        .saturating_mul(item["height"].as_u64().unwrap_or(0));
                    (1..=42_000_000).contains(&pixels)
                        && item["size"].as_u64().unwrap_or(0) <= 30_000_000
                        && [".jpg", ".jpeg", ".png"]
                            .iter()
                            .any(|ext| url.ends_with(ext))
                })
                .max_by_key(|v| v["width"].as_u64())?;
            let width = number(&full["width"])?;
            let height = number(&full["height"])?;
            if width.max(height) < 1500 {
                return None;
            }
            let thumb = links
                .iter()
                .filter_map(|v| string(&v["href"]))
                .find(|url| url.contains("~small."));
            Some(Photo {
                id: format!("nasa-{id}"),
                width: Some(width),
                height: Some(height),
                heading: string(&info["title"]),
                creator: Some(string(&info["secondary_creator"]).unwrap_or_else(|| {
                    format!("NASA / {}", info["center"].as_str().unwrap_or("NASA"))
                })),
                link: Some(format!("https://images.nasa.gov/details/{id}")),
                urls: Urls {
                    thumb,
                    full: string(&full["href"]),
                    ..Default::default()
                },
                ..Default::default()
            })
        })
        .collect();
    Ok(Page {
        photos,
        more: u64::from(page) * 80 < collection["metadata"]["total_hits"].as_u64().unwrap_or(0),
    })
}
pub fn page(
    source: &str,
    filter: &Filter,
    format: &str,
    n: u32,
    random: bool,
    screen: f64,
) -> Result<Page> {
    let n = n.clamp(1, 1_000_000);
    let pick = if random { fastrand::u32(1..=4) } else { n };
    let mut result = match source {
        "photography" => photography(filter, format, n, random)?,
        "wallhaven" => wallhaven(filter, format, n, random, screen)?,
        "commons" => commons(pick, filter.latest)?,
        "nasa" => nasa(pick)?,
        "eso" | "met" => {
            static CATALOG: OnceLock<std::collections::HashMap<String, Vec<Photo>>> =
                OnceLock::new();
            let catalog = CATALOG.get_or_init(|| {
                serde_json::from_str(include_str!("../../Resources/gallery.json"))
                    .expect("gallery.json")
            });
            let mut photos: Vec<_> = catalog[source]
                .iter()
                .filter(|p| p.matches(filter, format, screen))
                .cloned()
                .collect();
            if random {
                return Ok(Page {
                    photos,
                    more: false,
                });
            }
            let start = (n as usize - 1) * 16;
            let more = start + 16 < photos.len();
            photos = photos.into_iter().skip(start).take(16).collect();
            return Ok(Page { photos, more });
        }
        _ => bail!("未知图库"),
    };
    result.photos.retain(|p| {
        !p.id.is_empty() && p.url(false).is_some() && p.matches(filter, format, screen)
    });
    Ok(result)
}

pub fn online(filter: &Filter, format: &str, n: u32, sources: &[&str]) -> Result<Page> {
    // 发现页按源并发获取，再轮流插入，避免单个大图库占满整屏。
    let pages: Vec<Page> = std::thread::scope(|scope| {
        sources
            .iter()
            .map(|id| scope.spawn(move || page(id, filter, format, n, false, 0.0)))
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|h| match h.join().ok()? {
                Ok(p) => Some(p),
                Err(e) => {
                    log(&format!("图库请求失败：{e}"));
                    None
                }
            })
            .collect()
    });
    ensure!(!pages.is_empty(), "所选图库暂时不可用");
    let more = pages.iter().any(|p| p.more);
    let mut iters: Vec<_> = pages.into_iter().map(|p| p.photos.into_iter()).collect();
    let mut photos = Vec::new();
    loop {
        let before = photos.len();
        photos.extend(iters.iter_mut().filter_map(Iterator::next));
        if before == photos.len() {
            break;
        }
    }
    let library = crate::vault::load()?;
    photos.retain(|p| !library.blocked(p));
    let mut seen = std::collections::HashSet::new();
    photos.retain(|p| seen.insert(p.url(false).unwrap_or(&p.id).to_owned()));
    Ok(Page { photos, more })
}

fn choose(mut list: Vec<Photo>, history: &[String]) -> Option<Photo> {
    if list.iter().any(|p| !history.contains(&p.id)) {
        list.retain(|p| !history.contains(&p.id));
    } else if list.len() > 1 {
        list.retain(|p| history.first() != Some(&p.id));
    }
    fastrand::choice(list)
}
pub fn pick(s: &Settings, rotate: bool, screen: f64) -> Result<Photo> {
    let mut filter = if rotate {
        s.rotation_filter()
    } else {
        s.gallery.clone()
    };
    let format = if rotate {
        &s.auto_change.orientation
    } else {
        &s.feed_orientation
    };
    let vault = crate::vault::load()?;
    let mut excluded = Vec::new();
    if rotate && s.avoid_days > 0 {
        let cutoff = chrono::Utc::now().timestamp_millis() - s.avoid_days.min(365) * 86_400_000;
        excluded = vault
            .rows("h:", true)
            .into_iter()
            .filter(|(_, r)| r.at >= cutoff)
            .filter_map(|(_, r)| r.photo.as_ref().map(|p| p.id.clone()))
            .collect();
    }
    if rotate
        && matches!(s.smart.as_str(), "time" | "week" | "dark")
        && s.random_source != "favorites"
    {
        use chrono::{Datelike, Timelike};
        let now = chrono::Local::now();
        #[cfg(not(windows))]
        let night = !(6..21).contains(&now.hour());
        let keyword = match s.smart.as_str() {
            "time" => match now.hour() {
                6..=8 => "sunrise",
                9..=17 => "minimalism",
                18..=20 => "sunset",
                _ => "night sky",
            },
            "week" if now.weekday().number_from_monday() > 5 => "nature",
            "week" => "minimalism",
            "dark" => {
                #[cfg(windows)]
                let night = crate::system::dark(&Settings::default());
                if night {
                    "dark"
                } else {
                    "light"
                }
            }
            _ => "",
        };
        filter.keyword = keyword.to_owned();
    }
    let history = if rotate { s.history.as_slice() } else { &[] };
    let allowed = |p: &Photo| !vault.blocked(p) && !excluded.contains(&p.id);
    let mut ids = filter.sources();
    let favorites_only = s.random_source == "favorites";
    if !favorites_only {
        // 后台每次打乱选中的源，找到新候选就停止，避免一次轮换唤醒六个请求和解码器。
        if rotate && s.smart == "preference" {
            let mut tickets: Vec<_> = ids
                .iter()
                .flat_map(|id| std::iter::repeat_n(*id, vault.votes(id)))
                .collect();
            fastrand::shuffle(&mut tickets);
            ids.sort_by_key(|id| tickets.iter().position(|ticket| ticket == id));
            log("按收藏偏好排列轮换图库");
        } else {
            fastrand::shuffle(&mut ids);
        }
        let mut repeats = vec![];
        for id in &ids {
            let result = page(id, &filter, format, 1, true, screen);
            let mut matches = match result {
                Ok(p) => p.photos,
                Err(e) => {
                    log(&format!("{id} 随机失败：{e}"));
                    continue;
                }
            };
            if matches.is_empty() && *id == "photography" {
                if let Ok(p) = page(id, &filter, format, fastrand::u32(1..=8), false, screen) {
                    matches = p.photos;
                }
            }
            matches.retain(allowed);
            if let Some(p) = choose(matches, history) {
                if !history.contains(&p.id) {
                    return Ok(p);
                }
                repeats.push(p);
            }
        }
        if let Some(p) = choose(repeats, history) {
            return Ok(p);
        }
    }
    let mut pool = vault.pool();
    if s.offline && !favorites_only && filter.keyword.is_empty() && filter.topic.is_empty() {
        pool.extend(
            cached()?
                .into_iter()
                .map(|entry| entry.photo)
                .filter(|p| p.file(&s.root(), false).exists()),
        );
    }
    let list = pool
        .into_iter()
        .filter(|p| {
            allowed(p)
                && p.matches(&filter, format, screen)
                && (favorites_only
                    || (filter.topic.is_empty()
                        && filter.keyword.is_empty()
                        && ids.contains(&p.source())))
        })
        .collect();
    choose(list, history).ok_or_else(|| anyhow!("没有符合筛选条件的壁纸"))
}

pub fn probe(source: &str) -> bool {
    let Ok(batch) = page(source, &Filter::default(), "any", 1, false, 0.0) else {
        return false;
    };
    batch.photos.iter().take(2).any(|p| {
        [true, false].into_iter().all(|thumb| {
            let Some(url) = p.url(thumb) else {
                return false;
            };
            let Ok(reply) = http()
                .get(url)
                .timeout(Duration::from_secs(7))
                .set("Range", "bytes=0-511")
                .call()
            else {
                return false;
            };
            let mut head = [0u8; 12];
            reply.into_reader().read_exact(&mut head).is_ok()
                && (head.starts_with(&[255, 216, 255])
                    || head.starts_with(b"\x89PNG")
                    || &head[8..] == b"WEBP")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogs_and_ratios() {
        for id in ["met", "eso"] {
            assert_eq!(
                page(id, &Filter::default(), "any", 1, false, 0.0)
                    .unwrap()
                    .photos
                    .len(),
                16
            );
        }
        let a = Photo {
            id: "a".into(),
            width: Some(3440),
            height: Some(1440),
            ..Photo::default()
        };
        assert!(a.matches(&Filter::default(), "ultrawide", 2.4));
        assert!(!a.matches(&Filter::default(), "ultrawide", 3.56));
        assert!(!a.matches(
            &Filter {
                high_resolution: true,
                ..Default::default()
            },
            "ultrawide",
            2.4
        ));
        let b = Photo {
            id: "b".into(),
            ..a.clone()
        };
        assert_eq!(choose(vec![a, b], &["a".into()]).unwrap().id, "b");
    }
}
