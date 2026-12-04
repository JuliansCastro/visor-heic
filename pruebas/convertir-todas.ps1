<#
.SYNOPSIS
  Convierte a JPG todas las fotos HEIC de una carpeta con el ejemplo «convert» de heic-core
  y cuenta aciertos, fallos y tiempo total.
.DESCRIPTION
  Convierte las fotos una por una, sin paralelismo, para medir el núcleo por separado del
  visor. Primero compila el ejemplo:
    cargo build --release -p heic-core --example convert
  Las fotos originales no se modifican.
.EXAMPLE
  .\convertir-todas.ps1 -Carpeta C:\Fotos -Salida $env:TEMP\jpg
#>
param(
  [Parameter(Mandatory)][string]$Carpeta,
  [Parameter(Mandatory)][string]$Salida,
  [string]$Convert = $(
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$env:LOCALAPPDATA\visor-heic-build" }
    "$target\release\examples\convert.exe"
  )
)
if (-not (Test-Path $Convert)) { "No encuentro $Convert. Compílalo con: cargo build --release -p heic-core --example convert"; exit 1 }
New-Item -ItemType Directory -Force $Salida | Out-Null
$fotos = Get-ChildItem -LiteralPath $Carpeta -File | Where-Object { $_.Extension -match '^\.(heic|heif|hif)$' }
$ok = 0; $fallos = 0
$sw = [Diagnostics.Stopwatch]::StartNew()
foreach ($f in $fotos) {
  $out = & $Convert $f.FullName (Join-Path $Salida "$($f.BaseName).jpg") 2>&1
  if ($LASTEXITCODE -eq 0) { $ok++ } else { $fallos++; "FALLO $($f.Name): $out" }
}
"OK=$ok FALLOS=$fallos tiempo=$([math]::Round($sw.Elapsed.TotalSeconds, 1)) s"
