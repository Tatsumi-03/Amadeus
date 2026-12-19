#define MINIAUDIO_IMPLEMENTATION
#define MA_NO_DECODING
#define MA_NO_ENCODING
#define MA_NO_GENERATION
#define MA_NO_ENGINE
#define MA_NO_NODE_GRAPH
#define MA_NO_RESOURCE_MANAGER
#include "miniaudio.h"

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/opt.h>
#include <libswresample/swresample.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>

/* ---------- decoding: any file in, 32-bit float stereo at the file's own rate out ---------- */

typedef struct {
    AVFormatContext *fmt;
    AVCodecContext *codec;
    SwrContext *conv;
    AVPacket *pkt;
    AVFrame *frame;
    int stream, rate, mono, draining;
    AVChannelLayout layout;
    enum AVSampleFormat sample_fmt;
    float *buf;
    int buf_cap, buf_len, buf_pos;
    int64_t skip_to; /* frames before this index are dropped after a seek */
    int64_t next;    /* index of the next frame the codec will give us */
} am_decoder;

void am_dec_close(am_decoder *d) {
    if (!d) return;
    swr_free(&d->conv);
    av_frame_free(&d->frame);
    av_packet_free(&d->pkt);
    avcodec_free_context(&d->codec);
    avformat_close_input(&d->fmt);
    av_channel_layout_uninit(&d->layout);
    av_free(d->buf);
    av_free(d);
}

am_decoder *am_dec_open(const char *path, char *err, int err_len) {
    av_log_set_level(AV_LOG_QUIET);
    am_decoder *d = av_mallocz(sizeof *d);
    const AVCodec *codec = NULL;
    int r = avformat_open_input(&d->fmt, path, NULL, NULL);
    if (r >= 0) r = avformat_find_stream_info(d->fmt, NULL);
    if (r >= 0) r = d->stream = av_find_best_stream(d->fmt, AVMEDIA_TYPE_AUDIO, -1, -1, &codec, 0);
    if (r >= 0) {
        for (unsigned i = 0; i < d->fmt->nb_streams; i++)
            if ((int)i != d->stream) d->fmt->streams[i]->discard = AVDISCARD_ALL;
        AVStream *st = d->fmt->streams[d->stream];
        d->codec = avcodec_alloc_context3(codec);
        r = avcodec_parameters_to_context(d->codec, st->codecpar);
        d->codec->pkt_timebase = st->time_base;
        if (r >= 0) r = avcodec_open2(d->codec, codec, NULL);
    }
    if (r < 0) {
        av_strerror(r, err, err_len);
        am_dec_close(d);
        return NULL;
    }
    d->rate = d->codec->sample_rate;
    d->pkt = av_packet_alloc();
    d->frame = av_frame_alloc();
    return d;
}

int am_dec_rate(am_decoder *d) { return d->rate; }

int64_t am_dec_frames(am_decoder *d) {
    AVStream *st = d->fmt->streams[d->stream];
    AVRational out = {1, d->rate};
    if (st->duration != AV_NOPTS_VALUE) return av_rescale_q(st->duration, st->time_base, out);
    if (d->fmt->duration != AV_NOPTS_VALUE) return av_rescale(d->fmt->duration, d->rate, AV_TIME_BASE);
    return 0;
}

