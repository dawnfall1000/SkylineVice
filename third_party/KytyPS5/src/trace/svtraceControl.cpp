#include "trace/svtrace.h"

#include "trace/svtraceInternal.h"

#include "trace/svtraceHle.h"

#ifndef SVTRACE_STANDALONE
#include "trace/svtraceProbe.h"
#endif

#include <algorithm>
#include <array>
#include <chrono>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <mutex>
#include <thread>

#if !defined(SVTRACE_STANDALONE)
#include "kytyGitVersion.h"
#include "loader/systemContent.h"
#endif

#ifdef _WIN32
extern "C" __declspec(dllimport) void* __stdcall GetCurrentThread();
extern "C" __declspec(dllimport) int __stdcall SetThreadPriority(void*, int);
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentProcessId();
#endif

// Environment, control file, flip boundaries, meta.json and the C ABI for the arena.

namespace SvTrace {

namespace {

using Internal::ControlCommand;

Internal::Config               g_cfg;
std::atomic<uint64_t>          g_flip_count {0};
std::atomic<int64_t>           g_last_flip_ns {-1}; // steady ns of the last OnFlip, -1 before any
std::atomic<ProbeControlFn>    g_probe_control {nullptr};
std::once_flag                 g_thread_once;
std::mutex                     g_sha_mutex;
std::string                    g_elf_sha256; // computed once by the poll thread (or from env)

int64_t SteadyNs() {
	return std::chrono::duration_cast<std::chrono::nanoseconds>(
	           std::chrono::steady_clock::now().time_since_epoch())
	    .count();
}

const char* Env(const char* name) {
	const char* value = std::getenv(name);
	return value != nullptr && *value != 0 ? value : nullptr;
}

std::string_view Trim(std::string_view s) {
	while (!s.empty() && (s.front() == ' ' || s.front() == '\t' || s.front() == '\r' || s.front() == '\n')) {
		s.remove_prefix(1);
	}
	while (!s.empty() && (s.back() == ' ' || s.back() == '\t' || s.back() == '\r' || s.back() == '\n')) {
		s.remove_suffix(1);
	}
	return s;
}

// Next whitespace-separated token; `s` advances past it.
std::string_view Token(std::string_view& s) {
	s = Trim(s);
	size_t end = 0;
	while (end < s.size() && s[end] != ' ' && s[end] != '\t') {
		end++;
	}
	auto token = s.substr(0, end);
	s.remove_prefix(end);
	s = Trim(s);
	return token;
}

// "hle" (svtraceHle.cpp) is opt-in only: "all" keeps meaning the six capture channels (63).
constexpr std::array<std::pair<const char*, Channel>, 7> kChannelNames {{{"agc", Channel::Agc},
                                                                          {"gpu", Channel::Gpu},
                                                                          {"probe", Channel::Probe},
                                                                          {"res", Channel::Res},
                                                                          {"shader", Channel::Shader},
                                                                          {"image", Channel::Image},
                                                                          {"hle", Channel::Hle}}};

std::string ChannelsJson(uint32_t mask) {
	std::string out = "[";
	for (const auto& [name, channel]: kChannelNames) {
		if ((mask & static_cast<uint32_t>(channel)) != 0) {
			out += out.size() > 1 ? ",\"" : "\"";
			out += name;
			out += '"';
		}
	}
	return out + "]";
}

void PollThread() {
#ifdef _WIN32
	SetThreadPriority(GetCurrentThread(), -2); // THREAD_PRIORITY_LOWEST
#endif
	for (;;) {
		std::this_thread::sleep_for(std::chrono::seconds(1));
		// ELF identity for meta.json, off the GPU thread.
		{
			std::unique_lock lock {g_sha_mutex};
			if (g_elf_sha256.empty()) {
				const auto path = Internal::MainModulePath();
				if (!path.empty()) {
					lock.unlock();
					auto sha = Internal::FileSha256(path);
					lock.lock();
					g_elf_sha256 = sha.empty() ? "unavailable" : sha;
				}
			}
		}
		auto commands = Internal::TakeControlFile();
		if (!commands.empty()) {
			Internal::ApplyControl(commands, false);
		}
		{
			std::scoped_lock lock {Internal::WriterMutex()};
			if (Internal::CaptureFliplessLocked()) {
				// Runs that never flip: one frame per poll tick.
				Internal::FrameEventLocked(g_flip_count.load(), -1, "tick");
				Internal::CountFrameLocked();
			}
			Internal::FlushLocked();
		}
	}
}

// ---- SHA-256 (FIPS 180-4), for meta.json only ----
struct Sha256 {
	uint32_t h[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
	                 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
	uint8_t  block[64] {};
	size_t   used  = 0;
	uint64_t total = 0;

	static uint32_t Rotr(uint32_t x, uint32_t n) { return (x >> n) | (x << (32 - n)); }

	void Compress(const uint8_t* p) {
		static constexpr uint32_t k[64] = {
		    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
		    0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
		    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
		    0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
		    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
		    0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
		    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
		    0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
		    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
		    0xc67178f2};
		uint32_t w[64];
		for (int i = 0; i < 16; i++) {
			w[i] = (uint32_t(p[i * 4]) << 24u) | (uint32_t(p[i * 4 + 1]) << 16u) |
			       (uint32_t(p[i * 4 + 2]) << 8u) | uint32_t(p[i * 4 + 3]);
		}
		for (int i = 16; i < 64; i++) {
			const uint32_t s0 = Rotr(w[i - 15], 7) ^ Rotr(w[i - 15], 18) ^ (w[i - 15] >> 3u);
			const uint32_t s1 = Rotr(w[i - 2], 17) ^ Rotr(w[i - 2], 19) ^ (w[i - 2] >> 10u);
			w[i]              = w[i - 16] + s0 + w[i - 7] + s1;
		}
		uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
		for (int i = 0; i < 64; i++) {
			const uint32_t t1 = hh + (Rotr(e, 6) ^ Rotr(e, 11) ^ Rotr(e, 25)) + ((e & f) ^ (~e & g)) + k[i] + w[i];
			const uint32_t t2 = (Rotr(a, 2) ^ Rotr(a, 13) ^ Rotr(a, 22)) + ((a & b) ^ (a & c) ^ (b & c));
			hh = g;
			g  = f;
			f  = e;
			e  = d + t1;
			d  = c;
			c  = b;
			b  = a;
			a  = t1 + t2;
		}
		h[0] += a;
		h[1] += b;
		h[2] += c;
		h[3] += d;
		h[4] += e;
		h[5] += f;
		h[6] += g;
		h[7] += hh;
	}

	void Update(const void* data, size_t size) {
		const auto* p = static_cast<const uint8_t*>(data);
		total += size;
		while (size > 0) {
			const size_t n = std::min(size, sizeof(block) - used);
			std::memcpy(block + used, p, n);
			used += n;
			p += n;
			size -= n;
			if (used == sizeof(block)) {
				Compress(block);
				used = 0;
			}
		}
	}

	std::string Hex() {
		const uint64_t bits = total * 8;
		const uint8_t  one  = 0x80;
		Update(&one, 1);
		const uint8_t zero = 0;
		while (used != 56) {
			Update(&zero, 1);
		}
		uint8_t length[8];
		for (int i = 0; i < 8; i++) {
			length[i] = static_cast<uint8_t>(bits >> (56 - 8 * i));
		}
		Update(length, 8);
		std::string out;
		char        buf[9];
		for (const uint32_t v: h) {
			std::snprintf(buf, sizeof(buf), "%08x", v);
			out += buf;
		}
		return out;
	}
};

} // namespace

namespace Internal {

uint32_t ParseChannels(std::string_view list) {
	uint32_t mask = 0;
	while (!list.empty()) {
		const size_t     comma = list.find_first_of(", ");
		std::string_view token = Trim(list.substr(0, comma));
		list.remove_prefix(comma == std::string_view::npos ? list.size() : comma + 1);
		if (token == "all") {
			mask |= 63u;
			continue;
		}
		for (const auto& [name, channel]: kChannelNames) {
			if (token == name) {
				mask |= static_cast<uint32_t>(channel);
			}
		}
	}
	return mask;
}

std::vector<uint64_t> ParseAtList(std::string_view list) {
	std::vector<uint64_t> out;
	while (!list.empty()) {
		const size_t     comma = list.find(',');
		std::string_view token = Trim(list.substr(0, comma));
		list.remove_prefix(comma == std::string_view::npos ? list.size() : comma + 1);
		if (token.empty() || token.find_first_not_of("0123456789") != std::string_view::npos) {
			continue;
		}
		out.push_back(std::strtoull(std::string(token).c_str(), nullptr, 10));
	}
	return out;
}

bool ParseControlLine(std::string_view line, ControlCommand& out) {
	line = Trim(line);
	if (line.empty() || line.front() == '#') {
		return false;
	}
	std::string_view rest = line;
	const auto       verb = Token(rest);
	out                   = ControlCommand {};
	if (verb == "capture") {
		out.kind = ControlCommand::Kind::Capture;
		if (!rest.empty()) {
			const auto n = Token(rest);
			if (n.find_first_not_of("0123456789") != std::string_view::npos || n.size() > 6) {
				return false;
			}
			out.frames = std::atoi(std::string(n).c_str());
		}
		return true;
	}
	if (verb == "stop") {
		out.kind = ControlCommand::Kind::Stop;
		return true;
	}
	if (verb == "hle-dump") {
		out.kind = ControlCommand::Kind::HleDump;
		out.arg  = std::string(rest);
		return true;
	}
	if (verb == "mark") {
		out.kind = ControlCommand::Kind::Mark;
		out.arg  = std::string(rest);
		return true;
	}
	if (verb == "probes") {
		if (Token(rest) == "reload") {
			out.kind = ControlCommand::Kind::ProbesReload;
			return true;
		}
		return false;
	}
	if (verb == "probe") {
		const auto state = Token(rest);
		const auto name  = Token(rest);
		if (name.empty() || (state != "on" && state != "off")) {
			return false;
		}
		out.kind = state == "on" ? ControlCommand::Kind::ProbeOn : ControlCommand::Kind::ProbeOff;
		out.arg  = std::string(name);
		return true;
	}
	return false;
}

std::vector<ControlCommand> TakeControlFile() {
	std::vector<ControlCommand> commands;
	const auto&                 root = Cfg().root;
	if (root.empty()) {
		return commands;
	}
	const auto      path = root / "control";
	std::error_code ec;
	if (!std::filesystem::exists(path, ec)) {
		return commands;
	}
	// Rename first: lines appended while we read land in a new control file, not lost.
	static std::atomic<uint32_t> take_seq {0};
	const auto taken = root / ("control.taken." + std::to_string(take_seq.fetch_add(1)));
	std::filesystem::rename(path, taken, ec);
	if (ec) {
		return commands;
	}
	{
		std::ifstream in(taken);
		std::string   line;
		while (std::getline(in, line)) {
			ControlCommand command;
			if (ParseControlLine(line, command)) {
				commands.push_back(std::move(command));
			} else if (!Trim(line).empty() && Trim(line).front() != '#') {
				Mark("svtrace: unknown control line: " + line);
			}
		}
	}
	std::filesystem::remove(taken, ec);
	return commands;
}

void ApplyControl(const std::vector<ControlCommand>& commands, bool from_flip) {
	for (const auto& c: commands) {
		switch (c.kind) {
			case ControlCommand::Kind::Capture: {
				std::scoped_lock lock {WriterMutex()};
				const int64_t    last    = g_last_flip_ns.load();
				const bool       flipping = last >= 0 && SteadyNs() - last < 2'000'000'000;
				if (from_flip || flipping) {
					SetPendingLocked(c.frames); // begins at this (or the next) flip
				} else if (!CaptureActiveLocked()) {
					BeginCaptureLocked(g_flip_count.load(), c.frames > 0 ? c.frames : Cfg().frames_default,
					                   true);
					FrameEventLocked(g_flip_count.load(), -1, "begin");
				}
				break;
			}
			case ControlCommand::Kind::Stop: {
				// Probe removal can wait for guest RIPs and can emit status records. Do not
				// take the writer lock until it is done.
				if (auto* fn = g_probe_control.load()) {
					fn("stop", {});
				}
				std::scoped_lock lock {WriterMutex()};
				TakePendingLocked();
				if (CaptureActiveLocked()) {
					FrameEventLocked(g_flip_count.load(), -1, "stop");
					EndCaptureLocked("stopped");
				}
				FlushLocked();
				break;
			}
			case ControlCommand::Kind::Mark: Mark(c.arg); break;
			case ControlCommand::Kind::HleDump: {
				// Same dump as <dir>/control-hle (svtraceHle.cpp); no-op unless the hle channel is on.
				const std::string reason = c.arg.empty() ? std::string("control") : c.arg;
				Hle::Dump(reason.c_str());
				break;
			}
			case ControlCommand::Kind::ProbesReload:
			case ControlCommand::Kind::ProbeOn:
			case ControlCommand::Kind::ProbeOff: {
				const char* verb = c.kind == ControlCommand::Kind::ProbesReload ? "reload"
				                   : c.kind == ControlCommand::Kind::ProbeOn    ? "on"
				                                                                : "off";
				if (auto* fn = g_probe_control.load()) {
					fn(verb, c.arg);
				} else {
					Mark(std::string("svtrace: probe control '") + verb + " " + c.arg +
					     "' ignored (no probe layer)");
				}
				break;
			}
		}
	}
}

const Config& Cfg() { return g_cfg; }

bool Init() {
	static const bool enabled = [] {
		const char* dir = Env("KYTY_SVTRACE");
		if (dir == nullptr) {
			return false;
		}
		g_cfg.root = dir;
		std::error_code ec;
		std::filesystem::create_directories(g_cfg.root, ec);
		const char* channels = Env("KYTY_SVTRACE_CHANNELS");
		g_cfg.channels       = ParseChannels(channels != nullptr ? channels : "agc,gpu,probe,res");
		if (const char* frames = Env("KYTY_SVTRACE_FRAMES")) {
			g_cfg.frames_default = std::max(1, std::atoi(frames));
		}
		if (const char* at = Env("KYTY_SVTRACE_AT")) {
			g_cfg.at = ParseAtList(at);
		}
		if (const char* probes = Env("KYTY_SVTRACE_PROBES")) {
			g_cfg.probes_spec = probes;
		}
		if (const char* mode = Env("KYTY_SVTRACE_MODE")) {
			g_cfg.mode = mode;
		} else {
			g_cfg.mode = Env("SKYLINEVICE_KYTY_PLAN") != nullptr ? "bridge" : "stock";
		}
		if (const char* sha = Env("KYTY_SVTRACE_ELF_SHA256")) {
			g_elf_sha256 = sha;
		}
		g_probes_on.store((g_cfg.channels & static_cast<uint32_t>(Channel::Probe)) != 0);
		std::atexit([] {
			std::scoped_lock lock {WriterMutex()};
			CloseAllLocked();
		});
		return true;
	}();
	return enabled;
}

std::string MetaJson(uint64_t flip_begin, int64_t flip_end, int frames, uint64_t events, bool flipless,
                     const char* status) {
	std::string out = "{\"format\":\"svtrace-1\"";
	auto        str = [&out](const char* key, std::string_view value) {
        out += ",\"";
        out += key;
        out += "\":\"";
        AppendEscaped(out, value);
        out += '"';
	};
	auto num = [&out](const char* key, int64_t value) {
		out += ",\"";
		out += key;
		out += "\":";
		out += std::to_string(value);
	};
	std::string title_id;
#if !defined(SVTRACE_STANDALONE)
	Loader::SystemContentParamSfoGetString("TITLE_ID", &title_id);
#endif
	str("title_id", title_id);
	{
		std::scoped_lock lock {g_sha_mutex};
		str("elf_sha256", g_elf_sha256.empty() ? "pending" : g_elf_sha256);
	}
	char image[96];
	std::snprintf(image, sizeof(image), ",\"image\":{\"base\":\"%" PRIx64 "\",\"size\":\"%" PRIx64 "\"}",
	              MainModuleBase(), MainModuleSize());
	out += image;
	out += ",\"modules\":";
	out += ModulesJson();
	out += ",\"kyty\":{\"revision\":\"";
#if !defined(SVTRACE_STANDALONE)
	AppendEscaped(out, KYTY_GIT_REVISION);
	out += "\",\"hash\":\"";
	AppendEscaped(out, KYTY_GIT_HASH);
	out += "\",\"label\":\"";
	AppendEscaped(out, KYTY_BUILD_LABEL);
#else
	out += "standalone\",\"hash\":\"\",\"label\":\"";
#endif
	out += "\",\"pinned\":\"";
	AppendEscaped(out, Env("KYTY_SVTRACE_KYTY_PINNED") != nullptr ? Env("KYTY_SVTRACE_KYTY_PINNED") : "");
	out += "\",\"skylinevice\":\"";
	AppendEscaped(out, Env("KYTY_SVTRACE_SV_COMMIT") != nullptr ? Env("KYTY_SVTRACE_SV_COMMIT") : "");
	out += "\"}";
	str("mode", Cfg().mode);
	out += ",\"channels\":";
	out += ChannelsJson(Cfg().channels);
	num("channel_mask", Cfg().channels);
	num("flip_begin", static_cast<int64_t>(flip_begin));
	if (flip_end >= 0) {
		num("flip_end", flip_end);
	} else {
		out += ",\"flip_end\":null";
	}
	num("frames", frames);
	out += flipless ? ",\"flipless\":true" : ",\"flipless\":false";
	num("events", static_cast<int64_t>(events));
	str("status", status);
	str("probes", Cfg().probes_spec);
#ifdef _WIN32
	num("pid", static_cast<int64_t>(GetCurrentProcessId()));
#endif
	out += ",\"clock\":{\"source\":\"steady_clock\",\"unit\":\"ns\",\"t\":\"since capture start\"";
	num("written_unix_ns", std::chrono::duration_cast<std::chrono::nanoseconds>(
	                           std::chrono::system_clock::now().time_since_epoch())
	                           .count());
	num("written_steady_ns", SteadyNs());
	out += "}}";
	return out;
}

std::string Sha256Hex(const void* data, size_t size) {
	Sha256 sha;
	sha.Update(data, size);
	return sha.Hex();
}

std::string FileSha256(const std::filesystem::path& path) {
	std::ifstream in(path, std::ios::binary);
	if (!in) {
		return {};
	}
	Sha256            sha;
	std::vector<char> buf(1 << 20);
	while (in) {
		in.read(buf.data(), static_cast<std::streamsize>(buf.size()));
		sha.Update(buf.data(), static_cast<size_t>(in.gcount()));
	}
	return sha.Hex();
}

} // namespace Internal

bool Enabled() {
	if (!Internal::Init()) {
		return false;
	}
	std::call_once(g_thread_once, [] { std::thread(PollThread).detach(); });
	return true;
}

uint32_t SelectedChannels() { return Enabled() ? g_cfg.channels : 0; }

bool SessionOn(Channel c) { return Enabled() && (g_cfg.channels & static_cast<uint32_t>(c)) != 0; }

uint64_t FlipIndex() { return g_flip_count.load(); }

void SetProbeControl(ProbeControlFn fn) { g_probe_control.store(fn); }

void OnGuestImageMapped() {
	if (!Enabled()) return;
#ifndef SVTRACE_STANDALONE
	SetProbeControl([](std::string_view command, std::string_view name) {
		if (command == "reload") {
			Probe::ReloadFromEnv();
		} else if (command == "on" || command == "off") {
			Probe::SetEnabled(name, command == "on");
		} else if (command == "stop") {
			Probe::RemoveAll();
		}
	});
	Probe::InstallFromEnv();
#endif
}

void RequestCapture(int frames) {
	if (!Enabled()) {
		return;
	}
	std::scoped_lock lock {Internal::WriterMutex()};
	Internal::SetPendingLocked(frames);
}

void OnFlip(int flip_index) {
	if (!Enabled()) {
		return;
	}
	const uint64_t flip = g_flip_count.fetch_add(1);
	g_last_flip_ns.store(SteadyNs());
	{
		std::scoped_lock lock {Internal::WriterMutex()};
		if (Internal::CaptureActiveLocked()) {
			Internal::FrameEventLocked(flip, flip_index, "end");
			if (!Internal::CountFrameLocked()) {
				Internal::FrameEventLocked(flip, flip_index, "begin");
			}
		}
	}
	const auto commands = Internal::TakeControlFile();
	if (!commands.empty()) {
		Internal::ApplyControl(commands, true);
	}
	std::scoped_lock lock {Internal::WriterMutex()};
	for (const uint64_t at: g_cfg.at) {
		if (at == flip) {
			Internal::SetPendingLocked(0);
		}
	}
	if (!Internal::CaptureActiveLocked()) {
		if (const int frames = Internal::TakePendingLocked(); frames > 0) {
			Internal::BeginCaptureLocked(flip, frames, false);
			Internal::FrameEventLocked(flip, flip_index, "begin");
		}
	}
}

void Mark(std::string_view text) {
	if (!Enabled()) {
		return;
	}
	Event event(Channel::Agc, "mark");
	event.U("flip", g_flip_count.load()).S("text", text);
	if (g_active_channels.load() == 0) {
		event.ToProbeLog();
	}
	event.Commit();
}

} // namespace SvTrace

// ---- C ABI (skylinevice_arena.dll) ----

extern "C" {

SVTRACE_EXPORT uint32_t sv_trace_abi_version() { return 1; }

SVTRACE_EXPORT int sv_trace_enabled() { return SvTrace::Enabled() ? 1 : 0; }

SVTRACE_EXPORT int sv_trace_capture_active(uint32_t channel_mask) {
	const uint32_t active = SvTrace::g_active_channels.load(std::memory_order_relaxed);
	return active != 0 && (channel_mask == 0 || (active & channel_mask) != 0) ? 1 : 0;
}

SVTRACE_EXPORT uint64_t sv_trace_emit(const char* kind, const char* json_fields) {
	if (kind == nullptr || SvTrace::g_active_channels.load(std::memory_order_relaxed) == 0) {
		return 0;
	}
	SvTrace::Event event(SvTrace::Channel::Agc, kind);
	if (json_fields != nullptr) {
		event.RawFields(json_fields);
	}
	return event.Commit();
}

SVTRACE_EXPORT size_t sv_trace_capture_dir(char* buf, size_t size) {
	const auto dir = SvTrace::CaptureDir();
	if (dir.empty()) {
		if (buf != nullptr && size > 0) {
			buf[0] = 0;
		}
		return 0;
	}
	const auto utf8 = dir.u8string();
	const auto len  = utf8.size();
	if (buf != nullptr && size > 0) {
		const size_t n = std::min(len, size - 1);
		std::memcpy(buf, utf8.data(), n);
		buf[n] = 0;
	}
	return len;
}

SVTRACE_EXPORT void sv_trace_request_capture(int frames) { SvTrace::RequestCapture(frames); }

SVTRACE_EXPORT void sv_trace_mark(const char* text) {
	if (text != nullptr) {
		SvTrace::Mark(text);
	}
}

SVTRACE_EXPORT uint64_t sv_trace_flip_index() { return SvTrace::FlipIndex(); }

// Bridge mode: the arena owns presentation, so Kyty's own flip handler never runs. The arena's
// present owner calls this once per title flip to drive capture windows and control polling.
SVTRACE_EXPORT void sv_trace_on_flip(int flip) { SvTrace::OnFlip(flip); }

} // extern "C"
