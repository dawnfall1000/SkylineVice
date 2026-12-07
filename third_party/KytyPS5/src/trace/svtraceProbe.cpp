#include "trace/svtraceProbe.h"

#include "trace/svtrace.h"

#if defined(_WIN32) && (defined(_M_X64) || defined(__x86_64__))
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include "common/emulatorConfig.h"
#include "common/logging/log.h"
#include "common/subsystems.h"
#include "common/threads.h"
#include "common/virtualMemory.h"
#include "kernel/memory.h"
#include "loader/elf.h"
#include "loader/guestInstructionPatcher.h"
#include "loader/runtimeLinker.h"

#include <tlhelp32.h>
#ifdef SKYLINEVICE_KYTY_BRIDGE
#include "sv_kyty_bridge.h"
#endif

#include <Zydis/Zydis.h>
#include <algorithm>
#include <bit>
#include <charconv>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <limits>
#include <memory>
#include <mutex>
#include <utility>
#include <xbyak/xbyak.h>
#include <xbyak/xbyak_util.h>

namespace SvTrace::Probe {
namespace {
using Mem                       = Common::VirtualMemory::Mode;
constexpr size_t MaxWindow      = 14 + ZYDIS_MAX_INSTRUCTION_LENGTH - 1;
constexpr size_t TrampolineSize = 4096;
constexpr size_t MaxProbes      = 512;
constexpr size_t MaxRetained    = 4096;

struct Range {
	uint64_t begin, end;
	bool     Contains(uint64_t a) const { return begin <= a && a < end; }
};
struct Image {
	std::string            name;
	uint64_t               base = 0;
	bool                   main = false;
	std::vector<Range>     code;
	std::vector<uintptr_t> starts;
	std::vector<uint64_t>  targets;
	bool                   indexed = false;
};
struct ProbeSite {
	explicit ProbeSite(Spec s): spec(std::move(s)) {}
	~ProbeSite() { FreeUnpublished(); }
	void FreeUnpublished() {
		if (auto* ptr = std::exchange(trampoline, nullptr)) {
			if (kyty_allocation) {
				Libs::LibKernel::Memory::FreeGuestMemory(reinterpret_cast<uint64_t>(ptr),
				                                         TrampolineSize);
			} else {
				VirtualFree(ptr, 0, MEM_RELEASE);
			}
		}
		kyty_allocation = false;
	}
	Spec                           spec;
	GuestAddr                      guest {};
	uint64_t                       address         = 0;
	uint64_t                       base            = 0;
	uint8_t*                       trampoline      = nullptr;
	size_t                         size            = 0;
	bool                           absolute        = false;
	bool                           kyty_allocation = false;
	bool                           published       = false; // under the probe control mutex only
	std::array<uint8_t, MaxWindow> original {}, patch {};
	std::atomic<bool>              enabled {false};
	std::atomic<uint64_t>          hit {0};
};
struct State {
	std::mutex                              mutex;
	std::vector<Image>                      images;
	std::vector<std::unique_ptr<ProbeSite>> sites, retired;
	bool                                    ready = false;
};
State& GetState() {
	// Published stubs and their userdata can still be on a guest call stack after removal.
	// Keep them until process exit, including across reload; never free executable code in flight.
	static auto* state = new State;
	return *state;
}
void Report(std::string_view name, std::string_view result, std::string_view reason) {
	if (ProbesOn()) {
		Event(Channel::Probe, "probe.status")
		    .ToProbeLog()
		    .S("name", name)
		    .S("status", result)
		    .S("reason", reason)
		    .Commit();
	}
	std::fprintf(stderr, "svtrace probe %.*s: %.*s (%.*s)\n", static_cast<int>(name.size()),
	             name.data(), static_cast<int>(result.size()), result.data(),
	             static_cast<int>(reason.size()), reason.data());
}

const ZydisDecoder& Decoder() {
	static const auto decoder = [] {
		ZydisDecoder d {};
		ZydisDecoderInit(&d, ZYDIS_MACHINE_MODE_LONG_64, ZYDIS_STACK_WIDTH_64);
		return d;
	}();
	return decoder;
}

// The loader's PT_GNU_EH_FRAME entries are re-sync points for the linear instruction walk.
// This collects *known direct* targets. Indirect targets (e.g. computed jump tables) require
// independent validation by whoever selects a probe site.
void Index(Image& image) {
	if (image.indexed) {
		return;
	}
	for (const auto& range: image.code) {
		std::vector<uint8_t> bytes(static_cast<size_t>(range.end - range.begin));
		if (!ReadMemory(range.begin, bytes.data(), bytes.size())) {
			continue;
		}
		auto marker = std::upper_bound(image.starts.begin(), image.starts.end(), range.begin);
		for (size_t offset = 0; offset < bytes.size();) {
			const uint64_t at = range.begin + offset;
			while (marker != image.starts.end() && *marker <= at) {
				++marker;
			}
			const auto end =
			    marker == image.starts.end() ? range.end : std::min<uint64_t>(*marker, range.end);
			ZydisDecodedInstruction ins {};
			if (!ZYAN_SUCCESS(ZydisDecoderDecodeInstruction(
			        &Decoder(), nullptr, bytes.data() + offset, end - at, &ins))) {
				++offset;
				continue;
			}
			for (const auto& imm: ins.raw.imm) {
				if (imm.is_relative) {
					const auto target = at + ins.length + static_cast<uint64_t>(imm.value.s);
					if (range.Contains(target) ||
					    std::any_of(image.code.begin(), image.code.end(),
					                [&](Range r) { return r.Contains(target); })) {
						image.targets.push_back(target);
					}
				}
			}
			offset += ins.length;
		}
	}
	std::sort(image.targets.begin(), image.targets.end());
	image.targets.erase(std::unique(image.targets.begin(), image.targets.end()),
	                    image.targets.end());
	image.indexed = true;
}

template <class T>
bool Inside(const std::vector<T>& sorted, Range r) {
	const auto next = std::upper_bound(sorted.begin(), sorted.end(), r.begin);
	return next != sorted.end() && *next < r.end;
}

// All Windows guest code runs on the process's host threads, including HLE callbacks on
// non-pthread workers. Freeze that full set (except this control thread). A second snapshot
// closes the race with a thread created before its parent was suspended. Once no untracked
// thread is present, none can create another. Processes outside Kyty are not supported.
// No logger, heap allocation, user lock, or wait on a suspended thread during publication.
class Quiescence {
public:
	~Quiescence() { Thaw(); }
	Quiescence()                             = default;
	Quiescence(const Quiescence&)            = delete;
	Quiescence& operator=(const Quiescence&) = delete;
	void        Thaw() {
		while (m_count) {
			const auto t = m_threads[--m_count];
			ResumeThread(t.handle);
			CloseHandle(t.handle);
		}
	}
	const char* Freeze(Range window) {
		const DWORD pid = GetCurrentProcessId(), self = GetCurrentThreadId();
		for (size_t pass = 0; pass < 16; ++pass) {
			const size_t before = m_count;
			const HANDLE snap   = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
			if (snap == INVALID_HANDLE_VALUE) {
				return "thread snapshot failed";
			}
			THREADENTRY32 t {};
			t.dwSize            = sizeof(t);
			BOOL        present = Thread32First(snap, &t);
			const char* error   = nullptr;
			while (present) {
				const DWORD id = t.th32ThreadID;
				if (t.th32OwnerProcessID == pid && id != self && !HasThread(id)) {
					if (m_count == m_threads.size()) {
						error = "too many host threads to quiesce";
						break;
					}
					const HANDLE handle = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT |
					                                     THREAD_QUERY_LIMITED_INFORMATION,
					                                 FALSE, id);
					if (!handle) {
						if (GetLastError() != ERROR_INVALID_PARAMETER) {
							error = "opening host thread failed";
							break;
						}
					} else if (GetProcessIdOfThread(handle) != pid) {
						CloseHandle(handle);
					} else if (SuspendThread(handle) == DWORD(-1)) {
						DWORD      code = STILL_ACTIVE;
						const bool dead = GetExitCodeThread(handle, &code) && code != STILL_ACTIVE;
						CloseHandle(handle);
						if (!dead) {
							error = "host thread suspension failed";
							break;
						}
					} else {
						m_threads[m_count++] = {handle, id};
						CONTEXT ctx {};
						ctx.ContextFlags = CONTEXT_CONTROL;
						if (!GetThreadContext(handle, &ctx)) {
							error = "host thread context unavailable";
							break;
						}
						if (window.Contains(ctx.Rip)) {
							error = "host thread RIP inside overwrite window (retry command)";
							break;
						}
					}
				}
				t.dwSize = sizeof(t);
				present  = Thread32Next(snap, &t);
			}
			const DWORD last = GetLastError();
			CloseHandle(snap);
			if (error) {
				return error;
			}
			if (last != ERROR_NO_MORE_FILES) {
				return "host thread enumeration failed";
			}
			if (before == m_count) {
				return nullptr;
			}
		}
		return "host thread set did not stabilize";
	}

private:
	struct Thread {
		HANDLE handle;
		DWORD  id;
	};
	bool HasThread(DWORD id) const {
		for (size_t i = 0; i < m_count; ++i) {
			if (m_threads[i].id == id) {
				return true;
			}
		}
		return false;
	}
	std::array<Thread, 2048> m_threads;
	size_t                   m_count = 0;
};

bool WritableCode(Range r) {
	for (uint64_t p = r.begin; p < r.end;) {
		MEMORY_BASIC_INFORMATION info {};
		if (!VirtualQuery(reinterpret_cast<const void*>(p), &info, sizeof(info)) ||
		    info.State != MEM_COMMIT || info.Protect != PAGE_EXECUTE_READWRITE) {
			return false;
		}
		p = reinterpret_cast<uint64_t>(info.BaseAddress) + info.RegionSize;
	}
	return true;
}

const char* Swap(ProbeSite& site, bool on) {
	const Range window {site.address, site.address + site.size};
	const auto& expected    = on ? site.original : site.patch;
	const auto& replacement = on ? site.patch : site.original;
	Quiescence  stop;
	if (const char* error = stop.Freeze(window)) {
		return error;
	}
	// RuntimeLinker maps PT_LOAD executable program pages as host RWX via Kyty's memory layer
	// (SetProgramMemoryProtection). Don't change guest page tables or bypass GPU tracking:
	// refuse changes to any page that is no longer such a loader code page.
	if (!WritableCode(window)) {
		return "site is not on loader-writable executable memory";
	}
	std::array<uint8_t, MaxWindow> current {};
	if (!ReadMemory(site.address, current.data(), site.size) ||
	    std::memcmp(current.data(), expected.data(), site.size)) {
		return "site bytes changed since preparation";
	}
	auto* bytes = reinterpret_cast<uint8_t*>(site.address);
	std::memcpy(bytes, replacement.data(), site.size);
	if (!::FlushInstructionCache(GetCurrentProcess(), bytes, site.size)) {
		std::memcpy(bytes, expected.data(), site.size);
		::FlushInstructionCache(GetCurrentProcess(), bytes, site.size);
		return "instruction cache flush failed; bytes rolled back";
	}
	site.published |= on;
	site.enabled.store(on, std::memory_order_release);
	return nullptr;
}

bool Rel32(uint64_t target, uint64_t next, int32_t& result) {
	const auto delta = static_cast<int64_t>(target) - static_cast<int64_t>(next);
	if (delta < INT32_MIN || delta > INT32_MAX) {
		return false;
	}
	result = static_cast<int32_t>(delta);
	return true;
}

uint8_t* AllocateNear(uint64_t address) {
	SYSTEM_INFO info {};
	GetSystemInfo(&info);
	const uint64_t granularity = info.dwAllocationGranularity;
	// Leave a page of margin for the displaced instructions' new IPs.
	constexpr uint64_t max_distance = INT32_MAX - TrampolineSize;
	const uint64_t     low  = std::max(reinterpret_cast<uint64_t>(info.lpMinimumApplicationAddress),
	                                   address > max_distance ? address - max_distance : 0ull);
	const uint64_t     high = std::min(reinterpret_cast<uint64_t>(info.lpMaximumApplicationAddress),
	                                   address + max_distance);
	uint64_t           below = address & ~(granularity - 1), above = below + granularity;
	while (below >= low || above <= high) {
		const bool lower  = above > high || (below >= low && address - below <= above - address);
		uint64_t&  cursor = lower ? below : above;
		MEMORY_BASIC_INFORMATION region {};
		if (!VirtualQuery(reinterpret_cast<const void*>(cursor), &region, sizeof(region))) {
			cursor = lower ? 0 : high + 1;
			continue;
		}
		const uint64_t start = reinterpret_cast<uint64_t>(region.BaseAddress);
		const uint64_t end   = start + region.RegionSize;
		if (region.State == MEM_FREE && TrampolineSize <= end - cursor) {
			if (auto* p = VirtualAlloc(reinterpret_cast<void*>(cursor), TrampolineSize,
			                           MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)) {
				return static_cast<uint8_t*>(p);
			}
			cursor += lower ? 0 - granularity : granularity;
		} else {
			cursor = lower ? (start >= granularity ? (start - 1) & ~(granularity - 1) : 0)
			               : (end + granularity - 1) & ~(granularity - 1);
		}
	}
	return nullptr;
}

struct Instruction {
	ZydisDecodedInstruction                                  ins {};
	std::array<ZydisDecodedOperand, ZYDIS_MAX_OPERAND_COUNT> op {};
	size_t                                                   offset = 0;
};
using Window = std::vector<Instruction>;

const char* DecodeWindow(ProbeSite& site, Range range, Window& out) {
	const size_t required = site.absolute ? 14 : 5;
	while (site.size < required) {
		auto& d             = out.emplace_back();
		d.offset            = site.size;
		const auto at       = site.address + site.size;
		const auto capacity = std::min<uint64_t>(
		    {range.end - at, site.original.size() - site.size, ZYDIS_MAX_INSTRUCTION_LENGTH});
		if (!ReadMemory(at, site.original.data() + site.size, capacity) ||
		    !ZYAN_SUCCESS(ZydisDecoderDecodeFull(&Decoder(), site.original.data() + site.size,
		                                         capacity, &d.ins, d.op.data()))) {
			return "unreadable or undecodable instruction";
		}
		site.size += d.ins.length;
		const auto category = d.ins.meta.category;
		if (category == ZYDIS_CATEGORY_RET || category == ZYDIS_CATEGORY_INTERRUPT ||
		    category == ZYDIS_CATEGORY_SYSCALL || category == ZYDIS_CATEGORY_SYSRET ||
		    d.ins.mnemonic == ZYDIS_MNEMONIC_UD2 || d.ins.mnemonic == ZYDIS_MNEMONIC_ENDBR64 ||
		    d.ins.mnemonic == ZYDIS_MNEMONIC_XBEGIN) {
			return "instruction is a trap, function boundary or unsupported control transfer";
		}
		if (site.size < required &&
		    (category == ZYDIS_CATEGORY_CALL || category == ZYDIS_CATEGORY_UNCOND_BR)) {
			return "overwrite would cross a call return or unconditional transfer";
		}
	}
	return nullptr;
}

uint64_t Ip(const Xbyak::CodeGenerator& code) {
	return reinterpret_cast<uint64_t>(code.getCurr());
}
void AbsoluteJump(Xbyak::CodeGenerator& code, uint64_t target) {
	constexpr uint8_t bytes[] = {0xff, 0x25, 0, 0, 0, 0};
	code.db(bytes, sizeof(bytes));
	code.dq(target);
}
void Jump(Xbyak::CodeGenerator& code, uint64_t target) {
	int32_t rel {};
	if (Rel32(target, Ip(code) + 5, rel)) {
		code.db(0xe9);
		code.dd(static_cast<uint32_t>(rel));
	} else {
		AbsoluteJump(code, target);
	}
}

const char* Relocate(Xbyak::CodeGenerator& code, const ProbeSite& site, const Instruction& d) {
	const auto&    ins  = d.ins;
	const uint64_t from = site.address + d.offset;
	const Range    window {site.address, site.address + site.size};
	auto           bytes = std::array<uint8_t, ZYDIS_MAX_INSTRUCTION_LENGTH> {};
	std::memcpy(bytes.data(), site.original.data() + d.offset, ins.length);
	for (const auto& imm: ins.raw.imm) {
		if (!imm.is_relative) {
			continue;
		}
		const uint64_t target = from + ins.length + static_cast<uint64_t>(imm.value.s);
		if (window.Contains(target)) {
			return "relative branch lands inside overwrite window";
		}
		const auto    cat    = ins.meta.category;
		const uint8_t opcode = ins.opcode;
		const bool    jcc =
		    cat == ZYDIS_CATEGORY_COND_BR &&
		    ((ins.opcode_map == ZYDIS_OPCODE_MAP_DEFAULT && opcode >= 0x70 && opcode <= 0x7f) ||
			 (ins.opcode_map == ZYDIS_OPCODE_MAP_0F && opcode >= 0x80 && opcode <= 0x8f));
		const bool call = cat == ZYDIS_CATEGORY_CALL && opcode == 0xe8;
		const bool jmp  = cat == ZYDIS_CATEGORY_UNCOND_BR && (opcode == 0xe9 || opcode == 0xeb);
		if ((!jcc && !call && !jmp) || (imm.size != 8 && imm.size != 32)) {
			return "unsupported relative control transfer (loop/jrcxz etc.)";
		}
		// Only rewrite ordinary direct transfers, not BND or other semantic prefixes.
		const auto standard = (jcc && imm.size == 32 ? 2 : 1) + imm.size / 8;
		if (ins.length != standard) {
			return "prefixed relative control transfer";
		}
		int32_t delta = 0;
		if (Rel32(target, Ip(code) + (jcc ? 6 : 5), delta)) {
			if (jcc) {
				code.db(0x0f);
				code.db(static_cast<uint8_t>(0x80 | (opcode & 15)));
			} else {
				code.db(static_cast<uint8_t>(call ? 0xe8 : 0xe9));
			}
			code.dd(static_cast<uint32_t>(delta));
		} else if (call) {
			// call [rip+2]; jmp past the literal; qword target
			constexpr uint8_t via[] = {0xff, 0x15, 2, 0, 0, 0, 0xeb, 8};
			code.db(via, sizeof(via));
			code.dq(target);
		} else {
			if (jcc) {
				code.db(static_cast<uint8_t>(0x70 | ((opcode & 15) ^ 1)));
				code.db(14);
			}
			AbsoluteJump(code, target);
		}
		return nullptr;
	}
	for (size_t i = 0; i < ins.operand_count; ++i) {
		const auto& op = d.op[i];
		if (op.type != ZYDIS_OPERAND_TYPE_MEMORY) {
			continue;
		}
		if (op.mem.base == ZYDIS_REGISTER_EIP) {
			return "address-size overridden PC-relative memory operand";
		}
		if (op.mem.base == ZYDIS_REGISTER_RIP) {
			uint64_t target = 0;
			int32_t  delta  = 0;
			if (ins.raw.disp.size != 32 ||
			    !ZYAN_SUCCESS(ZydisCalcAbsoluteAddress(&ins, &op, from, &target)) ||
			    !Rel32(target, Ip(code) + ins.length, delta)) {
				return "RIP-relative operand out of rel32 range";
			}
			const auto width = static_cast<uint64_t>((op.size + 7) / 8);
			if (target < window.end && target + std::max<uint64_t>(width, 1) > window.begin) {
				return "RIP-relative operand points into the changed code";
			}
			std::memcpy(bytes.data() + ins.raw.disp.offset, &delta, sizeof(delta));
		}
	}
	code.db(bytes.data(), ins.length);
	return nullptr;
}

// Match the layout of Registers up to xmm; the low halves are at offset 160 in FXSAVE.
constexpr int FxOffset   = 64;
constexpr int XmmOffset  = FxOffset + 160;
constexpr int GprOffset  = FxOffset + 832; // x87/SSE + XSAVE header + 16 AVX upper halves
constexpr int StackSlot  = GprOffset + 144;
constexpr int MxcsrSlot  = StackSlot + 8;
constexpr int StackBytes = 1088;
static_assert(offsetof(Registers, xmm) == 144);

class Json {
public:
	void Append(std::string_view text) {
		if (text.size() > m_text.size() - m_pos) {
			m_failed = true;
			return;
		}
		std::memcpy(m_text.data() + m_pos, text.data(), text.size());
		m_pos += text.size();
	}
	void String(std::string_view text) {
		Append("\"");
		for (unsigned char c: text) {
			if (c == '"')
				Append("\\\"");
			else if (c == '\\')
				Append("\\\\");
			else if (c < 0x20 || c >= 0x7f) {
				const char escaped[] = {'\\', 'u', '0', '0', Hex(c >> 4), Hex(c & 15)};
				Append({escaped, sizeof(escaped)});
			} else {
				const char ch = static_cast<char>(c);
				Append({&ch, 1});
			}
		}
		Append("\"");
	}
	template <class T>
	void Number(T n) {
		char buf[32];
		const auto [end, err] = std::to_chars(buf, buf + sizeof(buf), n);
		if (err == std::errc {}) Append({buf, end});
	}
	void HexValue(uint64_t lo, bool wide = false, uint64_t hi = 0) {
		char text[34];
		text[0] = '0';
		text[1] = 'x';
		for (int p = 0; p < 16; ++p) {
			text[2 + p] = Hex((wide ? hi : lo) >> (60 - 4 * p) & 15);
			if (wide) text[18 + p] = Hex(lo >> (60 - 4 * p) & 15);
		}
		String({text, wide ? 34u : 18u});
	}
	void Emit(const Value& value) {
		switch (value.kind) {
			case ValueKind::Null: Append("null"); break;
			case ValueKind::String: String({value.text.data(), value.size}); break;
			case ValueKind::Vector: HexValue(value.lo, true, value.hi); break;
			case ValueKind::Signed: Number(std::bit_cast<int64_t>(value.lo)); break;
			case ValueKind::Unsigned: Number(value.lo); break;
		}
	}
	void Key(std::string_view text, bool& comma) {
		if (comma) Append(",");
		comma = true;
		String(text);
		Append(":");
	}
	std::string_view View() const {
		return m_failed ? std::string_view("{}") : std::string_view(m_text.data(), m_pos);
	}
	void Reset() {
		m_pos    = 0;
		m_failed = false;
	}

private:
	static char Hex(uint64_t n) { return "0123456789abcdef"[n]; }
	std::array<char, MaxFields*(MaxString * 6 + 72) + 2> m_text;
	size_t                                               m_pos    = 0;
	bool                                                 m_failed = false;
};

void LogProbe(ProbeSite* site, const uint8_t* saved) noexcept {
	if (!site->enabled.load(std::memory_order_acquire) || !ProbesOn() ||
	    (site->spec.capture && !On(Channel::Probe))) {
		return;
	}
	static thread_local bool in_probe = false;
	if (in_probe) {
		return;
	}
	in_probe                = true;
	const DWORD saved_error = GetLastError();
	try {
		[&] {
			const auto& spec = site->spec;
			Registers   regs;
			std::memcpy(&regs, saved + GprOffset, offsetof(Registers, xmm));
			std::memcpy(regs.xmm.data(), saved + XmmOffset, sizeof(regs.xmm));
			if (!spec.condition.code.empty()) {
				const auto value = Evaluate(spec.condition, regs);
				if (value.kind == ValueKind::Null || (value.lo == 0 && value.hi == 0)) {
					return;
				}
			}
			// Count qualifying hits; emit every Nth one, at most limit emitted records.
			const auto hit = site->hit.fetch_add(1, std::memory_order_relaxed) + 1;
			if (!hit || hit % spec.every != 0 || hit / spec.every > spec.limit) {
				return;
			}
			Event event(Channel::Probe, "probe");
			if (!spec.capture) event.ToProbeLog();
			event.S("name", spec.name).G("at", site->guest).U("hit", hit);
			static thread_local Json object;
			object.Reset();
			object.Append("{");
			bool comma = false;
			for (size_t i = 0; i < RegisterNames.size(); ++i) {
				if (!(spec.registers & (1ull << i))) continue;
				object.Key(RegisterNames[i], comma);
				if (i >= 18) {
					const auto& v = regs.xmm[i - 18];
					object.HexValue(v[0], true, v[1]);
				} else {
					object.HexValue(i == 16 ? regs.rip : i == 17 ? regs.flags : regs.gpr[i]);
				}
			}
			object.Append("}");
			event.Raw("regs", object.View());
			object.Reset();
			object.Append("{");
			comma = false;
			for (const auto& field: spec.fields) {
				object.Key(field.name, comma);
				object.Emit(Evaluate(field.expr, regs));
			}
			object.Append("}");
			event.Raw("vals", object.View());
			if (spec.chain) {
				Chain chain {};
				CaptureChain(regs.rip, regs.gpr[4], regs.gpr[5], chain);
				event.C(chain);
			}
			event.Commit();
		}();
	} catch (...) {
		// The generated frame is not unwindable. Never let a C++ exception cross it.
	}
	in_probe = false;
	SetLastError(saved_error);
}

bool Avx() {
	static const bool supported = Xbyak::util::Cpu().has(Xbyak::util::Cpu::tAVX);
	return supported;
}

void EmitLogger(Xbyak::CodeGenerator& c, ProbeSite& site) {
	using namespace Xbyak;
	const auto& rsp = c.rsp;
	const auto& rax = c.rax;
	const auto& rbp = c.rbp;
	// LEA and PUSH preserve flags. No write enters [guest rsp-128, guest rsp).
	c.lea(rsp, c.ptr[rsp - 128]);
	c.pushfq();
	c.push(rbp);
	c.push(rax);
	c.mov(rax, rsp);
	c.and_(rsp, -64);
	c.sub(rsp, StackBytes);
	c.mov(c.ptr[rsp + StackSlot], rax);
	for (int index = 0; index < 16; ++index) {
		if (index != 0 && index != 4 && index != 5) {
			c.mov(c.ptr[rsp + GprOffset + index * 8], Reg64(index));
		}
	}
	c.mov(c.rdx, c.ptr[rax]);
	c.mov(c.ptr[rsp + GprOffset], c.rdx);
	c.lea(c.rdx, c.ptr[rax + 152]);
	c.mov(c.ptr[rsp + GprOffset + 4 * 8], c.rdx);
	c.mov(c.rdx, c.ptr[rax + 8]);
	c.mov(c.ptr[rsp + GprOffset + 5 * 8], c.rdx);
	c.mov(c.rdx, site.address);
	c.mov(c.ptr[rsp + GprOffset + 128], c.rdx);
	c.mov(c.rdx, c.ptr[rax + 16]);
	c.mov(c.ptr[rsp + GprOffset + 136], c.rdx);
	constexpr uint8_t fxsave[] = {0x48, 0x0f, 0xae, 0x44, 0x24, FxOffset};
	c.db(fxsave, sizeof(fxsave)); // fxsave64 [rsp+64], for the logged XMM values too
	if (Avx()) {
		// XSAVE only writes its state bits; reserved header bytes must be zero for XRSTOR.
		for (int off = 512; off < 576; off += 8)
			c.mov(c.qword[rsp + FxOffset + off], 0);
		c.mov(c.eax, 7);
		c.xor_(c.edx, c.edx);
		constexpr uint8_t xsave[] = {0x48, 0x0f, 0xae, 0x64, 0x24, FxOffset};
		c.db(xsave, sizeof(xsave)); // xsave64 [rsp+64], x87/SSE/AVX only
		c.vzeroupper();
	}
	c.fninit();
	c.mov(c.dword[rsp + MxcsrSlot], 0x1f80);
	c.ldmxcsr(c.ptr[rsp + MxcsrSlot]);
	c.cld();
	// rsp is aligned and [rsp,rsp+32) is Win64 shadow space. RBP is host-nonvolatile.
	c.mov(rbp, rsp);
	c.mov(c.rcx, reinterpret_cast<uint64_t>(&site));
	c.mov(c.rdx, rsp);
	c.mov(rax, reinterpret_cast<uint64_t>(&LogProbe));
	c.call(rax);
	c.mov(rsp, rbp);
	if (Avx()) {
		c.mov(c.eax, 7);
		c.xor_(c.edx, c.edx);
		constexpr uint8_t xrstor[] = {0x48, 0x0f, 0xae, 0x6c, 0x24, FxOffset};
		c.db(xrstor, sizeof(xrstor));
	} else {
		c.fxrstor64(c.ptr[rsp + FxOffset]);
	}
	for (int index = 0; index < 16; ++index) {
		if (index != 0 && index != 4 && index != 5) {
			c.mov(Reg64(index), c.ptr[rsp + GprOffset + index * 8]);
		}
	}
	c.mov(rsp, c.ptr[rsp + StackSlot]);
	c.pop(rax);
	c.pop(rbp);
	c.popfq();
	c.lea(rsp, c.ptr[rsp + 128]);
}

const char* Prepare(ProbeSite& site, Image& image, bool force_absolute = false) {
	const auto range = std::find_if(image.code.begin(), image.code.end(),
	                                [&](Range r) { return r.Contains(site.address); });
	if (range == image.code.end()) {
		return "address outside ELF executable PT_LOAD";
	}
	site.trampoline = force_absolute ? nullptr : AllocateNear(site.address);
	// Kyty reserves the real guest image neighborhood as Windows placeholders. Those are
	// intentionally MEM_RESERVE rather than MEM_FREE and only Kyty may consume them.
	if (!site.trampoline && !force_absolute && image.base != 0) {
		constexpr uint64_t radius = INT32_MAX - TrampolineSize;
		const uint64_t     low    = site.address > radius ? site.address - radius : 1;
		for (const uint64_t hint: {site.address, low}) {
			const uint64_t mapped = Libs::LibKernel::Memory::AllocateProgramMemory(
			    hint, TrampolineSize, Mem::ExecuteReadWrite, "svtrace_probe");
			if (!mapped) continue;
			int32_t unused = 0;
			if (Rel32(mapped, site.address + 5, unused) &&
			    Rel32(site.address, mapped + TrampolineSize, unused)) {
				site.trampoline      = reinterpret_cast<uint8_t*>(mapped);
				site.kyty_allocation = true;
				break;
			}
			Libs::LibKernel::Memory::FreeGuestMemory(mapped, TrampolineSize);
		}
	}
	site.absolute = site.trampoline == nullptr;
	if (site.absolute) {
		site.trampoline = static_cast<uint8_t*>(
		    VirtualAlloc(nullptr, TrampolineSize, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
		if (!site.trampoline) return "allocating trampoline failed";
	}
	Window instructions;
	if (const auto* reason = DecodeWindow(site, *range, instructions)) return reason;
	const Range window {site.address, site.address + site.size};
#ifdef SKYLINEVICE_KYTY_BRIDGE
	if (image.main && SkylineVice::Kyty::OverlapsPlanWrite(site.spec.va, site.size)) {
		return "overwrite overlaps a SkylineVice plan write";
	}
#endif
	if (Inside(image.starts, window)) return "overwrite crosses a known function entry";
	if (Inside(image.targets, window))
		return "known direct branch targets the overwrite window interior";
	try {
		Xbyak::CodeGenerator code(TrampolineSize, site.trampoline);
		EmitLogger(code, site);
		for (const auto& ins: instructions) {
			if (const auto* reason = Relocate(code, site, ins)) return reason;
		}
		Jump(code, window.end);
		code.ready();
		const auto addr = reinterpret_cast<uint64_t>(site.trampoline);
		if (site.kyty_allocation) {
			// These allocations are private guest runtime code (never GPU-tracked data).
			if (!Libs::LibKernel::Memory::ProtectGuestMemory(addr, TrampolineSize,
			                                                 Mem::ExecuteRead)) {
				return "protecting Kyty trampoline failed";
			}
		} else if (!Common::VirtualMemory::Protect(addr, TrampolineSize, Mem::ExecuteRead)) {
			return "protecting host trampoline failed";
		}
		if (!Common::VirtualMemory::FlushInstructionCache(addr, code.getSize())) {
			return "publishing executable trampoline failed";
		}
		std::fill(site.patch.begin(), site.patch.end(), 0x90);
		if (site.absolute) {
			constexpr uint8_t bytes[] = {0xff, 0x25, 0, 0, 0, 0};
			std::memcpy(site.patch.data(), bytes, sizeof(bytes));
			std::memcpy(site.patch.data() + sizeof(bytes), &addr, sizeof(addr));
		} else {
			int32_t offset = 0;
			if (!Rel32(addr, site.address + 5, offset))
				return "near trampoline is not rel32-reachable";
			site.patch[0] = 0xe9;
			std::memcpy(site.patch.data() + 1, &offset, sizeof(offset));
		}
	} catch (...) {
		return "Xbyak trampoline generation failed";
	}
	return nullptr;
}

bool SetLocked(State& state, ProbeSite& site, bool enable) {
	if (site.enabled.load(std::memory_order_relaxed) == enable) {
		return true;
	}
	if (enable && site.size == 0) {
		auto image = std::find_if(state.images.begin(), state.images.end(), [&](const Image& i) {
			return site.spec.module == "main" ? i.main : i.name == site.spec.module;
		});
		if (image == state.images.end() || site.spec.va > UINT64_MAX - image->base) {
			Report(site.spec.name, "refused", "module not found or address overflow");
			return false;
		}
		Index(*image);
		site.base    = image->base;
		site.address = image->base + site.spec.va;
		site.guest   = ToGuest(site.address);
		if (!site.guest.valid || site.guest.va != site.spec.va) {
			Report(site.spec.name, "refused", "site not resolved in trace module table");
			return false;
		}
		// Check before decoding as well as after: a sibling probe may already occupy the site.
		for (const auto& other: state.sites) {
			if (other.get() != &site && other->enabled.load(std::memory_order_relaxed) &&
			    Range {other->address, other->address + other->size}.Contains(site.address)) {
				Report(site.spec.name, "refused", "site overlaps another enabled probe");
				return false;
			}
		}
		if (const auto* reason = Prepare(site, *image)) {
			Report(site.spec.name, "refused", reason);
			site.FreeUnpublished();
			site.size = 0;
			return false;
		}
	}
	if (enable) {
		for (const auto& other: state.sites) {
			if (other.get() != &site && other->enabled.load(std::memory_order_relaxed) &&
			    other->address < site.address + site.size &&
			    site.address < other->address + other->size) {
				Report(site.spec.name, "refused", "overwrite overlaps another enabled probe");
				// Swap checks exact bytes after all sibling probes are disabled.
				return false;
			}
		}
	}
	if (const char* reason = Swap(site, enable)) {
		Report(site.spec.name, "refused", reason);
		return false;
	}
	Report(site.spec.name, enable ? "installed" : "removed",
	       enable ? (site.absolute ? "absolute jump (14 bytes)" : "near jmp rel32 (5 bytes)")
	              : "original bytes restored");
	return true;
}

bool RemoveLocked(State& state) {
	bool ok = true;
	for (auto& site: state.sites) {
		ok = SetLocked(state, *site, false) && ok;
	}
	return ok;
}
} // namespace

void RegisterImage(const Loader::Program& program) {
	if (!ProbesOn() || !program.elf) return;
	std::scoped_lock lock(GetState().mutex);
	auto&            images = GetState().images;
	if (std::any_of(images.begin(), images.end(),
	                [&](const Image& i) { return i.base == program.base_vaddr; })) {
		return;
	}
	Image image;
	image.name          = program.file_name.filename().string();
	image.base          = program.base_vaddr;
	image.main          = !program.elf->IsShared();
	const auto* headers = program.elf->GetPhdr();
	for (size_t i = 0; i < program.elf->GetEhdr()->e_phnum; ++i) {
		const auto&    p  = headers[i];
		const uint64_t at = image.base + p.p_vaddr;
		if ((p.p_type == Loader::PT_LOAD || p.p_type == Loader::PT_OS_RELRO) &&
		    (p.p_flags & Loader::PF_X) && p.p_filesz != 0) {
			image.code.push_back({at, at + p.p_filesz});
		} else if (p.p_type == Loader::PT_GNU_EH_FRAME) {
			Loader::DecodeEhFrameFunctionStarts(at, p.p_memsz, &image.starts);
		}
	}
	image.starts.push_back(image.base + program.elf->GetEhdr()->e_entry);
	if (const auto* info = program.dynamic_info.get();
	    info && info->symbol_table && info->symbol_table_entry_size == sizeof(Loader::Elf64_Sym)) {
		for (size_t i = 0; i < info->symbol_table_total_size / sizeof(Loader::Elf64_Sym); ++i) {
			const auto& symbol = info->symbol_table[i];
			if (symbol.GetType() == Loader::STT_FUNC && symbol.st_value != 0) {
				image.starts.push_back(image.base + symbol.st_value);
			}
		}
	}
	std::sort(image.starts.begin(), image.starts.end());
	image.starts.erase(std::unique(image.starts.begin(), image.starts.end()), image.starts.end());
	images.push_back(std::move(image));
}

void ForgetImage(uint64_t base) {
	if (!ProbesOn()) return;
	auto&            state = GetState();
	std::scoped_lock lock(state.mutex);
	std::erase_if(state.images, [&](const Image& image) { return image.base == base; });
	for (auto& site: state.sites) {
		if (site && site->base == base) {
			site->enabled.store(false, std::memory_order_release);
			if (site->published)
				state.retired.push_back(std::move(site));
			else
				site.reset();
		}
	}
	std::erase(state.sites, nullptr);
}

void InstallFromEnv() {
	if (!ProbesOn()) return;
	{
		auto&            state = GetState();
		std::scoped_lock lock(state.mutex);
		state.ready = true;
	}
	ReloadFromEnv();
}

bool ReloadFromEnv() {
	if (!ProbesOn()) return false;
	auto&            state = GetState();
	std::scoped_lock lock(state.mutex);
	if (!state.ready) return false;
	std::vector<Spec> specs;
	if (const char* path = std::getenv("KYTY_SVTRACE_PROBES"); path && *path) {
		std::ifstream input(path);
		if (!input.is_open()) {
			Report(path, "refused", "cannot open probe spec");
			return false;
		}
		std::string text;
		ParseError  error;
		size_t      line = 0;
		while (std::getline(input, text)) {
			if (text.size() > 16384 || !ParseLine(text, ++line, specs, error) ||
			    specs.size() > MaxProbes) {
				const auto reason = error.line
				                        ? "line " + std::to_string(error.line) + ":" +
				                              std::to_string(error.column) + ": " + error.text
				                        : "probe spec size limit exceeded";
				Report(path, "refused", reason);
				return false;
			}
		}
		if (input.bad()) {
			Report(path, "refused", "error reading probe spec");
			return false;
		}
	}
	if (state.retired.size() + state.sites.size() + specs.size() > MaxRetained) {
		Report("reload", "refused", "trampoline retention limit reached; restart Kyty");
		return false;
	}
	// Index each requested module before writing any probe bytes. Stale indexes survive reload
	// for the same mapped image, so an instrumentation branch never colors those results.
	for (const auto& spec: specs) {
		for (auto& image: state.images) {
			if (spec.module == "main" ? image.main : spec.module == image.name) Index(image);
		}
	}
	if (!RemoveLocked(state)) return false;
	for (auto& site: state.sites) {
		if (site->published) state.retired.push_back(std::move(site));
	}
	state.sites.clear();
	for (auto& spec: specs)
		state.sites.push_back(std::make_unique<ProbeSite>(std::move(spec)));
	bool ok = true;
	for (auto& site: state.sites)
		ok = SetLocked(state, *site, true) && ok;
	return ok;
}

bool SetEnabled(std::string_view name, bool enabled) {
	if (!ProbesOn()) return false;
	auto&            state = GetState();
	std::scoped_lock lock(state.mutex);
	for (auto& site: state.sites) {
		if (site->spec.name == name) return SetLocked(state, *site, enabled);
	}
	Report(name, "refused", "probe name not found");
	return false;
}

bool RemoveAll() {
	if (!ProbesOn()) return true;
	auto&            state = GetState();
	std::scoped_lock lock(state.mutex);
	return RemoveLocked(state);
}

// The in-process regressions below exercise Prepare/Swap, not an alternate detour engine.
namespace {
struct TestBuffer {
	TestBuffer()
	    : bytes(static_cast<uint8_t*>(
	          VirtualAlloc(nullptr, 8192, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE))) {}
	~TestBuffer() {
		if (bytes) VirtualFree(bytes, 0, MEM_RELEASE);
	}
	uint8_t* bytes;
};

// Local title bytes, copied from the stated retail ELF VAs. RIP data and call
// displacements are rebound to fixture-local storage/functions before execution.
struct Fixture {
	uint64_t                       va;
	const char*                    name;
	std::initializer_list<uint8_t> instruction;
};

bool RunFixture(const Fixture& sample, bool absolute) {
	TestBuffer buf;
	if (!buf.bytes) return false;
	auto* bytes = buf.bytes;
	std::memset(bytes, 0x90, 8192);
	constexpr size_t SiteOffset = 64;
	constexpr size_t DataOffset = 1536;
	auto*            at         = bytes + SiteOffset;
	auto*            data       = bytes + DataOffset;
	std::copy(sample.instruction.begin(), sample.instruction.end(), at);
	Xbyak::CodeGenerator entry(SiteOffset, bytes);
	entry.sub(entry.rsp, 40); // independent Win64 caller shadow space for the fixture's call
	entry.mov(entry.eax, 17);
	entry.mov(entry.r10d, 0x13579bdf);
	entry.test(entry.ecx, entry.ecx);
	entry.nop(SiteOffset - entry.getSize());
	entry.ready();
	const auto           n = sample.instruction.size();
	Xbyak::CodeGenerator next(128, at + n);
	const auto           data32 = [&](size_t offset) {
		const int32_t d = static_cast<int32_t>(data - (at + n));
		std::memcpy(at + offset, &d, 4);
	};
	int                    expected[2] = {17, 17};
	const std::string_view kind(sample.name);
	// Branch cases start with ECX/ZF control from entry, and test both directions.
	if (kind == "jcc8" || kind == "jcc32") {
		const int32_t        off = kind == "jcc8" ? 0x28 : 0x390;
		Xbyak::CodeGenerator taken(32, at + n + off);
		taken.mov(taken.eax, 91);
		taken.add(taken.rsp, 40);
		taken.ret();
		taken.ready();
		expected[kind == "jcc8" ? 0 : 1] = 91;
	} else if (kind == "mov") {
		data32(3);
		std::memset(data, 0, 8);
		data[0]     = 48;
		expected[0] = expected[1] = 48;
	} else if (kind == "lea") {
		data32(3);
		next.mov(next.rdx, reinterpret_cast<uint64_t>(data));
		next.xor_(next.eax, next.eax);
		next.cmp(next.rcx, next.rdx);
		next.sete(next.al);
		expected[0] = expected[1] = 1;
	} else if (kind == "cmp") {
		data32(2);
		*data = 0;
		next.sete(next.al);
		expected[0] = expected[1] = 1;
	} else if (kind == "call") {
		data32(1);
		Xbyak::CodeGenerator callee(32, data);
		callee.mov(callee.eax, 99);
		callee.ret();
		callee.ready();
		expected[0] = expected[1] = 99;
	} else if (kind == "vex") {
		data32(4);
		std::memset(data, 0, 16);
		data[0] = 57;
		next.vmovd(next.eax, next.xmm2);
		expected[0] = expected[1] = 57;
	} else if (kind == "prologue") {
		// push rbp; mov rbp,rsp; push r15; undo it in the continuation.
		next.pop(next.r15);
		next.pop(next.rbp);
	}
	if (absolute) {
		next.nop(20);
	}
	next.add(next.rsp, 40);
	next.ret();
	next.ready();
	::FlushInstructionCache(GetCurrentProcess(), bytes, 8192);
	const auto fn = reinterpret_cast<int (*)(int)>(bytes);
	if (fn(0) != expected[0] || fn(1) != expected[1]) return false;
	const auto        base      = reinterpret_cast<uint64_t>(bytes);
	const std::string spec_line = std::string(sample.name) +
	                              " fixture:40 limit=2 if=(r10==0x13579bdf) " +
	                              "observed=r10 flags=eflags vec=xmm15 memory=u8[" +
	                              std::to_string(reinterpret_cast<uint64_t>(data + 64)) + "]";
	data[64]                    = 0x42;
	std::vector<Spec> spec;
	ParseError        error;
	if (!ParseLine(spec_line, 1, spec, error)) return false;
	ProbeSite site(std::move(spec[0]));
	site.address = reinterpret_cast<uint64_t>(at);
	site.guest   = {0, sample.va, true};
	Image image;
	image.code.push_back({base, base + 8192});
	const auto* prepare = Prepare(site, image, absolute);
	if (prepare) {
		std::fprintf(stderr, "%s fixture prepare: %s\n", sample.name, prepare);
		return false;
	}
	const auto* install = Swap(site, true);
	if (install) {
		std::fprintf(stderr, "%s fixture install: %s\n", sample.name, install);
		return false;
	}
	const bool match = fn(0) == expected[0] && fn(1) == expected[1] && site.hit.load() == 2;
	return !Swap(site, false) && match && fn(0) == expected[0] && fn(1) == expected[1] &&
	       !std::memcmp(at, site.original.data(), site.size);
}

bool RunStateFixture() {
	TestBuffer buf;
	if (!buf.bytes) return false;
	const auto           addr = reinterpret_cast<uint64_t>(buf.bytes);
	Xbyak::CodeGenerator c(4096, buf.bytes);
	const Xbyak::Reg64   output = c.rcx;
	c.mov(c.eax, 0x42f);
	c.mov(c.dword[c.rsp - 128], c.eax); // first byte of the SysV red zone
	c.mov(c.dword[c.rsp - 4], c.eax);   // last word of the SysV red zone
	c.mov(c.dword[c.rsp - 136], c.eax); // scratch source outside the red zone
	if (Avx()) {
		c.vbroadcastss(c.ymm15, c.ptr[c.rsp - 136]);
		c.vbroadcastss(c.ymm6, c.ptr[c.rsp - 136]);
	}
	c.cmp(c.eax, 0x42f);
	const uint64_t address = Ip(c);
	c.nop(5);
	c.sete(c.dl); // prove equality flags weren't changed by the logger
	c.mov(c.eax, c.dword[c.rsp - 128]);
	c.add(c.eax, c.dword[c.rsp - 4]);
	c.movzx(c.edx, c.dl);
	c.add(c.eax, c.edx);
	if (Avx()) {
		c.vmovdqu(c.ptr[output], c.ymm15);
		c.vmovdqu(c.ptr[output + 32], c.ymm6);
		// Restore Windows caller's low halves at the wrapper boundary below, not here.
	}
	c.ret();
	c.ready();
	// Win64 treats xmm6/xmm15 as nonvolatile: save both around the guest fixture.
	Xbyak::CodeGenerator wrapper(256, buf.bytes + 4096);
	wrapper.sub(wrapper.rsp, 72);
	wrapper.movdqu(wrapper.ptr[wrapper.rsp + 32], wrapper.xmm6);
	wrapper.movdqu(wrapper.ptr[wrapper.rsp + 48], wrapper.xmm15);
	wrapper.mov(wrapper.rax, addr);
	wrapper.call(wrapper.rax);
	if (Avx()) wrapper.vzeroupper();
	wrapper.movdqu(wrapper.xmm6, wrapper.ptr[wrapper.rsp + 32]);
	wrapper.movdqu(wrapper.xmm15, wrapper.ptr[wrapper.rsp + 48]);
	wrapper.add(wrapper.rsp, 72);
	wrapper.ret();
	wrapper.ready();
	::FlushInstructionCache(GetCurrentProcess(), buf.bytes, 8192);
	const auto               fn = reinterpret_cast<int (*)(void*)>(buf.bytes + 4096);
	std::array<uint32_t, 16> baseline {}, hooked {};
	if (fn(baseline.data()) != 2 * 0x42f + 1) return false;
	std::vector<Spec> spec;
	ParseError        error;
	if (!ParseLine("state fixture:0 limit=1 state=u32[rsp-128] ymmLow=xmm15", 1, spec, error))
		return false;
	ProbeSite site(std::move(spec[0]));
	site.address = address;
	site.guest   = {0, address - addr, true};
	Image image;
	image.code.push_back({addr, addr + 8192});
	if (Prepare(site, image) || Swap(site, true)) return false;
	const bool same =
	    fn(hooked.data()) == 2 * 0x42f + 1 && baseline == hooked && site.hit.load() == 1;
	return !Swap(site, false) && same && (!Avx() || baseline[15] == 0x42f);
}

bool RunRefusalFixtures() {
	TestBuffer buf;
	if (!buf.bytes) return false;
	const auto address = reinterpret_cast<uint64_t>(buf.bytes);
	Image      image;
	image.code.push_back({address, address + 8192});
	std::memset(buf.bytes, 0x90, 8192);
	buf.bytes[0] = 0xe2; // loop must not be widened like a plain Jcc
	buf.bytes[1] = 8;
	{
		ProbeSite loop({});
		loop.address       = address;
		const auto* reason = Prepare(loop, image);
		if (!reason || std::string_view(reason).find("loop") == std::string_view::npos)
			return false;
	}
	buf.bytes[0]  = 0x90;
	image.targets = {address + 1};
	{
		ProbeSite incoming({});
		incoming.address   = address;
		const auto* reason = Prepare(incoming, image);
		if (!reason || std::string_view(reason).find("branch") == std::string_view::npos)
			return false;
	}
	image.targets.clear();
	image.starts = {address + 3};
	{
		ProbeSite boundary({});
		boundary.address   = address;
		const auto* reason = Prepare(boundary, image);
		if (!reason || std::string_view(reason).find("function entry") == std::string_view::npos)
			return false;
	}
	DWORD old = 0;
	if (!VirtualProtect(buf.bytes + 4096, 4096, PAGE_READWRITE | PAGE_GUARD, &old)) return false;
	uint64_t data = 0;
	if (ReadMemory(address + 4093, &data, sizeof(data))) return false;
	MEMORY_BASIC_INFORMATION info {};
	if (!VirtualQuery(buf.bytes + 4096, &info, sizeof(info)) || !(info.Protect & PAGE_GUARD))
		return false;
	if (!VirtualProtect(buf.bytes + 4096, 4096, PAGE_NOACCESS, &old)) return false;
	return !ReadMemory(address + 4096, &data, sizeof(data));
}
bool RunControlFixture() {
	TestBuffer buf;
	if (!buf.bytes) return false;
	const std::filesystem::path path =
	    std::filesystem::current_path() / "svtrace-probe-test-output/probe.spec";
	const auto write = [&](const char* text) {
		std::ofstream spec(path, std::ios::trunc);
		spec << text;
		return static_cast<bool>(spec);
	};
	if (_putenv_s("KYTY_SVTRACE_PROBES", path.string().c_str()) ||
	    !write("control fixture:0 when=always every=2 limit=1 sample=rcx\ncaptureOnly fixture:10 "
	           "when=capture sample=rcx\n")) {
		return false;
	}
	const uint64_t          base       = reinterpret_cast<uint64_t>(buf.bytes);
	constexpr unsigned char original[] = {0xb8, 0x37, 0, 0, 0, 0xc3};
	std::memcpy(buf.bytes, original, sizeof(original));
	std::memcpy(buf.bytes + 0x10, original, sizeof(original));
	Common::VirtualMemory::FlushInstructionCache(base, 0x10 + sizeof(original));
	Image image;
	image.name = "fixture";
	image.base = base;
	image.code.push_back({base, base + 8192});
	{
		auto&            state = GetState();
		std::scoped_lock lock(state.mutex);
		state.images.push_back(std::move(image));
	}
	RegisterModule("fixture", base, 8192, false);
	SvTrace::OnGuestImageMapped();
	const auto fn         = reinterpret_cast<int (*)(int)>(buf.bytes);
	const auto capture_fn = reinterpret_cast<int (*)(int)>(buf.bytes + 0x10);
	const auto detoured   = [&] { return buf.bytes[0] == 0xe9 && buf.bytes[0x10] == 0xe9; };
	const auto restored   = [&](size_t offset) {
		return !std::memcmp(buf.bytes + offset, original, sizeof(original));
	};
	const auto command = [&](const char* text) {
		std::ofstream control(path.parent_path() / "control", std::ios::trunc);
		control << text << '\n';
		control.close();
		if (!control) return false;
		SvTrace::OnFlip(0);
		return true;
	};
	bool ok = detoured() && fn(10) == 55 && fn(20) == 55 && fn(30) == 55 && fn(40) == 55 &&
	          capture_fn(99) == 55;
	ok      = ok && write("bad fixture:0 flags=u32[\n") && command("probes reload") && detoured();
	ok      = ok && command("probe off control") && restored(0) && fn(80) == 55 &&
	          command("probe on control") && detoured();
	ok      = ok && write("control fixture:0 limit=1 sample=rcx\n") && command("probes reload") &&
	          buf.bytes[0] == 0xe9 && restored(0x10) && fn(50) == 55;
	ok      = command("stop") && ok;
	ok      = ok && restored(0) && restored(0x10);
	ForgetImage(base);
	return ok;
}

bool RunKytyAllocationFixture() {
	// Use the real loader placement. The trampoline must consume a Kyty-owned placeholder,
	// not fall back to a distant absolute jump just because VirtualQuery reports MEM_RESERVE.
	using namespace Libs::LibKernel;
	Common::InitializeThreads();
	Common::Subsystems subsystems;
	subsystems.Initialize<Config::Lifecycle>();
	Config::ConfigOptions options;
	options.printf_direction = Config::LogDirection::Silent;
	Config::Load(options);
	subsystems.Initialize<Log::Lifecycle>();
	subsystems.Initialize<Memory::Lifecycle>();
	constexpr uint64_t kStockImageBase = 0x900000000ull;
	const uint64_t base = Memory::AllocateProgramMemory(kStockImageBase, TrampolineSize,
	                                                    Mem::ExecuteReadWrite, "svtrace_fixture");
	if (!base) return false;
	auto*                   bytes     = reinterpret_cast<uint8_t*>(base);
	constexpr unsigned char fixture[] = {0xb8, 0x37, 0, 0, 0, 0xc3}; // mov eax,55 ; ret
	std::memcpy(bytes, fixture, sizeof(fixture));
	Common::VirtualMemory::FlushInstructionCache(base, sizeof(fixture));
	Image image;
	image.base = base;
	image.code.push_back({base, base + TrampolineSize});
	ProbeSite site({});
	site.address       = base;
	site.guest         = {0, 0, true};
	site.spec.name     = "kyty-allocated";
	const auto  fn     = reinterpret_cast<int (*)()>(bytes);
	const char* reason = Prepare(site, image);
	if (!reason && (!site.kyty_allocation || site.absolute))
		reason = "fixture did not use a near Kyty page";
	if (!reason) reason = Swap(site, true);
	const bool result = !reason && fn() == 55 && site.hit.load() == 1;
	if (!reason) reason = Swap(site, false);
	if (reason) std::fprintf(stderr, "Kyty allocation fixture: %s\n", reason);
	return !reason && result && fn() == 55 && Memory::FreeGuestMemory(base, TrampolineSize);
}
} // namespace

bool RunEngineTests() {
	if (!Enabled() || !ProbesOn()) return false;
	const Fixture fixtures[] = {
	    {0x513d50, "prologue", {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57}},
	    {0x51366f, "mov", {0x48, 0x8b, 0x05, 0x32, 0x69, 0xed, 0x09}},
	    {0x513d64, "lea", {0x48, 0x8d, 0x0d, 0xe5, 0xd7, 0xaf, 0xff}},
	    {0x513eac, "cmp", {0x80, 0x3d, 0xbd, 0xdd, 0x2a, 0x0e, 0x00}},
	    {0x512f1b, "call", {0xe8, 0x30, 0x0e, 0x00, 0x00}},
	    {0x512ef6, "jcc8", {0x74, 0x28}},
	    {0x513d72, "jcc32", {0x0f, 0x85, 0x90, 0x03, 0x00, 0x00}},
	    {0x5137c1, "vex", {0xc5, 0xf8, 0x10, 0x15, 0x77, 0xe2, 0x2a, 0x0e}},
	};
	for (const auto& fixture: fixtures) {
		if (std::string_view(fixture.name) == "vex" && !Avx()) continue;
		if (!RunFixture(fixture, false)) {
			std::fprintf(stderr, "relocation fixture %s failed\n", fixture.name);
			return false;
		}
	}
	if (!RunFixture(fixtures[6], true)) {
		std::fprintf(stderr, "absolute relocation fixture failed\n");
		return false;
	}
	if (!RunStateFixture()) {
		std::fprintf(stderr, "register/red-zone/flags fixture failed\n");
		return false;
	}
	return RunRefusalFixtures() && RunControlFixture() && RunKytyAllocationFixture();
}
} // namespace SvTrace::Probe
#else
namespace SvTrace::Probe {
void RegisterImage(const Loader::Program&) {}
void ForgetImage(uint64_t) {}
void InstallFromEnv() {}
bool ReloadFromEnv() {
	return false;
}
bool SetEnabled(std::string_view, bool) {
	return false;
}
bool RemoveAll() {
	return true;
}
bool RunEngineTests() {
	return false;
}
} // namespace SvTrace::Probe
#endif