static int convert_frame(am_decoder *d) {
    AVFrame *f = d->frame;
    AVStream *st = d->fmt->streams[d->stream];
    if (!d->conv || f->format != d->sample_fmt || av_channel_layout_compare(&f->ch_layout, &d->layout)) {
        AVChannelLayout stereo = AV_CHANNEL_LAYOUT_STEREO, mono = AV_CHANNEL_LAYOUT_MONO;
        swr_free(&d->conv);
        d->mono = f->ch_layout.nb_channels == 1;
        d->sample_fmt = f->format;
        av_channel_layout_copy(&d->layout, &f->ch_layout);
        int r = swr_alloc_set_opts2(&d->conv, d->mono ? &mono : &stereo, AV_SAMPLE_FMT_FLT, d->rate,
                                    &f->ch_layout, f->format, d->rate, 0, NULL);
        if (r < 0 || (r = swr_init(d->conv)) < 0) return r;
    }
    int n = f->nb_samples;
    if (n > d->buf_cap) {
        av_free(d->buf);
        d->buf = av_malloc(sizeof(float) * 2 * n);
        d->buf_cap = n;
    }
    uint8_t *out[1] = {(uint8_t *)d->buf};
    n = swr_convert(d->conv, out, n, (const uint8_t **)f->extended_data, n);
    if (n < 0) return n;
    if (d->mono)
        for (int i = n - 1; i >= 0; i--) d->buf[2 * i] = d->buf[2 * i + 1] = d->buf[i];
    if (d->skip_to >= 0 && f->best_effort_timestamp != AV_NOPTS_VALUE) {
        int64_t start = st->start_time == AV_NOPTS_VALUE ? 0 : st->start_time;
        AVRational tb = {1, d->rate};
        d->next = av_rescale_q(f->best_effort_timestamp - start, st->time_base, tb);
    }
    d->buf_pos = 0;
    d->buf_len = n;
    if (d->skip_to >= 0) {
        int64_t drop = d->skip_to - d->next;
        if (drop >= n) d->buf_pos = n;
        else {
            if (drop > 0) d->buf_pos = (int)drop;
            d->skip_to = -1;
        }
    }
    d->next += n;
    return 0;
}

/* Returns frames written, 0 at the end of the file, negative on an unrecoverable error. */
int am_dec_read(am_decoder *d, float *out, int max) {
    int done = 0;
    while (done < max) {
        int have = d->buf_len - d->buf_pos;
        if (have > 0) {
            int n = have < max - done ? have : max - done;
            memcpy(out + 2 * done, d->buf + 2 * d->buf_pos, sizeof(float) * 2 * n);
            d->buf_pos += n;
            done += n;
            continue;
        }
        int r = avcodec_receive_frame(d->codec, d->frame);
        if (r == 0) {
            r = convert_frame(d);
            av_frame_unref(d->frame);
            if (r < 0) return done ? done : r;
        } else if (r == AVERROR_EOF) {
            break;
        } else if (r == AVERROR(EAGAIN)) {
            if (d->draining) break;
            r = av_read_frame(d->fmt, d->pkt);
            if (r < 0) {
                d->draining = 1;
                avcodec_send_packet(d->codec, NULL);
            } else {
                /* A damaged packet is skipped; the rest of the file still plays. */
                if (d->pkt->stream_index == d->stream) avcodec_send_packet(d->codec, d->pkt);
                av_packet_unref(d->pkt);
            }
        }
    }
    return done;
}

int am_dec_seek(am_decoder *d, int64_t frame) {
    AVStream *st = d->fmt->streams[d->stream];
    AVRational tb = {1, d->rate};
    /* Land a little early, because some codecs need a run-up before their output is right. */
    int64_t early = frame - d->rate / 5;
    /* Ogg times a page from its end, and the last page is cut short, so never land on that one. */
    if (!strcmp(d->fmt->iformat->name, "ogg")) {
        int64_t safe = am_dec_frames(d) - 10 * (int64_t)d->rate;
        if (early > safe) early = safe;
    }
    int64_t ts = av_rescale_q(early > 0 ? early : 0, tb, st->time_base);
    if (st->start_time != AV_NOPTS_VALUE) ts += st->start_time;
    int r = -1;
    /* At the very start the run-up is stored before time zero, and only some formats let us ask for it. */
    if (early <= 0) r = av_seek_frame(d->fmt, d->stream, ts - av_rescale_q(d->rate, tb, st->time_base), AVSEEK_FLAG_BACKWARD);
    if (r < 0) r = av_seek_frame(d->fmt, d->stream, ts, AVSEEK_FLAG_BACKWARD);
    if (r < 0) return r;
    avcodec_flush_buffers(d->codec);
    d->buf_len = d->buf_pos = d->draining = 0;
    d->skip_to = frame;
    d->next = 0;
    return 0;
}

