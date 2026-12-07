#ifndef KYTY_TRACE_SVTRACE_PROBE_H_
#define KYTY_TRACE_SVTRACE_PROBE_H_

#include <array>
#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace Loader {
struct Program;
}

namespace SvTrace::Probe {

// Loader pairs these with the trace module table; call under the loader's module lifetime lock
// when unloading. Control calls must run outside the trace writer lock.
void RegisterImage(const Loader::Program& program);
void ForgetImage(uint64_t base);
void InstallFromEnv();
bool ReloadFromEnv();
bool SetEnabled(std::string_view name, bool enabled);
bool RemoveAll();

inline constexpr std::array<std::string_view, 34> RegisterNames {
    "rax",  "rcx",   "rdx",   "rbx",   "rsp",   "rbp",   "rsi",  "rdi",  "r8",
    "r9",   "r10",   "r11",   "r12",   "r13",   "r14",   "r15",  "rip",  "eflags",
    "xmm0", "xmm1",  "xmm2",  "xmm3",  "xmm4",  "xmm5",  "xmm6", "xmm7", "xmm8",
    "xmm9", "xmm10", "xmm11", "xmm12", "xmm13", "xmm14", "xmm15"};
constexpr size_t MaxFields = 24;
constexpr size_t MaxString = 256;

struct Registers {
	std::array<uint64_t, 16>                gpr;
	uint64_t                                rip;
	uint64_t                                flags;
	std::array<std::array<uint64_t, 2>, 16> xmm;
};
enum class Op : uint8_t {
	Literal,
	Register,
	Pos,
	Neg,
	Add,
	Sub,
	Mul,
	And,
	Or,
	Xor,
	Lsh,
	Rsh,
	Eq,
	Ne,
	Lt,
	Gt,
	Le,
	Ge,
	U8,
	U16,
	U32,
	U64,
	S32,
	S64,
	String,
	Hex, // hex[<address>,<bytes>]: up to MaxString / 2 raw bytes as a hex string
};
struct Node {
	Op       op;
	uint64_t arg = 0;
};
struct Expression {
	std::vector<Node> code;
	uint64_t          registers = 0;
};
struct Field {
	std::string name;
	Expression  expr;
};
struct Spec {
	std::string        name, module;
	uint64_t           va      = 0;
	uint64_t           limit   = UINT64_MAX;
	uint64_t           every   = 1;
	bool               capture = false;
	bool               chain   = false;
	Expression         condition;
	std::vector<Field> fields;
	uint64_t           registers = (1ull << 4) | (1ull << 16); // rsp, rip
};
struct ParseError {
	size_t      line = 0, column = 0;
	std::string text;
};
enum class ValueKind : uint8_t { Null, Unsigned, Signed, Vector, String };
struct Value {
	ValueKind                   kind = ValueKind::Null;
	uint64_t                    lo = 0, hi = 0;
	std::array<char, MaxString> text {};
	size_t                      size = 0;
};

bool  ParseLine(std::string_view input, size_t line, std::vector<Spec>& specs, ParseError& error);
Value Evaluate(const Expression& expression, const Registers& registers);
bool  ReadMemory(uint64_t address, void* dst, size_t size);
bool  RunEngineTests();

} // namespace SvTrace::Probe
#endif
