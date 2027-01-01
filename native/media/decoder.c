#include "decoder.h"
#include <libavformat/avformat.h>
#include <libavcodec/avcodec.h>
#include <libavutil/channel_layout.h>
#include <libavutil/display.h>
#include <libavutil/imgutils.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#include <libswresample/swresample.h>
#include <math.h>
#include <errno.h>
#include <string.h>

struct PgMedia {
    AVFormatContext *format;
    AVIOContext *io;
    AVCodecContext *video;
    AVCodecContext *audio;
    AVFrame *frame;
    AVPacket *packet;
    struct SwsContext *scale;
    struct SwrContext *resample;
    uint8_t *pixels;
    unsigned int pixels_capacity;
    uint8_t *pcm;
    unsigned int pcm_capacity;
    int video_index;
    int audio_index;
    int eof;
    int resample_flushed;
    int error;
    int64_t start;
    int64_t video_next;
    int64_t audio_next;
};

uint32_t pg_media_version(void) { return 1; }

static int deny_external(AVFormatContext *format, AVIOContext **io, const char *url, int flags, AVDictionary **options) {
    return AVERROR(EACCES);
}

static AVCodecContext *open_codec(AVFormatContext *format, int index) {
    if (index < 0) return NULL;
    AVCodecParameters *parameters = format->streams[index]->codecpar;
    const AVCodec *codec = avcodec_find_decoder(parameters->codec_id);
    if (!codec) return NULL;
    AVCodecContext *context = avcodec_alloc_context3(codec);
    if (!context) return NULL;
    context->thread_count = 2;
    context->max_pixels = 40LL * 1024 * 1024;
    if (avcodec_parameters_to_context(context, parameters) < 0 || avcodec_open2(context, codec, NULL) < 0) {
        avcodec_free_context(&context);
    }
    return context;
}

void pg_media_close(PgMedia *media) {
    if (!media) return;
    sws_freeContext(media->scale);
    swr_free(&media->resample);
    avcodec_free_context(&media->video);
    avcodec_free_context(&media->audio);
    av_frame_free(&media->frame);
    av_packet_free(&media->packet);
    avformat_close_input(&media->format);
    if (media->io) av_freep(&media->io->buffer);
    avio_context_free(&media->io);
    av_free(media->pixels);
    av_free(media->pcm);
    av_free(media);
}

PgMedia *pg_media_open(void *input, PgRead read, PgSeek seek, PgMediaInfo *info, char *error, size_t capacity) {
    av_log_set_level(AV_LOG_QUIET);
    PgMedia *media = av_mallocz(sizeof(*media));
    int result = AVERROR(ENOMEM);
    if (!media) return NULL;
    uint8_t *buffer = av_malloc(65536);
    if (!buffer) goto failed;
    media->io = avio_alloc_context(buffer, 65536, 0, input, read, NULL, seek);
    if (!media->io) { av_free(buffer); goto failed; }
    media->format = avformat_alloc_context();
    if (!media->format) goto failed;
    media->format->pb = media->io;
    media->format->flags |= AVFMT_FLAG_CUSTOM_IO;
    media->format->io_open = deny_external;
    media->format->probesize = 4 * 1024 * 1024;
    media->format->max_analyze_duration = 5 * AV_TIME_BASE;
    result = avformat_open_input(&media->format, NULL, NULL, NULL);
    if (result < 0) goto failed;
    result = avformat_find_stream_info(media->format, NULL);
    if (result < 0) goto failed;
    media->video_index = av_find_best_stream(media->format, AVMEDIA_TYPE_VIDEO, -1, -1, NULL, 0);
    media->audio_index = av_find_best_stream(media->format, AVMEDIA_TYPE_AUDIO, -1, -1, NULL, 0);
    media->video = open_codec(media->format, media->video_index);
    media->audio = open_codec(media->format, media->audio_index);
    if (!media->video && !media->audio) { result = AVERROR_DECODER_NOT_FOUND; goto failed; }
    if (media->video_index >= 0 && !media->video) { result = AVERROR_DECODER_NOT_FOUND; goto failed; }
    if (media->audio_index >= 0 && !media->audio) { result = AVERROR_DECODER_NOT_FOUND; goto failed; }
    media->frame = av_frame_alloc();
    media->packet = av_packet_alloc();
    if (!media->frame || !media->packet) { result = AVERROR(ENOMEM); goto failed; }
    media->start = media->format->start_time == AV_NOPTS_VALUE ? 0 : media->format->start_time;
    memset(info, 0, sizeof(*info));
    info->duration_us = media->format->duration == AV_NOPTS_VALUE ? 0 : media->format->duration;
    info->audio = media->audio != NULL;
    if (media->video) {
        info->width = media->video->width;
        info->height = media->video->height;
        const AVPacketSideData *side = av_packet_side_data_get(media->format->streams[media->video_index]->codecpar->coded_side_data, media->format->streams[media->video_index]->codecpar->nb_coded_side_data, AV_PKT_DATA_DISPLAYMATRIX);
        if (side && side->size >= 9 * sizeof(int32_t)) {
            double rotation = -av_display_rotation_get((const int32_t *)side->data);
            if (isfinite(rotation)) info->rotation = ((int)lround(rotation) % 360 + 360) % 360;
        }
    }
    return media;
failed:
    if (error && capacity) av_strerror(result, error, capacity);
    pg_media_close(media);
    return NULL;
}

