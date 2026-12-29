<#
Prepara la cartella dist\stage per il Setup.exe di Gaia Show e, con -Setup,
compila il Setup con Inno Setup (installer\gaia-show.iss). Tutto quello che produce sta in dist\ (fuori da git). La cartella ricalca C:\gaia: plancia, host, target\release, node.

  powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\installer\stage.ps1 -Setup

Prima: cargo build --release (gli exe si prendono da target\release cosi' come sono) e in
dist\downloads lo zip di Node 24 per Windows x64, l'installatore di GStreamer (msvc x86_64) e
vc_redist.x64.exe (vedi docs/gaia-show-setup.md).

-Bin: cartella degli exe, se non target\release. Su una macchina con i motori accesi (touring) il
.exe in uso non si puo' sovrascrivere: si compila a parte e si passa quella cartella
  cargo build --release --target-dir C:\gaia\target\setup
  ... stage.ps1 -Setup -Bin C:\gaia\target\setup\release

-Audio: il Setup di Gaia Audio, solo Console Audio e motore audio (con broker e Plancia in
background: analisi, cartelle musica, playlist, Ingresso e Uscita). Niente GStreamer, video, Regia e
Show. Cartella dist\stage-audio, servizi da installer\host-audio.json.
#>
param([switch]$Setup, [string]$Bin, [switch]$Audio)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$dist = Join-Path $repo 'dist'
$dl = Join-Path $dist 'downloads'
$stage = Join-Path $dist $(if ($Audio) { 'stage-audio' } else { 'stage' })

function Need($p, $what) { if (-not (Test-Path $p)) { throw "Manca $what ($p)" } }

$nodeZip = Get-ChildItem $dl -Filter 'node-v24*-win-x64.zip' | Sort-Object Name | Select-Object -Last 1
Need $nodeZip.FullName 'lo zip di Node 24'
$gst = Get-ChildItem $dl -Filter 'gstreamer-1.0-msvc-x86_64-*.exe' | Sort-Object Name | Select-Object -Last 1
if (-not $Audio) { Need $gst.FullName "l'installatore di GStreamer" }
Need (Join-Path $dl 'vc_redist.x64.exe') 'vc_redist.x64.exe'
# gaia-mcp: la chat della Plancia (show-assistant.js) legge lo show da li'
$exes = if ($Audio) { 'gaia-audio', 'gaia-console' } else { 'gaia-audio', 'gaia-video', 'gaia-show', 'gaia-console', 'gaia-regia', 'gaia-mcp' }
$piper = Join-Path $repo 'tools\piper'
if (-not $Audio) { Need (Join-Path $piper 'piper.exe') 'la voce di Gaia (tools\piper, vedi plancia\gaia-voice.js)' }
if (-not $Bin) { $Bin = Join-Path $repo 'target\release' }
foreach ($e in $exes) { Need (Join-Path $Bin "$e.exe") "$e.exe (cargo build --release)" }

# solo la cartella di preparazione di questo script
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory $stage | Out-Null

# sorgenti tracciati da git (niente dati, log e prove locali)
Push-Location $repo
$src = if ($Audio) { 'plancia', 'host' } else { 'plancia', 'host', 'web/volto' }
$files = git ls-files $src | Where-Object { $_ -notmatch '^(plancia|host)/test/' -and $_ -notmatch '\.(bat|md)$' }
Pop-Location
foreach ($f in $files) {
  $dst = Join-Path $stage $f
  New-Item -ItemType Directory -Force (Split-Path $dst) | Out-Null
  Copy-Item (Join-Path $repo $f) $dst
}
if ($Audio) { Copy-Item -Force (Join-Path $PSScriptRoot 'host-audio.json') (Join-Path $stage 'host\host.json') }
"sorgenti: $($files.Count) file"

# dipendenze di produzione e pagina della Plancia
foreach ($d in 'plancia', 'host') {
  Push-Location (Join-Path $stage $d)
  npm ci --omit=dev --no-audit --no-fund --loglevel=error
  if ($LASTEXITCODE) { throw "npm ci in $d non riuscito" }
  Pop-Location
}
Push-Location (Join-Path $stage 'plancia')
node build-app.js | Out-Null
if ($LASTEXITCODE) { throw 'build-app.js non riuscito' }
Pop-Location

# Node portatile: solo node.exe e licenza (npm non serve sulla macchina dello show)
$tmp = Join-Path $dist $(if ($Audio) { 'node-tmp-audio' } else { 'node-tmp' })
if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
Expand-Archive $nodeZip.FullName $tmp
$nd = Get-ChildItem $tmp -Directory | Select-Object -First 1
New-Item -ItemType Directory (Join-Path $stage 'node') | Out-Null
Copy-Item (Join-Path $nd.FullName 'node.exe'), (Join-Path $nd.FullName 'LICENSE') (Join-Path $stage 'node')
Remove-Item -Recurse -Force $tmp
"node: $($nodeZip.Name)"

# programmi e icone
$rel = Join-Path $stage 'target\release'
New-Item -ItemType Directory -Force $rel | Out-Null
foreach ($e in $exes) { Copy-Item (Join-Path $Bin "$e.exe") $rel }
$ico = Join-Path $stage 'icons'
New-Item -ItemType Directory $ico | Out-Null
Copy-Item (Join-Path $repo 'console-native\ui\icon.ico') (Join-Path $ico 'console.ico')
if (-not $Audio) {
  Copy-Item (Join-Path $repo 'regia-native\ui\icon.ico') (Join-Path $ico 'regia.ico')
  Copy-Item (Join-Path $repo 'show-native\ui\icon.ico') (Join-Path $ico 'show.ico')
}
Copy-Item (Join-Path $PSScriptRoot 'visualsubstance.ico') (Join-Path $ico 'visualsubstance.ico')
if (-not $Audio) {
  Copy-Item (Join-Path $repo 'video-engine\fonts') (Join-Path $stage 'video-engine\fonts') -Recurse
  # voce di Gaia nella Plancia (gaia-voice.js): programma e voce non sono nel repo
  New-Item -ItemType Directory (Join-Path $stage 'tools') | Out-Null
  Copy-Item $piper (Join-Path $stage 'tools\piper') -Recurse
}

# upscaler NVIDIA RTX (video-engine/src/rtx.rs): la DLL accanto al motore, come nel Setup della Regia
# Standalone. Senza, il motore usa l'upscaler dello shader anche sulle schede NVIDIA
$vsr = Join-Path $Bin 'nvngx_vsr.dll'
if ($Audio) { } elseif (Test-Path $vsr) { Copy-Item $vsr $rel } else { Write-Warning "manca nvngx_vsr.dll in $Bin`: Setup senza upscaler NVIDIA" }

# versione: quella del workspace + data
$ver = (Select-String -Path (Join-Path $repo 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$commit = (git -C $repo rev-parse --short HEAD).Trim()
"$ver $commit $(Get-Date -Format s)" | Set-Content -Encoding utf8 (Join-Path $stage 'VERSION.txt')

# licenze dei componenti di terze parti (installer\notices.js): Rust dal Cargo.lock, Node da node_modules
if ($Audio) { $env:NOTICES = 'gaia-audio' } else { $env:NOTICES = $null }
node (Join-Path $PSScriptRoot 'notices.js') $repo $stage
$env:NOTICES = $null
if ($LASTEXITCODE) { throw 'notices.js non riuscito' }
$size = (Get-ChildItem $stage -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
"stage pronto: {0:N0} MB, versione {1} ({2})" -f $size, $ver, $commit

if ($Setup) {
  $iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe') | Where-Object { Test-Path $_ } | Select-Object -First 1
  Need $iscc 'Inno Setup 6 (winget install JRSoftware.InnoSetup)'
  $def = @("/DAppVer=$ver", "/DCommit=$commit")
  if ($Audio) { $def += '/DAudioOnly' } else { $def += "/DGstExe=$($gst.Name)" }
  & $iscc $def (Join-Path $PSScriptRoot 'gaia-show.iss')
  if ($LASTEXITCODE) { throw 'Inno Setup non riuscito' }
}
