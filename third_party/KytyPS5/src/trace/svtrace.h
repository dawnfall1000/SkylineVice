#ifndef KYTY_TRACE_SVTRACE_H_
#define KYTY_TRACE_SVTRACE_H_

// SkylineVice ground-truth tracer. Design, event schema and ownership: docs/kyty-trace.md in the
// SkylineVice repository. Off unless KYTY_SVTRACE names an output directory.

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <string>
#include <string_view>

namespace SvTrace {

// Hle (64): HLE import-call tracer (svtraceHle.h); never part of the default set or of "all".
enum class Channel : uint32_t { Agc = 1, Gpu = 2, Probe = 4, Res = 8, Shader = 16, Image = 32, Hle = 64 };

extern std::atomic<uint32_t> g_active_channels; // channels of the capture in progress, else 0
extern std::atomic<bool>     g_probes_on;

bool Enabled();
inline bool On(Channel c) {
	return (g_active_channels.load(std::memory_order_relaxed) & static_cast<uint32_t>(c)) != 0;
}
inline bool ProbesOn() { return g_probes_on.load(std::memory_order_relaxed); }

// GPU thread, once per flip. The argument is recorded as `arg` of the frame events; the flip index
// used by KYTY_SVTRACE_AT, capture directory names and `flip` fields is counted by the core
// (FlipIndex()), so callers may pass a buffer index.
void OnFlip(int flip_index);
// Idempotent per base: the loader calls it for the main image, libc and every PRX loaded later.
void RegisterModule(std::string_view name, uint64_t base, uint64_t size, bool main_image);
void OnGuestImageMapped();
// Queue a capture of `frames` flips starting at the next flip (control file, arena, tools).
void RequestCapture(int frames);
void Mark(std::string_view text);

struct GuestAddr {
	uint32_t module = 0;
	uint64_t va     = 0;
	bool     valid  = false;
};
GuestAddr ToGuest(uint64_t host_address);

struct Chain {
	uint32_t  count   = 0;
	bool      scanned = false;
	GuestAddr at[24];
};
// frame = __builtin_frame_address(0) of a host function entered directly from guest code (any
// address at or below its return-address slot). The slot is found by value, so this works with
// clang's Win64 frame layout, where the frame address is not the saved-rbp slot.
void CaptureChain(void* return_address, void* frame, Chain& out);
void CaptureChain(uint64_t rip, uint64_t rsp, uint64_t rbp, Chain& out);

class Event {
public:
	Event(Channel c, const char* kind);
	Event& U(const char* key, uint64_t v);
	Event& I(const char* key, int64_t v);
	Event& X(const char* key, uint64_t v);
	Event& S(const char* key, std::string_view v);
	Event& F(const char* key, double v);
	Event& G(const char* key, GuestAddr v);
	Event& C(const Chain& chain);
	Event& Raw(const char* key, std::string_view json);
	// Writes to the probe log instead of the capture (probes with when=always).
	Event&   ToProbeLog();
	uint64_t Commit();

	// ---- Additions (core worker) ----
	Event& B(const char* key, bool v);
	// When no capture is active, write to <dir>/session.jsonl instead of dropping the event
	// (resource and shader registrations happen at load time, long before any capture).
	Event& ToSessionLog();
	// Commit with a sequence number reserved earlier (ReserveSeq): a call event whose seq is
	// needed while the call runs. Lines are then not strictly in seq order in the file.
	Event& WithSeq(uint64_t seq);
	// Appends caller-built `"key":value,...` pairs (no braces, no leading comma); newlines are
	// replaced so the line stays one JSONL record (C ABI sv_trace_emit).
	Event& RawFields(std::string_view fields);
	// The JSON fields built so far, without braces (tests, C ABI).
	[[nodiscard]] std::string_view Fields() const { return {Data(), m_len}; }

private:
	void        Key(const char* key);
	void        Append(const char* text, size_t size);
	void        Append(std::string_view text) { Append(text.data(), text.size()); }
	const char* Data() const { return m_spilled ? m_big.data() : m_small; }

