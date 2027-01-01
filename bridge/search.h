#pragma once
#include "dialogs/dialogs_widget.h"
#include "storage/storage_account.h"
#include "portal_search_categories.h"
#include "dialogs/dialogs_key.h"
#include "dialogs/ui/chat_search_in.h"
#include "data/components/sponsored_messages.h"
namespace PortalBridge {
class Search {
public:
    Search(QWidget *parent,Window::SessionController *controller,Dialogs::Widget *widget) : _controller(controller),_widget(widget),_categories(parent,controller) {}
    quint64 epoch() const {return _epoch;}
    int filter() const {return _filter;}
    bool archive() const {return _archive;}
    void ready(bool value) {
        if(!value || _ready) return;
        _ready=true;
        if(!_pending.isEmpty()) handle(base::take(_pending));
    }
    bool permits(quint64 peer,qint64 message) const {return _active && _messages.contains({peer,message});}
    bool handle(const QByteArray &line) {
        if(line.startsWith("search:")) {
            if(!_ready) {if(line.size()<=2048) _pending=line;return true;}
            const auto parts=line.mid(7).split('|');if((parts.size()!=6 && parts.size()!=7) || !_widget) return true;
            auto valid=false;const auto epoch=parts[0].toULongLong(&valid);if(!valid) return true;
            const auto queryBytes=QByteArray::fromHex(parts[1]);if(queryBytes.size()>512 || queryBytes.toHex()!=parts[1].toLower()) return true;
            const auto query=QString::fromUtf8(queryBytes);if(query.toUtf8()!=queryBytes) return true;
            const auto id=parts[2].toULongLong(&valid);if(!valid) return true;
            const auto tab=parts[3].toInt(&valid);if(!valid || (tab!=0 && tab!=2 && tab!=3 && tab!=4)) return true;
            const auto filter=parts[4].toInt(&valid);if(!valid || filter<0 || filter>3 || (parts[5]!="0" && parts[5]!="1")) return true;
            const auto category=parts.size()==7 ? parts[6].toInt(&valid) : 0;
            if((parts.size()==7 && !valid) || category<0 || category>10 || (category && (id || tab!=0))) return true;
            auto state=Dialogs::SearchState();state.query=query;
            if(id) {const auto peer=_controller->session().data().peerLoaded(DeserializePeerId(id));if(!peer) return true;state.inChat=_controller->session().data().history(peer);}
            if(tab==2 && !id) return true;
            state.tab=Dialogs::ChatSearchTab(tab);state.filter=Dialogs::ChatTypeFilter(filter);state.fromArchive=parts[5]=="1";
            _filter=filter;_archive=state.fromArchive;
            _epoch=epoch;_query=query;_previous.clear();_sponsored.clear();_messages.clear();
            _category=category;_categories.set(category,query,epoch);
            _state=state;
            if(!category) _widget->portalSearchApply(std::move(state));
            _active=!query.isEmpty() || id || tab!=0 || category;return true;
        }
        if(line.startsWith("search_chosen:")) {
            if(_active && line.mid(14)==QByteArray::number(_epoch)) _controller->session().local().saveRecentSearchHashtags(_query);
            return true;
        }
        if(line.startsWith("search_download:")) {
            const auto parts=line.mid(16).split('|');auto valid=false;
            if(parts.size()==3 && parts[0]==QByteArray::number(_epoch) && _category==6) {const auto peer=parts[1].toULongLong(&valid);if(!valid) return true;const auto id=parts[2].toLongLong(&valid);if(valid) _categories.openDownload(peer,id);}
            return true;
        }
        if(line.startsWith("search_posts:")) {
            const auto parts=line.mid(13).split('|');auto valid=false;
            if(parts.size()==2 && parts[0]==QByteArray::number(_epoch) && _category==3) {const auto price=parts[1].toInt(&valid);if(valid) _categories.activatePosts(price);}
            return true;
        }
        if(line.startsWith("search_more:")) {if(line.mid(12)==QByteArray::number(_epoch) && _active) {if(_category) _categories.more();else _widget->portalSearchMore();}return true;}
        if(line.startsWith("search_view:") || line.startsWith("search_click:")) {
            const auto click=line.startsWith("search_click:");const auto parts=line.mid(click ? 13 : 12).split('|');
            if(parts.size()==2 && parts[0]==QByteArray::number(_epoch) && _sponsored.contains(parts[1])) {
                const auto random=QByteArray::fromHex(parts[1]);
                if(click) _controller->session().sponsoredMessages().clicked(random,false,false);
                else _controller->session().sponsoredMessages().view(random);
            }
            return true;
        }
        return false;
    }
    void flush(Fn<QByteArray(PeerData*)> avatar) {
        if(!_active || !_widget) return;
        if(!_category && !_query.isEmpty() && _widget->portalSearchQuery().isEmpty()) _widget->portalSearchApply(_state);
        auto seen=base::flat_set<quint64>();
        const auto picture=[&](PeerData *peer) {return seen.emplace(SerializePeerId(peer->id)).second ? avatar(peer) : QByteArray("=");};
        const auto rows=_category ? _categories.rows(picture) : _widget->portalSearchRows(picture);
        _messages.clear();_sponsored.clear();
        for(const auto &row:rows.split('\n')) {
            const auto fields=row.split('\t');if(fields.size()!=9) continue;
            if(fields[0]=="4") _sponsored.emplace(fields[7]);
            if(fields[0]=="2" || fields[0]=="3") _messages.emplace(fields[1].toULongLong(),fields[2].toLongLong());
        }
        const auto payload=QByteArray::number(_epoch)+'|'+QByteArray::number(_category ? _categories.loading() : _widget->portalSearchLoading())+'|'+QByteArray::number(_category ? _categories.full() : _widget->portalSearchFull())+'|'+_query.toUtf8().toHex()+'|'+rows.toHex();
        if(payload!=_previous) {publish("PG:SEARCH:"+payload);_previous=payload;}
    }
private:
    Window::SessionController *_controller=nullptr;
    Dialogs::Widget *_widget=nullptr;
    SearchCategories _categories;
    int _category=0;
    quint64 _epoch=0;
    QString _query;
    Dialogs::SearchState _state;
    bool _active=false;
    bool _ready=false;
    bool _archive=true;
    int _filter=0;
    QByteArray _pending;
    QByteArray _previous;
    base::flat_set<QByteArray> _sponsored;
    base::flat_set<std::pair<quint64,qint64>> _messages;
};
}
