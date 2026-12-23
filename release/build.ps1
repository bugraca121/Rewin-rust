#requires -Version 7.2
param([switch]$Smoke,[switch]$SkipBuild)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
  $tools=New-Item -ItemType Directory -Force target/dist-tools
  $dist=New-Item -ItemType Directory -Force dist
  $iscc=Join-Path $tools 'inno\ISCC.exe'
  if(!(Test-Path $iscc)){$iscc=(Get-Command ISCC.exe).Source}
  if(!$SkipBuild){
    cargo test --release --workspace --locked
    if($LASTEXITCODE){throw 'Rust testleri başarısız'}
    node cloud/youtube.test.mjs
    if($LASTEXITCODE){throw 'YouTube testleri başarısız'}
    cargo build --release --locked --bin rewin
    if($LASTEXITCODE){throw 'Derleme başarısız'}
  }
  $meta=cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
  if($LASTEXITCODE){throw 'Cargo metadata'}
  $version=($meta.packages|Where-Object {$_.name -eq 'rewin'}).version
  if($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Sürüm bilgisi eksik'}
  $icon=Get-ChildItem target/release/build/rewin* -Filter rewin.ico -Recurse|Sort-Object LastWriteTime -Descending|Select-Object -First 1
  Copy-Item $icon.FullName "$tools\rewin.ico"
  foreach($file in 'KULLANIM.txt','release/GIZLILIK.txt','release/BASLAMADAN.txt'){
    Get-Content $file -Raw|Set-Content (Join-Path $tools (Split-Path $file -Leaf)) -Encoding utf8BOM
  }
  $licenses=foreach($pkg in $meta.packages){
    if(!$pkg.source){continue}
    "==== $($pkg.name) $($pkg.version)   $($pkg.license) ===="
    $files=Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path) -File|Where-Object {$_.Name.ToUpperInvariant() -cmatch '^(LICENSE|COPYING|NOTICE)'}
    if($files){foreach($f in $files){Get-Content -LiteralPath $f.FullName -Raw}}
    elseif($pkg.name -like 'webview2-*'){Get-Content release/webview2-rs.txt -Raw}
    elseif($pkg.name -eq 'dasp_sample'){Get-Content release/dasp.txt -Raw}
    elseif($pkg.name -eq 'sonora-aec3'){'Bkz. AUDIO-LICENSES.txt'}
    else{throw "Lisans eksik $($pkg.name)"}
  }
  $licenses + (Get-Content release/windows-rs.txt -Raw) + 'FFmpeg 9.0.2 Essentials | GPLv3 | https://www.gyan.dev/ffmpeg/builds/ | https://ffmpeg.org/download.html' |Set-Content "$tools\LISANSLAR.txt" -Encoding utf8BOM
  $flags=@('/Q',"/DReleaseVersion=$version")
  if($Smoke){$flags+='/DSmoke'}
  & $iscc @flags release/Rewin.iss
  if($LASTEXITCODE){throw 'Kurulum derlenemedi'}
  if(!$Smoke){
    $setup="Rewin-$version-Windows-x64-Setup.exe"
    $sums=foreach($name in $setup,'KULLANIM.txt','GIZLILIK.txt'){
      if($name -ne $setup){Copy-Item "$tools\$name" $dist.FullName -Force}
      (Get-FileHash "$dist\$name").Hash.ToLowerInvariant()+'  '+$name
    }
    $sums|Set-Content "$dist\SHA256SUMS.txt" -Encoding ascii
  }
} finally {Pop-Location}