	[[maybe_unused]] Channel m_channel; // reserved: per-channel routing
	bool        m_probe_log   = false;
	bool        m_session_log = false;
	bool        m_spilled     = false;
	uint64_t    m_seq         = 0;
	size_t      m_len         = 0;
	char        m_small[448];
	std::string m_big;
};

// Thread-local sequence number of the AGC call being executed (0 outside one).
uint64_t CurrentCall();
void     SetCurrentCall(uint64_t seq);

void     NoteCommandWrite(const void* addr, uint32_t dw, uint64_t call_seq);
void     NoteSubmit(const void* addr, uint32_t dw, uint64_t submit_seq);
uint64_t CallForPacket(const void* addr);
uint64_t SubmitForPacket(const void* addr);

std::filesystem::path CaptureDir();
std::filesystem::path SideFile(std::string_view subdir, std::string_view name);

// ---- Additions (core worker) ----

// Output root (KYTY_SVTRACE); empty when disabled.
std::filesystem::path RootDir();
// Flips seen so far (the core's flip index; the next OnFlip is this value).
uint64_t FlipIndex();
// Channels selected by KYTY_SVTRACE_CHANNELS (independent of capture state).
uint32_t SelectedChannels();
// True when `c` is selected: res/shader registrations are then logged outside captures too.
bool SessionOn(Channel c);
// Reserve the next global sequence number (for Event::WithSeq).
uint64_t ReserveSeq();
// Module unload; the index stays reserved so earlier events remain valid.
void UnregisterModule(uint64_t base);
// Copies `size` bytes at `address` only if the whole range is committed, readable and not a
// guard page (VirtualQuery per call; never faults). False otherwise.
bool SafeRead(uint64_t address, void* out, size_t size);
// FNV-1a 64 over bytes: the content hash of shaders/<hash>.bin and `hash` fields.
uint64_t ContentHash(const void* data, size_t size);
// Probe control (control file `probes reload`, `probe on|off <name>`): the probe layer registers
// one handler; `command` is "reload", "on" or "off", `name` empty for reload.
using ProbeControlFn = void (*)(std::string_view command, std::string_view name);
void SetProbeControl(ProbeControlFn fn);
// Flush the capture, session and probe writers.
void Flush();
// Host path of a registered module (meta.json; ELF SHA-256 of the main image when
// KYTY_SVTRACE_ELF_SHA256 is not set).
void SetModulePath(uint64_t base, const std::filesystem::path& path);

} // namespace SvTrace

// C ABI for skylinevice_arena.dll, exported from kyty_emulator.exe: resolve with
// GetProcAddress(GetModuleHandleW(nullptr), "<name>"). Host (Win64) calling convention.
#if defined(_WIN32)
#define SVTRACE_EXPORT __declspec(dllexport)
#else
#define SVTRACE_EXPORT __attribute__((visibility("default")))
#endif
extern "C" {
// Version of this ABI (1).
SVTRACE_EXPORT uint32_t sv_trace_abi_version();
// 1 when KYTY_SVTRACE is set.
SVTRACE_EXPORT int sv_trace_enabled();
// 1 when a capture is active and selects any channel in `channel_mask` (0: any capture).
SVTRACE_EXPORT int sv_trace_capture_active(uint32_t channel_mask);
// Append one event of `kind` (e.g. "native.draw"); `json_fields` is a comma-separated list of
// "key":value pairs without braces (null or empty allowed). Returns its seq, 0 when dropped.
SVTRACE_EXPORT uint64_t sv_trace_emit(const char* kind, const char* json_fields);
// Current capture directory as UTF-8, NUL-terminated when size > length. Returns the length
// without the NUL, 0 when no capture is active.
SVTRACE_EXPORT size_t sv_trace_capture_dir(char* buf, size_t size);
// Request a capture of `frames` flips (<= 0: KYTY_SVTRACE_FRAMES) starting at the next flip.
SVTRACE_EXPORT void sv_trace_request_capture(int frames);
// Free-text mark (the capture if one is active, else probes.jsonl).
SVTRACE_EXPORT void sv_trace_mark(const char* text);
// The core's flip index.
SVTRACE_EXPORT uint64_t sv_trace_flip_index();
SVTRACE_EXPORT void     sv_trace_on_flip(int flip);
}

#endif
