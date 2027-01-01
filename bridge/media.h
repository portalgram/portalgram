#pragma once
#include "data/data_photo.h"
#include "data/data_photo_media.h"
#include "data/data_document.h"
#include "data/data_document_media.h"
#include "data/data_file_click_handler.h"
#include "ui/image/image.h"
#include <QtCore/QBuffer>
#include "history/history_item.h"
#include "history/history.h"
#include "data/data_media_types.h"
#include "history/view/history_view_context_menu.h"
#include <QtCore/QFileInfo>

namespace PortalBridge {

class MediaSources final {
public:
    explicit MediaSources(QWidget *parent) {
        const auto timer = new QTimer(parent);
        QObject::connect(timer, &QTimer::timeout, parent, [=] { flush(); });
        timer->start(100);
    }

    void request(HistoryItem *item, bool full) {
        if (!item || item->isService() || item->isTtlCoveredMedia() || HistoryView::ItemHasTtl(item)) return;
        const auto media = item->media();
        const auto photo = media ? media->photo() : nullptr;
        const auto document = media ? media->document() : nullptr;
        if (!photo && (!document || document->isVideoMessage() || document->isVoiceMessage() || document->sticker())) return;
        const auto key = item->fullId();
        if (!_requests.contains(key) && _requests.size() >= 16) return;
        auto &request = _requests[key];
        const auto upgraded = full && !request.full;
        request.peer = SerializePeerId(item->history()->peer->id);
        request.id = item->id.bare;
        request.full = full || request.full;
        if (!request.deadline || upgraded) request.deadline = crl::now() + 30000;
        if (photo) {
            request.photo = photo->createMediaView();
            request.photo->automaticLoad(key, item);
            request.photo->wanted(full ? Data::PhotoSize::Large : Data::PhotoSize::Thumbnail, key);
        } else {
            request.document = document->createMediaView();
            request.video = document->isVideoFile() || document->isAnimation() || document->mimeString().startsWith(u"video/"_q) || document->mimeString()==u"image/gif"_q;
            if (!request.video) document->loadThumbnail(key);
            if (full) {
                if(document->saveToCache()) document->save(key, QString());
                else if(!item->forbidsForward()) DocumentSaveClickHandler::Save(Data::FileOrigin(key),document);
            } else if(request.video) request.document->automaticLoad(key,item);
        }
        flush();
    }

    void clear() {
        _requests.clear();
    }

private:
    struct Request {
        quint64 peer = 0;
        int64 id = 0;
        bool full = false;
        bool video = false;
        crl::time deadline = 0;
        std::shared_ptr<Data::PhotoMedia> photo;
        std::shared_ptr<Data::DocumentMedia> document;
    };

    void flush() {
        for (auto i = _requests.begin(); i != _requests.end();) {
            const auto &request = i->second;
            auto kind = QByteArray();
            auto bytes = QByteArray();
            if (request.photo) {
                bytes = request.photo->imageBytes(request.full ? Data::PhotoSize::Large : Data::PhotoSize::Thumbnail);
                if (!bytes.isEmpty()) kind = "p";
            } else if (request.document) {
                const auto document = request.document->owner();
                if (!request.video && request.full && document->isImage()) {
                    const auto path=document->filepath(true);
                    if(!path.isEmpty() && QFileInfo(path).isFile()) {kind="j";bytes=path.toUtf8();}
                    else if(request.document->loaded()) {kind="i";bytes=request.document->bytes();}
                } else if (!request.video) {
                    if (const auto thumbnail=request.document->thumbnail()) {
                        auto buffer=QBuffer(&bytes);buffer.open(QIODevice::WriteOnly);
                        thumbnail->original().save(&buffer,"PNG");kind="p";
                    }
                } else {
                const auto path = document->filepath(true);
                if (!path.isEmpty() && QFileInfo(path).isFile()) {
                    kind = "f";
                    bytes = path.toUtf8();
                } else if (request.document->loaded() && !request.document->bytes().isEmpty()) {
                    kind = "v";
                    bytes = request.document->bytes();
                } else if (!request.full && !document->loading()) {
                    kind = "e";
                    bytes = "Open to download this video.";
                }
                }
            }
            if (bytes.size() > 32 * 1024 * 1024) {
                kind = "e";
                bytes = "The media exceeds the supported size.";
            } else if (bytes.isEmpty() && crl::now() > request.deadline) {
                kind = "e";
                bytes = "Media could not be loaded. Please try again.";
            }
            if (kind.isEmpty()) {
                ++i;
                continue;
            }
            publish("PG:MEDIA:" + QByteArray::number(request.peer) + '|' + QByteArray::number(request.id)
                + '|' + QByteArray::number(request.full ? 1 : 0) + '|' + kind + '|' + bytes.toHex());
            i = _requests.erase(i);
        }
    }

    std::map<FullMsgId, Request> _requests;

};

} // namespace PortalBridge