/* Identifies a file by its audio and nothing else: a hash of the first 2 MB of undecoded sound. */
int am_fingerprint(const char *path, int64_t *out) {
    AVFormatContext *fmt = NULL;
    av_log_set_level(AV_LOG_QUIET);
    int r = avformat_open_input(&fmt, path, NULL, NULL);
    if (r < 0) return r;
    r = av_find_best_stream(fmt, AVMEDIA_TYPE_AUDIO, -1, -1, NULL, 0);
    if (r < 0 && (r = avformat_find_stream_info(fmt, NULL)) >= 0)
        r = av_find_best_stream(fmt, AVMEDIA_TYPE_AUDIO, -1, -1, NULL, 0);
    if (r >= 0) {
        int stream = r, total = 0;
        uint64_t h = 14695981039346656037ull;
        AVPacket *pkt = av_packet_alloc();
        while (total < 2 << 20 && av_read_frame(fmt, pkt) >= 0) {
            if (pkt->stream_index == stream)
                for (int i = 0; i < pkt->size && total < 2 << 20; i++, total++) h = (h ^ pkt->data[i]) * 1099511628211ull;
            av_packet_unref(pkt);
        }
        av_packet_free(&pkt);
        *out = (int64_t)h;
        r = total ? 0 : -1;
    }
    avformat_close_input(&fmt);
    return r;
}

/* ---------- sample rate conversion, kept running across tracks so joins stay seamless ---------- */

SwrContext *am_rs_new(int in_rate, int out_rate) {
    AVChannelLayout stereo = AV_CHANNEL_LAYOUT_STEREO;
    SwrContext *s = NULL;
    if (swr_alloc_set_opts2(&s, &stereo, AV_SAMPLE_FMT_FLT, out_rate, &stereo, AV_SAMPLE_FMT_FLT, in_rate, 0, NULL) < 0)
        return NULL;
    av_opt_set_int(s, "resampler", SWR_ENGINE_SOXR, 0);
    av_opt_set_double(s, "precision", 28, 0);
    if (swr_init(s) < 0) swr_free(&s);
    return s;
}

int am_rs_process(SwrContext *s, const float *in, int in_frames, float *out, int out_cap) {
    const uint8_t *i[1] = {(const uint8_t *)in};
    uint8_t *o[1] = {(uint8_t *)out};
    return swr_convert(s, o, out_cap, in ? i : NULL, in_frames);
}

void am_rs_free(SwrContext *s) { swr_free(&s); }

/* ---------- output ---------- */

typedef struct {
    ma_device device;
    ma_pcm_rb ring;
    float gain; /* only touched by the audio callback */
    _Atomic float volume;
    _Atomic int playing, parked, ended, changed;
    _Atomic uint64_t played, underruns;
} am_output;

static void on_audio(ma_device *dev, void *out_, const void *in, ma_uint32 frames) {
    am_output *o = dev->pUserData;
    float *out = out_;
    float step = 1.0f / (0.012f * dev->sampleRate);
    ma_uint32 done = 0;
    while (done < frames) {
        int playing = atomic_load_explicit(&o->playing, memory_order_acquire);
        if (!playing && o->gain == 0.0f) {
            atomic_store_explicit(&o->parked, 1, memory_order_release);
            break;
        }
        void *src;
        ma_uint32 n = frames - done;
        ma_pcm_rb_acquire_read(&o->ring, &n, &src);
        if (n == 0) {
            if (!playing) { o->gain = 0.0f; continue; }
            if (!atomic_load(&o->ended)) atomic_fetch_add(&o->underruns, 1);
            break;
        }
        const float *s = src;
        float target = playing ? atomic_load_explicit(&o->volume, memory_order_relaxed) : 0.0f;
        ma_uint32 i = 0;
        for (; i < n; i++) {
            if (o->gain < target) o->gain = o->gain + step > target ? target : o->gain + step;
            else if (o->gain > target) o->gain = o->gain - step < target ? target : o->gain - step;
            out[2 * (done + i)] = s[2 * i] * o->gain;
            out[2 * (done + i) + 1] = s[2 * i + 1] * o->gain;
            if (!playing && o->gain == 0.0f) { i++; break; }
        }
        ma_pcm_rb_commit_read(&o->ring, i);
        atomic_fetch_add_explicit(&o->played, i, memory_order_release);
        done += i;
    }
    memset(out + 2 * done, 0, sizeof(float) * 2 * (frames - done));
}

