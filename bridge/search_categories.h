#pragma once
#include "api/api_peer_search.h"
#include "data/data_channel.h"
#include "data/data_folder.h"
#include "data/components/top_peers.h"
#include "dialogs/dialogs_main_list.h"
#include "dialogs/dialogs_indexed_list.h"
#include "dialogs/dialogs_row.h"
#include "styles/style_credits.h"
#include <QtCore/QBuffer>
#include <QtGui/QPainter>
#include "api/api_single_message_search.h"
#include "data/data_search_controller.h"
#include "data/data_download_manager.h"
#include "dialogs/dialogs_search_posts.h"
#include "dialogs/dialogs_entry.h"
#include "storage/storage_shared_media.h"
#include "settings/settings_credits_graphics.h"
#include "settings/sections/settings_premium.h"
#include "base/unixtime.h"
#include "ui/text/text_utilities.h"
#include <QtCore/QFileInfo>
namespace PortalBridge {
class SearchCategories final : public base::has_weak_ptr {
public:
    SearchCategories(QWidget *widget,Window::SessionController *controller)
    : _widget(widget),_controller(controller),_api(&controller->session().mtp()),
      _channels(&controller->session(),Api::PeerSearch::Type::Channels),
      _apps(&controller->session(),Api::PeerSearch::Type::Bots),
      _posts(&controller->session()),_timer([=]{request();}) {
        _posts.stateUpdates() | rpl::on_next([=](const Dialogs::PostsSearchState &state) {
            if(_category!=3) return;
            _intro=state.intro;_loading=state.loading;_total=state.totalCount;
            _items.clear();for(const auto item:state.page) _items.push_back(item->fullId());
            _full=_intro.has_value() || (!_loading && int(_items.size())>=_total);
        },_life);
        _posts.pagesUpdates() | rpl::on_next([=](const Dialogs::PostsSearchState &state) {
            if(_category!=3) return;
            for(const auto item:state.page) if(!ranges::contains(_items,item->fullId())) _items.push_back(item->fullId());
            _total=state.totalCount;_loading=false;_full=int(_items.size())>=_total;
        },_life);
    }
    ~SearchCategories() {cancel();}
    void set(int category,QString query,quint64 epoch) {
        cancel();if(_category==3 && category!=3) _posts.setQuery(QString());_category=category;_query=std::move(query);_epoch=epoch;
        _mine.clear();_peers.clear();_items.clear();_downloads.clear();_intro.reset();_offset={};_rate=0;_total=0;_full=false;_loading=(category!=0);
        if(!category) {_loading=false;_full=true;return;}
        if(category==3) {_posts.setQuery(_query);return;}
        if(category==6) {_loading=false;_full=true;return;}
        if(_query.trimmed().isEmpty() && (category==1 || category==2)) {_loading=false;_full=true;return;}
        _timer.callOnce(_query.trimmed().isEmpty() ? 0 : 900);
    }
    void openDownload(quint64 peer,qint64 message) {
        const auto id=FullMsgId(DeserializePeerId(peer),MsgId(message));
        if(_category!=6 || !_downloads.contains(id)) return;
        const auto open=[&](HistoryItem *item) {
            if(!item || &item->history()->owner()!=&_controller->session().data() || item->fullId()!=id) return false;
            if(const auto media=item->media()) {
                if(const auto document=media->document()) _controller->openDocument(document,false,{.id=id});
                else if(const auto photo=media->photo()) _controller->openPhoto(photo,{.id=id});
            }
            return true;
        };
        auto &manager=Core::App().downloadManager();
        for(const auto entry:manager.loadingList()) if(open(entry->object.item)) return;
        for(const auto entry:manager.loadedList()) if(entry->object && open(entry->object->item)) return;
    }
    bool loading() const {return _loading;}
    bool full() const {return _full;}
    void more() {
        if(_loading || _full) return;
        if(_category==3) {_posts.requestMore();return;}
        request();
    }
    void activatePosts(int expected) {
        if(_category!=3 || !_intro || expected!=(_intro->needsPremium ? -1 : _intro->freeSearchesLeft ? 0 : int(_intro->starsPerPaidSearch))) return;
        if(_intro->needsPremium) {restore(_widget);Settings::ShowPremium(_controller,u"posts_search"_q);return;}
        if(!expected) {_posts.setAllowedStars(0);return;}
        const auto epoch=_epoch;
        restore(_widget);
        Settings::MaybeRequestBalanceIncrease(_controller->uiShow(),expected,Settings::SmallBalanceForSearch{},crl::guard(this,[=](Settings::SmallBalanceResult result) {
            if(_epoch!=epoch || _category!=3) return;
            if(result==Settings::SmallBalanceResult::Success || result==Settings::SmallBalanceResult::Already) {
                const auto spent=_posts.setAllowedStars(expected);
                if(spent>0) publish("PG:NOTICE:"+tr::lng_posts_paid_spent(tr::now,lt_count,spent,tr::rich).text.toUtf8().toHex());
            }
        }));
    }
    QByteArray rows(Fn<QByteArray(PeerData*)> avatar) {
        auto rows=QByteArray();
        const auto text=[](const QString &value){return value.toUtf8().toHex();};
        const auto header=[&](const QString &value){rows+="9\t0\t0\t"+text(value)+"\t\t\t\t\t\n";};
        const auto add=[&](PeerData *peer,HistoryItem *item,QString preview) {
            if(!peer) return;
            auto cache=Dialogs::DateTextCache();
            const auto date=item ? Dialogs::ResolveDateText(cache,item->date(),crl::now()).text : QString();
            rows+=QByteArray::number(item ? 2 : 1)+'\t'+QByteArray::number(SerializePeerId(peer->id))+'\t'+QByteArray::number(item ? item->id.bare : 0)+'\t'
                +text(peer->isSelf() ? tr::lng_saved_messages(tr::now) : peer->name())+'\t'+text(preview)+'\t'+avatar(peer)+'\t'+text(date)+"\t\t\n";
        };
        if(_query.trimmed().isEmpty() && (_category==1 || _category==2)) {
            _mine.clear();
            if(_category==1) {
                const auto append=[&](Dialogs::MainList *list) {
                    for(const auto row:*list->indexed()) if(const auto peer=row->key().peer()) if(const auto channel=peer->asBroadcast();channel && channel->amIn() && !ranges::contains(_mine,peer->id)) _mine.push_back(peer->id);
                };
                append(_controller->session().data().chatsList());append(_controller->session().data().folder(Data::Folder::kId)->chatsList());
            } else {
                for(const auto peer:_controller->session().topBotApps().list()) if(const auto user=peer->asUser();user && user->botInfo && user->botInfo->hasMainApp) _mine.push_back(peer->id);
            }
        }
        if(_category==6) {
            _downloads.clear();
            auto &manager=Core::App().downloadManager();
            const auto words=TextUtilities::PrepareSearchWords(_query);
            auto seen=base::flat_set<FullMsgId>();
            const auto downloaded=[&](HistoryItem *item,const QString &path) {
                if(!item || &item->history()->owner()!=&_controller->session().data() || !seen.emplace(item->fullId()).second) return;
                auto name=QFileInfo(path).fileName();
                if(const auto media=item->media()) if(const auto doc=media->document()) name+=u" "_q+doc->filename()+u" "_q+Ui::Text::FormatDownloadsName(doc).text;
                const auto index=TextUtilities::PrepareSearchWords(name);
                if(!ranges::all_of(words,[&](const QString &word){return ranges::any_of(index,[&](const QString &value){return value.startsWith(word);});})) return;
                _downloads.emplace(item->fullId());
                const auto peer=item->history()->peer;
                auto cache=Dialogs::DateTextCache();
                rows+="8\t"+QByteArray::number(SerializePeerId(peer->id))+'\t'+QByteArray::number(item->id.bare)+'\t'+text(QFileInfo(path).fileName())+'\t'+text(peer->name())+'\t'+avatar(peer)+'\t'+text(Dialogs::ResolveDateText(cache,item->date(),crl::now()).text)+"\t\t\n";
            };
            for(const auto entry:manager.loadingList()) downloaded(entry->object.item,entry->path);
            for(const auto entry:manager.loadedList()) if(entry->object) downloaded(entry->object->item,entry->path);
            return rows;
        }
        if(_intro) {
            const auto &intro=*_intro;
            const auto title=(intro.needsPremium || intro.freeSearchesLeft>0) ? tr::lng_posts_title(tr::now) : tr::lng_posts_limit_reached(tr::now);
            const auto subtitle=(intro.needsPremium || intro.freeSearchesLeft>0) ? tr::lng_posts_start(tr::now) : tr::lng_posts_limit_about(tr::now,lt_count,intro.freeSearchesPerDay);
            const auto footer=intro.needsPremium ? tr::lng_posts_need_subscribe(tr::now) : intro.freeSearchesLeft>0 ? tr::lng_posts_remaining(tr::now,lt_count,intro.freeSearchesLeft) : QString();
            rows+="6\t0\t0\t"+text(title)+'\t'+text(subtitle)+"\t\t\t\t"+text(footer)+'\n';
            const auto price=intro.needsPremium ? -1 : intro.freeSearchesLeft>0 ? 0 : int(intro.starsPerPaidSearch);
            const auto button=intro.needsPremium ? tr::lng_posts_subscribe(tr::now) : intro.freeSearchesLeft>0 ? tr::lng_posts_search_button(tr::now,lt_query,intro.query) : tr::lng_posts_limit_search_paid(tr::now,lt_cost,u"\ufffc"_q+Lang::FormatCountDecimal(price));
            auto image=QByteArray();auto dimensions=QString();
            if(price>0) {
                const auto &icon=st::starIconEmoji.icon;
                auto pixels=QImage(QSize(icon.width()*2,icon.height()*2),QImage::Format_ARGB32_Premultiplied);pixels.setDevicePixelRatio(2.);pixels.fill(Qt::transparent);
                {auto painter=QPainter(&pixels);icon.paint(painter,0,0,icon.width(),st::activeButtonFg->c);}
                auto buffer=QBuffer(&image);buffer.open(QIODevice::WriteOnly);pixels.save(&buffer,"PNG");
                dimensions=QString::number(icon.width())+u","_q+QString::number(icon.height());
            }
            if(!_query.trimmed().isEmpty() || intro.needsPremium) rows+="7\t0\t"+QByteArray::number(price)+'\t'+text(button)+"\t\t"+image.toHex()+'\t'+text(dimensions)+"\t\t\n";
            return rows;
        }
        if(!_mine.empty()) {header(_category==1 ? tr::lng_recent_channels(tr::now) : tr::lng_recent_apps(tr::now));for(const auto id:_mine) if(const auto peer=_controller->session().data().peerLoaded(id)) add(peer,nullptr,u"@"_q+peer->username());}
        if(!_peers.empty()) {header(tr::lng_search_global_results(tr::now));for(const auto id:_peers) if(const auto peer=_controller->session().data().peerLoaded(id)) add(peer,nullptr,u"@"_q+peer->username());}
        if(!_items.empty()) {header(tr::lng_search_found_results(tr::now,lt_count,std::max(_total,int(_items.size()))));for(const auto id:_items) if(const auto item=_controller->session().data().message(id)) add(item->history()->peer,item,item->notificationText().text);}
        return rows;
    }
private:
    void cancel() {
        _timer.cancel();
        if(_request) {if(_wrapped) _controller->session().api().request(base::take(_request)).cancel();else _api.request(base::take(_request)).cancel();}
    }
    void received(const Api::GlobalMediaResult &result) {
        _request=0;_loading=false;
        for(const auto &position:result.messageIds) if(!ranges::contains(_items,position.fullId)) _items.push_back(position.fullId);
        _full=!result.offsetPosition || result.offsetPosition==_offset || !result.offsetRate;
        _offset=result.offsetPosition;_rate=result.offsetRate;_total=std::max(result.fullCount,int(_items.size()));
    }
    void request() {
        if(!_category || _category==3 || _category==6 || _request || _full || ((_category==1 || _category==2) && _query.trimmed().isEmpty())) return;
        _loading=true;const auto epoch=_epoch;
        if((_category==1 || _category==2) && !_offset && _mine.empty() && _peers.empty()) {
            auto &search=(_category==1) ? _channels : _apps;
            search.request(_query,crl::guard(this,[=](Api::PeerSearchResult result) {
                if(epoch!=_epoch) return;
                const auto accept=[&](PeerData *peer,bool mine) {
                    if(_category==1) {const auto channel=peer->asBroadcast();return channel && channel->amIn()==mine;}
                    const auto user=peer->asUser();return user && user->botInfo && user->botInfo->hasMainApp;
                };
                for(const auto peer:result.my) if(accept(peer,true)) _mine.push_back(peer->id);
                for(const auto peer:result.peers) if(accept(peer,false) && !ranges::contains(_mine,peer->id)) _peers.push_back(peer->id);
                if(_category==2) {_loading=false;_full=true;} else requestMessages();
            }));
            return;
        }
        requestMessages();
    }
    void requestMessages() {
        const auto epoch=_epoch;
        const auto done=crl::guard(this,[=](const Api::GlobalMediaResult &result){if(epoch==_epoch) received(result);});
        if(_category==1) {
            _wrapped=false;
            _request=_api.request(MTPmessages_SearchGlobal(MTP_flags(MTPmessages_SearchGlobal::Flag::f_broadcasts_only),MTP_int(0),MTPInputChannel(),MTP_string(_query),MTP_inputMessagesFilterEmpty(),MTP_int(0),MTP_int(0),MTP_int(_rate),(_offset ? _controller->session().data().peer(_offset.fullId.peer)->input() : MTP_inputPeerEmpty()),MTP_int(_offset.fullId.msg),MTP_int(50)))
                .done([=](const MTPmessages_Messages &result){done(Api::ParseGlobalMediaResult(&_controller->session(),result,false));})
                .fail(crl::guard(this,[=](const MTP::Error &){if(epoch==_epoch){_request=0;_loading=false;_full=true;}})).send();
            return;
        }
        using Type=Storage::SharedMediaType;
        const auto type=_category==4 ? Type::Photo : _category==5 ? Type::Video : _category==7 ? Type::Link : _category==8 ? Type::File : _category==9 ? Type::MusicFile : Type::RoundVoiceFile;
        _wrapped=true;_request=_controller->session().api().requestGlobalMedia(type,_query,_rate,_offset,false,done);
    }
    QWidget *_widget=nullptr;
    Window::SessionController *_controller=nullptr;
    MTP::Sender _api;
    Api::PeerSearch _channels;
    Api::PeerSearch _apps;
    Dialogs::PostsSearch _posts;
    base::Timer _timer;
    rpl::lifetime _life;
    int _category=0;
    quint64 _epoch=0;
    QString _query;
    bool _loading=false;
    bool _full=true;
    bool _wrapped=false;
    mtpRequestId _request=0;
    Data::MessagePosition _offset;
    int _rate=0;
    int _total=0;
    std::vector<PeerId> _mine,_peers;
    std::vector<FullMsgId> _items;
    base::flat_set<FullMsgId> _downloads;
    std::optional<Dialogs::PostsSearchIntroState> _intro;
};
}
