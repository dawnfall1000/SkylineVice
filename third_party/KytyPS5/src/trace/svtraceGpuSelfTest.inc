// Included by the title-free fixture only; exercises the production serialization and PNG code.
#define STBI_ONLY_PNG
#define STB_IMAGE_IMPLEMENTATION
#define STBI_NO_STDIO
#include "stb_image.h"

namespace SvTrace {
namespace {
std::string fixture_event;
}
Event::Event(Channel c, const char* kind): m_channel(c), m_line(fmt::format(R"({{"k":"{}")", kind)) {}
Event& Event::Raw(const char* key, std::string_view value) {
	m_line += fmt::format(R"(,"{}":{})", key, value);
	return *this;
}
uint64_t Event::Commit() {
	fixture_event = m_line + '}';
	return 1;
}
} // namespace SvTrace

namespace SvTrace::Gpu {
int TestGpuTrace(const char* opcode_file) {
	std::ifstream opcodes(opcode_file);
	std::string line;
	size_t names = 0;
	while (std::getline(opcodes, line)) {
		const size_t start = line.find("constexpr uint32_t ");
		if (start == std::string::npos) continue;
		const auto first = start + std::string_view("constexpr uint32_t ").size();
		const auto last = line.find_first_of(" \t=", first);
		const auto name = line.substr(first, last - first);
		const bool is_custom = name.starts_with("R_") && name != "R_NUM";
		if (!name.starts_with("IT_") && !is_custom) continue;
		const auto value = std::stoul(line.substr(line.find('=', last) + 1), nullptr, 0);
		if (is_custom && value == Pm4::R_ZERO) {
			if (std::string_view(CustomName(value)) != name) return 1;
		} else {
			const auto header = is_custom ? KYTY_PM4(2, Pm4::IT_NOP, value) : KYTY_PM4(2, value, 0);
			if (std::string_view(PacketName(header, {})) != name) return 1;
		}
		++names;
	}
	const std::array<uint32_t, 2> marker {Pm4::SQ_THREAD_TRACE_USERDATA_2, 0xc6000006};
	if (names < 50 || std::string_view(PacketName(KYTY_PM4(3, Pm4::IT_SET_UCONFIG_REG, 1), marker)) !=
	    "AGC_DRAW_INDEX_MULTI_INST_BEGIN" || std::string_view(PacketName(0x80000000u, {})) != "TYPE2_NOP") return 1;

	HW::Context regs;
	HW::ColorInfo guest {};
	guest.format = Prospero::ChannelLayout::k8_8_8_8;
	regs.SetColorInfo(0, guest);
	regs.SetRenderTargetMask(15);
	DrawTargets targets {};
	targets.color_count = 1;
	auto& target = targets.colors[0];
	target.desc.info.data.address = 0x1055c20000;
	target.desc.info.extent = vk::Extent3D(3840, 2160, 1);
	target.desc.view_info.format = vk::Format::eR8G8B8A8Unorm;
	DynamicState dynamic {};
	dynamic.num_viewports = dynamic.num_scissors = 1;
	dynamic.viewports[0] = vk::Viewport(0, 2160, 3840, -2160, 0, 1);
	dynamic.scissors[0] = vk::Rect2D({0, 0}, {3840, 2160});
	dynamic.line_width = 1;
	PipelineStaticParameters pipeline {};
	pipeline.topology = vk::PrimitiveTopology::eTriangleList;
	pipeline.color_mask[0] = 15;
	Event event(Channel::Gpu, "gpu.draw");
	SnapshotTargets(event, regs, targets, dynamic, pipeline);
	if (event.Commit() != 1) return 1;
	std::puts(fixture_event.c_str());

	const std::array<uint8_t, 8> bgra {70, 32, 90, 255, 40, 50, 60, 53};
	const std::array<uint8_t, 8> expected_rgba {90, 32, 70, 255, 60, 50, 40, 53};
	std::array<uint8_t, 8> rgba;
	ConvertPixels(*ImageFormat(vk::Format::eB8G8R8A8Unorm), bgra, rgba);
	const std::array<uint8_t, 4> depth16 {0, 0, 255, 255};
	const std::array<uint8_t, 2> expected_depth {0, 255};
	std::array<uint8_t, 2> depth;
	ConvertPixels(*ImageFormat(vk::Format::eD16Unorm), depth16, depth);
	auto roundtrip = [](std::span<const uint8_t> pixels, std::span<const uint8_t> expected, int channels) {
		const auto png = EncodePng(2, 1, channels, pixels);
		int w = 0, h = 0, components = 0;
		auto* decoded = stbi_load_from_memory(reinterpret_cast<const stbi_uc*>(png.data()),
		    static_cast<int>(png.size()), &w, &h, &components, 0);
		const bool matches = decoded && w == 2 && h == 1 && components == channels &&
		    std::ranges::equal(std::span(decoded, expected.size()), expected);
		stbi_image_free(decoded);
		return matches;
	};
	if (!roundtrip(rgba, expected_rgba, 4) || !roundtrip(depth, expected_depth, 1)) return 1;
	std::printf("%zu PM4 names; RGBA and depth PNG round trips passed\n", names);
	return 0;
}
} // namespace SvTrace::Gpu

int main(int argc, char** argv) {
	return argc == 2 ? SvTrace::Gpu::TestGpuTrace(argv[1]) : 2;
}
