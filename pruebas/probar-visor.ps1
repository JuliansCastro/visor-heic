<#
.SYNOPSIS
  Abre el visor con una foto, pasa a la siguiente, hace zoom y guarda una captura de cada paso.
.DESCRIPTION
  Envía a la ventana los mismos mensajes que el teclado y el ratón (flecha derecha y rueda)
  y muestra su título después de cada paso: foto, posición en la carpeta, resolución y zoom.
  Abre una ventana real en la pantalla y la cierra al terminar.
.EXAMPLE
  .\probar-visor.ps1 -Photo C:\Fotos\IMG_0001.HEIC -OutDir $env:TEMP
#>
param(
  [string]$Exe = "$env:LOCALAPPDATA\Programs\Visor HEIC\visor-heic.exe",
  [Parameter(Mandatory)][string]$Photo,
  [string]$OutDir = (Get-Location).Path
)
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class U {
  [DllImport("user32")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
'@
function Shot($h, $name) {
  $r = New-Object U+RECT; [U]::GetWindowRect($h, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
  [U]::PrintWindow($h, $hdc, 2) | Out-Null; $g.ReleaseHdc($hdc); $g.Dispose()
  $small = New-Object System.Drawing.Bitmap $bmp, ([int]($bmp.Width / 2)), ([int]($bmp.Height / 2))
  $small.Save((Join-Path $OutDir $name)); $bmp.Dispose(); $small.Dispose()
  $sb = New-Object Text.StringBuilder 512; [U]::GetWindowTextW($h, $sb, 512) | Out-Null
  "$name -> titulo: $sb"
}
$p = Start-Process -FilePath $Exe -ArgumentList "`"$Photo`"" -PassThru
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 50 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 200; $p.Refresh(); $h = $p.MainWindowHandle }
if ($h -eq [IntPtr]::Zero) { 'No apareció la ventana del visor'; exit 1 }
Start-Sleep -Milliseconds 1500
Shot $h 'visor-1-abierta.png'
# Flecha derecha -> siguiente foto
[U]::PostMessageW($h, 0x0100, [IntPtr]0x27, [IntPtr]0) | Out-Null
Start-Sleep -Milliseconds 1200
Shot $h 'visor-2-siguiente.png'
# Rueda del ratón: 4 pasos de zoom sobre el centro de la ventana
$r = New-Object U+RECT; [U]::GetWindowRect($h, [ref]$r) | Out-Null
$cx = [int](($r.L + $r.R) / 2); $cy = [int](($r.T + $r.B) / 2)
$lp = [IntPtr](($cy -shl 16) -bor ($cx -band 0xFFFF))
for ($i = 0; $i -lt 4; $i++) { [U]::PostMessageW($h, 0x020A, [IntPtr](120 -shl 16), $lp) | Out-Null; Start-Sleep -Milliseconds 150 }
Start-Sleep -Milliseconds 600
Shot $h 'visor-3-zoom.png'
# La memoria se lee antes de cerrar: con el proceso terminado da 0.
$p.Refresh(); $mem = [math]::Round($p.PeakWorkingSet64 / 1MB)
[U]::PostMessageW($h, 0x0010, [IntPtr]0, [IntPtr]0) | Out-Null
Start-Sleep -Milliseconds 800
"proceso terminado: $($p.HasExited)"
"memoria máx (MB): $mem"
