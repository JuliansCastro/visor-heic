<#
.SYNOPSIS
  Pide al shell de Windows la miniatura de un archivo, como lo hace el Explorador, y la guarda en PNG.
.DESCRIPTION
  Usa IShellItemImageFactory con SIIGBF_THUMBNAILONLY, así que solo responde el proveedor de
  miniaturas registrado (para .heic, el de Visor HEIC). Muestra el HRESULT si falla.
  0x80040154 significa «clase no registrada» (ver la bitácora, 12:43). 0x8004B205 significa que
  la miniatura aún se está generando; el script reintenta unas veces antes de rendirse.
.EXAMPLE
  .\probar-miniatura.ps1 -File C:\Fotos\IMG_0001.HEIC -Out miniatura.png -Size 96
#>
param(
  [Parameter(Mandatory)][string]$File,
  [string]$Out = (Join-Path (Get-Location).Path 'miniatura.png'),
  [int]$Size = 256
)
if (-not (Test-Path -LiteralPath $File)) { "No existe: $File"; exit 1 }
$File = (Resolve-Path -LiteralPath $File).Path
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
[StructLayout(LayoutKind.Sequential)] public struct SIZE { public int cx, cy; }
[ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IShellItemImageFactory { [PreserveSig] int GetImage(SIZE size, int flags, out IntPtr phbm); }
public static class Thumb {
  [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateItemFromParsingName(string path, IntPtr pbc, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out object ppv);
  [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr h);
  public static IntPtr Get(string path, int size, out int hr) {
    Guid iid = typeof(IShellItemImageFactory).GUID; object o;
    SHCreateItemFromParsingName(path, IntPtr.Zero, ref iid, out o);
    IntPtr hbm; hr = ((IShellItemImageFactory)o).GetImage(new SIZE { cx = size, cy = size }, 0x8, out hbm); // SIIGBF_THUMBNAILONLY
    return hbm;
  }
}
'@
$hr = 0
# 0x8004B205 (WTS_E_EXTRACTIONPENDING): el shell aún la está generando; se reintenta.
for ($i = 0; $i -lt 5; $i++) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $h = [Thumb]::Get($File, $Size, [ref]$hr)
  $ms = $sw.ElapsedMilliseconds
  if ($hr -ne [int]0x8004B205) { break }
  Start-Sleep -Milliseconds 500
}
if ($hr -ne 0) { "GetImage HRESULT: 0x{0:X8} ({1} ms)" -f $hr, $ms; exit 1 }
$img = [System.Drawing.Image]::FromHbitmap($h)
"Miniatura: $($img.Width)x$($img.Height) en $ms ms"
$img.Save($Out); $img.Dispose(); [Thumb]::DeleteObject($h) | Out-Null
