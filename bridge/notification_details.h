#pragma once
#include "base/weak_ptr.h"
#include "base/unixtime.h"
#include "data/data_peer.h"
#include "data/data_document.h"
#include "data/data_folder.h"
#include "data/notify/data_peer_notify_volume.h"
#include "dialogs/dialogs_main_list.h"
#include "dialogs/dialogs_indexed_list.h"
#include "dialogs/dialogs_row.h"
#include "history/history.h"
#include "api/api_ringtones.h"
#include "boxes/ringtones_box.h"
#include "main/main_session_settings.h"
#include "ui/text/format_values.h"
#include "core/file_utilities.h"
#include "core/mime_type.h"
#include "styles/style_menu_icons.h"
#include <QtCore/QFileInfo>
#include <QtCore/QFile>

namespace PortalBridge {
inline QByteArray menuIconImage(const style::icon *icon);
class NotificationDetails : public base::has_weak_ptr {
public:
    NotificationDetails(QWidget *widget, Window::SessionController *controller) : _widget(widget), _controller(controller), _api(&_controller->session().mtp()) {
        auto &tones = session().api().ringtones();
        tones.uploadDones() | rpl::on_next([=](DocumentId id) {
            if (_dialog == Dialog::Tone) {_chosen = Data::NotifySound{.id=id}; _dialogPrevious.clear();}
        }, _lifetime);
        tones.uploadFails() | rpl::on_next([=](const QString &error) {
            if (_dialog != Dialog::Tone) return;
            const auto text = error == u"RINGTONE_DURATION_TOO_LONG"_q
                ? tr::lng_ringtones_error_max_duration(tr::now,lt_duration,Ui::FormatMuteFor(session().api().ringtones().maxDuration()))
                : error == u"RINGTONE_SIZE_TOO_BIG"_q
                ? tr::lng_ringtones_error_max_size(tr::now,lt_size,Ui::FormatSizeText(session().api().ringtones().maxSize()))
                : error == u"RINGTONE_MIME_INVALID"_q
                ? tr::lng_edit_media_invalid_file(tr::now) : error;
            publish("PG:NOTICE:"+text.toUtf8().toHex());
        }, _lifetime);
    }
    void close() {if(_searchRequest)_api.request(base::take(_searchRequest)).cancel();++_queryEpoch;_type.reset(); _dialog=Dialog::None; _candidates=false;_menuActions.clear(); ++_dialogEpoch;}
    bool active() const {return _type.has_value();}
    bool handle(const QByteArray &line) {
        if (line.startsWith("notification:open:")) {
            const auto scope=line.mid(18); const auto index=scope=="private"?0:scope=="groups"?1:scope=="channels"?2:-1;
            if(index<0)return true;
            _type=static_cast<Data::DefaultNotify>(index);_scope=scope;_previous.clear();_dialog=Dialog::None;_parentDialog=Dialog::None;_candidates=false;_menuActions.clear();++_dialogEpoch;
            session().data().notifySettings().loadExceptions();
            session().api().requestNotifySettings(Data::DefaultNotifyToMTP(*_type));
            session().api().ringtones().requestList(); return true;
        }
        if (!line.startsWith("notification:")) return false;
        if (!active()) return true;
        if(line.startsWith("notification:query:")){
            const auto parts=line.mid(19).split('|');if(parts.size()!=2||_dialog!=Dialog::Candidates)return true;
            auto valid=false;const auto epoch=parts[0].toULongLong(&valid);if(!valid||epoch!=_dialogEpoch||parts[1].size()>2048)return true;
            _query=QString::fromUtf8(QByteArray::fromHex(parts[1])).trimmed();_globalPeers.clear();_candidatesPrevious.clear();
            if(_searchRequest)_api.request(base::take(_searchRequest)).cancel();const auto queryEpoch=++_queryEpoch;
            if(!_query.isEmpty())_searchRequest=_api.request(MTPcontacts_Search(MTP_flags(0),MTP_string(_query),MTP_int(50))).done([=](const MTPcontacts_Found &result){if(queryEpoch!=_queryEpoch||!active()||_dialog!=Dialog::Candidates||epoch!=_dialogEpoch)return;_searchRequest=0;const auto &found=result.data();session().data().processUsers(found.vusers());session().data().processChats(found.vchats());const auto append=[&](const auto &list){for(const auto &value:list.v)if(const auto peer=session().data().peerLoaded(peerFromMTP(value)))_globalPeers.push_back(peer);};append(found.vmy_results());append(found.vresults());_candidatesPrevious.clear();}).fail([=](const MTP::Error &){if(queryEpoch==_queryEpoch)_searchRequest=0;}).send();
            return true;
        }
        if(line.startsWith("notification:tone_menu:")){
            const auto parts=line.mid(23).split('|');if(parts.size()!=3||_dialog!=Dialog::Tone)return true;auto ok=false;const auto generation=parts[0].toULongLong(&ok);if(!ok)return true;const auto epoch=parts[1].toULongLong(&ok);if(!ok||epoch!=_dialogEpoch||!parts[2].startsWith("doc:"))return true;const auto id=parts[2].mid(4).toULongLong(&ok);if(!ok||std::find(_toneIds.begin(),_toneIds.end(),id)==_toneIds.end())return true;_menuEpoch=generation;_menuDialogEpoch=_dialogEpoch;_menuActions.clear();_menuActions.push_back([=]{session().api().ringtones().remove(id);});const auto rows=QByteArray("0\t")+tr::lng_box_delete(tr::now).toUtf8().toHex()+'\t'+menuIconImage(&st::menuIconDelete).toHex()+"\t0\t1\t0\t0\n";publish("PG:CONTEXT:"+QByteArray::number(generation)+'|'+rows.toHex());return true;
        }
        if(line.startsWith("notification:duration_menu:")){
            const auto parts=line.mid(27).split('|');if(parts.size()!=2||_dialog!=Dialog::Mute)return true;auto ok=false;const auto generation=parts[0].toULongLong(&ok);if(!ok)return true;const auto epoch=parts[1].toULongLong(&ok);if(!ok||epoch!=_dialogEpoch)return true;_menuEpoch=generation;_menuDialogEpoch=_dialogEpoch;_menuActions.clear();_menuActions.push_back([=]{_parentDialog=Dialog::Mute;_dialog=Dialog::CustomMute;_customSeconds=8*3600;++_dialogEpoch;_dialogPrevious.clear();});const auto rows=QByteArray("0\t")+tr::lng_manage_messages_ttl_after_custom(tr::now).toUtf8().toHex()+'\t'+menuIconImage(&st::menuIconCustomize).toHex()+"\t0\t1\t0\t0\n";publish("PG:CONTEXT:"+QByteArray::number(generation)+'|'+rows.toHex());return true;
        }
        if (line.startsWith("notification:menu:")) {
            const auto parts=line.mid(18).split('|');if(parts.size()!=3||parts[1]!=_scope)return true;
            auto valid=false;const auto generation=parts[0].toULongLong(&valid);if(!valid)return true;
            const auto peerId=parts[2].toULongLong(&valid);if(!valid)return true;
            auto peer=peerId?findPeer(peerId):nullptr;if(peerId&&!peer)return true;
            buildMenu(generation,peer);return true;
        }
        if (line.startsWith("notification:menu_action:")) {
            const auto parts=line.mid(25).split('|');if(parts.size()!=2)return true;
            auto ok=false;const auto epoch=parts[0].toULongLong(&ok);if(!ok||epoch!=_menuEpoch||_menuDialogEpoch!=_dialogEpoch)return true;
            const auto index=parts[1].toInt(&ok);if(!ok||index<0||index>=_menuActions.size())return true;
            auto action=_menuActions[index];_menuActions.clear();action();return true;
        }
        if(line.startsWith("notification:dialog:")) {
            const auto parts=line.mid(20).split('|');if(parts.size()<2)return true;
            auto ok=false;const auto epoch=parts[0].toULongLong(&ok);if(!ok||epoch!=_dialogEpoch||_dialog==Dialog::None)return true;
            const auto action=parts[1];
            if(action=="cancel"){_menuActions.clear();if(_dialog==Dialog::CustomMute&&_parentDialog==Dialog::Mute){_dialog=Dialog::Mute;_parentDialog=Dialog::None;++_dialogEpoch;_dialogPrevious.clear();return true;}if(_candidates&&_dialog!=Dialog::Candidates){_dialog=Dialog::Candidates;++_dialogEpoch;_candidatesPrevious.clear();}else{_dialog=Dialog::None;_candidates=false;}return true;}
            if(action=="upload"&&_dialog==Dialog::Tone){upload();return true;}
            if(parts.size()!=3)return true;
            const auto value=parts[2].toULongLong(&ok);
            if(_dialog==Dialog::CustomMute){if(!ok||value>31*86400+23*3600+59*60)return true;if(action=="preview")_customSeconds=value;else if(action=="save"){updateMute(_dialogPeer,value);_dialog=Dialog::None;}return true;}
            if(_dialog==Dialog::Tone) {
                if(action=="volume") {if(ok&&value>=1&&value<=100){_draftVolume=value;if(!_chosen.none)Core::App().notifications().playSound(&session(),_chosen.id,.01*value);}return true;}
                const auto token=parts[2];auto sound=Data::NotifySound();
                if(token=="none")sound.none=true;
                else if(token!="default") {if(!token.startsWith("doc:"))return true;const auto id=token.mid(4).toULongLong(&ok);if(!ok||std::find(_toneIds.begin(),_toneIds.end(),id)==_toneIds.end())return true;sound.id=id;}
                if(action=="preview") { _chosen=sound;if(!sound.none){if(sound.id)session().data().notifySettings().cacheSound(sound.id);Core::App().notifications().playSound(&session(),sound.id,.01*volume().volume());} }
                else if(action=="save") {updateSound(_dialogPeer,sound);if(_draftVolume)volume().saveVolume(_draftVolume);_dialog=Dialog::None;}
                else if(action=="remove"&&sound.id)session().api().ringtones().remove(sound.id);
            } else if(_dialog==Dialog::Mute&&action=="save"&&ok&&value<_periods.size()) {updateMute(_dialogPeer,_periods[value]);session().settings().addMutePeriod(_periods[value]);session().saveSettings();_dialog=Dialog::None;}
            return true;
        }
        if(!line.startsWith("notification:action:"))return true;
        const auto parts=line.mid(20).split('|');if(parts.size()<2||parts[0]!=_scope)return true;
        const auto id=parts[1];auto &notify=session().data().notifySettings();
        if(id=="tone")openTone(nullptr);
        else if(id=="add") {_candidates=true;_dialog=Dialog::Candidates;++_dialogEpoch;_candidatesPrevious.clear();_query.clear();_globalPeers.clear();_previous.clear();session().api().requestContacts();session().api().requestDialogs();}
        else if(id=="candidates_close"){_candidates=false;_previous.clear();}
        else if(id=="clear")notify.clearExceptions(*_type);
        else if(id=="enabled"&&parts.size()==3){if(parts[2]=="1")notify.defaultUpdate(*_type,Data::MuteValue{.unmute=true});else if(parts[2]=="0")notify.defaultUpdate(*_type,Data::MuteValue{.forever=true});}
        else if(id=="sound"&&parts.size()==3){if(parts[2]=="1"||parts[2]=="0")notify.defaultUpdate(*_type,{}, {},Data::NotifySound{.none=parts[2]=="0"});}
        else if(id=="volume"&&parts.size()==3){auto ok=false;const auto value=parts[2].toInt(&ok);if(ok&&value>=1&&value<=100){Data::DefaultRingtonesVolumeController(&session(),*_type).saveVolume(value);Core::App().notifications().playSound(&session(),notify.defaultSettings(*_type).sound().value_or(Data::NotifySound()).id,.01*value);}}
        else if(id=="reset"&&parts.size()==3){auto ok=false;const auto value=parts[2].toULongLong(&ok);if(const auto peer=ok?findPeer(value):nullptr;peer&&notify.exceptions(*_type).contains(peer))notify.resetToDefault(peer);}
        return true;
    }
    void flush(Fn<QByteArray(PeerData*,int)> avatar) {
        if(!active())return;
        QByteArray data;
        const auto row=[&](QByteArray id,const char *kind,QString title,const char *icon,int value,QString details=QString(),QByteArray picture=QByteArray()) {
            data+=id+'\t'+kind+'\t'+title.toUtf8().toHex()+'\t'+icon+'\t'+QByteArray::number(value)+'\t'+details.toUtf8().toHex()+"\t1";
            if(!picture.isEmpty())data+='\t'+picture;data+='\n';
        };
        const auto type=*_type;auto &notify=session().data().notifySettings();
        const auto phrase=type==Data::DefaultNotify::User?tr::lng_notification_private_chats:type==Data::DefaultNotify::Group?tr::lng_notification_groups:tr::lng_notification_channels;
        const auto title=type==Data::DefaultNotify::User?tr::lng_notification_title_private_chats:type==Data::DefaultNotify::Group?tr::lng_notification_title_groups:tr::lng_notification_title_channels;
        row("title","meta",phrase(tr::now),"",0);
        row("types","heading",title(tr::now),"",0);
        row("enabled","toggle",tr::lng_notification_enable(tr::now),"info_notifications",!notify.isMuted(type));
        const auto sound=notify.defaultSettings(type).sound().value_or(Data::NotifySound());
        row("sound_group","group",QString(),"",!notify.isMuted(type));
        row("sound","toggle",tr::lng_notification_sound(tr::now),"unmute",!sound.none);
        row("tone_group","group",QString(),"",!sound.none);
        row("tone","action",tr::lng_notification_tone(tr::now),"notify_sound",0,!sound.id?tr::lng_ringtones_box_default(tr::now):ExtractRingtoneName(session().data().document(sound.id)));
        if(Core::App().notifications().volumeSupported())row("volume","slider",(type==Data::DefaultNotify::User?tr::lng_notification_volume_private_chats:type==Data::DefaultNotify::Group?tr::lng_notification_volume_groups:tr::lng_notification_volume_channel)(tr::now),"",Data::DefaultRingtonesVolumeController(&session(),type).volume());
        row("tone_end","end",QString(),"",0);row("sound_end","end",QString(),"",0);
        row("exceptions","heading",tr::lng_notification_exceptions_title(tr::now),"",0);
        row("add","action",tr::lng_notification_exceptions_add(tr::now),"invite",0);
        row("remove_label","meta",tr::lng_notification_exceptions_remove(tr::now),"",0);
        row("clear_confirm","meta",tr::lng_notification_exceptions_clear_sure(tr::now),"",0,tr::lng_notification_exceptions_clear_button(tr::now));
        row("cancel_label","meta",tr::lng_cancel(tr::now),"",0);
        auto peers=std::vector<not_null<PeerData*>>(notify.exceptions(type).begin(),notify.exceptions(type).end());
        std::sort(peers.begin(),peers.end(),[&](auto a,auto b){return session().data().history(a)->chatListNameSortKey()<session().data().history(b)->chatListNameSortKey();});
        for(const auto peer:peers)row("exception:"+QByteArray::number(SerializePeerId(peer->id)),"peer",peer->name(),"profile",notify.isMuted(peer),(notify.isMuted(peer)?tr::lng_notification_exceptions_muted:tr::lng_notification_exceptions_unmuted)(tr::now),avatar(peer,40));
        if(peers.size()>1)row("clear","action",tr::lng_notification_exceptions_clear(tr::now),"profile_delete",0);
        if(data!=_previous){_previous=data;publish("PG:PREFERENCES:"+_scope+'|'+data.toHex());}
        if(_dialog==Dialog::Tone||_dialog==Dialog::Mute||_dialog==Dialog::CustomMute)flushDialog();
        if(_dialog==Dialog::Candidates)flushCandidates(avatar);
    }
private:
    Main::Session &session() const {return _controller->session();}
    PeerData *findPeer(uint64 id) const {
        const auto peer=session().data().peerLoaded(DeserializePeerId(id));
        return peer&&Data::DefaultNotifyType(peer)==*_type&&!peer->isSelf()&&!peer->isRepliesChat()&&!peer->isVerifyCodes()?peer:nullptr;
    }
    Data::VolumeController volume() const {return _dialogPeer?Data::ThreadRingtonesVolumeController(session().data().history(_dialogPeer)):Data::DefaultRingtonesVolumeController(&session(),*_type);}
    void updateSound(PeerData *peer,Data::NotifySound sound){if(peer)session().data().notifySettings().update(peer,{}, {},sound);else session().data().notifySettings().defaultUpdate(*_type,{}, {},sound);finishCandidate(peer);}
    void updateMute(PeerData *peer,int seconds){const auto mute=seconds==0?Data::MuteValue{.unmute=true}:seconds<0?Data::MuteValue{.forever=true}:Data::MuteValue{.period=seconds};if(peer)session().data().notifySettings().update(peer,mute);else session().data().notifySettings().defaultUpdate(*_type,mute);finishCandidate(peer);}
    void finishCandidate(PeerData *peer){if(_candidates&&peer){_candidates=false;_dialog=Dialog::None;const auto model=QByteArray("epoch\tmeta\t")+QString::number(_dialogEpoch).toUtf8().toHex()+"\t\t0\t636c6f736564\t1\n";publish("PG:PREFERENCES:notification_dialog|"+model.toHex());}}
    void openTone(PeerData *peer){_menuActions.clear();_dialog=Dialog::Tone;_dialogPeer=peer;_chosen=peer?session().data().notifySettings().sound(peer):session().data().notifySettings().defaultSettings(*_type).sound().value_or(Data::NotifySound());_draftVolume=0;++_dialogEpoch;_dialogPrevious.clear();session().api().ringtones().requestList();}
    void openMute(PeerData *peer){_menuActions.clear();_dialog=Dialog::Mute;_dialogPeer=peer;++_dialogEpoch;_dialogPrevious.clear();}
    void buildMenu(uint64 epoch,PeerData *peer){
        _menuEpoch=epoch;_menuDialogEpoch=_dialogEpoch;_menuActions.clear();QByteArray rows;
        const auto add=[&](QString text,const style::icon *icon,Fn<void()> action){const auto index=_menuActions.size();_menuActions.push_back(std::move(action));rows+=QByteArray::number(index)+'\t'+text.toUtf8().toHex()+'\t'+menuIconImage(icon).toHex()+"\t0\t1\t0\t0\n";};
        const auto sound=peer?session().data().notifySettings().sound(peer):session().data().notifySettings().defaultSettings(*_type).sound().value_or(Data::NotifySound());
        if(peer&&!_candidates){add((peer->isUser()?tr::lng_context_view_profile:peer->isBroadcast()?tr::lng_context_view_channel:tr::lng_context_view_group)(tr::now),peer->isUser()?&st::menuIconProfile:&st::menuIconInfo,[=]{publish("PG:PREFERENCES:notification_profile|"+QByteArray::number(SerializePeerId(peer->id)));});}
        add(tr::lng_mute_menu_sound_select(tr::now),&st::menuIconSoundSelect,[=]{openTone(peer);});
        add((sound.none?tr::lng_mute_menu_sound_on:tr::lng_mute_menu_sound_off)(tr::now),sound.none?&st::menuIconSoundOn:&st::menuIconSoundOff,[=]{auto changed=sound;changed.none=!changed.none;updateSound(peer,changed);});
        for(const auto seconds:session().settings().mutePeriods())add(tr::lng_mute_menu_duration_any(tr::now,lt_duration,Ui::FormatMuteFor(seconds)),&st::menuIconMuteForAny,[=]{updateMute(peer,seconds);});
        add(tr::lng_mute_menu_duration(tr::now),&st::menuIconMuteFor,[=]{openMute(peer);});
        const auto muted=peer?session().data().notifySettings().isMuted(peer):session().data().notifySettings().isMuted(*_type);
        add((muted?tr::lng_mute_menu_duration_unmute:tr::lng_mute_menu_duration_forever)(tr::now),muted?&st::menuIconUnmute:&st::menuIconMute,[=]{updateMute(peer,muted?0:-1);});
        publish("PG:CONTEXT:"+QByteArray::number(epoch)+'|'+rows.toHex());
    }
    void flushDialog(){
        QByteArray rows;
        const auto row=[&](QByteArray id,const char *kind,QString title,int value,QString details=QString()){rows+=id+'\t'+kind+'\t'+title.toUtf8().toHex()+"\t\t"+QByteArray::number(value)+'\t'+details.toUtf8().toHex()+"\t1\n";};
        row("epoch","meta",QString::number(_dialogEpoch),0,_dialog==Dialog::Tone?u"tone"_q:_dialog==Dialog::CustomMute?u"custom_mute"_q:u"mute"_q);
        row("title","meta",(_dialog==Dialog::Tone?tr::lng_ringtones_box_title:tr::lng_mute_box_title)(tr::now),0);
        row("scope","meta",QString::fromUtf8(_scope),0);
        row("accept","meta",(_dialog==Dialog::Tone?tr::lng_settings_save:_dialog==Dialog::CustomMute&&!_customSeconds?tr::lng_mute_menu_unmute:tr::lng_mute_menu_mute)(tr::now),0);
        row("cancel","meta",tr::lng_cancel(tr::now),0);
        if(_dialog==Dialog::Tone){
            row("cloud","heading",tr::lng_ringtones_box_cloud_subtitle(tr::now),0);
            _toneIds.clear();
            const auto &list=session().api().ringtones().list();_toneIds.insert(_toneIds.end(),list.begin(),list.end());
            row("default","radio",tr::lng_ringtones_box_default(tr::now),!_chosen.none&&(!_chosen.id||std::find(_toneIds.begin(),_toneIds.end(),_chosen.id)==_toneIds.end()));
            row("none","radio",tr::lng_ringtones_box_no_sound(tr::now),_chosen.none);
            for(auto i=0;i<_toneIds.size();++i){const auto id=_toneIds[i];session().data().notifySettings().cacheSound(id);row("doc:"+QByteArray::number(id),"radio",ExtractRingtoneName(session().data().document(id)),_chosen.id==id);}
            row("upload","action",tr::lng_ringtones_box_upload_button(tr::now),0);
            if(!_chosen.none&&Core::App().notifications().volumeSupported())row("volume","slider",tr::lng_ringtones_box_volume(tr::now),_draftVolume?_draftVolume:volume().volume());
            row("about","meta",tr::lng_ringtones_box_about(tr::now),0);
        }else if(_dialog==Dialog::CustomMute){
            const auto days=_customSeconds/86400,hours=(_customSeconds%86400)/3600,minutes=(_customSeconds%3600)/60;
            row("days","number",tr::lng_days(tr::now,lt_count,days),days);row("hours","number",tr::lng_hours(tr::now,lt_count,hours),hours);row("minutes","number",tr::lng_minutes(tr::now,lt_count,minutes),minutes);
        }else{
            _periods={15*60,30*60,3600,2*3600,3*3600,4*3600,8*3600,12*3600,86400,2*86400,3*86400,7*86400,14*86400,31*86400,62*86400,93*86400};
            for(auto i=0;i<_periods.size();++i)row(QByteArray::number(i),"radio",Ui::FormatMuteFor(_periods[i]),i==0);
        }
        if(rows!=_dialogPrevious){_dialogPrevious=rows;publish("PG:PREFERENCES:notification_dialog|"+rows.toHex());}
    }
    void flushCandidates(Fn<QByteArray(PeerData*,int)> avatar){
        QByteArray rows="epoch\tmeta\t"+QString::number(_dialogEpoch).toUtf8().toHex()+"\t\t0\t63616e64696461746573\t1\ntitle\tmeta\t"+tr::lng_notification_exceptions_add(tr::now).toUtf8().toHex()+"\t\t0\t\t1\ncancel\tmeta\t"+tr::lng_cancel(tr::now).toUtf8().toHex()+"\t\t0\t\t1\n";
        rows+="scope\tmeta\t"+_scope.toHex()+"\t\t0\t\t1\nsearch_placeholder\tmeta\t"+tr::lng_dlg_filter(tr::now).toUtf8().toHex()+"\t\t0\t\t1\n";
        _candidatePeers.clear();
        const auto appendPeer=[&](PeerData *candidate){if(const auto peer=findPeer(SerializePeerId(candidate->id));peer&&(_query.isEmpty()||peer->name().contains(_query,Qt::CaseInsensitive)||peer->username().contains(_query.startsWith('@')?_query.mid(1):_query,Qt::CaseInsensitive))&&_candidatePeers.emplace(peer).second&&_candidatePeers.size()<=500)rows+=QByteArray::number(SerializePeerId(peer->id))+"\tpeer\t"+peer->name().toUtf8().toHex()+"\tprofile\t0\t\t1\t"+avatar(peer,40)+'\n';};
        const auto append=[&](auto list){for(const auto &row:list->all())if(const auto history=row->history())appendPeer(history->peer);};
        append(session().data().chatsList()->indexed());if(const auto folder=session().data().folderLoaded(Data::Folder::kId))append(folder->chatsList()->indexed());append(session().data().contactsNoChatsList());
        for(const auto peer:_globalPeers)appendPeer(peer);
        if(rows!=_candidatesPrevious){_candidatesPrevious=rows;publish("PG:PREFERENCES:notification_dialog|"+rows.toHex());}
    }
    void upload(){
        const auto epoch=_dialogEpoch;
        FileDialog::GetOpenPath(_widget,tr::lng_ringtones_box_upload_choose(tr::now),"Audio files (*.mp3)",crl::guard(this,[=](const FileDialog::OpenResult &result){
            if(_dialog!=Dialog::Tone||epoch!=_dialogEpoch)return;
            auto content=result.remoteContent;auto name=u"audio"_q;auto mime=QString();
            if(!result.paths.isEmpty()){const auto info=QFileInfo(result.paths.front());name=info.fileName();mime=Core::MimeTypeForFile(info).name();auto file=QFile(info.absoluteFilePath());if(!file.open(QIODevice::ReadOnly))return;if(file.size()>session().api().ringtones().maxSize()){publish("PG:NOTICE:"+tr::lng_ringtones_error_max_size(tr::now,lt_size,Ui::FormatSizeText(session().api().ringtones().maxSize())).toUtf8().toHex());return;}content=file.readAll();}else mime=Core::MimeTypeForData(content).name();
            if(content.isEmpty())return;
            if(content.size()>session().api().ringtones().maxSize()){publish("PG:NOTICE:"+tr::lng_ringtones_error_max_size(tr::now,lt_size,Ui::FormatSizeText(session().api().ringtones().maxSize())).toUtf8().toHex());return;}
            session().api().ringtones().upload(name,mime,content);
        }));
    }
    enum class Dialog {None,Tone,Mute,CustomMute,Candidates};
    QWidget *_widget;
    Window::SessionController *_controller;
    std::optional<Data::DefaultNotify> _type;
    QByteArray _scope,_previous,_dialogPrevious,_candidatesPrevious;
    Dialog _dialog=Dialog::None,_parentDialog=Dialog::None;
    PeerData *_dialogPeer=nullptr;
    Data::NotifySound _chosen;
    uint64 _dialogEpoch=0,_menuEpoch=0,_menuDialogEpoch=0;
    ushort _draftVolume=0;
    int _customSeconds=8*3600;
    bool _candidates=false;
    std::vector<DocumentId> _toneIds;
    std::vector<int> _periods;
    std::vector<Fn<void()>> _menuActions;
    base::flat_set<not_null<PeerData*>> _candidatePeers;
    MTP::Sender _api;
    mtpRequestId _searchRequest=0;
    uint64 _queryEpoch=0;
    QString _query;
    std::vector<PeerData*> _globalPeers;
    rpl::lifetime _lifetime;
};
}
