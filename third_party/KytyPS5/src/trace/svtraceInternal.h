#ifndef KYTY_TRACE_SVTRACEINTERNAL_H_
#define KYTY_TRACE_SVTRACEINTERNAL_H_

// Shared state of the svtrace core (svtrace.cpp, svtraceControl.cpp, svtraceStack.cpp). Not for
// the GPU, probe or AGC layers: they use svtrace.h.

#include "trace/svtrace.h"

#include <cstdint>
#include <filesystem>
#include <map>
#include <mutex>
#include <string>
#include <string_view>
#include <vector>

namespace SvTrace::Internal {

struct Config {
	std::filesystem::path root;
	uint32_t              channels       = 0;
	int                   frames_default = 2;
	std::vector<uint64_t> at;          // KYTY_SVTRACE_AT flip indices
	std::string           mode;        // "stock" or "bridge"
	std::string           probes_spec; // KYTY_SVTRACE_PROBES
};

// Environment parsing (svtraceControl.cpp). Init() is idempotent and thread-safe.
bool          Init();
const Config& Cfg();
uint32_t      ParseChannels(std::string_view list);
std::vector<uint64_t> ParseAtList(std::string_view list);

struct ControlCommand {
	enum class Kind { Capture, ProbesReload, ProbeOn, ProbeOff, Stop, Mark, HleDump };
	Kind        kind   = Kind::Mark;
	int         frames = 0; // capture: 0 = default
	std::string arg;        // probe name, mark text or hle-dump reason
};
// One control-file line; false for blank, comment or unknown lines.
bool ParseControlLine(std::string_view line, ControlCommand& out);
// Applies commands (capture/stop under the writer lock, marks and probe control outside it).
void ApplyControl(const std::vector<ControlCommand>& commands, bool from_flip);
// Takes <root>/control atomically (rename) and parses it.
std::vector<ControlCommand> TakeControlFile();

// JSON helpers.
void AppendEscaped(std::string& out, std::string_view text);
void AppendGuest(std::string& out, GuestAddr a);

// Writer (svtrace.cpp). *Locked functions require WriterMutex().
std::mutex& WriterMutex();
bool        CaptureActiveLocked();
bool        CaptureFliplessLocked();
void        BeginCaptureLocked(uint64_t flip, int frames, bool flipless);
void        EndCaptureLocked(const char* reason);
void        FrameEventLocked(uint64_t flip, int arg, const char* phase);
// Counts one frame of the active capture; ends it when the count is reached. True if ended.
bool        CountFrameLocked();
void        SetPendingLocked(int frames);
int         TakePendingLocked();
void        FlushLocked();
void        CloseAllLocked();
std::string MetaJson(uint64_t flip_begin, int64_t flip_end, int frames, uint64_t events, bool flipless,
                     const char* status);

// Module table (svtraceStack.cpp).
std::string ModulesJson();
std::string MainModulePath();
uint64_t    MainModuleBase();
uint64_t    MainModuleSize();
// Heuristic: the bytes before `address` decode as a call (E8 rel32, FF /2 forms). The address must
// lie in a registered module.
bool LooksLikeReturn(uint64_t address);

// Range attribution (svtrace.cpp): [addr, end) -> seq, overlapping older ranges are dropped.
class RangeMap {
public:
	void     Note(uint64_t addr, uint64_t end, uint64_t seq);
	uint64_t Lookup(uint64_t addr) const;
	size_t   Size() const { return m_map.size(); }
	void     Clear() { m_map.clear(); }

private:
	struct Range {
		uint64_t end = 0;
		uint64_t seq = 0;
	};
	std::map<uint64_t, Range> m_map;
};

// SHA-256 of a file as lowercase hex; empty on failure (svtraceControl.cpp).
std::string FileSha256(const std::filesystem::path& path);
std::string Sha256Hex(const void* data, size_t size);

} // namespace SvTrace::Internal

#endif
