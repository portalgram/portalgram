#pragma once
#include "data/data_saved_music.h"
#include "data/data_document_media.h"
#include "data/data_media_types.h"
#include "data/data_file_origin.h"
#include "history/history_item.h"
#include "media/player/media_player_instance.h"
#include "media/audio/media_audio.h"
#include "media/media_common.h"
#include "data/data_file_click_handler.h"
#include "overview/overview_layout.h"
#include "ui/image/image.h"
#include "ui/text/format_song_document_name.h"
#include <QtCore/QBuffer>
#include "styles/style_overview.h"

namespace PortalBridge {
class ProfileMusic {
public:
    explicit ProfileMusic(Window::SessionController *controller) : _controller(controller) {}
    HistoryItem *lookup(quint64 peer,quint64 generation,DocumentId id) const {
        if(!_user || SerializePeerId(_user->id)!=peer || _generation!=generation) return nullptr;
        for(const auto item:_user->owner().savedMusic().list(_user->id)) {
            if(const auto media=item->media()) if(const auto document=media->document();document && document->id==id && document->isAudioFile()) return item;
        }
        return nullptr;
    }
    void close() {++_generation;_user=nullptr;_previous.clear();_views.clear();_covers.clear();}
    void open(UserData *user) {
        close();_user=user;
        _user->owner().savedMusic().loadMore(_user->id);
        flush();
    }
    bool handle(const QByteArray &line) {
        if(!line.startsWith("peer_music:")) return false;
        if(!_user) return true;
        const auto parts=line.mid(11).split('|');
        if(parts.size()<3 || parts[0]!=QByteArray::number(SerializePeerId(_user->id)) || parts[1]!=QByteArray::number(_generation)) return true;
        if(parts[2]=="close") {close();return true;}
        if(parts[2]=="more") {_user->owner().savedMusic().loadMore(_user->id);return true;}
        if(parts.size()!=4) return true;
        auto valid=false;const auto id=parts[3].toULongLong(&valid);if(!valid) return true;
        const auto &list=_user->owner().savedMusic().list(_user->id);
        auto item=(HistoryItem*)nullptr;
        for(const auto entry:list) if(const auto media=entry->media()) if(const auto document=media->document();document && document->id==id) {item=entry;break;}
        if(!item) return true;
        const auto document=item->media()->document();
        if(!document || !document->isAudioFile()) return true;
        if(parts[2]=="cover" && document->isSongWithCover()) {
            if(_covers.size()<32 && !_covers.contains(id)) {
                auto media=document->createMediaView();media->thumbnailWanted(Data::FileOrigin(item->fullId()));
                _views[id]=std::move(media);_covers.emplace(id,crl::now());
            }
        } else if(parts[2]=="toggle") {
            auto media=document->createMediaView();
            if(document->loading() && !media->canBePlayed()) document->cancel();
            else _controller->openDocument(document,false,{.id=item->fullId()});
        } else if(parts[2]=="download" && !item->forbidsForward()) {
            DocumentSaveClickHandler::Save(Data::FileOrigin(item->fullId()),document);
        } else if(parts[2]=="cancel") document->cancel();
        return true;
    }
    void flush() {
        if(!_user) return;
        auto &saved=_user->owner().savedMusic();
        auto rows=QByteArray();
        const auto state=Media::Player::instance()->getState(AudioMsgId::Type::Song);
        auto active=base::flat_set<DocumentId>();
        for(const auto item:saved.list(_user->id)) {
            const auto media=item->media();const auto document=media ? media->document() : nullptr;
            if(!document || !document->isAudioFile()) continue;
            active.emplace(document->id);
            auto &view=_views[document->id];if(!view) view=document->createMediaView();
            const auto loaded=view->loaded();
            const auto canPlay=loaded || view->canBePlayed();
            const auto playing=state.id==AudioMsgId(document,item->fullId(),state.id.externalPlayId()) && !Media::Player::IsStoppedOrStopping(state.state);
            const auto pause=playing && (Media::Player::ShowPauseIcon(state.state) || Media::Player::instance()->isSeeking(AudioMsgId::Type::Song));
            const auto corner=item->allowsMediaDownloadControls() && document->canBeStreamed() && !document->inappPlaybackFailed();
            const auto icon=document->loading() && !corner ? 3 : pause ? 1 : canPlay ? 0 : 2;
            auto statusSize=document->status==FileDownloadFailed ? Ui::FileStatusSizeFailed
                : document->loading() ? document->loadOffset()
                : loaded ? Ui::FileStatusSizeLoaded : Ui::FileStatusSizeReady;
            auto duration=TimeId(0);
            if(playing && state.frequency>0) {statusSize=-1-(state.position/state.frequency);duration=state.length/state.frequency;}
            auto status=Overview::Layout::StatusText();status.update(statusSize,document->size,document->duration()/1000,duration);
            const auto name=Ui::Text::FormatSongNameFor(document).textWithEntities();
            const auto prefix=name.entities.empty() ? 0 : int(name.entities.front().length());
            rows+=QByteArray::number(document->id)+'\t'+name.text.mid(0,prefix).toUtf8().toHex()
                +'\t'+name.text.mid(prefix).toUtf8().toHex()+'\t'+status.text().toUtf8().toHex()
                +'\t'+QByteArray::number(icon)+'\t'+QByteArray::number(document->isSongWithCover() ? 1 : 0)
                +'\t'+QByteArray::number(loaded || document->loadedInMediaCache() ? 1 : 0)+'\t'+QByteArray::number(int(view->progress()*1000))
                +'\t'+QByteArray::number(document->loading() ? 1 : 0)+'\t'+QByteArray::number(corner ? 1 : 0)+'\n';
        }
        for(auto i=_views.begin();i!=_views.end();) if(!active.contains(i->first)) i=_views.erase(i);else ++i;
        const auto title=(_user->isSelf() ? tr::lng_media_saved_music_your : tr::lng_media_saved_music_title)(tr::now);
        const auto empty=(saved.countKnown(_user->id) ? tr::lng_media_song_empty : tr::lng_contacts_loading)(tr::now);
        const auto rgb=[](QColor color){return QByteArray::number(color.rgb() & 0xFFFFFF,16);};
        const auto overlay=st::songCoverOverlayFg->c;
        const auto colors=rgb(st::windowBg->c)+','+rgb(st::historyFileNameInFg->c)+','+rgb(st::mediaInFg->c)
            +','+rgb(st::overviewFileLayout.songIconBg->c)+','+rgb(st::historyFileInIconFg->c)
            +','+QByteArray::number((quint64(overlay.rgb() & 0xFFFFFF)<<8)|overlay.alpha(),16);
        const auto snapshot=QByteArray::number(SerializePeerId(_user->id))+'|'+QByteArray::number(_generation)
            +'|'+QByteArray::number(saved.countKnown(_user->id) ? 1 : 0)+'|'+QByteArray::number(saved.fullyLoaded(_user->id) ? 1 : 0)
            +'|'+QByteArray::number(saved.count(_user->id))+'|'+title.toUtf8().toHex()+'|'+empty.toUtf8().toHex()+'|'+colors+'|'+rows.toHex();
        if(snapshot!=_previous){_previous=snapshot;publish("PG:PROFILE_MUSIC:"+snapshot);}
        for(auto i=_covers.begin();i!=_covers.end();) {
            const auto view=_views.find(i->first);
            const auto thumbnail=view!=_views.end() ? view->second->thumbnail() : nullptr;
            if(!thumbnail && crl::now()-i->second<30000) {++i;continue;}
            auto bytes=QByteArray();
            if(thumbnail) {
                auto image=thumbnail->original();
                if(image.width()>256 || image.height()>256) image=image.scaled(256,256,Qt::KeepAspectRatio,Qt::SmoothTransformation);
                auto buffer=QBuffer(&bytes);buffer.open(QIODevice::WriteOnly);image.save(&buffer,"PNG");
            }
            if(bytes.size()<=1024*1024) publish("PG:PROFILE_MUSIC_COVER:"+QByteArray::number(SerializePeerId(_user->id))+'|'+QByteArray::number(_generation)+'|'+QByteArray::number(i->first)+'|'+bytes.toHex());
            i=_covers.erase(i);
        }
    }
private:
    Window::SessionController *_controller;
    UserData *_user=nullptr;
    quint64 _generation=0;
    QByteArray _previous;
    std::map<DocumentId,std::shared_ptr<Data::DocumentMedia>> _views;
    std::map<DocumentId,crl::time> _covers;
};
}
