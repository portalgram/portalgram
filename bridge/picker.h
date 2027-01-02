#pragma once
#include "api/api_common.h"
#include "api/api_sending.h"
#include "base/unixtime.h"
#include "base/timer.h"
#include "chat_helpers/emoji_keywords.h"
#include "core/core_settings.h"
#include "data/data_document_media.h"
#include "data/data_file_origin.h"
#include "data/components/recent_inline_bots.h"
#include "data/stickers/data_stickers.h"
#include "inline_bots/inline_bot_result.h"
#include "history/history_item_helpers.h"
#include "ui/text/format_values.h"
#include "window/section_widget.h"
#include "lang/lang_hardcoded.h"
#include "lottie/lottie_common.h"
#include "mtproto/mtproto_config.h"
#include "ui/emoji_config.h"
#include <QtCore/QFile>
namespace PortalBridge {
class Picker final : public base::has_weak_ptr {
public:
    Picker(Window::SessionController *controller)
    : _controller(controller),_api(&controller->session().mtp()),_timer([=]{search();}) {
        auto &stickers=controller->session().data().stickers();
        stickers.updated(Data::StickersType::Stickers) | rpl::on_next([=]{_dirty=true;},_life);
        stickers.recentUpdated(Data::StickersType::Stickers) | rpl::on_next([=]{_dirty=true;},_life);
        stickers.savedGifsUpdated() | rpl::on_next([=]{_dirty=true;},_life);
        Core::App().settings().recentEmojiUpdated() | rpl::on_next([=]{_dirty=true;},_life);
        Core::App().emojiKeywords().refreshed() | rpl::on_next([=]{_dirty=true;},_life);
    }
    ~Picker(){cancel();}
    bool sendPack(DocumentData *document,PeerData *peer,qint64 reply) {
        if(!document||!peer)return false;auto message=Api::MessageToSend(Api::SendAction(_controller->session().data().history(peer)));
        if(reply){const auto item=_controller->session().data().message(FullMsgId(peer->id,MsgId(reply)));if(!item||!item->isRegular())return false;message.action.replyTo.messageId=item->fullId();message.action.replyTo.topicRootId=item->topicRootId();}
        return sendDocument(document,std::move(message),nullptr);
    }
    bool handle(const QByteArray &line,PeerData *selected) {
        if(line=="picker_close"){cancel();_active=false;_assets.clear();_allowed.clear();return true;}
        if(line.startsWith("picker_recent:")||line.startsWith("picker_variant:")) {
            const auto variant=line.startsWith("picker_variant:");const auto value=line.mid(variant?15:14);
            const auto bytes=QByteArray::fromHex(value);if(bytes.size()>128||bytes.toHex()!=value.toLower())return true;
            const auto text=QString::fromUtf8(bytes);auto length=0;const auto emoji=Ui::Emoji::Find(text,&length);
            if(emoji&&length==text.size()){if(variant&&emoji->hasVariants())Core::App().settings().saveEmojiVariant(emoji);Core::App().settings().incrementRecentEmoji(Core::RecentEmojiId{emoji});Core::App().saveSettingsDelayed();_dirty=true;}return true;
        }
        if(line.startsWith("picker:")) {
            const auto p=line.mid(7).split('|');if(p.size()!=4)return true;auto ok=false;const auto epoch=p[0].toULongLong(&ok);if(!ok)return true;
            const auto tab=p[1].toInt(&ok);if(!ok||tab<0||tab>2)return true;const auto bytes=QByteArray::fromHex(p[2]);if(bytes.size()>256||bytes.toHex()!=p[2].toLower())return true;
            const auto query=QString::fromUtf8(bytes);if(query.toUtf8()!=bytes)return true;const auto peer=p[3].toULongLong(&ok);if(!ok)return true;
            cancel();_active=true;_dirty=true;_epoch=epoch;_tab=tab;_query=query;_peer=peer;_allowed.clear();_allowedSets.clear();_searchSets.clear();_searchDocuments.clear();_inlineResults.clear();_assets.clear();_offset.clear();_previous.clear();
            _controller->session().api().updateStickers();Core::App().emojiKeywords().refresh();
            if(tab&& !query.trimmed().isEmpty())_timer.callOnce(400);return true;
        }
        if(line.startsWith("picker_asset:")) {
            const auto p=line.mid(13).split('|');if(p.size()!=2||p[0]!=QByteArray::number(_epoch)||!_active)return true;auto ok=false;const auto id=p[1].toULongLong(&ok);if(!ok||!_allowed.contains(id)||_assets.size()>=16)return true;
            const auto document=_controller->session().data().document(DocumentId(id));if(!document||_assets.contains(id))return true;
            auto media=document->createMediaView();media->thumbnailWanted(document->stickerOrGifOrigin());if(document->sticker())media->checkStickerLarge();document->save(document->stickerOrGifOrigin(),QString());_assets.emplace(id,Asset{std::move(media),crl::now()});return true;
        }
        if(line.startsWith("picker_more:")){if(line.mid(12)==QByteArray::number(_epoch)&&_active&&!_offset.isEmpty()&&!_request)searchGifs();return true;}
        if(line.startsWith("picker_install:")) {
            const auto p=line.mid(15).split('|');auto ok=false;if(p.size()!=2||p[0]!=QByteArray::number(_epoch)||!_active||_tab!=1)return true;const auto id=p[1].toULongLong(&ok);if(!ok||!_allowedSets.contains(id))return true;
            const auto &sets=_controller->session().data().stickers().sets();const auto i=sets.find(id);if(i==sets.end()||(i->second->flags&Data::StickersSetFlag::Installed))return true;
            _api.request(MTPmessages_InstallStickerSet(i->second->mtpInput(),MTP_bool(false))).done(crl::guard(this,[=](const MTPmessages_StickerSetInstallResult &){_controller->session().data().stickers().installLocally(id);_dirty=true;})).fail(crl::guard(this,[=](const MTP::Error &error){if(!MTP::IgnoreError(error))publish("PG:NOTICE:"+error.type().toUtf8().toHex());})).send();return true;
        }
        if(line.startsWith("picker_send:")) {
            const auto p=line.mid(12).split('|');if(p.size()!=4||p[0]!=QByteArray::number(_epoch)||!_active||!selected||p[1]!=QByteArray::number(SerializePeerId(selected->id)))return true;
            auto ok=false;const auto id=p[2].toULongLong(&ok);if(!ok||!_allowed.contains(id))return true;const auto reply=p[3].toLongLong(&ok);if(!ok||reply<0)return true;
            const auto document=_controller->session().data().document(DocumentId(id));if(!document)return true;
            auto message=Api::MessageToSend(Api::SendAction(_controller->session().data().history(selected)));
            if(reply){const auto item=_controller->session().data().message(FullMsgId(selected->id,MsgId(reply)));if(!item||!item->isRegular())return true;message.action.replyTo.messageId=item->fullId();message.action.replyTo.topicRootId=item->topicRootId();}
            const auto i=_inlineResults.find(id);
            const auto sent=sendDocument(document,std::move(message),i!=_inlineResults.end()?i->second:nullptr);if(sent)publish("PG:PICKER_SENT:"+QByteArray::number(_epoch)+'|'+QByteArray::number(id));return true;
        }
        return false;
    }
    void flush() {
        if(!_active)return;
        if(_dirty) {
            _dirty=false;auto rows=QByteArray();const auto text=[](const QString &s){return s.toUtf8().toHex();};
            const auto label=[&](const char *key,const QString &value){rows+="L\t"+QByteArray(key)+'\t'+text(value)+'\n';};
            label("emoji",tr::lng_switch_emoji(tr::now));label("stickers",tr::lng_switch_stickers(tr::now));label("gifs",tr::lng_switch_gifs(tr::now));label("search",tr::lng_dlg_filter(tr::now));label("loading",tr::lng_contacts_loading(tr::now));label("empty",tr::lng_stickers_nothing_found(tr::now));label("recent",tr::lng_recent_stickers(tr::now));label("people",tr::lng_emoji_category1(tr::now));label("nature",tr::lng_emoji_category2(tr::now));label("food",tr::lng_emoji_category3(tr::now));label("activity",tr::lng_emoji_category4(tr::now));label("travel",tr::lng_emoji_category5(tr::now));label("objects",tr::lng_emoji_category6(tr::now));label("symbols",tr::lng_emoji_category7(tr::now));label("results",tr::lng_search_results_header(tr::now));label("add",tr::lng_stickers_featured_add(tr::now));
            rows+="N\t"+QByteArray::number(!_offset.isEmpty()?1:0)+'\n';
            for(auto i=0;i<Ui::Emoji::internal::FullCount();++i){const auto emoji=Ui::Emoji::internal::ByIndex(i);if(!emoji->colored()&&emoji->hasVariants()){const auto variant=Core::App().settings().lookupEmojiVariant(emoji);if(variant!=emoji)rows+="V\t"+text(emoji->text())+'\t'+text(variant->text())+'\n';}}
            for(const auto &recent:Core::App().settings().recentEmoji())if(const auto emoji=std::get_if<EmojiPtr>(&recent.id.data);emoji&&*emoji)rows+="R\t"+text((*emoji)->text())+'\n';
            if(_tab==0&&!_query.isEmpty())for(const auto &result:Core::App().emojiKeywords().query(_query))if(result.emoji)rows+="Q\t"+text(result.emoji->text())+'\n';
            _allowed.clear();_allowedSets.clear();
            auto &stickers=_controller->session().data().stickers();auto count=0;
            const auto item=[&](DocumentData *document){if(!document||count++>=8192)return;const auto sticker=document->sticker();if(_tab==1&&!sticker)return;if(_tab==2&&!document->isAnimation())return;const auto id=uint64(document->id);_allowed.emplace(id);const auto kind=!sticker?3:sticker->isLottie()?1:sticker->isWebm()?2:0;
                rows+="I\t"+QByteArray::number(id)+'\t'+QByteArray::number(kind)+'\t'+QByteArray::number(document->dimensions.width())+'\t'+QByteArray::number(document->dimensions.height())+'\t'+QByteArray::number(document->isPremiumSticker()&&!_controller->session().premium()?1:0)+'\t'+(sticker?text(sticker->alt):QByteArray())+'\n';};
            const auto section=[&](uint64 id,const QString &title,bool installed){_allowedSets.emplace(id);rows+="S\t"+QByteArray::number(id)+'\t'+text(title)+'\t'+QByteArray::number(installed?1:0)+'\n';};
            const auto set=[&](uint64 id){const auto i=stickers.sets().find(id);if(i==stickers.sets().end())return;const auto data=i->second.get();const auto installed=bool(data->flags&Data::StickersSetFlag::Installed);if(data->stickers.empty()&&data->covers.empty()){_controller->session().api().scheduleStickerSetRequest(id,data->accessHash);_controller->session().api().requestStickerSets();return;}section(id,data->title,installed);for(const auto document:data->stickers.empty()?data->covers:data->stickers)item(document);};
            if(_tab==1) {
                if(_query.isEmpty()) {
                    const auto faved=stickers.sets().find(Data::Stickers::FavedSetId);auto favorites=base::flat_set<DocumentId>();
                    if(faved!=stickers.sets().end()&&!faved->second->stickers.empty()){section(Data::Stickers::FavedSetId,Lang::Hard::FavedSetTitle(),true);for(const auto document:faved->second->stickers){favorites.emplace(document->id);item(document);}}
                    auto recent=std::vector<DocumentData*>();auto seen=base::flat_set<DocumentId>();const auto add=[&](DocumentData *d){if(d&&!favorites.contains(d->id)&&seen.emplace(d->id).second&&recent.size()<20)recent.push_back(d);};
                    for(const auto id:{Data::Stickers::CloudRecentSetId})if(const auto i=stickers.sets().find(id);i!=stickers.sets().end())for(const auto d:i->second->stickers)add(d);
                    for(const auto &entry:stickers.getRecentPack())add(entry.first);
                    if(const auto i=stickers.sets().find(Data::Stickers::CustomSetId);i!=stickers.sets().end())for(const auto d:i->second->stickers)add(d);
                    if(!recent.empty()){section(Data::Stickers::RecentSetId,tr::lng_recent_stickers(tr::now),true);for(const auto d:recent)item(d);}
                    for(const auto id:stickers.setsOrder())set(id);
                    if(stickers.setsOrder().empty())for(const auto id:stickers.featuredSetsOrder())set(id);
                } else {
                    if(!_searchDocuments.empty()){section(Data::Stickers::NoneSetId,tr::lng_search_results_header(tr::now),true);for(const auto id:_searchDocuments)item(_controller->session().data().document(id));}
                    auto added=base::flat_set<uint64>();for(const auto id:stickers.setsOrder()){const auto i=stickers.sets().find(id);if(i!=stickers.sets().end()&&(i->second->title.contains(_query,Qt::CaseInsensitive)||i->second->shortName.contains(_query,Qt::CaseInsensitive))){set(id);added.emplace(id);}}
                    for(const auto id:_searchSets)if(added.emplace(id).second)set(id);
                }
            } else if(_tab==2){section(0,QString(),true);if(_query.isEmpty()){for(const auto document:stickers.savedGifs())item(document);}else{for(const auto id:_gifOrder)item(_controller->session().data().document(DocumentId(id)));}}
            const auto payload=QByteArray::number(_epoch)+'|'+QByteArray::number(_tab)+'|'+QByteArray::number((_timer.isActive()||_request||_setsRequest||_stickersRequest||_resolveRequest)?1:0)+'|'+rows.toHex();if(payload!=_previous){_previous=payload;publish("PG:PICKER:"+payload);}
        }
        for(auto i=_assets.begin();i!=_assets.end();) {
            const auto id=i->first;const auto media=i->second.media;const auto document=media->owner();if(!media->loaded()){if(crl::now()-i->second.created<30000){++i;continue;}publish("PG:PICKER_ASSET:"+QByteArray::number(_epoch)+'|'+QByteArray::number(id)+"|e|"+QByteArray("Preview loading timed out.").toHex());i=_assets.erase(i);continue;}
            auto bytes=media->bytes();const auto path=document->filepath(true);const auto moving=!document->sticker()||document->sticker()->isWebm();auto kind=moving?'v':document->sticker()->isLottie()?'j':'p';
            if(moving&&!path.isEmpty()){kind='f';bytes=path.toUtf8();}else{if(bytes.isEmpty()){auto file=QFile(path);if(file.open(QIODevice::ReadOnly)&&file.size()<=16*1024*1024)bytes=file.readAll();}if(kind=='j')bytes=Lottie::ReadContent(bytes,path);}
            if(!bytes.isEmpty()&&bytes.size()<=16*1024*1024)publish("PG:PICKER_ASSET:"+QByteArray::number(_epoch)+'|'+QByteArray::number(id)+'|'+QByteArray(1,kind)+'|'+bytes.toHex());
            i=_assets.erase(i);
        }
    }
private:
    bool sendDocument(DocumentData *document,Api::MessageToSend message,std::shared_ptr<InlineBots::Result> result) {
        const auto history=message.action.history;const auto peer=history->peer;
        if(!Data::CanSend(peer,document->requiredSendRight(),!message.action.replyTo.topicRootId)) {
            const auto error=Data::RestrictionError(peer,document->requiredSendRight());
            if(!error.text.isEmpty())publish("PG:NOTICE:"+error.text.toUtf8().toHex());return false;
        }
        if(const auto left=peer->slowmodeSecondsLeft()){publish("PG:NOTICE:"+tr::lng_slowmode_enabled(tr::now,lt_left,Ui::FormatDurationWordsSlowmode(left)).toUtf8().toHex());return false;}
        if(peer->slowmodeApplied()&&history->latestSendingMessage()){publish("PG:NOTICE:"+tr::lng_slowmode_no_many(tr::now).toUtf8().toHex());return false;}
        if(Window::ShowSendPremiumError(_controller,document)||ShowEphemeralReplyTextOnlyError(_controller->uiShow(),&_controller->session(),message.action.replyTo.messageId))return false;
        if(result){const auto error=result->getErrorOnSend(history);if(error){if(!error.text.isEmpty())publish("PG:NOTICE:"+error.text.toUtf8().toHex());return false;}}
        const auto checked=_payment.check(_controller,peer,message.action.options,1,crl::guard(this,[=](int approved){auto copy=message;copy.action.options.starsApproved=approved;sendDocument(document,std::move(copy),result);}));
        if(!checked)return false;
        message.action.generateLocal=true;
        if(result&&_bot){_controller->session().api().sendInlineResult(_bot,result.get(),message.action,std::nullopt);_controller->session().recentInlineBots().bump(_bot);}
        else Api::SendExistingDocument(std::move(message),document);
        const auto pending=history->latestSendingMessage();
        publish("PG:MEDIA_SENT:"+QByteArray::number(SerializePeerId(peer->id))+'|'+QByteArray::number(pending?pending->id.bare:0)+'|'+QByteArray::number(uint64(document->id)));
        return true;
    }
    void cancel(){_timer.cancel();for(auto request:{&_request,&_setsRequest,&_stickersRequest,&_resolveRequest})if(*request)_api.request(base::take(*request)).cancel();}
    void search(){if(!_active||_query.trimmed().isEmpty())return;const auto epoch=_epoch;_dirty=true;
        if(_tab==1){
            _setsRequest=_api.request(MTPmessages_SearchStickerSets(MTP_flags(0),MTP_string(_query),MTP_long(0))).done(crl::guard(this,[=](const MTPmessages_FoundStickerSets &result){if(_epoch!=epoch)return;_setsRequest=0;_dirty=true;if(result.type()==mtpc_messages_foundStickerSets)for(const auto &covered:result.c_messages_foundStickerSets().vsets().v){const auto set=_controller->session().data().stickers().feedSet(covered);_searchSets.push_back(set->id);}})).fail(crl::guard(this,[=](const MTP::Error &){if(_epoch==epoch){_setsRequest=0;_dirty=true;}})).send();
            _stickersRequest=_api.request(MTPmessages_SearchStickers(MTP_flags(0),MTP_string(_query),MTPstring(),MTP_vector<MTPstring>(),MTP_int(0),MTP_int(50),MTP_long(0))).done(crl::guard(this,[=](const MTPmessages_FoundStickers &result){if(_epoch!=epoch)return;_stickersRequest=0;_dirty=true;if(result.type()==mtpc_messages_foundStickers)for(const auto &data:result.c_messages_foundStickers().vstickers().v)_searchDocuments.push_back(_controller->session().data().processDocument(data)->id);})).fail(crl::guard(this,[=](const MTP::Error &){if(_epoch==epoch){_stickersRequest=0;_dirty=true;}})).send();
        }else if(_tab==2){_gifOrder.clear();if(_bot)searchGifs();else{_resolveRequest=_api.request(MTPcontacts_ResolveUsername(MTP_flags(0),MTP_string(_controller->session().serverConfig().gifSearchUsername),MTP_string())).done(crl::guard(this,[=](const MTPcontacts_ResolvedPeer &result){if(_epoch!=epoch)return;_resolveRequest=0;const auto &data=result.data();_controller->session().data().processUsers(data.vusers());_controller->session().data().processChats(data.vchats());const auto peer=_controller->session().data().peerLoaded(peerFromMTP(data.vpeer()));_bot=peer?peer->asUser():nullptr;if(_bot)searchGifs();else _dirty=true;})).fail(crl::guard(this,[=](const MTP::Error &){if(_epoch==epoch){_resolveRequest=0;_dirty=true;}})).send();}}
    }
    void searchGifs(){if(!_bot||_request)return;const auto epoch=_epoch;const auto peer=_controller->session().data().peerLoaded(DeserializePeerId(_peer));if(!peer)return;
        _request=_api.request(MTPmessages_GetInlineBotResults(MTP_flags(0),_bot->inputUser(),peer->input(),MTPInputGeoPoint(),MTP_string(_query),MTP_string(_offset))).done(crl::guard(this,[=](const MTPmessages_BotResults &result){if(_epoch!=epoch)return;_request=0;_dirty=true;const auto &data=result.data();if(const auto offset=data.vnext_offset())_offset=qs(*offset);else _offset.clear();for(const auto &raw:data.vresults().v){const auto entry=InlineBots::Result::Create(&_controller->session(),data.vquery_id().v,raw);if(const auto doc=entry?entry->document():nullptr;doc&&doc->isAnimation()){const auto id=uint64(doc->id);if(!_inlineResults.contains(id))_gifOrder.push_back(id);_inlineResults[id]=entry;}}})).fail(crl::guard(this,[=](const MTP::Error &){if(_epoch==epoch){_request=0;_offset.clear();_dirty=true;}})).send();
    }
    Window::SessionController *_controller;
    MTP::Sender _api;
    SendPaymentHelper _payment;
    base::Timer _timer;
    rpl::lifetime _life;
    bool _active=false,_dirty=false;
    int _tab=0;
    quint64 _epoch=0,_peer=0;
    QString _query,_offset;
    QByteArray _previous;
    mtpRequestId _request=0,_setsRequest=0,_stickersRequest=0,_resolveRequest=0;
    UserData *_bot=nullptr;
    base::flat_set<uint64> _allowed,_allowedSets;
    std::vector<uint64> _searchSets,_gifOrder;
    std::vector<DocumentId> _searchDocuments;
    std::map<uint64,std::shared_ptr<InlineBots::Result>> _inlineResults;
    struct Asset{std::shared_ptr<Data::DocumentMedia> media;crl::time created=0;};
    std::map<uint64,Asset> _assets;

};
}
