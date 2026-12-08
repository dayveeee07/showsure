# Run with the project toolchain when installed, otherwise use Cargo on PATH.
$projectRoot = Split-Path -Parent $PSScriptRoot
$toolRoot = Join-Path $projectRoot '.build-tools'
$localCargo = Join-Path $toolRoot 'cargo/bin/cargo.exe'
if (Test-Path -LiteralPath $localCargo) {
    $env:CARGO_HOME = Join-Path $toolRoot 'cargo'
    $env:RUSTUP_HOME = Join-Path $toolRoot 'rustup'
    $env:Path = "$(Split-Path -Parent $localCargo);$env:Path"
    & $localCargo @args
} else {
    & cargo @args
}
exit $LASTEXITCODE
