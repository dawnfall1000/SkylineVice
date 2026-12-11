#include "trace/svtraceHle.h"

#include "trace/svtrace.h"
#include "trace/svtraceInternal.h"

#ifndef SVTRACE_STANDALONE
#include "common/threads.h"
#include "kernel/pthread.h"
#endif

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <fstream>
#include <mutex>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

#if defined(_WIN32)
#include <intrin.h>
extern "C" __declspec(dllimport) void* __stdcall GetModuleHandleW(const wchar_t* name);
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentThreadId();
extern "C" __declspec(dllimport) unsigned long __stdcall GetCurrentProcessId();
extern "C" __declspec(dllimport) void* __stdcall GetCurrentProcess();
extern "C" __declspec(dllimport) void* __stdcall VirtualAlloc(void* address, size_t size, unsigned long type,
                                                              unsigned long protect);
extern "C" __declspec(dllimport) int __stdcall FlushInstructionCache(void* process, const void* address,
                                                                     size_t size);
#else
#include <dlfcn.h>
#include <sys/mman.h>
#include <unistd.h>
#include <x86intrin.h>
#endif

// HLE import-call tracer (channel "hle"). See svtraceHle.h for the mechanism and
// docs/howto/kyty-trace.md for the output format.
//
// Threading: each guest thread writes only its own ThreadState (ring, shadow stack, counts). The
// dumper reads them without locks; a record overwritten while it is copied is detected through the
// ring head and dropped. Thread and import tables are fixed arrays published by an atomic count, so
// a dump never waits on a lock that a stalled guest thread could hold.

extern "C" {
// Assembly stubs below. Not callable from C++; declared for their addresses.
void sv_hle_entry_stub();
void sv_hle_exit_stub();
}

namespace SvTrace::Hle {
struct Import;
} // namespace SvTrace::Hle

extern "C" __attribute__((sysv_abi)) uint64_t SvHleEnter(const SvTrace::Hle::Import* imp, uint64_t* slot,
                                                         uint64_t a0, uint64_t a1, uint64_t a2);
extern "C" __attribute__((sysv_abi)) uint64_t SvHleExit(uint64_t rax, uint64_t rdx, uint64_t slot);

// Entry: r11 = Import*, [rsp] = guest return address (rsp = E, E % 16 == 8). Saves the SysV
// argument registers (rdi rsi rdx rcx r8 r9, rax = vector count of varargs, r10) and xmm0-7, calls
// SvHleEnter(imp, &[E], rdi, rsi, rdx), restores everything and jumps to the HLE function with
// rsp = E, so stack arguments and the (possibly replaced) return-address slot are where the callee
// expects them.
//
// Exit: entered by the HLE function's `ret` with rsp = E + 8. Re-reserves the slot at E, saves the
// return registers (rax rdx xmm0 xmm1), calls SvHleExit(rax, rdx, E), stores the real return
// address into the slot and returns through it.
__asm__(".text\n"
        ".intel_syntax noprefix\n"
        ".p2align 4\n"
        ".globl sv_hle_entry_stub\n"
        "sv_hle_entry_stub:\n"
        "  push rbp\n"
        "  mov rbp, rsp\n"
        "  push rdi\n"
        "  push rsi\n"
        "  push rdx\n"
        "  push rcx\n"
        "  push r8\n"
        "  push r9\n"
        "  push rax\n"
        "  push r10\n"
        "  sub rsp, 128\n"
        "  movdqu xmmword ptr [rsp + 0], xmm0\n"
        "  movdqu xmmword ptr [rsp + 16], xmm1\n"
        "  movdqu xmmword ptr [rsp + 32], xmm2\n"
        "  movdqu xmmword ptr [rsp + 48], xmm3\n"
        "  movdqu xmmword ptr [rsp + 64], xmm4\n"
        "  movdqu xmmword ptr [rsp + 80], xmm5\n"
        "  movdqu xmmword ptr [rsp + 96], xmm6\n"
        "  movdqu xmmword ptr [rsp + 112], xmm7\n"
        "  mov rdi, r11\n"
        "  lea rsi, [rbp + 8]\n"
        "  mov rdx, qword ptr [rbp - 8]\n"
        "  mov rcx, qword ptr [rbp - 16]\n"
        "  mov r8, qword ptr [rbp - 24]\n"
        "  call SvHleEnter\n"
        "  mov r11, rax\n"
        "  movdqu xmm0, xmmword ptr [rsp + 0]\n"
        "  movdqu xmm1, xmmword ptr [rsp + 16]\n"
        "  movdqu xmm2, xmmword ptr [rsp + 32]\n"
        "  movdqu xmm3, xmmword ptr [rsp + 48]\n"
        "  movdqu xmm4, xmmword ptr [rsp + 64]\n"
        "  movdqu xmm5, xmmword ptr [rsp + 80]\n"
        "  movdqu xmm6, xmmword ptr [rsp + 96]\n"
        "  movdqu xmm7, xmmword ptr [rsp + 112]\n"
        "  add rsp, 128\n"
        "  pop r10\n"
        "  pop rax\n"
        "  pop r9\n"
        "  pop r8\n"
        "  pop rcx\n"
        "  pop rdx\n"
        "  pop rsi\n"
        "  pop rdi\n"
        "  pop rbp\n"
        "  jmp r11\n"
        ".p2align 4\n"
        ".globl sv_hle_exit_stub\n"
        "sv_hle_exit_stub:\n"
        "  push rax\n" // slot E (overwritten with the real return address)
        "  push rax\n"
        "  push rdx\n"
        "  sub rsp, 40\n"
        "  movdqu xmmword ptr [rsp + 0], xmm0\n"
        "  movdqu xmmword ptr [rsp + 16], xmm1\n"
        "  mov rdi, rax\n"
        "  mov rsi, rdx\n"
        "  lea rdx, [rsp + 56]\n"
        "  call SvHleExit\n"
        "  mov qword ptr [rsp + 56], rax\n"
        "  movdqu xmm0, xmmword ptr [rsp + 0]\n"
        "  movdqu xmm1, xmmword ptr [rsp + 16]\n"
        "  add rsp, 40\n"
        "  pop rdx\n"
        "  pop rax\n"
        "  ret\n"
        ".att_syntax prefix\n");

