; Setup.exe di Gaia Show (5/12/2026): Show, Console Audio e Regia con broker MQTT, bridge della
; Plancia e motori audio e video, accesi in background all'accesso (host\host.js). Gli show arrivano
; dalla Plancia di un altro PC (scheda SHOW dell'app Show). Si compila con installer\stage.ps1 -Setup.
; Con /DAudioOnly (stage.ps1 -Setup -Audio) e' il Setup di Gaia Audio: solo Console Audio e motore
; audio, in C:\GaiaAudio. I due usano le stesse porte: sulla stessa macchina ne va uno solo.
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
#define IdShow "6B0E3F7A-2C51-4B8E-9C1D-6A6F5D0C7E21"
#define IdAudio "D2A94C18-7F3B-4E05-A6D8-31B7C9E5F402"
#ifdef AudioOnly
  #define Nome "Gaia Audio"
  #define NomeFile "GaiaAudio"
  #define Id IdAudio
  #define IdAltro IdShow
  #define NomeAltro "Gaia Show"
  #define Stage "stage-audio"
  #define Icona "console.ico"
  #define FwTesto "Regole del firewall (senza, Windows chiede il permesso al primo avvio)"
#else
  #define Nome "Gaia Show"
  #define NomeFile "GaiaShow"
  #define Id IdShow
  #define IdAltro IdAudio
  #define NomeAltro "Gaia Audio"
  #define Stage "stage"
  #define Icona "show.ico"
  #define FwTesto "Regole del firewall: Plancia, broker e motori raggiungibili dagli altri PC, Ableton Link e orologio in UDP per l'app Show"
#endif

[Setup]
AppId={{{#Id}}
AppName={#Nome}
AppVersion={#AppVer} ({#Commit})
AppPublisher=Visual Substance
AppPublisherURL=https://visualsubstance.xyz
AppSupportURL=https://visualsubstance.xyz
AppUpdatesURL=https://visualsubstance.xyz
AppCopyright=Copyright (C) Visual Substance
DefaultDirName=C:\{#NomeFile}
DisableDirPage=no
DefaultGroupName={#Nome}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist\out
OutputBaseFilename={#NomeFile}-Setup-{#AppVer}-{#Commit}
; icona di Visual Substance (dalla favicon del sito, 16-256 px) per il Setup; le app hanno le loro
SetupIconFile=visualsubstance.ico
UninstallDisplayIcon={app}\icons\{#Icona}
Compression=lzma2/fast
SolidCompression=no
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
#ifndef AudioOnly
Name: "video"; Description: "Motore video e Regia (installa GStreamer se manca)"
#endif
Name: "autostart"; Description: "Accendi i servizi (broker, Plancia, motori) all'accesso a Windows"
Name: "desktop"; Description: "Icone sul desktop"
Name: "firewall"; Description: "{#FwTesto}"

[Dirs]
; il bridge e i motori scrivono qui con l'utente normale
Name: "{app}"; Permissions: users-modify
Name: "{app}\data"
Name: "{app}\logs"
#ifndef AudioOnly
Name: "{app}\shows"
#endif
Name: "{app}\musica"
#ifndef AudioOnly
Name: "{app}\media\video"
#endif
Name: "{app}\plancia\data"
Name: "{app}\audio-engine\cache"
#ifndef AudioOnly
Name: "{app}\video-engine\cache"
#endif

[Files]
Source: "..\dist\{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
Source: "..\dist\downloads\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall
#ifndef AudioOnly
Source: "..\dist\downloads\{#GstExe}"; DestDir: "{tmp}"; Flags: deleteafterinstall; Tasks: video; Check: GstMissing
#endif

#ifndef AudioOnly
[InstallDelete]
; 12/12/2026: la "Regia video" a schede e' diventata la Regia (modalita' progetto): via i collegamenti vecchi
Type: files; Name: "{group}\Regia video.lnk"
Type: files; Name: "{autodesktop}\Regia video.lnk"
#endif

[Icons]
#ifndef AudioOnly
Name: "{group}\Show"; Filename: "{app}\target\release\gaia-show.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\show.ico"
#endif
Name: "{group}\Console Audio"; Filename: "{app}\target\release\gaia-console.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\console.ico"
#ifndef AudioOnly
Name: "{group}\Regia"; Filename: "{app}\target\release\gaia-regia.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\regia.ico"; Tasks: video
#endif
#ifdef AudioOnly
Name: "{group}\Mappa dei brani"; Filename: "http://localhost:8080/brani/"
Name: "{group}\Cartella della musica"; Filename: "{app}\musica"
#else
Name: "{group}\Plancia"; Filename: "http://localhost:8080/"
#endif
Name: "{group}\Servizi (stato e riavvio)"; Filename: "http://127.0.0.1:8797/"
Name: "{group}\Avvia servizi"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; IconFilename: "{app}\icons\{#Icona}"
#ifndef AudioOnly
Name: "{group}\Cartella degli show"; Filename: "{app}\shows"
#endif
Name: "{group}\Licenze"; Filename: "{app}\LICENZE.txt"
Name: "{group}\Visual Substance"; Filename: "https://visualsubstance.xyz"; IconFilename: "{app}\icons\visualsubstance.ico"
#ifndef AudioOnly
Name: "{autodesktop}\Show"; Filename: "{app}\target\release\gaia-show.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\show.ico"; Tasks: desktop
#endif
Name: "{autodesktop}\Console Audio"; Filename: "{app}\target\release\gaia-console.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\console.ico"; Tasks: desktop
#ifndef AudioOnly
Name: "{autodesktop}\Regia"; Filename: "{app}\target\release\gaia-regia.exe"; WorkingDir: "{app}\target\release"; IconFilename: "{app}\icons\regia.ico"; Tasks: desktop and video
#endif
Name: "{commonstartup}\{#Nome} servizi"; Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; IconFilename: "{app}\icons\{#Icona}"; Tasks: autostart

[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "Runtime Visual C++..."; Flags: waituntilterminated
#ifndef AudioOnly
Filename: "{tmp}\{#GstExe}"; Parameters: "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /ALLUSERS"; StatusMsg: "GStreamer (motore video), qualche minuto..."; Flags: waituntilterminated; Tasks: video; Check: GstMissing
#endif
; firewall: prima si tolgono quelle di un'installazione precedente
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#Nome}"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#Nome}"" dir=in action=allow profile=any program=""{app}\node\node.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#Nome}"" dir=in action=allow profile=any program=""{app}\target\release\gaia-audio.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
#ifndef AudioOnly
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#Nome}"" dir=in action=allow profile=any program=""{app}\target\release\gaia-video.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
#endif
; app Show: Ableton Link (sessione della rete) e orologio dello show in UDP da un altro PC
#ifndef AudioOnly
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#Nome}"" dir=in action=allow profile=any program=""{app}\target\release\gaia-show.exe"""; Flags: runhidden waituntilterminated; Tasks: firewall
#endif
; i servizi con l'utente che ha installato, non come amministratore
Filename: "{sys}\wscript.exe"; Parameters: """{app}\host\start-hidden.vbs"""; Description: "Accendi adesso i servizi"; Flags: postinstall runasoriginaluser nowait
Filename: "http://127.0.0.1:8797/"; Description: "Apri lo stato dei servizi"; Flags: postinstall shellexec runasoriginaluser nowait unchecked

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -Command ""try {{ Invoke-RestMethod -Method Post http://127.0.0.1:8797/quit -TimeoutSec 5 | Out-Null; Start-Sleep 6 } catch {{}"""; Flags: runhidden waituntilterminated; RunOnceId: "StopHost"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#Nome}"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFirewall"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\plancia\node_modules"
Type: filesandordirs; Name: "{app}\host\node_modules"

[Code]
#ifndef AudioOnly
function GstMissing: Boolean;
begin
  Result := not FileExists(ExpandConstant('{commonpf64}\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll'))
    and (GetEnv('GSTREAMER_1_0_ROOT_MSVC_X86_64') = '');
end;
#endif

// Gaia Show e Gaia Audio hanno le stesse porte e lo stesso avviatore: uno solo per macchina
function InitializeSetup: Boolean;
begin
  Result := not RegKeyExists(HKLM64, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#IdAltro}}_is1');
  if not Result then
    SuppressibleMsgBox('Su questo PC c''e'' gia'' {#NomeAltro}, che usa le stesse porte.' + #13#10
      + 'Disinstallalo prima da Impostazioni > App: musica, analisi e dati restano nella sua cartella.', mbError, MB_OK, IDOK);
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
