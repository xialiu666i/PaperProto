use crate::{
    data::*,
    log,
    system::wide,
    vault::{self, Document},
};
use anyhow::{bail, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{io::Read, ptr::null_mut, time::Duration};
use windows_sys::Win32::Security::Credentials::*;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub address: String,
    pub account: String,
    pub label: String,
    pub auto: bool,
    pub last: String,
    pub images: bool,
    pub receive: bool,
    pub tag: String,
}
const FILE: &str = "sync.json";

pub fn config() -> Result<Config> {
    read(FILE)
}
impl Config {
    fn target(&self) -> Vec<u16> {
        wide(format!("Lanyu:{}@{}", self.account, self.address))
    }
    pub fn save(&self, password: Option<&str>) -> Result<()> {
        let _guard = lock("connection.lock")?;
        let url = url::Url::parse(&self.address)?;
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "请填写 HTTPS 目录地址"
        );
        ensure!(
            !self.account.is_empty() && !self.account.contains(':'),
            "请填写账号"
        );
        if let Some(password) = password {
            let mut target = self.target();
            let mut username = wide(&self.account);
            let mut secret = password.as_bytes().to_vec();
            ensure!(
                !secret.is_empty() && secret.len() <= 2560,
                "应用密码长度不正确"
            );
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: target.as_mut_ptr(),
                CredentialBlob: secret.as_mut_ptr(),
                CredentialBlobSize: secret.len() as u32,
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                UserName: username.as_mut_ptr(),
                ..Default::default()
            };
            ensure!(
                unsafe { CredWriteW(&credential, 0) } != 0,
                "保存系统凭据失败"
            );
        }
        write(FILE, self)
    }
    pub fn disconnect(&self) -> Result<()> {
        let _guard = lock("connection.lock")?;
        write(FILE, &Self::default())?;
        unsafe {
            CredDeleteW(self.target().as_ptr(), CRED_TYPE_GENERIC, 0);
        }
        Ok(())
    }
    fn remember_tag(&self, tag: &str) -> Result<()> {
        let _guard = lock("connection.lock")?;
        let mut updated = config()?;
        if self.address == updated.address && self.account == updated.account {
            updated.last = chrono::Local::now().format("%m-%d %H:%M").to_string();
            updated.tag = tag.into();
            write(FILE, &updated)?;
        }
        Ok(())
    }

    fn auth(&self) -> Result<String> {
        let mut p = null_mut();
        let bytes = unsafe {
            ensure!(
                CredReadW(self.target().as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) != 0,
                "请重新连接同步服务"
            );
            let secret =
                std::slice::from_raw_parts((*p).CredentialBlob, (*p).CredentialBlobSize as usize)
                    .to_vec();
            CredFree(p.cast());
            secret
        };
        let payload = [self.account.as_bytes(), b":", &bytes].concat();
        Ok(format!("Basic {}", STANDARD.encode(payload)))
    }
}
fn client() -> ureq::Agent {
    let mut agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(30));
    if let Some(proxy) = crate::system::proxy() {
        agent = agent.proxy(proxy);
    }
    agent.build()
}

pub fn poll() -> Result<()> {
    let agent = client();
    // 等通知时释放同步锁，保证前台编辑能立即上传。标准 WebDAV 完成一次条件检查就退出。
    loop {
        let cfg = config()?;
        if !cfg.receive || crate::resident::tray_pid() == 0 {
            return Ok(());
        }
        ensure!(cfg.address.starts_with("https://"), "同步地址无效");
        let endpoint = format!("{}/lanyu-v1.json", cfg.address);
        let mut head = agent
            .head(&endpoint)
            .set("Authorization", &cfg.auth()?)
            .set("X-Lanyu-Wait", "20");
        if !cfg.tag.is_empty() {
            head = head.set("If-None-Match", &cfg.tag);
        }
        let start = std::time::Instant::now();
        let response = match head.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(404 | 405 | 501, _)) => return sync_inner(true),
            Err(_) => bail!("接收设备变更失败"),
        };
        let wait = response.header("X-Lanyu-Wait") == Some("20");
        match response.status() {
            200 if cfg.tag.is_empty() || response.header("ETag") != Some(cfg.tag.as_str()) => {
                if crate::resident::tray_pid() == 0 {
                    return Ok(());
                }
                sync_inner(true)?;
                crate::resident::tray_command(crate::resident::RELOAD);
            }
            200 | 304 if start.elapsed() < Duration::from_secs(1) => return Ok(()),
            200 | 304 => {}
            _ => bail!("同步服务响应异常"),
        }
        if !wait || config()?.tag.is_empty() {
            return Ok(());
        }
    }
}

