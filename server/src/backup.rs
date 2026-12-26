//! Explicit per-account backup and restore. Provider credentials stay on the host.
use crate::{connect, LIBRARY};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::{env, io::Read, time::Duration};

const NAME: &str = "lanyu-v1.json";
const LIMIT: u64 = 16 << 20;

struct Provider {
    client: ureq::Agent,
    url: String,
    token: String,
    kind: String,
}
impl Provider {
    fn new() -> Result<Self> {
        let kind = env::var("LANYU_PROVIDER")?;
        let token = env::var("LANYU_TOKEN")?;
        ensure!(!token.is_empty(), "Missing provider access token");
        let url = match kind.as_str() {
            "onedrive" => format!(
                "https://graph.microsoft.com/v1.0/me/drive/special/approot:/{NAME}:/content"
            ),
            "gist" => {
                let id = env::var("LANYU_GIST")?;
                ensure!(
                    !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit()),
                    "Invalid Gist ID"
                );
                format!("https://api.github.com/gists/{id}")
            }
            "supabase" => {
                let project = env::var("LANYU_PROJECT")?;
                let bucket = env::var("LANYU_BUCKET")?;
                for part in [&project, &bucket] {
                    ensure!(
                        !part.is_empty()
                            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
                        "Invalid project or bucket"
                    );
                }
                format!("https://{project}.supabase.co/storage/v1/object/{bucket}/{NAME}")
            }
            _ => bail!("Choose onedrive, gist or supabase"),
        };
        Ok(Self {
            kind,
            token,
            url,
            client: ureq::AgentBuilder::new()
                .redirects(0)
                .timeout(Duration::from_secs(45))
                .user_agent("Lanyu-Sync/1")
                .build(),
        })
    }
    fn request(&self, method: &str) -> Result<ureq::Request> {
        let mut req = self
            .client
            .request(method, &self.url)
            .set("Authorization", &format!("Bearer {}", self.token));
        if self.kind == "supabase" {
            req = req.set("apikey", &env::var("LANYU_API_KEY")?)
        }
        Ok(req)
    }
    fn get(&self) -> Result<Option<Vec<u8>>> {
        let mut result = match self.request("GET")?.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(404, _)) if self.kind != "gist" => return Ok(None),
            Err(ureq::Error::Status(400, r)) if self.kind == "supabase" => {
                let error: Value = r.into_json()?;
                ensure!(
                    error["statusCode"] == "404" || error["statusCode"] == 404,
                    "Supabase read failed"
                );
                return Ok(None);
            }
            Err(_) => bail!("Provider read failed. Check credentials and permissions."),
        };
        if self.kind == "onedrive" && result.status() == 302 {
            // Graph redirects to a short-lived URL. Never forward the bearer token.
            let url = result.header("Location").context("Missing redirect")?;
            ensure!(url.starts_with("https://"), "Insecure download URL");
            result = self
                .client
                .get(url)
                .call()
                .map_err(|_| anyhow::anyhow!("OneDrive download failed"))?;
        }
        ensure!(result.status() == 200, "Unexpected download status");
        let mut bytes = Vec::new();
        result
            .into_reader()
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "Backup too large");
        if self.kind == "gist" {
            let doc: Value = serde_json::from_slice(&bytes)?;
            ensure!(doc["public"] == false, "Use a secret Gist");
            let entry = &doc["files"][NAME];
            if entry.is_null() {
                return Ok(None);
            }
            ensure!(entry["truncated"] != true, "Remote Gist was truncated");
            return Ok(Some(
                entry["content"]
                    .as_str()
                    .context("Missing Gist data")?
                    .as_bytes()
                    .to_vec(),
            ));
        }
        Ok(Some(bytes))
    }
    fn put(&self, bytes: &[u8]) -> Result<()> {
        let response = match self.kind.as_str() {
            "gist" => {
                ensure!(
                    bytes.len() < 1_000_000,
                    "Gist backup must be smaller than 1 MB"
                );
                self.request("PATCH")?
                    .send_json(json!({"files":{(NAME):{"content":std::str::from_utf8(bytes)?}}}))
            }
            "supabase" => self
                .request("POST")?
                .set("x-upsert", "true")
                .set("Content-Type", "application/json")
                .send_bytes(bytes),
            _ => self
                .request("PUT")?
                .set("Content-Type", "application/json")
                .send_bytes(bytes),
        };
        ensure!(
            response.is_ok_and(|r| (200..300).contains(&r.status())),
            "Cloud backup failed"
        );
        Ok(())
    }
}

