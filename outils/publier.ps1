# Prépare une version : essais, programme, signature. Ne met rien en ligne.
#   powershell -File outils\publier.ps1
$ErrorActionPreference = 'Continue'
Set-Location (Split-Path $PSScriptRoot)
$v = [regex]::Match((Get-Content Cargo.toml -Raw), 'version = "([\d.]+)"').Groups[1].Value
if ((Get-Content tauri.conf.json -Raw | ConvertFrom-Json).version -ne $v) { throw 'Cargo.toml et tauri.conf.json ne disent pas la même version' }
function Verifier { if ($LASTEXITCODE) { throw 'arrêt : une étape a échoué' } }
cargo test --quiet; Verifier
# Les chemins de ce PC ne partent pas dans le programme public. Dossier à part : la compilation de tous les jours reste rapide.
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo\registry\src=lib$([char]31)--remap-path-prefix=$PWD=brise"
cargo build --release --locked --target-dir target\public; Verifier
$env:CARGO_ENCODED_RUSTFLAGS = $null
New-Item -ItemType Directory -Force publier | Out-Null
Copy-Item target\public\release\brise.exe publier\Brise-Installation.exe -Force
cargo run --quiet --example signer -- signer publier\Brise-Installation.exe $v; Verifier
"Brise $v est prête dans publier : Brise-Installation.exe et version.json, à joindre tous les deux à la version v$v."
