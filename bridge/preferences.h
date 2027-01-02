#pragma once
#include "core/application.h"
#include "styles/style_chat.h"
#include "styles/style_settings_notifications.h"
#include "platform/platform_notifications_manager.h"
#include "mainwindow.h"
#include "data/data_user.h"
#include "main/main_domain.h"
#include "main/main_account.h"
#include "base/platform/base_platform_info.h"
#include <QtGui/QGuiApplication>
#include <QtGui/QScreen>
#include "core/core_settings.h"
#include "main/main_session.h"
#include "data/data_session.h"
#include "data/data_chat_filters.h"
#include "data/notify/data_notify_settings.h"
#include "api/api_authorizations.h"
#include "api/api_reactions_notify_settings.h"
#include "apiwrap.h"
#include "lang/lang_keys.h"
#include "window/notifications_manager.h"
#include "window/window_session_controller.h"
#include "settings/sections/settings_notifications_type.h"
#include "settings/sections/settings_notifications_reactions.h"

#include "portal_notification_details.h"

namespace PortalBridge {
class Preferences {
public:
    Preferences(QWidget *widget, Window::SessionController *controller) : _widget(widget), _controller(controller), _details(widget,controller) {}
    bool handle(const QByteArray &line, Fn<void(QString,QString,QString,QByteArray,Fn<void()>)> confirm) {
        if(_details.handle(line)){if(line.startsWith("notification:open:"))_section=Section::None;return true;}
        if(line=="preferences:notifications") {
            _details.close();
            _section=Section::Notifications;_previous.clear();
            _controller->session().data().notifySettings().loadExceptions();
            _controller->session().api().reactionsNotifySettings().reload();
            _controller->session().api().authorizations().reload();
            _controller->session().api().reloadContactSignupSilent();
            return true;
        }
        if(line=="preferences:reactions") {_details.close();_section=Section::Reactions;_previous.clear();_controller->session().api().reactionsNotifySettings().reload();return true;}
        if(line=="preferences:close") {_details.close();_section=Section::None;return true;}
        if(line.startsWith("preferences:open:")) {
            const auto id=line.mid(17);
            if(id!="private" && id!="groups" && id!="channels" && id!="reactions") return true;
            restore(_widget);
            if(id=="private") _controller->showSettings(Settings::NotificationsType::Id(Data::DefaultNotify::User));
            else if(id=="groups") _controller->showSettings(Settings::NotificationsType::Id(Data::DefaultNotify::Group));
            else if(id=="channels") _controller->showSettings(Settings::NotificationsType::Id(Data::DefaultNotify::Broadcast));
            else if(id=="reactions") _controller->showSettings(Settings::NotificationsReactions::Id());
            return true;
        }
        if(!line.startsWith("preferences:set:")) return false;
        if(_section==Section::None) return true;
        const auto parts=line.mid(16).split('|');if(parts.size()!=2) return true;
        auto valid=false;const auto value=parts[1].toInt(&valid);if(!valid || value<0 || value>1024) return true;
        const auto id=parts[0];const auto on=value!=0;
        const auto reactionChoice=id=="reaction_messages" || id=="reaction_votes";
        if(_section==Section::Reactions && id!="reaction_messages" && id!="reaction_votes" && id!="reaction_preview") return true;
        if(_section!=Section::Reactions && (reactionChoice || id=="reaction_preview")) return true;
        if((reactionChoice && value>2) || (!reactionChoice && id!="volume" && id!="corner" && id!="notify_count" && id!="monitor" && value>1)) return true;
        auto &settings=Core::App().settings();
        using Change=Window::Notifications::ChangeType;
        auto change=std::optional<Change>();
        using View=Core::Settings::NotifyView;
        if(reactionChoice) {
            const auto from=value==2 ? Api::ReactionsNotifyFrom::All : value==1 ? Api::ReactionsNotifyFrom::Contacts : Api::ReactionsNotifyFrom::None;
            auto &reactions=_controller->session().api().reactionsNotifySettings();
            if(id=="reaction_messages") reactions.updateMessagesFrom(from);else reactions.updatePollVotesFrom(from);
        }
        else if(id=="reaction_preview") _controller->session().api().reactionsNotifySettings().updateShowPreviews(on);
        else if(id=="desktop") {settings.setDesktopNotify(on);change=Change::DesktopEnabled;}
        else if(id=="flash") {settings.setFlashBounceNotify(on);change=Change::FlashBounceEnabled;}
        else if(id=="sound") {settings.setSoundNotify(on);change=Change::SoundEnabled;}
        else if(id=="volume") {if(value<1||value>100)return true;Core::App().notifications().playSound(&_controller->session(),0,value/100.);settings.setNotificationsVolume(value);}
        else if(id=="corner") {if(value>3)return true;settings.setNotificationsCorner(static_cast<Core::Settings::ScreenCorner>(value));change=Change::Corner;}
        else if(id=="notify_count") {if(value<1||value>5)return true;settings.setNotificationsCount(value);change=Change::MaxCount;}
        else if(id.startsWith("monitor:")) {auto ok=false;const auto index=id.mid(8).toInt(&ok);const auto screens=QGuiApplication::screens();if(!ok||index<0||index>screens.size()||value!=1)return true;settings.setNotificationsDisplayChecksum(index?Platform::ScreenNameChecksum(screens[index-1]):0);change=Change::Corner;}
        else if(id=="accounts") Core::App().notifications().selectAccounts(nullptr,on);
        else if(id.startsWith("account:")) {auto ok=false;const auto user=id.mid(8).toULongLong(&ok);if(!ok)return true;for(const auto &account:Core::App().domain().orderedAccounts())if(const auto session=account->maybeSession();session&&session->userId().bare==user){Core::App().notifications().selectAccounts(session,on);break;}}

        else if(id=="name") {settings.setNotifyView(!on ? View::ShowNothing : settings.notifyView()==View::ShowNothing ? View::ShowName : settings.notifyView());change=Change::ViewParams;}
        else if(id=="preview") {settings.setNotifyView(on ? View::ShowPreview : settings.notifyView()==View::ShowPreview ? View::ShowName : settings.notifyView());change=Change::ViewParams;}
        else if(id=="pinned") settings.setNotifyAboutPinned(on);
        else if(id=="joined") _controller->session().api().saveContactSignupSilent(!on);
        else if(id=="calls") _controller->session().api().authorizations().toggleCallsDisabledHere(!on);
        else if(id=="muted") {settings.setIncludeMutedCounter(on);change=Change::IncludeMuted;}
        else if(id=="muted_folders") {settings.setIncludeMutedCounterFolders(on);change=Change::IncludeMuted;}
        else if(id=="count") {settings.setCountUnreadMessages(on);change=Change::CountMessages;}
        else if(id=="native") {settings.setNativeNotifications(on);Core::App().notifications().createManager();}
        else if(id=="focus") {settings.setSkipToastsInFocus(on);change=Change::DesktopEnabled;}
        else if(id=="reactions") _controller->session().api().reactionsNotifySettings().setAllFrom(on ? Api::ReactionsNotifyFrom::All : Api::ReactionsNotifyFrom::None);
        else if(id=="private" || id=="groups" || id=="channels") {
            const auto type=id=="private" ? Data::DefaultNotify::User : id=="groups" ? Data::DefaultNotify::Group : Data::DefaultNotify::Broadcast;
            const auto session=&_controller->session();
            const auto apply=[=] {session->data().notifySettings().defaultUpdate(type,Data::MuteValue{.unmute=on,.forever=!on});};
            const auto count=int(session->data().notifySettings().exceptions(type).size());
            if(count) {
                const auto phrase=type==Data::DefaultNotify::User ? tr::lng_notification_about_private_chats : type==Data::DefaultNotify::Group ? tr::lng_notification_about_groups : tr::lng_notification_about_channels;
                confirm(phrase(tr::now,lt_count,count),tr::lng_notification_exceptions_title(tr::now),tr::lng_notification_exceptions_view(tr::now),"preferences:open:"+id,apply);
            } else apply();
        } else return true;
        Core::App().saveSettingsDelayed();
        if(change) Core::App().notifications().notifySettingsChanged(*change);
        return true;
    }

