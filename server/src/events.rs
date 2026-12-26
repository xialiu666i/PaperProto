//! 仅在客户端明确请求时等待库版本变化，普通 WebDAV 客户端仍使用标准 GET / PUT。
use super::{header, reply, LIBRARY};
use rusqlite::{Connection, OptionalExtension};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiny_http::{Header, Request};

struct Waiting {
    owner: String,
    start: Instant,
    request: Request,
}

#[derive(Default)]
pub struct Watchers(Mutex<Vec<Waiting>>);

impl Watchers {
    pub fn new() -> Arc<Self> {
        let list = Arc::new(Self::default());
        let pending = list.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            pending.finish(304, |item| item.start.elapsed() >= Duration::from_secs(20));
        });
        list
    }

    pub fn listen(&self, request: Request, db: &Connection, owner: String) {
        // 读取版本与入队使用同一把锁，写事务提交后再通知，避免在两步之间漏掉一次修改。
        let mut pending = self.0.lock().unwrap();
        let revision = db
            .query_row(
                "SELECT revision FROM files WHERE owner=?1 AND path=?2",
                (&owner, LIBRARY),
                |row| row.get::<_, i64>(0),
            )
            .optional();
        let status = match revision {
            Ok(Some(version))
                if header(&request, "If-None-Match") == Some(format!("\"{version}\"").as_str()) =>
            {
                if pending.len() < 64
                    && pending.iter().filter(|item| item.owner == owner).count() < 12
                {
                    pending.push(Waiting {
                        owner,
                        start: Instant::now(),
                        request,
                    });
                    return;
                }
                429
            }
            Ok(Some(_)) => 200,
            Ok(None) => 404,
            Err(err) => {
                eprintln!("读取通知版本失败 {err}");
                500
            }
        };
        drop(pending);
        answer(request, status);
    }

    pub fn notify(&self, owner: &str) {
        self.finish(200, |item| item.owner == owner);
    }

    fn finish(&self, status: u16, ready: impl Fn(&Waiting) -> bool) {
        let mut pending = self.0.lock().unwrap();
        let done: Vec<_> = pending.extract_if(.., |item| ready(item)).collect();
        drop(pending);
        for item in done {
            answer(item.request, status);
        }
    }
}

fn answer(request: Request, status: u16) {
    let response =
        reply(status, vec![]).with_header(Header::from_bytes("X-Lanyu-Wait", "20").unwrap());
    let _ = request.respond(response);
}
