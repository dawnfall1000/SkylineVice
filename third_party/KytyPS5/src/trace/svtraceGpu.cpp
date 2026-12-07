#include "trace/svtraceGpu.h"

#include "graphics/guest_gpu/hardwareContext.h"
#include "graphics/guest_gpu/pm4.h"
#include "graphics/host_gpu/renderer/dynamicState.h"
#include "graphics/host_gpu/renderer/pipeline/descriptors.h"
#include "graphics/host_gpu/renderer/pipeline/pipelineCache.h"
#include "graphics/host_gpu/renderer/render.h"
#include "graphics/host_gpu/renderer/renderContext.h"
#include "graphics/shader/recompiler/ir/passes/ResourceMaterialization.h"
#include "kernel/memory.h"

#include <fmt/format.h>
#include <xxhash.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <mutex>
#include <optional>
#include <vector>

#ifdef _WIN32
#include <Windows.h>
#endif

#define STB_IMAGE_WRITE_IMPLEMENTATION
#define STB_IMAGE_WRITE_STATIC
#define STBIWDEF static inline
#define STBI_WRITE_NO_STDIO
#include "stb_image_write.h"

namespace SvTrace::Gpu {
namespace {
using namespace Libs::Graphics;
namespace IR = ShaderRecompiler::IR;

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
thread_local const PacketInfo* current_packet = nullptr;

#endif

// Keep case values tied to pm4.h, not a second numeric opcode enumeration.
#define NAME(op) case Pm4::op: return #op
const char* OpcodeName(uint32_t op) {
	switch (op) {
		NAME(IT_NOP);
		NAME(IT_SET_BASE);
		NAME(IT_CLEAR_STATE);
		NAME(IT_INDEX_BUFFER_SIZE);
		NAME(IT_DISPATCH_DIRECT);
		NAME(IT_DISPATCH_INDIRECT);
		NAME(IT_ATOMIC_MEM);
		NAME(IT_SET_PREDICATION);
		NAME(IT_COND_EXEC);
		NAME(IT_DRAW_INDIRECT);
		NAME(IT_DRAW_INDEX_INDIRECT);
		NAME(IT_INDEX_BASE);
		NAME(IT_DRAW_INDEX_2);
		NAME(IT_CONTEXT_CONTROL);
		NAME(IT_INDEX_TYPE);
		NAME(IT_DRAW_INDIRECT_MULTI);
		NAME(IT_DRAW_INDEX_AUTO);
		NAME(IT_NUM_INSTANCES);
		NAME(IT_DRAW_INDEX_OFFSET_2);
		NAME(IT_WRITE_DATA);
		NAME(IT_MEM_SEMAPHORE);
		NAME(IT_DRAW_INDEX_INDIRECT_MULTI);
		NAME(IT_DRAW_INDEX_MULTI_INST);
		NAME(IT_WAIT_REG_MEM);
		NAME(IT_INDIRECT_BUFFER);
		NAME(IT_COPY_DATA);
		NAME(IT_CP_DMA);
		NAME(IT_PFP_SYNC_ME);
		NAME(IT_SURFACE_SYNC);
		NAME(IT_EVENT_WRITE);
		NAME(IT_RELEASE_MEM);
		NAME(IT_DMA_DATA);
		NAME(IT_ACQUIRE_MEM);
		NAME(IT_REWIND);
		NAME(IT_PRIME_UTCL2);
		NAME(IT_SET_SH_REG_INDIRECT);
		NAME(IT_SET_UCONFIG_REG_INDIRECT);
		NAME(IT_SET_CONFIG_REG);
		NAME(IT_SET_CONTEXT_REG);
		NAME(IT_SET_SH_REG);
		NAME(IT_SET_QUEUE_REG);
		NAME(IT_SET_UCONFIG_REG);
		NAME(IT_SET_UCONFIG_REG_INDEX);
		NAME(IT_DISPATCH_DRAW);
		NAME(IT_GET_LOD_STATS);
		NAME(IT_WAIT_REG_MEM_64);
		NAME(IT_SET_CONTEXT_REG_INDIRECT);
		default: return "UNKNOWN";
	}
}

const char* CustomName(uint32_t op) {
	switch (op) {
		NAME(R_ZERO);
		NAME(R_PUSH_MARKER);
		NAME(R_POP_MARKER);
		NAME(R_CONTEXT_STATE);
		NAME(R_PSSR);
		default: return "R_UNKNOWN";
	}
}
#undef NAME

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
uint32_t PacketSize(uint32_t header) {
	return header == 0x80000000u ? 1u : Pm4::PacketSizeDw(header);
}

#endif

const char* TagName(uint32_t tag) {
	switch (tag) {
		case 0xc6000005: return "AGC_DRAW_INDEX_IND_MULTI_BEGIN";
		case 0xc6000006: return "AGC_DRAW_INDEX_MULTI_INST_BEGIN";
		case 0xc6000008: return "AGC_DRAW_INDIRECT_MULTI_BEGIN";
		case 0xc6000000: return "AGC_DRAW_END";
		default: break;
	}
	switch (tag & 0xffff0000u) {
		case 0xc8010000: return "AGC_WAIT_USER_DATA_BEGIN_32";
		case 0xc8020000: return "AGC_WAIT_USER_DATA_BEGIN_64";
		case 0xc8000000: return "AGC_WAIT_USER_DATA_END";
		case 0xc9010000: return "AGC_MEM_SEMAPHORE_SIGNAL_BEGIN";
		case 0xc9020000: return "AGC_MEM_SEMAPHORE_WAIT_BEGIN";
		case 0xc9000000: return "AGC_MEM_SEMAPHORE_END";
		default: break;
	}
	switch (tag & 0xff000000u) {
		case Pm4::USERDATA_TAG_FLIP: return "AGC_FLIP";
		case Pm4::USERDATA_TAG_WAIT_FLIP_DONE: return "AGC_WAIT_FLIP_DONE";
		case Pm4::USERDATA_TAG_WORKLOAD_ACTIVE: return "AGC_WORKLOAD_ACTIVE";
		case Pm4::USERDATA_TAG_WORKLOAD_COMPLETE: return "AGC_WORKLOAD_COMPLETE";
		case Pm4::USERDATA_TAG_RESET_QUEUE: return "AGC_RESET_QUEUE";
		default: return nullptr;
	}
}

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
const char* DrawOp(const char* fallback) {
	if (current_packet == nullptr) return fallback;
	switch ((current_packet->hdr >> 8u) & 0xffu) {
		case Pm4::IT_DRAW_INDEX_2: return "DrawIndex";
		case Pm4::IT_DRAW_INDEX_OFFSET_2: return "DrawIndexOffset";
		case Pm4::IT_DRAW_INDEX_AUTO: return "DrawIndexAuto";
		case Pm4::IT_DRAW_INDIRECT: return "DrawIndirect";
		case Pm4::IT_DRAW_INDEX_INDIRECT: return "DrawIndexIndirect";
		case Pm4::IT_DRAW_INDIRECT_MULTI: return "DrawIndirectMulti";
		case Pm4::IT_DRAW_INDEX_INDIRECT_MULTI: return "DrawIndexIndirectMulti";
		case Pm4::IT_DRAW_INDEX_MULTI_INST: return "DrawIndexMultiInstanced";
		case Pm4::IT_DISPATCH_DIRECT: return "DispatchDirect";
		case Pm4::IT_DISPATCH_INDIRECT: return "DispatchIndirect";
		default: return fallback;
	}
}

void Attribute(Event& event) {
	const auto origin = current_packet ? current_packet->origin : Origin {};
	event.U("call", origin.call).U("submit", origin.submit).U("packet", origin.packet);
}

#endif

template <class Enum> uint32_t Number(Enum value) { return static_cast<uint32_t>(value); }
std::string Real(float value) { return std::isfinite(value) ? fmt::format("{}", value) : "null"; }
std::string Hex(uint64_t value) { return fmt::format("\"{:x}\"", value); }

struct JsonList {
	std::string value = "[";
	void Add(std::string_view item) {
		if (value.size() > 1) value += ',';
		value += item;
	}
	std::string Finish() { return std::move(value) + ']'; }
};

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
constexpr uint64_t MaxHashBytes = 16u * 1024u * 1024u;

// Capture paths are unique per capture. File existence also handles deduplication across stages.
// A failed write is removed, allowing a later draw to retry it.
bool SaveSideFile(std::string_view dir, std::string_view name, std::span<const std::byte> bytes) {
	static std::mutex mutex;
	std::lock_guard lock(mutex);
	const auto capture = CaptureDir();
	if (capture.empty()) return false;
	const auto path = SideFile(dir, name);
	if (path.parent_path().parent_path() != capture) return false;
	std::error_code ec;
	if (std::filesystem::exists(path, ec)) return !ec;
	bool ok;
	{
		std::ofstream file(path, std::ios::binary);
		file.write(reinterpret_cast<const char*>(bytes.data()), static_cast<std::streamsize>(bytes.size()));
		file.close();
		ok = static_cast<bool>(file);
	}
	if (!ok) std::filesystem::remove(path, ec);
	return ok;
}

std::string HashBytes(std::span<const std::byte> bytes, bool dump, bool shader = false,
                      std::span<const uint32_t> spirv = {}) {
	if (bytes.empty()) return "null";
	const auto hash = XXH3_64bits(bytes.data(), bytes.size());
	const auto name = fmt::format("{:016x}", hash);
	if (dump) {
		SaveSideFile(shader ? "shaders" : "buffers", name + ".bin", bytes);
		if (!spirv.empty()) SaveSideFile("shaders", name + ".spv", std::as_bytes(spirv));
	}
	return fmt::format("\"{}\"", name);
}

bool ReadTraceMemory(uint64_t addr, void* bytes, uint64_t size) {
	if (size == 0 || size > MaxHashBytes || addr == 0 || size > UINT64_MAX - addr) return false;
	if (Libs::LibKernel::Memory::TryReadBacking(addr, bytes, size)) return true;
#ifdef _WIN32
	// Executable/private guest mappings do not necessarily have a shared backing alias. The
	// kernel checks readability and handles concurrent unmaps; never dereference such a range.
	SIZE_T transferred = 0;
	return ReadProcessMemory(GetCurrentProcess(), reinterpret_cast<const void*>(addr), bytes,
	                         static_cast<SIZE_T>(size), &transferred) && transferred == size;
#else
	return false;
#endif
}

std::string HashGuest(uint64_t addr, uint64_t size, BufferCache* cache, bool dump,
                      std::span<const uint32_t> spirv = {}, bool shader = false) {
	// Never fault a watch page or force GPU writes back to guest memory from the logger.
	if (addr == 0 || size == 0 || size > MaxHashBytes || size > UINT64_MAX - addr ||
	    (cache && cache->HasGpuDirtyBytes(addr, size))) return "null";
	std::vector<std::byte> bytes(static_cast<size_t>(size));
	if (!ReadTraceMemory(addr, bytes.data(), size)) return "null";
	return HashBytes(bytes, dump, shader, spirv);
}

const char* StageName(ShaderType stage) {
	switch (stage) {
		case ShaderType::Vertex: return "vs";
		case ShaderType::Pixel: return "ps";
		case ShaderType::Compute: return "cs";
		case ShaderType::Mesh: return "gs";
		case ShaderType::Local: return "ls";
		case ShaderType::TessellationControl: return "hs";
		case ShaderType::TessellationEvaluation: return "tes";
		default: return "unknown";
	}
}

struct BindingJson {
	std::string shaders = "{";
	JsonList tex, samplers, buffers, constants;

