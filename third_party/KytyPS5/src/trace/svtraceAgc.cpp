#include "trace/svtraceAgc.h"

#include "trace/svtraceAgcDecode.h"

#include <cstddef>
#include <mutex>
#include <vector>

#if !defined(SVTRACE_STANDALONE)
#include "libs/agc.h"
#include "graphics/shader/shader.h"
#endif

namespace SvTrace::Agc {

#if !defined(SVTRACE_STANDALONE)
// The decoder mirrors these console layouts; keep them in step with Kyty's definitions.
static_assert(sizeof(MRegister) == sizeof(Libs::Graphics::ShaderRegister));
static_assert(sizeof(MPacket) == sizeof(Libs::Graphics::AgcDriver::Packet));
static_assert(offsetof(MPacket, dw_num) == offsetof(Libs::Graphics::AgcDriver::Packet, dw_num));
static_assert(sizeof(MShaderUserData) == sizeof(Libs::Graphics::ShaderUserData));
static_assert(offsetof(MShaderUserData, eud_size_dw) == offsetof(Libs::Graphics::ShaderUserData, eud_size_dw));
static_assert(offsetof(MShaderUserData, sharp_resource_count) ==
              offsetof(Libs::Graphics::ShaderUserData, sharp_resource_count));
static_assert(sizeof(MShaderSpecials) == sizeof(Libs::Graphics::ShaderSpecialRegs));
static_assert(offsetof(MShaderSpecials, vgt_gs_out_prim_type) ==
              offsetof(Libs::Graphics::ShaderSpecialRegs, vgt_gs_out_prim_type));
static_assert(sizeof(MShader) == sizeof(Libs::Graphics::Shader));
static_assert(offsetof(MShader, shader_size) == offsetof(Libs::Graphics::Shader, shader_size));
static_assert(offsetof(MShader, type) == offsetof(Libs::Graphics::Shader, type));
static_assert(offsetof(MShader, num_sh_registers) == offsetof(Libs::Graphics::Shader, num_sh_registers));
#endif
static_assert(sizeof(MVideoOutBuffers) == 32);
static_assert(sizeof(MVideoOutBufferAttribute2) == 80);

namespace {

thread_local CallScope* t_scope = nullptr;

} // namespace

const Binding* Bind(const char* nid, const char* kyty_name) {
	static std::mutex                   mutex;
	static std::vector<const Binding*>* bindings = new std::vector<const Binding*>();
	std::scoped_lock                    lock {mutex};
	auto*                               b = new Binding(); // lives for the process
	b->nid                                = nid;
	b->kyty_name                          = kyty_name;
	b->row                                = FindRow(nid != nullptr ? nid : "");
	if (b->row != nullptr) {
		b->fn       = b->row->fn;
		b->channels = b->row->channels;
		b->session  = b->row->session && (SelectedChannels() & b->row->channels) != 0;
	} else {
		std::string name = kyty_name != nullptr ? kyty_name : "?";
		if (const auto colon = name.rfind("::"); colon != std::string::npos) {
			name = name.substr(colon + 2);
		}
		b->fn = "sce" + name;
	}
	bindings->push_back(b);
	return b;
}

CallScope::CallScope(const Binding* binding, void* return_address, void* frame)
    : m_binding(binding), m_return(return_address), m_prev(t_scope), m_prev_call(CurrentCall()),
      m_seq(ReserveSeq()) {
	CaptureChain(return_address, frame, m_chain);
	t_scope = this;
	SetCurrentCall(m_seq);
}

CallScope::~CallScope() {
	t_scope = m_prev;
	SetCurrentCall(m_prev_call);
}

void CallScope::Alloc(const void* ptr, uint32_t dw) {
	if (m_cb_allocs++ == 0) {
		m_cb_addr = reinterpret_cast<uint64_t>(ptr);
	}
	m_cb_dw += dw;
	NoteCommandWrite(ptr, dw, m_seq);
}

void CallScope::Finish(const uint64_t* args, uint32_t argc, uint64_t result, bool has_result) {
	const Row*     row     = m_binding->row;
	const uint32_t active  = g_active_channels.load(std::memory_order_relaxed);
	const bool     capture = (active & m_binding->channels) != 0;
	if (!capture && !(m_binding->session && active == 0)) {
		return; // a capture is running but does not select this row's channels
	}
	const char* kind  = row != nullptr ? row->kind : "agc.call";
	Event       event(Channel::Agc, kind);
	event.WithSeq(m_seq).S("fn", m_binding->fn).S("nid", m_binding->nid != nullptr ? m_binding->nid : "");
	event.G("ret", ToGuest(reinterpret_cast<uint64_t>(m_return))).C(m_chain);
	CallInfo info;
	info.args       = args;
	info.argc       = argc;
	info.result     = result;
	info.has_result = has_result;
	info.seq        = m_seq;
	event.Raw("args", DecodeArgs(row, info));
	if (m_cb_allocs != 0) {
		char cb[96];
		std::snprintf(cb, sizeof(cb), "{\"addr\":\"%llx\",\"dw\":%llu,\"n\":%u}",
		              static_cast<unsigned long long>(m_cb_addr), static_cast<unsigned long long>(m_cb_dw),
		              m_cb_allocs);
		event.Raw("cb", cb);
	}
	if (has_result) {
		event.X("result", result);
	}
	DecodeExtra(row, info, event);
	if (m_binding->session) {
		event.ToSessionLog();
	}
	event.Commit();
}

void NoteAlloc(const void* ptr, uint32_t dw) {
	if (t_scope != nullptr) {
		t_scope->Alloc(ptr, dw);
	} else {
		// Kyty-internal command-buffer writes outside any import call.
		NoteCommandWrite(ptr, dw, 0);
	}
}

} // namespace SvTrace::Agc
