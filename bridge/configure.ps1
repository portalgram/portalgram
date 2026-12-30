param(
    [Parameter(Mandatory)][string]$SourceRoot,
    [Parameter(Mandatory)][string]$BuildRoot
)
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path $SourceRoot).Path
$build = [IO.Path]::GetFullPath($BuildRoot)
if ($build -eq $source -or $build -eq $PWD.Path) { throw 'Use an isolated build folder' }
cmake -P "$PSScriptRoot/credentials.cmake"
if ($LASTEXITCODE) { throw 'Invalid credentials' }
& "$PSScriptRoot/auth.ps1" -SourceRoot $source
& "$PSScriptRoot/tray.ps1" -SourceRoot $source
& "$PSScriptRoot/session.ps1" -SourceRoot $source
try {
    cmake -S $source -B $build -G 'Ninja Multi-Config' -C "$PSScriptRoot/credentials.cmake"
    if ($LASTEXITCODE) { throw 'Native configure failed' }
} finally {
    Remove-Item Env:TDESKTOP_API_HASH,Env:TDESKTOP_API_ID -ErrorAction SilentlyContinue
}
