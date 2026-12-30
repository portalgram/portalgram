#pragma once
#include "intro/portal_login.h"
#include "main/main_session.h"
#include "data/data_session.h"
#include "data/data_folder.h"
#include "media/streaming/media_streaming_instance.h"
#include "media/streaming/media_streaming_player.h"
#include "data/data_peer.h"
#include "data/data_chat_filters.h"
#include "data/data_chat_participant_status.h"
#include "menu/menu_mute.h"
#include "ui/filter_icons.h"
#include "dialogs/dialogs_main_list.h"
#include "dialogs/dialogs_row.h"
#include "history/history_item.h"
#include "history/history_item_components.h"
#include "data/data_histories.h"
#include "data/data_media_types.h"
#include "data/data_document.h"
#include "data/data_document_media.h"
#include "media/clip/media_clip_reader.h"
#include "styles/style_chat.h"
#include "styles/style_chat_helpers.h"
#include "styles/style_menu_icons.h"
#include "ui/controls/emoji_button.h"
#include "ui/text/format_values.h"
#include "data/data_audio_msg_id.h"
#include "media/player/media_player_instance.h"
#include "media/audio/media_audio.h"
#include "history/history.h"
#include "data/data_history_messages.h"
#include "data/data_messages.h"
#include "history/view/history_view_element.h"
#include "ui/empty_userpic.h"
#include "lang/lang_keys.h"
#include "data/data_user.h"
#include "boxes/contacts_box.h"
#include "boxes/filters/edit_filter_box.h"
#include "calls/calls_box_controller.h"
#include "info/stories/info_stories_widget.h"
#include "info/info_memento.h"
#include <QtCore/QDateTime>
#include <QtCore/QDir>
#include <QtCore/QStandardPaths>
#include "apiwrap.h"
#include "api/api_common.h"
#include "api/api_send_progress.h"
#include "ui/userpic_view.h"
#include <QtGui/QPainter>
#include <map>
#include <set>
#include "ui/text/text.h"
#include "ui/chat/chat_theme.h"
#include "ui/text/text_options.h"
#include <QtGui/QRegion>
#include "dialogs/dialogs_entry.h"
#include "mtproto/mtproto_dc_options.h"
#include "core/application.h"
#include "core/core_settings.h"
#include "main/main_domain.h"
#include "main/main_account.h"
#include "main/main_app_config.h"
#include "main/main_session_settings.h"
#include "window/themes/window_theme.h"
#include "window/window_controller.h"
#include "api/api_news_feed.h"
#include "wallet/wallet_panel.h"
#include "ui/boxes/confirm_box.h"

#include "settings/sections/settings_main.h"
#include "settings/settings_common.h"
#include "lottie/lottie_icon.h"
#include "styles/style_settings.h"
#include "settings/sections/settings_information.h"
#include "settings/sections/settings_notifications.h"
#include "settings/sections/settings_privacy_security.h"
#include "settings/sections/settings_chat.h"
#include "settings/sections/settings_folders.h"
#include "settings/sections/settings_advanced.h"
#include "settings/sections/settings_calls.h"
#include "settings/sections/settings_premium.h"
#include "settings/sections/settings_credits.h"
#include "settings/sections/settings_business.h"
#include "settings/settings_power_saving.h"
#include "boxes/language_box.h"
#include "boxes/star_gift_box.h"
#include "ui/power_saving.h"
#include "ui/layers/generic_box.h"

#include "window/window_session_controller.h"
#include "window/window_peer_menu.h"
#include "boxes/delete_messages_box.h"
#include <QtGui/QClipboard>
#include "ui/widgets/popup_menu.h"
#include "ui/widgets/menu/menu_item_base.h"
#include "ui/widgets/menu/menu_add_action_callback_factory.h"

