param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot/attach.ps1" $SourceRoot
$intro = Join-Path $SourceRoot 'Telegram/SourceFiles/intro'
Copy-Item "$PSScriptRoot/login.h" "$intro/portal_login.h" -Force
function Hook([string]$name, [string]$anchor, [string]$code) {
    $file = (Resolve-Path "$intro/intro_$name.cpp").Path
    $src = [IO.File]::ReadAllText($file)
    if ($src.Contains($code)) {return}
    if (!$src.Contains($anchor)) {throw "Source mismatch in $name"}
    if (!$src.Contains('#include "portal_login.h"')) {
        $header = '#include "intro/intro_' + $name + '.h"'
        if (!$src.Contains($header)) {throw "Missing header in $name"}
        $src = $src.Replace($header, $header + [Environment]::NewLine + '#include "portal_login.h"')
    }
    [IO.File]::WriteAllText($file,$src.Replace($anchor,$anchor+[Environment]::NewLine+$code))
}
Hook qr 'void QrWidget::activate() {' @'
    PortalBridge::listen(this, "PG:QR", [this](const QByteArray &line) {
        if (line == "phone") submit();
    });
'@
Hook qr '_qrActive.events());' @'
    if (PortalBridge::enabled()) {
        auto capture = new QTimer(code);
        auto previous = std::make_shared<QByteArray>();
        QObject::connect(capture, &QTimer::timeout, code, [=] {
            if (PortalBridge::current != this) return;
            auto widget = code->grab().toImage();
            QByteArray png;
            QBuffer buffer(&png);
            buffer.open(QIODevice::WriteOnly);
            if (widget.save(&buffer, "PNG", 1) && png != *previous) {
                *previous = png;
                PortalBridge::publish("PG:IMAGE:" + png.toHex());
            }
        });
        capture->start(25);
    }
'@
Hook phone 'void PhoneWidget::activate() {' @'
    PortalBridge::listen(this, "PG:PHONE", [this](const QByteArray &line) {
        if (line == "qr") {
            goNextOrBack<QrWidget>();
        } else if (line.startsWith("number:")) {
            const auto parts = line.split('|');
            if (parts.size() != 3) return;
            _country->chooseCountry(QString::fromLatin1(parts[0].mid(7)));
            _code->codeSelected(QString::fromLatin1(parts[1]));
            _phone->setText(QString::fromLatin1(parts[2]));
            submit();
        }
    });
'@
Hook code 'void CodeWidget::activate() {' @'
    PortalBridge::listen(this, QByteArray("PG:CODE:") + QByteArray::number(getData()->codeLength), [this](const QByteArray &line) {
        if (line.startsWith("code:") && line.size() == getData()->codeLength + 5) {
            _code->setCode(QString::fromLatin1(line.mid(5)));
            _code->requestCode();
        }
    });
'@
Hook step 'void Step::refreshError(const QString &text) {' '    if (!text.isEmpty()) PortalBridge::publish("PG:ERROR");'
Hook step 'void Step::finish(const MTPauth_Authorization &auth, QImage &&photo) {' '    if (PortalBridge::enabled() && !qEnvironmentVariableIsSet("PORTALGRAM_CHAT_PREVIEW")) PortalBridge::restore(this);'
