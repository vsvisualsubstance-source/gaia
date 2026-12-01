<#
Accesso automatico di Windows su una macchina senza schermo (touring): senza
una sessione aperta non partono Docker Desktop (MQTT, Node-RED) ne' le
attivita' GAIA-OPS-* (agent, Plancia, OSC bridge, video gateway, hotspot).
SSH e Tailscale invece partono comunque.

La password si scrive a mano nel terminale (non compare, non va nella
cronologia, non passa da nessun file): lo script la verifica e la salva
come segreto LSA "DefaultPassword" (cifrato, come Autologon di Sysinternals),
mai in chiaro nel registro.

Da un terminale con SSH interattivo (serve -t per poter scrivere la password):
  ssh -t touring "powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\autologon.ps1"
  ssh -t touring "powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\autologon.ps1 -Disattiva"

Contro: chi accende la macchina si trova dentro Windows senza password.
#>
param([string]$User = $env:USERNAME, [switch]$Disattiva)
$ErrorActionPreference = 'Stop'

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw 'Serve un utente amministratore.' }

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class GaiaLsa {
  [StructLayout(LayoutKind.Sequential)] struct LSA_UNICODE_STRING { public ushort Length; public ushort MaximumLength; public IntPtr Buffer; }
  [StructLayout(LayoutKind.Sequential)] struct LSA_OBJECT_ATTRIBUTES { public int Length; public IntPtr RootDirectory; public IntPtr ObjectName; public uint Attributes; public IntPtr SecurityDescriptor; public IntPtr SecurityQualityOfService; }
  [DllImport("advapi32.dll")] static extern uint LsaOpenPolicy(IntPtr SystemName, ref LSA_OBJECT_ATTRIBUTES ObjectAttributes, uint DesiredAccess, out IntPtr PolicyHandle);
  [DllImport("advapi32.dll")] static extern uint LsaStorePrivateData(IntPtr PolicyHandle, ref LSA_UNICODE_STRING KeyName, IntPtr PrivateData);
  [DllImport("advapi32.dll")] static extern uint LsaClose(IntPtr PolicyHandle);
  [DllImport("advapi32.dll")] static extern int LsaNtStatusToWinError(uint status);
  static LSA_UNICODE_STRING Str(string s) {
    var u = new LSA_UNICODE_STRING(); u.Buffer = Marshal.StringToHGlobalUni(s);
    u.Length = (ushort)(s.Length * 2); u.MaximumLength = (ushort)(s.Length * 2 + 2); return u;
  }
  // value null = cancella il segreto
  public static void Store(string key, string value) {
    var attr = new LSA_OBJECT_ATTRIBUTES(); IntPtr pol;
    uint st = LsaOpenPolicy(IntPtr.Zero, ref attr, 0x00000020, out pol);  // POLICY_CREATE_SECRET
    if (st != 0) throw new System.ComponentModel.Win32Exception(LsaNtStatusToWinError(st));
    var k = Str(key); IntPtr data = IntPtr.Zero; LSA_UNICODE_STRING v = new LSA_UNICODE_STRING();
    try {
      if (value != null) { v = Str(value); data = Marshal.AllocHGlobal(Marshal.SizeOf(v)); Marshal.StructureToPtr(v, data, false); }
      st = LsaStorePrivateData(pol, ref k, data);
      if (st == 0xC0000034 && value == null) st = 0;  // da cancellare ma non c'era
      if (st != 0) throw new System.ComponentModel.Win32Exception(LsaNtStatusToWinError(st));
    } finally {
      Marshal.FreeHGlobal(k.Buffer);
      if (v.Buffer != IntPtr.Zero) { Marshal.Copy(new byte[v.Length], 0, v.Buffer, v.Length); Marshal.FreeHGlobal(v.Buffer); }
      if (data != IntPtr.Zero) Marshal.FreeHGlobal(data);
      LsaClose(pol);
    }
  }
}
'@

$wl = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
if ($Disattiva) {
  Set-ItemProperty $wl AutoAdminLogon '0'
  [GaiaLsa]::Store('DefaultPassword', $null)
  'Accesso automatico disattivato, segreto cancellato.'
  return
}

$sec = Read-Host "Password di Windows di $User (non compare)" -AsSecureString
$b = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec)
try {
  $plain = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($b)
  Add-Type -AssemblyName System.DirectoryServices.AccountManagement
  $ctx = New-Object System.DirectoryServices.AccountManagement.PrincipalContext('Machine')
  if (-not $ctx.ValidateCredentials($User, $plain)) { throw "Password sbagliata per ${User}: niente modificato." }
  [GaiaLsa]::Store('DefaultPassword', $plain)
} finally {
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($b); $plain = $null
}
Set-ItemProperty $wl AutoAdminLogon '1'
Set-ItemProperty $wl DefaultUserName $User
Set-ItemProperty $wl DefaultDomainName $env:COMPUTERNAME
Remove-ItemProperty $wl DefaultPassword -ErrorAction SilentlyContinue   # mai in chiaro
Remove-ItemProperty $wl AutoLogonCount -ErrorAction SilentlyContinue    # senza limite di accessi
# "solo Windows Hello" impedisce l'accesso con password all'avvio
$pl = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\PasswordLess\Device'
if ((Get-ItemProperty $pl -ErrorAction SilentlyContinue).DevicePasswordLessBuildVersion -ne 0) {
  New-ItemProperty $pl -Name DevicePasswordLessBuildVersion -Value 0 -PropertyType DWord -Force | Out-Null
}
"Accesso automatico attivo per $env:COMPUTERNAME\$User (password verificata, salvata cifrata). Vale dal prossimo avvio."
