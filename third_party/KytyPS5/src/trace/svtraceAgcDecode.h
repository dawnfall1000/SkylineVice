#ifndef KYTY_TRACE_SVTRACEAGCDECODE_H_
#define KYTY_TRACE_SVTRACEAGCDECODE_H_

// Table-driven argument decoding of the AGC, AgcDriver and VideoOut imports (no Kyty
// dependencies; the console structures are mirrored here and checked against Kyty's types in
// svtraceAgc.cpp).

#include "trace/svtrace.h"

#include <cstdint>
#include <string>
#include <string_view>

namespace SvTrace::Agc {

enum class Extra : uint8_t {
	None,
	SubmitDcb,
	SubmitMultiDcbs,
	SubmitCmd,
	SubmitMultiCmd,
	SubmitAcb,
	SubmitMultiAcbs,
	RegisterResource,
	RegisterOwner,
	CreateShader,
	ShRange,
	WriteData,
	PrimState,
	OutPtr0,
	VoRegisterBuffers2,
	VoAttributeArg2,
};

struct Row {
	const char* nid;
	const char* fn;      // sce name
	const char* kyty;    // Kyty function
	const char* kind;    // event kind: agc.call, agc.submit, res.register, shader.create
	uint32_t    channels; // channel mask that enables the event during a capture
	bool        session; // also logged outside captures (session.jsonl) when a channel is selected
	uint32_t    title_sites; // call sites in the retail title (boundary.tsv), 0 if not imported
	const char* params;  // name:kind,... (tools/kyty/svtrace_agc_table.py)
	Extra       extra;
};

const Row* FindRow(std::string_view nid);
size_t     RowCount();
const Row& RowAt(size_t index);

struct CallInfo {
	const uint64_t* args       = nullptr;
	uint32_t        argc       = 0;
	uint64_t        result     = 0;
	bool            has_result = false;
	uint64_t        seq        = 0;
};

// JSON object of the decoded arguments ("{}" for none). Without a row: {"raw":["hex",...]}.
std::string DecodeArgs(const Row* row, const CallInfo& info);
// Structured fields (submit ranges, shader reflection, resource names, VideoOut buffers) added to
// `event`. Submits also call NoteSubmit with info.seq.
void DecodeExtra(const Row* row, const CallInfo& info, Event& event);

// Register name for a Cx ('c'), Sh ('s') or Uc ('u') register offset; nullptr if unnamed.
const char* RegName(char space, uint32_t offset);
// PM4 opcode name (IT_*); nullptr if unknown.
const char* PacketOpName(uint32_t opcode);
// Up to `max` bytes of a NUL-terminated string, read with SafeRead.
std::string ReadCString(uint64_t address, size_t max = 256);

// Console layouts (mirrors; see static_asserts in svtraceAgc.cpp).
struct MRegister {
	uint32_t offset;
	uint32_t value;
};
struct MPacket {
	uint64_t addr;
	uint32_t dw_num;
	uint8_t  flags;
	uint8_t  reserved[3];
};
struct MShaderUserData {
	uint64_t direct_resource_offset;
	uint64_t sharp_resource_offset[4];
	uint16_t eud_size_dw;
	uint16_t srt_size_dw;
	uint16_t direct_resource_count;
	uint16_t sharp_resource_count[4];
};
struct MShaderSpecials {
	MRegister ge_cntl;
	MRegister vgt_shader_stages_en;
	uint32_t  dispatch_modifier;
	uint16_t  user_data_start;
	uint16_t  user_data_end;
	uint32_t  draw_modifier[2];
	MRegister vgt_gs_out_prim_type;
	MRegister ge_user_vgpr_en;
};
struct MShader {
	uint32_t file_header;
	uint32_t version;
	uint64_t user_data;
	uint64_t code;
	uint64_t cx_registers;
	uint64_t sh_registers;
	uint64_t specials;
	uint64_t input_semantics;
	uint64_t output_semantics;
	uint32_t header_size;
	uint32_t shader_size;
	uint32_t embedded_constant_buffer_size_dqw;
	uint32_t target;
	uint32_t num_input_semantics;
	uint16_t scratch_size_dw_per_thread;
	uint16_t num_output_semantics;
	uint16_t special_sizes_bytes;
	uint8_t  type;
	uint8_t  num_cx_registers;
	uint8_t  num_sh_registers;
};
struct MVideoOutBuffers {
	uint64_t data;
	uint64_t metadata;
	uint64_t reserved[2];
};
struct MVideoOutBufferAttribute2 {
	uint32_t reserved0;
	uint32_t tiling_mode;
	uint32_t aspect_ratio;
	uint32_t width;
	uint32_t height;
	uint32_t pitch_in_pixel;
	uint64_t option;
	uint64_t pixel_format;
	uint64_t dcc_cb_register_clear_color;
	uint32_t dcc_control;
	uint32_t pad0;
	uint64_t reserved1[3];
};

} // namespace SvTrace::Agc

#endif
