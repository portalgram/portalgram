param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference='Stop'
$root=Join-Path $SourceRoot 'Telegram/SourceFiles'
Copy-Item "$PSScriptRoot/session.h" "$root/portal_session.h" -Force
$file=Join-Path $root 'mainwidget.cpp'
$src=[IO.File]::ReadAllText($file)
if (!$src.Contains('PortalBridge::session')) {
    $anchor=', _changelogs(Core::Changelogs::Create(&controller->session())) {'
    if (!$src.Contains($anchor)) {throw 'MainWidget source mismatch'}
    $src=$src.Replace('#include "mainwidget.h"','#include "mainwidget.h"'+[Environment]::NewLine+'#include "portal_session.h"')
    $src=$src.Replace($anchor,$anchor+[Environment]::NewLine+'    QTimer::singleShot(0, this, [=] { PortalBridge::session(this, controller); });')
    [IO.File]::WriteAllText($file,$src)
}
