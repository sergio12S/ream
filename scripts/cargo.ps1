# 统一构建入口：补齐 rustup 位置后把参数原样透传给 cargo。
# Windows 下项目位于中文路径时 lld 链接会失败，需要把 target-dir 指到纯 ASCII 路径；
# 这项按机器配置，写在 .cargo/config.toml，不入库。
if (-not $env:RUSTUP_HOME -and (Test-Path 'C:\rust')) { $env:RUSTUP_HOME = 'C:\rust' }
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    $fallback = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path $fallback)) { throw 'cargo not found: install rustup or put cargo on PATH' }
    $cargo = Get-Item $fallback
}
& $cargo.Source @args
