<#
  package.ps1 - build a release as a setup .exe and a portable zip (#53).

    powershell -File tools/run/package.ps1     # -> dist/open-lords2-<tag or commit>-setup.exe
                                               #    dist/open-lords2-<tag or commit>-windows-portable.zip
    powershell -File tools/run/package.ps1 -NoBuild -NoSetup

  Both hold exactly the files listed between `files:begin` and `files:end`;
  tools/run/setup.iss installs the staged folder. The setup needs Inno Setup 6
  (ISCC.exe); -NoSetup makes the zip alone.
  CLAUDE.md rule 1: no game asset ever goes in it, and
  crates/l2-testkit/tests/package_contents.rs fails if the list names one.
  The .pdb stays in the target dir, beside the zip's build, to symbolise a
  crash log's backtrace.
#>
param([switch]$NoBuild, [switch]$NoSetup)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
if (-not $NoBuild) {
  cargo build --release -p l2-game
  if ($LASTEXITCODE -ne 0) { throw 'release build failed' }
}
$exe = Join-Path $target 'release\l2-game.exe'

# Source path -> name in the zip.
$files = [ordered]@{
  # files:begin
  "$exe" = 'l2-game.exe'
  'LICENSE' = 'LICENSE.txt'
  'NOTICE' = 'NOTICE.txt'
  'tools/run/README-player.txt' = 'README.txt'
  'tools/run/privacy.txt' = 'PRIVACY.txt'
  'tools/run/icon/open-lords2.ico' = 'open-lords2.ico'
  # files:end
}

# #88: a v* tag names the files; nightlies and local builds keep the commit.
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -clike 'v*') {
  $build = $env:GITHUB_REF_NAME
} else {
  $build = @(git tag --points-at HEAD --list 'v*')[0]
  if (-not $build) { $build = git rev-parse --short HEAD }
  $build = $build.Trim()
}
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist "open-lords2-$build"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
foreach ($src in $files.Keys) {
  if (-not (Test-Path $src)) { throw "missing: $src" }
  Copy-Item $src (Join-Path $stage $files[$src])
}
# #338 [V]: RUSTFLAGS in the environment replaces the config's flag with no error.
$bytes = [IO.File]::ReadAllBytes((Join-Path $stage 'l2-game.exe'))
if ([Text.Encoding]::ASCII.GetString($bytes) -match '(?i)vcruntime140') {
  throw 'l2-game.exe names VCRUNTIME140.dll: built without +crt-static (.cargo/config.toml; RUSTFLAGS in the environment replaces it)'
}
$zip = Join-Path $dist "open-lords2-$build-windows-portable.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Write-Host "wrote $zip"
if (-not $NoSetup) {
  $iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
  if (-not $iscc) { $iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
  if (-not (Test-Path $iscc)) { throw 'ISCC.exe (Inno Setup 6) not found; install it or pass -NoSetup' }
  # #62: the crate's version, numeric as Windows version info needs.
  $version = (Select-String -Path 'crates/l2-game/Cargo.toml' -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
  & $iscc /Q "/DStage=$stage" "/DBuild=$build" "/DCommit=$((git rev-parse --short HEAD).Trim())" "/DVersion=$version" "/DOutDir=$dist" (Join-Path $root 'tools\run\setup.iss')
  if ($LASTEXITCODE -ne 0) { throw 'setup build failed' }
  Write-Host "wrote $(Join-Path $dist "open-lords2-$build-setup.exe")"
}
Remove-Item -Recurse -Force $stage
