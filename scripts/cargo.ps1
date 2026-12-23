# Pass arguments through to cargo, supplying RUSTUP_HOME when it is unset.
# On Windows, lld linking fails under non-ASCII project paths; keep target-dir on an ASCII
# path via a machine-local .cargo/config.toml that is not committed.
if (-not $env:RUSTUP_HOME -and (Test-Path 'C:\rust')) { $env:RUSTUP_HOME = 'C:\rust' }
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    $fallback = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path $fallback)) { throw 'cargo not found: install rustup or put cargo on PATH' }
    $cargo = Get-Item $fallback
}
& $cargo.Source @args
