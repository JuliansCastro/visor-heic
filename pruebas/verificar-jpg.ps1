<#
.SYNOPSIS
  Abre un JPG con el decodificador de Windows y muestra su tamaño y etiquetas EXIF clave.
.DESCRIPTION
  Comprueba que el JPG que genera Visor HEIC lo lee Windows y que conserva el EXIF del iPhone,
  con la orientación ya corregida (Orientation = 1). Solo lee.
.EXAMPLE
  .\verificar-jpg.ps1 -Jpg C:\Fotos\JPG\IMG_0001.jpg
#>
param([Parameter(Mandatory)][string]$Jpg)
Add-Type -AssemblyName System.Drawing
$img = [System.Drawing.Image]::FromFile((Resolve-Path -LiteralPath $Jpg).Path)
"Tamaño: $($img.Width)x$($img.Height)"
$tags = @(@(0x0112, 'Orientation'), @(0x010F, 'Make'), @(0x0110, 'Model'), @(0x9003, 'DateTimeOriginal'))
foreach ($t in $tags) {
  $id, $name = $t
  try {
    $p = $img.GetPropertyItem($id)
    $v = if ($p.Type -eq 2) { [Text.Encoding]::ASCII.GetString($p.Value).Trim([char]0) } else { [BitConverter]::ToUInt16($p.Value, 0) }
    "{0:X4} {1,-16} = {2}" -f $id, $name, $v
  } catch { "{0:X4} {1,-16} = (no está)" -f $id, $name }
}
$img.Dispose()