namespace SvTrace::Hle {

struct Import {
	uint64_t    target = 0; // host HLE function
	uint64_t    thunk  = 0;
	uint32_t    id     = 0;
	std::string name;    // library::kyty_function
	std::string nid;     // NID
	std::string library; // Kyty library name
	std::string module;
	std::string symbol;  // Kyty symbol record name
};

namespace {

constexpr uint32_t kMaxImports  = 8192;
constexpr uint32_t kMaxThreads  = 4096;
constexpr uint32_t kShadowDepth = 256;
constexpr uint32_t kThunkSize   = 32;
constexpr uint64_t kThunkPage   = 4096;

enum : uint8_t { kEnter = 1, kExit = 2, kEnterNoExit = 3 };

// One ring record (48 bytes). Entry: a0..a2 = rdi rsi rdx, ret = guest return address.
// Exit: a0 = rax, a1 = rdx, a2 = tsc of the matching entry, ret = guest return address.
// kEnterNoExit: entry while the shadow stack was full (no exit record will follow).
struct Record {
	uint64_t tsc;
	uint32_t id;
	uint8_t  kind;
	uint8_t  depth;
	uint16_t flags;
	uint64_t a0;
	uint64_t a1;
	uint64_t a2;
	uint64_t ret;
};
static_assert(sizeof(Record) == 48);

struct Frame {
	uint64_t ret;
	uint64_t slot;
	uint64_t tsc;
	uint64_t a0;
	uint64_t a1;
	uint64_t a2;
	uint32_t id;
	uint32_t pad;
};

struct ThreadState {
	uint32_t              index    = 0;
	int                   kyty_tid = 0;
	uint64_t              os_tid   = 0;
	uint64_t              pthread  = 0;
	char                  name[32] {};
	uint64_t              first_tsc = 0;
	Record*               ring      = nullptr;
	uint64_t              mask      = 0;
	std::atomic<uint64_t> head {0};
	std::atomic<uint32_t> depth {0};
	Frame                 frames[kShadowDepth] {};
	std::atomic<uint64_t> overflows {0}; // entries without exit capture (shadow stack full)
	std::atomic<uint64_t> foreign {0};   // exits matched on another thread's shadow stack
	uint64_t*             counts = nullptr; // per import id
};

std::atomic<bool>         g_on {false};
std::atomic<AllocExecFn>  g_alloc {nullptr};
std::mutex                g_import_mutex; // writers of the import table
std::atomic<Import*>      g_imports[kMaxImports] {};
std::atomic<uint32_t>     g_import_count {0};
std::unordered_map<uint64_t, uint32_t> g_by_target; // g_import_mutex
std::unordered_map<uint64_t, uint32_t> g_by_thunk;  // g_import_mutex
uint64_t                  g_thunk_page   = 0;
uint64_t                  g_thunk_offset = kThunkPage;
std::atomic<bool>         g_table_full_noted {false};

std::mutex                  g_thread_mutex;
std::atomic<ThreadState*>   g_threads[kMaxThreads] {};
std::atomic<uint32_t>       g_thread_count {0};
std::atomic<uint32_t>       g_threads_unlisted {0};

uint64_t g_ring_size = 65536;
uint32_t g_last_events = 2000;
uint64_t g_every_ms    = 0;
uint32_t g_keep_periodic = 8;

uint64_t g_tsc0 = 0;
int64_t  g_ns0  = 0;

std::mutex              g_dump_mutex;
std::atomic<uint32_t>   g_dump_seq {0};
std::deque<std::string> g_periodic_files; // g_dump_mutex

thread_local ThreadState* t_state = nullptr;

inline uint64_t Tsc() { return __rdtsc(); }

int64_t SteadyNs() {
	return std::chrono::duration_cast<std::chrono::nanoseconds>(
	           std::chrono::steady_clock::now().time_since_epoch())
	    .count();
}

const char* Env(const char* name) {
	const char* value = std::getenv(name);
	return value != nullptr && *value != 0 ? value : nullptr;
}

uint64_t OsTid() {
#if defined(_WIN32)
	return GetCurrentThreadId();
#else
	return static_cast<uint64_t>(gettid());
#endif
}

struct Span {
	uint64_t base = 0;
	uint64_t end  = 0;
};

// The host executable image: Kyty's HLE functions (and the bridge) live there, LLE guest code does not.
Span HostImage() {
	static const Span span = [] {
		Span s;
#if defined(_WIN32)
		const auto* base = static_cast<const uint8_t*>(GetModuleHandleW(nullptr));
		if (base != nullptr) {
			uint32_t lfanew = 0;
			std::memcpy(&lfanew, base + 0x3c, 4);
			uint32_t size_of_image = 0;
			std::memcpy(&size_of_image, base + lfanew + 0x18 + 0x38, 4); // OptionalHeader.SizeOfImage
			s.base = reinterpret_cast<uint64_t>(base);
			s.end  = s.base + size_of_image;
		}
#else
		Dl_info info {};
		if (dladdr(reinterpret_cast<void*>(&HostImage), &info) != 0) {
			s.base = reinterpret_cast<uint64_t>(info.dli_fbase);
			s.end  = UINT64_MAX; // not used off Windows
		}
#endif
		return s;
	}();
	return span;
}

uint64_t DefaultAlloc(uint64_t size) {
#if defined(_WIN32)
	return reinterpret_cast<uint64_t>(VirtualAlloc(nullptr, size, 0x3000 /* MEM_COMMIT|MEM_RESERVE */,
	                                               0x40 /* PAGE_EXECUTE_READWRITE */));
#else
	void* p = mmap(nullptr, size, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	return p == MAP_FAILED ? 0 : reinterpret_cast<uint64_t>(p);
#endif
}

void FlushCode(uint64_t address, size_t size) {
#if defined(_WIN32)
	FlushInstructionCache(GetCurrentProcess(), reinterpret_cast<const void*>(address), size);
#else
	(void)address;
	(void)size;
#endif
}

ThreadState* RegisterThread() {
	auto* t      = new ThreadState();
	t->ring      = new Record[g_ring_size];
	t->mask      = g_ring_size - 1;
	t->counts    = new uint64_t[kMaxImports]();
	t->os_tid    = OsTid();
	t->first_tsc = Tsc();
#ifndef SVTRACE_STANDALONE
	t->kyty_tid = Common::Thread::GetThreadIdUnique();
	if (auto* self = Libs::LibKernel::PthreadSelfOrNull(); self != nullptr) {
		t->pthread = reinterpret_cast<uint64_t>(self);
		char name[32] {};
		if (Libs::LibKernel::PthreadGetname(self, name) == 0) {
			std::memcpy(t->name, name, sizeof(name));
			t->name[31] = 0;
		}
	}
#endif
	{
		std::scoped_lock lock {g_thread_mutex};
		const uint32_t   index = g_thread_count.load(std::memory_order_relaxed);
		if (index < kMaxThreads) {
			t->index = index;
			g_threads[index].store(t, std::memory_order_release);
			g_thread_count.store(index + 1, std::memory_order_release);
		} else {
			t->index = UINT32_MAX;
			g_threads_unlisted.fetch_add(1);
		}
	}
	t_state = t;
	return t;
}

inline void Push(ThreadState* t, const Record& r) {
	const uint64_t h = t->head.load(std::memory_order_relaxed);
	t->ring[h & t->mask] = r;
	t->head.store(h + 1, std::memory_order_release);
}

void RefreshName(ThreadState* t) {
#ifndef SVTRACE_STANDALONE
	if (t->pthread != 0) {
		char name[32] {};
		if (Libs::LibKernel::PthreadGetname(reinterpret_cast<Libs::LibKernel::Pthread>(t->pthread), name) == 0) {
			name[31] = 0;
			std::memcpy(t->name, name, sizeof(name));
		}
	}
#else
	(void)t;
#endif
}

void HleThread();

void StartOnce() {
	g_tsc0 = Tsc();
	g_ns0  = SteadyNs();
	if (const char* ring = Env("KYTY_SVTRACE_HLE_RING")) {
		uint64_t n = std::strtoull(ring, nullptr, 10);
		n          = std::clamp<uint64_t>(n, 1024, uint64_t {1} << 22);
		uint64_t p = 1024;
		while (p < n) {
			p <<= 1u;
		}
		g_ring_size = p;
	}
	if (const char* last = Env("KYTY_SVTRACE_HLE_LAST")) {
		g_last_events = static_cast<uint32_t>(std::clamp<uint64_t>(std::strtoull(last, nullptr, 10), 1, g_ring_size));
	}
	g_last_events = static_cast<uint32_t>(std::min<uint64_t>(g_last_events, g_ring_size));
	if (const char* every = Env("KYTY_SVTRACE_HLE_EVERY_MS")) {
		g_every_ms = std::strtoull(every, nullptr, 10);
		if (g_every_ms != 0 && g_every_ms < 250) {
			g_every_ms = 250;
		}
	}
	if (const char* keep = Env("KYTY_SVTRACE_HLE_KEEP")) {
		g_keep_periodic = static_cast<uint32_t>(std::max<uint64_t>(1, std::strtoull(keep, nullptr, 10)));
	}
	std::thread(HleThread).detach();
}

double TscPerMs() {
	int64_t  ns  = SteadyNs();
	uint64_t tsc = Tsc();
	if (ns - g_ns0 < 100'000'000) {
		// Too soon after start for a stable ratio: measure 50 ms.
		const int64_t  ns_a  = SteadyNs();
		const uint64_t tsc_a = Tsc();
		std::this_thread::sleep_for(std::chrono::milliseconds(50));
		ns  = SteadyNs();
		tsc = Tsc();
		return static_cast<double>(tsc - tsc_a) / (static_cast<double>(ns - ns_a) / 1e6);
	}
	return static_cast<double>(tsc - g_tsc0) / (static_cast<double>(ns - g_ns0) / 1e6);
}

// ---- JSON ----

void Hex(std::string& out, uint64_t v) {
	char buf[24];
	std::snprintf(buf, sizeof(buf), "\"%" PRIx64 "\"", v);
	out += buf;
}

void Num(std::string& out, uint64_t v) { out += std::to_string(v); }

void Ms(std::string& out, double v) {
	char buf[32];
	std::snprintf(buf, sizeof(buf), "%.3f", v);
	out += buf;
}

void Str(std::string& out, std::string_view s) {
	out += '"';
	Internal::AppendEscaped(out, s);
	out += '"';
}

const Import* ImportById(uint32_t id) {
	return id < g_import_count.load(std::memory_order_acquire) ? g_imports[id].load(std::memory_order_acquire)
	                                                            : nullptr;
}

std::string_view ImportName(uint32_t id) {
	const auto* imp = ImportById(id);
	return imp != nullptr ? std::string_view(imp->name) : std::string_view("?");
}

std::string BuildJson(const char* reason, uint32_t seq) {
	const double   tpm    = TscPerMs();
	const uint64_t now    = Tsc();
	auto           age_ms = [&](uint64_t tsc) { return tsc <= now ? static_cast<double>(now - tsc) / tpm : 0.0; };

	std::string out;
	out.reserve(1u << 20u);
	out += "{\"format\":\"svtrace-hle-1\",\"reason\":";
	Str(out, reason != nullptr ? reason : "");
	out += ",\"seq\":";
	Num(out, seq);
#if defined(_WIN32)
	out += ",\"pid\":";
	Num(out, GetCurrentProcessId());
#endif
	out += ",\"flip\":";
	Num(out, FlipIndex());
	out += ",\"tsc_now\":";
	Num(out, now);
	out += ",\"tsc_per_ms\":";
	Ms(out, tpm);
	out += ",\"written_unix_ns\":";
	Num(out, static_cast<uint64_t>(std::chrono::duration_cast<std::chrono::nanoseconds>(
	                                   std::chrono::system_clock::now().time_since_epoch())
	                                   .count()));
	out += ",\"exit_stub\":";
	Hex(out, ExitStub());
	out += ",\"ring_size\":";
	Num(out, g_ring_size);
	out += ",\"threads_unlisted\":";
	Num(out, g_threads_unlisted.load());
	// Guest modules (base/size): return addresses minus the main module base are ELF VAs.
	out += ",\"modules\":";
	out += Internal::ModulesJson();

	const uint32_t        thread_count = g_thread_count.load(std::memory_order_acquire);
	const uint32_t        import_count = g_import_count.load(std::memory_order_acquire);
	std::vector<uint64_t> totals(import_count, 0);

	out += ",\"threads\":[";
	std::vector<Record> records;
	for (uint32_t ti = 0; ti < thread_count; ti++) {
		ThreadState* t = g_threads[ti].load(std::memory_order_acquire);
		if (t == nullptr) {
			continue;
		}
		for (uint32_t id = 0; id < import_count; id++) {
			totals[id] += t->counts[id];
		}
		if (ti != 0) {
			out += ',';
		}
		char name[32];
		std::memcpy(name, t->name, sizeof(name));
		name[31] = 0;
		out += "{\"index\":";
		Num(out, ti);
		out += ",\"kyty_tid\":";
		Num(out, static_cast<uint64_t>(t->kyty_tid));
		out += ",\"os_tid\":";
		Num(out, t->os_tid);
		out += ",\"name\":";
		Str(out, name);
		out += ",\"pthread\":";
		Hex(out, t->pthread);
		const uint64_t head  = t->head.load(std::memory_order_acquire);
		const uint32_t depth = std::min(t->depth.load(std::memory_order_acquire), kShadowDepth);
		out += ",\"events_total\":";
		Num(out, head);
		out += ",\"depth\":";
		Num(out, depth);
		out += ",\"overflows\":";
		Num(out, t->overflows.load());
		out += ",\"foreign_exits\":";
		Num(out, t->foreign.load());
		// In-flight calls, oldest (outermost) first.
		out += ",\"in_flight\":[";
		for (uint32_t i = 0; i < depth; i++) {
			const Frame f = t->frames[i];
			if (i != 0) {
				out += ',';
			}
			out += "{\"id\":";
			Num(out, f.id);
			out += ",\"name\":";
			Str(out, ImportName(f.id));
			out += ",\"entered_tsc\":";
			Num(out, f.tsc);
			out += ",\"age_ms\":";
			Ms(out, age_ms(f.tsc));
			out += ",\"args\":[";
			Hex(out, f.a0);
			out += ',';
			Hex(out, f.a1);
			out += ',';
			Hex(out, f.a2);
			out += "],\"ret\":";
			Hex(out, f.ret);
			out += ",\"slot\":";
			Hex(out, f.slot);
			out += '}';
		}
		out += ']';
		// Last events, oldest first.
		const uint64_t n     = std::min<uint64_t>({head, g_ring_size, g_last_events});
		const uint64_t first = head - n;
		records.resize(n);
		for (uint64_t i = 0; i < n; i++) {
			records[i] = t->ring[(first + i) & t->mask];
		}
		const uint64_t head2 = t->head.load(std::memory_order_acquire);
		// Records at indices < head2 - ring_size were overwritten during the copy.
		const uint64_t valid_from = head2 > g_ring_size ? head2 - g_ring_size : 0;
		out += ",\"events\":[";
		bool comma = false;
		for (uint64_t i = 0; i < n; i++) {
			if (first + i < valid_from) {
				continue;
			}
			const Record& r = records[i];
			if (comma) {
				out += ',';
			}
			comma = true;
			out += "{\"i\":";
			Num(out, first + i);
			out += ",\"k\":";
			out += r.kind == kExit ? "\"exit\"" : r.kind == kEnter ? "\"enter\"" : "\"enter-noexit\"";
			out += ",\"id\":";
			Num(out, r.id);
			out += ",\"name\":";
			Str(out, ImportName(r.id));
			out += ",\"d\":";
			Num(out, r.depth);
			out += ",\"tsc\":";
			Num(out, r.tsc);
			out += ",\"age_ms\":";
			Ms(out, age_ms(r.tsc));
			if (r.kind == kExit) {
				out += ",\"rax\":";
				Hex(out, r.a0);
				out += ",\"rdx\":";
				Hex(out, r.a1);
				out += ",\"dur_ms\":";
				Ms(out, r.tsc >= r.a2 ? static_cast<double>(r.tsc - r.a2) / tpm : 0.0);
			} else {
				out += ",\"args\":[";
				Hex(out, r.a0);
				out += ',';
				Hex(out, r.a1);
				out += ',';
				Hex(out, r.a2);
				out += ']';
			}
			out += ",\"ret\":";
			Hex(out, r.ret);
			out += '}';
		}
		out += "]}";
	}
	out += "],\"imports\":[";
	for (uint32_t id = 0; id < import_count; id++) {
		const auto* imp = ImportById(id);
		if (id != 0) {
			out += ',';
		}
		out += "{\"id\":";
		Num(out, id);
		out += ",\"name\":";
		Str(out, imp != nullptr ? imp->name : "?");
		out += ",\"nid\":";
		Str(out, imp != nullptr ? imp->nid : "");
		out += ",\"library\":";
		Str(out, imp != nullptr ? imp->library : "");
		out += ",\"module\":";
		Str(out, imp != nullptr ? imp->module : "");
		out += ",\"target\":";
		Hex(out, imp != nullptr ? imp->target : 0);
		out += ",\"thunk\":";
		Hex(out, imp != nullptr ? imp->thunk : 0);
		out += ",\"calls\":";
		Num(out, totals[id]);
		out += '}';
	}
	out += "]}\n";
	return out;
}

std::string DumpLocked(const char* reason) {
	const auto root = RootDir();
	if (root.empty()) {
		return {};
	}
	uint32_t              seq = 0;
	std::filesystem::path path;
	std::error_code       ec;
	do {
		seq  = g_dump_seq.fetch_add(1);
		path = root / ("hle-" + std::to_string(seq) + ".json");
	} while (std::filesystem::exists(path, ec) && seq < 1'000'000);
	const std::string json = BuildJson(reason, seq);
	auto              tmp  = path;
	tmp += ".tmp";
	if (FILE* f = std::fopen(tmp.string().c_str(), "wb"); f != nullptr) {
		std::fwrite(json.data(), 1, json.size(), f);
		std::fclose(f);
		std::filesystem::rename(tmp, path, ec);
		if (ec) {
			return {};
		}
	} else {
		return {};
	}
	if (reason != nullptr && std::strcmp(reason, "periodic") == 0) {
		g_periodic_files.push_back(path.string());
		while (g_periodic_files.size() > g_keep_periodic) {
			std::filesystem::remove(g_periodic_files.front(), ec);
			g_periodic_files.pop_front();
		}
	}
	return path.string();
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

// <dir>/control-hle, polled every 250 ms by this thread only (the main control file keeps its own
// readers; its `hle-dump` verb is routed here from ApplyControl).
void TakeHleControl() {
	const auto root = RootDir();
	if (root.empty()) {
		return;
	}
	const auto      path = root / "control-hle";
	std::error_code ec;
	if (!std::filesystem::exists(path, ec)) {
		return;
	}
	const auto taken = root / "control-hle.taken";
	std::filesystem::remove(taken, ec);
	std::filesystem::rename(path, taken, ec);
	if (ec) {
		return;
	}
	std::vector<std::string> lines;
	{
		std::ifstream in(taken);
		std::string   line;
		while (std::getline(in, line)) {
			lines.push_back(line);
		}
	}
	std::filesystem::remove(taken, ec);
	for (const auto& raw: lines) {
		auto line = Trim(raw);
		if (line.empty() || line.front() == '#') {
			continue;
		}
		const size_t     space = line.find_first_of(" \t");
		std::string_view verb  = line.substr(0, space);
		std::string_view arg   = space == std::string_view::npos ? std::string_view {} : Trim(line.substr(space));
		if (verb == "hle-dump" || verb == "dump") {
			const std::string label = arg.empty() ? std::string("control-hle") : std::string(arg);
			Dump(label.c_str());
		} else {
			std::fprintf(stderr, "svtrace hle: unknown control-hle line: %s\n", raw.c_str());
		}
	}
}

void HleThread() {
	int64_t last_periodic = SteadyNs();
	for (;;) {
		std::this_thread::sleep_for(std::chrono::milliseconds(250));
		TakeHleControl();
		if (g_every_ms != 0) {
			const int64_t now = SteadyNs();
			if (now - last_periodic >= static_cast<int64_t>(g_every_ms) * 1'000'000) {
				last_periodic = now;
				Dump("periodic");
			}
		}
	}
}

} // namespace

bool On() {
	static const bool on = [] {
		if (!SessionOn(Channel::Hle)) {
			return false;
		}
		StartOnce();
		g_on.store(true);
		return true;
	}();
	return on;
}

void SetAllocator(AllocExecFn fn) { g_alloc.store(fn); }

uint64_t ExitStub() { return reinterpret_cast<uint64_t>(&sv_hle_exit_stub); }

uint32_t ImportCount() { return g_import_count.load(std::memory_order_acquire); }

uint64_t Wrap(uint64_t target, std::string_view symbol, std::string_view dbg_name) {
	if (target == 0 || !On()) {
		return target;
	}
	const auto host = HostImage();
	if (target < host.base || target >= host.end) {
		return target; // LLE guest code or a JIT thunk (unresolved-import stub)
	}
	std::scoped_lock lock {g_import_mutex};
	if (auto it = g_by_target.find(target); it != g_by_target.end()) {
		return g_imports[it->second].load()->thunk;
	}
	const uint32_t id = g_import_count.load(std::memory_order_relaxed);
	if (id >= kMaxImports) {
		if (!g_table_full_noted.exchange(true)) {
			std::fprintf(stderr, "svtrace hle: import table full (%u), later imports are not traced\n",
			             kMaxImports);
		}
		return target;
	}
	if (g_thunk_offset + kThunkSize > kThunkPage) {
		auto* alloc = g_alloc.load();
		g_thunk_page = alloc != nullptr ? alloc(kThunkPage) : DefaultAlloc(kThunkPage);
		if (g_thunk_page == 0) {
			std::fprintf(stderr, "svtrace hle: thunk page allocation failed\n");
			return target;
		}
		g_thunk_offset = 0;
	}
	auto* imp   = new Import();
	imp->target = target;
	imp->id     = id;
	imp->symbol = std::string(symbol);
	// Kyty symbol record names are NID[library][module][Type] (SymbolDatabase::GenerateName).
	const size_t b0 = symbol.find('[');
	imp->nid        = std::string(symbol.substr(0, b0));
	if (b0 != std::string_view::npos) {
		const size_t e0 = symbol.find(']', b0);
		if (e0 != std::string_view::npos) {
			imp->library    = std::string(symbol.substr(b0 + 1, e0 - b0 - 1));
			const size_t b1 = symbol.find('[', e0);
			const size_t e1 = b1 == std::string_view::npos ? b1 : symbol.find(']', b1);
			if (e1 != std::string_view::npos) {
				imp->module = std::string(symbol.substr(b1 + 1, e1 - b1 - 1));
			}
		}
	}
	imp->name = (imp->library.empty() ? std::string("?") : imp->library) + "::" +
	            (dbg_name.empty() ? imp->nid : std::string(dbg_name));

	// mov r11, imm64 (Import*); jmp [rip + 0]; dq sv_hle_entry_stub
	const uint64_t code  = g_thunk_page + g_thunk_offset;
	g_thunk_offset      += kThunkSize;
	uint8_t        bytes[kThunkSize] = {0x49, 0xbb, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0x25, 0, 0, 0, 0};
	const uint64_t desc  = reinterpret_cast<uint64_t>(imp);
	const uint64_t entry = reinterpret_cast<uint64_t>(&sv_hle_entry_stub);
	std::memcpy(bytes + 2, &desc, 8);
	std::memcpy(bytes + 16, &entry, 8);
	std::memset(bytes + 24, 0xcc, kThunkSize - 24);
	std::memcpy(reinterpret_cast<void*>(code), bytes, kThunkSize);
	FlushCode(code, kThunkSize);
	imp->thunk = code;

	g_imports[id].store(imp, std::memory_order_release);
	g_import_count.store(id + 1, std::memory_order_release);
	g_by_target.emplace(target, id);
	g_by_thunk.emplace(code, id);
	return code;
}

uint64_t Unwrap(uint64_t address) {
	if (!g_on.load(std::memory_order_relaxed)) {
		return address;
	}
	std::scoped_lock lock {g_import_mutex};
	if (auto it = g_by_thunk.find(address); it != g_by_thunk.end()) {
		return g_imports[it->second].load()->target;
	}
	return address;
}

uint64_t RealReturn(uint64_t value, uint64_t slot) {
	if (value != ExitStub()) {
		return value;
	}
	ThreadState* t = t_state;
	if (t == nullptr) {
		return value;
	}
	const uint32_t depth = std::min(t->depth.load(std::memory_order_relaxed), kShadowDepth);
	for (uint32_t i = depth; i-- > 0;) {
		if (slot == 0 || t->frames[i].slot == slot) {
			return t->frames[i].ret;
		}
	}
	return value;
}

std::string Dump(const char* reason) {
	if (!g_on.load()) {
		return {};
	}
	std::unique_lock lock {g_dump_mutex, std::defer_lock};
	for (int i = 0; i < 100 && !lock.try_lock(); i++) {
		std::this_thread::sleep_for(std::chrono::milliseconds(10));
	}
	if (!lock.owns_lock()) {
		return {};
	}
	return DumpLocked(reason);
}

void DumpOnFatal() {
	if (g_on.load()) {
		const auto path = Dump("fatal");
		std::fprintf(stderr, "svtrace hle: fatal dump %s\n", path.empty() ? "(failed)" : path.c_str());
	}
}

} // namespace SvTrace::Hle

using SvTrace::Hle::Frame;
using SvTrace::Hle::Import;
using SvTrace::Hle::Record;
using SvTrace::Hle::ThreadState;

extern "C" __attribute__((sysv_abi)) uint64_t SvHleEnter(const Import* imp, uint64_t* slot, uint64_t a0,
                                                         uint64_t a1, uint64_t a2) {
	using namespace SvTrace::Hle;
	const uint64_t tsc = Tsc();
	ThreadState*   t   = t_state != nullptr ? t_state : RegisterThread();
	const uint64_t ret = *slot;
	t->counts[imp->id]++;
	const uint32_t d = t->depth.load(std::memory_order_relaxed);
	if (d >= kShadowDepth) {
		t->overflows.fetch_add(1, std::memory_order_relaxed);
		Push(t, Record {tsc, imp->id, kEnterNoExit, static_cast<uint8_t>(std::min<uint32_t>(d, 255)), 0, a0, a1, a2,
		                ret});
		return imp->target;
	}
	// Reserve the frame before filling it: a nested entry on this thread (guest signal handler)
	// then takes the next one.
	t->depth.store(d + 1, std::memory_order_relaxed);
	Frame& f = t->frames[d];
	f        = Frame {ret, reinterpret_cast<uint64_t>(slot), tsc, a0, a1, a2, imp->id, 0};
	std::atomic_signal_fence(std::memory_order_seq_cst);
	std::atomic_thread_fence(std::memory_order_release);
	Push(t, Record {tsc, imp->id, kEnter, static_cast<uint8_t>(std::min<uint32_t>(d, 255)), 0, a0, a1, a2, ret});
	if ((t->head.load(std::memory_order_relaxed) & 0xffffu) == 1) {
		RefreshName(t); // every 64K records: scePthreadRename after the first call
	}
	*slot = ExitStub();
	return imp->target;
}

extern "C" __attribute__((sysv_abi)) uint64_t SvHleExit(uint64_t rax, uint64_t rdx, uint64_t slot) {
	using namespace SvTrace::Hle;
	const uint64_t tsc = Tsc();
	if (ThreadState* t = t_state; t != nullptr) {
		const uint32_t d = std::min(t->depth.load(std::memory_order_relaxed), kShadowDepth);
		// Normally the top frame. A deeper match means frames above it belong to another stack that
		// is suspended on this thread (fiber switch); they stay for their own exits.
		for (uint32_t i = d; i-- > 0;) {
			if (t->frames[i].slot == slot) {
				const Frame f = t->frames[i];
				for (uint32_t j = i; j + 1 < d; j++) {
					t->frames[j] = t->frames[j + 1];
				}
				std::atomic_signal_fence(std::memory_order_seq_cst);
				t->depth.store(d - 1, std::memory_order_release);
				Push(t, Record {tsc, f.id, kExit, static_cast<uint8_t>(std::min<uint32_t>(i, 255)), 0, rax, rdx,
				                f.tsc, f.ret});
				return f.ret;
			}
		}
	}
	// The call was entered on another thread (a fiber resumed elsewhere): take the return address
	// from that thread's frame; its stale frame stays (in_flight shows it, foreign_exits counts it).
	const uint32_t count = g_thread_count.load(std::memory_order_acquire);
	for (uint32_t ti = 0; ti < count; ti++) {
		ThreadState* o = g_threads[ti].load(std::memory_order_acquire);
		if (o == nullptr) {
			continue;
		}
		const uint32_t d = std::min(o->depth.load(std::memory_order_acquire), kShadowDepth);
		for (uint32_t i = d; i-- > 0;) {
			if (o->frames[i].slot == slot) {
				const Frame f = o->frames[i];
				if (ThreadState* t = t_state; t != nullptr) {
					t->foreign.fetch_add(1, std::memory_order_relaxed);
					Push(t, Record {tsc, f.id, kExit, 0, 1, rax, rdx, f.tsc, f.ret});
				}
				return f.ret;
			}
		}
	}
	std::fprintf(stderr, "svtrace hle: return through the exit stub without a shadow frame (slot %" PRIx64 ")\n",
	             slot);
	SvTrace::Hle::Dump("lost-return");
	std::fflush(nullptr);
	std::abort();
}

extern "C" SVTRACE_EXPORT int sv_trace_hle_dump(const char* reason) {
	return SvTrace::Hle::Dump(reason != nullptr ? reason : "abi").empty() ? 0 : 1;
}
