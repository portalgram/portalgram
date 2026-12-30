param([Parameter(Mandatory)][string]$SourceRoot)
$ErrorActionPreference = 'Stop'
$file = (Resolve-Path "$SourceRoot/Telegram/SourceFiles/platform/win/tray_win.cpp").Path
$src = [IO.File]::ReadAllText($file)
if ($src.Contains('pg_icon_size')) { return }
$anchor = 'QIcon forTrayIcon;'
if (!$src.Contains($anchor) -or !$src.Contains('Core::App().unreadBadge()')) {throw 'Unexpected tray implementation'}
$code = @'
const auto branded = [](uint32_t slot, int size) {
        static QLibrary library(QCoreApplication::applicationDirPath() + "/portal_icons.dll");
        using IconData = const uchar *(*)(uint32_t);
        using IconSize = size_t (*)(uint32_t);
        static const auto data = reinterpret_cast<IconData>(library.resolve("pg_icon"));
        static const auto length = reinterpret_cast<IconSize>(library.resolve("pg_icon_size"));
        QPixmap result;
        if (!data || !length) return result;
        const auto bytes = QByteArray::fromRawData(
            reinterpret_cast<const char*>(data(slot)), int(length(slot)));
        if (bytes.size() < 6) return result;
        const auto count = qFromLittleEndian<quint16>(bytes.constData() + 4);
        auto selected = -1;
        auto best = INT_MAX;
        for (auto i = 0; i < count; ++i) {
            const auto entry = 6 + 16 * i;
            if (entry + 16 > bytes.size()) return result;
            const auto width = uchar(bytes[entry]) ? int(uchar(bytes[entry])) : 256;
            const auto delta = std::abs(width - size);
            if (delta < best) {
                best = delta;
                selected = entry;
            }
        }
        if (selected < 0) return result;
        const auto imageLength = qFromLittleEndian<quint32>(bytes.constData() + selected + 8);
        const auto offset = qFromLittleEndian<quint32>(bytes.constData() + selected + 12);
        if (quint64(offset) + imageLength > quint64(bytes.size())) return result;
        const auto image = QImage::fromData(bytes.mid(offset, imageLength), "PNG");
        if (!image.isNull()) {
            result = QPixmap::fromImage(image.scaled(size, size, Qt::KeepAspectRatio, Qt::SmoothTransformation));
        }
        return result;
    };
    const auto custom = branded(Core::App().unreadBadge() > 0 ? 1 : 0, GetSystemMetrics(SM_CXSMICON));
    QIcon forTrayIcon;
    if (!custom.isNull()) {
        forTrayIcon.addPixmap(custom);
    } else {
'@
$headers = @'
#include <QtCore/QtEndian>
#include <QtCore/QLibrary>
#include <QtCore/QCoreApplication>
#include <QtGui/QImageReader>
'@
$header = '#include "platform/win/tray_win.h"'
$src = $src.Replace($header,$header+[Environment]::NewLine+$headers)
$src = $src.Replace($anchor,$code).Replace('_icon->updateIcon(forTrayIcon);',"}"+[Environment]::NewLine+'    _icon->updateIcon(forTrayIcon);')
[IO.File]::WriteAllText($file,$src)
