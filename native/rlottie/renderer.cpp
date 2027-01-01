#include "renderer.h"
#include <rlottie.h>
#include <vector>
#include <string>

extern "C" {
void *pg_lottie_new(const char *json,std::size_t length,const PgLottieColor *colors,std::size_t count,int modifier) {
    if(!json || !length || length>8*1024*1024 || count>1024 || (count && !colors)) return nullptr;
    auto replacements=std::vector<std::pair<std::uint32_t,std::uint32_t>>();
    for(auto i=std::size_t(0);i<count;++i) replacements.emplace_back(colors[i].from,colors[i].to);
    if(modifier<0 || modifier>5) return nullptr;
    auto animation=rlottie::Animation::loadFromData(std::string(json,length),"","",false,replacements,static_cast<rlottie::FitzModifier>(modifier));
    return animation.release();
}
void pg_lottie_drop(void *animation) {delete static_cast<rlottie::Animation*>(animation);}
int pg_lottie_info(void *animation,std::size_t *width,std::size_t *height,double *rate,std::size_t *frames) {
    if(!animation || !width || !height || !rate || !frames) return 0;
    const auto instance=static_cast<rlottie::Animation*>(animation);
    instance->size(*width,*height);*rate=instance->frameRate();*frames=instance->totalFrame();
    return *width && *height && *rate>0 && *frames;
}
int pg_lottie_render(void *animation,std::size_t frame,std::uint32_t *pixels,std::size_t width,std::size_t height,std::size_t stride) {
    if(!animation || !pixels || !width || !height || width>4096 || height>4096 || stride<width*4) return 0;
    const auto instance=static_cast<rlottie::Animation*>(animation);
    if(frame>=instance->totalFrame()) return 0;
    instance->renderSync(frame,rlottie::Surface(pixels,width,height,stride));
    return 1;
}
}