pub fn sync() -> Result<()> {
    sync_inner(false)
}

fn sync_inner(passive: bool) -> Result<()> {
    let _guard = lock("sync.lock")?;
    let cfg = config()?;
    ensure!(cfg.address.starts_with("https://"), "请先连接同步服务");
    if passive && !cfg.receive {
        return Ok(());
    }
    let endpoint = format!("{}/lanyu-v1.json", cfg.address);
    let auth = cfg.auth()?;
    let agent = client();
    for _ in 0..3 {
        let (remote, condition, tag) = match agent.get(&endpoint).set("Authorization", &auth).call()
        {
            Ok(r) if r.status() == 200 => {
                let tag = r
                    .header("ETag")
                    .ok_or_else(|| anyhow::anyhow!("同步服务未返回 ETag"))?
                    .to_owned();
                let mut bytes = Vec::new();
                r.into_reader()
                    .take((16 << 20) + 1)
                    .read_to_end(&mut bytes)?;
                ensure!(bytes.len() <= 16 << 20, "同步库过大");
                (serde_json::from_slice::<Document>(&bytes)?, "If-Match", tag)
            }
            Err(ureq::Error::Status(404, _)) => (Document::default(), "If-None-Match", "*".into()),
            _ => bail!("读取云端失败，请检查地址和凭据"),
        };
        let prefix = format!("c:{}:", vault::load()?.device);
        let has_command = remote
            .records
            .iter()
            .any(|(key, row)| key.starts_with(&prefix) && row.on);
        // 遥控检查不主动上传设备时间，否则两台接收端会互相唤醒，反复重写同一份库。
        if passive && !has_command && !cfg.auto && tag != "*" {
            return cfg.remember_tag(&tag);
        }
        let previous: std::collections::BTreeMap<_, _> = remote
            .records
            .iter()
            .filter(|(_, r)| r.photo.as_ref().and_then(vault::imported).is_some())
            .map(|(k, r)| (k.clone(), r.clone()))
            .collect();
        let latest = config()?;
        ensure!(
            latest.address == cfg.address && latest.account == cfg.account,
            "账号已切换"
        );
        // 网络往返期间不持有库锁。写回前先读取本机新增操作。
        let mut result = Ok(());
        let mut state = vault::edit(|v| {
            result = v.merge(remote);
        })?;
        result?;
        if cfg.images {
            transfer_images(&cfg, &agent, &auth, &state, &previous)?;
        }
        if passive && !has_command && tag != "*" {
            return cfg.remember_tag(&tag);
        }
        let latest = config()?;
        ensure!(
            latest.address == cfg.address && latest.account == cfg.account,
            "账号已切换"
        );
        if cfg.receive && latest.receive && has_command {
            receive(&state)?;
        }
        // 将执行结果和新壁纸在同一轮提交，遇到 412 时本机确认记录会阻止重复执行。
        state = vault::edit(|v| {
            let current = v.photos(&format!("h:{}:", v.device), true);
            let photo = current
                .first()
                .filter(|p| cfg.images || vault::imported(p).is_none());
            v.mark(format!("d:{}", v.device), true, photo, &cfg.label);
            v.mark(format!("cap:{}", v.device), cfg.receive, None, "windows");
        })?;
        if !cfg.images {
            // 未开启原图同步的设备透传其他设备备份的记录，避免把云端备份清空。
            state
                .doc
                .records
                .retain(|_, r| r.photo.as_ref().and_then(vault::imported).is_none());
            for (key, row) in previous {
                state.doc.records.entry(key).or_insert(row);
            }
        }
        let sent = agent
            .put(&endpoint)
            .set("Authorization", &auth)
            .set(condition, &tag)
            .set("Content-Type", "application/json")
            .send_bytes(&serde_json::to_vec(&state.doc)?);
        match sent {
            Ok(r) if (200..300).contains(&r.status()) => {
                cfg.remember_tag(r.header("ETag").unwrap_or_default())?;
                log("壁纸库同步完成");
                return Ok(());
            }
            Err(ureq::Error::Status(412, _)) => log("云端版本冲突，重新合并"),
            _ => bail!("上传壁纸库失败，请检查目录写权限"),
        }
    }
    bail!("多设备正在写入，请稍后重试")
}

