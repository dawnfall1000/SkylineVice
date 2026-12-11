#include "titleSound.h"

#include "gameContent.h"

#include <QDebug>
#include <QtConcurrentRun>

#include <SDL3/SDL.h>
#include <algorithm>
#include <cerrno>
#include <cstdint>
#include <cstring>
#include <memory>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/channel_layout.h>
#include <libavutil/error.h>
#include <libavutil/mem.h>
#include <libavutil/samplefmt.h>
#include <libswresample/swresample.h>
}

namespace {

struct MemoryReader {
	const uint8_t* data = nullptr;
	int64_t        size = 0;
	int64_t        pos  = 0;
};

int ReadMemory(void* opaque, uint8_t* buf, int buf_size) {
	auto*         reader = static_cast<MemoryReader*>(opaque);
	const int64_t left   = reader->size - reader->pos;
	if (left <= 0) {
		return AVERROR_EOF;
	}
	const auto count = static_cast<int>(std::min<int64_t>(left, buf_size));
	std::memcpy(buf, reader->data + reader->pos, static_cast<size_t>(count));
	reader->pos += count;
	return count;
}

int64_t SeekMemory(void* opaque, int64_t offset, int whence) {
	auto* reader = static_cast<MemoryReader*>(opaque);
	if ((whence & AVSEEK_SIZE) != 0) {
		return reader->size;
	}
	int64_t target = 0;
	switch (whence & ~AVSEEK_FORCE) {
		case SEEK_SET: target = offset; break;
		case SEEK_CUR: target = reader->pos + offset; break;
		case SEEK_END: target = reader->size + offset; break;
		default: return AVERROR(EINVAL);
	}
	if (target < 0 || target > reader->size) {
		return AVERROR(EINVAL);
	}
	reader->pos = target;
	return target;
}

struct AvioDeleter {
	void operator()(AVIOContext* io) const {
		if (io != nullptr) {
			av_freep(&io->buffer);
			avio_context_free(&io);
		}
	}
};
struct FormatDeleter {
	void operator()(AVFormatContext* c) const { avformat_close_input(&c); }
};
struct CodecDeleter {
	void operator()(AVCodecContext* c) const { avcodec_free_context(&c); }
};
struct PacketDeleter {
	void operator()(AVPacket* p) const { av_packet_free(&p); }
};
struct FrameDeleter {
	void operator()(AVFrame* f) const { av_frame_free(&f); }
};
struct SwrDeleter {
	void operator()(SwrContext* s) const { swr_free(&s); }
};

} // namespace

