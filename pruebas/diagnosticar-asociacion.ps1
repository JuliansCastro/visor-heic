<#
.SYNOPSIS
  Muestra qué aplicación y qué proveedor de miniaturas resuelve Windows para .heic.
.DESCRIPTION
  Consulta AssocQueryString (ProgID, app de «abrir», manejador de miniaturas), intenta crear
  la clase COM de miniaturas de Visor HEIC dentro y fuera del proceso, y lista las claves
  ShellEx que ve HKCR. Fue la prueba que reveló que la clase se creaba en proceso (0x00000000)
  pero no fuera de él (0x80040154): el Explorador aislaba las miniaturas en otro proceso.
  Solo lee; no cambia nada.
#>
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class A {
  [DllImport("shlwapi", CharSet = CharSet.Unicode)]
  public static extern int AssocQueryStringW(int flags, int str, string assoc, string extra, StringBuilder outp, ref uint len);
  [DllImport("ole32")] public static extern int CoCreateInstance(ref Guid clsid, IntPtr outer, int ctx, ref Guid iid, out IntPtr ppv);
  public static string Q(int flags, int str, string assoc, string extra) {
    var sb = new StringBuilder(1024); uint n = 1024;
    int hr = AssocQueryStringW(flags, str, assoc, extra, sb, ref n);
    return hr == 0 ? sb.ToString() : String.Format("(hr 0x{0:X8})", hr);
  }
}
'@
$ext = '{e357fccd-a995-4576-b01f-234630154e96}'
# ASSOCSTR_SHELLEXTENSION = 16, ASSOCSTR_PROGID = 20, ASSOCSTR_FRIENDLYAPPNAME = 4
"ProgID resuelto: $([A]::Q(0, 20, '.heic', $null))"
"App de 'open':   $([A]::Q(0, 4, '.heic', 'open'))"
"Manejador miniaturas (.heic): $([A]::Q(0, 16, '.heic', $ext))"
$clsid = [Guid]'CDE9C3A0-D01D-4F04-8D91-77E2BA0487E9'; $iunk = [Guid]'00000000-0000-0000-C000-000000000046'; $p = [IntPtr]::Zero
$hr = [A]::CoCreateInstance([ref]$clsid, [IntPtr]::Zero, 1, [ref]$iunk, [ref]$p)
"CoCreateInstance en proceso de nuestra clase: 0x{0:X8}" -f $hr
$hr = [A]::CoCreateInstance([ref]$clsid, [IntPtr]::Zero, 4, [ref]$iunk, [ref]$p)
"CoCreateInstance fuera de proceso (LOCAL_SERVER): 0x{0:X8}" -f $hr
'--- Claves ShellEx de miniaturas que ve HKCR para .heic:'
foreach ($k in "Registry::HKEY_CLASSES_ROOT\.heic\ShellEx\$ext", "Registry::HKEY_CLASSES_ROOT\SystemFileAssociations\.heic\ShellEx\$ext", "Registry::HKEY_CLASSES_ROOT\SystemFileAssociations\image\ShellEx\$ext", "HKLM:\Software\Classes\.heic\ShellEx\$ext", "HKLM:\Software\Classes\SystemFileAssociations\.heic\ShellEx\$ext") {
  $v = (Get-ItemProperty -LiteralPath $k -ErrorAction SilentlyContinue).'(default)'; "$k = $v"
}
'--- Elección del usuario («Abrir con → Siempre»):'
# Windows 11 la guarda en UserChoiceLatest\ProgId; UserChoice puede quedar con un valor viejo.
# No se llama $pid: es la variable automática de solo lectura $PID.
$fe = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.heic'
$latest = (Get-ItemProperty "$fe\UserChoiceLatest\ProgId" -ErrorAction SilentlyContinue).ProgId
$legacy = (Get-ItemProperty "$fe\UserChoice" -ErrorAction SilentlyContinue).ProgId
"UserChoiceLatest: $latest"
"UserChoice:       $legacy"
$progId = if ($latest) { $latest } else { $legacy }
if ($progId) { Get-ChildItem -LiteralPath "Registry::HKEY_CLASSES_ROOT\$progId" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name } }
"PerceivedType .heic: $((Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\.heic' -ErrorAction SilentlyContinue).PerceivedType)"