static void on_notify(const ma_device_notification *n) {
    am_output *o = n->pDevice->pUserData;
    if (n->type == ma_device_notification_type_rerouted || n->type == ma_device_notification_type_stopped)
        atomic_store(&o->changed, 1);
}

/* `silent` uses miniaudio's null device, which keeps time but makes no sound. Tests use it. */
am_output *am_out_open(int silent, char *err, int err_len) {
    am_output *o = av_mallocz(sizeof *o);
    ma_device_config c = ma_device_config_init(ma_device_type_playback);
    c.playback.format = ma_format_f32;
    c.playback.channels = 2;
    c.sampleRate = silent ? 48000 : 0;
    c.periodSizeInMilliseconds = 20;
    c.periods = 3;
    c.noPreSilencedOutputBuffer = MA_TRUE;
    c.noClip = MA_TRUE;
    c.wasapi.usage = ma_wasapi_usage_pro_audio;
    c.dataCallback = on_audio;
    c.notificationCallback = on_notify;
    c.pUserData = o;
    ma_backend null_backend[] = {ma_backend_null};
    ma_result r = ma_device_init_ex(silent ? null_backend : NULL, silent ? 1 : 0, NULL, &c, &o->device);
    if (r == MA_SUCCESS) {
        r = ma_pcm_rb_init(ma_format_f32, 2, o->device.sampleRate, NULL, NULL, &o->ring);
        if (r == MA_SUCCESS) {
            atomic_store(&o->parked, 1);
            r = ma_device_start(&o->device);
            if (r != MA_SUCCESS) ma_pcm_rb_uninit(&o->ring);
        }
        if (r != MA_SUCCESS) ma_device_uninit(&o->device);
    }
    if (r != MA_SUCCESS) {
        snprintf(err, err_len, "%s", ma_result_description(r));
        av_free(o);
        return NULL;
    }
    return o;
}

void am_out_close(am_output *o) {
    if (!o) return;
    ma_device_uninit(&o->device);
    ma_pcm_rb_uninit(&o->ring);
    av_free(o);
}

int am_out_rate(am_output *o) { return (int)o->device.sampleRate; }
int am_out_room(am_output *o) { return (int)ma_pcm_rb_available_write(&o->ring); }

int am_out_write(am_output *o, const float *in, int frames) {
    int done = 0;
    while (done < frames) {
        void *dst;
        ma_uint32 n = frames - done;
        ma_pcm_rb_acquire_write(&o->ring, &n, &dst);
        if (n == 0) break;
        memcpy(dst, in + 2 * done, sizeof(float) * 2 * n);
        ma_pcm_rb_commit_write(&o->ring, n);
        done += n;
    }
    return done;
}

void am_out_set_volume(am_output *o, float v) { atomic_store(&o->volume, v); }
void am_out_set_ended(am_output *o, int v) { atomic_store(&o->ended, v); }
int am_out_changed(am_output *o) { return atomic_exchange(&o->changed, 0); }
uint64_t am_out_played(am_output *o) { return atomic_load_explicit(&o->played, memory_order_acquire); }
uint64_t am_out_underruns(am_output *o) { return atomic_load(&o->underruns); }

void am_out_play(am_output *o) {
    atomic_store(&o->parked, 0);
    atomic_store_explicit(&o->playing, 1, memory_order_release);
}
void am_out_pause(am_output *o) { atomic_store_explicit(&o->playing, 0, memory_order_release); }

/* Fades out, then empties the ring. The callback never touches the ring while parked. */
int am_out_clear(am_output *o) {
    am_out_pause(o);
    atomic_store(&o->parked, 0); /* wait for a fresh answer, not one from an earlier pause */
    for (int i = 0; i < 300 && !atomic_load_explicit(&o->parked, memory_order_acquire); i++) ma_sleep(1);
    int ok = atomic_load(&o->parked);
    ma_pcm_rb_reset(&o->ring);
    return ok;
}
