#include "renderer.h"
#include <vector>
#include <string>
#include <iostream>
#include <chrono>
#include <fstream>
#include <iterator>
#include <algorithm>

int main(int argc,char **argv) {
    if(argc==2) {
        auto input=std::ifstream(argv[1],std::ios::binary);
        const auto data=std::string(std::istreambuf_iterator<char>(input),{});
        const auto animation=pg_lottie_new(data.data(),data.size(),nullptr,0,0);
        std::size_t width=0,height=0,frames=0;double rate=0;
        if(!pg_lottie_info(animation,&width,&height,&rate,&frames)) return 10;
        auto pixels=std::vector<std::uint32_t>(512*512);
        auto samples=std::vector<double>();
        for(auto frame=std::size_t(0);frame<std::min(frames,std::size_t(180));++frame) {
            const auto start=std::chrono::steady_clock::now();
            if(!pg_lottie_render(animation,frame,pixels.data(),512,512,512*4)) return 11;
            samples.push_back(std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-start).count());
        }
        pg_lottie_drop(animation);
        std::sort(samples.begin(),samples.end());
        std::cout<<"Resource render: frames="<<samples.size()<<" fps="<<rate<<" p50_ms="<<samples[samples.size()/2]<<" p95_ms="<<samples[(samples.size()-1)*95/100]<<'\n';
        return 0;
    }
    const auto json=std::string(R"({"v":"5.5.7","fr":60,"ip":0,"op":60,"w":64,"h":64,"nm":"Test","ddd":0,"assets":[],"layers":[{"ddd":0,"ind":1,"ty":4,"nm":"Circle","sr":1,"ks":{"o":{"a":0,"k":100},"r":{"a":0,"k":0},"p":{"a":1,"k":[{"t":0,"s":[16,32,0],"e":[48,32,0],"o":{"x":0.33,"y":0},"i":{"x":0.67,"y":1}},{"t":59,"s":[48,32,0]}]},"a":{"a":0,"k":[0,0,0]},"s":{"a":0,"k":[100,100,100]}},"shapes":[{"ty":"el","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[16,16]},"nm":"Ellipse"},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100},"r":1,"nm":"Fill"}],"ip":0,"op":60,"st":0,"bm":0}]})");
    const auto animation=pg_lottie_new(json.data(),json.size(),nullptr,0,0);
    std::size_t width=0,height=0,frames=0;double rate=0;
    if(!pg_lottie_info(animation,&width,&height,&rate,&frames) || width!=64 || height!=64 || frames!=60 || rate!=60) return 1;
    auto first=std::vector<std::uint32_t>(64*64);auto last=first;
    if(!pg_lottie_render(animation,0,first.data(),64,64,256) || !pg_lottie_render(animation,59,last.data(),64,64,256) || first==last || !first[32*64+16] || last[32*64+16]) return 2;
    const auto started=std::chrono::steady_clock::now();
    auto pixels=std::vector<std::uint32_t>(512*512);
    for(auto frame=std::size_t(0);frame<frames;++frame) if(!pg_lottie_render(animation,frame,pixels.data(),512,512,512*4)) return 3;
    const auto elapsed=std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-started).count();
    if(pg_lottie_render(animation,frames,pixels.data(),512,512,512*4)) return 4;
    const auto replacement=PgLottieColor{0xff0000,0x00ff00};
    const auto colored=pg_lottie_new(json.data(),json.size(),&replacement,1,0);
    if(!colored || !pg_lottie_render(colored,0,first.data(),64,64,256) || first[32*64+16]!=0xff00ff00) return 5;
    pg_lottie_drop(colored);
    pg_lottie_drop(animation);
    std::cout<<"rlottie: 60 changing frames rendered; mean_ms="<<elapsed/60<<'\n';
}
