#include "trace/svtrace.h"

#include "trace/svtraceInternal.h"

#include <chrono>
#include <cinttypes>
#include <cstdio>
#include <cstring>
#include <mutex>

#ifdef _WIN32
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentThreadId();
#endif

// Writer, event builder and command-buffer attribution. Environment and control:
// svtraceControl.cpp; module table and guest chains: svtraceStack.cpp.

namespace SvTrace {

std::atomic<uint32_t> g_active_channels {0};
std::atomic<bool>     g_probes_on {false};

namespace {

using Internal::RangeMap;

std::atomic<uint64_t> g_seq {0};

// Writer state; WriterMutex().
std::mutex            g_mutex;
std::filesystem::path g_capture_dir;
FILE*                 g_events        = nullptr;
FILE*                 g_session       = nullptr;
FILE*                 g_probe_log     = nullptr;
int                   g_frames_left   = 0;
int                   g_frames_total  = 0;
int                   g_pending       = 0;
int                   g_capture_seq   = 0;
uint64_t              g_capture_flip  = 0;
uint64_t              g_capture_count = 0; // events written into the active capture
bool                  g_flipless      = false;
std::chrono::steady_clock::time_point g_capture_start;
const std::chrono::steady_clock::time_point g_process_start = std::chrono::steady_clock::now();

// Attribution maps; own lock so the GPU thread's lookups do not wait on file writes.
std::mutex g_range_mutex;
RangeMap   g_command_writes;
RangeMap   g_submits;

thread_local uint64_t t_current_call = 0;

unsigned long Tid() {
#ifdef _WIN32
	return GetCurrentThreadId();
#else
	return 0;
#endif
}

FILE* OpenLog(const char* name) {
	const auto& root = Internal::Cfg().root;
	if (root.empty()) {
		return nullptr;
	}
	FILE* f = std::fopen((root / name).string().c_str(), "ab");
	if (f != nullptr) {
		std::setvbuf(f, nullptr, _IOFBF, 1 << 16);
	}
	return f;
}

int64_t NsSince(std::chrono::steady_clock::time_point start) {
	return std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now() - start)
	    .count();
}

void WriteMeta(const char* status, int64_t flip_end) {
	if (g_capture_dir.empty()) {
		return;
	}
	if (FILE* meta = std::fopen((g_capture_dir / "meta.json").string().c_str(), "wb")) {
		const auto json = Internal::MetaJson(g_capture_flip, flip_end, g_frames_total, g_capture_count,
		                                     g_flipless, status);
		std::fwrite(json.data(), 1, json.size(), meta);
		std::fputc('\n', meta);
		std::fclose(meta);
	}
}

} // namespace

