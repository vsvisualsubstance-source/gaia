<#
Installa sulla macchina le app native e i motori di Gaia (2/12/2026): touring e OPS sono gemelli,
possono lavorare da sole in posti diversi o insieme con compiti diversi (docs/installazione-nativa.md).

Cosa fa, nell'ordine (si puo' rilanciare: rifa' solo quello che serve):
  1. controlla Rust, GStreamer (con pkg-config), NDI Runtime e il runtime Visual C++;
  2. compila motore audio, motore video, Console Audio, Regia video e Show (cargo build --release);
     un programma aperto non si puo' sovrascrivere: chiuderlo o fermare il servizio prima;
  3. crea i collegamenti sul desktop e nel menu Start (console-shortcut.ps1);
  4. aggiunge all'agent (ops/agent/services.local.json) i servizi audio, video e video_curtain se
     mancano. Quelli che ci sono gia' non li tocca. Dopo, l'agent va riavviato.

  powershell -NoProfile -ExecutionPolicy Bypass -File C:\gaia\ops\setup\native-setup.ps1
    [-SkipBuild] [-NoServices] [-NoClock] [-AudioDevice "Nome scheda"] [-NdiIps 192.168.1.73]

  -NoClock      il motore audio di questa macchina NON fa da orologio dello show: da usare quando le
                due macchine lavorano insieme e l'orologio lo tiene l'altra (uno solo per show)
  -AudioDevice  uscita del motore audio (parte del nome, "|" tra alternative); default la predefinita
  -NdiIps       indirizzi dove cercare le sorgenti NDI (PatchDeck), se non si trovano da sole
#>
param([switch]$SkipBuild, [switch]$NoServices, [switch]$NoClock, [string]$AudioDevice = "", [string]$NdiIps = "")
$ErrorActionPreference = 'Stop'
$repo = Split-Path (Split-Path $PSScriptRoot)
$ok = $true
function Say($t, $c = 'Gray') { Write-Host $t -ForegroundColor $c }

# --- 1. prerequisiti ---
Say "== Prerequisiti" Cyan
$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo -and (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe")) { $cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe" }
if ($cargo) { Say "Rust: $cargo" } else { Say "Rust mancante: winget install Rustlang.Rustup (e Visual Studio Build Tools con C++)" Yellow; $ok = $false }