namespace PortalBridge {
struct RoundPreview {
    std::shared_ptr<Data::DocumentMedia> media;
    Media::Clip::ReaderPointer reader;
    QByteArray previous;
    FullMsgId itemId;
    uint64 serial=0;
    crl::time lastVisible=0;
    bool inFlight=false;
    bool activeFrame=false;
};
inline bool outgoing(HistoryItem *item) {
    if (item->history()->peer->isSelf()) {
        if (const auto forwarded=item->Get<HistoryMessageForwarded>()) {
            return !forwarded->forwardOfForward()
                ? (forwarded->originalSender && forwarded->originalSender->isSelf())
                : ((forwarded->savedFromSender && forwarded->savedFromSender->isSelf()) || forwarded->savedFromOutgoing);
        }
        return true;
    }
    if (const auto forwarded=item->Get<HistoryMessageForwarded>()) {
        if (!forwarded->imported || !forwarded->originalSender || !forwarded->originalSender->isSelf()) {
            if (item->showForwardsFromSender(forwarded)) return false;
        }
    }
    return item->out() && !item->isPost() && !item->isGuestChatBotMessage();
}
inline void session(QWidget *widget, Window::SessionController *controller) {
    if (!enabled() || !qEnvironmentVariableIsSet("PORTALGRAM_CHAT_PREVIEW")) return;
#ifdef Q_OS_WIN
    const auto downloads=QStandardPaths::writableLocation(QStandardPaths::DownloadLocation);
    if(!downloads.isEmpty()) {
        const auto directory=downloads+u"/PortalGram Desktop/"_q;
        if(QDir().mkpath(directory) && Core::App().settings().downloadPath()!=directory) {
            Core::App().settings().setAskDownloadPath(false);
            Core::App().settings().setDownloadPath(directory);
            Core::App().saveSettingsDelayed();
        }
    }
#endif
    const auto emojiStyle=std::make_shared<style::EmojiButton>(st::historyAttachEmoji);
    emojiStyle->bg=st::transparent;
    const auto emoji=new Ui::EmojiButton(widget,*emojiStyle);
    QObject::connect(emoji,&QObject::destroyed,[emojiStyle] {});
    emoji->hide();
    const auto publishEmoji=[=] {
        auto image=QImage(emoji->size()*style::DevicePixelRatio(),QImage::Format_ARGB32_Premultiplied);
        image.setDevicePixelRatio(style::DevicePixelRatio());image.fill(Qt::transparent);
        {auto painter=QPainter(&image);emoji->render(&painter,QPoint(),QRegion(),QWidget::DrawChildren);}
        QByteArray png;auto buffer=QBuffer(&png);buffer.open(QIODevice::WriteOnly);image.save(&buffer,"PNG",1);
        publish("PG:EMOJI_ICON:"+png.toHex());
    };
    QTimer::singleShot(0,widget,publishEmoji);
    const auto languageGuard=std::make_shared<base::binary_guard>();
    const auto frameSerial=std::make_shared<uint64>(0);
    const auto rounds=std::make_shared<std::map<int64,std::unique_ptr<RoundPreview>>>();
    controller->session().api().requestDialogs();
    const auto currentFolder=std::make_shared<Data::Folder*>(nullptr);
    const auto selected=std::make_shared<PeerData*>(nullptr);
    const auto illustration=std::make_shared<QPointer<Ui::RpWidget>>();
    const auto illustrationFrame=std::make_shared<QByteArray>();
    const auto illustrationAnimate=std::make_shared<Fn<void(anim::repeat)>>();
    const auto illustrationCapturing=std::make_shared<bool>(false);
    const auto illustrationCapture=std::make_shared<Fn<void()>>();
    *illustrationCapture=[=] {
        const auto raw=illustration->data();
        if(!raw) return;
        *illustrationCapturing=true;
        auto image=QImage(raw->size()*style::DevicePixelRatio(),QImage::Format_ARGB32_Premultiplied);
        image.setDevicePixelRatio(style::DevicePixelRatio());image.fill(Qt::transparent);
        { auto painter=QPainter(&image);raw->render(&painter,QPoint(),QRegion(),QWidget::DrawChildren); }
        QByteArray png;auto buffer=QBuffer(&png);buffer.open(QIODevice::WriteOnly);image.save(&buffer,"PNG",1);
        if(png!=*illustrationFrame) {*illustrationFrame=png;publish("PG:ILLUSTRATION:"+png.toHex());}
        *illustrationCapturing=false;
    };
    const auto currentFilter=std::make_shared<FilterId>(0);
    const auto currentList=[=] {
        return *currentFilter ? controller->session().data().chatsFilters().chatsList(*currentFilter)
            : controller->session().data().chatsList(*currentFolder);
    };
    controller->session().data().chatsFilters().load();
    const auto historyLife=std::make_shared<rpl::lifetime>();
    const auto historyLimit=std::make_shared<int>(60);
    const auto contextMenu=std::make_shared<base::unique_qptr<Ui::PopupMenu>>();
    const auto contextGeneration=std::make_shared<quint64>(0);
    const auto contextLocal=std::make_shared<std::set<int>>();
    const auto messageIds=std::make_shared<std::vector<FullMsgId>>();
    const auto sentIds=std::make_shared<std::map<FullMsgId,uint64>>();
    const auto sendingLife=std::make_shared<rpl::lifetime>();
    QObject::connect(widget,&QObject::destroyed,[sendingLife] {sendingLife->destroy();});
    controller->session().data().itemIdChanged() | rpl::on_next([=](Data::Session::IdChange change) {
        const auto found=sentIds->find(FullMsgId(change.newId.peer,change.oldId));
        if(found==sentIds->end()) return;
        publish("PG:SEND_ID:"+QByteArray::number(found->second)+'|'+QByteArray::number(change.newId.msg.bare));
        sentIds->erase(found);
    },*sendingLife);
    const auto flushHistory=std::make_shared<Fn<void()>>();
    const auto flushUi=std::make_shared<Fn<void()>>();
    const auto forceDialogs=std::make_shared<bool>(true);
    const auto dialogsReady=std::make_shared<bool>(false);
    const auto backgroundSize=std::make_shared<QSize>();
    const auto backgroundRequest=std::make_shared<Ui::CacheBackgroundRequest>();
    const auto backgroundPending=std::make_shared<bool>(false);
    const auto backgroundWasSolid=std::make_shared<bool>(false);
    listen(widget, "PG:SESSION", [=](const QByteArray &line) {
        if(line=="portal") { widget->window()->setWindowOpacity(0.0);publish("PG:ACTION_OK");return; }
        if(line=="illustration:play") {
            if(*illustration && *illustrationAnimate) (*illustrationAnimate)(anim::repeat::once);
            return;
        }
        if(line=="illustration:filters" || line=="illustration:stop") {
            if(const auto old=illustration->data()) { *illustration=nullptr;old->deleteLater(); }
            illustrationFrame->clear();*illustrationAnimate=nullptr;
            if(line.endsWith("filters")) {
                auto icon=Settings::CreateLottieIcon(widget,{.name=u"filters"_q,.sizeOverride={st::settingsFilterIconSize,st::settingsFilterIconSize}});
                *illustration=icon.widget.release();
                *illustrationAnimate=std::move(icon.animate);
                const auto raw=illustration->data();
                const auto scheduled=std::make_shared<bool>(false);
                raw->paintRequest() | rpl::on_next([=] {
                    if(*illustrationCapturing || *scheduled) return;
                    *scheduled=true;
                    QTimer::singleShot(0,raw,[=] {*scheduled=false;(*illustrationCapture)();});
                },raw->lifetime());
                raw->show();(*illustrationCapture)();
            }
            return;
        }
        if((line=="typing:1" || line=="typing:0") && *selected) {
            const auto history=controller->session().data().history(*selected);
            if(line.endsWith('1') && Data::CanSendTexts(*selected)) controller->session().sendProgressManager().update(history,Api::SendProgressType::Typing);
            else controller->session().sendProgressManager().cancelTyping(history);
            return;
        }
        if(line=="toggle_mute" && *selected) {
            if((*selected)->isBroadcast()) MuteMenu::ToggleMuteForever(controller->session().data().history(*selected));
            publish("PG:ACTION_OK");return;
        }
        if(line.startsWith("context_chat:") || line.startsWith("context_message:")) {
            const auto messageMenu=line.startsWith("context_message:");
            const auto parts=line.mid(messageMenu ? 16 : 13).split('|');
            if(parts.size()!=2) return;
            auto valid=false;const auto generation=parts[0].toULongLong(&valid);if(!valid) return;
            const auto targetId=parts[1].toULongLong(&valid);if(!valid) return;
            const auto peer=messageMenu ? *selected : controller->session().data().peerLoaded(DeserializePeerId(targetId));
            if(!peer) return;
            *contextGeneration=generation;
            contextLocal->clear();
            *contextMenu=base::make_unique_q<Ui::PopupMenu>(widget,st::popupMenuWithIcons);
            const auto add=Ui::Menu::CreateAddActionCallback(contextMenu->get());
            auto rows=QByteArray();
            auto localAction=false;
            const auto callback=Ui::Menu::MenuCallback([&](Ui::Menu::MenuCallback::Args &&args) -> Ui::Menu::ItemBase* {
                const auto icon=args.icon;
                const auto attention=args.isAttention;
                const auto item=add(std::move(args));
                if(!item) return nullptr;
                if(localAction) contextLocal->insert(item->index());
                auto png=QByteArray();
                if(icon) {
                    auto image=QImage(QSize(icon->width(),icon->height())*style::DevicePixelRatio(),QImage::Format_ARGB32_Premultiplied);
                    image.setDevicePixelRatio(style::DevicePixelRatio());image.fill(Qt::transparent);
                    {auto painter=QPainter(&image);icon->paint(painter,QPoint(),icon->width());}
                    auto buffer=QBuffer(&png);buffer.open(QIODevice::WriteOnly);image.save(&buffer,"PNG",1);
                }
                rows+=QByteArray::number(item->index())+'\t'+item->text().toUtf8().toHex()+'\t'+png.toHex()+'\t'
                    +QByteArray::number(item->isSeparator())+'\t'+QByteArray::number(item->isEnabled())+'\t'
                    +QByteArray::number(item->hasSubmenu())+'\t'+QByteArray::number(attention)+'\n';
                return item;
            });
            if(messageMenu) {
                auto item=static_cast<HistoryItem*>(nullptr);
                for(const auto id : *messageIds) {
                    if(uint64(id.msg.bare)==targetId) {item=controller->session().data().message(id);break;}
                }
                if(!item || item->isService()) return;
                const auto itemId=item->fullId();
                const auto owner=&controller->session().data();
                if(item->canPin()) {
                    const auto pinned=item->isPinned();
                    callback(pinned ? tr::lng_context_unpin_msg(tr::now) : tr::lng_context_pin_msg(tr::now),crl::guard(widget,[=] {
                        if(const auto current=owner->message(itemId);current && current->canPin()) Window::ToggleMessagePinned(controller,itemId,!pinned);
                    }),pinned ? &st::menuIconUnpin : &st::menuIconPin);
                }
                if(!item->originalText().text.isEmpty() && !item->forbidsForward()) {
                    localAction=true;
                    callback(tr::lng_context_copy_text(tr::now),crl::guard(widget,[=] {
                        if(const auto current=owner->message(itemId);current && !current->forbidsForward()) QGuiApplication::clipboard()->setText(current->originalText().text);
                    }),&st::menuIconCopy);
                    localAction=false;
                }
                if(item->allowsForward()) {
                    callback(tr::lng_context_forward_msg(tr::now),crl::guard(widget,[=] {
                        if(const auto current=owner->message(itemId);current && current->allowsForward()) Window::ShowForwardMessagesBox(controller,MessageIdsList{itemId});
                    }),&st::menuIconForward);
                }
                if(item->canDelete() && !item->isUploading()) {
                    callback(tr::lng_context_delete_msg(tr::now),crl::guard(widget,[=] {
                        if(const auto current=owner->message(itemId);current && current->canDelete()) controller->show(Box<DeleteMessagesBox>(current));
                    }),&st::menuIconDelete);
                }
            } else {
                Window::FillDialogsEntryMenu(controller,Dialogs::EntryState {
                    .key=controller->session().data().history(peer),
                    .section=Dialogs::EntryState::Section::ContextMenu,
                    .filterId=*currentFilter,
                },callback);
            }
            publish("PG:CONTEXT:"+QByteArray::number(generation)+'|'+rows.toHex());
            return;
        }
        if(line.startsWith("context_action:")) {
            const auto parts=line.mid(15).split('|');if(parts.size()!=2 || !*contextMenu) return;
            auto valid=false;const auto generation=parts[0].toULongLong(&valid);if(!valid || generation!=*contextGeneration) return;
            const auto index=parts[1].toInt(&valid);if(!valid || index<0 || index>=int((*contextMenu)->items().size())) return;
            const auto item=(*contextMenu)->items()[index].get();
            if(item->isSeparator() || !item->isEnabled()) return;
            if(!contextLocal->contains(index)) restore(widget);
            if(item->hasSubmenu()) (*contextMenu)->ensureSubmenu(item,st::popupMenuWithIcons)->popup(QCursor::pos());
            else item->trigger();
            publish("PG:ACTION_OK");return;
        }
        if(line.startsWith("round_seek:") && *selected) {
            const auto parts=line.mid(11).split('|');
            if(parts.size()!=3) return;
            auto valid=false;const auto id=parts[0].toLongLong(&valid);
            if(!valid) return;
            const auto progress=parts[2].toDouble(&valid);
            if(!valid || !std::isfinite(progress) || progress<0. || progress>1.) return;
            const auto player=Media::Player::instance();
            const auto current=player->current(AudioMsgId::Type::Voice).contextId();
            const auto item=controller->session().data().message(current);
            if(!item || item->history()->peer!=*selected || item->id.bare!=id || !player->roundVideoStreamed(item)) return;
            if(parts[1]=="start") player->startSeeking(AudioMsgId::Type::Voice);
            else if(parts[1]=="update") player->updateSeeking(AudioMsgId::Type::Voice,progress);
            else if(parts[1]=="finish") player->finishSeeking(AudioMsgId::Type::Voice,progress);
            return;
        }
        if(line.startsWith("filter_edit:")) {
            auto valid=false;const auto id=line.mid(12).toInt(&valid);
            if(valid && id) { restore(widget);EditExistingFilter(controller,id); }
            return;
        }
        if(line.startsWith("filter:")) {
            auto valid=false;
            const auto id=line.mid(7).toInt(&valid);
            if(!valid) return;
            const auto &list=controller->session().data().chatsFilters().list();
            if(id && !ranges::any_of(list,[=](const Data::ChatFilter &filter){return filter.id()==id;})) return;
            *currentFilter=id;*currentFolder=nullptr;*forceDialogs=true;*dialogsReady=false;
            publish("PG:FILTER:"+QByteArray::number(id));
            if(*flushUi) (*flushUi)();
            return;
        }
        if(line.startsWith("background:")) {
            const auto parts=line.mid(11).split('|');
            if(parts.size()!=2) return;
            auto ok=false;
            const auto width=parts[0].toInt(&ok);
            if(!ok || width<1 || width>4096) return;
            const auto height=parts[1].toInt(&ok);
            if(!ok || height<1 || height>4096) return;
            const auto size=QSize(width,height);
            if(*backgroundSize!=size) { *backgroundSize=size;if(*flushUi) (*flushUi)(); }
            return;
        }
        if(line=="folder:1" || line=="folder:0") {
            *currentFolder=line.endsWith('1') ? controller->session().data().folder(1).get() : nullptr;
            *forceDialogs=true;
            controller->session().api().requestDialogs(*currentFolder);
            publish(line.endsWith('1') ? "PG:FOLDER:1" : "PG:FOLDER:0");
            if(*flushUi) (*flushUi)();
            return;
        }
        if(line.startsWith("round_seen:")) {
            const auto parts=line.mid(11).split('|');
            if(parts.size()!=3 || !*selected) return;
            auto ok=false;
            const auto peer=parts[0].toULongLong(&ok);
            if(!ok || peer!=SerializePeerId((*selected)->id)) return;
            const auto id=parts[1].toLongLong(&ok);
            if(!ok) return;
            const auto serial=parts[2].toULongLong(&ok);
            if(!ok) return;
            auto found=rounds->find(id);
            if(found==rounds->end()) {
                for(const auto messageId : *messageIds) {
                    const auto item=controller->session().data().message(messageId);
                    const auto media=item ? item->media() : nullptr;
                    const auto document=media ? media->document() : nullptr;
                    if(!item || item->id.bare!=id || !document || !document->isVideoMessage()) continue;
                    auto state=std::make_unique<RoundPreview>();
                    state->itemId=item->fullId();
                    state->media=document->createMediaView();
                    document->forceToCache(true);
                    if(document->saveToCache()) document->save(item->fullId(),QString(),LoadFromCloudOrLocal,true);
                    found=rounds->emplace(id,std::move(state)).first;
                    break;
                }
            }
            if(found==rounds->end()) return;
            auto &state=*found->second;
            state.lastVisible=crl::now();
            if(state.inFlight && serial==state.serial) {
                if(state.activeFrame) {
                    if(const auto active=Media::Player::instance()->roundVideoStreamed(controller->session().data().message(state.itemId))) active->markFrameShown();
                } else if(state.reader.valid()) state.reader->moveToNextFrame();
                state.inFlight=false;
            }
            return;
        }
        if (line.startsWith("play:")) {
            auto ok=false;
            const auto target=line.mid(5).toLongLong(&ok);
            if (!ok) return;
            for (const auto id : *messageIds) {
                const auto item=controller->session().data().message(id);
                const auto media=item ? item->media() : nullptr;
                const auto document=media ? media->document() : nullptr;
                if (item && item->id.bare==target && document && (document->isVoiceMessage() || document->isVideoMessage())) {
                    Media::Player::instance()->playPause(AudioMsgId(document,item->fullId()));
                    publish("PG:ACTION_OK");
                    return;
                }
            }
            return;
        }
        if (line == "read" && *selected) {
            controller->session().data().histories().readInbox(controller->session().data().history(*selected));
            return;
        }
        if(line.startsWith("send2:") && *selected) {
            const auto parts=line.mid(6).split('|');
            if(parts.size()!=2) return;
            auto valid=false;const auto nonce=parts[0].toULongLong(&valid);if(!valid) return;
            if(!Data::CanSendTexts(*selected)) {publish("PG:SEND_REJECTED:"+QByteArray::number(nonce)+"|1");return;}
            auto message=Api::MessageToSend(Api::SendAction(controller->session().data().history(*selected)));
            message.textWithTags.text=QString::fromUtf8(QByteArray::fromHex(parts[1]));
            if(message.textWithTags.text.trimmed().isEmpty()) return;
            const auto session=&controller->session();const auto peer=(*selected)->id;
            const auto id=session->data().nextLocalMessageId();
            (*sentIds)[FullMsgId(peer,id)]=nonce;
            session->sendProgressManager().cancelTyping(controller->session().data().history(*selected));
            session->api().sendMessage(std::move(message),id,[session,peer,id,nonce](bool sent) {
                if(!sent) publish("PG:SEND_REJECTED:"+QByteArray::number(nonce)+'|'+(session->data().message(FullMsgId(peer,id)) ? "0" : "1"));
            });
            const auto item=session->data().message(FullMsgId(peer,id));
            const auto isolated=item && Ui::Text::String(st::messageTextStyle,item->originalText(),Ui::ItemTextDefaultOptions()).isIsolatedEmoji();
            publish("PG:SEND_ACCEPTED:"+QByteArray::number(nonce)+'|'+QByteArray::number(SerializePeerId(peer))+'|'+QByteArray::number(id.bare)+'|'+(item && !item->media() && !isolated ? "1" : "0"));
            if(*flushHistory) (*flushHistory)();
            QTimer::singleShot(0,widget,[flushHistory] {if(*flushHistory) (*flushHistory)();});
            return;
        }
        if (line.startsWith("send:") && *selected && Data::CanSendTexts(*selected)) {
            auto message=Api::MessageToSend(Api::SendAction(controller->session().data().history(*selected)));
            message.textWithTags.text=QString::fromUtf8(QByteArray::fromHex(line.mid(5)));
            if (!message.textWithTags.text.trimmed().isEmpty()) {
                controller->session().api().sendMessage(std::move(message));
                publish("PG:SEND_OK");
            }
            return;
        }
        if (line.startsWith("menu:")) {
            const auto action=line.mid(5);
            if(action=="night" || action=="night_confirm") {
                if(Window::Theme::Background()->editingTheme()) {
                    restore(widget);controller->show(Ui::MakeInformBox(tr::lng_theme_editor_cant_change_theme()));
                } else if(action=="night" && !Window::Theme::Background()->nightModeChangeAllowed()) {
                    const auto warning=tr::lng_settings_auto_night_warning(tr::now).toUtf8().toHex()+'\t'+tr::lng_settings_auto_night_disable(tr::now).toUtf8().toHex()+'\t'+tr::lng_cancel(tr::now).toUtf8().toHex();
                    publish("PG:NIGHT_WARNING:"+warning.toHex());
                } else {
                    if(action=="night_confirm") { Core::App().settings().setSystemDarkModeEnabled(false);Core::App().saveSettingsDelayed(); }
                    Window::Theme::ToggleNightMode();Window::Theme::KeepApplied();
                }
                publish("PG:ACTION_OK");return;
            }
            restore(widget);
            if(action=="wallet") Wallet::ShowWallet(&controller->session());
            else if(action=="news") controller->openNews();
            else if(action=="add_account") controller->session().domain().addActivated(MTP::Environment::Production);
            else if(action=="group") controller->showNewGroup();
            else if(action=="channel") controller->showNewChannel();
            else if(action=="contacts") controller->show(PrepareContactsBox(controller));
            else if(action=="calls") Calls::ShowCallsBox(controller);
            else if(action=="profile") controller->showSection(Info::Stories::MakeMyProfile(controller->session().user()));
            return;
        }
        if(line.startsWith("settings:")) {
            const auto action=line.mid(9);
            restore(widget);
            if(action=="edit_profile") controller->showSettings(Settings::InformationId());
            else if(action=="logout") controller->window().showLogoutOptions();
            else if(action=="add_account") {
                Core::App().setActivePrimaryWindow(&controller->window());
                Core::App().domain().addActivated(MTP::Environment{});
            }
            else if(action=="profile") controller->showSection(Info::Stories::MakeMyProfile(controller->session().user()));
            else if(action=="notifications") controller->showSettings(Settings::NotificationsId());
            else if(action=="privacy") controller->showSettings(Settings::PrivacySecurityId());
            else if(action=="chat") controller->showSettings(Settings::ChatId());
            else if(action=="folders") controller->showSettings(Settings::FoldersId());
            else if(action=="advanced") controller->showSettings(Settings::AdvancedId());
            else if(action=="calls") controller->showSettings(Settings::CallsId());
            else if(action=="premium") controller->showSettings(Settings::PremiumId());
            else if(action=="credits") controller->showSettings(Settings::CreditsId());
            else if(action=="business") controller->showSettings(Settings::BusinessId());
            else if(action=="power") controller->show(Box(Settings::PowerSavingBox,PowerSaving::Flags()));
            else if(action=="language") *languageGuard=LanguageBox::Show(controller);
            else if(action=="gift") Ui::ChooseStarGiftRecipient(controller);
            else if(action=="faq") Settings::OpenFaq(controller);
            else if(action=="features") Settings::OpenFeatures(controller);
            else if(action=="support") Settings::OpenAskQuestionConfirm(controller);
            return;
        }
        if (line == "settings") {
            restore(widget);
            controller->showSettings();
            return;
        }
        if(line=="history:older" && *selected) {
            *historyLimit=std::min(*historyLimit+60,1200);
            historyLife->destroy();
            Data::HistoryMessagesViewer(controller->session().data().history(*selected),Data::MaxMessagePosition,*historyLimit,0)
            | rpl::on_next([=](const Data::MessagesSlice &slice) {
                *messageIds=slice.ids;
                if(*flushHistory) (*flushHistory)();
            },*historyLife);
            return;
        }
        if (!line.startsWith("open:")) return;
        auto ok = false;
        const auto id = line.mid(5).toULongLong(&ok);
        if (!ok) return;
        const auto peer=controller->session().data().peerLoaded(DeserializePeerId(id));
        if(!peer) return;
        if(*selected) controller->session().sendProgressManager().cancelTyping(controller->session().data().history(*selected));
        rounds->clear();
        *selected=peer;
        historyLife->destroy();
        *historyLimit=60;
        messageIds->clear();
        Data::HistoryMessagesViewer(controller->session().data().history(peer),Data::MaxMessagePosition,60,0)
        | rpl::on_next([=](const Data::MessagesSlice &slice) {
            *messageIds=slice.ids;
            if(*flushHistory) (*flushHistory)();
        },*historyLife);
    });
    const auto timer = new QTimer(widget);
    const auto previous = std::make_shared<QByteArray>();
    const auto previousMenu=std::make_shared<QByteArray>();
    const auto previousPalette=std::make_shared<QByteArray>();
    const auto previousNight=std::make_shared<int>(-1);
    const auto previousSettings=std::make_shared<QByteArray>();
    const auto previousProfile=std::make_shared<QByteArray>();
    const auto previousChatState=std::make_shared<QByteArray>();
    const auto previousFilters=std::make_shared<QByteArray>();
    const auto previousHistory=std::make_shared<QByteArray>();
    const auto pictures=std::make_shared<std::map<quint64,Ui::PeerUserpicView>>();
    const auto avatarCache=std::make_shared<std::map<std::pair<quint64,int>,std::pair<InMemoryKey,QByteArray>>>();
    const auto avatar=[=](PeerData *peer,int size) {
        const auto id=SerializePeerId(peer->id);
        auto &view=(*pictures)[id];
        const auto key=peer->userpicUniqueKey(view);
        const auto found=avatarCache->find({id,size});
        if(found!=avatarCache->end() && found->second.first==key) return found->second.second;
        auto image=QImage(QSize(size*2,size*2),QImage::Format_ARGB32_Premultiplied);
        image.setDevicePixelRatio(2.);
        image.fill(Qt::transparent);
        {
            auto painter=QPainter(&image);
            peer->paintUserpic(painter,view,0,0,size);
        }
        if(peer->isSelf() && size==46) image=Ui::EmptyUserpic::GenerateSavedMessages(size*2);
        QByteArray png;
        auto buffer=QBuffer(&png);
        buffer.open(QIODevice::WriteOnly);
        image.save(&buffer,"PNG",1);
        auto hex=png.toHex();
        (*avatarCache)[{id,size}]={key,hex};
        return hex;
    };
    *flushHistory=[=] {
        if (*selected) {
            const auto history=controller->session().data().history(*selected);
            const auto canSend=Data::CanSendTexts(*selected);
            const auto mute=history->muted() ? tr::lng_channel_unmute(tr::now,tr::upper) : tr::lng_channel_mute(tr::now,tr::upper);
            const auto state=QByteArray::number(SerializePeerId((*selected)->id))+'|'+QByteArray::number(canSend ? 1 : 0)+'|'+QByteArray::number((*selected)->isBroadcast() ? 1 : 0)+'|'+mute.toUtf8().toHex();
            if(state!=*previousChatState) {*previousChatState=state;publish("PG:CHAT_STATE:"+state);}
            QByteArray messages=QByteArray::number(SerializePeerId((*selected)->id)) + '\n';
            for (const auto id : *messageIds) {
                    const auto item=controller->session().data().message(id);
                    if (!item) continue;
                    const auto content=item->notificationText();
                    auto spoiler=false;
                    for (const auto &entity : content.entities) {
                        if (entity.type()==EntityType::Spoiler) spoiler=true;
                    }
                    const auto text=content.text;
                    messages += QByteArray::number(item->id.bare) + '\t';
                    messages += QByteArray::number(outgoing(item) ? 1 : 0) + '\t';
                    messages += QDateTime::fromSecsSinceEpoch(item->date()).toString("HH:mm").toUtf8().toHex() + '\t';
                    messages += text.toUtf8().toHex() + '\t' + (spoiler ? "1" : "0");
                    const auto media=item->media();
                    const auto document=media ? media->document() : nullptr;
                    if (document && document->isVoiceMessage() && document->voice()) {
                        QByteArray waveform;
                        for (const auto amplitude : document->voice()->waveform) {
                            waveform.append(char(std::clamp(int(amplitude),0,31)));
                        }
                        const auto player=Media::Player::instance();
                        const auto state=player->getState(AudioMsgId::Type::Voice);
                        const auto active=(state.id.contextId()==item->fullId());
                        const auto progress=active && state.length>0 ? (state.position*1000/state.length) : 0;
                        messages += "\t1\t" + waveform.toHex() + '\t' + QByteArray::number(document->duration());
                        messages += '\t' + QByteArray::number(active && player->isPlaying(AudioMsgId::Type::Voice) ? 1 : 0);
                        messages += '\t' + QByteArray::number(progress);
                    } else {
                        messages += "\t0";
                    }
                    const auto sender=item->displayFrom();
                    const auto eligible=!item->isService() && !item->isEmpty()
                        && !item->isSponsored() && !item->isPostHidingAuthor()
                        && !item->isGuestChatBotMessage() && !item->isEphemeral()
                        && !item->inlineReplyMarkup() && sender;
                    messages += '\t' + QByteArray::number(item->date());
                    messages += '\t' + QByteArray::number(sender ? SerializePeerId(sender->id) : 0);
                    messages += '\t' + QByteArray::number(item->Get<HistoryMessageForwarded>() ? 1 : 0);
                    messages += '\t' + QByteArray::number(eligible ? 1 : 0);
                    messages += '\t' + QByteArray::number(QDateTime::fromSecsSinceEpoch(item->date()).date().toJulianDay());
                    messages += '\t' + QByteArray::number(item->topicRootId().bare);
                    const auto round=document && document->isVideoMessage();
                    messages += '\t' + QByteArray::number(round ? 1 : 0);
                    if(round) {
                        messages += '\t' + QByteArray::number(document->duration());

                    }
                    const auto receipt=item->hasFailed() ? 4 : item->isSending() ? 1 : item->unread(item->history()) ? 2 : 3;
                    messages += '\t' + QByteArray::number(receipt);
                    auto status=QString();
                    if(document && document->isVoiceMessage()) {
                        const auto player=Media::Player::instance();
                        const auto state=player->getState(AudioMsgId::Type::Voice);
                        const auto active=(state.id.contextId()==item->fullId());
                        const auto position=active && state.length>0 ? (document->duration()*state.position/state.length) : 0;
                        status=active && (player->isPlaying(AudioMsgId::Type::Voice) || (position>0 && position<document->duration()))
                            ? Ui::FormatPlayedText(position/1000,document->duration()/1000)
                            : Ui::FormatDurationAndSizeText(document->duration()/1000,document->size);
                    }
                    const auto activeRound=document && document->isVideoMessage()
                        ? Media::Player::instance()->roundVideoStreamed(item) : nullptr;
                    if(document && document->isVideoMessage()) {
                        auto duration=document->duration()/1000;
                        if(activeRound) {
                            const auto state=activeRound->player().prepareLegacyState();
                            if(state.length && state.frequency>0) {
                                auto position=int64(0);
                                if(Media::Player::IsStoppedAtEnd(state.state)) position=state.length;
                                else if(!Media::Player::IsStoppedOrStopping(state.state)) position=state.position;
                                duration=(state.length-position)/state.frequency+1;
                            }
                        }
                        status=Ui::FormatDurationText(duration);
                    }
                    messages += '\t' + status.toUtf8().toHex();
                    messages += '\t' + QByteArray::number(activeRound ? 1 : 0);
                    auto roundProgress=0.;
                    auto roundPlaying=false;
                    if(activeRound) {
                        const auto state=activeRound->player().prepareLegacyState();
                        if(state.length>0) roundProgress=std::clamp(double(state.position)/state.length,0.,1.);
                        roundPlaying=Media::Player::instance()->isPlaying(AudioMsgId::Type::Voice);
                    }
                    messages += '\t'+QByteArray::number(roundProgress,'f',6)+'\t'+QByteArray::number(roundPlaying ? 1 : 0);
                    messages += '\n';
            }
            if (messages != *previousHistory) {
                *previousHistory=messages;
                publish("PG:HISTORY:" + messages.toHex());
            }
        }
    };
    *flushUi=[=] {
        QByteArray menu;
        const auto entry=[&](const char *id,const QString &text) {menu+=QByteArray(id)+'\t'+text.toUtf8().toHex()+'\n';};
        entry("profile",tr::lng_menu_my_profile(tr::now));
        entry("group",tr::lng_create_group_title(tr::now));
        entry("channel",tr::lng_create_channel_title(tr::now));
        entry("contacts",tr::lng_menu_contacts(tr::now));
        entry("calls",tr::lng_menu_calls(tr::now));
        entry("saved",tr::lng_saved_messages(tr::now));
        if(controller->session().appConfig().walletAvailable()) entry("wallet",tr::lng_wallet_menu(tr::now));
        if(Api::NewsAvailable(&controller->session())) entry("news",tr::lng_menu_news(tr::now));
        entry("settings",tr::lng_menu_settings(tr::now));
        entry("night",tr::lng_menu_night_mode(tr::now));
        if(menu!=*previousMenu) {*previousMenu=menu;publish("PG:MENU:"+menu.toHex());}
        const auto night=Window::Theme::IsNightMode() ? 1 : 0;
        if(night!=*previousNight) {*previousNight=night;publish(night ? "PG:NIGHT:1" : "PG:NIGHT:0");}
        QByteArray palette;
        const auto color=[&](unsigned from,const QColor &to) { if(!palette.isEmpty()) palette+=',';palette+=QByteArray::number(from,16)+'='+QByteArray::number(to.rgb()&0xffffff,16); };
        color(0x2b5279,st::dialogsBgActive->c);
        color(0x4082bc,st::dialogsUnreadBg->c);
        color(0x708499,st::dialogsTextFg->c);
        color(0x6d7883,st::windowSubTextFg->c);
        color(0x17212b,st::windowBg->c);
        color(0xf5f5f5,st::windowFg->c);
        color(0xf5f5f6,st::historyTextOutFg->c);
        color(0xf5f5f7,st::historyTextInFg->c);
        color(0xf5f5f8,st::historyComposeAreaFg->c);
        color(0x17212c,st::historyComposeAreaBg->c);
        color(0x6d7884,st::placeholderFg->c);
        color(0x7da8d4,st::msgInDateFg->c);
        color(0xf5f5f9,st::dialogsNameFgActive->c);
        color(0xf5f5fa,st::dialogsTextFgActive->c);
        color(0xf5f5fb,st::dialogsNameFg->c);
        color(0x70849a,st::dialogsDateFg->c);
        color(0xf5f5fc,st::dialogsDateFgActive->c);
        color(0x4082bd,st::dialogsUnreadBgActive->c);
        color(0xfffff1,st::dialogsUnreadFg->c);
        color(0xfffff2,st::dialogsUnreadFgActive->c);
        color(0x17212d,st::boxBg->c);
        color(0xf5f5fd,st::boxTextFg->c);
        color(0xffffff,st::windowFg->c);
        color(0x202b36,st::windowBgOver->c);
        color(0x242f3d,st::filterInputInactiveBg->c);
        color(0x6ab3f3,st::windowActiveTextFg->c);
        color(0x72879b,st::dialogsMenuIconFg->c);
        color(0x6c7883,st::menuIconFg->c);
        color(0xe85a5a,st::attentionButtonFg->c);
        color(0x101921,st::boxDividerBg->c);
        color(0x233141,st::windowBgRipple->c);
        color(0x233142,st::dialogsRippleBg->c);
        color(0x2095d0,st::activeButtonBgRipple->c);
        color(0x6ab3f4,st::dialogsSentIconFg->c);
        color(0x6ab3f5,st::dialogsSendingIconFg->c);
        color(0x2b5278,st::msgOutBg->c);
        color(0x182533,st::msgInBg->c);
        color(0x7da8d3,st::msgOutDateFg->c);
        color(0x5288b8,st::msgFileOutBg->c);
        color(0x576673,st::titleButtonFg->c);
        color(0x576674,st::titleButtonFgActive->c);
        color(0x242f3e,st::titleBgActive->c);
        color(0x242f3f,st::titleBg->c);
        color(0x2b3948,st::titleButtonBgOver->c);
        color(0x0e1622,st::sideBarBg->c);
        color(0x8393a3,st::sideBarIconFg->c);
        color(0x5eb5f7,st::sideBarIconFgActive->c);
        color(0x768c9e,st::sideBarTextFg->c);
        color(0x6ab3f8,st::sideBarTextFgActive->c);
        color(0x17212e,st::sideBarBgActive->c);
        color(0x233143,st::sideBarBgRipple->c);
        color(0x6ab3f6,st::lightButtonFg->c);
        color(0x6ab3f7,st::historyOutIconFg->c);
        color(0x7da8d5,st::historySendingOutIconFg->c);
        color(0xfffff3,st::msgServiceFg->c);
        color(0xfffff4,st::windowFgActive->c);
        color(0x5288ba,st::windowBgActive->c);
        const auto service=st::msgServiceBg->c;
        palette+=",1e2c3b="+QByteArray::number((uint64(service.rgb()&0xffffff)<<8)|service.alpha(),16);
        color(0x0e1621,Window::Theme::Background()->colorForFill().value_or(st::windowBg->c));
        if(palette!=*previousPalette) {*backgroundWasSolid=false;*backgroundRequest=Ui::CacheBackgroundRequest();avatarCache->clear();*previousPalette=palette;publish("PG:PALETTE:"+palette);publishEmoji();}
        QByteArray settings;
        const auto setting=[&](const char *id,const QString &text) {settings+=QByteArray(id)+'\t'+text.toUtf8().toHex()+'\n';};
        setting("loading",tr::lng_contacts_loading(tr::now));
        setting("search",tr::lng_dlg_filter(tr::now));
        setting("empty_history",tr::lng_willbe_history(tr::now));
        setting("folders_title",tr::lng_filters_title(tr::now));
        setting("filters_about",tr::lng_filters_about(tr::now));
        setting("filters_subtitle",tr::lng_filters_subtitle(tr::now));
        setting("filters_create",tr::lng_filters_create(tr::now));
        setting("filters_recommended",tr::lng_filters_recommended(tr::now));
        setting("archive",tr::lng_archived_name(tr::now));
        setting("title",tr::lng_menu_settings(tr::now));
        if(Core::App().domain().accounts().size()<Core::App().domain().maxAccounts()) setting("add_account",tr::lng_menu_add_account(tr::now));
        if(!controller->session().supportMode()) setting("edit_profile",tr::lng_settings_information(tr::now));
        setting("logout",tr::lng_settings_logout(tr::now));
        setting("profile",tr::lng_settings_my_account(tr::now));
        setting("notifications",tr::lng_settings_section_notify(tr::now));
        setting("privacy",tr::lng_settings_section_privacy(tr::now));
        setting("chat",tr::lng_settings_section_chat_settings(tr::now));
        setting("folders",tr::lng_settings_section_filters(tr::now));
        setting("advanced",tr::lng_settings_advanced(tr::now));
        setting("calls",tr::lng_settings_section_devices(tr::now));
        setting("power",tr::lng_settings_power_menu(tr::now));
        setting("language",tr::lng_settings_language(tr::now));
        setting("premium",tr::lng_premium_summary_title(tr::now));
        setting("credits",tr::lng_settings_credits(tr::now));
        setting("business",tr::lng_business_title(tr::now));
        setting("gift",tr::lng_settings_gift_premium(tr::now));
        setting("faq",tr::lng_settings_faq(tr::now));
        setting("features",tr::lng_settings_features(tr::now));
        setting("support",tr::lng_settings_ask_question(tr::now));
        if(settings!=*previousSettings) {*previousSettings=settings;publish("PG:SETTINGS:"+settings.toHex());}
        const auto self=controller->session().user();
        const auto profile=self->name().toUtf8().toHex() + '\t' + avatar(self,48)
            + '\t' + tr::lng_menu_set_status(tr::now).toUtf8().toHex()
            + '\t' + (controller->session().settings().phoneNumberHidden() ? QString() : Ui::FormatPhone(self->phone())).toUtf8().toHex()
            + '\t' + (self->username().isEmpty() ? QString() : (u"@"_q+self->username())).toUtf8().toHex();
        if (profile!=*previousProfile) {
            *previousProfile=profile;
            publish("PG:PROFILE:"+profile.toHex());
        }
        QByteArray filters;
        for(const auto &filter : controller->session().data().chatsFilters().list()) {
            const auto list=filter.id() ? controller->session().data().chatsFilters().chatsList(filter.id()) : controller->session().data().chatsList();
            const auto state=list->unreadState();
            const auto count=state.chats+state.marks-(Core::App().settings().includeMutedCounterFolders() ? 0 : (state.chatsMuted+state.marksMuted));
            filters+=QByteArray::number(filter.id())+'\t'+(filter.id() ? filter.titleText().text : tr::lng_filters_all(tr::now)).toUtf8().toHex()+'\t'+QByteArray::number(int(filter.id() ? Ui::ComputeFilterIcon(filter) : Ui::FilterIcon::All))+'\t'+QByteArray::number(count)+'\n';
        }
        if(filters!=*previousFilters) {*previousFilters=filters;publish("PG:FILTERS:"+filters.toHex());}
        QByteArray payload;
        for (const auto row : *currentList()->indexed()) {
            const auto key = row->key();
            const auto peer = key.peer();
            if (const auto folder=key.folder()) {
                folder->validateListEntryCache();
                auto image=QImage(QSize(92,92),QImage::Format_ARGB32_Premultiplied);
                image.setDevicePixelRatio(2.);
                image.fill(Qt::transparent);
                {
                    auto painter=QPainter(&image);
                    folder->paintUserpic(painter,0,0,46);
                }
                QByteArray png;
                auto buffer=QBuffer(&png);
                buffer.open(QIODevice::WriteOnly);
                image.save(&buffer,"PNG",1);
                payload += "0\t" + folder->chatListName().toUtf8().toHex() + '\t';
                payload += folder->listEntryCache().toString().toUtf8().toHex() + '\t';
                payload += QByteArray::number(folder->chatListUnreadState().messages) + '\t' + png.toHex() + "\t0\n";
                continue;
            }
            if (!peer) continue;
            const auto entry = key.entry();
            const auto message = entry->chatListMessage();
            payload += QByteArray::number(SerializePeerId(peer->id)) + '\t';
            payload += (peer->isSelf() ? tr::lng_saved_messages(tr::now) : entry->chatListName()).toUtf8().toHex() + '\t';
            payload += (message ? message->notificationText().text.toUtf8().toHex() : QByteArray()) + '\t';
            payload += QByteArray::number(entry->chatListUnreadState().messages) + '\t';
            const auto date=entry->chatListTimestampText(message ? message->date() : 0,crl::now());
            const auto receipt=!message || !message->needCheck() ? 0 : (message->isSending() || message->hasFailed()) ? 1 : message->unread(message->history()) ? 2 : 3;
            payload += avatar(peer,46) + '\t' + (peer->isSelf() ? "1" : "0");
            payload += '\t' + (message ? date.text.toUtf8().toHex() : QByteArray()) + '\t' + QByteArray::number(message ? date.width : 0) + '\t' + QByteArray::number(receipt) + '\n';
        }
        if(!backgroundSize->isEmpty() && !*backgroundPending) {
            const auto request=controller->defaultChatTheme()->cacheBackgroundRequest(*backgroundSize);
            if(controller->defaultChatTheme()->background().colorForFill) {
                if(!*backgroundWasSolid) { *backgroundWasSolid=true;*backgroundRequest={};publish("PG:BACKGROUND:"); }
            } else if(request && *backgroundRequest!=request) {
                *backgroundWasSolid=false;
                *backgroundRequest=request;
                *backgroundPending=true;
                const auto weak=QPointer<QWidget>(widget);
                crl::async([=] {
                    const auto cached=Ui::CacheBackground(request);
                    auto image=QImage(request.area*style::DevicePixelRatio(),QImage::Format_ARGB32_Premultiplied);
                    image.setDevicePixelRatio(style::DevicePixelRatio());
                    image.fill(Qt::transparent);
                    { auto painter=QPainter(&image);painter.drawImage(cached.x,cached.y,cached.image); }
                    QByteArray png;
                    auto buffer=QBuffer(&png);
                    buffer.open(QIODevice::WriteOnly);
                    image.save(&buffer,"PNG",1);
                    crl::on_main([=] {
                        if(!weak) return;
                        *backgroundPending=false;
                        if(*backgroundRequest==request) publish("PG:BACKGROUND:"+png.toHex());
                    });
                });
            }
        }
        if(*flushHistory) (*flushHistory)();
        if (payload != *previous || *forceDialogs) {
            *forceDialogs=false;
            *previous = payload;
            publish("PG:CHATS:" + payload.toHex());
        }
        const auto list=currentList();
        if(!*dialogsReady && (!list->indexed()->empty() || list->loaded())) {
            *dialogsReady=true;
            publish("PG:DIALOGS_READY");
        }
    };
    QObject::connect(timer,&QTimer::timeout,widget,[flushUi] {if(*flushUi) (*flushUi)();});
    const auto frames=new QTimer(widget);
    QObject::connect(frames,&QTimer::timeout,widget,[=] {
        if(!*selected) return;
        std::erase_if(*rounds,[=](const auto &entry) {
            return crl::now()-entry.second->lastVisible>1000
                && !Media::Player::instance()->roundVideoStreamed(controller->session().data().message(entry.second->itemId));
        });
        for(auto &[id,state] : *rounds) {
            if(!state->reader.valid() && state->media->loaded()) {
                state->reader=Media::Clip::MakeReader(state->media->owner()->location(),state->media->bytes(),[](Media::Clip::Notification) {});
            }
            auto image=QImage();
            const auto item=controller->session().data().message(state->itemId);
            const auto active=item ? Media::Player::instance()->roundVideoStreamed(item) : nullptr;
            if(state->inFlight) {
                if(crl::now()-state->lastVisible>250 && active) {
                    active->markFrameShown();
                    state->inFlight=false;
                } else {continue;}
            }
            if(active) {
                image=active->frame(Media::Streaming::FrameRequest {
                    .outer=QSize(st::maxVideoMessageSize,st::maxVideoMessageSize)*style::DevicePixelRatio(),
                    .mask=Images::EllipseMask(QSize(st::maxVideoMessageSize,st::maxVideoMessageSize)),
                    .blurredBackground=true,
                });
            } else {
                const auto player=Media::Player::instance();
                const auto track=player->getState(AudioMsgId::Type::Voice);
                if(player->current(AudioMsgId::Type::Voice).contextId()==state->itemId && !Media::Player::IsStoppedOrStopping(track.state)) continue;
                if(!state->reader.valid() || !state->reader->ready()) continue;
                const auto request=Media::Clip::FrameRequest {
                    .frame=QSize(st::maxVideoMessageSize,st::maxVideoMessageSize),
                    .outer=QSize(st::maxVideoMessageSize,st::maxVideoMessageSize),
                    .factor=1,
                    .radius=ImageRoundRadius::Ellipse,
                };
                if(!state->reader->started()) state->reader->start(request);
                image=state->reader->frameInfo(request,crl::now()).image;
            }
            if(image.isNull()) continue;
            QByteArray png;
            auto buffer=QBuffer(&png);
            buffer.open(QIODevice::WriteOnly);
            image.save(&buffer,"PNG",1);
            if(png==state->previous) {
                if(active) active->markFrameShown();
                else state->reader->moveToNextFrame();
                continue;
            }
            state->previous=png;
            state->serial=++*frameSerial;
            state->inFlight=true;
            state->activeFrame=(active!=nullptr);
            publish("PG:ROUND:"+QByteArray::number(SerializePeerId((*selected)->id))+':'+QByteArray::number(id)+':'+QByteArray::number(state->serial)+':'+png.toHex());
        }
    });
    frames->start(16);
    timer->start(100);
}
}