namespace Internal {

std::mutex& WriterMutex() { return g_mutex; }

void AppendEscaped(std::string& out, std::string_view text) {
	static constexpr char kHex[] = "0123456789abcdef";
	for (const char c: text) {
		const auto u = static_cast<unsigned char>(c);
		if (c == '"' || c == '\\') {
			out += '\\';
			out += c;
		} else if (c == '\n') {
			out += "\\n";
		} else if (c == '\r') {
			out += "\\r";
		} else if (c == '\t') {
			out += "\\t";
		} else if (u < 0x20 || u == 0x7f) {
			out += "\\u00";
			out += kHex[u >> 4u];
			out += kHex[u & 15u];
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

void RangeMap::Note(uint64_t addr, uint64_t end, uint64_t seq) {
	if (end <= addr) {
		return;
	}
	// Command buffers are reused every few frames: drop the ranges the new one overlaps.
	auto it = m_map.lower_bound(addr);
	if (it != m_map.begin()) {
		auto prev = std::prev(it);
		if (prev->second.end > addr) {
			it = prev;
		}
	}
	while (it != m_map.end() && it->first < end) {
		it = m_map.erase(it);
	}
	m_map.emplace(addr, Range {end, seq});
}

uint64_t RangeMap::Lookup(uint64_t addr) const {
	auto it = m_map.upper_bound(addr);
	if (it == m_map.begin()) {
		return 0;
	}
	--it;
	return addr < it->second.end ? it->second.seq : 0;
}

bool CaptureActiveLocked() { return g_events != nullptr; }
bool CaptureFliplessLocked() { return g_events != nullptr && g_flipless; }

void BeginCaptureLocked(uint64_t flip, int frames, bool flipless) {
	if (g_events != nullptr) {
		return;
	}
	char name[64];
	std::snprintf(name, sizeof(name), flipless ? "cap-%03d-noflip%" PRIu64 : "cap-%03d-flip%" PRIu64,
	              ++g_capture_seq, flip);
	g_capture_dir = Cfg().root / name;
	std::error_code ec;
	std::filesystem::create_directories(g_capture_dir, ec);
	g_events = std::fopen((g_capture_dir / "events.jsonl").string().c_str(), "wb");
	if (g_events == nullptr) {
		g_capture_dir.clear();
		return;
	}
	std::setvbuf(g_events, nullptr, _IOFBF, 1 << 20);
	g_frames_left   = frames;
	g_frames_total  = frames;
	g_capture_flip  = flip;
	g_capture_count = 0;
	g_flipless      = flipless;
	g_capture_start = std::chrono::steady_clock::now();
	{
		std::scoped_lock ranges {g_range_mutex};
		g_command_writes.Clear();
		g_submits.Clear();
	}
	WriteMeta("open", -1);
	g_active_channels.store(Cfg().channels);
}

void EndCaptureLocked(const char* reason) {
	g_active_channels.store(0);
	if (g_events == nullptr) {
		return;
	}
	std::fclose(g_events);
	g_events = nullptr;
	WriteMeta(reason, static_cast<int64_t>(FlipIndex()));
	g_capture_dir.clear();
	g_flipless = false;
}

void FrameEventLocked(uint64_t flip, int arg, const char* phase) {
	if (g_events == nullptr) {
		return;
	}
	std::fprintf(g_events,
	             "{\"seq\":%" PRIu64 ",\"t\":%lld,\"tid\":%lu,\"k\":\"frame\",\"flip\":%" PRIu64
	             ",\"arg\":%d,\"phase\":\"%s\"}\n",
	             g_seq.fetch_add(1) + 1, static_cast<long long>(NsSince(g_capture_start)), Tid(), flip,
	             arg, phase);
	g_capture_count++;
}

bool CountFrameLocked() {
	if (g_events == nullptr) {
		return false;
	}
	if (--g_frames_left <= 0) {
		EndCaptureLocked("done");
		return true;
	}
	std::fflush(g_events);
	return false;
}

void SetPendingLocked(int frames) { g_pending = frames > 0 ? frames : Cfg().frames_default; }

int TakePendingLocked() {
	const int frames = g_pending;
	g_pending        = 0;
	return frames;
}

void FlushLocked() {
	for (FILE* f: {g_events, g_session, g_probe_log}) {
		if (f != nullptr) {
			std::fflush(f);
		}
	}
}

void CloseAllLocked() {
	EndCaptureLocked("exit");
	for (FILE** f: {&g_session, &g_probe_log}) {
		if (*f != nullptr) {
			std::fclose(*f);
			*f = nullptr;
		}
	}
}

} // namespace Internal

void Flush() {
	std::scoped_lock lock {g_mutex};
	Internal::FlushLocked();
}

uint64_t ReserveSeq() { return g_seq.fetch_add(1) + 1; }

Event::Event(Channel c, const char* kind): m_channel(c) {
	char buf[48];
	Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "\"tid\":%lu,", Tid())));
	m_len -= 1; // S() adds the separator
	S("k", kind != nullptr ? kind : "");
}