static int convert(PgMedia *media, PgMediaFrame *output, int audio) {
    AVFrame *frame = media->frame;
    AVStream *stream = media->format->streams[audio ? media->audio_index : media->video_index];
    int64_t timestamp = frame->best_effort_timestamp;
    timestamp = timestamp == AV_NOPTS_VALUE ? (audio ? media->audio_next : media->video_next) : av_rescale_q(timestamp, stream->time_base, AV_TIME_BASE_Q) - media->start;
    memset(output, 0, sizeof(*output));
    output->timestamp_us = FFMAX(timestamp, 0);
    if (audio) {
        if (!media->resample) {
            AVChannelLayout stereo = AV_CHANNEL_LAYOUT_STEREO;
            int result = swr_alloc_set_opts2(&media->resample, &stereo, AV_SAMPLE_FMT_S16, 48000, &frame->ch_layout, frame->format, frame->sample_rate, 0, NULL);
            if (result < 0 || (result = swr_init(media->resample)) < 0) return result;
        }
        int64_t delay = swr_get_delay(media->resample, frame->sample_rate);
        timestamp -= av_rescale(delay, AV_TIME_BASE, frame->sample_rate);
        output->timestamp_us = FFMAX(timestamp, 0);
        int samples = av_rescale_rnd(delay + frame->nb_samples, 48000, frame->sample_rate, AV_ROUND_UP);
        if (samples <= 0 || samples > 480000) return AVERROR_INVALIDDATA;
        av_fast_malloc(&media->pcm, &media->pcm_capacity, (size_t)samples * 4);
        if (!media->pcm) return AVERROR(ENOMEM);
        int count = swr_convert(media->resample, &media->pcm, samples, (const uint8_t **)frame->extended_data, frame->nb_samples);
        if (count < 0) return count;
        output->kind = 2;
        output->length = count * 4;
        output->duration_us = av_rescale(count, AV_TIME_BASE, 48000);
        output->data = media->pcm;
        media->audio_next = timestamp + output->duration_us;
    } else {
        if (frame->width <= 0 || frame->height <= 0 || (int64_t)frame->width * frame->height > 40LL * 1024 * 1024) return AVERROR_INVALIDDATA;
        media->scale = sws_getCachedContext(media->scale, frame->width, frame->height, frame->format, frame->width, frame->height, AV_PIX_FMT_BGRA, SWS_BILINEAR, NULL, NULL, NULL);
        if (!media->scale) return AVERROR(ENOMEM);
        const int space = frame->colorspace == AVCOL_SPC_BT709 ? SWS_CS_ITU709
            : frame->colorspace == AVCOL_SPC_BT2020_NCL || frame->colorspace == AVCOL_SPC_BT2020_CL ? SWS_CS_BT2020
            : frame->colorspace == AVCOL_SPC_SMPTE240M ? SWS_CS_SMPTE240M
            : frame->colorspace == AVCOL_SPC_FCC ? SWS_CS_FCC : SWS_CS_ITU601;
        sws_setColorspaceDetails(media->scale, sws_getCoefficients(space), frame->color_range == AVCOL_RANGE_JPEG, sws_getCoefficients(space), 1, 0, 1 << 16, 1 << 16);
        av_fast_malloc(&media->pixels, &media->pixels_capacity, (size_t)frame->width * frame->height * 4);
        if (!media->pixels) return AVERROR(ENOMEM);
        uint8_t *planes[4] = {media->pixels, NULL, NULL, NULL};
        int strides[4] = {frame->width * 4, 0, 0, 0};
        sws_scale(media->scale, (const uint8_t *const *)frame->data, frame->linesize, 0, frame->height, planes, strides);
        output->kind = 1;
        output->width = frame->width;
        output->height = frame->height;
        output->length = frame->width * frame->height * 4;
        output->duration_us = frame->duration > 0 ? av_rescale_q(frame->duration, stream->time_base, AV_TIME_BASE_Q) : stream->avg_frame_rate.num > 0 ? av_rescale_q(1, av_inv_q(stream->avg_frame_rate), AV_TIME_BASE_Q) : 33333;
        output->data = media->pixels;
        media->video_next = timestamp + output->duration_us;
    }
    return 1;
}

