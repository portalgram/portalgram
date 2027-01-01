#pragma once
#include "api/api_premium.h"
#include "data/data_star_gift.h"
#include "data/data_document_media.h"
#include "data/data_file_origin.h"
#include "lottie/lottie_common.h"
#include "ui/image/image_prepare.h"
#include <QtCore/QFile>

namespace PortalBridge {
class ProfileGifts {
public:
    ProfileGifts(QWidget *widget, Window::SessionController *controller) : _widget(widget),_controller(controller),_api(&controller->session().mtp()) {}
    void close() {
        if(_request) _api.request(base::take(_request)).cancel();
        ++_generation;_peer=nullptr;_entries.clear();_assets.clear();_offset.clear();_done=false;_previous.clear();
    }
    void open(UserData *peer) {close();_peer=peer;load();flush();}
    bool handle(const QByteArray &line) {
        if(!line.startsWith("peer_gifts:")) return false;
        if(!_peer) return true;
        const auto parts=line.mid(11).split('|');
        if(parts.size()<3 || parts[0]!=QByteArray::number(SerializePeerId(_peer->id)) || parts[1]!=QByteArray::number(_generation)) return true;
        if(parts[2]=="more") load();
        else if(parts[2]=="asset" && parts.size()==4) {
            auto ok=false;const auto index=parts[3].toUInt(&ok);
            if(!ok || index>=_entries.size() || _assets.size()>=24) return true;
            if(!_assets.contains(index)) {
                const auto &info=_entries[index].info;
                const auto document=info.unique ? info.unique->model.document : info.document;
                auto media=document->createMediaView();
                media->checkStickerLarge();document->save(Data::FileOrigin(),QString());
                _assets.emplace(index,Asset{std::move(media),crl::now()});
            }
        }
        return true;
    }
    void flush() {
        if(!_peer) return;
        auto rows=QByteArray();
        for(auto index=0U;index<_entries.size();++index) {
            const auto &gift=_entries[index];const auto unique=gift.info.unique;
            const auto sender=gift.fromId ? _peer->owner().peerLoaded(gift.fromId) : nullptr;
            rows+=QByteArray::number(index)+'\t'+(unique ? Data::UniqueGiftName(*unique) : tr::lng_gift_link_label_gift(tr::now)).toUtf8().toHex()
                +'\t'+QByteArray::number(unique ? 1 : 0)+'\t'+QByteArray::number(gift.pinned ? 1 : 0)
                +'\t'+QByteArray::number(unique ? unique->number : 0)
                +'\t'+QByteArray::number(unique ? unique->backdrop.centerColor.rgb() & 0xFFFFFF : 0x17212b,16)
                +'\t'+QByteArray::number(unique ? unique->backdrop.edgeColor.rgb() & 0xFFFFFF : 0x17212b,16)
                +'\t'+(sender && !gift.anonymous ? sender->name() : tr::lng_gift_from_hidden(tr::now)).toUtf8().toHex()
                +'\t'+QDateTime::fromSecsSinceEpoch(gift.date).toString(u"d MMM yyyy, HH:mm"_q).toUtf8().toHex()
                +'\t'+QByteArray::number(gift.info.stars)+'\t'+gift.message.text.toUtf8().toHex()
                +'\t'+(unique ? unique->model.name : QString()).toUtf8().toHex()
                +'\t'+(unique ? unique->backdrop.name : QString()).toUtf8().toHex()
                +'\t'+(unique ? unique->pattern.name : QString()).toUtf8().toHex()+'\n';
        }
        const auto data=QByteArray::number(SerializePeerId(_peer->id))+'|'+QByteArray::number(_generation)+'|'+QByteArray::number(_request ? 1 : 0)+'|'+QByteArray::number(_done ? 1 : 0)+'|'+rows.toHex();
        if(data!=_previous) {_previous=data;publish("PG:PEER_GIFTS:"+data);}
        for(auto i=_assets.begin();i!=_assets.end();) {
            const auto index=i->first;const auto media=i->second.media;const auto document=media->owner();
            if(!media->loaded()) {
                if(crl::now()-i->second.created>30000) {publish("PG:GIFT_ASSET:"+QByteArray::number(SerializePeerId(_peer->id))+'|'+QByteArray::number(_generation)+'|'+QByteArray::number(index)+"|e|"+tr::lng_bot_media_previews_load_failed(tr::now).toUtf8().toHex());i=_assets.erase(i);}else ++i;
                continue;
            }
            const auto sticker=document->sticker();
            auto content=sticker && sticker->isLottie() ? Lottie::ReadContent(media->bytes(),document->filepath(true)) : media->bytes();
            if(sticker && sticker->isLottie()) content=Images::UnpackGzip(content);
            if(content.isEmpty() && (!sticker || !sticker->isLottie())) {auto file=QFile(document->filepath(true));if(file.open(QIODevice::ReadOnly) && file.size()<=Lottie::kMaxFileSize) content=file.readAll();}
            if(!content.isEmpty() && content.size()<=5*1024*1024) publish("PG:GIFT_ASSET:"+QByteArray::number(SerializePeerId(_peer->id))+'|'+QByteArray::number(_generation)+'|'+QByteArray::number(index)+'|'+(sticker && sticker->isLottie() ? "j" : "p")+'|'+content.toHex());
            i=_assets.erase(i);
        }
    }
private:
    void load() {
        if(!_peer || _request || _done) return;
        const auto generation=_generation;
        _request=_api.request(MTPpayments_GetSavedStarGifts(MTP_flags(0),_peer->input(),MTP_int(0),MTP_string(_offset),MTP_int(50)))
            .done(crl::guard(_widget,[=](const MTPpayments_SavedStarGifts &result) {
                if(generation!=_generation || !_peer) return;
                _request=0;const auto &data=result.data();
                _peer->owner().processUsers(data.vusers());_peer->owner().processChats(data.vchats());
                if(const auto offset=data.vnext_offset()) _offset=qs(*offset);else _done=true;
                for(const auto &gift : data.vgifts().v) if(auto parsed=Api::FromTL(_peer,gift)) _entries.push_back(std::move(*parsed));
                flush();
            })).fail(crl::guard(_widget,[=](const MTP::Error &error) {
                if(generation!=_generation) return;
                _request=0;if(!MTP::IgnoreError(error)) publish("PG:NOTICE:"+error.type().toUtf8().toHex());
            })).send();
    }
    QWidget *_widget;
    Window::SessionController *_controller;
    MTP::Sender _api;
    UserData *_peer=nullptr;
    mtpRequestId _request=0;
    quint64 _generation=0;
    QString _offset;
    bool _done=false;
    std::vector<Data::SavedStarGift> _entries;
    struct Asset {std::shared_ptr<Data::DocumentMedia> media;crl::time created=0;};
    std::map<unsigned,Asset> _assets;
    QByteArray _previous;
};
}
