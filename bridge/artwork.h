#pragma once
#include "history/view/history_view_element.h"
#include "history/view/media/history_view_media.h"
#include "history/view/media/history_view_media_unwrapped.h"
#include "ui/chat/chat_style.h"
#include "styles/style_chat.h"
#include <QtGui/QGuiApplication>
#include <cmath>
#include <cstring>

namespace PortalBridge {

class ArtworkDelegate final : public HistoryView::SimpleElementDelegate {
public:
    explicit ArtworkDelegate(not_null<Window::SessionController*> controller)
    : SimpleElementDelegate(controller,[] {}) {}
    HistoryView::Context elementContext() override {return HistoryView::Context::History;}
    bool elementAnimationsPaused() override {return false;}
};

class ArtworkAdapter final : public std::enable_shared_from_this<ArtworkAdapter> {
public:
    explicit ArtworkAdapter(not_null<Window::SessionController*> controller)
    : _controller(controller),_delegate(controller) {}

    void start(not_null<QWidget*> widget) {
        const auto timer=new QTimer(widget);
        timer->setTimerType(Qt::PreciseTimer);
        const auto weak=weak_from_this();
        QObject::connect(timer,&QTimer::timeout,widget,[weak] {
            if(const auto self=weak.lock()) self->paint();
        });
        _controller->session().data().itemViewRefreshRequest() | rpl::on_next([weak](auto item) {
            if(const auto self=weak.lock()) {
                const auto found=self->_frames.find(item->fullId());
                if(found==self->_frames.end()) return;
                const auto current=self->_controller->session().data().message(item->fullId());
                if(!current) return;
                auto previous=std::move(found->second.view);
                found->second.view=current->createView(&self->_delegate,previous.get());
                found->second.dirty=true;
            }
        },_lifetime);
        timer->start(16);
    }

    void request(not_null<HistoryItem*> item,int width,bool outgoing) {
        auto &frame=_frames[item->fullId()];
        if(!frame.view) frame.view=item->createView(&_delegate);
        frame.requested=crl::now();
        frame.width=std::clamp(width,64,512);
        frame.outgoing=outgoing;
    }

    void clear() {_frames.clear();}

private:
    struct Frame {
        std::unique_ptr<HistoryView::Element> view;
        QImage canvas;
        bool dirty=true;
        crl::time requested=0;
        int width=256;
        bool outgoing=false;
        HANDLE mapping=nullptr;
        void *pixels=nullptr;
        qsizetype capacity=0;
        QString name;
        ~Frame() {if(pixels) UnmapViewOfFile(pixels);if(mapping) CloseHandle(mapping);}
    };

    void paint() {
        const auto now=crl::now();
        const auto dpr=std::clamp(int(std::lround(QGuiApplication::instance() ? qApp->devicePixelRatio() : 1.0)),1,2);
        for(auto i=_frames.begin();i!=_frames.end();) {
            if(now-i->second.requested>1500 || !_controller->session().data().message(i->first)) {i=_frames.erase(i);continue;}
            auto &frame=(i++)->second;
            const auto view=frame.view.get();
            if(view->pendingResize() || !view->maxWidth()) view->initDimensions();
            const auto height=view->resizeGetHeight(frame.width);
            if(height<1) continue;
            const auto media=view->media();
            const auto unwrapped=dynamic_cast<HistoryView::UnwrappedMedia*>(media);
            const auto content=unwrapped ? unwrapped->portalContent() : nullptr;
            const auto logicalSize=content ? content->countCurrentSize(frame.width) : QSize();
            if(!media || logicalSize.width()<1 || logicalSize.height()<1 || logicalSize.width()>512 || logicalSize.height()>512) continue;
            const auto targetSize=logicalSize*dpr;
            if(frame.canvas.size()!=targetSize || frame.canvas.format()!=QImage::Format_ARGB32_Premultiplied) {
                frame.canvas=QImage(targetSize,QImage::Format_ARGB32_Premultiplied);
                frame.canvas.setDevicePixelRatio(double(dpr));
                frame.dirty=true;
            } else {
                frame.canvas.setDevicePixelRatio(double(dpr));
            }
            frame.canvas.fill(Qt::transparent);
            auto context=Ui::ChatPaintContext{.st=_controller->chatStyle()};
            context.outbg=frame.outgoing;
            context.now=now;
            context.viewport=context.area=context.clip=QRect(QPoint(),logicalSize);
            {
                auto painter=QPainter(&frame.canvas);
                content->draw(painter,context,QRect(QPoint(),logicalSize));
            }
            const auto bytes=frame.canvas.sizeInBytes();
            if(frame.capacity!=bytes || !frame.pixels) {
                if(frame.pixels) {UnmapViewOfFile(frame.pixels);frame.pixels=nullptr;}
                if(frame.mapping) {CloseHandle(frame.mapping);frame.mapping=nullptr;}
                frame.capacity=bytes;
                frame.name=u"Local\\PortalGramArt-%1-%2"_q.arg(GetCurrentProcessId()).arg(++_mappingSerial);
                frame.mapping=CreateFileMappingW(INVALID_HANDLE_VALUE,nullptr,PAGE_READWRITE,0,DWORD(bytes+64),reinterpret_cast<LPCWSTR>(frame.name.utf16()));
                if(!frame.mapping) continue;
                frame.pixels=MapViewOfFile(frame.mapping,FILE_MAP_WRITE,0,0,SIZE_T(bytes+64));
                if(!frame.pixels) continue;
                std::memset(frame.pixels,0,64);
                frame.dirty=true;
            }
            if(!frame.pixels) continue;
            auto *const dst=static_cast<char*>(frame.pixels)+64;
            if(!frame.dirty && std::memcmp(dst,frame.canvas.constBits(),size_t(bytes))==0) continue;
            frame.dirty=false;
            const auto sequence=static_cast<volatile LONG*>(frame.pixels);
            InterlockedIncrement(sequence);
            std::memcpy(dst,frame.canvas.constBits(),size_t(bytes));
            const auto serial=InterlockedIncrement(sequence);
            const auto id=view->data()->fullId();
            publish("PG:ARTWORK_SHARED:"+QByteArray::number(SerializePeerId(id.peer))+'|'+QByteArray::number(id.msg.bare)+'|'
                +QByteArray::number(frame.canvas.width())+'|'+QByteArray::number(frame.canvas.height())+'|'+frame.name.toUtf8()+'|'+QByteArray::number(serial)+'|'+QByteArray::number(dpr)+'|'+QByteArray::number(std::max(0,
                    std::min(st::largeEmojiSize+2*st::largeEmojiOutline,logicalSize.height())
                        +st::msgDateImgDelta+2*st::msgDateImgPadding.y()+st::msgDateFont->height-logicalSize.height())));
        }
    }

    const not_null<Window::SessionController*> _controller;
    ArtworkDelegate _delegate;
    std::map<FullMsgId,Frame> _frames;
    rpl::lifetime _lifetime;
    quint64 _mappingSerial=0;
};

}