void Event::Append(const char* text, size_t size) {
	if (!m_spilled && m_len + size <= sizeof(m_small)) {
		std::memcpy(m_small + m_len, text, size);
		m_len += size;
		return;
	}
	if (!m_spilled) {
		m_big.assign(m_small, m_len);
		m_spilled = true;
	}
	m_big.append(text, size);
	m_len = m_big.size();
}

void Event::Key(const char* key) {
	Append(",\"", 2);
	Append(std::string_view(key));
	Append("\":", 2);
}

Event& Event::U(const char* key, uint64_t v) {
	Key(key);
	char buf[32];
	Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "%" PRIu64, v)));
	return *this;
}

Event& Event::I(const char* key, int64_t v) {
	Key(key);
	char buf[32];
	Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "%" PRId64, v)));
	return *this;
}

Event& Event::X(const char* key, uint64_t v) {
	Key(key);
	char buf[32];
	Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "\"%" PRIx64 "\"", v)));
	return *this;
}

Event& Event::S(const char* key, std::string_view v) {
	Key(key);
	Append("\"", 1);
	// Escape in runs: no temporary string for the common (printable) case.
	size_t run = 0;
	for (size_t i = 0; i < v.size(); i++) {
		const auto u = static_cast<unsigned char>(v[i]);
		if (u >= 0x20 && u != 0x7f && v[i] != '"' && v[i] != '\\') {
			continue;
		}
		Append(v.data() + run, i - run);
		char        buf[8];
		const char* esc = buf;
		size_t      len = 2;
		switch (v[i]) {
			case '"': esc = "\\\""; break;
			case '\\': esc = "\\\\"; break;
			case '\n': esc = "\\n"; break;
			case '\r': esc = "\\r"; break;
			case '\t': esc = "\\t"; break;
			default: len = static_cast<size_t>(std::snprintf(buf, sizeof(buf), "\\u%04x", u)); break;
		}
		Append(esc, len);
		run = i + 1;
	}
	Append(v.data() + run, v.size() - run);
	Append("\"", 1);
	return *this;
}

Event& Event::F(const char* key, double v) {
	Key(key);
	if (v != v || v - v != 0.0) { // NaN or infinity: not representable in JSON
		Append("null", 4);
		return *this;
	}
	char buf[40];
	Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "%.9g", v)));
	return *this;
}

Event& Event::B(const char* key, bool v) {
	Key(key);
	Append(v ? std::string_view("true") : std::string_view("false"));
	return *this;
}

Event& Event::G(const char* key, GuestAddr v) {
	Key(key);
	char buf[64];
	if (v.valid) {
		Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "{\"m\":%u,\"va\":\"%08" PRIX64 "\"}",
		                                              v.module, v.va)));
	} else {
		Append(buf, static_cast<size_t>(std::snprintf(buf, sizeof(buf), "{\"host\":\"%" PRIx64 "\"}", v.va)));
	}
	return *this;
}

Event& Event::C(const Chain& chain) {
	Key("chain");
	Append("[", 1);
	for (uint32_t i = 0; i < chain.count && i < 24; i++) {
		char        buf[64];
		const auto& a = chain.at[i];
		const int   n = a.valid ? std::snprintf(buf, sizeof(buf), "%s{\"m\":%u,\"va\":\"%08" PRIX64 "\"}",
		                                        i != 0 ? "," : "", a.module, a.va)
		                        : std::snprintf(buf, sizeof(buf), "%s{\"host\":\"%" PRIx64 "\"}",
		                                        i != 0 ? "," : "", a.va);
		Append(buf, static_cast<size_t>(n));
	}
	Append("]", 1);
	if (chain.scanned) {
		Append(",\"scan\":true", 12);
	}
	return *this;
}

Event& Event::Raw(const char* key, std::string_view json) {
	Key(key);
	Append(json);
	return *this;
}