int pg_media_next(PgMedia *media, PgMediaFrame *output) {
    if (!media || !output) return AVERROR(EINVAL);
    for (;;) {
        int result = media->video ? avcodec_receive_frame(media->video, media->frame) : AVERROR_EOF;
        if (result == 0) {
            result = convert(media, output, 0);
            av_frame_unref(media->frame);
            if (result < 0) media->error = result;
            return result;
        }
        if (result != AVERROR(EAGAIN) && result != AVERROR_EOF) { media->error = result; return result; }
        result = media->audio ? avcodec_receive_frame(media->audio, media->frame) : AVERROR_EOF;
        if (result == 0) {
            result = convert(media, output, 1);
            av_frame_unref(media->frame);
            if (result < 0) media->error = result;
            return result;
        }
        if (result != AVERROR(EAGAIN) && result != AVERROR_EOF) { media->error = result; return result; }
        if (media->eof) {
            if (media->resample && !media->resample_flushed) {
                int samples = swr_get_out_samples(media->resample, 0);
                if (samples > 480000) return AVERROR_INVALIDDATA;
                av_fast_malloc(&media->pcm, &media->pcm_capacity, (size_t)FFMAX(samples, 1) * 4);
                if (!media->pcm) return AVERROR(ENOMEM);
                int count = swr_convert(media->resample, &media->pcm, samples, NULL, 0);
                if (count < 0) {media->error=count;return count;}
                if (count > 0) {
                    memset(output,0,sizeof(*output));output->kind=2;output->length=count*4;output->data=media->pcm;
                    output->timestamp_us=media->audio_next;output->duration_us=av_rescale(count,AV_TIME_BASE,48000);
                    media->audio_next+=output->duration_us;return 1;
                }
                media->resample_flushed=1;
            }
            return 0;
        }
        result = av_read_frame(media->format, media->packet);
        if (result == AVERROR_EOF) {
            media->eof = 1;
            if (media->video) avcodec_send_packet(media->video, NULL);
            if (media->audio) avcodec_send_packet(media->audio, NULL);
            continue;
        }
        if (result < 0) { media->error = result; return result; }
        AVCodecContext *codec = media->packet->stream_index == media->video_index ? media->video : media->packet->stream_index == media->audio_index ? media->audio : NULL;
        result = codec ? avcodec_send_packet(codec, media->packet) : 0;
        av_packet_unref(media->packet);
        if (result < 0) { media->error = result; return result; }
    }
}

int pg_media_seek(PgMedia *media, int64_t timestamp_us) {
    if (!media || timestamp_us < 0) return AVERROR(EINVAL);
    int result = avformat_seek_file(media->format, -1, INT64_MIN, timestamp_us + media->start, INT64_MAX, AVSEEK_FLAG_BACKWARD);
    if (result < 0) { media->error = result; return result; }
    if (media->video) avcodec_flush_buffers(media->video);
    if (media->audio) avcodec_flush_buffers(media->audio);
    if (media->resample) { swr_close(media->resample); swr_init(media->resample); }
    av_packet_unref(media->packet);
    av_frame_unref(media->frame);
    media->eof = 0;
    media->resample_flushed = 0;
    media->video_next = media->audio_next = timestamp_us;
    return 0;
}

void pg_media_error(PgMedia *media, char *buffer, size_t capacity) {
    if (buffer && capacity) av_strerror(media ? media->error : AVERROR(EINVAL), buffer, capacity);
}
