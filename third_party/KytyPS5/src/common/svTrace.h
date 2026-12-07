#ifndef KYTY_COMMON_SV_TRACE_H_
#define KYTY_COMMON_SV_TRACE_H_

// SkylineVice ground-truth render trace (tools/kyty/patches). Off unless KYTY_SV_TRACE names an
// output file. Capture is armed by creating "<file>.go": the next KYTY_SV_TRACE_FRAMES flips
// (default 3) are recorded, then the trigger is consumed. Lines:
//   C <tid> <AgcFunction> ret=<elf> chain=<elf,...>     guest call into the AGC import layer
//   A <tid> <command-buffer address> <dwords>          packet storage handed out to that call
//   P <command-buffer address> <pm4 header>            packet executed by the command processor
//   G <op> rt0=<addr> <w>x<h> fmt=<n> mask=<x> z=<addr> ps=<addr> vs=<addr> cs=<addr> n=<count>
//   F <flip index>
// Guest addresses in C lines are ELF VAs (image base subtracted). The chain is a stack scan for
// values inside the main image, so it can contain stale return words.

#include <atomic>
#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <mutex>
#include <string>

#ifdef _WIN32
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentThreadId();
extern "C" __declspec(dllimport) unsigned long __stdcall GetFileAttributesA(const char*);
extern "C" __declspec(dllimport) int __stdcall DeleteFileA(const char*);
#endif

namespace SvTrace {

inline std::atomic<bool> g_on {false};
inline std::atomic<int>  g_frames_left {0};
inline std::atomic<int>  g_flip {0};
inline std::mutex        g_mutex;
inline FILE*             g_file = nullptr;

inline constexpr uint64_t ImageBase = 0x900000000ull;
inline constexpr uint64_t ImageEnd  = 0x909000000ull;

inline const char* Path() {
	static const char* path = std::getenv("KYTY_SV_TRACE");
	return path;
}

inline bool On() { return g_on.load(std::memory_order_relaxed); }

inline unsigned long Tid() {
#ifdef _WIN32
	return GetCurrentThreadId();
#else
	return 0;
#endif
}

// Called once per flip on the GPU thread.
inline void FlipTick() {
	const char* path = Path();
	if (path == nullptr) {
		return;
	}
	const int flip = g_flip.fetch_add(1) + 1;
	std::scoped_lock lock {g_mutex};
	if (g_on.load()) {
		std::fprintf(g_file, "F %d\n", flip);
		if (g_frames_left.fetch_sub(1) <= 1) {
			g_on.store(false);
			std::fclose(g_file);
			g_file = nullptr;
		}
		return;
	}
#ifdef _WIN32
	const std::string trigger = std::string(path) + ".go";
	if (GetFileAttributesA(trigger.c_str()) != 0xFFFFFFFFul) {
		DeleteFileA(trigger.c_str());
		g_file = std::fopen(path, "a");
		if (g_file != nullptr) {
			const char* frames = std::getenv("KYTY_SV_TRACE_FRAMES");
			g_frames_left.store(frames != nullptr ? std::atoi(frames) : 3);
			std::fprintf(g_file, "F %d begin\n", flip);
			g_on.store(true);
		}
	}
#endif
}

[[gnu::noinline]] inline void Call(const char* name, void* ret, void* frame) {
	char   chain[256];
	size_t used = 0;
	chain[0]    = 0;
	auto* stack = static_cast<const uint64_t*>(frame);
	int   found = 0;
	for (int i = 2; i < 160 && found < 10; i++) {
		const uint64_t value = stack[i];
		if (value >= ImageBase + 0x1000 && value < ImageEnd) {
			used += static_cast<size_t>(std::snprintf(chain + used, sizeof(chain) - used, "%s%08" PRIX64,
			                                          found != 0 ? "," : "", value - ImageBase));
			found++;
		}
	}
	const auto     addr = reinterpret_cast<uint64_t>(ret);
	const uint64_t elf  = addr >= ImageBase && addr < ImageEnd ? addr - ImageBase : addr;
	std::scoped_lock lock {g_mutex};
	if (g_file != nullptr) {
		std::fprintf(g_file, "C %lx %s ret=%08" PRIX64 " chain=%s\n", Tid(), name, elf, chain);
	}
}

inline void Alloc(const void* cmd, uint32_t dw) {
	std::scoped_lock lock {g_mutex};
	if (g_file != nullptr) {
		std::fprintf(g_file, "A %lx %016" PRIx64 " %u\n", Tid(), reinterpret_cast<uint64_t>(cmd), dw);
	}
}

inline void Packet(const void* cmd, uint32_t header) {
	std::scoped_lock lock {g_mutex};
	if (g_file != nullptr) {
		std::fprintf(g_file, "P %016" PRIx64 " %08x\n", reinterpret_cast<uint64_t>(cmd), header);
	}
}

struct GpuState {
	uint64_t rt0 = 0;
	uint32_t width = 0, height = 0, format = 0, mask = 0;
	uint64_t z = 0, ps = 0, vs = 0, cs = 0;
};

inline void Gpu(const char* op, const GpuState& s, uint64_t count) {
	std::scoped_lock lock {g_mutex};
	if (g_file != nullptr) {
		std::fprintf(g_file,
		             "G %s rt0=%" PRIx64 " %ux%u fmt=%u mask=%x z=%" PRIx64 " ps=%" PRIx64 " vs=%" PRIx64
		             " cs=%" PRIx64 " n=%" PRIu64 "\n",
		             op, s.rt0, s.width, s.height, s.format, s.mask, s.z, s.ps, s.vs, s.cs, count);
	}
}

} // namespace SvTrace

#endif
