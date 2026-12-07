#include "trace/svtraceProbe.h"

#include <algorithm>
#include <bit>
#include <charconv>
#include <utility>

#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#endif

namespace SvTrace::Probe {
namespace {
constexpr size_t MaxNodes = 128;
constexpr size_t MaxDepth = 32;

bool Space(char c) {
	return c == ' ' || c == '\t' || c == '\r';
}
bool Alpha(char c) {
	return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}
bool Digit(char c) {
	return c >= '0' && c <= '9';
}

struct Binary {
	std::string_view text;
	Op               op;
	int              rank;
};
// Long tokens must be tried before their single-character prefix.
constexpr Binary BinaryOps[] = {
    {"<<", Op::Lsh, 6}, {">>", Op::Rsh, 6}, {"<=", Op::Le, 5}, {">=", Op::Ge, 5}, {"==", Op::Eq, 4},
    {"!=", Op::Ne, 4},  {"<", Op::Lt, 5},   {">", Op::Gt, 5},  {"+", Op::Add, 7}, {"-", Op::Sub, 7},
    {"*", Op::Mul, 8},  {"&", Op::And, 3},  {"^", Op::Xor, 2}, {"|", Op::Or, 1}};

class Parser {
public:
	Parser(std::string_view text, size_t line, ParseError& error)
	    : m_text(text.substr(0, text.find('#'))), m_line(line), m_error(error) {}

	bool Fail(std::string_view message) {
		m_error = {m_line, m_pos + 1, std::string(message)};
		return false;
	}
	void SpaceAhead() {
		while (m_pos < m_text.size() && Space(m_text[m_pos])) {
			++m_pos;
		}
	}
	bool Done() const { return m_pos == m_text.size(); }
	bool Match(std::string_view token) {
		if (!m_text.substr(m_pos).starts_with(token)) {
			return false;
		}
		m_pos += token.size();
		return true;
	}
	std::string_view Word() {
		const size_t start = m_pos;
		while (!Done() && !Space(m_text[m_pos])) {
			++m_pos;
		}
		return m_text.substr(start, m_pos - start);
	}
	std::string_view Ident() {
		const size_t start = m_pos;
		if (!Done() && Alpha(m_text[m_pos])) {
			while (++m_pos < m_text.size() && (Alpha(m_text[m_pos]) || Digit(m_text[m_pos]))) {
			}
		}
		return m_text.substr(start, m_pos - start);
	}
	bool Number(uint64_t& result, int base = 10) {
		const size_t start = m_pos;
		if (Match("0x") || Match("0X")) {
			base = 16;
		}
		const auto* first    = m_text.data() + m_pos;
		const auto [end, ec] = std::from_chars(first, m_text.data() + m_text.size(), result, base);
		if (ec != std::errc {}) {
			m_pos = start;
			return Fail("expected an in-range integer");
		}
		m_pos = static_cast<size_t>(end - m_text.data());
		return true;
	}

