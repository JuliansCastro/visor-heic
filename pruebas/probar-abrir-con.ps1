<#
.SYNOPSIS
  Llama a SHOpenWithDialog («Abrir con») para un archivo con las banderas OAIF indicadas.
.DESCRIPTION
  Banderas OAIF que se probaron (ver la bitácora, 12:49 a 12:51):
    11 = ALLOW_REGISTRATION | REGISTER_EXT | FORCE_REGISTRATION  -> Windows 11 lo bloquea
     3 = ALLOW_REGISTRATION | REGISTER_EXT                       -> también bloqueado
     4 = EXEC
     5 = ALLOW_REGISTRATION | EXEC
  El diálogo bloqueado es un aviso azul que remite a Configuración. Combínalo con
  capturar-ventana-nueva.ps1 para capturar lo que aparece.
.EXAMPLE
  .\probar-abrir-con.ps1 -File C:\Fotos\IMG_0001.HEIC -Flags 3
#>
param(
  [Parameter(Mandatory)][string]$File,
  [int]$Flags = 4
)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class OW {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct OPENASINFO { public string pcszFile; public string pcszClass; public int oaifInFlags; }
  [DllImport("shell32", CharSet = CharSet.Unicode)] public static extern int SHOpenWithDialog(IntPtr hwnd, ref OPENASINFO info);
}
'@
$info = New-Object OW+OPENASINFO; $info.pcszFile = $File; $info.oaifInFlags = $Flags
"SHOpenWithDialog HRESULT: 0x{0:X8}" -f [OW]::SHOpenWithDialog([IntPtr]::Zero, [ref]$info)
