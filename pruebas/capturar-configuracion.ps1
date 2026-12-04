<#
.SYNOPSIS
  Abre un enlace ms-settings:, captura la ventana de Configuración y la cierra.
.DESCRIPTION
  Sirvió para comprobar a qué página lleva el enlace de «Aplicaciones predeterminadas» con
  registeredAppUser. En Windows 11 abre la lista general, no la ficha de Visor HEIC,
  con el nombre codificado o sin codificar (ver la bitácora, 12:47).
.EXAMPLE
  .\capturar-configuracion.ps1 -Uri 'ms-settings:defaultapps?registeredAppUser=Visor%20HEIC' -Out configuracion.png
#>
param(
  [string]$Uri = 'ms-settings:defaultapps?registeredAppUser=Visor%20HEIC',
  [string]$Out = (Join-Path (Get-Location).Path 'configuracion.png')
)
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static IntPtr Find(string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      var sb = new StringBuilder(256); GetWindowTextW(h, sb, 256);
      var cb = new StringBuilder(256); GetClassNameW(h, cb, 256);
      if (IsWindowVisible(h) && cb.ToString() == "ApplicationFrameWindow" && sb.ToString().Contains(title)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
'@
Start-Process $Uri
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 30 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 300; $h = [W]::Find('Configuraci') }
if ($h -eq [IntPtr]::Zero) { 'No apareció la ventana de Configuración'; exit 1 }
Start-Sleep -Seconds 3
$r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
$bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc(); [W]::PrintWindow($h, $hdc, 2) | Out-Null; $g.ReleaseHdc($hdc); $g.Dispose()
$small = New-Object System.Drawing.Bitmap $bmp, ([int]($bmp.Width * 0.6)), ([int]($bmp.Height * 0.6)); $small.Save($Out)
[W]::PostMessageW($h, 0x0010, [IntPtr]0, [IntPtr]0) | Out-Null
'Captura guardada'
