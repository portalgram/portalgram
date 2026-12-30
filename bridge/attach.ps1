param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path $SourceRoot).Path
if ((git -C $source rev-parse HEAD) -ne 'be80088b699f1e9e3f1a1c1f9cc7302d97978441') {
    throw 'Expected Telegram Desktop v7.5.4'
}
$path = Join-Path $source 'Telegram/SourceFiles/intro/intro_start.cpp'
$original = [IO.File]::ReadAllText($path)
$anchor = 'void StartWidget::activate() {'
$hook = @"
void StartWidget::activate() {
    if (qEnvironmentVariableIsSet("PORTALGRAM_START_QR")) {
        qunsetenv("PORTALGRAM_START_QR");
        QTimer::singleShot(0, this, [this] { submit(); });
    }
"@
if (!$original.Contains('PORTALGRAM_START_QR')) {
    if (!$original.Contains($anchor) -or (git -C $source diff HEAD -- Telegram/SourceFiles/intro/intro_start.cpp)) {
        throw 'Unexpected changes in native welcome screen'
    }
    $updated = $original.Replace($anchor, $hook).Replace('#include "intro/intro_start.h"', '#include "intro/intro_start.h"' + "`r`n#include <QtCore/QTimer>")
    [IO.File]::WriteAllText($path,$updated)
}
