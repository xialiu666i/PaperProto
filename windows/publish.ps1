# 发布 Windows x64 原生单文件。安装 Rust MSVC 工具链和 Windows SDK 后运行本脚本。
$ErrorActionPreference = "Stop"
$target = "x86_64-pc-windows-msvc"
$manifest = Join-Path $PSScriptRoot "Cargo.toml"
$buildDir = Join-Path $PSScriptRoot "target"
$out = Join-Path $PSScriptRoot "dist\win-x64"

cargo build --release --locked --target $target --manifest-path $manifest --target-dir $buildDir
if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
New-Item -ItemType Directory -Path $out -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $buildDir "$target\release\lanyu.exe") -Destination (Join-Path $out "岚屿.exe") -Force
Get-Item -LiteralPath (Join-Path $out "岚屿.exe") | Select-Object FullName, Length