Event& Event::RawFields(std::string_view fields) {
	// Skip leading separators; an empty list adds nothing.
	while (!fields.empty() && (fields.front() == ',' || fields.front() == ' ')) {
		fields.remove_prefix(1);
	}
	if (fields.empty()) {
		return *this;
	}
	Append(",", 1);
	std::string clean(fields);
	for (char& c: clean) {
		if (c == '\n' || c == '\r') {
			c = ' ';
		}
	}
	Append(clean);
	return *this;
}

Event& Event::ToProbeLog() {
	m_probe_log = true;
	return *this;
}

Event& Event::ToSessionLog() {
	m_session_log = true;
	return *this;
}

Event& Event::WithSeq(uint64_t seq) {
	m_seq = seq;
	return *this;
}

uint64_t Event::Commit() {
	if (!Enabled()) {
		return 0;
	}
	std::scoped_lock lock {g_mutex};
	FILE*            out     = nullptr;
	bool             capture = false;
	if (m_probe_log) {
		if (g_probe_log == nullptr) {
			g_probe_log = OpenLog("probes.jsonl");
		}
		out = g_probe_log;
	} else if (g_events != nullptr) {
		out     = g_events;
		capture = true;
	} else if (m_session_log) {
		if (g_session == nullptr) {
			g_session = OpenLog("session.jsonl");
		}
		out = g_session;
	}
	if (out == nullptr) {
		return 0;
	}
	const uint64_t seq = m_seq != 0 ? m_seq : g_seq.fetch_add(1) + 1;
	const int64_t  t   = NsSince(capture ? g_capture_start : g_process_start);
	std::fprintf(out, "{\"seq\":%" PRIu64 ",\"t\":%lld,", seq, static_cast<long long>(t));
	std::fwrite(Data(), 1, m_len, out);
	std::fputs("}\n", out);
	if (capture) {
		g_capture_count++;
	}
	if (m_probe_log) {
		std::fflush(out);
	}
	return seq;
}

uint64_t CurrentCall() { return t_current_call; }
void     SetCurrentCall(uint64_t seq) { t_current_call = seq; }

void NoteCommandWrite(const void* addr, uint32_t dw, uint64_t call_seq) {
	const auto a = reinterpret_cast<uint64_t>(addr);
	std::scoped_lock lock {g_range_mutex};
	g_command_writes.Note(a, a + static_cast<uint64_t>(dw) * 4, call_seq);
}

void NoteSubmit(const void* addr, uint32_t dw, uint64_t submit_seq) {
	const auto a = reinterpret_cast<uint64_t>(addr);
	std::scoped_lock lock {g_range_mutex};
	g_submits.Note(a, a + static_cast<uint64_t>(dw) * 4, submit_seq);
}

uint64_t CallForPacket(const void* addr) {
	std::scoped_lock lock {g_range_mutex};
	return g_command_writes.Lookup(reinterpret_cast<uint64_t>(addr));
}

uint64_t SubmitForPacket(const void* addr) {
	std::scoped_lock lock {g_range_mutex};
	return g_submits.Lookup(reinterpret_cast<uint64_t>(addr));
}

std::filesystem::path CaptureDir() {
	std::scoped_lock lock {g_mutex};
	return g_capture_dir;
}

std::filesystem::path SideFile(std::string_view subdir, std::string_view name) {
	auto base = CaptureDir();
	if (base.empty()) {
		base = Internal::Cfg().root;
	}
	const auto      dir = base / subdir;
	std::error_code ec;
	std::filesystem::create_directories(dir, ec);
	return dir / name;
}

std::filesystem::path RootDir() { return Enabled() ? Internal::Cfg().root : std::filesystem::path {}; }

uint64_t ContentHash(const void* data, size_t size) {
	uint64_t    h = 0xcbf29ce484222325ull;
	const auto* p = static_cast<const uint8_t*>(data);
	for (size_t i = 0; i < size; i++) {
		h ^= p[i];
		h *= 0x100000001b3ull;
	}
	return h;
}

} // namespace SvTrace
