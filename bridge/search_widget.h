#pragma once
namespace Dialogs {
QByteArray Widget::portalSearchRows(Fn<QByteArray(PeerData*)> avatar) const {
    return _childList ? _childList->portalSearchRows(std::move(avatar)) : _inner->portalSearchRows(std::move(avatar));
}
QString Widget::portalSearchQuery() const {return _childList ? _childList->portalSearchQuery() : _searchState.query;}
void Widget::portalSearchApply(SearchState state) {
    if(state.tab==ChatSearchTab::Archive) {
        const auto folder=session().data().folder(Data::Folder::kId);
        if(_openedFolder!=folder) controller()->openFolder(folder);
        state.inChat=folder;
        if(_subsectionTopBar) _subsectionTopBar->toggleSearch(true,anim::type::instant);
    }
    if(!state.inChat && state.tab==ChatSearchTab::MyMessages && (_childList || _openedForum || _openedFolder || _openedCommunity)) {
        if(_openedCommunity) controller()->closeCommunity();
        searchMessages({});
    }
    if(_suggestions) _suggestions->portalSearchChats();
    setSearchQuery(state.query);
    applySearchState(std::move(state));
    searchRequested(SearchRequestDelay::Delayed);
}
void Widget::portalSearchMore() {if(_childList) _childList->portalSearchMore();else searchMore();}
bool Widget::portalSearchLoading() const {return _childList ? _childList->portalSearchLoading() : (_searchTimer.isActive() || _searchProcess.requestId || _postsProcess.requestId || _historiesRequest);}
bool Widget::portalSearchFull() const {return _childList ? _childList->portalSearchFull() : (_searchState.tab==ChatSearchTab::PublicPosts ? _postsProcess.full : _searchProcess.full);}
}