$gst = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
foreach ($c in @("$env:LOCALAPPDATA\Programs\gstreamer\1.0\msvc_x86_64", "C:\Program Files\gstreamer\1.0\msvc_x86_64", "C:\gstreamer\1.0\msvc_x86_64")) {
  if (-not $gst -and (Test-Path "$c\bin\gstreamer-1.0-0.dll")) { $gst = $c }
}
if ($gst) { $gst = $gst.TrimEnd('\'); $gstBin = "$gst\bin"; Say "GStreamer: $gst" } else { Say "GStreamer mancante: winget install gstreamerproject.gstreamer (runtime e sviluppo)" Yellow }
if ($gst -and -not (Test-Path "$gstBin\pkg-config.exe")) { Say "pkg-config non trovato in ${gstBin}: serve per compilare il motore video" Yellow }
$ndi = [Environment]::GetEnvironmentVariable('NDI_RUNTIME_DIR_V6', 'Machine')
if (-not $ndi) { $ndi = [Environment]::GetEnvironmentVariable('NDI_RUNTIME_DIR_V5', 'Machine') }
if ($ndi) { Say "NDI Runtime: $ndi" } else { Say "NDI Runtime non trovato: senza, niente sorgenti NDI (ndi.video/tools)" Yellow }
if (Test-Path "$env:WINDIR\System32\vcruntime140.dll") { Say "Runtime Visual C++: presente" } else { Say "Runtime Visual C++ mancante: winget install Microsoft.VCRedist.2015+.x64" Yellow; $ok = $false }

# --- 2. compilazione ---
$crates = @(
  @{ dir = 'audio-engine';   exe = 'gaia-audio.exe';   gst = $false },
  @{ dir = 'video-engine';   exe = 'gaia-video.exe';   gst = $true },
  @{ dir = 'console-native'; exe = 'gaia-console.exe'; gst = $false },
  @{ dir = 'regia-native';   exe = 'gaia-regia.exe';   gst = $false },
  @{ dir = 'show-native';    exe = 'gaia-show.exe';    gst = $false }
)
if (-not $SkipBuild -and $cargo) {
  Say "== Compilazione" Cyan
  foreach ($c in $crates) {
    # workspace Cargo (Cargo.toml in C:\gaia): tutti gli eseguibili in target\release del repo
    $exe = Join-Path $repo "target\release\$($c.exe)"
    if ($c.gst -and -not $gst) { Say "$($c.dir): salto, manca GStreamer" Yellow; $ok = $false; continue }
    if (Get-Process ([IO.Path]::GetFileNameWithoutExtension($c.exe)) -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
      Say "$($c.dir): $($c.exe) e' aperto, non si puo' sovrascrivere: chiuderlo (o fermare il servizio) e rilanciare" Yellow; $ok = $false; continue
    }
    Say "$($c.dir): cargo build --release ..."
    $old = $env:PATH
    if ($c.gst) { $env:PATH = "$gstBin;$env:PATH"; $env:PKG_CONFIG_PATH = "$gst\lib\pkgconfig" }
    Push-Location (Join-Path $repo $c.dir)
    & $cargo build --release 2>&1 | Select-Object -Last 2 | ForEach-Object { Say "   $_" }
    $code = $LASTEXITCODE
    Pop-Location
    $env:PATH = $old
    if ($code -ne 0) { Say "$($c.dir): compilazione FALLITA" Red; $ok = $false }
  }
}

# --- 3. collegamenti ---
Say "== Collegamenti" Cyan
& (Join-Path $PSScriptRoot 'console-shortcut.ps1')

# --- 4. servizi dell'agent ---
if (-not $NoServices) {
  Say "== Servizi dell'agent" Cyan
  $agent = Join-Path $repo 'ops\agent'
  $localFile = Join-Path $agent 'services.local.json'
  $local = if (Test-Path $localFile) { Get-Content $localFile -Raw -Encoding UTF8 | ConvertFrom-Json } else { [pscustomobject]@{ services = [pscustomobject]@{} } }
  if (-not $local.services) { $local | Add-Member services ([pscustomobject]@{}) }
  $cfgFile = Join-Path $agent 'agent_config.json'
  $id = if (Test-Path $cfgFile) { (Get-Content $cfgFile -Raw -Encoding UTF8 | ConvertFrom-Json).device_id } else { $null }
  if (-not $id) { $id = "ops-$($env:COMPUTERNAME.ToLower())" }
  $gpath = if ($gstBin) { "$gstBin;C:\Windows\System32;C:\Windows" } else { "C:\Windows\System32;C:\Windows" }
  $vexe = Join-Path $repo 'target\release\gaia-video.exe'
  $aexe = Join-Path $repo 'target\release\gaia-audio.exe'
  $vcmd = @($vexe, '--monitor', 'esterno', '--id', $id, '--log', (Join-Path $repo 'video-engine\video-engine.log'))
  if ($NdiIps) { $vcmd += @('--ndi-ips', $NdiIps) }
  # mix della Console anche al motore video: reattivita' audio (docs/motore-video.md)
  $acmd = @($aexe, 'serve', '--cache', (Join-Path $repo 'audio-engine\cache'), '--vban', '127.0.0.1:6982', '--vban-name', 'Gaia')
  if ($AudioDevice) { $acmd += @('--device', $AudioDevice) }
  if (-not $NoClock) { $acmd += @('--clock', "$id-audio") }
  $want = [ordered]@{
    audio = [pscustomobject]@{ priority = 'high'; cmd = $acmd; cwd = (Join-Path $repo 'audio-engine'); check_script = $false; signature = 'gaia-audio.exe serve' }
    video = [pscustomobject]@{ priority = 'high'; cmd = $vcmd; cwd = (Join-Path $repo 'video-engine'); check_script = $false; signature = 'gaia-video.exe --monitor'; env_extra = [pscustomobject]@{ PATH = $gpath } }
    video_curtain = [pscustomobject]@{ cmd = @($vexe, '--curtain', '--monitor', 'esterno'); cwd = (Join-Path $repo 'video-engine'); check_script = $false; signature = 'gaia-video.exe --curtain'; watchdog_fast = $true; env_extra = [pscustomobject]@{ PATH = $gpath } }
  }
  $added = @()
  foreach ($k in $want.Keys) {
    if ($local.services.PSObject.Properties.Name -contains $k) { Say "$k : c'e' gia', lasciato com'e'" }
    else { $local.services | Add-Member $k $want[$k]; $added += $k; Say "$k : aggiunto" Green }
  }
  if ($added.Count) {
    if (Test-Path $localFile) { Copy-Item $localFile "$localFile.before-native-setup" -Force }
    # UTF-8 senza BOM: l'agent (Python, json.load) non legge un file che comincia col BOM
    [IO.File]::WriteAllText($localFile, ($local | ConvertTo-Json -Depth 10), (New-Object System.Text.UTF8Encoding($false)))
    Say "Scritto $localFile (copia di prima: services.local.json.before-native-setup)."
    Say "L'agent legge i servizi solo all'avvio: riavviarlo, poi accendere audio, video e video_curtain (Pi Manager o comando enable)." Yellow
  }
}

Say ""
if ($ok) { Say "Fatto." Green } else { Say "Fatto, con avvisi: vedi sopra." Yellow }