fn transfer_images(
    cfg: &Config,
    agent: &ureq::Agent,
    auth: &str,
    state: &vault::Vault,
    previous: &std::collections::BTreeMap<String, vault::Record>,
) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    let mut known = std::collections::HashSet::new();
    for row in previous.values() {
        if let Some(photo) = &row.photo {
            known.insert(&photo.id);
        }
    }
    let mut done = std::collections::HashSet::new();
    for photo in state.doc.records.values().filter_map(|r| r.photo.as_ref()) {
        let Some(file) = vault::imported(photo) else {
            continue;
        };
        if !done.insert(&photo.id) {
            continue;
        }
        let hash = &photo.id[6..];
        let url = format!("{}/image-{hash}.jpg", cfg.address);
        if file.is_file() {
            if known.contains(&photo.id) {
                continue;
            }
            ensure!(file.metadata()?.len() <= 64 << 20, "备份文件过大");
            let sent = agent
                .put(&url)
                .set("Authorization", auth)
                .set("If-None-Match", "*")
                .send(std::fs::File::open(&file)?);
            match sent {
                Ok(r) if (200..300).contains(&r.status()) => {}
                Err(ureq::Error::Status(412, _)) => {}
                _ => bail!("上传备份原图失败"),
            }
        } else if known.contains(&photo.id) {
            let response = agent.get(&url).set("Authorization", auth).call()?;
            ensure!(response.status() == 200, "无法下载原图");
            std::fs::create_dir_all(home().join("imports"))?;
            let tmp = file.with_extension("part");
            let result = (|| -> Result<()> {
                let mut input = response.into_reader();
                let mut output = std::fs::File::create(&tmp)?;
                let mut digest = Sha256::new();
                let mut buffer = [0; 65536];
                let mut size = 0;
                loop {
                    let count = input.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    size += count;
                    ensure!(size <= 64 << 20, "备份文件过大");
                    digest.update(&buffer[..count]);
                    output.write_all(&buffer[..count])?;
                }
                drop(output);
                ensure!(
                    format!("{:x}", digest.finalize()) == hash,
                    "备份原图校验失败"
                );
                std::fs::rename(&tmp, file)?;
                log("备份原图校验并恢复完成");
                Ok(())
            })();
            if result.is_err() {
                let _ = std::fs::remove_file(tmp);
            }
            result?;
        }
    }
    Ok(())
}

fn receive(state: &vault::Vault) -> Result<()> {
    use crate::{resident, system};
    // 只有本机允许远程操作时执行，已完成的命令保留确认记录，旧快照不会触发重放。
    for (key, row) in state
        .rows(&format!("c:{}:", state.device), true)
        .into_iter()
        .rev()
        .take(8)
    {
        if chrono::Utc::now().timestamp_millis() - row.at < 86_400_000 {
            match row.text.as_str() {
                "next" => system::rotate_local(false)?,
                "previous" => system::previous()?,
                "set" => {
                    let Some(p) = row
                        .photo
                        .as_ref()
                        .filter(|p| vault::available(p) && !state.blocked(p))
                    else {
                        continue;
                    };
                    if vault::imported(p).is_none()
                        && !p.url(false).is_some_and(|s| s.starts_with("https://"))
                    {
                        continue;
                    }
                    system::set_photo(p, None)?;
                }
                _ => continue,
            }
            resident::tray_command(resident::RELOAD);
            log("已处理绑定设备发送的换图请求");
        }
        vault::edit(|v| v.mark(key.to_owned(), false, None, "done"))?;
    }
    Ok(())
}
