# Builds the game and packs it into index.html, which opens straight from disk.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
# Keeps this PC's folder names out of the published game. The separator copes with spaces in the path.
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$([Environment]::GetFolderPath('UserProfile'))=home"
cargo build --release --target wasm32-unknown-unknown -p game
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item -LiteralPath target\wasm32-unknown-unknown\release\game.wasm -Destination web\game.wasm -Force
'{0:N2} MB' -f ((Get-Item -LiteralPath web\game.wasm).Length / 1MB)
node tools\bundle.mjs
exit $LASTEXITCODE
