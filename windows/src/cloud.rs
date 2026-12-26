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
        write(FILE, &Self::default())?;
        unsafe {
            CredDeleteW(self.target().as_ptr(), CRED_TYPE_GENERIC, 0);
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
pub fn sync() -> Result<()> {
    let _guard = lock("sync.lock")?;
    let mut cfg = config()?;
    ensure!(cfg.address.starts_with("https://"), "请先连接同步服务");
    let endpoint = format!("{}/lanyu-v1.json", cfg.address);
    let auth = cfg.auth()?;
    let mut agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(30));
    if let Some(proxy) = crate::system::proxy() {
        agent = agent.proxy(proxy);
    }
    let agent = agent.build();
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
        let latest = config()?;
        ensure!(
            latest.address == cfg.address && latest.account == cfg.account,
            "账号已切换"
        );
        // 网络往返期间不持有库锁。写回前先读取本机新增操作。
        let mut result = Ok(());
        let mut state = vault::edit(|v| {
            result = v.merge(remote);
            let current = v.photos(&format!("h:{}:", v.device), true);
            v.mark(format!("d:{}", v.device), true, current.first(), &cfg.label);
        })?;
        result?;
        state.doc.records.retain(|_, r| {
            r.photo
                .as_ref()
                .is_none_or(|p| vault::imported(p).is_none())
        });
        let sent = agent
            .put(&endpoint)
            .set("Authorization", &auth)
            .set(condition, &tag)
            .set("Content-Type", "application/json")
            .send_bytes(&serde_json::to_vec(&state.doc)?);
        match sent {
            Ok(r) if (200..300).contains(&r.status()) => {
                let updated = config()?;
                if updated.address == cfg.address && updated.account == cfg.account {
                    cfg = updated;
                    cfg.last = chrono::Local::now().format("%m-%d %H:%M").to_string();
                    write(FILE, &cfg)?;
                }
                log("壁纸库同步完成");
                return Ok(());
            }
            Err(ureq::Error::Status(412, _)) => log("云端版本冲突，重新合并"),
            _ => bail!("上传壁纸库失败，请检查目录写权限"),
        }
    }
    bail!("多设备正在写入，请稍后重试")
}
