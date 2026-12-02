<#
Collegamenti delle interfacce native sul desktop e nel menu Start dell'utente (cartella Gaia),
ciascuno con la sua icona:
  - Console Audio (console-native/, gaia-console.exe)
  - Regia video (regia-native/, gaia-regia.exe)
  - Show (show-native/, gaia-show.exe)
Da rifare solo se si sposta il repo. Un programma non ancora compilato si salta.

  powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\console-shortcut.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path (Split-Path $PSScriptRoot)
$apps = @(
  @{ name = 'Console Audio'; exe = 'console-native\target\release\gaia-console.exe'; ico = 'console-native\ui\icon.ico'; desc = 'Gaia: Console Audio nativa (comanda il motore audio)' },
  @{ name = 'Regia video'; exe = 'regia-native\target\release\gaia-regia.exe'; ico = 'regia-native\ui\icon.ico'; desc = 'Gaia: Regia video nativa, mixer, uscite e mapping (comanda il motore video)' },
  @{ name = 'Show'; exe = 'show-native\target\release\gaia-show.exe'; ico = 'show-native\ui\icon.ico'; desc = 'Gaia: lo show dal vivo, timeline, GO, LIVE/TIMELINE per traccia' }
)
$sh = New-Object -ComObject WScript.Shell
foreach ($a in $apps) {
  $exe = Join-Path $repo $a.exe
  if (-not (Test-Path $exe)) { "Manca $exe : compilare prima (cargo build --release). Salto $($a.name)."; continue }
  foreach ($dir in @([Environment]::GetFolderPath('Desktop'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'Gaia'))) {
    New-Item -ItemType Directory -Force $dir | Out-Null
    $l = $sh.CreateShortcut((Join-Path $dir "$($a.name).lnk"))
    $l.TargetPath = $exe
    $l.WorkingDirectory = Split-Path $exe
    $l.IconLocation = "$(Join-Path $repo $a.ico),0"
    $l.Description = $a.desc
    $l.Save()
    "Collegamento: $dir\$($a.name).lnk"
  }
}
