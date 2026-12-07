#include "trace/svtrace.h"
#include "trace/svtraceProbe.h"

#include <chrono>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <map>
#include <mutex>
#include <vector>

#ifdef _WIN32
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentThreadId();
extern "C" __declspec(dllimport) size_t __stdcall VirtualQuery(const void*, void*, size_t);
#endif

namespace SvTrace {

std::atomic<uint32_t> g_active_channels {0};
std::atomic<bool>     g_probes_on {false};

namespace {

struct Module {
	std::string name;
	uint64_t    base = 0;
	uint64_t    size = 0;
	bool        main = false;
};

struct Range {
	uint64_t end = 0;
	uint64_t seq = 0;
};

std::mutex                g_mutex;
std::vector<Module>       g_modules;
std::filesystem::path     g_root;
std::filesystem::path     g_capture_dir;
FILE*                     g_events    = nullptr;
FILE*                     g_probe_log = nullptr;
uint64_t                  g_seq       = 0;
uint32_t                  g_channels  = 0;
int                       g_frames_left      = 0;
int                       g_frames_default   = 2;
int                       g_pending_frames   = 0;
int                       g_capture_seq      = 0;
std::vector<int>          g_capture_at;
std::map<uint64_t, Range> g_command_writes;
std::map<uint64_t, Range> g_submits;
std::chrono::steady_clock::time_point g_capture_start;

thread_local uint64_t t_current_call = 0;

bool Init() {
	static const bool enabled = [] {
		const char* dir = std::getenv("KYTY_SVTRACE");
		if (dir == nullptr || *dir == 0) {
			return false;
		}
		g_root = dir;
		std::error_code ec;
		std::filesystem::create_directories(g_root, ec);
		const char* channels = std::getenv("KYTY_SVTRACE_CHANNELS");
		const std::string list = channels != nullptr ? channels : "agc,gpu,probe,res";
		const std::pair<const char*, Channel> names[] = {
		    {"agc", Channel::Agc},       {"gpu", Channel::Gpu},     {"probe", Channel::Probe},
		    {"res", Channel::Res},       {"shader", Channel::Shader}, {"image", Channel::Image}};
		for (const auto& [name, channel]: names) {
			if (list.find(name) != std::string::npos) {
				g_channels |= static_cast<uint32_t>(channel);
			}
		}
		if (const char* frames = std::getenv("KYTY_SVTRACE_FRAMES")) {
			g_frames_default = std::max(1, std::atoi(frames));
		}
		if (const char* at = std::getenv("KYTY_SVTRACE_AT")) {
			for (const char* p = at; *p != 0;) {
				g_capture_at.push_back(std::atoi(p));
				while (*p != 0 && *p != ',') {
					p++;
				}
				if (*p == ',') {
					p++;
				}
			}
		}
		g_probe_log = std::fopen((g_root / "probes.jsonl").string().c_str(), "a");
		g_probes_on.store((g_channels & static_cast<uint32_t>(Channel::Probe)) != 0);
		return true;
	}();
	return enabled;
}

unsigned long Tid() {
#ifdef _WIN32
	return GetCurrentThreadId();
#else
	return 0;
#endif
}

void AppendEscaped(std::string& out, std::string_view text) {
	for (const char c: text) {
		if (c == '"' || c == '\\') {
			out += '\\';
			out += c;
		} else if (static_cast<unsigned char>(c) < 0x20) {
			char buf[8];
			std::snprintf(buf, sizeof(buf), "\\u%04x", c);
			out += buf;
		} else {
			out += c;
		}
	}
}

void AppendGuest(std::string& out, GuestAddr a) {
	char buf[64];
	if (a.valid) {
		std::snprintf(buf, sizeof(buf), "{\"m\":%u,\"va\":\"%08" PRIX64 "\"}", a.module, a.va);
	} else {
		std::snprintf(buf, sizeof(buf), "{\"host\":\"%" PRIx64 "\"}", a.va);
	}
	out += buf;
}

// Caller holds g_mutex.
void BeginCapture(int flip, int frames) {
	char name[64];
	std::snprintf(name, sizeof(name), "cap-%03d-flip%d", ++g_capture_seq, flip);
	g_capture_dir = g_root / name;
	std::error_code ec;
	std::filesystem::create_directories(g_capture_dir, ec);
	g_events = std::fopen((g_capture_dir / "events.jsonl").string().c_str(), "w");
	if (g_events == nullptr) {
		return;
	}
	std::setvbuf(g_events, nullptr, _IOFBF, 1 << 20);
	if (FILE* meta = std::fopen((g_capture_dir / "meta.json").string().c_str(), "w")) {
		std::fprintf(meta, "{\"flip\":%d,\"frames\":%d,\"channels\":%u,\"modules\":[", flip, frames,
		             g_channels);
		for (size_t i = 0; i < g_modules.size(); i++) {
			std::string escaped;
			AppendEscaped(escaped, g_modules[i].name);
			std::fprintf(meta, "%s{\"index\":%zu,\"name\":\"%s\",\"base\":\"%" PRIx64
			                   "\",\"size\":\"%" PRIx64 "\",\"main\":%s}",
			             i != 0 ? "," : "", i, escaped.c_str(), g_modules[i].base, g_modules[i].size,
			             g_modules[i].main ? "true" : "false");
		}
		std::fprintf(meta, "]}\n");
		std::fclose(meta);
	}
	g_frames_left   = frames;
	g_capture_start = std::chrono::steady_clock::now();
	g_active_channels.store(g_channels);
}

// Caller holds g_mutex.
void EndCapture() {
	g_active_channels.store(0);
	if (g_events != nullptr) {
		std::fclose(g_events);
		g_events = nullptr;
	}
}

// Caller holds g_mutex.
void PollControl() {
	const auto path = g_root / "control";
	std::error_code ec;
	if (!std::filesystem::exists(path, ec)) {
		return;
	}
	std::ifstream in(path);
	std::string   line;
	while (std::getline(in, line)) {
		if (line.rfind("capture", 0) == 0) {
			const int frames = line.size() > 8 ? std::atoi(line.c_str() + 8) : 0;
			g_pending_frames = frames > 0 ? frames : g_frames_default;
		} else if (line.rfind("stop", 0) == 0) {
			EndCapture();
		}
	}
	in.close();
	std::filesystem::remove(path, ec);
}

uint64_t Lookup(const std::map<uint64_t, Range>& map, uint64_t addr) {
	auto it = map.upper_bound(addr);
	if (it == map.begin()) {
		return 0;
	}
	--it;
	return addr < it->second.end ? it->second.seq : 0;
}

void Note(std::map<uint64_t, Range>& map, uint64_t addr, uint64_t end, uint64_t seq) {
	// Command buffers are reused every few frames: drop ranges the new one overlaps.
	auto it = map.lower_bound(addr);
	if (it != map.begin()) {
		auto prev = std::prev(it);
		if (prev->second.end > addr) {
			it = prev;
		}
	}
	while (it != map.end() && it->first < end) {
		it = map.erase(it);
	}
	map[addr] = {end, seq};
}

bool Readable(uint64_t address, uint64_t size) {
#ifdef _WIN32
	struct Mbi {
		void*         base;
		void*         allocation_base;
		unsigned long allocation_protect;
		unsigned short partition;
		size_t        region_size;
		unsigned long state;
		unsigned long protect;
		unsigned long type;
	} mbi {};
	if (VirtualQuery(reinterpret_cast<const void*>(address), &mbi, sizeof(mbi)) == 0) {
		return false;
	}
	const bool committed = mbi.state == 0x1000;
	const bool guarded   = (mbi.protect & 0x101) != 0; // PAGE_NOACCESS | PAGE_GUARD
	const auto end       = reinterpret_cast<uint64_t>(mbi.base) + mbi.region_size;
	return committed && !guarded && address + size <= end;
#else
	return true;
#endif
}

bool IsCode(GuestAddr a) { return a.valid; }

} // namespace

bool Enabled() { return Init(); }

void RegisterModule(std::string_view name, uint64_t base, uint64_t size, bool main_image) {
	std::scoped_lock lock {g_mutex};
	g_modules.push_back({std::string(name), base, size, main_image});
}

void OnGuestImageMapped() {
	if (Init()) Probe::InstallFromEnv();
}

void RequestCapture(int frames) {
	if (!Init()) {
		return;
	}
	std::scoped_lock lock {g_mutex};
	g_pending_frames = frames > 0 ? frames : g_frames_default;
}

void OnFlip(int flip_index) {
	if (!Init()) {
		return;
	}
	std::scoped_lock lock {g_mutex};
	if (g_events != nullptr) {
		std::fprintf(g_events, "{\"seq\":%" PRIu64 ",\"k\":\"frame\",\"flip\":%d,\"phase\":\"end\"}\n",
		             ++g_seq, flip_index);
		if (--g_frames_left <= 0) {
			EndCapture();
		} else {
			std::fflush(g_events);
		}
	}
	PollControl();
	for (const int at: g_capture_at) {
		if (at == flip_index) {
			g_pending_frames = g_frames_default;
		}
	}
	if (g_events == nullptr && g_pending_frames > 0) {
		BeginCapture(flip_index, g_pending_frames);
		g_pending_frames = 0;
		if (g_events != nullptr) {
			std::fprintf(g_events,
			             "{\"seq\":%" PRIu64 ",\"k\":\"frame\",\"flip\":%d,\"phase\":\"begin\"}\n",
			             ++g_seq, flip_index);
		}
	}
}

void Mark(std::string_view text) {
	if (g_active_channels.load() != 0) {
		Event(Channel::Agc, "mark").S("text", text).Commit();
	}
}

GuestAddr ToGuest(uint64_t host_address) {
	// Module list only grows during load; readers after that see a stable vector.
	for (uint32_t i = 0; i < g_modules.size(); i++) {
		const auto& m = g_modules[i];
		if (host_address >= m.base && host_address < m.base + m.size) {
			return {i, host_address - m.base, true};
		}
	}
	return {0, host_address, false};
}

void CaptureChain(uint64_t rip, uint64_t rsp, uint64_t rbp, Chain& out) {
	out.count   = 0;
	out.scanned = false;
	if (const auto first = ToGuest(rip); first.valid) {
		out.at[out.count++] = first;
	}
	// Frame-pointer walk: each frame is {saved rbp, return address}.
	uint64_t frame = rbp;
	for (int depth = 0; depth < 64 && out.count < 24; depth++) {
		if (frame < rsp || (frame & 7u) != 0 || !Readable(frame, 16)) {
			break;
		}
		const auto* words = reinterpret_cast<const uint64_t*>(frame);
		const auto  ret   = ToGuest(words[1]);
		if (!IsCode(ret)) {
			break;
		}
		out.at[out.count++] = ret;
		if (words[0] <= frame) {
			break;
		}
		frame = words[0];
	}
	if (out.count >= 3) {
		return;
	}
	// Leaf or frame-pointer-less callers: scan the stack for words inside a guest module.
	out.scanned = true;
	const uint32_t keep = out.count;
	out.count           = keep;
	for (uint64_t slot = rsp & ~7ull; out.count < 24 && slot < rsp + 0x800; slot += 8) {
		if ((slot & 0xfffu) == 0 || slot == (rsp & ~7ull)) {
			if (!Readable(slot, 8)) {
				break;
			}
		}
		const auto value = ToGuest(*reinterpret_cast<const uint64_t*>(slot));
		if (value.valid && value.va >= 0x1000) {
			out.at[out.count++] = value;
		}
	}
}

void CaptureChain(void* return_address, void* frame, Chain& out) {
	const auto fp = reinterpret_cast<uint64_t>(frame);
	// An HLE function entered from guest code: [fp] is the guest rbp when the host function
	// keeps a frame pointer; the scan fallback covers the case where it does not.
	const uint64_t guest_rbp = Readable(fp, 16) ? *reinterpret_cast<const uint64_t*>(fp) : 0;
	CaptureChain(reinterpret_cast<uint64_t>(return_address), fp + 16, guest_rbp, out);
}

Event::Event(Channel c, const char* kind): m_channel(c) {
	m_line.reserve(256);
	char buf[96];
	std::snprintf(buf, sizeof(buf), "\"tid\":%lu,\"k\":\"%s\"", Tid(), kind);
	m_line = buf;
}

void Event::Key(const char* key) {
	m_line += ",\"";
	m_line += key;
	m_line += "\":";
}

Event& Event::U(const char* key, uint64_t v) {
	Key(key);
	m_line += std::to_string(v);
	return *this;
}

Event& Event::I(const char* key, int64_t v) {
	Key(key);
	m_line += std::to_string(v);
	return *this;
}

Event& Event::X(const char* key, uint64_t v) {
	Key(key);
	char buf[32];
	std::snprintf(buf, sizeof(buf), "\"%" PRIx64 "\"", v);
	m_line += buf;
	return *this;
}

Event& Event::S(const char* key, std::string_view v) {
	Key(key);
	m_line += '"';
	AppendEscaped(m_line, v);
	m_line += '"';
	return *this;
}

Event& Event::F(const char* key, double v) {
	Key(key);
	char buf[40];
	std::snprintf(buf, sizeof(buf), "%.9g", v);
	m_line += buf;
	return *this;
}

Event& Event::G(const char* key, GuestAddr v) {
	Key(key);
	AppendGuest(m_line, v);
	return *this;
}

Event& Event::C(const Chain& chain) {
	Key("chain");
	m_line += '[';
	for (uint32_t i = 0; i < chain.count; i++) {
		if (i != 0) {
			m_line += ',';
		}
		AppendGuest(m_line, chain.at[i]);
	}
	m_line += ']';
	if (chain.scanned) {
		m_line += ",\"scan\":true";
	}
	return *this;
}

Event& Event::Raw(const char* key, std::string_view json) {
	Key(key);
	m_line += json;
	return *this;
}

Event& Event::ToProbeLog() {
	m_probe_log = true;
	return *this;
}

uint64_t Event::Commit() {
	std::scoped_lock lock {g_mutex};
	FILE* out = m_probe_log ? g_probe_log : g_events;
	if (out == nullptr) {
		return 0;
	}
	const uint64_t seq = ++g_seq;
	const auto     t   = std::chrono::duration_cast<std::chrono::nanoseconds>(
	                         std::chrono::steady_clock::now() - g_capture_start)
	                         .count();
	std::fprintf(out, "{\"seq\":%" PRIu64 ",\"t\":%lld,%s}\n", seq, static_cast<long long>(t),
	             m_line.c_str());
	if (m_probe_log) {
		std::fflush(out);
	}
	return seq;
}

uint64_t CurrentCall() { return t_current_call; }
void     SetCurrentCall(uint64_t seq) { t_current_call = seq; }

void NoteCommandWrite(const void* addr, uint32_t dw, uint64_t call_seq) {
	const auto a = reinterpret_cast<uint64_t>(addr);
	std::scoped_lock lock {g_mutex};
	Note(g_command_writes, a, a + static_cast<uint64_t>(dw) * 4, call_seq);
}

void NoteSubmit(const void* addr, uint32_t dw, uint64_t submit_seq) {
	const auto a = reinterpret_cast<uint64_t>(addr);
	std::scoped_lock lock {g_mutex};
	Note(g_submits, a, a + static_cast<uint64_t>(dw) * 4, submit_seq);
}

uint64_t CallForPacket(const void* addr) {
	std::scoped_lock lock {g_mutex};
	return Lookup(g_command_writes, reinterpret_cast<uint64_t>(addr));
}

uint64_t SubmitForPacket(const void* addr) {
	std::scoped_lock lock {g_mutex};
	return Lookup(g_submits, reinterpret_cast<uint64_t>(addr));
}

std::filesystem::path CaptureDir() {
	std::scoped_lock lock {g_mutex};
	return g_capture_dir;
}

std::filesystem::path SideFile(std::string_view subdir, std::string_view name) {
	const auto      dir = CaptureDir() / subdir;
	std::error_code ec;
	std::filesystem::create_directories(dir, ec);
	return dir / name;
}

} // namespace SvTrace
