<#
Collegamento della Console Audio nativa (gaia-console, console-native/) sul desktop e nel menu Start
dell'utente, con la sua icona. Da rifare solo se si sposta il repo.

  powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\console-shortcut.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path (Split-Path $PSScriptRoot)
$exe = Join-Path $repo 'console-native\target\release\gaia-console.exe'
$ico = Join-Path $repo 'console-native\ui\icon.ico'
if (-not (Test-Path $exe)) { throw "Manca $exe : compilare prima (cargo build --release in console-native)." }
$sh = New-Object -ComObject WScript.Shell
foreach ($dir in @([Environment]::GetFolderPath('Desktop'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'Gaia'))) {
  New-Item -ItemType Directory -Force $dir | Out-Null
  $l = $sh.CreateShortcut((Join-Path $dir 'Console Audio.lnk'))
  $l.TargetPath = $exe
  $l.WorkingDirectory = Split-Path $exe
  $l.IconLocation = "$ico,0"
  $l.Description = 'Gaia: Console Audio nativa (comanda il motore audio)'
  $l.Save()
  "Collegamento: $dir\Console Audio.lnk"
}
