#pragma once
#include "history/history.h"
#include "info/info_controller.h"
#include "base/unixtime.h"
#include "data/data_peer_values.h"
#include "data/data_user.h"
#include "data/data_saved_music.h"
#include "data/data_document.h"
#include "info/profile/info_profile_values.h"
#include "info/media/info_media_widget.h"
#include "info/media/info_media_buttons.h"
#include "info/peer_gifts/info_peer_gifts_widget.h"
#include "info/info_memento.h"
#include "boxes/peers/edit_contact_box.h"
#include "boxes/add_contact_box.h"
#include "window/window_peer_menu.h"
#include "menu/menu_mute.h"
#include "storage/storage_shared_media.h"
#include "calls/calls_instance.h"
#include "api/api_peer_colors.h"
#include "data/data_emoji_statuses.h"
#include "history/history_item.h"
#include "data/data_media_types.h"
#include "data/business/data_business_common.h"
#include "data/data_stories_ids.h"
#include "ui/text/format_values.h"
#include "ui/text/format_song_document_name.h"
#include "info/profile/info_profile_music_button.h"
#include "ui/color_contrast.h"
#include "ui/effects/animation_value.h"
#include "api/api_peer_photo.h"
#include "editor/video/video_editor_layer.h"
#include "media/stories/media_stories_post.h"
#include "settings/sections/settings_information.h"
#include "styles/style_info.h"
#include "portal_profile_gifts.h"
#include "portal_profile_music.h"

