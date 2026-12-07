#ifndef KYTY_TRACE_SVTRACEAGC_H_
#define KYTY_TRACE_SVTRACEAGC_H_

// svtrace AGC import layer: every AGC, AgcDriver and VideoOut function the title imports is
// registered through SVTRACE_LIB_FUNC, which installs a thunk around the HLE function when
// KYTY_SVTRACE is set (and the plain function otherwise: zero cost, unchanged control flow).
// While a capture selects the row's channels the thunk records the guest return chain, sets the
// thread's current call (command-buffer attribution, NoteAlloc) and emits one event with the
// decoded arguments and result (svtraceAgcDecode.cpp, table svtraceAgcTable.inc).

#include "common/abi.h"
#include "trace/svtrace.h"
#include "trace/svtraceAgcDecode.h"

#include <cstdint>
#include <cstring>
#include <string>
#include <type_traits>

namespace SvTrace::Agc {

struct Binding {
	const char* nid       = nullptr;
	const char* kyty_name = nullptr;
	const Row*  row       = nullptr;     // nullptr: name + raw arguments only
	std::string fn;                      // sce name
	uint32_t    channels = static_cast<uint32_t>(Channel::Agc);
	bool        session  = false;        // log outside captures (selected res/shader rows)
};

// One binding per registration (allocated once at library init).
const Binding* Bind(const char* nid, const char* kyty_name);

// True while a capture selects the AGC channel (command-buffer attribution).
inline bool Tracing() { return On(Channel::Agc); }

// CommandBuffer::AllocateDW: `dw` dwords at `ptr` were reserved for the current call.
void NoteAlloc(const void* ptr, uint32_t dw);

inline bool Wants(const Binding* b) {
	return (g_active_channels.load(std::memory_order_relaxed) & b->channels) != 0 || b->session;
}

// The traced part of one call (guest chain, sequence number, current call, allocations).
class CallScope {
public:
	CallScope(const Binding* binding, void* return_address, void* frame);
	~CallScope();
	CallScope(const CallScope&)            = delete;
	CallScope& operator=(const CallScope&) = delete;

	void Finish(const uint64_t* args, uint32_t argc, uint64_t result, bool has_result);
	void Alloc(const void* ptr, uint32_t dw);
	[[nodiscard]] uint64_t Seq() const { return m_seq; }

private:
	const Binding* m_binding;
	void*          m_return;
	CallScope*     m_prev;
	uint64_t       m_prev_call;
	uint64_t       m_seq;
	uint64_t       m_cb_addr   = 0;
	uint64_t       m_cb_dw     = 0;
	uint32_t       m_cb_allocs = 0;
	Chain          m_chain;
};

template <typename T>
inline uint64_t Word(const T& v) {
	if constexpr (std::is_pointer_v<T>) {
		return reinterpret_cast<uint64_t>(v);
	} else if constexpr (std::is_same_v<T, bool>) {
		return v ? 1 : 0;
	} else if constexpr (std::is_enum_v<T>) {
		return static_cast<uint64_t>(static_cast<std::underlying_type_t<T>>(v));
	} else if constexpr (std::is_integral_v<T> && std::is_signed_v<T>) {
		return static_cast<uint64_t>(static_cast<int64_t>(v));
	} else if constexpr (std::is_integral_v<T>) {
		return static_cast<uint64_t>(v);
	} else if constexpr (std::is_same_v<T, float>) {
		uint32_t bits = 0;
		std::memcpy(&bits, &v, sizeof(bits));
		return bits;
	} else {
		// Trivially copyable values (ShaderRegister by value, doubles): first 8 bytes.
		static_assert(std::is_trivially_copyable_v<T>);
		uint64_t word = 0;
		std::memcpy(&word, &v, sizeof(T) < sizeof(word) ? sizeof(T) : sizeof(word));
		return word;
	}
}

template <typename R, typename... A>
using SysvFunction = KYTY_SYSV_ABI R (*)(A...);

template <auto F, int Tag>
struct Thunk;

template <typename R, typename... A, SysvFunction<R, A...> F, int Tag>
struct Thunk<F, Tag> {
	static inline const Binding* binding = nullptr;

	[[gnu::noinline]] static R Traced(void* return_address, void* frame, A... a) {
		CallScope      scope(binding, return_address, frame);
		const uint64_t args[sizeof...(A) + 1] = {Word(a)..., 0};
		if constexpr (std::is_void_v<R>) {
			F(a...);
			scope.Finish(args, sizeof...(A), 0, false);
		} else {
			R result = F(a...);
			scope.Finish(args, sizeof...(A), Word(result), true);
			return result;
		}
	}

	// Entered directly from guest code. The frame address is only a lower bound of the
	// return-address slot (Win64 frames, see CaptureChain); taking it keeps the rbp frame, so the
	// guest rbp is pushed right below that slot.
	static KYTY_SYSV_ABI R Call(A... a) {
		if (!Wants(binding)) [[likely]] {
			return F(a...);
		}
		return Traced(__builtin_return_address(0), __builtin_frame_address(0), a...);
	}
};

template <auto F, int Tag>
uint64_t Install(const char* nid, const char* kyty_name) {
	if (!Enabled()) {
		return reinterpret_cast<uint64_t>(F);
	}
	Thunk<F, Tag>::binding = Bind(nid, kyty_name);
	return reinterpret_cast<uint64_t>(&Thunk<F, Tag>::Call);
}

} // namespace SvTrace::Agc

// LIB_FUNC with the svtrace thunk (libs.h LIB_ADD semantics; the symbol name stays the Kyty
// function name).
// NOLINTNEXTLINE(cppcoreguidelines-macro-usage)
#define SVTRACE_LIB_FUNC(n, f)                                                                     \
	s->Add({n, g_library, g_module, Loader::SymbolType::Func},                                     \
	       ::SvTrace::Agc::Install<&f, __LINE__>(n, "" #f), "" #f)

#endif
