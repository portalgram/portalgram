param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference='Stop'
$details=Join-Path $SourceRoot 'Telegram/lib_lottie/lottie/details'
$source=Join-Path $details 'lottie_instance.cpp'
if(![IO.File]::ReadAllText($source).Contains('Instance::Create')) {throw 'Lottie source mismatch'}
Copy-Item "$PSScriptRoot/rlottie_instance.cpp" $source -Force
Copy-Item "$PSScriptRoot/../native/rlottie/renderer.h" (Join-Path $details 'portal_rlottie.h') -Force
