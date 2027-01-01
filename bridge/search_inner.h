#pragma once
#include "data/components/sponsored_messages.h"
#include <QtCore/QDateTime>
namespace Dialogs {
QByteArray InnerWidget::portalSearchRows(Fn<QByteArray(PeerData*)> avatar) const {
    auto rows=QByteArray();
    const auto text=[](const QString &value) {return value.toUtf8().toHex();};
    const auto add=[&](int kind,PeerData *peer,HistoryItem *item,QString preview,QByteArray token=QByteArray(),QString extra=QString()) {
        if(!peer) return;
        auto dateCache=DateTextCache();
        const auto date=item ? ResolveDateText(dateCache,item->date(),crl::now()).text : QString();
        rows+=QByteArray::number(kind)+'\t'+QByteArray::number(SerializePeerId(peer->id))+'\t'+QByteArray::number(item ? item->id.bare : 0)+'\t'
            +text(peer->isSelf() ? tr::lng_saved_messages(tr::now) : peer->name())+'\t'+text(preview)+'\t'+avatar(peer)+'\t'
            +(item ? text(date) : QByteArray())+'\t'+token+'\t'+text(extra)+'\n';
    };
    const auto header=[&](QString title) {rows+="9\t0\t0\t"+text(title)+"\t\t\t\t\t\n";};
    for(const auto &result:_hashtagResults) rows+="5\t0\t0\t"+text(result->tag)+"\t\t\t\t\t\n";
    for(const auto &result:_filterResults) {
        const auto peer=result.key().peer();
        add(0,peer,nullptr,peer && !peer->username().isEmpty() ? u"@"_q+peer->username() : QString());
    }
    if(!_peerSearchResults.empty()) header(tr::lng_search_global_results(tr::now));
    for(const auto &result:_peerSearchResults) {
        const auto sponsored=result->sponsored.get();
        add(sponsored ? 4 : 1,result->peer,nullptr,u"@"_q+result->peer->username(),sponsored ? sponsored->data.randomId.toHex() : QByteArray(),
            sponsored ? sponsored->data.sponsorInfo.text+u"\n"_q+sponsored->data.additionalInfo.text : QString());
    }
    if(!_previewResults.empty()) {
        header(tr::lng_search_tab_public_posts(tr::now));
        for(const auto &row:_previewResults) {const auto item=row->item();add(3,item->history()->peer,item,item->notificationText().text);}
    }
    if(!_searchResults.empty()) {
        header(tr::lng_search_found_results(tr::now,lt_count,_searchedCount+_searchedMigratedCount));
        for(const auto &row:_searchResults) {const auto item=row->item();add(2,item->history()->peer,item,item->notificationText().text);}
    }
    return rows;
}
}
