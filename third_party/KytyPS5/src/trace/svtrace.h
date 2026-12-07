#ifndef KYTY_TRACE_SVTRACE_H_
#define KYTY_TRACE_SVTRACE_H_

// SkylineVice ground-truth tracer. Design, event schema and ownership: docs/kyty-trace.md in the
// SkylineVice repository. Off unless KYTY_SVTRACE names an output directory.

#include <atomic>
#include <cstdint>
#include <filesystem>
#include <string>
#include <string_view>

namespace SvTrace {

enum class Channel : uint32_t { Agc = 1, Gpu = 2, Probe = 4, Res = 8, Shader = 16, Image = 32 };

extern std::atomic<uint32_t> g_active_channels; // channels of the capture in progress, else 0
extern std::atomic<bool>     g_probes_on;

bool Enabled();
inline bool On(Channel c) {
	return (g_active_channels.load(std::memory_order_relaxed) & static_cast<uint32_t>(c)) != 0;
}
inline bool ProbesOn() { return g_probes_on.load(std::memory_order_relaxed); }

void OnFlip(int flip_index);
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

private:
	void Key(const char* key);

	Channel     m_channel;
	bool        m_probe_log = false;
	std::string m_line;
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

} // namespace SvTrace

#endif