TitleSound::Sound TitleSound::Decode(const QByteArray& data, const QPromise<Sound>& promise) {
	constexpr size_t MaxSamples = (128u << 20u) / sizeof(float);
	constexpr int    IoBufSize  = 32 * 1024;

	MemoryReader reader {reinterpret_cast<const uint8_t*>(data.constData()), data.size(), 0};

	// Declared in destruction-safe order: the format context is closed before the custom AVIO.
	std::unique_ptr<AVIOContext, AvioDeleter>       io;
	std::unique_ptr<AVFormatContext, FormatDeleter> format;
	std::unique_ptr<AVCodecContext, CodecDeleter>   codec;
	std::unique_ptr<SwrContext, SwrDeleter>         swr;
	std::unique_ptr<AVPacket, PacketDeleter>        packet(av_packet_alloc());
	std::unique_ptr<AVFrame, FrameDeleter>          frame(av_frame_alloc());
	std::unique_ptr<AVFrame, FrameDeleter>          converted(av_frame_alloc());
	if (!packet || !frame || !converted) {
		return {};
	}

	auto* io_buffer = static_cast<uint8_t*>(av_malloc(IoBufSize));
	if (io_buffer == nullptr) {
		return {};
	}
	io.reset(avio_alloc_context(io_buffer, IoBufSize, 0, &reader, ReadMemory, nullptr,
	                            SeekMemory));
	if (!io) {
		av_free(io_buffer);
		return {};
	}

	AVFormatContext* raw_format = avformat_alloc_context();
	if (raw_format == nullptr) {
		return {};
	}
	raw_format->pb     = io.get();
	raw_format->flags |= AVFMT_FLAG_CUSTOM_IO;
	if (avformat_open_input(&raw_format, nullptr, nullptr, nullptr) < 0) {
		return {}; // raw_format is freed by FFmpeg on failure
	}
	format.reset(raw_format);
	if (avformat_find_stream_info(format.get(), nullptr) < 0) {
		return {};
	}
	const int stream_index =
	    av_find_best_stream(format.get(), AVMEDIA_TYPE_AUDIO, -1, -1, nullptr, 0);
	if (stream_index < 0) {
		return {};
	}
	const AVCodecParameters* params  = format->streams[stream_index]->codecpar;
	const AVCodec*           decoder = avcodec_find_decoder(params->codec_id);
	if (decoder == nullptr) {
		return {};
	}
	codec.reset(avcodec_alloc_context3(decoder));
	if (!codec || avcodec_parameters_to_context(codec.get(), params) < 0 ||
	    avcodec_open2(codec.get(), decoder, nullptr) < 0) {
		return {};
	}

	Sound sound;
	bool  failed = false;

	// Converts one decoded frame (or flushes with nullptr) to packed float32 and appends it.
	auto append = [&](const AVFrame* in) -> bool {
		if (in != nullptr && !swr) {
			SwrContext* raw_swr = nullptr;
			AVChannelLayout layout {};
			if (av_channel_layout_copy(&layout, &in->ch_layout) < 0) {
				return false;
			}
			const int r = swr_alloc_set_opts2(&raw_swr, &layout, AV_SAMPLE_FMT_FLT, in->sample_rate,
			                                  &in->ch_layout,
			                                  static_cast<AVSampleFormat>(in->format),
			                                  in->sample_rate, 0, nullptr);
			av_channel_layout_uninit(&layout);
			swr.reset(raw_swr);
			if (r < 0 || swr_init(swr.get()) < 0) {
				return false;
			}
			sound.channels = in->ch_layout.nb_channels;
			sound.rate     = in->sample_rate;
		}
		if (!swr) {
			return true;
		}
		av_frame_unref(converted.get());
		converted->format      = AV_SAMPLE_FMT_FLT;
		converted->sample_rate = sound.rate;
		if (av_channel_layout_copy(&converted->ch_layout, &codec->ch_layout) < 0 ||
		    (in != nullptr && av_channel_layout_copy(&converted->ch_layout, &in->ch_layout) < 0)) {
			return false;
		}
		if (swr_convert_frame(swr.get(), converted.get(), in) < 0) {
			return false;
		}
		if (converted->nb_samples <= 0) {
			return true;
		}
		const auto samples = static_cast<size_t>(converted->nb_samples) *
		                     static_cast<size_t>(sound.channels);
		if (samples > MaxSamples - sound.pcm.size()) {
			return false;
		}
		const auto* pcm = reinterpret_cast<const float*>(converted->extended_data[0]);
		sound.pcm.insert(sound.pcm.end(), pcm, pcm + samples);
		return true;
	};

	auto drain = [&]() -> bool {
		for (;;) {
			const int r = avcodec_receive_frame(codec.get(), frame.get());
			if (r == AVERROR(EAGAIN) || r == AVERROR_EOF) {
				return true;
			}
			if (r < 0) {
				return false;
			}
			const bool ok = append(frame.get());
			av_frame_unref(frame.get());
			if (!ok) {
				return false;
			}
		}
	};

	while (!failed) {
		if (promise.isCanceled()) {
			return {};
		}
		const int r = av_read_frame(format.get(), packet.get());
		if (r < 0) {
			break; // EOF or read error: flush what was decoded
		}
		if (packet->stream_index == stream_index) {
			if (avcodec_send_packet(codec.get(), packet.get()) < 0 || !drain()) {
				failed = true;
			}
		}
		av_packet_unref(packet.get());
	}
	if (failed || promise.isCanceled()) {
		return {};
	}
	if (avcodec_send_packet(codec.get(), nullptr) < 0 || !drain() || !append(nullptr)) {
		return {};
	}
	if (promise.isCanceled() || sound.pcm.empty() || sound.channels <= 0 || sound.rate <= 0) {
		return {};
	}
	return sound;
}

TitleSound::TitleSound(QObject* parent): QObject(parent) {
	m_decode_pool.setMaxThreadCount(1);
	connect(&m_decode, &QFutureWatcher<Sound>::finished, this, [this] {
		if (m_decode.isCanceled() || m_decode.future().resultCount() == 0) {
			return;
		}
		auto sound = m_decode.future().takeResult();
		if (sound.pcm.empty()) {
			qWarning() << "Cannot decode title sound:" << m_base;
			return;
		}
		m_audio_initialized = SDL_InitSubSystem(SDL_INIT_AUDIO);
		if (m_audio_initialized) {
			const SDL_AudioSpec spec {SDL_AUDIO_F32, sound.channels, sound.rate};
			m_stream = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, nullptr,
			                                     nullptr);
		}
		if (m_stream == nullptr ||
		    !SDL_PutAudioStreamData(m_stream, sound.pcm.data(),
		                            static_cast<int>(sound.pcm.size() * sizeof(float))) ||
		    !SDL_FlushAudioStream(m_stream) || !SDL_ResumeAudioStreamDevice(m_stream)) {
			qWarning() << "Cannot play title sound:" << SDL_GetError();
			Stop();
		}
	});
}

TitleSound::~TitleSound() {
	m_decode.cancel();
	Stop();
}

void TitleSound::SetTitle(const QString& base) {
	if (base == m_base) {
		return;
	}
	m_decode.cancel();
	Stop();
	m_base = base;
	if (!base.isEmpty()) {
		m_decode.setFuture(QtConcurrent::run(&m_decode_pool, [base](QPromise<Sound>& promise) {
			const auto data =
			    GameContent::ReadFile(base, QStringLiteral("sce_sys/snd0.at9"), 32u << 20u);
			if (!data.isEmpty() && !promise.isCanceled()) {
				promise.addResult(Decode(data, promise));
			}
		}));
	}
}

void TitleSound::Stop() {
	if (m_stream != nullptr) {
		SDL_DestroyAudioStream(m_stream);
		m_stream = nullptr;
	}
	if (m_audio_initialized) {
		SDL_QuitSubSystem(SDL_INIT_AUDIO);
		m_audio_initialized = false;
	}
}
