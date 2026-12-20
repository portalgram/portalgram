# Copies the runtime DLLs from an extracted Quill Windows release next to a
# PortalGram build. Usage:
#   pwsh scripts/pg-stage-dlls.ps1 -From <quill-windows-x86_64 dir> [-Profile release]
param(
    [Parameter(Mandatory = $true)][string]$From,
    [string]$Profile = "release"
)
$dest = Join-Path $PSScriptRoot "..\target\$Profile"
New-Item -ItemType Directory -Force $dest | Out-Null
Get-ChildItem $From -Filter *.dll | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $dest $_.Name) -Force
}
foreach ($exe in "ffmpeg.exe", "ffprobe.exe") {
    $p = Join-Path $From $exe
    if (Test-Path $p) { Copy-Item $p (Join-Path $dest $exe) -Force }
}
Write-Host "Staged DLLs into $dest"
