// Title-free svtrace probe regressions. Run the svtrace_probe_tests target from the Kyty build.
#include "trace/svtraceProbe.h"

#include <bit>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <string>
#include <string_view>
#include <vector>

namespace P = SvTrace::Probe;

#define CHECK(expr)                                                                                \
	do {                                                                                           \
		if (!(expr)) {                                                                             \
			std::fprintf(stderr, "line %d: %s\n", __LINE__, #expr);                                \
			std::exit(1);                                                                          \
		}                                                                                          \
	} while (false)

int main() {
	const auto log_dir = std::filesystem::current_path() / "svtrace-probe-test-output";
	std::filesystem::create_directories(log_dir);
	const auto log = log_dir / "probes.jsonl";
	std::filesystem::remove(log);
	CHECK(_putenv_s("KYTY_SVTRACE", log_dir.string().c_str()) == 0);
	CHECK(_putenv_s("KYTY_SVTRACE_CHANNELS", "probe") == 0);
	std::vector<P::Spec> specs;
	P::ParseError        error;
	CHECK(P::ParseLine("# comment", 1, specs, error));
	CHECK(P::ParseLine("ring main:00513D78 limit=8 every=2 when=capture chain if=(rax <= 3) "
	                   "flags=u32[rbx + 0x5c] n=(rax + 2 * 4) << 1 signed=s32[rbx+0x60] "
	                   "str=str[rbx, 7] vec=xmm15 bad=u64[0]",
	                   2, specs, error));
	CHECK(specs.size() == 1 && specs[0].va == 0x513d78 && specs[0].limit == 8 &&
	      specs[0].every == 2 && specs[0].capture && specs[0].chain);
	CHECK(!P::ParseLine("bad main:10 a=(rax*]", 3, specs, error));
	CHECK(error.line == 3 && error.column == 20 && specs.size() == 1);
	CHECK(!P::ParseLine("ring main:20", 4, specs, error));

	alignas(8) unsigned char memory[128] = {'H', 'A', 'L', 0};
	memory[0x5c]                         = 0x2f;
	memory[0x5d]                         = 4;
	memory[0x60]                         = 0xfe;
	memory[0x61] = memory[0x62] = memory[0x63] = 0xff;
	P::Registers regs {};
	regs.gpr[0]  = 3;
	regs.gpr[3]  = reinterpret_cast<uint64_t>(memory);
	regs.xmm[15] = {0x1234, 0x5678};
	CHECK(P::Evaluate(specs[0].condition, regs).lo == 1);
	const auto& values = specs[0].fields;
	CHECK(P::Evaluate(values[0].expr, regs).lo == 0x42f);
	CHECK(P::Evaluate(values[1].expr, regs).lo == 22);
	CHECK(std::bit_cast<int64_t>(P::Evaluate(values[2].expr, regs).lo) == -2);
	const auto str = P::Evaluate(values[3].expr, regs);
	CHECK(str.kind == P::ValueKind::String && std::string_view(str.text.data(), str.size) == "HAL");
	const auto xmm = P::Evaluate(values[4].expr, regs);
	CHECK(xmm.kind == P::ValueKind::Vector && xmm.lo == 0x1234 && xmm.hi == 0x5678);
	CHECK(P::Evaluate(values[5].expr, regs).kind == P::ValueKind::Null);
	CHECK(P::RunEngineTests());
	std::ifstream input(log);
	CHECK(input.is_open());
	std::string line;
	size_t      count   = 0;
	bool        state   = false;
	size_t      control = 0;
	while (std::getline(input, line)) {
		if (line.find("\"k\":\"probe\"") == std::string::npos) continue;
		++count;
		CHECK(line.find("\"rip\":\"0x") != std::string::npos &&
		      line.find("\"rsp\":\"0x") != std::string::npos &&
		      line.find("\"rbp\"") == std::string::npos);
		if (line.find("\"name\":\"control\"") != std::string::npos) {
			++control;
			CHECK(line.find(control == 1 ? "\"sample\":20" : "\"sample\":50") !=
			          std::string::npos &&
			      line.find(control == 1 ? "\"hit\":2" : "\"hit\":1") != std::string::npos);
			continue;
		}
		if (line.find("\"name\":\"kyty-allocated\"") != std::string::npos) continue;
		if (line.find("\"name\":\"state\"") != std::string::npos) {
			state = true;
			CHECK(line.find("\"state\":1071") != std::string::npos);
		} else {
			CHECK(line.find("\"r10\":\"0x0000000013579bdf\"") != std::string::npos &&
			      line.find("\"observed\":324508639") != std::string::npos &&
			      line.find("\"memory\":66") != std::string::npos);
		}
	}
	CHECK(state && control == 2 &&
	      (count == 20 || count == 22)); // non-AVX hosts omit the two VEX records
	std::puts("svtrace probe tests passed");
}
