<#
.SYNOPSIS
  Lista los archivos y las claves del registro que escribe el instalador, y si existen.
.DESCRIPTION
  Después de instalar, todo debe aparecer como «existe». Después de desinstalar, todo debe
  aparecer como «no está», salvo la carpeta del programa durante unos segundos (un proceso
  aparte la borra cuando el visor termina). Las claves son las de register() en
  crates/visor/src/install.rs. Solo lee.
#>
$dir = "$env:LOCALAPPDATA\Programs\Visor HEIC"
$thumb = '{e357fccd-a995-4576-b01f-234630154e96}'
$clsid = '{CDE9C3A0-D01D-4F04-8D91-77E2BA0487E9}'
function Estado([bool]$ok, [string]$what) { "{0,-8} {1}" -f $(if ($ok) { 'existe' } else { 'no está' }), $what }

'--- Archivos'
Estado (Test-Path "$dir\visor-heic.exe") "$dir\visor-heic.exe"
Estado (Test-Path "$dir\heic-thumb.dll") "$dir\heic-thumb.dll"
Estado (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Visor HEIC.lnk") 'Acceso directo del menú Inicio'

'--- Claves del registro (HKCU)'
$keys = @(
  'Software\Classes\VisorHEIC.Image\shell\open\command',
  'Software\Classes\Applications\visor-heic.exe\shell\open\command',
  'Software\VisorHEIC\Capabilities\FileAssociations',
  "Software\Classes\CLSID\$clsid\InprocServer32",
  'Software\Microsoft\Windows\CurrentVersion\Uninstall\VisorHEIC'
)
foreach ($ext in '.heic', '.heif', '.hif') {
  $keys += "Software\Classes\SystemFileAssociations\$ext\shell\VisorHEIC.Ver\command"
  $keys += "Software\Classes\SystemFileAssociations\$ext\shell\VisorHEIC.Convertir\command"
  $keys += "Software\Classes\$ext\ShellEx\$thumb"
  $keys += "Software\Classes\SystemFileAssociations\$ext\ShellEx\$thumb"
}
foreach ($k in $keys) { Estado (Test-Path -LiteralPath "HKCU:\$k") $k }

'--- Valores'
$reg = Get-ItemProperty 'HKCU:\Software\RegisteredApplications' -ErrorAction SilentlyContinue
Estado ($null -ne $reg.'Visor HEIC') 'RegisteredApplications\Visor HEIC'
foreach ($ext in '.heic', '.heif', '.hif') {
  $owp = Get-ItemProperty "HKCU:\Software\Classes\$ext\OpenWithProgids" -ErrorAction SilentlyContinue
  Estado ($null -ne $owp.'VisorHEIC.Image') "$ext\OpenWithProgids\VisorHEIC.Image"
}
$iso = (Get-ItemProperty "HKCU:\Software\Classes\CLSID\$clsid" -ErrorAction SilentlyContinue).DisableProcessIsolation
"DisableProcessIsolation = $iso"

'--- Elección del usuario (la decide Windows, no el instalador)'
$fe = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.heic'
"UserChoiceLatest .heic: $((Get-ItemProperty "$fe\UserChoiceLatest\ProgId" -ErrorAction SilentlyContinue).ProgId)   (Windows 11)"
"UserChoice .heic:       $((Get-ItemProperty "$fe\UserChoice" -ErrorAction SilentlyContinue).ProgId)"
"RunOnce de limpieza pendiente: '$((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce' -ErrorAction SilentlyContinue).'VisorHEIC.Limpieza')'"
