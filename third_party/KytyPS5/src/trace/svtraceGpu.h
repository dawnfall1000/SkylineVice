#ifndef KYTY_TRACE_SVTRACE_GPU_H_
#define KYTY_TRACE_SVTRACE_GPU_H_

#include "trace/svtrace.h"

#include <span>

namespace Libs::Graphics {
class CommandBuffer;
class BufferCache;
struct DrawTargets;
struct DynamicState;
struct PipelineStaticParameters;
struct PreparedBindings;
struct ShaderModule;
struct ShaderComputeInputInfo;
struct ShaderVertexInputInfo;
} // namespace Libs::Graphics

namespace SvTrace::Gpu {

inline constexpr auto DrawChannels = static_cast<Channel>(static_cast<uint32_t>(Channel::Gpu) |
    static_cast<uint32_t>(Channel::Shader) | static_cast<uint32_t>(Channel::Image));
inline constexpr auto PacketChannels = static_cast<Channel>(static_cast<uint32_t>(Channel::Gpu) |
    static_cast<uint32_t>(Channel::Image));

struct Origin {
	uint64_t packet = 0;
	uint64_t call = 0;
	uint64_t submit = 0;
};

struct PacketInfo {
	Origin origin;
	const uint32_t* addr = nullptr;
	uint32_t hdr = 0;
	uint32_t dw = 0;
	bool async_compute = false;
};

class PacketScope {
public:
	PacketScope(const uint32_t* addr, uint32_t dw, uint32_t offset, Origin parent,
	            uint32_t nesting, bool async_compute, const char* status, bool emit = true);
	~PacketScope();
	PacketScope(const PacketScope&) = delete;
	PacketScope& operator=(const PacketScope&) = delete;
	[[nodiscard]] Origin GetOrigin() const { return m_info.origin; }
	void ReuseSequence(uint64_t seq) { m_info.origin.packet = seq; }
private:
	PacketInfo m_info;
	const PacketInfo* m_previous = nullptr;
};

void SkippedPackets(std::span<const uint32_t> words, uint32_t offset, Origin parent,
                    uint32_t nesting, bool async_compute, const char* status);
[[nodiscard]] const char* PacketName(uint32_t header, std::span<const uint32_t> payload);

struct ShaderSource {
	std::span<const uint32_t> code;
	std::span<const uint32_t> back;
};

struct DrawInfo {
	uint32_t count;
	uint32_t instances;
	uint32_t prim;
	uint64_t index_addr;
	uint32_t index_bytes;
	int32_t vertex_offset;
	uint32_t first_instance;
	uint64_t indirect_addr;
	uint32_t indirect_count;
	uint32_t indirect_stride;
};

uint64_t Draw(const DrawInfo& draw, Libs::Graphics::CommandBuffer& buffer,
              const Libs::Graphics::DrawTargets& targets,
              const Libs::Graphics::DynamicState& dynamic,
              const Libs::Graphics::PipelineStaticParameters& pipeline,
              const Libs::Graphics::ShaderVertexInputInfo& vertex,
              std::span<const ShaderSource> shaders,
              std::span<Libs::Graphics::PreparedBindings* const> stages);
void FixedDraw(const char* execution, uint32_t count, uint32_t instances,
               Libs::Graphics::CommandBuffer& buffer, const Libs::Graphics::DrawTargets* targets);
void Dispatch(const char* execution, const Libs::Graphics::ShaderComputeInputInfo& info,
              ShaderSource shader, const Libs::Graphics::PreparedBindings* bindings,
              Libs::Graphics::BufferCache& cache);
void CaptureImage(uint64_t draw, Libs::Graphics::CommandBuffer& buffer,
                  const Libs::Graphics::DrawTargets& targets);
// Set on the GPU thread while a flip goes through its synchronous source resolution.
// A blank flip does not resolve a texture and has no source address or pixel format.
class FlipScope {
public:
	FlipScope(int handle, int index);
	~FlipScope();
	FlipScope(const FlipScope&) = delete;
	FlipScope& operator=(const FlipScope&) = delete;
	void Commit() const;
	void Source(uint64_t addr, uint32_t width, uint32_t height, uint32_t format, uint32_t vk_format);
private:
	FlipScope* m_previous = nullptr;
	int m_handle;
	int m_index;
	uint64_t m_addr = 0;
	uint32_t m_w = 0;
	uint32_t m_h = 0;
	uint32_t m_fmt = 0;
	uint32_t m_vk_fmt = 0;
};
void FlipSource(uint64_t addr, uint32_t width, uint32_t height, uint32_t format, uint32_t vk_format);

// Keep the SPIR-V for pre-capture/cache-hit programs only when the process configured shader tracing.
[[nodiscard]] bool PreserveSpirv();

} // namespace SvTrace::Gpu

#endif
