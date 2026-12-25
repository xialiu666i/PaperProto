use crate::{gallery::http, log};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Write},
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PAGE: &str = "https://github.com/xialiu666i/PaperProto/releases/latest";
#[derive(Clone)]
pub struct Release {
    pub version: String,
    pub size: u64,
    hash: String,
}
fn parts(v: &str) -> Result<[u32; 3]> {
    let nums = v
        .split('.')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()?;
    let [a, b, c]: [u32; 3] = nums
        .try_into()
        .map_err(|_| anyhow::anyhow!("版本格式异常"))?;
    ensure!(format!("{a}.{b}.{c}") == v, "版本格式异常");
    Ok([a, b, c])
}
fn parse(json: Value) -> Result<Option<Release>> {
    ensure!(
        json["draft"] == false && json["prerelease"] == false,
        "非正式版本"
    );
    let version = json["tag_name"]
        .as_str()
        .and_then(|v| v.strip_prefix('v'))
        .context("缺少版本号")?;
    if parts(version)? <= parts(VERSION)? {
        return Ok(None);
    }
    let name = format!("Lanyu-Windows-{version}-x64.exe");
    let asset = json["assets"]
        .as_array()
        .context("缺少附件")?
        .iter()
        .find(|a| a["name"] == name)
        .context("缺少 Windows 安装包")?;
    let size = asset["size"].as_u64().context("大小无效")?;
    let hash = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("缺少校验值")?;
    ensure!(
        size > 0 && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "校验信息无效"
    );
    Ok(Some(Release {
        version: version.into(),
        size,
        hash: hash.to_lowercase(),
    }))
}
fn load(url: &str) -> Result<Option<Release>> {
    parse(http().get(url).call()?.into_json()?)
}
pub fn check() -> Result<Option<Release>> {
    load("https://api.github.com/repos/xialiu666i/PaperProto/releases/latest").or_else(|e| {
        log(&format!("切换到备用更新清单：{e}"));
        load(&format!("{PAGE}/download/Lanyu-update.json"))
    })
}
pub fn download(release: Release, cancel: &AtomicBool, progress: impl Fn(u64)) -> Result<PathBuf> {
    // 严格从本项目版本化附件下载，校验成功前不替换正在运行的程序。
    let v = release.version;
    let path = env::current_exe()?.with_extension("exe.lanyu-part");
    let url = format!(
        "https://github.com/xialiu666i/PaperProto/releases/download/v{v}/Lanyu-Windows-{v}-x64.exe"
    );
    let mut stream = http()
        .get(&url)
        .timeout(Duration::from_secs(900))
        .call()?
        .into_reader();
    let result = (|| -> Result<()> {
        let mut file = fs::File::create(&path)?;
        let mut digest = Sha256::new();
        let mut chunk = [0u8; 65536];
        let mut received = 0;
        let mut percent = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("已取消更新");
            }
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            received += n as u64;
            ensure!(received <= release.size, "更新包大小不符");
            file.write_all(&chunk[..n])?;
            digest.update(&chunk[..n]);
            let current = 100 * received / release.size;
            if current != percent {
                percent = current;
                progress(percent);
            }
        }
        ensure!(
            received == release.size && format!("{:x}", digest.finalize()) == release.hash,
            "更新包校验失败"
        );
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}
pub fn install(path: PathBuf, tray_pid: u32) -> Result<()> {
    let exe = env::current_exe()?;
    let backup = exe.with_extension("exe.lanyu-backup");
    fs::rename(&exe, &backup)?;
    let result = fs::rename(path, &exe).and_then(|_| {
        Command::new(&exe)
            .arg("--after-update")
            .arg(std::process::id().to_string())
            .arg(tray_pid.to_string())
            .spawn()
    });
    if let Err(e) = result {
        fs::rename(backup, exe)?;
        return Err(e.into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_release() {
        assert!(parts("0.10.0").unwrap() > parts("0.9.0").unwrap());
        assert!(parts("0.9.0-beta").is_err());
        assert!(parse(
            serde_json::json!({"tag_name":"v9.9.9","draft":false,"prerelease":false,"assets":[]})
        )
        .is_err());
    }
}