	bool SpecLine(std::vector<Spec>& specs) {
		SpaceAhead();
		if (Done()) {
			return true;
		}
		Spec         spec;
		const size_t start = m_pos;
		spec.name          = Word();
		if (std::any_of(specs.begin(), specs.end(),
		                [&](const Spec& s) { return s.name == spec.name; })) {
			m_pos = start;
			return Fail("duplicate probe name");
		}
		SpaceAhead();
		const size_t module_start = m_pos;
		while (!Done() && !Space(m_text[m_pos]) && m_text[m_pos] != ':') {
			++m_pos;
		}
		if (module_start == m_pos || !Match(":")) {
			return Fail("expected module:ELF-VA");
		}
		spec.module = m_text.substr(module_start, m_pos - module_start - 1);
		if (!Number(spec.va, 16)) {
			return false;
		}
		uint32_t options = 0;
		while (!Done()) {
			if (!Space(m_text[m_pos])) {
				return Fail("expected whitespace before the next field");
			}
			SpaceAhead();
			if (Done()) {
				break;
			}
			const size_t label_start = m_pos;
			const auto   label       = Ident();
			if (label.empty() || label.size() > 64) {
				return Fail("expected a field name of 1–64 identifier characters");
			}
			const uint32_t bit = label == "chain"   ? 1
			                     : label == "limit" ? 2
			                     : label == "every" ? 4
			                     : label == "when"  ? 8
			                     : label == "if"    ? 16
			                                        : 0;
			if ((options & bit) != 0 ||
			    std::any_of(spec.fields.begin(), spec.fields.end(),
			                [&](const Field& f) { return f.name == label; })) {
				m_pos = label_start;
				return Fail("duplicate field or option");
			}
			options |= bit;
			if (label == "chain") {
				spec.chain = true;
				continue;
			}
			SpaceAhead();
			if (!Match("=")) {
				return Fail("expected '='");
			}
			SpaceAhead();
			if (label == "when") {
				const size_t value_start = m_pos;
				const auto   value       = Word();
				if (value != "capture" && value != "always") {
					m_pos = value_start;
					return Fail("expected when=capture or when=always");
				}
				spec.capture = value == "capture";
			} else if (label == "limit" || label == "every") {
				if (!Number(label == "limit" ? spec.limit : spec.every)) {
					return false;
				}
				if (spec.every == 0) {
					return Fail("every must be nonzero");
				}
			} else {
				Expression expr;
				if (!Expr(expr, 1, 0)) {
					return false;
				}
				if (std::any_of(expr.code.begin(), expr.code.end() - 1,
				                [](const Node& n) { return n.op == Op::String || n.op == Op::Hex; }) ||
				    (label == "if" &&
				     (expr.code.back().op == Op::String || expr.code.back().op == Op::Hex))) {
					return Fail("str is only allowed as a field's result");
				}
				spec.registers |= expr.registers;
				if (label == "if") {
					spec.condition = std::move(expr);
				} else {
					if (spec.fields.size() == MaxFields) {
						return Fail("too many fields");
					}
					spec.fields.push_back({std::string(label), std::move(expr)});
				}
			}
		}
		specs.push_back(std::move(spec));
		return true;
	}

private:
	bool Emit(Expression& e, Op op, uint64_t arg = 0) {
		if (e.code.size() == MaxNodes) {
			return Fail("expression too long");
		}
		e.code.push_back({op, arg});
		return true;
	}
	bool Expr(Expression& e, int min_rank, size_t depth) {
		if (depth == MaxDepth) {
			return Fail("expression nested too deeply");
		}
		if (!Primary(e, depth)) {
			return false;
		}
		for (;;) {
			const size_t end = m_pos;
			SpaceAhead();
			const auto  tail = m_text.substr(m_pos);
			const auto* binary =
			    std::find_if(std::begin(BinaryOps), std::end(BinaryOps),
				             [&](const Binary& op) { return tail.starts_with(op.text); });
			if (binary == std::end(BinaryOps) || binary->rank < min_rank) {
				m_pos = end; // the field parser owns separating whitespace
				return true;
			}
			m_pos += binary->text.size();
			if (!Expr(e, binary->rank + 1, depth + 1) || !Emit(e, binary->op)) {
				return false;
			}
		}
	}
	bool Primary(Expression& e, size_t depth) {
		SpaceAhead();
		if (Match("(")) {
			if (!Expr(e, 1, depth + 1)) {
				return false;
			}
			SpaceAhead();
			return Match(")") || Fail("expected ')'");
		}
		if (depth + 1 == MaxDepth) {
			return Fail("expression nested too deeply");
		}
		if (Match("+")) {
			return Primary(e, depth + 1) && Emit(e, Op::Pos);
		}
		if (Match("-")) {
			return Primary(e, depth + 1) && Emit(e, Op::Neg);
		}
		if (!Done() && Digit(m_text[m_pos])) {
			uint64_t value = 0;
			return Number(value) && Emit(e, Op::Literal, value);
		}
		const size_t start = m_pos;
		const auto   ident = Ident();
		const auto   reg   = std::find(RegisterNames.begin(), RegisterNames.end(), ident);
		if (reg != RegisterNames.end()) {
			const auto index = static_cast<uint64_t>(reg - RegisterNames.begin());
			e.registers |= 1ull << index;
			return Emit(e, Op::Register, index);
		}
		constexpr std::array<std::string_view, 8> types {"u8",  "u16", "u32", "u64",
		                                                 "s32", "s64", "str", "hex"};
		const auto type = std::find(types.begin(), types.end(), ident);
		if (type == types.end()) {
			m_pos = start;
			return Fail("expected register, literal, dereference or '('");
		}
		SpaceAhead();
		if (!Match("[")) {
			return Fail("expected '['");
		}
		if (!Expr(e, 1, depth + 1)) {
			return false;
		}
		SpaceAhead();
		const auto op = static_cast<Op>(static_cast<int>(Op::U8) + (type - types.begin()));
		if (op == Op::String || op == Op::Hex) {
			if (!Match(",")) {
				return Fail("expected ',' before string bound");
			}
			if (!Expr(e, 1, depth + 1)) {
				return false;
			}
			SpaceAhead();
		}
		return (Match("]") || Fail("expected ']'")) && Emit(e, op);
	}

