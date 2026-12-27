$ErrorActionPreference = "Stop"

# Dossier du projet (là où se trouve ce script)
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$ffmpegSource = "C:\ffmpeg\bin"
$target = "x86_64-pc-windows-msvc"

if (-not (Test-Path (Join-Path $ffmpegSource "ffmpeg.exe"))) {
    throw "ffmpeg.exe introuvable dans $ffmpegSource. Vérifie ton installation FFmpeg."
}

if (-not (Test-Path (Join-Path $ffmpegSource "ffprobe.exe"))) {
    throw "ffprobe.exe introuvable dans $ffmpegSource. Vérifie ton installation FFmpeg."
}

Write-Host "[1/4] Vérification de la cible Windows x64..." -ForegroundColor Cyan
rustup target add $target
if ($LASTEXITCODE -ne 0) { throw "Impossible d'installer la cible Rust $target." }

Write-Host "[2/4] Compilation de V-COMP en mode Release..." -ForegroundColor Cyan
$previousRustFlags = $env:RUSTFLAGS
try {
    # Lie statiquement le runtime C/C++ lorsque les dépendances le permettent.
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    Push-Location $projectRoot
    cargo build --release --target $target
    if ($LASTEXITCODE -ne 0) { throw "La compilation de V-COMP a échoué." }
}
finally {
    Pop-Location
    if ($null -eq $previousRustFlags) {
        Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    }
    else {
        $env:RUSTFLAGS = $previousRustFlags
    }
}

Write-Host "[3/4] Création du dossier portable..." -ForegroundColor Cyan
$distRoot = Join-Path $projectRoot "dist"
$appFolder = Join-Path $distRoot "V-COMP"
$toolsFolder = Join-Path $appFolder "ffmpeg"
$exeSource = Join-Path $projectRoot "target\$target\release\videocompressor.exe"

if (-not (Test-Path $exeSource)) {
    throw "Exécutable compilé introuvable : $exeSource"
}

if (Test-Path $appFolder) {
    Remove-Item $appFolder -Recurse -Force
}

New-Item -ItemType Directory -Path $toolsFolder -Force | Out-Null
Copy-Item $exeSource (Join-Path $appFolder "V-COMP.exe") -Force

# Copie FFmpeg, FFprobe et leurs éventuelles DLL dépendantes.
Copy-Item (Join-Path $ffmpegSource "*") $toolsFolder -Recurse -Force

$readme = @"
V-COMP - VERSION PORTABLE WINDOWS x64

UTILISATION
1. Gardez V-COMP.exe et le dossier ffmpeg ensemble.
2. Lancez V-COMP.exe.
3. Aucun Rust ni FFmpeg préinstallé n'est requis sur le PC cible.

CONTENU
- V-COMP.exe : l'application
- ffmpeg\ffmpeg.exe : encodage vidéo
- ffmpeg\ffprobe.exe : lecture des informations vidéo
- autres fichiers de ffmpeg\ : éventuelles DLL nécessaires à FFmpeg

COMPATIBILITE
Cette archive est compilée pour Windows x64 (Windows 10/11). Elle n'est pas
une version macOS, Linux, Windows 32 bits ou ARM64 native.

LICENCE FFmpeg
V-COMP utilise FFmpeg et l'encodeur libx264. Les conditions de redistribution
dépendent précisément de la configuration de la compilation FFmpeg fournie.
Avant de partager cette archive, consultez la licence et les obligations de
redistribution de la version FFmpeg utilisée : https://ffmpeg.org/legal.html
Conservez les notices de licence et les sources correspondantes exigées par
la licence de cette compilation.
"@
Set-Content -Path (Join-Path $appFolder "LISEZ-MOI.txt") -Value $readme -Encoding UTF8

# Si des notices FFmpeg sont présentes à la racine de C:\ffmpeg, les inclure.
Get-ChildItem "C:\ffmpeg" -File -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^(LICENSE|COPYING|README)' } |
    Copy-Item -Destination $appFolder -Force

Write-Host "[4/4] Création de l'archive ZIP..." -ForegroundColor Cyan
$zipPath = Join-Path $distRoot "V-COMP-Windows-x64.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path $appFolder -DestinationPath $zipPath -CompressionLevel Optimal

Write-Host "Terminé !" -ForegroundColor Green
Write-Host "Dossier portable : $appFolder"
Write-Host "Archive à partager : $zipPath"
