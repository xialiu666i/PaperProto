#![cfg_attr(windows, windows_subsystem = "windows")]
mod accent;
#[cfg(windows)]
mod cloud;
mod data;
#[cfg(windows)]
mod draw;
mod gallery;
mod layout;
#[cfg(windows)]
mod menu;
mod pictures;
#[cfg(windows)]
mod resident;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod ui;
mod update;
mod vault;

fn log(message: &str) {
    use std::io::Write;
    let path = data::home().join("lanyu.log");
    if path.metadata().is_ok_and(|m| m.len() > 512 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("old"));
    }
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(
            log,
            "{} {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            message
        );
    }
}
#[cfg(windows)]
fn main() {
    if let Err(e) = resident::start() {
        log(&format!("岚屿运行失败：{e:#}"));
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("请构建 Windows x64 目标");
}
