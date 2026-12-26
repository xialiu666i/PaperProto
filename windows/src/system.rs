use crate::{data::*, gallery, log, pictures};
use anyhow::{bail, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    env,
    ffi::{c_void, OsStr},
    fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, GUID},
    Win32::{System::Com::*, UI::WindowsAndMessaging::*},
};
use winreg::{enums::*, RegKey, RegValue};

const DESKTOP: &str = r"Control Panel\Desktop";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const BACKUP: &str = "system-accent-backup.json";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
fn remove(key: &RegKey, name: &str) -> io::Result<()> {
    match key.delete_value(name) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}
pub fn startup(enabled: bool) -> Result<()> {
    let (key, _) = user().create_subkey(RUN)?;
    if enabled {
        let command = format!("\"{}\" --startup", env::current_exe()?.display());
        if key.get_value::<String, _>("PaperProto").ok() != Some(command.clone()) {
            key.set_value("PaperProto", &command)?;
            log("已登记轻量托盘自启");
        }
    } else {
        remove(&key, "PaperProto")?;
    }
    Ok(())
}
pub fn proxy() -> Option<ureq::Proxy> {
    if ["https_proxy", "HTTPS_PROXY", "ALL_PROXY"]
        .iter()
        .any(|key| env::var_os(key).is_some())
    {
        return None;
    }
    let key = user()
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    let raw = key.get_value::<String, _>("ProxyServer").ok()?;
    let address = raw
        .split(';')
        .find_map(|v| v.strip_prefix("https="))
        .unwrap_or(&raw);
    ureq::Proxy::new(address).ok()
}
pub fn dark(settings: &Settings) -> bool {
    match settings.appearance.as_str() {
        "dark" => true,
        "light" => false,
        _ => {
            user()
                .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
                .unwrap_or(1)
                == 0
        }
    }
}
pub fn current() -> Option<PathBuf> {
    user()
        .open_subkey(DESKTOP)
        .and_then(|k| k.get_value::<String, _>("Wallpaper"))
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let t = home()
                .parent()?
                .join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
            t.is_file().then_some(t)
        })
}
const COLORS: [(&str, &str, &str); 7] = [
    (DWM, "AccentColor", "accentColor"),
    (DWM, "ColorizationColor", "colorizationColor"),
    (DWM, "ColorizationAfterglow", "colorizationAfterglow"),
    (DWM, "AutoColorization", "autoColorization"),
    (EXPLORER, "AccentColorMenu", "accentColorMenu"),
    (EXPLORER, "StartColorMenu", "startColorMenu"),
    (DESKTOP, "AutoColorization", "desktopAutoColorization"),
];

fn snapshot() -> Result<Value> {
    let mut state = json!({"hasDesktopSettings":true});
    for (path, name, field) in COLORS {
        let key = user().create_subkey(path)?.0;
        state[field] = match key.get_value::<u32, _>(name) {
            Ok(value) => json!(value),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(e.into()),
        };
    }
    let explorer = user().open_subkey(EXPLORER)?;
    state["accentPalette"] = match explorer.get_raw_value("AccentPalette") {
        Ok(v) => json!(STANDARD.encode(v.bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(e.into()),
    };
    Ok(state)
}
fn write_colors(state: &Value) -> Result<()> {
    let extended = state["hasDesktopSettings"].as_bool() == Some(true);
    for (path, name, field) in COLORS {
        if path == DESKTOP && !extended {
            continue;
        }
        let key = user().open_subkey_with_flags(path, KEY_SET_VALUE)?;
        if let Some(v) = state[field].as_u64() {
            key.set_value(name, &(v as u32))?;
        } else {
            remove(&key, name)?;
        }
    }
    if extended {
        let explorer = user().open_subkey_with_flags(EXPLORER, KEY_SET_VALUE)?;
        if let Some(s) = state["accentPalette"].as_str() {
            explorer.set_raw_value(
                "AccentPalette",
                &RegValue {
                    vtype: REG_BINARY,
                    bytes: STANDARD.decode(s)?,
                },
            )?;
        } else {
            remove(&explorer, "AccentPalette")?;
        }
    }
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            w!("ImmersiveColorSet") as isize,
            SMTO_ABORTIFHUNG,
            500,
            null_mut(),
        );
        if let Some(argb) = state["colorizationColor"].as_u64() {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_DWMCOLORIZATIONCOLORCHANGED,
                argb as usize,
                0,
                SMTO_ABORTIFHUNG,
                500,
                null_mut(),
            );
        }
    }
    Ok(())
}
pub fn sync(color: Option<[u8; 3]>) -> Result<()> {
    let _guard = lock("colors.lock")?;
    let restore = !settings()?.sync_system_accent;
    let exists = home().join(BACKUP).exists();
    if (restore && !exists) || (!restore && color.is_none()) {
        return Ok(());
    }
    let before = snapshot()?;
    let mut original = if exists {
        read(BACKUP)?
    } else {
        before.clone()
    };
    ensure!(original.get("accentColor").is_some(), "配色备份不完整");
    let mut next = original.clone();
    if !restore {
        // 沿用旧版首次同步时保存的原值，升级备份时只补录从未写过的桌面项。
        if !exists || original["hasDesktopSettings"] != true {
            original["desktopAutoColorization"] = before["desktopAutoColorization"].clone();
            original["accentPalette"] = before["accentPalette"].clone();
            original["hasDesktopSettings"] = json!(true);
            write(BACKUP, &original)?;
        }
        next = before.clone();
        let [r, g, b] = color.unwrap();
        for key in ["accentColor", "accentColorMenu", "startColorMenu"] {
            next[key] = json!(u32::from_le_bytes([r, g, b, 255]));
        }
        for key in ["colorizationColor", "colorizationAfterglow"] {
            next[key] = json!(u32::from_be_bytes([196, r, g, b]));
        }
        next["desktopAutoColorization"] = json!(0);
        let mut palette = before["accentPalette"]
            .as_str()
            .and_then(|v| STANDARD.decode(v).ok())
            .unwrap_or_default();
        palette.resize(32, 0);
        for i in 0usize..7 {
            let mix = i.abs_diff(3) as f64 * 0.2;
            for (j, c) in [r, g, b].iter().enumerate() {
                palette[4 * i + j] =
                    (*c as f64 * (1.0 - mix) + if i < 3 { 255.0 * mix } else { 0.0 }).round() as u8;
            }
        }
        next["accentPalette"] = json!(STANDARD.encode(palette));
        // 图库收到桌面变化时也会取色。换图任务已经同步过相同颜色时，避免再次广播。
        if next == before {
            return Ok(());
        }
    }
    if let Err(e) = write_colors(&next) {
        if let Err(err) = write_colors(&before) {
            log(&format!("配色回滚失败：{err}"));
        }
        return Err(e);
    }
    if restore {
        fs::remove_file(home().join(BACKUP))?;
    }
    Ok(())
}

