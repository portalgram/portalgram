param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference='Stop'
$root=Join-Path $SourceRoot 'Telegram/SourceFiles'
Copy-Item "$PSScriptRoot/session.h" "$root/portal_session.h" -Force
Copy-Item "$PSScriptRoot/form.h" "$root/portal_form.h" -Force
Copy-Item "$PSScriptRoot/artwork.h" "$root/portal_artwork.h" -Force
Copy-Item "$PSScriptRoot/media.h" "$root/portal_media.h" -Force
Copy-Item "$PSScriptRoot/preferences.h" "$root/portal_preferences.h" -Force
Copy-Item "$PSScriptRoot/notification_details.h" "$root/portal_notification_details.h" -Force
Copy-Item "$PSScriptRoot/user_profile.h" "$root/portal_user_profile.h" -Force
Copy-Item "$PSScriptRoot/profile_gifts.h" "$root/portal_profile_gifts.h" -Force
Copy-Item "$PSScriptRoot/profile_music.h" "$root/portal_profile_music.h" -Force
$ui=Join-Path $SourceRoot 'Telegram/lib_ui/ui/widgets/menu'
$baseHeader=Join-Path $ui 'menu_item_base.h'
$baseText=[IO.File]::ReadAllText($baseHeader)
$originalBaseText=$baseText
$baseText=$baseText.Replace('    virtual const style::icon *portalIcon() const { return nullptr; }','')
if($baseText -cne $originalBaseText){[IO.File]::WriteAllText($baseHeader,$baseText,[Text.UTF8Encoding]::new($false))}
$header=Join-Path $ui 'menu_action.h'
$content=[IO.File]::ReadAllText($header)
$originalContent=$content
$content=$content.Replace('const style::icon *portalIcon() const override','const style::icon *portalIcon() const')
if(!$content.Contains('portalIcon()')) {
    $position=$content.IndexOf('public:')
    if($position -lt 0){throw 'Menu metadata source mismatch'}
    $content=$content.Insert($position+7,[Environment]::NewLine+'    const style::icon *portalIcon() const { return _icon; }')
}
if(!$content.Contains('portalIconOver()')) {
    $position=$content.IndexOf('public:')
    if($position -lt 0){throw 'Menu hover metadata source mismatch'}
    $content=$content.Insert($position+7,[Environment]::NewLine+'    const style::icon *portalIconOver() const { return _iconOver; }')
}
if($content -cne $originalContent){[IO.File]::WriteAllText($header,$content,[Text.UTF8Encoding]::new($false))}
$file=Join-Path $root 'mainwidget.cpp'
$src=[IO.File]::ReadAllText($file)
if (!$src.Contains('PortalBridge::session')) {
    $anchor=', _changelogs(Core::Changelogs::Create(&controller->session())) {'
    if (!$src.Contains($anchor)) {throw 'MainWidget source mismatch'}
    $src=$src.Replace('#include "mainwidget.h"','#include "mainwidget.h"'+[Environment]::NewLine+'#include "portal_session.h"')
    $src=$src.Replace($anchor,$anchor+[Environment]::NewLine+'    QTimer::singleShot(0, this, [=] { PortalBridge::session(this, controller); });')
    [IO.File]::WriteAllText($file,$src)
}

& "$PSScriptRoot/rlottie.ps1" -SourceRoot $SourceRoot

$unwrapped=Join-Path $SourceRoot 'Telegram/SourceFiles/history/view/media/history_view_media_unwrapped.h'
$text=[IO.File]::ReadAllText($unwrapped)
if(!$text.Contains('portalContent()')) {
    $anchor="`tUnwrappedMedia("
    if(!$text.Contains($anchor)){throw 'Unwrapped media source mismatch'}
    $text=$text.Replace($anchor,"`tContent *portalContent() const { return _content.get(); }`r`n`r`n"+$anchor)
    [IO.File]::WriteAllText($unwrapped,$text,[Text.UTF8Encoding]::new($false))
}

