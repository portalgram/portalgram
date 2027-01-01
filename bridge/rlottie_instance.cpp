// This file is part of Desktop App Toolkit,
// a set of libraries for developing nice desktop applications.
//
// For license and copyright information please follow this link:
// https://github.com/desktop-app/legal/blob/master/LEGAL
//
#include "lottie/details/lottie_instance.h"
#include "portal_rlottie.h"
#include <QtCore/QCoreApplication>
#include <QtCore/QLibrary>

struct TLottieInstance {void *animation;};

namespace Lottie {
namespace {
struct Renderer {
    decltype(&pg_lottie_new) create=nullptr;
    decltype(&pg_lottie_drop) drop=nullptr;
    decltype(&pg_lottie_info) info=nullptr;
    decltype(&pg_lottie_render) render=nullptr;
};

const Renderer &Engine() {
    static auto library=QLibrary(QCoreApplication::applicationDirPath()+u"/PortalLottie"_q);
    static const auto renderer=[] {
        auto result=Renderer();
        if(!library.load()) return result;
        result.create=reinterpret_cast<decltype(result.create)>(library.resolve("pg_lottie_new"));
        result.drop=reinterpret_cast<decltype(result.drop)>(library.resolve("pg_lottie_drop"));
        result.info=reinterpret_cast<decltype(result.info)>(library.resolve("pg_lottie_info"));
        result.render=reinterpret_cast<decltype(result.render)>(library.resolve("pg_lottie_render"));
        if(!result.create || !result.drop || !result.info || !result.render) return Renderer();
        return result;
    }();
    return renderer;
}
}

std::unique_ptr<Instance> Instance::Create(const std::string &json,const ColorReplacements *replacements) {
    const auto &engine=Engine();
    if(!engine.create) return nullptr;
    auto colors=std::vector<PgLottieColor>();
    if(replacements) for(const auto &[from,to] : replacements->replacements) colors.push_back({from,to});
    const auto animation=engine.create(json.data(),json.size(),colors.data(),colors.size(),replacements ? int(replacements->modifier) : 0);
    if(!animation) return nullptr;
    return std::unique_ptr<Instance>(new Instance(new TLottieInstance{animation}));
}

Instance::Instance(not_null<TLottieInstance*> instance) : _instance(instance) {
    auto width=std::size_t(0),height=std::size_t(0),frames=std::size_t(0);
    if(Engine().info(instance->animation,&width,&height,&_frameRate,&frames)) {
        _size=QSize(int(width),int(height));_framesCount=int(frames);
    }
}

Instance::~Instance() {Engine().drop(_instance->animation);delete _instance.get();}

void Instance::renderToPrepared(QImage &to,int index) {
    to.fill(Qt::transparent);
    if(index<0) return;
    const auto rendered=Engine().render(_instance->animation,std::size_t(index),reinterpret_cast<std::uint32_t*>(to.bits()),std::size_t(to.width()),std::size_t(to.height()),std::size_t(to.bytesPerLine()));
    if(!rendered) to.fill(Qt::transparent);
}

}