// IDesktopWallpaper 只使用 SetWallpaper。传空显示器标识可同时设置所有屏幕。
unsafe fn set_all(path: *const u16) -> bool {
    let cls = windows_sys::Win32::UI::Shell::DesktopWallpaper;
    let iid = GUID::from_u128(0xb92b56a9_8b55_4e14_9a89_0199bbb6f93b);
    let hr = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    let mut object = null_mut();
    let mut success = false;
    if CoCreateInstance(&cls, null_mut(), CLSCTX_ALL, &iid, &mut object) >= 0 {
        #[repr(C)]
        struct Vtable {
            query: *const c_void,
            add_ref: *const c_void,
            release: unsafe extern "system" fn(*mut c_void) -> u32,
            set: unsafe extern "system" fn(*mut c_void, *const u16, *const u16) -> i32,
        }
        let table = *(object as *const *const Vtable);
        success = ((*table).set)(object, null(), path) >= 0;
        ((*table).release)(object);
    }
    if hr >= 0 {
        CoUninitialize();
    }
    success
}
fn apply(path: &Path, multi: bool) -> Result<()> {
    ensure!(path.is_file(), "壁纸文件已移走");
    let desktop = user().open_subkey_with_flags(DESKTOP, KEY_SET_VALUE)?;
    desktop.set_value("WallpaperStyle", &"10")?;
    desktop.set_value("TileWallpaper", &"0")?;
    let wide = wide(path);
    for _ in 0..2 {
        let ok = unsafe {
            (multi && set_all(wide.as_ptr()))
                || SystemParametersInfoW(
                    SPI_SETDESKWALLPAPER,
                    0,
                    wide.as_ptr() as *mut _,
                    SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                ) != 0
        };
        if ok {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    bail!("Windows 未能应用壁纸")
}
pub fn retarget(old: &Path, new: &Path) -> Result<()> {
    if let Some(path) = current() {
        if let Ok(relative) = path.strip_prefix(old) {
            apply(
                &new.join(relative),
                settings()?.auto_change.multi_monitor_single,
            )?;
        }
    }
    Ok(())
}
pub fn set_photo(photo: &Photo, expected: Option<(&Settings, bool)>) -> Result<()> {
    let file = pictures::original(photo)?;
    let _guard = lock("cache.lock")?;
    let s = settings()?;
    if let Some((old, automatic)) = expected {
        // 下载期间用户可能暂停或手动换图，丢弃过期结果，避免延迟覆盖。
        ensure!(crate::resident::tray_pid() != 0, "托盘已退出，放弃本次轮换");
        ensure!(
            old.rotation_filter() == s.rotation_filter()
                && old.random_source == s.random_source
                && old.auto_change == s.auto_change
                && old.last_change_at == s.last_change_at
                && (!automatic || (s.auto_change.enabled && !s.auto_change_paused)),
            "轮换条件已变更"
        );
    }
    let prepared = prepare_desktop(photo, &file, &s)?;
    apply(&prepared, s.auto_change.multi_monitor_single)?;
    change(|v| v.record_change(&photo.id))?;
    if let Err(e) = crate::vault::edit(|v| v.record(photo)) {
        log(&format!("记录壁纸历史失败：{e}"));
    }
    if s.sync_system_accent {
        if let Err(e) = pictures::color(&file).and_then(|c| sync(Some(c))) {
            log(&format!("同步配色失败：{e}"));
        }
    }
    Ok(())
}

// 生成单独的桌面副本，保留原图；交替使用两个文件，避免覆盖正在显示的文件。
fn prepare_desktop(photo: &Photo, file: &Path, s: &Settings) -> Result<PathBuf> {
    let focus = s
        .extra
        .get(&format!("crop.{}", photo.id))
        .and_then(Value::as_u64)
        .unwrap_or(50)
        .min(100);
    if focus == 50 && !s.blur && s.dim == 0 {
        return Ok(file.into());
    }
    let (sw, sh) = display_size();
    let (w, h) = image::image_dimensions(file)?;
    ensure!(
        u64::from(w) * u64::from(h) <= 60_000_000,
        "处理的图片尺寸过大"
    );
    let cw = (u64::from(h) * u64::from(sw) / u64::from(sh)).clamp(1, w as u64) as u32;
    let ch = (u64::from(w) * u64::from(sh) / u64::from(sw)).clamp(1, h as u64) as u32;
    let offset = |gap: u32| (u64::from(gap) * focus / 100) as u32;
    let mut image = image::open(file)?.crop_imm(offset(w - cw), offset(h - ch), cw, ch);
    if s.dim > 0 {
        image = image.brighten(-i32::from(s.dim) * 255 / 100);
    }
    if s.blur {
        image = image.blur(10.);
    }
    let mut dest = home().join("desktop-a.jpg");
    if current().as_ref() == Some(&dest) {
        dest = home().join("desktop-b.jpg");
    }
    image.save(&dest)?;
    Ok(dest)
}

pub fn rotate(automatic: bool) -> Result<()> {
    let _single = lock("rotation.lock")?;
    if crate::cloud::config().is_ok_and(|cfg| cfg.auto) {
        if let Err(e) = crate::cloud::sync() {
            log(&format!("轮换前同步失败，使用本机库：{e}"));
        }
    }
    let s = settings()?;
    if automatic && s.delay(chrono::Utc::now().timestamp()) != Some(std::time::Duration::ZERO) {
        return Ok(());
    }
    let screen = unsafe {
        GetSystemMetrics(SM_CXSCREEN) as f64 / GetSystemMetrics(SM_CYSCREEN).max(1) as f64
    };
    if let Some(dir) = s.watch.as_ref().filter(|dir| dir.is_dir()) {
        let mut photos = Vec::new();
        for entry in fs::read_dir(dir)?.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_file()) {
                if let Ok(photo) = crate::vault::import(&entry.path()) {
                    photos.push(photo);
                }
            }
        }
        crate::vault::edit(|v| {
            for photo in &photos {
                let key = format!("f:{}", photo.id);
                if !v.doc.records.contains_key(&key) {
                    v.mark(key, true, Some(photo), "");
                }
            }
        })?;
    }
    let queued: Option<(Settings, Photo)> = read("upcoming.json").unwrap_or_default();
    let valid = |old: &Settings| {
        old.rotation_filter() == s.rotation_filter()
            && old.random_source == s.random_source
            && old.auto_change == s.auto_change
            && old.smart == s.smart
            && old.avoid_days == s.avoid_days
            && old.last_change_at == s.last_change_at
    };
    let library = crate::vault::load()?;
    let incoming = library
        .rows(&format!("q:{}:", library.device), true)
        .into_iter()
        .rev()
        .find_map(|(k, r)| {
            r.photo
                .as_ref()
                .filter(|p| {
                    !library.blocked(p)
                        && p.matches(&s.rotation_filter(), &s.auto_change.orientation, screen)
                })
                .map(|p| (k, p))
        });
    let photo = match queued {
        _ if incoming.is_some() => incoming.unwrap().1.clone(),
        Some((old, p))
            if s.prefetch
                && valid(&old)
                && !crate::vault::load()?.blocked(&p)
                && p.file(&s.root(), false).is_file() =>
        {
            p
        }
        _ => gallery::pick(&s, true, screen)?,
    };
    set_photo(&photo, Some((&s, automatic)))?;
    if let Some((key, _)) = incoming {
        crate::vault::edit(|v| v.mark(key.to_string(), false, None, "done"))?;
    }
    if s.prefetch && s.auto_change.enabled {
        let next_settings = settings()?;
        if let Ok(next) = gallery::pick(&next_settings, true, screen) {
            if pictures::original(&next).is_ok() {
                write("upcoming.json", &(next_settings, next))?;
            }
        }
    }
    log(&format!(
        "轮换完成 {} {}",
        photo.source(),
        photo.resolution()
    ));
    Ok(())
}