fn device_entry(key: &str) -> bool {
    ["c:", "q:", "d:", "cap:"]
        .iter()
        .any(|prefix| key.starts_with(prefix))
}

fn merge(first: &[u8], second: &[u8]) -> Result<Vec<u8>> {
    let mut doc = json!({"version":1,"records":{}});
    let dest = doc["records"].as_object_mut().unwrap();
    for bytes in [first, second] {
        let input: Value = serde_json::from_slice(bytes)?;
        ensure!(input["version"] == 1, "Unknown library version");
        for (k, row) in input["records"].as_object().context("Missing records")? {
            // Restoring a backup must never replay previous remote commands.
            if device_entry(k) {
                continue;
            }
            let stamp = |r: &Value| {
                (
                    r["at"].as_i64().unwrap_or(-1),
                    r["by"].as_str().unwrap_or_default().to_owned(),
                )
            };
            ensure!(
                stamp(row).0 >= 0 && row["on"].is_boolean() && row["text"].is_string(),
                "Invalid library entry"
            );
            if dest.get(k).is_none_or(|old| stamp(row) > stamp(old)) {
                dest.insert(k.clone(), row.clone());
            }
        }
    }
    let result = serde_json::to_vec(&doc)?;
    ensure!(result.len() as u64 <= LIMIT, "Merged document too large");
    Ok(result)
}

pub fn run(action: &str, owner: &str, file: &str) -> Result<()> {
    let mut db = connect(file)?;
    let service = Provider::new()?;
    let remote = service.get()?;
    let empty = br#"{"version":1,"records":{}}"#;
    match action {
        "push" => {
            let local: Vec<u8> = db.query_row(
                "SELECT body FROM files WHERE owner=?1 AND path=?2",
                params![owner, LIBRARY],
                |r| r.get(0),
            )?;
            let backup = merge(&local, remote.as_deref().unwrap_or(empty))?;
            service.put(&backup)?;
            ensure!(
                service.get()?.as_deref() == Some(&backup),
                "Backup verification failed"
            );
            eprintln!("已校验备份 · {} 字节", backup.len());
        }
        "pull" => {
            let remote = remote.context("Missing remote backup")?;
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let current: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT body FROM files WHERE owner=?1 AND path=?2",
                    params![owner, LIBRARY],
                    |r| r.get(0),
                )
                .optional()?;
            let mut doc: Value =
                serde_json::from_slice(&merge(current.as_deref().unwrap_or(empty), &remote)?)?;
            if let Some(local) = current {
                let original: Value = serde_json::from_slice(&local)?;
                for (k, r) in original["records"]
                    .as_object()
                    .context("Missing local records")?
                {
                    if k.starts_with("d:") || k.starts_with("c:") || k.starts_with("q:") {
                        doc["records"][k] = r.clone();
                    }
                }
            }
            let bytes = serde_json::to_vec(&doc)?;
            ensure!(bytes.len() as u64 <= LIMIT, "Library too large");
            tx.execute(
                "INSERT INTO files(owner,path,revision,body) VALUES (?1,?2,1,?3)
                ON CONFLICT(owner,path) DO UPDATE SET revision=revision+1,body=excluded.body",
                params![owner, LIBRARY, bytes],
            )?;
            tx.commit()?;
            eprintln!("已合并云端备份");
        }
        _ => bail!("Expected push or pull"),
    }
    Ok(())
}

#[test]
fn restore_respects_deletions_and_skips_commands() {
    let local = br#"{"version":1,"records":{"f:a":{"at":9,"by":"one","on":false,"text":""}}}"#;
    let cloud=br#"{"version":1,"records":{"f:a":{"at":3,"by":"two","on":true,"text":""},"c:b:1":{"at":10}}}"#;
    let value: Value = serde_json::from_slice(&merge(local, cloud).unwrap()).unwrap();
    assert_eq!(value["records"]["f:a"]["on"], false);
    assert!(value["records"]["c:b:1"].is_null());
}