Copy-Item "$PSScriptRoot/search.h" "$root/portal_search.h" -Force
Copy-Item "$PSScriptRoot/search_categories.h" "$root/portal_search_categories.h" -Force
$searchInnerChanged=!(Test-Path "$root/dialogs/portal_search_inner_widget.h") -or ((Get-FileHash "$PSScriptRoot/search_inner.h").Hash -ne (Get-FileHash "$root/dialogs/portal_search_inner_widget.h" -ErrorAction SilentlyContinue).Hash)
$searchWidgetChanged=!(Test-Path "$root/dialogs/portal_search_widget.h") -or ((Get-FileHash "$PSScriptRoot/search_widget.h").Hash -ne (Get-FileHash "$root/dialogs/portal_search_widget.h" -ErrorAction SilentlyContinue).Hash)
Copy-Item "$PSScriptRoot/search_inner.h" "$root/dialogs/portal_search_inner_widget.h" -Force
Copy-Item "$PSScriptRoot/search_widget.h" "$root/dialogs/portal_search_widget.h" -Force
foreach($part in @('inner_widget','widget')) {
    $path=Join-Path $root "dialogs/dialogs_$part.h"
    $content=[IO.File]::ReadAllText($path)
    if(!$content.Contains('portalSearchRows')) {
        $className=if($part -eq 'widget'){'Widget'}else{'InnerWidget'}
        $anchor="class $className final :"
        $position=$content.IndexOf($anchor)
        if($position -lt 0){throw 'Search class declaration mismatch'}
        $position=$content.IndexOf('public:',$position)+7
        $methods="`r`n    QByteArray portalSearchRows(Fn<QByteArray(PeerData*)> avatar) const;`r`n"
        if($part -eq 'widget'){$methods+="    void portalSearchMore();`r`n    bool portalSearchLoading() const;`r`n    bool portalSearchFull() const;`r`n"}
        $content=$content.Insert($position,$methods)
        [IO.File]::WriteAllText($path,$content,[Text.UTF8Encoding]::new($false))
    }
    if($part -eq 'widget' -and !$content.Contains('portalSearchApply')) {
        $content=$content.Replace('    void portalSearchMore();',"    void portalSearchApply(SearchState state);`r`n    void portalSearchMore();")
        if(!$content.Contains('portalSearchApply')){throw 'Search apply declaration mismatch'}
        [IO.File]::WriteAllText($path,$content,[Text.UTF8Encoding]::new($false))
    }
    if($part -eq 'widget' -and !$content.Contains('portalSearchQuery')) {
        $content=$content.Replace('    void portalSearchMore();',"    QString portalSearchQuery() const;`r`n    void portalSearchMore();")
        if(!$content.Contains('portalSearchQuery')){throw 'Search query declaration mismatch'}
        [IO.File]::WriteAllText($path,$content,[Text.UTF8Encoding]::new($false))
    }
    $path=Join-Path $root "dialogs/dialogs_$part.cpp"
    $content=[IO.File]::ReadAllText($path)
    $include="#include `"portal_search_$part.h`""
    if(!$content.Contains($include)) {[IO.File]::WriteAllText($path,$content+"`r`n"+$include+"`r`n",[Text.UTF8Encoding]::new($false))}
    if(($part -eq 'widget' -and $searchWidgetChanged) -or ($part -eq 'inner_widget' -and $searchInnerChanged)) {(Get-Item $path).LastWriteTime=Get-Date}
}
$file=Join-Path $root 'mainwidget.cpp'
$content=[IO.File]::ReadAllText($file)
$content=$content.Replace('PortalBridge::session(this, controller);','PortalBridge::session(this, controller, _dialogs.get());')
[IO.File]::WriteAllText($file,$content,[Text.UTF8Encoding]::new($false))

$path=Join-Path $root 'dialogs/ui/dialogs_suggestions.h'
$content=[IO.File]::ReadAllText($path)
if(!$content.Contains('portalSearchChats')) {
    $position=$content.IndexOf('public:',$content.IndexOf('class Suggestions final'))+7
    if($position -lt 7){throw 'Search suggestions class mismatch'}
    $content=$content.Insert($position,"`r`n    void portalSearchChats();`r`n")
    [IO.File]::WriteAllText($path,$content,[Text.UTF8Encoding]::new($false))
}
$helper=Join-Path $root 'dialogs/ui/portal_search_suggestions.h'
$changed=!(Test-Path $helper) -or ((Get-FileHash "$PSScriptRoot/search_suggestions.h").Hash -ne (Get-FileHash $helper -ErrorAction SilentlyContinue).Hash)
Copy-Item "$PSScriptRoot/search_suggestions.h" $helper -Force
$path=Join-Path $root 'dialogs/ui/dialogs_suggestions.cpp'
$content=[IO.File]::ReadAllText($path)
if(!$content.Contains('portal_search_suggestions.h')) {[IO.File]::WriteAllText($path,$content+"`r`n#include `"portal_search_suggestions.h`"`r`n",[Text.UTF8Encoding]::new($false))}
if($changed){(Get-Item $path).LastWriteTime=Get-Date}
$pickerTarget=Join-Path $root 'portal_picker.h'
$pickerChanged=!(Test-Path $pickerTarget) -or ((Get-FileHash "$PSScriptRoot/picker.h").Hash -ne (Get-FileHash $pickerTarget -ErrorAction SilentlyContinue).Hash)
Copy-Item "$PSScriptRoot/picker.h" $pickerTarget -Force
if($pickerChanged){(Get-Item (Join-Path $root 'mainwidget.cpp')).LastWriteTime=Get-Date}

$inlineTarget=Join-Path $root 'portal_inline_assets.h'
$inlineChanged=!(Test-Path $inlineTarget) -or ((Get-FileHash "$PSScriptRoot/inline_assets.h").Hash -ne (Get-FileHash $inlineTarget -ErrorAction SilentlyContinue).Hash)
Copy-Item "$PSScriptRoot/inline_assets.h" $inlineTarget -Force
if($inlineChanged){(Get-Item (Join-Path $root 'mainwidget.cpp')).LastWriteTime=Get-Date}

$packTarget=Join-Path $root 'portal_sticker_pack.h'
$packChanged=!(Test-Path $packTarget) -or ((Get-FileHash "$PSScriptRoot/sticker_pack.h").Hash -ne (Get-FileHash $packTarget -ErrorAction SilentlyContinue).Hash)
Copy-Item "$PSScriptRoot/sticker_pack.h" $packTarget -Force
if($packChanged){(Get-Item (Join-Path $root 'mainwidget.cpp')).LastWriteTime=Get-Date}
