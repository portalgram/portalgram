#pragma once
#include "data/stickers/data_custom_emoji.h"
#include "data/data_document_media.h"
#include "lottie/lottie_common.h"
#include <QtCore/QFile>
#include <cctype>
namespace PortalBridge {
class InlineAssets final : public base::has_weak_ptr {
public:
    explicit InlineAssets(Window::SessionController *controller):_controller(controller),_api(&controller->session().mtp()){}
    std::pair<QByteArray,quint64> allow(HistoryItem *item) {
        auto spans=QByteArray();auto tgs=quint64(0);
        if(!item||item->isService()||item->isTtlCoveredMedia()||HistoryView::ItemHasTtl(item))return {spans,tgs};
        for(const auto &entity:item->originalText().entities)if(entity.type()==EntityType::CustomEmoji){
            const auto id=Data::ParseCustomEmojiData(entity.data());
            if(id&&_allowed.size()<4096){_allowed.emplace(uint64(id));spans+=QByteArray::number(entity.offset())+','+QByteArray::number(entity.length())+','+QByteArray::number(uint64(id))+';';}
        }
        const auto media=item->media();const auto document=media?media->document():nullptr;
        if(document&&((document->sticker()&&document->sticker()->isLottie())||(!document->sticker()&&document->filename().endsWith(u".tgs"_q,Qt::CaseInsensitive)))&&document->size<=2*1024*1024){tgs=uint64(document->id);_allowed.emplace(tgs);_tgs.emplace(tgs);}
        return {spans,tgs};
    }
    void clear(){_requests.clear();_allowed.clear();_tgs.clear();}
    bool handle(const QByteArray &line,PeerData *selected){
        if(!line.startsWith("inline_asset:"))return false;
        const auto p=line.mid(13).split('|');if(p.size()!=2||!selected||p[0]!=QByteArray::number(SerializePeerId(selected->id)))return true;
        auto valid=false;const auto id=p[1].toULongLong(&valid);if(!valid||!_allowed.contains(id)||_requests.contains(id)||_requests.size()>=16)return true;
        _requests.emplace(id,Request{nullptr,crl::now()});
        if(_tgs.contains(id)){load(id);return true;}
        _api.request(MTPmessages_GetCustomEmojiDocuments(MTP_vector<MTPlong>({MTP_long(id)}))).done(crl::guard(this,[=](const MTPVector<MTPDocument> &result){
            if(!_requests.contains(id))return;
            for(const auto &data:result.v)_controller->session().data().processDocument(data);
            load(id);
        })).fail(crl::guard(this,[=](const MTP::Error &){fail(id);})).send();return true;
    }
    void flush(){
        for(auto i=_requests.begin();i!=_requests.end();){const auto id=i->first;auto &request=i->second;
            if(crl::now()-request.created>30000){++i;fail(id);continue;}
            if(!request.media||!request.media->loaded()){++i;continue;}
            const auto media=request.media;const auto document=media->owner();auto bytes=media->bytes();const auto path=document->filepath(true);
            if(bytes.isEmpty()){auto file=QFile(path);if(file.open(QIODevice::ReadOnly)&&file.size()<=4*1024*1024)bytes=file.readAll();}
            const auto sticker=document->sticker();const auto kind=_tgs.contains(id)||(sticker&&sticker->isLottie())?'j':sticker&&sticker->isWebm()?'v':'p';
            if(kind=='j')bytes=Lottie::ReadContent(bytes,path);
            if(bytes.isEmpty()||bytes.size()>8*1024*1024){++i;fail(id);continue;}
            publish("PG:INLINE_ASSET:"+QByteArray::number(id)+'|'+QByteArray(1,document->emojiUsesTextColor()?char(std::toupper(kind)):kind)+'|'+bytes.toHex());i=_requests.erase(i);
        }
    }
private:
    void load(quint64 id){
        const auto i=_requests.find(id);if(i==_requests.end())return;
        const auto document=_controller->session().data().document(DocumentId(id));
        if((!document->sticker()&&!_tgs.contains(id))||document->size>4*1024*1024){fail(id);return;}
        i->second.media=document->createMediaView();document->save(document->stickerOrGifOrigin(),QString());
    }
    void fail(quint64 id){if(_requests.erase(id))publish("PG:INLINE_ASSET:"+QByteArray::number(id)+"|e|");}
    struct Request{std::shared_ptr<Data::DocumentMedia> media;crl::time created=0;};
    Window::SessionController *_controller;MTP::Sender _api;
    base::flat_set<quint64> _allowed,_tgs;std::map<quint64,Request> _requests;
};
}
