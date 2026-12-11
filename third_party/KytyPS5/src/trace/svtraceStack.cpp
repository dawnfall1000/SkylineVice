#include "trace/svtrace.h"

#include "trace/svtraceHle.h"
#include "trace/svtraceInternal.h"

#include <cinttypes>
#include <cstdio>
#include <cstring>
#include <mutex>

#ifdef _WIN32
extern "C" __declspec(dllimport) size_t __stdcall VirtualQuery(const void*, void*, size_t);
#endif

// Module table (lock-free readers) and guest return chains.

namespace SvTrace {

namespace {

constexpr uint32_t kMaxModules = 256;

struct ModuleSlot {
	std::atomic<uint64_t> base {0};
	std::atomic<uint64_t> size {0};
	std::atomic<bool>     live {false};
	bool                  main = false;
	char                  name[112] {};
	std::string           path; // writer-side only (meta.json), under g_module_mutex
};

ModuleSlot            g_slots[kMaxModules];
std::atomic<uint32_t> g_module_count {0};
std::mutex            g_module_mutex; // writers only

struct Region {
	uint64_t base       = 0;
	uint64_t end        = 0;
	uint64_t allocation = 0;
	bool     readable   = false;
};

Region Query(uint64_t address) {
	Region r;
#ifdef _WIN32
	struct Mbi {
		void*          base;
		void*          allocation_base;
		unsigned long  allocation_protect;
		unsigned short partition;
		size_t         region_size;
		unsigned long  state;
		unsigned long  protect;
		unsigned long  type;
	} mbi {};
	if (VirtualQuery(reinterpret_cast<const void*>(address), &mbi, sizeof(mbi)) == 0) {
		return r;
	}
	r.base       = reinterpret_cast<uint64_t>(mbi.base);
	r.end        = r.base + mbi.region_size;
	r.allocation = reinterpret_cast<uint64_t>(mbi.allocation_base);
	// MEM_COMMIT, and neither PAGE_NOACCESS (0x01) nor PAGE_GUARD (0x100).
	r.readable = mbi.state == 0x1000 && (mbi.protect & 0x101u) == 0 && mbi.protect != 0;
#else
	r.base     = address & ~0xfffull;
	r.end      = r.base + 0x1000;
	r.readable = true;
#endif
	return r;
}

// A contiguous readable span starting at `lo` (one stack allocation), extended region by region.
class StackBounds {
public:
	explicit StackBounds(uint64_t lo) {
		const Region r = Query(lo);
		if (r.readable) {
			m_lo         = lo;
			m_hi         = r.end;
			m_allocation = r.allocation;
		}
	}
	// True when [address, address + size) is inside the stack span; grows the span when the
	// next region belongs to the same allocation.
	bool Contains(uint64_t address, uint64_t size) {
		if (m_hi == 0 || address < m_lo || address + size < address) {
			return false;
		}
		for (int i = 0; i < 4 && address + size > m_hi; i++) {
			const Region next = Query(m_hi);
			if (!next.readable || next.base != m_hi || next.allocation != m_allocation) {
				return false;
			}
			m_hi = next.end;
		}
		return address + size <= m_hi;
	}
	[[nodiscard]] uint64_t Hi() const { return m_hi; }

private:
	uint64_t m_lo         = 0;
	uint64_t m_hi         = 0;
	uint64_t m_allocation = 0;
};

bool InModule(uint64_t address, uint64_t back) {
	const uint32_t n = g_module_count.load(std::memory_order_acquire);
	for (uint32_t i = 0; i < n; i++) {
		const auto& m = g_slots[i];
		if (!m.live.load(std::memory_order_relaxed)) {
			continue;
		}
		const uint64_t base = m.base.load(std::memory_order_relaxed);
		const uint64_t size = m.size.load(std::memory_order_relaxed);
		if (address >= base + back && address < base + size) {
			return true;
		}
	}
	return false;
}

// Length of an FF /2 (near call) instruction whose opcode byte is at p[0], or 0.
uint32_t CallFfLength(const uint8_t* p) {
	if (p[0] != 0xFF) {
		return 0;
	}
	const uint8_t modrm = p[1];
	if (((modrm >> 3u) & 7u) != 2) {
		return 0;
	}
	const uint32_t mod = modrm >> 6u;
	const uint32_t rm  = modrm & 7u;
	uint32_t       len = 2;
	if (mod == 3) {
		return len;
	}
	if (rm == 4) {
		const uint8_t sib = p[2];
		len++;
		if (mod == 0 && (sib & 7u) == 5) {
			len += 4;
		}
	} else if (mod == 0 && rm == 5) {
		len += 4; // rip-relative
	}
	if (mod == 1) {
		len += 1;
	} else if (mod == 2) {
		len += 4;
	}
	return len;
}

} // namespace

namespace Internal {

bool LooksLikeReturn(uint64_t address) {
	if (!InModule(address, 8)) {
		return false;
	}
	const auto* p = reinterpret_cast<const uint8_t*>(address);
	if (p[-5] == 0xE8) {
		return true;
	}
	for (uint32_t k = 2; k <= 8; k++) {
		if (CallFfLength(p - k) == k) {
			return true;
		}
	}
	return false;
}

std::string ModulesJson() {
	std::scoped_lock lock {g_module_mutex};
	std::string      out = "[";
	const uint32_t   n   = g_module_count.load();
	for (uint32_t i = 0; i < n; i++) {
		const auto& m = g_slots[i];
		char        buf[160];
		std::snprintf(buf, sizeof(buf),
		              "%s{\"index\":%u,\"base\":\"%" PRIx64 "\",\"size\":\"%" PRIx64
		              "\",\"main\":%s,\"live\":%s,\"name\":\"",
		              i != 0 ? "," : "", i, m.base.load(), m.size.load(), m.main ? "true" : "false",
		              m.live.load() ? "true" : "false");
		out += buf;
		AppendEscaped(out, m.name);
		out += "\",\"path\":\"";
		AppendEscaped(out, m.path);
		out += "\"}";
	}
	out += "]";
	return out;
}

std::string MainModulePath() {
	std::scoped_lock lock {g_module_mutex};
	for (uint32_t i = 0; i < g_module_count.load(); i++) {
		if (g_slots[i].main) {
			return g_slots[i].path;
		}
	}
	return {};
}

uint64_t MainModuleBase() {
	for (uint32_t i = 0; i < g_module_count.load(); i++) {
		if (g_slots[i].main) {
			return g_slots[i].base.load();
		}
	}
	return 0;
}

uint64_t MainModuleSize() {
	for (uint32_t i = 0; i < g_module_count.load(); i++) {
		if (g_slots[i].main) {
			return g_slots[i].size.load();
		}
	}
	return 0;
}

} // namespace Internal

void RegisterModule(std::string_view name, uint64_t base, uint64_t size, bool main_image) {
	std::scoped_lock lock {g_module_mutex};
	const uint32_t   n = g_module_count.load();
	for (uint32_t i = 0; i < n; i++) {
		auto& m = g_slots[i];
		if (m.live.load() && m.base.load() == base) {
			m.size.store(size);
			return; // already registered (loader + Execute both report the main image)
		}
	}
	if (n >= kMaxModules) {
		return;
	}
	auto& m = g_slots[n];
	m.base.store(base);
	m.size.store(size);
	m.main = main_image;
	const size_t len = std::min(name.size(), sizeof(m.name) - 1);
	std::memcpy(m.name, name.data(), len);
	m.name[len] = 0;
	m.live.store(true);
	g_module_count.store(n + 1, std::memory_order_release);
}

void UnregisterModule(uint64_t base) {
	std::scoped_lock lock {g_module_mutex};
	for (uint32_t i = 0; i < g_module_count.load(); i++) {
		if (g_slots[i].live.load() && g_slots[i].base.load() == base) {
			g_slots[i].live.store(false);
		}
	}
}

void SetModulePath(uint64_t base, const std::filesystem::path& path) {
	std::scoped_lock lock {g_module_mutex};
	for (uint32_t i = 0; i < g_module_count.load(); i++) {
		if (g_slots[i].live.load() && g_slots[i].base.load() == base) {
			g_slots[i].path = path.string();
		}
	}
}

GuestAddr ToGuest(uint64_t host_address) {
	const uint32_t n = g_module_count.load(std::memory_order_acquire);
	for (uint32_t i = 0; i < n; i++) {
		const auto& m = g_slots[i];
		if (!m.live.load(std::memory_order_relaxed)) {
			continue;
		}
		const uint64_t base = m.base.load(std::memory_order_relaxed);
		if (host_address >= base && host_address - base < m.size.load(std::memory_order_relaxed)) {
			return {i, host_address - base, true};
		}
	}
	return {0, host_address, false};
}

bool SafeRead(uint64_t address, void* out, size_t size) {
	if (size == 0) {
		return true;
	}
	if (address == 0 || address + size < address) {
		return false;
	}
	uint64_t cursor = address;
	for (int i = 0; i < 8 && cursor < address + size; i++) {
		const Region r = Query(cursor);
		if (!r.readable) {
			return false;
		}
		cursor = r.end;
	}
	if (cursor < address + size) {
		return false;
	}
	std::memcpy(out, reinterpret_cast<const void*>(address), size);
	return true;
}

void CaptureChain(uint64_t rip, uint64_t rsp, uint64_t rbp, Chain& out) {
	constexpr uint32_t kMax = 24;
	out.count               = 0;
	out.scanned             = false;
	if (const auto first = ToGuest(rip); first.valid) {
		out.at[out.count++] = first;
	}
	StackBounds stack(rsp & ~7ull);

	// Frame-pointer walk: each guest frame is {saved rbp, return address}; frames grow upward,
	// stay inside the stack allocation of rsp, and every return address follows a call.
	uint32_t walked = 0;
	uint64_t frame  = rbp;
	for (int depth = 0; depth < 64 && out.count < kMax; depth++) {
		if ((frame & 7u) != 0 || frame < rsp || !stack.Contains(frame, 16)) {
			break;
		}
		const auto* words = reinterpret_cast<const uint64_t*>(frame);
		// A slot of a call into a traced HLE import holds the hle exit stub (svtraceHle.h).
		const uint64_t ret_va = Hle::RealReturn(words[1], frame + 8);
		const auto     ret    = ToGuest(ret_va);
		if (!ret.valid || !Internal::LooksLikeReturn(ret_va)) {
			break;
		}
		out.at[out.count++] = ret;
		walked++;
		if (words[0] <= frame) {
			break;
		}
		frame = words[0];
	}
	if (walked >= 2) {
		return;
	}
	// Frame-pointer-less or leaf callers: scan the stack for return addresses into guest modules.
	out.scanned = true;
	out.count   = out.count - walked;
	uint64_t slot = rsp & ~7ull;
	for (uint32_t i = 0; i < 512 && out.count < kMax; i++, slot += 8) {
		if (!stack.Contains(slot, 8)) {
			break;
		}
		const uint64_t value = Hle::RealReturn(*reinterpret_cast<const uint64_t*>(slot), slot);
		const auto     g     = ToGuest(value);
		if (g.valid && Internal::LooksLikeReturn(value)) {
			out.at[out.count++] = g;
		}
	}
}

void CaptureChain(void* return_address, void* frame, Chain& out) {
	// A host function entered from guest code. Its return-address slot holds `return_address`;
	// the guest rsp at the call is slot + 8 and the guest rbp was pushed right below the slot
	// (push rbp opens every frame-pointer prologue). __builtin_frame_address(0) does not point at
	// that slot on Win64: clang sets rbp to the bottom of the fixed frame (".seh_setframe rbp, N"),
	// so locate the slot by value, upward from `frame`, inside the stack allocation.
	const auto ret = reinterpret_cast<uint64_t>(return_address);
	const auto fp  = reinterpret_cast<uint64_t>(frame) & ~7ull;
	out.count      = 0;
	out.scanned    = false;
	StackBounds stack(fp);
	// The slot is above the frame address in both layouts ([frame + 8] classic, higher on Win64).
	for (uint64_t slot = fp + 8; slot < fp + 0x1000 && stack.Contains(slot - 8, 16); slot += 8) {
		if (*reinterpret_cast<const uint64_t*>(slot) == ret) {
			CaptureChain(Hle::RealReturn(ret, slot), slot + 8, *reinterpret_cast<const uint64_t*>(slot - 8), out);
			return;
		}
	}
	if (const auto first = ToGuest(Hle::RealReturn(ret, 0)); first.valid) {
		out.at[out.count++] = first;
	}
}

} // namespace SvTrace
