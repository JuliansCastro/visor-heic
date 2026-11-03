# Compila Visor HEIC y genera dist\VisorHEIC-Instalador.exe (un solo archivo).
#
#   powershell -ExecutionPolicy Bypass -File build.ps1
#
# Requiere Rust (toolchain x86_64-pc-windows-gnu); no necesita Visual Studio.

$ErrorActionPreference = 'Continue'
$root = $PSScriptRoot
$version = '1.0.0'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
# La carpeta de compilación va fuera de OneDrive para no sincronizar cientos de MB.
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'visor-heic-build' }
$release = Join-Path $env:CARGO_TARGET_DIR 'release'
$stage = Join-Path $env:CARGO_TARGET_DIR 'stage'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $stage, $dist, (Join-Path $root 'assets') | Out-Null

function Invoke-Step([string]$what, [scriptblock]$cmd) {
    Write-Host "==> $what"
    & $cmd
    if ($LASTEXITCODE -ne 0) { Write-Host "ERROR: $what" -ForegroundColor Red; exit 1 }
}

Push-Location $root
try {
    Invoke-Step 'Compilando proveedor de miniaturas y herramienta de recursos' { cargo build --release -p heic-thumb -p winres }
    Copy-Item (Join-Path $release 'heic_thumb.dll') (Join-Path $stage 'heic-thumb.dll') -Force
    Invoke-Step 'Incrustando versión en la DLL' { & (Join-Path $release 'winres.exe') (Join-Path $stage 'heic-thumb.dll') $version 'Visor HEIC - miniaturas del Explorador' }

    $env:HEIC_THUMB_DLL = Join-Path $stage 'heic-thumb.dll'
    Invoke-Step 'Compilando el visor' { cargo build --release -p visor-heic }

    $out = Join-Path $dist 'VisorHEIC-Instalador.exe'
    Copy-Item (Join-Path $release 'visor-heic.exe') $out -Force
    Invoke-Step 'Incrustando ícono, manifiesto y versión' { & (Join-Path $release 'winres.exe') $out $version 'Visor HEIC' --app --ico (Join-Path $root 'assets\visor-heic.ico') }

    $size = [math]::Round((Get-Item $out).Length / 1MB, 1)
    Write-Host "Listo: $out ($size MB)" -ForegroundColor Green
}
finally {
    Pop-Location
}
