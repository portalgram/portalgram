#pragma once
namespace PortalBridge {
class StickerPack final : public base::has_weak_ptr {
public:
    StickerPack(Window::SessionController *controller,Fn<bool(DocumentData*,PeerData*,qint64)> send):_controller(controller),_api(&controller->session().mtp()),_send(std::move(send)) {
        controller->session().data().stickers().updated(Data::StickersType::Stickers) | rpl::on_next([=]{_dirty=true;},_life);
    }
    bool handle(const QByteArray &line,PeerData *selected) {
        if(line=="pack_close"){clear();return true;}
        if(line.startsWith("pack_open:")) {
            const auto p=line.mid(10).split('|');if(p.size()!=3||!selected||p[1]!=QByteArray::number(SerializePeerId(selected->id)))return true;
            auto ok=false;const auto epoch=p[0].toULongLong(&ok);if(!ok)return true;const auto id=p[2].toLongLong(&ok);if(!ok)return true;
            const auto item=_controller->session().data().message(FullMsgId(selected->id,MsgId(id)));const auto media=item?item->media():nullptr;const auto doc=media?media->document():nullptr;const auto sticker=doc?doc->sticker():nullptr;
            if(!sticker||!sticker->set){publish("PG:NOTICE:"+tr::lng_stickers_not_found(tr::now).toUtf8().toHex());return true;}
            const auto &set=sticker->set;open(epoch,set.id?MTP_inputStickerSetID(MTP_long(set.id),MTP_long(set.accessHash)):MTP_inputStickerSetShortName(MTP_string(set.shortName)));return true;
        }
        if(line.startsWith("pack_set:")) {
            const auto p=line.mid(9).split('|');if(p.size()!=2)return true;auto ok=false;const auto epoch=p[0].toULongLong(&ok);if(!ok)return true;const auto id=p[1].toULongLong(&ok);if(!ok)return true;
            const auto &sets=_controller->session().data().stickers().sets();const auto i=sets.find(id);if(i!=sets.end())open(epoch,i->second->mtpInput());return true;
        }
        if(line.startsWith("pack_asset:")) {
            const auto p=line.mid(11).split('|');if(p.size()!=2||p[0]!=QByteArray::number(_epoch)||!_set)return true;auto ok=false;const auto id=p[1].toULongLong(&ok);if(!ok||!_allowed.contains(id)||_assets.contains(id)||_assets.size()>=16)return true;
            const auto document=_controller->session().data().document(DocumentId(id));auto media=document->createMediaView();media->checkStickerLarge();document->save(document->stickerOrGifOrigin(),QString());_assets.emplace(id,Asset{media,crl::now()});return true;
        }
        if(line.startsWith("pack_send:")) {
            const auto p=line.mid(10).split('|');if(p.size()!=4||p[0]!=QByteArray::number(_epoch)||!selected||p[1]!=QByteArray::number(SerializePeerId(selected->id)))return true;auto ok=false;const auto id=p[2].toULongLong(&ok);if(!ok||!_allowed.contains(id))return true;const auto reply=p[3].toLongLong(&ok);if(!ok||reply<0)return true;
            if(_send(_controller->session().data().document(DocumentId(id)),selected,reply))publish("PG:PACK_SENT:"+QByteArray::number(_epoch)+'|'+QByteArray::number(id));return true;
        }
        if(line.startsWith("pack_action:")) {
            const auto p=line.mid(12).split('|');if(p.size()!=2||p[0]!=QByteArray::number(_epoch)||!_set||_action)return true;const auto remove=p[1]=="remove";if(!remove&&p[1]!="install")return true;
            auto &stickers=_controller->session().data().stickers();const auto i=stickers.sets().find(_set);if(i==stickers.sets().end())return true;const auto set=i->second.get();const auto installed=bool(set->flags&Data::StickersSetFlag::Installed)&&!(set->flags&Data::StickersSetFlag::Archived);if(remove!=installed||(remove&&bool(set->flags&Data::StickersSetFlag::Official)))return true;
            const auto id=_set;_dirty=true;
            if(remove)_action=_api.request(MTPmessages_UninstallStickerSet(set->mtpInput())).done(crl::guard(this,[=](const MTPBool &result){_action=0;if(mtpIsTrue(result))_controller->session().data().stickers().removeFromInstalled(Data::StickersType::Stickers,{id},Data::Stickers::Removal::Uninstall);_dirty=true;})).fail(crl::guard(this,[=](const MTP::Error &error){failed(error);})).send();
            else _action=_api.request(MTPmessages_InstallStickerSet(set->mtpInput(),MTP_bool(false))).done(crl::guard(this,[=](const MTPmessages_StickerSetInstallResult &result){_action=0;auto &stickers=_controller->session().data().stickers();if(result.type()==mtpc_messages_stickerSetInstallResultArchive)stickers.applyArchivedResult(result.c_messages_stickerSetInstallResultArchive());stickers.installLocally(id);_dirty=true;})).fail(crl::guard(this,[=](const MTP::Error &error){failed(error);})).send();return true;
        }
        return false;
    }
    void flush() {
        if(_dirty&&_epoch){_dirty=false;auto rows=QByteArray();const auto label=[&](const char *key,const QString &value){rows+="L\t"+QByteArray(key)+'\t'+value.toUtf8().toHex()+'\n';};
            label("loading",tr::lng_contacts_loading(tr::now));label("add",tr::lng_stickers_add_pack(tr::now));label("remove",tr::lng_stickers_remove_pack_button(tr::now));label("cancel",tr::lng_cancel(tr::now));label("done",tr::lng_about_done(tr::now));label("remove_confirm",tr::lng_stickers_remove_pack_confirm(tr::now));label("busy",_action?u"1"_q:u"0"_q);
            const auto &sets=_controller->session().data().stickers().sets();const auto i=sets.find(_set);if(i!=sets.end()){const auto set=i->second.get();label("official",(set->flags&Data::StickersSetFlag::Official)?u"1"_q:u"0"_q);label("confirm",tr::lng_stickers_remove_pack(tr::now,lt_sticker_pack,set->title));rows+="S\t"+QByteArray::number(_set)+'\t'+set->title.toUtf8().toHex()+'\t'+QByteArray::number(bool(set->flags&Data::StickersSetFlag::Installed)&&!(set->flags&Data::StickersSetFlag::Archived)?1:0)+'\n';
                for(const auto document:set->stickers){if(_allowed.size()>=2048)break;const auto sticker=document->sticker();if(!sticker)continue;const auto id=uint64(document->id);_allowed.emplace(id);rows+="I\t"+QByteArray::number(id)+'\t'+QByteArray::number(sticker->isLottie()?1:sticker->isWebm()?2:0)+'\t'+QByteArray::number(document->dimensions.width())+'\t'+QByteArray::number(document->dimensions.height())+'\t'+QByteArray::number(document->isPremiumSticker()&&!_controller->session().premium()?1:0)+'\t'+sticker->alt.toUtf8().toHex()+'\n';}}
            publish("PG:STICKER_PACK:"+QByteArray::number(_epoch)+"|1|"+QByteArray::number(_request?1:0)+'|'+rows.toHex());}
        for(auto i=_assets.begin();i!=_assets.end();){const auto media=i->second.media;const auto document=media->owner();if(!media->loaded()&&crl::now()-i->second.created<30000){++i;continue;}auto bytes=media->bytes();const auto path=document->filepath(true);auto kind=document->sticker()->isWebm()?'v':document->sticker()->isLottie()?'j':'p';if(bytes.isEmpty()){auto file=QFile(path);if(file.open(QIODevice::ReadOnly)&&file.size()<=16*1024*1024)bytes=file.readAll();}if(bytes.isEmpty()||bytes.size()>16*1024*1024)kind='e';publish("PG:PACK_ASSET:"+QByteArray::number(_epoch)+'|'+QByteArray::number(i->first)+'|'+QByteArray(1,kind)+'|'+bytes.toHex());i=_assets.erase(i);}
    }
private:
    void clear(){if(_request)_api.request(base::take(_request)).cancel();_epoch=0;_set=0;_allowed.clear();_assets.clear();}
    void open(quint64 epoch,MTPInputStickerSet input){clear();_epoch=epoch;_dirty=true;_request=_api.request(MTPmessages_GetStickerSet(input,MTP_int(0))).done(crl::guard(this,[=](const MTPmessages_StickerSet &result){if(_epoch!=epoch)return;_request=0;if(result.type()==mtpc_messages_stickerSet){const auto set=_controller->session().data().stickers().feedSetFull(result.c_messages_stickerSet());_set=set->id;}_dirty=true;})).fail(crl::guard(this,[=](const MTP::Error &error){if(_epoch==epoch){_request=0;failed(error);}})).send();}
    void failed(const MTP::Error &error){_action=0;_dirty=true;if(!MTP::IgnoreError(error))publish("PG:NOTICE:"+error.type().toUtf8().toHex());}
    struct Asset{std::shared_ptr<Data::DocumentMedia> media;crl::time created;};
    Window::SessionController *_controller;MTP::Sender _api;Fn<bool(DocumentData*,PeerData*,qint64)> _send;rpl::lifetime _life;
    quint64 _epoch=0,_set=0;mtpRequestId _request=0,_action=0;bool _dirty=false;base::flat_set<uint64> _allowed;std::map<uint64,Asset> _assets;
};
}
