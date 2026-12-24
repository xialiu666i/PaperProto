# 发布 Windows 单文件 exe（自包含 .NET 运行时，无需另装 SDK）
# 用法：powershell -ExecutionPolicy Bypass -File windows\publish.ps1
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$proj = Join-Path $here "PaperProto.Windows\PaperProto.Windows.csproj"
$out  = Join-Path $here "dist\win-x64"

dotnet publish $proj -c Release -r win-x64 --self-contained true `
  -p:PublishSingleFile=true `
  -p:IncludeNativeLibrariesForSelfExtract=true `
  -p:EnableCompressionInSingleFile=true `
  -p:DebugType=none `
  -o $out

if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed (exit $LASTEXITCODE)" }
Get-ChildItem $out | Select-Object Name, Length
Write-Host ""
Write-Host ("Output: " + (Join-Path $out "PaperProto.exe"))
