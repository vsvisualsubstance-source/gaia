<#
Prepara dist\stage-sa per il Setup della Regia Standalone e, con -Setup, lo compila con Inno Setup
(installer\regia-standalone.iss). Tutto quello che produce sta in dist\ (fuori da git).

  powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\installer\stage-standalone.ps1 -Setup

Prima: gli exe gaia-regia e gaia-video compilati in una cartella a parte (sulla macchina dello show
quelli di target\release sono in uso), e in dist\downloads l'installatore di GStreamer (msvc x86_64)
e vc_redist.x64.exe, gli stessi del Setup di Gaia Show (docs/gaia-show-setup.md):
  cargo build --release -p gaia-regia -p gaia-video --target-dir C:\gaia\target\sa
  ... stage-standalone.ps1 -Setup -Bin C:\gaia\target\sa\release

Nell'installazione: regia-standalone.exe (gaia-regia.exe col nome che accende la Standalone),
gaia-video.exe accanto (lo avvia la Regia), nvngx_vsr.dll (upscaler NVIDIA RTX, se il motore e'
compilato con l'SDK: video-engine/build.rs), icone, LICENZE.txt, VERSION.txt.
#>
param([switch]$Setup, [string]$Bin)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$dist = Join-Path $repo 'dist'
$dl = Join-Path $dist 'downloads'
$stage = Join-Path $dist 'stage-sa'

function Need($p, $what) { if (-not (Test-Path $p)) { throw "Manca $what ($p)" } }

$gst = Get-ChildItem $dl -Filter 'gstreamer-1.0-msvc-x86_64-*.exe' | Sort-Object Name | Select-Object -Last 1
Need $gst.FullName "l'installatore di GStreamer"
Need (Join-Path $dl 'vc_redist.x64.exe') 'vc_redist.x64.exe'
if (-not $Bin) { $Bin = Join-Path $repo 'target\sa\release' }
foreach ($e in 'gaia-regia', 'gaia-video') { Need (Join-Path $Bin "$e.exe") "$e.exe (cargo build --release)" }

# solo la cartella di preparazione di questo script
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory $stage | Out-Null

Copy-Item (Join-Path $Bin 'gaia-regia.exe') (Join-Path $stage 'regia-standalone.exe')
Copy-Item (Join-Path $Bin 'gaia-video.exe') $stage
# upscaler NVIDIA RTX (video-engine/src/rtx.rs): la DLL che build.rs copia accanto all'exe quando
# trova l'SDK. Senza, il motore usa l'upscaler dello shader anche sulle schede NVIDIA
$vsr = Join-Path $Bin 'nvngx_vsr.dll'
if (Test-Path $vsr) { Copy-Item $vsr $stage } else { Write-Warning "manca nvngx_vsr.dll in $Bin`: Setup senza upscaler NVIDIA" }
$ico = Join-Path $stage 'icons'
New-Item -ItemType Directory $ico | Out-Null
Copy-Item (Join-Path $repo 'regia-native\ui\icon.ico') (Join-Path $ico 'regia.ico')
Copy-Item (Join-Path $PSScriptRoot 'visualsubstance.ico') (Join-Path $ico 'visualsubstance.ico')
# caratteri: sono dentro il motore; qui il LEGGIMI con autori e licenze (OFL)
New-Item -ItemType Directory (Join-Path $stage 'fonts') | Out-Null
Copy-Item (Join-Path $repo 'video-engine\fonts\LEGGIMI.txt') (Join-Path $stage 'fonts')
# guida (pulsante Guida della Regia): pagina HTML con le immagini
Copy-Item -Recurse (Join-Path $repo 'regia-native\guida') (Join-Path $stage 'guida')

# versione: standalone::VERSION della Regia + commit (+ "mod" se ci sono modifiche non salvate in git)
$ver = (Select-String -Path (Join-Path $repo 'regia-native\src\standalone.rs') -Pattern 'pub const VERSION: &str = "([^"]+)"').Matches[0].Groups[1].Value
$commit = (git -C $repo rev-parse --short HEAD).Trim()
if (git -C $repo status --porcelain --untracked-files=no -- regia-native video-engine ui-kit Cargo.lock) { $commit = "$commit-mod" }
"$ver $commit $(Get-Date -Format s)" | Set-Content -Encoding utf8 (Join-Path $stage 'VERSION.txt')

# licenze dei componenti di terze parti (solo Regia e motore video)
$env:NOTICES = 'regia-standalone'
node (Join-Path $PSScriptRoot 'notices.js') $repo $stage
$code = $LASTEXITCODE
Remove-Item Env:NOTICES
if ($code) { throw 'notices.js non riuscito' }
$size = (Get-ChildItem $stage -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
"stage pronto: {0:N0} MB, versione {1} ({2})" -f $size, $ver, $commit

if ($Setup) {
  $iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe') | Where-Object { Test-Path $_ } | Select-Object -First 1
  Need $iscc 'Inno Setup 6 (winget install JRSoftware.InnoSetup)'
  & $iscc "/DAppVer=$ver" "/DCommit=$commit" "/DGstExe=$($gst.Name)" (Join-Path $PSScriptRoot 'regia-standalone.iss')
  if ($LASTEXITCODE) { throw 'Inno Setup non riuscito' }
}