	std::string_view m_text;
	size_t           m_line;
	ParseError&      m_error;
	size_t           m_pos = 0;
};

struct Scalar {
	ValueKind kind = ValueKind::Null;
	uint64_t  bits = 0, hi = 0;
	bool      Numeric() const { return kind == ValueKind::Unsigned || kind == ValueKind::Signed; }
};

Scalar BinaryValue(Op op, Scalar a, Scalar b) {
	const uint64_t x = a.bits, y = b.bits;
	if (a.kind == ValueKind::Vector && b.kind == ValueKind::Vector &&
	    (op == Op::Eq || op == Op::Ne)) {
		return {ValueKind::Unsigned, (op == Op::Eq) == (x == y && a.hi == b.hi)};
	}
	if (!a.Numeric() || !b.Numeric()) {
		return {};
	}
	const bool    is_signed = a.kind == ValueKind::Signed || b.kind == ValueKind::Signed;
	const auto    result    = is_signed ? ValueKind::Signed : ValueKind::Unsigned;
	const int64_t sx = std::bit_cast<int64_t>(x), sy = std::bit_cast<int64_t>(y);
	const bool    less = is_signed ? sx < sy : x < y;
	switch (op) {
		case Op::Add: return {result, x + y};
		case Op::Sub: return {result, x - y};
		case Op::Mul: return {result, x * y};
		case Op::And: return {result, x & y};
		case Op::Or: return {result, x | y};
		case Op::Xor: return {result, x ^ y};
		case Op::Lsh: return y < 64 ? Scalar {a.kind, x << y} : Scalar {};
		case Op::Rsh:
			return y < 64 ? Scalar {a.kind, a.kind == ValueKind::Signed
			                                    ? std::bit_cast<uint64_t>(sx >> y)
												: x >> y}
						  : Scalar {};
		case Op::Eq: return {ValueKind::Unsigned, x == y};
		case Op::Ne: return {ValueKind::Unsigned, x != y};
		case Op::Lt: return {ValueKind::Unsigned, less};
		case Op::Gt: return {ValueKind::Unsigned, !less && x != y};
		case Op::Le: return {ValueKind::Unsigned, less || x == y};
		case Op::Ge: return {ValueKind::Unsigned, !less};
		default: return {};
	}
}
} // namespace

bool ParseLine(std::string_view input, size_t line, std::vector<Spec>& specs, ParseError& error) {
	return Parser(input, line, error).SpecLine(specs);
}

bool ReadMemory(uint64_t address, void* dst, size_t size) {
#ifdef _WIN32
	if (!address || !size || address > UINT64_MAX - size) {
		return false;
	}
	for (uint64_t p = address; p < address + size;) {
		MEMORY_BASIC_INFORMATION info {};
		if (!VirtualQuery(reinterpret_cast<const void*>(p), &info, sizeof(info)) ||
		    info.State != MEM_COMMIT || (info.Protect & PAGE_GUARD)) {
			return false;
		}
		switch (info.Protect & 0xFF) {
			case PAGE_READONLY:
			case PAGE_READWRITE:
			case PAGE_WRITECOPY:
			case PAGE_EXECUTE_READ:
			case PAGE_EXECUTE_READWRITE:
			case PAGE_EXECUTE_WRITECOPY: break;
			default: return false;
		}
		p = reinterpret_cast<uint64_t>(info.BaseAddress) + info.RegionSize;
	}
	// VirtualQuery is only a precheck (especially for guard/GPU-managed pages). The kernel copy
	// still must succeed: a concurrent protect/unmap between the check and copy is not a host AV.
	SIZE_T copied = 0;
	return ReadProcessMemory(GetCurrentProcess(), reinterpret_cast<const void*>(address), dst, size,
	                         &copied) &&
	       copied == size;
#else
	(void)address;
	(void)dst;
	(void)size;
	return false;
#endif
}

Value Evaluate(const Expression& expression, const Registers& registers) {
	std::array<Scalar, MaxNodes> stack;
	size_t                       top = 0;
	for (const auto& [op, arg]: expression.code) {
		if (op == Op::Literal) {
			stack[top++] = {ValueKind::Unsigned, arg};
		} else if (op == Op::Register) {
			if (arg >= 18) {
				const auto& xmm = registers.xmm[arg - 18];
				stack[top++]    = {ValueKind::Vector, xmm[0], xmm[1]};
			} else {
				stack[top++] = {ValueKind::Unsigned, arg == 17   ? registers.flags
				                                     : arg == 16 ? registers.rip
				                                                 : registers.gpr[arg]};
			}
		} else if (op == Op::Pos || op == Op::Neg) {
			auto& v = stack[top - 1];
			if (!v.Numeric()) {
				v = {};
			} else if (op == Op::Neg) {
				v = {ValueKind::Signed, 0ull - v.bits};
			}
		} else if (op >= Op::U8 && op <= Op::S64) {
			auto&            v        = stack[top - 1];
			constexpr size_t widths[] = {1, 2, 4, 8, 4, 8};
			uint64_t         data     = 0;
			if (!v.Numeric() ||
			    !ReadMemory(v.bits, &data,
			                widths[static_cast<int>(op) - static_cast<int>(Op::U8)])) {
				v = {};
			} else if (op == Op::S32) {
				const auto sx = std::bit_cast<int32_t>(static_cast<uint32_t>(data));
				v = {ValueKind::Signed, static_cast<uint64_t>(static_cast<int64_t>(sx))};
			} else {
				v = {op == Op::S64 ? ValueKind::Signed : ValueKind::Unsigned, data};
			}
		} else {
			const auto rhs = stack[--top];
			auto&      lhs = stack[top - 1];
			if (op == Op::Hex) {
				if (!lhs.Numeric() || !rhs.Numeric() ||
				    (rhs.kind == ValueKind::Signed && (rhs.bits >> 63))) {
					return {};
				}
				Value      v {ValueKind::String};
				const auto bytes = std::min<uint64_t>(rhs.bits, MaxString / 2);
				for (uint64_t i = 0; i < bytes; i++) {
					uint8_t byte = 0;
					if (lhs.bits > UINT64_MAX - i || !ReadMemory(lhs.bits + i, &byte, 1)) {
						return {};
					}
					v.text[v.size++] = "0123456789abcdef"[byte >> 4];
					v.text[v.size++] = "0123456789abcdef"[byte & 15];
				}
				return v;
			}
			if (op == Op::String) {
				if (!lhs.Numeric() || !rhs.Numeric() ||
				    (rhs.kind == ValueKind::Signed && (rhs.bits >> 63))) {
					return {};
				}
				Value      v {ValueKind::String};
				const auto bound = std::min<uint64_t>(rhs.bits, MaxString);
				// Stop at the first NUL, including when it sits just before an unreadable page.
				while (v.size < bound) {
					if (lhs.bits > UINT64_MAX - v.size ||
					    !ReadMemory(lhs.bits + v.size, &v.text[v.size], 1)) {
						return {};
					}
					if (v.text[v.size] == '\0') {
						break;
					}
					++v.size;
				}
				return v;
			}
			lhs = BinaryValue(op, lhs, rhs);
		}
	}
	if (top == 1) {
		return {stack[0].kind, stack[0].bits, stack[0].hi};
	}
	return {};
}
} // namespace SvTrace::Probe
