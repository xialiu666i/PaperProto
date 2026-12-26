//! Private, single-node store. The client uses the same ETag protocol on WebDAV.
mod backup;
mod events;
use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, env, io::Read, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tiny_http::{Header, Method, Request, Response, Server};

const LIBRARY: &str = "/lanyu-v1.json";
type Reply = Response<std::io::Cursor<Vec<u8>>>;
fn reply(code: u16, body: Vec<u8>) -> Reply {
    Response::from_data(body)
        .with_status_code(code)
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
}
fn header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}
fn authorize(req: &Request, accounts: &HashMap<String, String>) -> Option<String> {
    let token = header(req, "Authorization")?.strip_prefix("Basic ")?;
    let decoded = String::from_utf8(STANDARD.decode(token).ok()?).ok()?;
    let (user, secret) = decoded.split_once(':')?;
    let expected = accounts.get(user)?;
    bool::from(Sha256::digest(secret).ct_eq(&Sha256::digest(expected))).then(|| user.to_owned())
}
fn serve(
    req: &mut Request,
    db: &mut Connection,
    accounts: &HashMap<String, String>,
) -> Result<Reply> {
    let Some(user) = authorize(req, accounts) else {
        return Ok(reply(401, vec![]));
    };
    let path = req.url().to_owned();
    let image = path
        .strip_prefix("/image-")
        .and_then(|s| s.strip_suffix(".jpg"))
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()));
    if path != LIBRARY && !image {
        return Ok(reply(404, vec![]));
    }
    let key = params![user, path];
    match req.method() {
        &Method::Get | &Method::Head => {
            let row = db
                .query_row(
                    "SELECT revision, body FROM files WHERE owner=?1 AND path=?2",
                    key,
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)),
                )
                .optional()?;
            let Some((version, body)) = row else {
                return Ok(reply(404, vec![]));
            };
            let tag = format!("\"{version}\"");
            if header(req, "If-None-Match") == Some(&tag) {
                return Ok(reply(304, vec![]));
            }
            let mime = if image {
                "application/octet-stream"
            } else {
                "application/json"
            };
            Ok(reply(200, body)
                .with_header(Header::from_bytes("ETag", tag).unwrap())
                .with_header(Header::from_bytes("Content-Type", mime).unwrap()))
        }
        &Method::Put => {
            let limit = if image { 64 << 20 } else { 16 << 20 };
            let mut body = Vec::new();
            req.as_reader().take(limit + 1).read_to_end(&mut body)?;
            if body.len() as u64 > limit {
                return Ok(reply(413, vec![]));
            }
            if image {
                // 路径中的摘要也是恢复时的身份标识，拒绝占用正确文件名的损坏上传。
                if body.is_empty() || format!("/image-{:x}.jpg", Sha256::digest(&body)) != path {
                    return Ok(reply(422, vec![]));
                }
            } else {
                let valid = serde_json::from_slice::<Value>(&body)
                    .is_ok_and(|v| v["version"] == 1 && v["records"].is_object());
                if !valid {
                    return Ok(reply(422, vec![]));
                }
            }
            // Reserve the writer before reading the revision. Two devices racing with
            // the same ETag cannot both commit, even across server connections.
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let old: Option<i64> = tx
                .query_row(
                    "SELECT revision FROM files WHERE owner=?1 AND path=?2",
                    key,
                    |r| r.get(0),
                )
                .optional()?;
            let matches = match old {
                Some(n) => header(req, "If-Match") == Some(format!("\"{n}\"").as_str()),
                None => header(req, "If-None-Match") == Some("*"),
            };
            if !matches {
                return Ok(reply(412, vec![]));
            }
            let next = old.unwrap_or_default() + 1;
            tx.execute("INSERT INTO files(owner,path,revision,body) VALUES (?1,?2,?3,?4)
                ON CONFLICT(owner,path) DO UPDATE SET revision=excluded.revision,body=excluded.body",
                params![user,path,next,body])?;
            tx.commit()?;
            Ok(reply(if old.is_some() { 204 } else { 201 }, vec![])
                .with_header(Header::from_bytes("ETag", format!("\"{next}\"")).unwrap()))
        }
        _ => Ok(reply(405, vec![])),
    }
}
fn connect(path: &str) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(8))?;
    db.execute_batch("PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS files(owner TEXT NOT NULL,path TEXT NOT NULL,revision INTEGER NOT NULL,
        body BLOB NOT NULL,PRIMARY KEY(owner,path));")?;
    Ok(db)
}
fn main() -> Result<()> {
    let accounts: HashMap<String, String> = serde_json::from_str(&env::var("LANYU_ACCOUNTS")?)?;
    ensure!(
        !accounts.is_empty()
            && accounts
                .iter()
                .all(|(u, p)| !u.trim().is_empty() && !u.contains(':') && p.len() >= 16),
        "Set LANYU_ACCOUNTS to a JSON object of names and random secrets (at least 16 bytes each)"
    );
    let accounts = Arc::new(accounts);
    let path = env::var("LANYU_FILE").unwrap_or_else(|_| "lanyu.sqlite".into());
    let args: Vec<_> = env::args().skip(1).collect();
    if !args.is_empty() {
        ensure!(
            args.len() == 3 && args[0] == "backup" && accounts.contains_key(&args[2]),
            "Usage: backup push|pull account"
        );
        return backup::run(&args[1], &args[2], &path);
    }
    let bind = env::var("LANYU_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let server = Arc::new(Server::http(&bind).map_err(|e| anyhow::anyhow!("{e}"))?);
    let events = events::Watchers::new();
    let mut workers = Vec::new();
    for _ in 0..4 {
        let mut db = connect(&path)?;
        let (server, accounts) = (server.clone(), accounts.clone());
        let events = events.clone();
        workers.push(std::thread::spawn(move || {
            for mut req in server.incoming_requests() {
                if req.method() == &Method::Head
                    && req.url() == LIBRARY
                    && header(&req, "X-Lanyu-Wait") == Some("20")
                {
                    if let Some(owner) = authorize(&req, &accounts) {
                        events.listen(req, &db, owner);
                        continue;
                    }
                }
                let response = serve(&mut req, &mut db, &accounts).unwrap_or_else(|e| {
                    eprintln!("storage error {e}");
                    reply(500, vec![])
                });
                if response.status_code().0 == 412 {
                    eprintln!("revision conflict, client will retry")
                }
                if req.url() == LIBRARY
                    && req.method() == &Method::Put
                    && (200..300).contains(&response.status_code().0)
                {
                    if let Some(owner) = authorize(&req, &accounts) {
                        events.notify(&owner);
                    }
                }
                let _ = req.respond(response);
            }
        }));
    }
    eprintln!("岚屿同步服务已启动 {bind}");
    for handle in workers {
        handle.join().expect("worker stopped");
    }
    Ok(())
}
