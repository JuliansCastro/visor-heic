<#
.SYNOPSIS
  Ejecuta un programa, detecta las ventanas nuevas que aparecen, captura la primera y las cierra.
.DESCRIPTION
  Compara las ventanas visibles antes y después de lanzar el programa. Sirvió para ver qué
  mostraba Windows al pedir «Abrir con» desde Visor HEIC (clase Shell_Dialog: el aviso
  azul de «ve a Configuración») y para capturar el cuadro del instalador.
.EXAMPLE
  .\capturar-ventana-nueva.ps1 -Exe "$env:LOCALAPPDATA\Programs\Visor HEIC\visor-heic.exe" -Arguments '--set-default' -Out abrir-con.png
#>
param(
  [Parameter(Mandatory)][string]$Exe,
  [string]$Arguments,
  [string]$Out = (Join-Path (Get-Location).Path 'ventana.png')
)
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class NW {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static List<IntPtr> Visible() {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { RECT r; GetWindowRect(h, out r); if (IsWindowVisible(h) && r.R - r.L > 50) list.Add(h); return true; }, IntPtr.Zero);
    return list;
  }
  public static string Describe(IntPtr h) {
    var t = new StringBuilder(256); GetWindowTextW(h, t, 256); var c = new StringBuilder(256); GetClassNameW(h, c, 256);
    return "'" + t + "' [" + c + "]";
  }
}
'@
$before = [NW]::Visible()
# Start-Process no acepta una lista de argumentos vacía.
$p = if ($Arguments) { Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru } else { Start-Process -FilePath $Exe -PassThru }
$new = @()
for ($i = 0; $i -lt 30 -and $new.Count -eq 0; $i++) { Start-Sleep -Milliseconds 300; $new = @([NW]::Visible() | Where-Object { $before -notcontains $_ }) }
Start-Sleep -Seconds 2
$new = @([NW]::Visible() | Where-Object { $before -notcontains $_ })
foreach ($h in $new) { "Ventana nueva: $([NW]::Describe($h))" }
if ($new.Count -gt 0) {
  $h = $new[0]; $r = New-Object NW+RECT; [NW]::GetWindowRect($h, [ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc(); [NW]::PrintWindow($h, $hdc, 2) | Out-Null; $g.ReleaseHdc($hdc); $g.Dispose()
  $bmp.Save($Out)
  foreach ($h in $new) { [NW]::PostMessageW($h, 0x0010, [IntPtr]0, [IntPtr]0) | Out-Null }
}
Start-Sleep -Seconds 1
if (-not $p.HasExited) { $p.Kill() }