    void flush(Fn<QByteArray(PeerData*,int)> avatar) {
        if(_details.active()){_details.flush(avatar);return;}
        if(_section==Section::None) return;
        QByteArray data;
        const auto row=[&](const char *id,const char *kind,const QString &label,const char *icon,int value,const QString &details=QString(),bool enabled=true,const QByteArray &options=QByteArray()) {
            data+=QByteArray(id)+'\t'+kind+'\t'+label.toUtf8().toHex()+'\t'+icon+'\t'+QByteArray::number(value)+'\t'+details.toUtf8().toHex()+'\t'+QByteArray::number(enabled ? 1 : 0);
            if(!options.isEmpty()) data+='\t'+options.toHex();data+='\n';
        };
        const auto heading=[&](const char *id,const QString &title) {row(id,"heading",title,"",0);};
        if(_section==Section::Reactions) {
            const auto &reactions=_controller->session().api().reactionsNotifySettings();
            const auto options=tr::lng_notification_reactions_from(tr::now).toUtf8().toHex()+'\t'+tr::lng_box_ok(tr::now).toUtf8().toHex()+'\t'+tr::lng_cancel(tr::now).toUtf8().toHex()+"\n2\t"+tr::lng_notification_reactions_from_all(tr::now).toUtf8().toHex()+"\n1\t"+tr::lng_notification_reactions_from_contacts(tr::now).toUtf8().toHex();
            const auto choice=[&](const char *id,const QString &title,const char *icon,Api::ReactionsNotifyFrom from) {
                const auto value=from==Api::ReactionsNotifyFrom::All ? 2 : from==Api::ReactionsNotifyFrom::Contacts ? 1 : 0;
                const auto label=(value==2 ? tr::lng_notification_reactions_from_all : value==1 ? tr::lng_notification_reactions_from_contacts : tr::lng_notification_reactions_from_nobody)(tr::now);
                row(id,"choice",title,icon,value,label,true,options);
            };
            heading("about",tr::lng_notification_reactions_notify_about(tr::now));
            choice("reaction_messages",tr::lng_notification_reactions_messages_full(tr::now),"mark_unread",reactions.messagesFromCurrent());
            choice("reaction_votes",tr::lng_notification_reactions_poll_votes_full(tr::now),"create_poll",reactions.pollVotesFromCurrent());
            heading("reaction_settings",tr::lng_notification_reactions_settings(tr::now));
            row("reaction_preview","toggle",tr::lng_notification_reactions_show_sender(tr::now),"",reactions.showPreviewsCurrent());
            if(data!=_previous) {_previous=data;publish("PG:PREFERENCES:reactions|"+data.toHex());}
            return;
        }
        const auto &settings=Core::App().settings();
        auto names=QStringList();auto accounts=0;
        for(const auto &account:Core::App().domain().orderedAccounts())if(const auto session=account->maybeSession()){++accounts;if(Core::App().notifications().accountSelected(session))names.push_back(session->user()->name());}
        if(accounts>1){row("accounts","split",tr::lng_settings_show_from(tr::now),"",!names.empty(),names.empty()?tr::lng_settings_notify_active_only(tr::now):names.size()==accounts?tr::lng_settings_notify_all(tr::now):names.join(u", "_q));for(const auto &account:Core::App().domain().orderedAccounts())if(const auto session=account->maybeSession())row(("account:"+QByteArray::number(session->userId().bare)).constData(),"account",session->user()->name(),"profile",Core::App().notifications().accountSelected(session),QString(),true,QByteArray::fromHex(avatar(session->user(),32)));}
        heading("global",tr::lng_settings_notify_global(tr::now));
        row("desktop","toggle",tr::lng_settings_desktop_notify(tr::now),"info_notifications",settings.desktopNotify());
        row("flash","toggle",tr::lng_settings_alert_windows(tr::now),"dock_bounce",settings.flashBounceNotify());
        row("sound","toggle",tr::lng_settings_sound_allowed(tr::now),"unmute",settings.soundNotify());
        row("volume","slider",tr::lng_settings_master_volume_notifications(tr::now),"",settings.notificationsVolume() ? settings.notificationsVolume() : 100);
        using View=Core::Settings::NotifyView;
        if(settings.desktopNotify()) {
            row("sample","sample",tr::lng_notification_preview_title(tr::now),"",int(settings.notifyView()),tr::lng_notification_preview_text(tr::now));
            row("sample_hidden","meta",tr::lng_notification_preview(tr::now),"",0,u"PortalGram"_q);
            row("name","check",tr::lng_notification_show_name(tr::now),"",settings.notifyView()<=View::ShowName);
            row("preview","check",tr::lng_notification_show_text(tr::now),"",settings.notifyView()<=View::ShowPreview);
        }
        heading("types",tr::lng_settings_notify_title(tr::now));
        const auto session=&_controller->session();
        const auto typeRow=[&](const char *id,Data::DefaultNotify type,const QString &title,const char *icon) {
            const auto enabled=Settings::NotificationsEnabledForType(session,type);
            const auto count=int(session->data().notifySettings().exceptions(type).size());
            const auto details=!count ? tr::lng_notification_click_to_change(tr::now) : (enabled ? tr::lng_notification_on : tr::lng_notification_off)(tr::now,lt_exceptions,tr::lng_notification_exceptions(tr::now,lt_count,count));
            row(id,"split",title,icon,enabled,details);row((QByteArray("exceptions:")+id).constData(),"meta",QString::number(count),"",0);
        };
        typeRow("private",Data::DefaultNotify::User,tr::lng_notification_private_chats(tr::now),"profile");
        typeRow("groups",Data::DefaultNotify::Group,tr::lng_notification_groups(tr::now),"groups");
        typeRow("channels",Data::DefaultNotify::Broadcast,tr::lng_notification_channels(tr::now),"channel");
        const auto &reactions=session->api().reactionsNotifySettings();
        auto parts=QStringList();
        if(reactions.messagesFromCurrent()!=Api::ReactionsNotifyFrom::None) parts.push_back(tr::lng_notification_reactions_messages(tr::now));
        if(reactions.pollVotesFromCurrent()!=Api::ReactionsNotifyFrom::None) parts.push_back(tr::lng_notification_reactions_poll_votes(tr::now));
        row("reactions","split",tr::lng_notification_reactions(tr::now),"group_reactions",reactions.enabledCurrent(),parts.empty() ? tr::lng_notification_click_to_change(tr::now) : parts.join(u", "_q));
        heading("events",tr::lng_settings_events_title(tr::now));
        row("joined","toggle",tr::lng_settings_events_joined(tr::now),"invite",!session->api().contactSignupSilentCurrent().value_or(false));
        row("pinned","toggle",tr::lng_settings_events_pinned(tr::now),"pin",settings.notifyAboutPinned());
        heading("calls_title",tr::lng_settings_notifications_calls_title(tr::now));
        row("calls","toggle",tr::lng_settings_call_accept_calls(tr::now),"calls_receive",!session->api().authorizations().callsDisabledHere());
        heading("badge",tr::lng_settings_badge_title(tr::now));
        row("muted","toggle",tr::lng_settings_include_muted(tr::now),"",settings.includeMutedCounter());
        if(session->data().chatsFilters().has()) row("muted_folders","toggle",tr::lng_settings_include_muted_folders(tr::now),"",settings.includeMutedCounterFolders());
        row("count","toggle",tr::lng_settings_count_unread(tr::now),"",settings.countUnreadMessages());
        if(!Core::App().notifications().nativeEnforced()) {
            heading("system",tr::lng_settings_native_title(tr::now));
            if(Platform::Notifications::Supported())row("native","toggle",tr::lng_settings_use_windows(tr::now),"",settings.nativeNotifications());
            if(!settings.nativeNotifications()) {
                row("focus","toggle",tr::lng_settings_skip_in_focus(tr::now),"",settings.skipToastsInFocus());
                const auto screens=QGuiApplication::screens();if(screens.size()>1){heading("monitor_heading",tr::lng_settings_notifications_display(tr::now));row("monitor:0","radio",tr::lng_settings_notifications_display_default(tr::now),"",settings.notificationsDisplayChecksum()==0);for(auto i=0;i<screens.size();++i){const auto screen=screens[i];const auto name=Platform::ScreenDisplayLabel(screen);const auto geometry=screen->geometry();const auto resolution=QString::number(geometry.width())+QChar(0x00d7)+QString::number(geometry.height());const auto label=name.isEmpty()?u"Display (%1)"_q.arg(resolution):u"%1 (%2)"_q.arg(name,resolution);row(("monitor:"+QByteArray::number(i+1)).constData(),"radio",label,"",settings.notificationsDisplayChecksum()==Platform::ScreenNameChecksum(screen));}}

                heading("position_heading",tr::lng_settings_notifications_position(tr::now));
                row("corner","position",QString(),"",int(settings.notificationsCorner()));
                heading("count_heading",tr::lng_settings_notifications_count(tr::now));
                row("notify_count","count",QString(),"",std::clamp(settings.notificationsCount(),1,5));
            }
        }
        const auto color=[&](const char *name,const style::color &value) {row((QByteArray("color:")+name).constData(),"meta",QString::number(value->c.rgba(),16),"",0);};
        color("msgInBg",st::msgInBg);color("historyTextInFg",st::historyTextInFg);
        color("msgServiceBg",st::msgServiceBg);color("msgServiceFg",st::msgServiceFg);
        color("notificationsBoxScreenBg",st::notificationsBoxScreenBg);color("notificationsBoxMonitorFg",st::notificationsBoxMonitorFg);
        color("notificationBg",st::notificationBg);color("notificationSampleUserpicFg",st::notificationSampleUserpicFg);
        color("notificationSampleCloseFg",st::notificationSampleCloseFg);color("notificationSampleNameFg",st::notificationSampleNameFg);color("notificationSampleTextFg",st::notificationSampleTextFg);
        if(data!=_previous) {_previous=data;publish("PG:PREFERENCES:"+data.toHex());}
    }
private:
    NotificationDetails _details;
    QWidget *_widget;
    Window::SessionController *_controller;
    enum class Section { None, Notifications, Reactions };
    Section _section=Section::None;
    QByteArray _previous;
};
}
