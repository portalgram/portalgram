param([Parameter(Mandatory)][string]$BuildRoot,[ValidateSet("Debug","Release")][string]$Configuration="Debug")
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path "$PSScriptRoot/../../..").Path
python "$workspace/.agents/skills/process-inbox/scripts/workspace.py" build-wait
cmake -S $PSScriptRoot -B $BuildRoot -G Ninja "-DCMAKE_BUILD_TYPE=$Configuration" '-DCMAKE_INTERPROCEDURAL_OPTIMIZATION:BOOL=OFF' '-DCMAKE_POLICY_VERSION_MINIMUM=3.5'
if($LASTEXITCODE){throw 'rlottie configure failed'}
python "$workspace/.agents/skills/process-inbox/scripts/workspace.py" build-wait
cmake --build $BuildRoot -j6
if($LASTEXITCODE){throw 'rlottie build failed'}
python "$workspace/.agents/skills/process-inbox/scripts/workspace.py" build-wait
ctest --test-dir $BuildRoot --output-on-failure
if($LASTEXITCODE){throw 'rlottie tests failed'}