	void Shader(const char* stage, std::span<const uint32_t> code,
	            std::span<const uint32_t> spirv, bool dump) {
		if (code.empty()) return;
		const auto addr = reinterpret_cast<uint64_t>(code.data());
		const auto hash = HashGuest(addr, code.size_bytes(), nullptr, dump, spirv, true);
		if (shaders.size() > 1) shaders += ',';
		shaders += fmt::format(R"("{}":{{"addr":{},"size":{},"hash":{}}})",
		                       stage, Hex(addr), code.size_bytes(), hash);
	}

	void AddShader(const ShaderStageRuntime& runtime, ShaderSource shader, bool dump) {
		if (!runtime) return;
		const auto stage = runtime.module->info.stage;
		// Merged NGG uses an ES front and GS back compiled into one module. The SPIR-V
		// combines both; publish the same first encountered variant under both identities.
		const auto spirv = std::span(runtime.module->trace_spirv);
		Shader(shader.back.empty() ? StageName(stage) : "vs", shader.code, spirv, dump);
		Shader("gs", shader.back, spirv, dump);
	}

	void AddBindings(const ShaderStageRuntime& runtime, const PreparedBindings* prepared,
	                 BufferCache& cache, bool dump) {
		const auto* stage = StageName(runtime.module->info.stage);
		const auto& program = runtime.module->info.info;
		const auto& resources = *runtime.resources;
		for (size_t i = 0; i < program.images.size(); ++i) {
			const auto& image = program.images[i];
			if (image.heap) {
				tex.Add(fmt::format(R"({{"stage":"{}","slot":{},"heap":true,"addr":null}})", stage, i));
				continue;
			}
			if (!prepared || i >= prepared->images.size() || !prepared->images[i].image_id) {
				tex.Add(fmt::format(R"({{"stage":"{}","slot":{},"addr":null}})", stage, i));
				continue;
			}
			const auto& binding = prepared->images[i];
			const auto& desc = binding.desc;
			const auto& info = desc.info;
			tex.Add(fmt::format(R"({{"stage":"{}","slot":{},"binding":{},"addr":{},"w":{},"h":{},"depth":{},"fmt":{},"vk_fmt":{},"mips":{},"view_mip":{},"view_mips":{},"slice":{},"layers":{},"tile":{},"storage":{}}})",
			    stage, i, image.descriptor_index, Hex(info.data.address), info.extent.width,
			    info.extent.height, info.extent.depth, Number(info.guest_format), Number(desc.view_info.format),
			    info.resources.levels, desc.view_info.base_level, desc.view_info.level_count,
			    desc.view_info.base_layer, desc.view_info.layer_count, Number(info.tile_mode),
			    desc.type == TextureCache::BindingType::Storage));
		}
		for (size_t i = 0; i < program.samplers.size(); ++i) {
			const auto& sampler = program.samplers[i];
			if (!prepared || i >= prepared->samplers.size() || sampler.snapshot_index >= resources.samplers.size()) continue;
			auto desc = DecodeNativeDescriptor<ShaderSamplerResource>(resources.samplers[sampler.snapshot_index]);
			// Match NativeSampler's effective overrides instead of logging the raw S#.
			if (!sampler.depth_compare) desc.fields[0] &= ~(0x7u << 12u);
			if (sampler.force_point_filtering) desc.SetPointFiltering();
			samplers.Add(fmt::format(R"({{"stage":"{}","slot":{},"clamp":[{},{},{}],"filter":[{},{},{},{}],"lod":[{},{},{}],"aniso":{},"compare":{},"compare_enabled":{},"border_type":{},"border_ptr":{},"unnormalized":{}}})",
			    stage, i, desc.ClampX(), desc.ClampY(), desc.ClampZ(), desc.XyMinFilter(),
			    desc.XyMagFilter(), desc.ZFilter(), desc.MipFilter(), desc.MinLod(), desc.MaxLod(),
			    desc.LodBias(), desc.MaxAnisoRatio(), desc.DepthCompareFunc(), sampler.depth_compare,
			    desc.BorderColorType(), desc.BorderColorPtr(), desc.ForceUnormCoords()));
		}
		for (size_t i = 0; i < program.buffers.size(); ++i) {
			const auto& resource = program.buffers[i];
			const auto slot = resource.descriptor_index;
			if (slot == UINT32_MAX) continue;
			uint64_t addr = 0, size = 0;
			if (prepared && slot < prepared->buffer_sources.size()) {
				const auto& source = prepared->buffer_sources[slot];
				addr = source.address;
				size = source.size;
			} else if (i < resources.buffers.size() && resources.buffers[i].dword_count >= 4) {
				// Compute fast paths do not bind Vulkan descriptors.
				const auto descriptor = DecodeNativeDescriptor<ShaderBufferResource>(resources.buffers[i]);
				addr = descriptor.Base48();
				size = BufferBindingSize(resource, descriptor);
			}
			const bool constant = resource.scalar && !resource.written;
			(constant ? constants : buffers).Add(fmt::format(
			    R"({{"stage":"{}","slot":{},"addr":{},"size":{},"hash":{},"write":{}}})",
			    stage, slot, Hex(addr), size, HashGuest(addr, size, &cache, dump && constant), resource.written));
		}
		for (const auto& [addr, size]: resources.specialization_reads) {
			constants.Add(fmt::format(R"({{"stage":"{}","kind":"specialization","addr":{},"size":{},"hash":{}}})",
			    stage, Hex(addr), size, HashGuest(addr, size, &cache, dump)));
		}
		const auto inline_block = [&](const char* kind, std::span<const uint32_t> values) {
			if (values.empty()) return;
			constants.Add(fmt::format(R"({{"stage":"{}","kind":"{}","addr":null,"size":{},"hash":{}}})",
			    stage, kind, values.size_bytes(), HashBytes(std::as_bytes(values), dump)));
		};
		inline_block("flattened_srt", resources.flattened_srt);
		inline_block("shader_data", prepared ? std::span<const uint32_t>(prepared->shader_data)
		                                     : std::span<const uint32_t>(resources.user_data));
	}

