#include <libavformat/avformat.h>
#include <libavutil/intreadwrite.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc < 3 || argc > 4) return 2;
    FILE *existing = fopen(argv[2], "rb");
    if (existing) { fclose(existing); return 2; }
    av_log_set_level(AV_LOG_QUIET);
    AVFormatContext *output = NULL;
    int result = avformat_alloc_output_context2(&output, NULL, NULL, argv[2]);
    if (result < 0 || !output) return 1;
    if (strstr(argv[1], ".ivf")) {
        FILE *input = fopen(argv[1], "rb");
        uint8_t header[32];
        if (!input || fread(header, 1, 32, input) != 32 || memcmp(header,"DKIF",4)) return 1;
        AVStream *stream = avformat_new_stream(output, NULL);
        stream->codecpar->codec_type = AVMEDIA_TYPE_VIDEO;
        stream->codecpar->codec_id = memcmp(header+8,"VP90",4) ? AV_CODEC_ID_VP8 : AV_CODEC_ID_VP9;
        stream->codecpar->width = AV_RL16(header+12);
        stream->codecpar->height = AV_RL16(header+14);
        AVRational time = {(int)AV_RL32(header+20),(int)AV_RL32(header+16)};
        stream->time_base = time;
        if (avio_open(&output->pb,argv[2],AVIO_FLAG_WRITE) < 0 || avformat_write_header(output,NULL) < 0) return 1;
        AVPacket *packet = av_packet_alloc();
        while (fread(header,1,12,input) == 12) {
            unsigned int size = AV_RL32(header);
            if (size > 16*1024*1024 || av_new_packet(packet,size) < 0 || fread(packet->data,1,size,input) != size) return 1;
            packet->pts = packet->dts = AV_RL64(header+4);
            packet->duration = 1;
            packet->stream_index = 0;
            packet->flags = (stream->codecpar->codec_id == AV_CODEC_ID_VP8 && !(packet->data[0] & 1)) ? AV_PKT_FLAG_KEY : 0;
            av_packet_rescale_ts(packet,time,stream->time_base);
            if (av_interleaved_write_frame(output,packet) < 0) return 1;
        }
        av_packet_free(&packet);fclose(input);
    } else {
        AVFormatContext *inputs[2] = {NULL,NULL};
        AVPacket *packets[2] = {NULL,NULL};
        int base[2] = {0,0};int ready[2] = {0,0};
        int count = argc == 4 ? 2 : 1;
        for (int i=0;i<count;++i) {
            if (avformat_open_input(&inputs[i],i ? argv[3] : argv[1],NULL,NULL)<0 || avformat_find_stream_info(inputs[i],NULL)<0) return 1;
            base[i] = output->nb_streams;
            for (unsigned int j=0;j<inputs[i]->nb_streams;++j) {
                AVStream *stream = avformat_new_stream(output,NULL);
                avcodec_parameters_copy(stream->codecpar,inputs[i]->streams[j]->codecpar);
                stream->codecpar->codec_tag=0;stream->time_base=inputs[i]->streams[j]->time_base;
            }
            packets[i]=av_packet_alloc();ready[i]=av_read_frame(inputs[i],packets[i])>=0;
        }
        if (avio_open(&output->pb,argv[2],AVIO_FLAG_WRITE)<0 || avformat_write_header(output,NULL)<0) return 1;
        while (ready[0] || ready[1]) {
            int chosen=ready[0] ? 0 : 1;
            if (ready[0] && ready[1]) {
                int64_t a=av_rescale_q(packets[0]->dts,inputs[0]->streams[packets[0]->stream_index]->time_base,AV_TIME_BASE_Q);
                int64_t b=av_rescale_q(packets[1]->dts,inputs[1]->streams[packets[1]->stream_index]->time_base,AV_TIME_BASE_Q);
                if (b<a) chosen=1;
            }
            AVPacket *packet=packets[chosen];
            AVRational time=inputs[chosen]->streams[packet->stream_index]->time_base;
            packet->stream_index+=base[chosen];av_packet_rescale_ts(packet,time,output->streams[packet->stream_index]->time_base);
            if (av_interleaved_write_frame(output,packet)<0) return 1;
            ready[chosen]=av_read_frame(inputs[chosen],packet)>=0;
        }
        for (int i=0;i<count;++i) {av_packet_free(&packets[i]);avformat_close_input(&inputs[i]);}
    }
    result=av_write_trailer(output);avio_closep(&output->pb);avformat_free_context(output);
    return result<0 ? 1 : 0;
}
