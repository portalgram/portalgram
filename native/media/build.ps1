param(
    [Parameter(Mandatory)][string]$LibrariesRoot,
    [string]$BuildRoot,
    [ValidateSet('Debug','Release')][string]$Configuration='Debug'
)
$ErrorActionPreference='Stop'
$project=(Resolve-Path "$PSScriptRoot/../..").Path
if(!$BuildRoot){$BuildRoot=Join-Path $project "out/media-$($Configuration.ToLowerInvariant())"}
$reference=if($env:TDESKTOP_SOURCE){$env:TDESKTOP_SOURCE}else{Split-Path $project}
$wait=Join-Path $reference '.agents/skills/process-inbox/scripts/workspace.py'
if(!(Test-Path -LiteralPath $wait)){throw 'Set TDESKTOP_SOURCE to the reference checkout containing build-wait'}
python $wait build-wait
cmake -S $PSScriptRoot -B $BuildRoot -G Ninja "-DCMAKE_BUILD_TYPE=$Configuration" '-DCMAKE_INTERPROCEDURAL_OPTIMIZATION:BOOL=OFF' "-DPORTALGRAM_LIBRARIES=$LibrariesRoot"
if($LASTEXITCODE){throw 'Media module configure failed'}
python $wait build-wait
cmake --build $BuildRoot -j6
if($LASTEXITCODE){throw 'Media module build failed'}