	void Fields(Event& event) {
		event.Raw("shaders", shaders + '}').Raw("tex", tex.Finish()).Raw("samplers", samplers.Finish())
		    .Raw("buf", buffers.Finish()).Raw("const", constants.Finish());
	}
};

#endif

std::string Stencil(const StencilOps& ops, uint32_t ref, uint32_t write, uint32_t compare) {
	return fmt::format(R"({{"fail":{},"pass":{},"depth_fail":{},"compare":{},"ref":{},"write_mask":{},"compare_mask":{}}})",
	    Number(ops.fail_op), Number(ops.pass_op), Number(ops.depth_fail_op), Number(ops.compare_op), ref, write, compare);
}

void SnapshotTargets(Event& event, const HW::Context& registers, const DrawTargets& targets,
                     const DynamicState& d, const PipelineStaticParameters& p) {
	JsonList colors, blend, viewport, scissor;
	for (uint32_t i = 0; i < targets.color_count; ++i) {
		const auto& target = targets.colors[i];
		const auto slot = target.target_slot;
		const auto& guest = registers.GetRenderTarget(slot);
		const auto& info = target.desc.info;
		const auto extent = target.Extent();
		colors.Add(fmt::format(R"({{"slot":{},"addr":{},"w":{},"h":{},"fmt":{},"vk_fmt":{},"mip":{},"slice":{},"layers":{},"mask":{},"vk_mask":{},"tile":{},"samples":{}}})",
		    slot, Hex(info.data.address), extent.width, extent.height, Number(guest.info.format),
		    Number(target.desc.view_info.format), target.guest_mip_level, target.guest_array_layer,
		    target.desc.view_info.layer_count, (registers.GetRenderTargetMask() >> (slot * 4)) & 15u,
		    p.color_mask[slot], Number(info.tile_mode), info.samples));
		blend.Add(fmt::format(R"({{"slot":{},"enable":{},"src":{},"dst":{},"op":{},"separate_alpha":{},"alpha_src":{},"alpha_dst":{},"alpha_op":{}}})",
		    slot, p.blend_enable[slot], p.color_srcblend[slot], p.color_destblend[slot],
		    p.color_comb_fcn[slot], p.separate_alpha_blend[slot], p.alpha_srcblend[slot],
		    p.alpha_destblend[slot], p.alpha_comb_fcn[slot]));
	}
	event.Raw("rt", colors.Finish()).Raw("blend", blend.Finish());
	const auto& depth = targets.depth;
	if (depth.image_id) {
		const auto& info = depth.desc.info;
		const auto& view = depth.desc.view_info;
		event.Raw("depth", fmt::format(R"({{"addr":{},"stencil_addr":{},"w":{},"h":{},"fmt":{},"vk_fmt":{},"mip":{},"slice":{},"layers":{},"tile":{},"samples":{},"clear_aspects":{},"clear_depth":{},"clear_stencil":{}}})",
		    Hex(info.data.address), Hex(info.stencil.address), info.extent.width, info.extent.height,
		    Number(info.guest_format), Number(view.format), view.base_level, view.base_layer, view.layer_count,
		    Number(info.tile_mode), info.samples, Number(depth.load_clear_aspects), Real(depth.depth_clear_value),
		    depth.stencil_clear_value));
	} else {
		event.Raw("depth", "null");
	}
	for (const auto& v: std::span(d.viewports).first(d.num_viewports)) {
		viewport.Add(fmt::format(R"({{"x":{},"y":{},"w":{},"h":{},"min_z":{},"max_z":{}}})",
		    Real(v.x), Real(v.y), Real(v.width), Real(v.height), Real(v.minDepth), Real(v.maxDepth)));
	}
	for (const auto& s: std::span(d.scissors).first(d.num_scissors)) {
		scissor.Add(fmt::format(R"({{"x":{},"y":{},"w":{},"h":{}}})", s.offset.x, s.offset.y,
		    s.extent.width, s.extent.height));
	}
	event.Raw("viewport", viewport.Finish()).Raw("scissor", scissor.Finish());
	event.Raw("raster", fmt::format(R"({{"topology":{},"polygon":{},"cull":{},"front_face":{},"line_width":{},"provoking_last":{},"depth_clip":{},"negative_one_to_one":{},"restart":{},"patch_points":{},"samples":{},"sample_shading":{},"alpha_to_coverage":{},"blend_constants":[{},{},{},{}],"depth_bias":{},"bias":[{},{},{}]}})",
	    Number(p.topology), Number(p.polygon_mode), Number(d.cull_mode), Number(d.front_face), Real(d.line_width),
	    p.provoking_vtx_last, p.depth_clip_enable, p.negative_one_to_one, p.primitive_restart_enable,
	    p.patch_control_points, p.samples, p.sample_shading_enable, p.alpha_to_coverage_enable,
	    Real(d.blend_constants[0]), Real(d.blend_constants[1]), Real(d.blend_constants[2]), Real(d.blend_constants[3]),
	    d.depth_bias_enabled, Real(d.depth_bias_constant), Real(d.depth_bias_clamp), Real(d.depth_bias_slope)));
	event.Raw("ds", fmt::format(R"({{"depth_test":{},"depth_write":{},"compare":{},"bounds_test":{},"bounds":[{},{}],"stencil_test":{},"front":{},"back":{}}})",
	    d.depth_test_enabled, d.depth_write_enabled, Number(d.depth_compare_op), d.depth_bounds_test_enabled,
	    Real(d.depth_bounds_min), Real(d.depth_bounds_max), d.stencil_test_enabled,
	    Stencil(d.stencil_front_ops, d.stencil_front_reference, d.stencil_front_write_mask, d.stencil_front_compare_mask),
	    Stencil(d.stencil_back_ops, d.stencil_back_reference, d.stencil_back_write_mask, d.stencil_back_compare_mask)));
}

} // namespace

const char* PacketName(uint32_t header, std::span<const uint32_t> payload) {
	if (header == 0x80000000u) return "TYPE2_NOP";
	if (Pm4::PacketSizeDw(header) == 1) return "IT_NOP_PAD";
	const auto op = (header >> 8u) & 0xffu;
	if (op == Pm4::IT_NOP && KYTY_PM4_R(header) != Pm4::R_ZERO) return CustomName(KYTY_PM4_R(header));
	if (op == Pm4::IT_SET_UCONFIG_REG && payload.size() >= 2 &&
	    payload[0] == Pm4::SQ_THREAD_TRACE_USERDATA_2) {
		if (const auto* name = TagName(payload[1])) return name;
	}
	return OpcodeName(op);
}

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
PacketScope::PacketScope(const uint32_t* addr, uint32_t dw, uint32_t offset, Origin parent,
                         uint32_t nesting, bool async_compute, const char* status, bool emit)
    : m_info {.addr = addr, .hdr = *addr, .dw = dw, .async_compute = async_compute},
      m_previous(current_packet) {
	auto& origin = m_info.origin;
	origin.call = CallForPacket(addr);
	origin.submit = SubmitForPacket(addr);
	if (!origin.call) origin.call = parent.call;
	if (!origin.submit) origin.submit = parent.submit;
	if (emit && On(Channel::Gpu)) {
		Event event(Channel::Gpu, "gpu.packet");
		event.X("addr", reinterpret_cast<uint64_t>(addr)).X("hdr", m_info.hdr)
		    .S("op", PacketName(m_info.hdr, {addr + 1, dw - 1})).U("dw", dw).U("offset_dw", offset)
		    .U("parent", parent.packet).U("nest", nesting).U("call", origin.call).U("submit", origin.submit)
		    .Raw("async", async_compute ? "true" : "false").S("status", status);
		if (status == std::string_view("executed") && ((m_info.hdr >> 8u) & 0xffu) == Pm4::IT_INDIRECT_BUFFER &&
		    dw >= 4) {
			if (KYTY_PM4_LEN(m_info.hdr) == 4) {
				event.S("flow", (addr[3] & (1u << 20u)) ? "chain" : "call")
				    .X("target", (addr[1] & ~3u) | (static_cast<uint64_t>(addr[2]) << 32u));
			} else if (dw == 14) {
				event.S("flow", "branch"); // The executed child names which branch was taken.
			}
		}
		origin.packet = event.Commit();
	}
	current_packet = &m_info;
}

PacketScope::~PacketScope() { current_packet = m_previous; }

void SkippedPackets(std::span<const uint32_t> words, uint32_t offset, Origin parent,
                    uint32_t nesting, bool async_compute, const char* status) {
	while (!words.empty()) {
		const auto size = std::min<uint32_t>(PacketSize(words.front()), static_cast<uint32_t>(words.size()));
		PacketScope packet(words.data(), size, offset, parent, nesting, async_compute, status);
		words = words.subspan(size);
		offset += size;
	}
}

bool PreserveSpirv() {
	// Read once: a session may arm its first capture long after a shader was compiled.
	static const bool preserve = [] {
		const auto* destination = std::getenv("KYTY_SVTRACE");
		const auto* channels = std::getenv("KYTY_SVTRACE_CHANNELS");
		if (!destination || !*destination || !channels) return false;
		std::string_view rest(channels);
		while (!rest.empty()) {
			const auto pos = rest.find(',');
			const auto name = rest.substr(0, pos);
			if (name == "shader") return true;
			if (pos == std::string_view::npos) break;
			rest.remove_prefix(pos + 1);
		}
		return false;
	}();
	return preserve;
}

uint64_t Draw(const DrawInfo& draw, CommandBuffer& buffer, const DrawTargets& targets,
              const DynamicState& dynamic, const PipelineStaticParameters& pipeline,
              const ShaderVertexInputInfo& vertex, std::span<const ShaderSource> shaders,
              std::span<PreparedBindings* const> stages) {
	const bool dump = On(Channel::Shader);
	BindingJson bindings;
	for (size_t i = 0; i < stages.size(); ++i) bindings.AddShader(*stages[i]->runtime, shaders[i], dump);
	const bool gpu = On(Channel::Gpu);
	if (!gpu && !On(Channel::Image)) return 0;
	Event event(gpu ? Channel::Gpu : Channel::Image, "gpu.draw");
	event.S("op", DrawOp(draw.index_bytes ? "DrawIndex" : "DrawIndexAuto")).S("execution", "draw").U("prim", draw.prim);
	Attribute(event);
	if (draw.indirect_addr) {
		event.Raw("count", "null").Raw("instances", "null");
		event.Raw("indirect", fmt::format(R"({{"addr":{},"draws":{},"stride":{},"index_limit":{}}})",
		    Hex(draw.indirect_addr), draw.indirect_count, draw.indirect_stride, draw.count));
		JsonList records;
		constexpr uint32_t MaxTraceIndirectRecords = 1024;
		const uint32_t words = draw.index_bytes ? 5 : 4;
		const auto record_bytes = words * sizeof(uint32_t);
		auto& cache = buffer.GetContext().GetBufferCache();
		for (uint32_t i = 0; i < std::min(draw.indirect_count, MaxTraceIndirectRecords); ++i) {
			const auto offset = static_cast<uint64_t>(i) * draw.indirect_stride;
			if (offset > UINT64_MAX - draw.indirect_addr ||
			    record_bytes > UINT64_MAX - draw.indirect_addr - offset) break;
			const auto address = draw.indirect_addr + offset;
			std::array<uint32_t, 5> args {};
			if (cache.HasGpuDirtyBytes(address, record_bytes) || !ReadTraceMemory(address, args.data(), record_bytes)) {
				records.Add("null");
			} else if (draw.index_bytes) {
				records.Add(fmt::format(R"({{"count":{},"instances":{},"first_index":{},"vertex_offset":{},"first_instance":{}}})",
				    args[0], args[1], args[2], static_cast<int32_t>(args[3]), args[4]));
			} else {
				records.Add(fmt::format(R"({{"count":{},"instances":{},"first_vertex":{},"first_instance":{}}})",
				    args[0], args[1], args[2], args[3]));
			}
		}
		event.Raw("indirect_records", records.Finish());
	} else {
		event.U("count", draw.count).U("instances", draw.instances);
	}
	event.I("vertex_offset", draw.vertex_offset).U("first_instance", draw.first_instance);
	event.Raw("index", draw.index_bytes ? fmt::format(R"({{"addr":{},"type":"u{}"}})",
	    Hex(draw.index_addr), draw.index_bytes * 8u) : "null");
	SnapshotTargets(event, buffer.GetRegisters(), targets, dynamic, pipeline);
	for (const auto* stage: stages) bindings.AddBindings(*stage->runtime, stage, buffer.GetContext().GetBufferCache(), dump);
	bindings.Fields(event);
	JsonList vtx;
	for (int i = 0; i < vertex.resources_num; ++i) {
		const auto& src = vertex.resources[i];
		const auto& dst = vertex.resources_dst[i];
		vtx.Add(fmt::format(R"({{"slot":{},"semantic":{},"binding":{},"addr":{},"stride":{},"format":{},"fetch_index":{},"vgpr":{}}})",
		    i, dst.attr_id, dst.buffer_index, Hex(src.Base48()), src.Stride(), src.RawFormat(), dst.fetch_index,
		    dst.register_start));
	}
	return event.Raw("vtx", vtx.Finish()).Commit();
}

void FixedDraw(const char* execution, uint32_t count, uint32_t instances,
               CommandBuffer& buffer, const DrawTargets* targets) {
	const bool gpu = On(Channel::Gpu);
	const bool image = On(Channel::Image);
	if (!gpu && !image) return;
	Event event(gpu ? Channel::Gpu : Channel::Image, "gpu.draw");
	Attribute(event);
	event.S("op", DrawOp("DrawIndexAuto")).S("execution", execution).U("count", count)
	    .U("instances", instances).U("prim", static_cast<uint32_t>(buffer.GetUserConfig().GetPrimType()));
	JsonList colors;
	if (targets) {
		for (const auto& color: std::span(targets->colors).first(targets->color_count)) {
			const auto extent = color.Extent();
			const auto& guest = buffer.GetRegisters().GetRenderTarget(color.target_slot);
			colors.Add(fmt::format(R"({{"slot":{},"addr":{},"w":{},"h":{},"fmt":{},"vk_fmt":{},"mip":{},"slice":{},"tile":{}}})",
			    color.target_slot, Hex(color.desc.info.data.address), extent.width, extent.height,
			    Number(guest.info.format), Number(color.desc.view_info.format), color.guest_mip_level,
			    color.guest_array_layer, Number(color.desc.info.tile_mode)));
		}
	}
	event.Raw("rt", colors.Finish()).Raw("index", "null").Raw("depth", "null").Raw("viewport", "[]")
	    .Raw("scissor", "[]").Raw("blend", "[]").Raw("raster", "null").Raw("ds", "null").Raw("vtx", "[]");
	BindingJson bindings;
	bindings.Fields(event);
	const auto seq = event.Commit();
	if (image && targets && seq) CaptureImage(seq, buffer, *targets);
}

void Dispatch(const char* execution, const ShaderComputeInputInfo& info, ShaderSource shader,
              const PreparedBindings* prepared, BufferCache& cache) {
	const bool dump = On(Channel::Shader);
	BindingJson bindings;
	bindings.AddShader(info.stage, shader, dump);
	if (!On(Channel::Gpu)) return;
	Event event(Channel::Gpu, "gpu.dispatch");
	const auto address = info.indirect_args_address;
	event.S("op", DrawOp(address ? "DispatchIndirect" : "DispatchDirect")).S("execution", execution);
	Attribute(event);
	const auto* groups = info.workgroup_counts;
	std::array<uint32_t, 3> indirect {};
	bool known = address == 0;
	if (address && !cache.HasGpuDirtyBytes(address, sizeof(indirect)) &&
	    Libs::LibKernel::Memory::TryReadBacking(address, indirect.data(), sizeof(indirect))) {
		known = true;
		groups = indirect.data();
	}
	if (address) event.X("indirect_addr", address);
	event.Raw("groups", known ? fmt::format("[{},{},{}]", groups[0], groups[1], groups[2]) : "null");
	event.Raw("local", fmt::format("[{},{},{}]", info.threads_num[0], info.threads_num[1], info.threads_num[2]));
	event.Raw("async", info.async_compute ? "true" : "false").U("wave", info.wave_size);
	bindings.AddBindings(info.stage, prepared, cache, dump);
	bindings.Fields(event);
	event.Raw("rt", "[]").Raw("blend", "[]").Raw("viewport", "[]").Raw("scissor", "[]")
	    .Raw("depth", "null").Raw("raster", "null").Raw("ds", "null").Raw("vtx", "[]").Commit();
}

#endif

namespace {
struct PixelFormat {
	uint32_t bytes;
	uint32_t components;
	enum Kind { Rgba, Bgra, Rgb10, Bgr10, HalfRgba, D16, D24, D32 } kind;
};

std::optional<PixelFormat> ImageFormat(vk::Format format) {
	using K = PixelFormat;
	switch (format) {
		case vk::Format::eR8G8B8A8Unorm: case vk::Format::eR8G8B8A8Srgb:
			return K {4, 4, K::Rgba};
		case vk::Format::eB8G8R8A8Unorm: case vk::Format::eB8G8R8A8Srgb:
			return K {4, 4, K::Bgra};
		case vk::Format::eA2B10G10R10UnormPack32: return K {4, 4, K::Rgb10};
		case vk::Format::eA2R10G10B10UnormPack32: return K {4, 4, K::Bgr10};
		case vk::Format::eR16G16B16A16Sfloat: return K {8, 4, K::HalfRgba};
		case vk::Format::eD16Unorm: case vk::Format::eD16UnormS8Uint: return K {2, 1, K::D16};
		case vk::Format::eX8D24UnormPack32: case vk::Format::eD24UnormS8Uint: return K {4, 1, K::D24};
		case vk::Format::eD32Sfloat: case vk::Format::eD32SfloatS8Uint: case vk::Format::eR32Sfloat:
			return K {4, 1, K::D32};
		default: return std::nullopt;
	}
}

uint8_t Unorm8(float value) {
	if (std::isnan(value) || value <= 0.0f) return 0;
	if (value >= 1.0f) return 255;
	return static_cast<uint8_t>(value * 255.0f + 0.5f);
}

float HalfFloat(uint16_t bits) {
	const auto exp = static_cast<int>((bits >> 10u) & 31u);
	const auto mantissa = bits & 0x3ffu;
	if (bits & 0x8000u) return 0.0f; // Clamped output.
	if (exp == 31) return mantissa ? 0.0f : 1.0f;
	return exp ? std::ldexp(float(1024u + mantissa), exp - 25) : std::ldexp(float(mantissa), -24);
}

void ConvertPixels(const PixelFormat& format, std::span<const uint8_t> in, std::span<uint8_t> out) {
	if (format.kind == PixelFormat::Rgba) {
		std::ranges::copy(in, out.begin());
		return;
	}
	for (size_t i = 0; i < in.size(); i += format.bytes, out = out.subspan(format.components)) {
		const auto* p = in.data() + i;
		uint32_t word = 0;
		switch (format.kind) {
			case PixelFormat::Rgba: break;
			case PixelFormat::Bgra:
				out[0] = p[2]; out[1] = p[1]; out[2] = p[0]; out[3] = p[3];
				break;
			case PixelFormat::Bgr10: case PixelFormat::Rgb10:
				std::memcpy(&word, p, sizeof(word));
				for (uint32_t component = 0; component != 3; ++component) {
					const auto index = format.kind == PixelFormat::Rgb10 ? component : 2 - component;
					out[index] = static_cast<uint8_t>((((word >> (component * 10u)) & 1023u) * 255u + 511u) / 1023u);
				}
				out[3] = static_cast<uint8_t>((word >> 30u) * 85u);
				break;
			case PixelFormat::HalfRgba:
				for (uint32_t component = 0; component != 4; ++component) {
					uint16_t half;
					std::memcpy(&half, p + 2 * component, sizeof(half));
					out[component] = Unorm8(HalfFloat(half));
				}
				break;
			case PixelFormat::D16:
				out[0] = static_cast<uint8_t>(((p[0] | p[1] << 8u) * 255u + 32767u) / 65535u);
				break;
			case PixelFormat::D24:
				std::memcpy(&word, p, sizeof(word));
				out[0] = Unorm8(static_cast<float>(word & 0xffffffu) / 16777215.0f);
				break;
			case PixelFormat::D32: {
				float z;
				std::memcpy(&z, p, sizeof(z));
				out[0] = Unorm8(z);
				break;
			}
		}
	}
}

std::vector<std::byte> EncodePng(uint32_t w, uint32_t h, uint32_t components,
                                 std::span<const uint8_t> pixels) {
	std::vector<std::byte> png;
	const auto write = [](void* opaque, void* data, int bytes) {
		auto& target = *static_cast<std::vector<std::byte>*>(opaque);
		const auto* first = static_cast<const std::byte*>(data);
		target.insert(target.end(), first, first + bytes);
	};
	if (!stbi_write_png_to_func(write, &png, static_cast<int>(w), static_cast<int>(h),
	                            static_cast<int>(components), pixels.data(), static_cast<int>(w * components))) {
		png.clear();
	}
	return png;
}
} // namespace

#ifndef KYTY_SVTRACE_GPU_SELF_TEST
void CaptureImage(uint64_t draw, CommandBuffer& buffer, const DrawTargets& targets) {
	auto& context = buffer.GetContext();
	auto& cache = context.GetTextureCache();
	const auto* color = std::find_if(targets.colors, targets.colors + targets.color_count,
	                                 [](const auto& target) { return target.target_slot == 0; });
	const bool depth = targets.color_count == 0 && static_cast<bool>(targets.depth.image_id);
	Event event(Channel::Image, "image");
	event.U("draw", draw).S("target", depth ? "depth" : "rt0");
	if (!depth && color == targets.colors + targets.color_count) {
		event.Raw("path", "null").S("status", "no_target").Commit();
		return;
	}
	const auto& desc = depth ? targets.depth.desc : color->desc;
	auto& image = cache.GetImage(depth ? targets.depth.image_id : color->image_id);
	const auto format = ImageFormat(image.backing.format);
	const auto mip = desc.view_info.base_level;
	const auto slice = desc.view_info.base_layer;
	if (!format || (depth && !(desc.view_info.aspect & vk::ImageAspectFlagBits::eDepth)) ||
	    image.backing.samples != 1 || mip >= image.backing.mip_levels ||
	    (image.backing.image_type != vk::ImageType::e3D && slice >= image.backing.layers) ||
	    !(image.backing.usage & vk::ImageUsageFlagBits::eTransferSrc)) {
		event.Raw("path", "null").S("status", "unsupported_target")
		    .U("vk_fmt", Number(image.backing.format)).U("samples", image.backing.samples).Commit();
		return;
	}
	const auto width = std::max(image.backing.extent.width >> mip, 1u);
	const auto height = std::max(image.backing.extent.height >> mip, 1u);
	const auto bytes = static_cast<uint64_t>(width) * height * format->bytes;
	if (bytes > 128u * 1024u * 1024u || (image.backing.image_type == vk::ImageType::e3D &&
	    slice >= std::max(image.backing.extent.depth >> mip, 1u))) {
		event.Raw("path", "null").S("status", "size_or_slice").Commit();
		return;
	}
	auto& scheduler = context.GetCommandScheduler();
	Buffer staging(buffer.GetGraphics(), scheduler, MemoryUsage::Download, 0,
	               vk::BufferUsageFlagBits::eTransferDst, bytes);
	vk::BufferImageCopy copy {};
	const bool volume = image.backing.image_type == vk::ImageType::e3D;
	copy.imageSubresource = vk::ImageSubresourceLayers(depth ? vk::ImageAspectFlagBits::eDepth :
	    vk::ImageAspectFlagBits::eColor, mip, volume ? 0 : slice, 1);
	copy.imageOffset = vk::Offset3D(0, 0, volume ? static_cast<int32_t>(slice) : 0);
	copy.imageExtent = vk::Extent3D(width, height, 1);
	image.Download(std::span(&copy, 1), staging.Handle(), 0, bytes);
	vk::BufferMemoryBarrier2 host {};
	host.srcStageMask = vk::PipelineStageFlagBits2::eCopy;
	host.srcAccessMask = vk::AccessFlagBits2::eTransferWrite;
	host.dstStageMask = vk::PipelineStageFlagBits2::eHost;
	host.dstAccessMask = vk::AccessFlagBits2::eHostRead;
	host.srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
	host.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
	host.buffer = staging.Handle();
	host.size = bytes;
	vk::DependencyInfo dependency {};
	dependency.bufferMemoryBarrierCount = 1;
	dependency.pBufferMemoryBarriers = &host;
	buffer.Handle().pipelineBarrier2(dependency);
	// Use the scheduler's timeline wait, not Finish(): Finish() drains deferred callbacks,
	// which can wait for presentation and re-enter the renderer while its mutex is held.
	scheduler.Wait(scheduler.CurrentTick());
	staging.Invalidate(0, bytes);
	std::vector<uint8_t> pixels(static_cast<size_t>(width) * height * format->components);
	ConvertPixels(*format, staging.Mapped(), pixels);
	const auto png = EncodePng(width, height, format->components, pixels);
	const auto name = fmt::format("{}.png", draw);
	const bool saved = !png.empty() && SaveSideFile("images", name, png);
	if (saved) event.S("path", "images/" + name);
	else event.Raw("path", "null").S("status", "write_failed");
	event.U("w", width).U("h", height).U("mip", mip).U("slice", slice).Commit();
}

namespace {
thread_local FlipScope* current_flip = nullptr;
}

FlipScope::FlipScope(int handle, int index)
    : m_previous(current_flip), m_handle(handle), m_index(index) {
	current_flip = this;
}

FlipScope::~FlipScope() { current_flip = m_previous; }

void FlipScope::Source(uint64_t addr, uint32_t width, uint32_t height, uint32_t format,
                       uint32_t vk_format) {
	m_addr = addr;
	m_w = width;
	m_h = height;
	m_fmt = format;
	m_vk_fmt = vk_format;
}

void FlipSource(uint64_t addr, uint32_t width, uint32_t height, uint32_t format, uint32_t vk_format) {
	if (current_flip) current_flip->Source(addr, width, height, format, vk_format);
}

void FlipScope::Commit() const {
	Event event(Channel::Gpu, "gpu.flip");
	Attribute(event);
	event.I("handle", m_handle).I("index", m_index);
	if (m_addr) {
		event.X("addr", m_addr).U("w", m_w).U("h", m_h).U("fmt", m_fmt).U("vk_fmt", m_vk_fmt);
	} else {
		event.Raw("addr", "null").Raw("w", "null").Raw("h", "null").Raw("fmt", "null");
	}
	event.Commit();
}

#endif

} // namespace SvTrace::Gpu

#ifdef KYTY_SVTRACE_GPU_SELF_TEST
#include "trace/svtraceGpuSelfTest.inc"
#endif
