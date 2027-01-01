#pragma once
#include "ui/layers/box_content.h"
#include "ui/widgets/labels.h"
#include "ui/widgets/checkbox.h"
#include "ui/widgets/buttons.h"

namespace PortalBridge {

class FormAdapter final : public std::enable_shared_from_this<FormAdapter> {
public:
    void attach(Ui::BoxContent *box) {
        if(!box || !box->hasDelegate()) return;
        _lifetime.destroy();
        _box=box;
        _nodes.clear();
        _previous.clear();
        _scheduled=false;
        ++_token;
        const auto weak=weak_from_this();
        const auto token=_token;
        QObject::connect(box,&QObject::destroyed,[weak,token] {
            if(const auto self=weak.lock();self && self->_token==token) {
                self->_box=nullptr;
                publish("PG:FORM:"+QByteArray::number(token)+'|');
            }
        });
        box->paintRequest() | rpl::on_next([weak] {
            if(const auto self=weak.lock()) self->schedule();
        },_lifetime);
        schedule();
    }

    void command(const QByteArray &line) {
        const auto parts=line.mid(5).split('|');
        if(parts.size()!=3 || !_box) return;
        auto valid=false;const auto token=parts[0].toULongLong(&valid);
        if(!valid || token!=_token) return;
        if(parts[1]=="cancel") {_box->closeBox();return;}
        const auto index=parts[1].toInt(&valid);
        if(!valid || index<0 || index>=int(_nodes.size())) return;
        const auto node=_nodes[index].data();
        const auto layer=dynamic_cast<QWidget*>(_box->getDelegate().get());
        if(!node || !layer || !node->isVisibleTo(layer) || !node->isEnabled()) return;
        if(const auto checkbox=dynamic_cast<Ui::Checkbox*>(node)) {
            if(checkbox->isDisabled()) return;
            if(parts[2]!="0" && parts[2]!="1") return;
            checkbox->setChecked(parts[2]=="1");
        } else if(const auto button=dynamic_cast<Ui::RoundButton*>(node)) {
            if(button->isDisabled()) return;
            button->clicked(Qt::NoModifier,Qt::LeftButton);
        }
        schedule();
    }

private:
    void schedule() {
        if(_scheduled || _capturing || !_box) return;
        _scheduled=true;
        const auto weak=weak_from_this();
        QTimer::singleShot(0,_box,[weak] {
            if(const auto self=weak.lock()) {self->_scheduled=false;self->capture();}
        });
    }

    void capture() {
        if(!_box || !_box->hasDelegate()) return;
        const auto layer=dynamic_cast<QWidget*>(_box->getDelegate().get());
        if(!layer || layer->width()<1 || layer->height()<1) return;
        _capturing=true;
        auto rows=QByteArray::number(layer->width())+'\t'+QByteArray::number(layer->height())+'\n';
        for(const auto node : layer->findChildren<QWidget*>()) {
            if(!node->isVisibleTo(layer)) continue;
            const auto label=dynamic_cast<Ui::FlatLabel*>(node);
            const auto button=dynamic_cast<Ui::RoundButton*>(node);
            const auto checkbox=dynamic_cast<Ui::Checkbox*>(node);
            if(!label && !button && !checkbox) continue;
            const auto rp=dynamic_cast<Ui::RpWidget*>(node);
            if(!rp) continue;
            const auto position=node->mapTo(layer,QPoint());
            auto index=0;
            while(index<int(_nodes.size()) && _nodes[index]!=node) ++index;
            if(index==int(_nodes.size())) {
                _nodes.push_back(node);
                const auto weak=weak_from_this();
                rp->paintRequest() | rpl::on_next([weak] {
                    if(const auto self=weak.lock()) self->schedule();
                },_lifetime);
            }
            auto font=st::boxTextFont->f;
            auto color=st::boxTextFg->c;
            if(label) {font=label->st().style.font->f;color=label->st().textFg->c;}
            if(button) {font=button->st().style.font->f;color=button->st().textFg->c;}
            auto png=QByteArray();
            if(checkbox) {
                auto image=QImage(node->size()*style::DevicePixelRatio(),QImage::Format_ARGB32_Premultiplied);
                image.setDevicePixelRatio(style::DevicePixelRatio());image.fill(Qt::transparent);
                {auto painter=QPainter(&image);node->render(&painter,QPoint(),QRegion(),QWidget::DrawChildren);}
                auto buffer=QBuffer(&png);buffer.open(QIODevice::WriteOnly);image.save(&buffer,"PNG",1);
            }
            rows+=QByteArray::number(index)+'\t'+QByteArray::number(checkbox ? 3 : button ? 2 : 1)+'\t'
                +QByteArray::number(position.x())+'\t'+QByteArray::number(position.y())+'\t'
                +QByteArray::number(node->width())+'\t'+QByteArray::number(node->height())+'\t'
                +QByteArray::number(font.pixelSize())+'\t'+QByteArray::number(font.weight())+'\t'
                +QByteArray::number(color.rgb()&0xffffff,16)+'\t'+rp->accessibilityName().toUtf8().toHex()+'\t'
                +png.toHex()+'\t'+QByteArray::number(checkbox && checkbox->checked())+'\t'
                +QByteArray::number(node->isEnabled() && (!button || !button->isDisabled()) && (!checkbox || !checkbox->isDisabled()))+'\n';
        }
        _capturing=false;
        if(rows!=_previous) {_previous=rows;publish("PG:FORM:"+QByteArray::number(_token)+'|'+rows.toHex());}
    }

    QPointer<Ui::BoxContent> _box;
    std::vector<QPointer<QWidget>> _nodes;
    rpl::lifetime _lifetime;
    QByteArray _previous;
    quint64 _token=0;
    bool _scheduled=false;
    bool _capturing=false;
};

}
