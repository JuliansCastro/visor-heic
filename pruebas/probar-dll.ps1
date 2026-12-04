<#
.SYNOPSIS
  Carga la DLL de miniaturas y comprueba que exporta las funciones de un servidor COM.
.DESCRIPTION
  Un servidor COM en proceso necesita DllGetClassObject y DllCanUnloadNow. Si LoadLibrary
  falla, muestra el código de error de Windows.
.EXAMPLE
  .\probar-dll.ps1 -Dll "$env:LOCALAPPDATA\visor-heic-build\release\heic_thumb.dll"
#>
param([string]$Dll = "$env:LOCALAPPDATA\Programs\Visor HEIC\heic-thumb.dll")
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class K32 {
  [DllImport("kernel32", SetLastError=true, CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryW(string p);
  [DllImport("kernel32", SetLastError=true, CharSet=CharSet.Ansi)] public static extern IntPtr GetProcAddress(IntPtr h, string n);
}
'@
$h = [K32]::LoadLibraryW($Dll)
if ($h -eq [IntPtr]::Zero) { "LoadLibrary falló: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"; exit 1 }
"Cargada: $Dll"
foreach ($n in 'DllGetClassObject', 'DllCanUnloadNow') {
  $a = [K32]::GetProcAddress($h, $n)
  "{0,-18} {1}" -f $n, $(if ($a -ne [IntPtr]::Zero) { 'exportada' } else { 'FALTA' })
}