namespace PortalBridge {
class UserProfile {
public:
    UserProfile(QWidget *widget, Window::SessionController *controller) : _widget(widget), _controller(controller),_gifts(widget,controller),_music(controller) {}
    HistoryItem *musicItem(quint64 peer,quint64 generation,DocumentId id) const {return _music.lookup(peer,generation,id);}
    bool handle(const QByteArray &line, PeerData *selected) {
        if(_gifts.handle(line)) return true;
        if(_music.handle(line)) return true;
        if(line=="peer_profile:close") {_music.close();_gifts.close();_user=nullptr;_life.destroy();_previous.clear();return true;}
        if(line.startsWith("peer_profile:open:")) {
            auto ok=false;
            const auto id=line.mid(18).toULongLong(&ok);
            if(!ok) return true;
            const auto peer=_controller->session().data().peerLoaded(DeserializePeerId(id));
            if(!peer || (peer!=selected && !peer->isSelf()) || !peer->isUser()) return true;
            _music.close();_gifts.close();_life.destroy();_counts.clear();_birthday.clear();_previous.clear();_user=peer->asUser();
            _controller->session().api().requestFullPeer(_user);
            Info::Profile::BirthdayValueText(Info::Profile::BirthdayValue(_user)) | rpl::on_next([=](const QString &value) {_birthday=value;},_life);
            _posts=-1;
            Data::AlbumStoriesIds(_user,0,ServerMaxStoryId-1,0) | rpl::on_next([=](const Data::StoriesIdsSlice &slice) {_posts=slice.fullCount().value_or(-1);},_life);
            for(const auto type : {Storage::SharedMediaType::Photo,Storage::SharedMediaType::Video,Storage::SharedMediaType::File,Storage::SharedMediaType::MusicFile,Storage::SharedMediaType::Link,Storage::SharedMediaType::RoundVoiceFile,Storage::SharedMediaType::GIF,Storage::SharedMediaType::Poll}) {
                Info::Profile::SharedMediaCountValue(_user,MsgId(),PeerId(),nullptr,type) | rpl::on_next([=](int count) {_counts[int(type)]=count;},_life);
            }
            _controller->session().data().savedMusic().loadMore(_user->id);
            return true;
        }
        if(!line.startsWith("peer_profile:action:")) return false;
        if(!_user) return true;
        const auto parts=line.mid(20).split('|');
        if(parts.size()!=2 || parts[0]!=QByteArray::number(SerializePeerId(_user->id))) return true;
        const auto action=parts[1];
        if(action=="gifts") {_gifts.open(_user);return true;}
        if(action=="music") {_music.open(_user);return true;}
        if(action=="mute") {MuteMenu::ToggleMuteForever(_controller->session().data().history(_user));return true;}
        restore(_widget);
        if(action=="self_photo" && _user->isSelf()) {
            const auto user=_user;
            Editor::PrepareProfileMediaFromFile(_widget,&_controller->window(),Editor::EditorData{
                .confirm=tr::lng_profile_set_photo_button(tr::now),
                .confirmVideo=tr::lng_profile_video_confirm_button(tr::now),
                .cropType=Editor::EditorData::CropType::Ellipse,
                .keepAspectRatio=true,
            },crl::guard(_widget,[=](Editor::ProfileMedia &&media) {
                user->session().api().peerPhoto().upload(user,Api::PeerPhoto::UserPhoto{
                    .image=std::move(media.image),.video=std::move(media.video),
                });
            }));
        }
        else if(action=="self_story" && _user->isSelf() && ::Media::Stories::CanPostStory(_user)) ::Media::Stories::PostStory(_controller,_user,{});
        else if(action=="self_edit" && _user->isSelf()) _controller->showSettings(Settings::InformationId());
        else if(action=="chat") _controller->showPeerHistory(_user);
        else if(action=="call" && _user->hasCalls()) Core::App().calls().startOutgoingCall(_user,{});
        else if(action=="contact") _controller->show(Box(EditContactBox,_controller,_user));
        else if(action=="delete_contact" && _user->isContact()) Window::PeerMenuDeleteContact(_controller,_user);
        else if(action=="groups") _controller->showSection(std::make_shared<Info::Memento>(_user,Info::Section::Type::CommonGroups));
        else if(action=="block") {
            if(_user->isBlocked()) Window::PeerMenuUnblockUserWithBotRestart(_controller->uiShow(),_user);
            else _controller->show(Box(Window::PeerMenuBlockUserBox,&_controller->window(),_user,v::null,v::null));
        }
        else if(action.startsWith("media_")) {
            auto ok=false;const auto type=action.mid(6).toInt(&ok);
            if(ok && _counts.contains(type) && _counts[type]>0) _controller->showSection(Info::Memento::ProfileWithMediaTab(_user,Storage::SharedMediaType(type)));
        }
        return true;
    }
    void status(PeerData *peer) {
        const auto user=peer ? peer->asUser() : nullptr;
        auto value=QByteArray();
        if(user) value=QByteArray::number(SerializePeerId(user->id))+'|'+Data::OnlineText(user,base::unixtime::now()).toUtf8().toHex()+'|'+QByteArray::number(Data::OnlineTextActive(user,base::unixtime::now()) ? 1 : 0);
        if(value!=_status) {_status=value;publish("PG:PEER_STATUS:"+value);}
    }
    void flush(Fn<QByteArray(PeerData*,int)> avatar) {
        if(!_user) return;
        auto data=QByteArray();
        const auto field=[&](const char *id,const QString &value) {data+=QByteArray(id)+'\t'+value.toUtf8().toHex()+'\n';};
        const auto row=[&](const char *id,const QString &title,const QString &value,const char *icon) {data+=QByteArray(id)+'\t'+title.toUtf8().toHex()+'\t'+value.toUtf8().toHex()+'\t'+icon+'\n';};
        field("name",_user->name());
        field("id",QString::number(_user->id.value & PeerId::kChatTypeMask));
        field("status",Data::OnlineText(_user,base::unixtime::now()));
        field("status_full",Data::OnlineTextFull(_user,base::unixtime::now()));
        field("online",Data::OnlineTextActive(_user,base::unixtime::now()) ? u"1"_q : u"0"_q);
        field("contact",_user->isContact() ? u"1"_q : u"0"_q);
        field("self",_user->isSelf() ? u"1"_q : u"0"_q);
        const auto location=_user->userpicLocation();
        const auto storage=std::get_if<StorageFileLocation>(&location.file().data);
        field("dc",storage && storage->dcId()>0 ? QString::number(storage->dcId()) : QString());
        field("calls",_user->hasCalls() ? u"1"_q : u"0"_q);
        data+="avatar\t"+avatar(_user,80)+'\n';
        if(!_user->about().isEmpty()) row("about",(_user->isBot() ? tr::lng_info_about_label : tr::lng_info_bio_label)(tr::now),_user->about(),"");
        for(const auto &username : _user->usernames()) row("username",tr::lng_info_username_label(tr::now),u"@"_q+username,"");
        if(!_user->phone().isEmpty()) row("phone",tr::lng_info_mobile_label(tr::now),Ui::FormatPhone(_user->phone()),"phone");
        if(!_birthday.isEmpty()) row("birthday",tr::lng_info_birthday_label(tr::now),_birthday,"");
        if(const auto &location=_user->businessDetails().location;location) row("location",tr::lng_info_location_label(tr::now),location.address,"");
        field("chat",tr::lng_profile_action_short_message(tr::now));
        const auto muted=_user->owner().history(_user)->muted();
        field("muted",muted ? u"1"_q : u"0"_q);
        field("mute",(muted ? tr::lng_profile_action_short_unmute : tr::lng_profile_action_short_mute)(tr::now));
        field("self_photo",tr::lng_profile_set_photo_button(tr::now));
        field("self_edit",tr::lng_profile_action_short_edit_info(tr::now));
        if(_user->isSelf() && ::Media::Stories::CanPostStory(_user)) field("self_story",tr::lng_story_add_button(tr::now));
        field("call",tr::lng_profile_action_short_call(tr::now));
        field("more",tr::lng_profile_action_short_more(tr::now));
        field("music_list_title",(_user->isSelf() ? tr::lng_media_saved_music_your : tr::lng_media_saved_music_title)(tr::now));
        field("music_loading",tr::lng_contacts_loading(tr::now));
        field("block",(_user->isBlocked() ? tr::lng_profile_unblock_user : tr::lng_profile_block_user)(tr::now));
        field("contact_action",(_user->isContact() ? tr::lng_info_edit_contact : tr::lng_info_add_as_contact)(tr::now));
        field("delete_contact",tr::lng_info_delete_contact(tr::now));
        field("posts",tr::lng_profile_saved_stories(tr::now,lt_count,std::max(_posts,0)));
        field("posts_count",QString::number(_posts));
        field("gifts",tr::lng_profile_peer_gifts(tr::now,lt_count,_user->peerGiftsCount()));
        field("gifts_about",tr::lng_peer_gifts_about(tr::now,lt_user,_user->name()));
        field("gift_count",QString::number(_user->peerGiftsCount()));
        if(_user->commonChatsCount()>0) row("groups",tr::lng_profile_common_groups(tr::now,lt_count,_user->commonChatsCount()),QString(),"groups");
        for(const auto &[type,count] : _counts) {
            if(count<=0) continue;
            const auto title=Info::Media::MediaTextPhrase(Storage::SharedMediaType(type))(tr::now,lt_count,count);
            row(("media_"+QByteArray::number(type)).constData(),title,QString(),type==0 ? "media_photos" : type==1 ? "media_videos" : type==3 ? "media_music" : type==6 ? "media_links" : type==8 ? "media_voice" : type==9 ? "media_gif" : type==12 ? "create_poll" : "media_files");
        }
        const auto rating=_user->starsRating();
        if(rating) {
            field("rating",QString::number(rating.level)+'|'+QString::number(rating.stars)+'|'+QString::number(rating.thisLevelStars)+'|'+QString::number(rating.nextLevelStars));
            field("rating_title",tr::lng_stars_rating_title(tr::now));
            field("rating_about",tr::lng_stars_rating_about(tr::now,lt_name,_user->name()));
            const auto displayLevel=rating.stars>=0 && !rating.nextLevelStars ? rating.level-1 : rating.level;
            field("rating_left",displayLevel<0 ? QString() : tr::lng_boost_level(tr::now,lt_count,displayLevel));
            field("rating_right",displayLevel<0 ? tr::lng_stars_rating_negative_label(tr::now) : tr::lng_boost_level(tr::now,lt_count,displayLevel+1));
            const auto counter=[&](int count) {return rating.stars<10000 ? Lang::FormatCountDecimal(count) : rating.stars<10000000 ? Lang::FormatCountDecimal((count/100)/10.)+'K' : Lang::FormatCountDecimal((count/100000)/10.)+'M';};
            field("rating_counter",counter(rating.stars));
            field("rating_additional",rating.nextLevelStars ? u"/"_q+counter(rating.nextLevelStars) : QString());
            field("rating_accept",tr::lng_stars_rating_understood(tr::now));
            row("rating_telegram",tr::lng_stars_title_gifts_telegram(tr::now),tr::lng_stars_about_gifts_telegram(tr::now,lt_emoji,tr::lng_stars_rating_added(tr::now)),"rating_gifts");
            row("rating_users",tr::lng_stars_title_gifts_users(tr::now),tr::lng_stars_about_gifts_users(tr::now,lt_emoji,tr::lng_stars_rating_added(tr::now)),"rating_users");
            row("rating_refunds",tr::lng_stars_title_refunds(tr::now),tr::lng_stars_about_refunds(tr::now,lt_emoji,tr::lng_stars_rating_deducted(tr::now)),"rating_refund");
        }
        const auto color=_controller->session().api().peerColors().colorProfileFor(_user);
        const auto collectible=_user->emojiStatusId().collectible;
        auto edge=std::optional<QColor>();
        if(color && !color->bg.empty()) {
            edge=color->bg.front();
            field("colors",QString::number(color->bg.back().rgb() & 0xFFFFFF,16)+'|'+QString::number(color->bg.front().rgb() & 0xFFFFFF,16));
        }
        if(collectible) {
            edge=collectible->edgeColor;
            field("collectible",collectible->title);
            field("colors",QString::number(collectible->centerColor.rgb() & 0xFFFFFF,16)+'|'+QString::number(collectible->edgeColor.rgb() & 0xFFFFFF,16));
        }
        const auto pill=Info::Profile::ComputePillColors(edge);
        const auto rgb=[&](const char *id,QColor value) {field(id,QString::number(value.rgb() & 0xFFFFFF,16));};
        const auto cover=edge.value_or(st::boxDividerBg->c);
        rgb("cover_bg",cover);
        const auto lowContrast=edge && Ui::CountContrast(st::windowBoldFg->c,*edge)<5.5;
        rgb("cover_fg",collectible ? collectible->textColor : lowContrast ? st::groupCallMembersFg->c : st::windowBoldFg->c);
        const auto status=collectible ? collectible->textColor : edge && (lowContrast || Ui::CountContrast(st::windowSubTextFg->c,*edge)<5.5) ? st::groupCallVideoSubTextFg->c : Data::OnlineTextActive(_user,base::unixtime::now()) ? st::windowActiveTextFg->c : st::windowSubTextFg->c;
        rgb("cover_status",status);
        field("cover_status_alpha",QString::number(status.alpha()));
        rgb("action_fg",edge ? Ui::IsLightBackground(*edge) ? QColor(Qt::black) : st::groupCallMembersFg->c : st::windowBoldFg->c);
        rgb("action_bg",Ui::BlendColors(cover,pill.fill,pill.fill.alphaF()));
        rgb("music_bg",Ui::BlendColors(cover,pill.fill,pill.fill.alphaF()));
        rgb("music_fg",pill.primary);
        rgb("music_secondary",Ui::BlendColors(Ui::BlendColors(cover,pill.fill,pill.fill.alphaF()),pill.secondary,pill.secondary.alphaF()));
        const auto &music=_controller->session().data().savedMusic().list(_user->id);
        if(!music.empty()) {
            const auto media=music.front()->media();
            const auto document=media ? media->document() : nullptr;
            if(document) {
                const auto name=Ui::Text::FormatSongNameFor(document).textWithEntities();
                const auto performerLength=name.entities.empty() ? 0 : int(name.entities.front().length());
                field("music",name.text);
                field("music_id",QString::number(document->id));
                field("music_performer",name.text.mid(0,performerLength));
                field("music_title",name.text.mid(performerLength));
            }
        }
        if(data!=_previous) {_previous=data;publish("PG:PEER_PROFILE:"+QByteArray::number(SerializePeerId(_user->id))+'|'+data.toHex());}
        _gifts.flush();
        _music.flush();
    }
private:
    QWidget *_widget;
    Window::SessionController *_controller;
    UserData *_user=nullptr;
    rpl::lifetime _life;
    QString _birthday;
    int _posts=-1;
    std::map<int,int> _counts;
    QByteArray _previous,_status;
    ProfileGifts _gifts;
    ProfileMusic _music;
};
}
