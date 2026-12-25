use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    println!("cargo:rerun-if-changed=assets/app.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = fs::canonicalize("assets/app.ico").unwrap();
    let rc = out.join("app.rc");
    let version = env!("CARGO_PKG_VERSION");
    let numeric = version.replace('.', ",");
    fs::write(
        &rc,
        format!(
            r#"
32512 ICON "{}"
1 VERSIONINFO
 FILEVERSION {numeric},0
 PRODUCTVERSION {numeric},0
 FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "Lanyu Wallpaper\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "ProductName", "Lanyu\0"
   VALUE "ProductVersion", "{version}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,
            icon.display()
                .to_string()
                .trim_start_matches(r"\\?\")
                .replace('\\', "/")
        ),
    )
    .unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let dest = out.join(if msvc { "app.res" } else { "app.o" });
    let ok = if msvc {
        let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
            .join(r"Windows Kits\10\bin");
        let tool = fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|p| p.path().join("x64/rc.exe"))
            .filter(|p| p.is_file())
            .max()
            .unwrap_or_else(|| "rc.exe".into());
        Command::new(tool)
            .args(["/nologo", "/c65001", "/fo"])
            .arg(&dest)
            .arg(rc)
            .status()
    } else {
        Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()))
            .arg(rc)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&dest)
            .status()
    };
    assert!(ok.expect("Windows resource compiler").success());
    println!("cargo:rustc-link-arg={}", dest.display());
}
