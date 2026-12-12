; Setup della Regia Standalone (10/12/2026, docs/regia-standalone.md): la Regia video che fa tutto da
; sola, con il suo motore video (porta privata 8792, dati in %LOCALAPPDATA%\RegiaStandalone). Niente
; Node, broker, Plancia o motore audio. Apre anche i player bloccati (.regia-player).
; Si compila con installer\stage-standalone.ps1 -Setup.

#ifndef AppVer
  #define AppVer "0.0.0"
#endif
#ifndef Commit
  #define Commit "dev"
#endif
#ifndef GstExe
  #define GstExe "gstreamer-1.0-msvc-x86_64.exe"
#endif

[Setup]
AppId={{3D9A51C2-7E44-4F0B-A8E6-2B5C9D17F3A8}
AppName=Regia Standalone
AppVersion={#AppVer} ({#Commit})
AppPublisher=Visual Substance
AppPublisherURL=https://visualsubstance.xyz
AppSupportURL=https://visualsubstance.xyz
AppUpdatesURL=https://visualsubstance.xyz
AppCopyright=Copyright (C) Visual Substance
DefaultDirName={autopf}\Regia Standalone
DefaultGroupName=Regia Standalone
DisableProgramGroupPage=yes
; amministratore: GStreamer e il runtime Visual C++ si installano per tutto il PC
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist\out
OutputBaseFilename=RegiaStandalone-{#AppVer}
SetupIconFile=visualsubstance.ico
UninstallDisplayIcon={app}\icons\regia.ico
Compression=lzma2/fast
SolidCompression=no
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "desktop"; Description: "Icona sul desktop"
Name: "assoc"; Description: "Apri i file .regia-player (player bloccati) con la Regia Standalone"
Name: "firewall"; Description: "Regola del firewall per il motore video (sorgenti NDI e Ableton Link dalla rete)"

[Files]
Source: "..\dist\stage-sa\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
Source: "..\dist\downloads\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall
Source: "..\dist\downloads\{#GstExe}"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: GstMissing

[Icons]
Name: "{group}\Regia Standalone"; Filename: "{app}\regia-standalone.exe"; WorkingDir: "{app}"; IconFilename: "{app}\icons\regia.ico"
Name: "{group}\Guida"; Filename: "{app}\guida\index.html"
Name: "{group}\Licenze"; Filename: "{app}\LICENZE.txt"
Name: "{group}\Visual Substance"; Filename: "https://visualsubstance.xyz"; IconFilename: "{app}\icons\visualsubstance.ico"
Name: "{autodesktop}\Regia Standalone"; Filename: "{app}\regia-standalone.exe"; WorkingDir: "{app}"; IconFilename: "{app}\icons\regia.ico"; Tasks: desktop

[Registry]
; .regia-player -> la Regia Standalone apre il player bloccato (player.rs)
Root: HKA; Subkey: "Software\Classes\.regia-player"; ValueType: string; ValueName: ""; ValueData: "RegiaStandalone.Player"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RegiaStandalone.Player"; ValueType: string; ValueName: ""; ValueData: "Player della Regia"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RegiaStandalone.Player\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\regia.ico"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RegiaStandalone.Player\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\regia-standalone.exe"" ""%1"""; Tasks: assoc

[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "Runtime Visual C++..."; Flags: waituntilterminated
Filename: "{tmp}\{#GstExe}"; Parameters: "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /ALLUSERS"; StatusMsg: "GStreamer (motore video), qualche minuto..."; Flags: waituntilterminated; Check: GstMissing
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Regia Standalone"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Regia Standalone"" dir=in action=allow profile=any program=""{app}\gaia-video.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{app}\regia-standalone.exe"; Description: "Apri la Regia Standalone"; WorkingDir: "{app}"; Flags: postinstall runasoriginaluser nowait unchecked

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -Command ""{code:StopCmd}"""; Flags: runhidden waituntilterminated; RunOnceId: "StopApps"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Regia Standalone"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFirewall"

[Code]
function GstMissing: Boolean;
begin
  Result := not FileExists(ExpandConstant('{commonpf64}\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll'))
    and (GetEnv('GSTREAMER_1_0_ROOT_MSVC_X86_64') = '');
end;

// ferma Regia e motore di QUESTA installazione (per percorso: il motore video dello show, se c'e',
// ha lo stesso nome e non va toccato)
function StopCmd(Param: String): String;
begin
  Result := 'Get-Process | Where-Object { $_.Path -like ''' + ExpandConstant('{app}') + '\*'' } | Stop-Process -Force';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  if DirExists(ExpandConstant('{app}')) then
    Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'), '-NoProfile -Command "' + StopCmd('') + '"',
      '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
