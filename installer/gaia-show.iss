; Setup.exe di Gaia Show (5/12/2026): Show, Console Audio e Regia con broker MQTT, bridge della
; Plancia e motori audio e video, accesi in background all'accesso (host\host.js). Gli show arrivano
; dalla Plancia di un altro PC (scheda SHOW dell'app Show). Si compila con installer\stage.ps1 -Setup.
; Cartella C:\GaiaShow: ricalca C:\gaia, cosi' bridge e motori trovano le loro cartelle da soli.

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
AppId={{6B0E3F7A-2C51-4B8E-9C1D-6A6F5D0C7E21}
AppName=Gaia Show
AppVersion={#AppVer} ({#Commit})
AppPublisher=Visual Substance
AppPublisherURL=https://visualsubstance.xyz
AppSupportURL=https://visualsubstance.xyz
AppUpdatesURL=https://visualsubstance.xyz
AppCopyright=Copyright (C) Visual Substance
DefaultDirName=C:\GaiaShow
DisableDirPage=no
DefaultGroupName=Gaia Show
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist\out
OutputBaseFilename=GaiaShow-Setup-{#AppVer}-{#Commit}
; icona di Visual Substance (dalla favicon del sito, 16-256 px) per il Setup; le app hanno le loro
SetupIconFile=visualsubstance.ico
UninstallDisplayIcon={app}\icons\show.ico
Compression=lzma2/fast
SolidCompression=no
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "video"; Description: "Motore video e Regia (installa GStreamer se manca)"
Name: "autostart"; Description: "Accendi i servizi (broker, Plancia, motori) all'accesso a Windows"
Name: "desktop"; Description: "Icone sul desktop"
Name: "firewall"; Description: "Regole del firewall: Plancia, broker e motori raggiungibili dagli altri PC, Ableton Link e orologio in UDP per l'app Show"

[Dirs]
; il bridge e i motori scrivono qui con l'utente normale
Name: "{app}"; Permissions: users-modify
Name: "{app}\data"
Name: "{app}\logs"
Name: "{app}\shows"
Name: "{app}\musica"
Name: "{app}\media\video"
Name: "{app}\plancia\data"
Name: "{app}\audio-engine\cache"
Name: "{app}\video-engine\cache"

[Files]
Source: "..\dist\stage\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
Source: "..\dist\downloads\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall
Source: "..\dist\downloads\{#GstExe}"; DestDir: "{tmp}"; Flags: deleteafterinstall; Tasks: video; Check: GstMissing

[InstallDelete]
; 12/12/2026: la "Regia video" a schede e' diventata la Regia (modalita' progetto): via i collegamenti vecchi
Type: files; Name: "{group}\Regia video.lnk"
Type: files; Name: "{autodesktop}\Regia video.lnk"

[Icons]
Name: "{group}\Show"; Filename: "{app}\target\release\gaia-show.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\show.ico"
Name: "{group}\Console Audio"; Filename: "{app}\target\release\gaia-console.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\console.ico"
Name: "{group}\Regia"; Filename: "{app}\target\release\gaia-regia.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\regia.ico"; Tasks: video
Name: "{group}\Plancia"; Filename: "http://localhost:8080/"
Name: "{group}\Servizi (stato e riavvio)"; Filename: "http://127.0.0.1:8797/"
Name: "{group}\Avvia servizi"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; IconFilename: "{app}\icons\show.ico"
Name: "{group}\Cartella degli show"; Filename: "{app}\shows"
Name: "{group}\Licenze"; Filename: "{app}\LICENZE.txt"
Name: "{group}\Visual Substance"; Filename: "https://visualsubstance.xyz"; IconFilename: "{app}\icons\visualsubstance.ico"
Name: "{autodesktop}\Show"; Filename: "{app}\target\release\gaia-show.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\show.ico"; Tasks: desktop
Name: "{autodesktop}\Console Audio"; Filename: "{app}\target\release\gaia-console.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\console.ico"; Tasks: desktop
Name: "{autodesktop}\Regia"; Filename: "{app}\target\release\gaia-regia.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\regia.ico"; Tasks: desktop and video
Name: "{commonstartup}\Gaia Show servizi"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; IconFilename: "{app}\icons\show.ico"; Tasks: autostart

[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "Runtime Visual C++..."; Flags: waituntilterminated
Filename: "{tmp}\{#GstExe}"; Parameters: "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /ALLUSERS"; StatusMsg: "GStreamer (motore video), qualche minuto..."; Flags: waituntilterminated; Tasks: video; Check: GstMissing
; firewall: prima si tolgono quelle di un'installazione precedente
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Gaia Show"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Gaia Show"" dir=in action=allow profile=any program=""{app}\node\node.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Gaia Show"" dir=in action=allow profile=any program=""{app}\target\release\gaia-audio.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Gaia Show"" dir=in action=allow profile=any program=""{app}\target\release\gaia-video.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
; app Show: Ableton Link (sessione della rete) e orologio dello show in UDP da un altro PC
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Gaia Show"" dir=in action=allow profile=any program=""{app}\target\release\gaia-show.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
; i servizi con l'utente che ha installato, non come amministratore
Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; Description: "Accendi adesso i servizi"; Flags: postinstall runasoriginaluser nowait
Filename: "http://127.0.0.1:8797/"; Description: "Apri lo stato dei servizi"; Flags: postinstall shellexec runasoriginaluser nowait unchecked

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -Command ""try {{ Invoke-RestMethod -Method Post http://127.0.0.1:8797/quit -TimeoutSec 5 | Out-Null; Start-Sleep 6 } catch {{}"""; Flags: runhidden waituntilterminated; RunOnceId: "StopHost"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Gaia Show"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFirewall"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\plancia\node_modules"
Type: filesandordirs; Name: "{app}\host\node_modules"

[Code]
function GstMissing: Boolean;
begin
  Result := not FileExists(ExpandConstant('{commonpf64}\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll'))
    and (GetEnv('GSTREAMER_1_0_ROOT_MSVC_X86_64') = '');
end;

// aggiornamento: l'avviatore acceso ferma i servizi e si chiude, cosi' i file si possono sostituire
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -Command "try { Invoke-RestMethod -Method Post http://127.0.0.1:8797/quit -TimeoutSec 5 | Out-Null; Start-Sleep 6 } catch {}"',
    '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
