#include "trace/svtraceAgcDecode.h"

#include <algorithm>
#include <cinttypes>
#include <cstdio>
#include <cstring>
#include <map>
#include <mutex>
#include <vector>

namespace SvTrace::Agc {

namespace {

namespace TableChannels {
constexpr uint32_t Agc    = static_cast<uint32_t>(Channel::Agc);
constexpr uint32_t Res    = static_cast<uint32_t>(Channel::Res);
constexpr uint32_t Shader = static_cast<uint32_t>(Channel::Shader);
} // namespace TableChannels

// NOLINTNEXTLINE(cppcoreguidelines-macro-usage)
#define Ch(x) (TableChannels::x)
constexpr Row kRows[] = {
#include "trace/svtraceAgcTable.inc"
};
#undef Ch

struct NamedValue {
	uint32_t    offset;
	const char* name;
};
#include "trace/svtraceRegNames.inc"

template <size_t N>
const char* Lookup(const NamedValue (&table)[N], uint32_t offset) {
	const auto* it = std::lower_bound(std::begin(table), std::end(table), offset,
	                                  [](const NamedValue& r, uint32_t v) { return r.offset < v; });
	return it != std::end(table) && it->offset == offset ? it->name : nullptr;
}

void Hex(std::string& out, uint64_t v) {
	char buf[24];
	std::snprintf(buf, sizeof(buf), "\"%" PRIx64 "\"", v);
	out += buf;
}

void Dec(std::string& out, uint64_t v) {
	char buf[24];
	std::snprintf(buf, sizeof(buf), "%" PRIu64, v);
	out += buf;
}

void SignedDec(std::string& out, int64_t v) {
	char buf[24];
	std::snprintf(buf, sizeof(buf), "%" PRId64, v);
	out += buf;
}

void Str(std::string& out, std::string_view v) {
	out += '"';
	// Same escaping as the core writer.
	for (const char c: v) {
		const auto u = static_cast<unsigned char>(c);
		if (c == '"' || c == '\\') {
			out += '\\';
			out += c;
		} else if (u < 0x20 || u == 0x7f) {
			char buf[8];
			std::snprintf(buf, sizeof(buf), "\\u%04x", u);
			out += buf;
		} else {
			out += c;
		}
	}
	out += '"';
}

void Key(std::string& out, std::string_view key) {
	if (out.size() > 1 && out.back() != '{' && out.back() != '[') {
		out += ',';
	}
	out += '"';
	out += key;
	out += "\":";
}

void Reg(std::string& out, char space, uint32_t offset, uint32_t value) {
	out += "{\"r\":";
	Hex(out, offset);
	if (const char* name = RegName(space, offset)) {
		out += ",\"n\":\"";
		out += name;
		out += '"';
	}
	out += ",\"v\":";
	Hex(out, value);
	out += '}';
}

// Array of `count` registers at `address` (capped), or null when unreadable.
void Regs(std::string& out, char space, uint64_t address, uint64_t count) {
	count = std::min<uint64_t>(count, 256);
	if (count == 0) {
		out += "[]";
		return;
	}
	std::vector<MRegister> regs(count);
	if (address == 0 || !SafeRead(address, regs.data(), count * sizeof(MRegister))) {
		out += "null";
		return;
	}
	out += '[';
	for (size_t i = 0; i < regs.size(); i++) {
		if (i != 0) {
			out += ',';
		}
		Reg(out, space, regs[i].offset, regs[i].value);
	}
	out += ']';
}

char SpaceOf(std::string_view kind) {
	// "reg.cx" / "regs.sh@2" ...
	const auto dot = kind.find('.');
	if (dot == std::string_view::npos || dot + 1 >= kind.size()) {
		return 'c';
	}
	return kind[dot + 1];
}

void Packet(std::string& out, uint64_t address) {
	out += "{\"addr\":";
	Hex(out, address);
	uint32_t header = 0;
	if (address != 0 && SafeRead(address, &header, sizeof(header))) {
		out += ",\"hdr\":";
		Hex(out, header);
		if ((header >> 30u) == 3u) {
			const uint32_t opcode = (header >> 8u) & 0xffu;
			if (const char* name = PacketOpName(opcode)) {
				out += ",\"op\":\"";
				out += name;
				out += '"';
			} else {
				out += ",\"op\":";
				Hex(out, opcode);
			}
			out += ",\"dw\":";
			Dec(out, ((header >> 16u) & 0x3fffu) + 2u);
		}
	}
	out += '}';
}

void Arg(std::string& out, std::string_view kind, uint64_t v, const CallInfo& info) {
	if (kind == "u") {
		Dec(out, v);
	} else if (kind == "i") {
		SignedDec(out, static_cast<int64_t>(v));
	} else if (kind == "b") {
		out += (v & 0xffu) != 0 ? "true" : "false";
	} else if (kind == "f") {
		float     f    = 0;
		const auto bits = static_cast<uint32_t>(v);
		std::memcpy(&f, &bits, sizeof(f));
		if (f != f || f - f != 0.0f) {
			out += "null";
		} else {
			char buf[40];
			std::snprintf(buf, sizeof(buf), "%.9g", static_cast<double>(f));
			out += buf;
		}
	} else if (kind == "s") {
		if (v == 0) {
			out += "null";
		} else {
			Str(out, ReadCString(v));
		}
	} else if (kind == "pkt") {
		Packet(out, v);
	} else if (kind.starts_with("regs.")) {
		const auto at    = kind.find('@');
		uint64_t   count = 0;
		if (at != std::string_view::npos) {
			const auto index = static_cast<uint32_t>(std::strtoul(std::string(kind.substr(at + 1)).c_str(), nullptr, 10));
			count            = index < info.argc ? info.args[index] : 0;
		}
		Regs(out, SpaceOf(kind), v, count);
	} else if (kind.starts_with("reg.")) {
		Reg(out, SpaceOf(kind), static_cast<uint32_t>(v), static_cast<uint32_t>(v >> 32u));
	} else { // cb, x, p and unknown kinds: hex
		Hex(out, v);
	}
}

const char* StageName(uint8_t type) {
	static constexpr const char* kNames[] = {"cs",      "ps",      "gs",      "hs", "gs_front",
	                                         "hs_front", "gs_back", "hs_back", "fs"};
	return type < std::size(kNames) ? kNames[type] : "unknown";
}

std::mutex                      g_owner_mutex;
std::map<uint32_t, std::string> g_owner_names;

void Ranges(Event& event, const uint64_t* addrs, const uint32_t* sizes, uint32_t count, uint64_t seq,
            const uint8_t* flags = nullptr) {
	std::string out = "[";
	for (uint32_t i = 0; i < count; i++) {
		if (i != 0) {
			out += ',';
		}
		out += "{\"addr\":";
		Hex(out, addrs[i]);
		out += ",\"dw\":";
		Dec(out, sizes[i]);
		if (flags != nullptr) {
			out += ",\"flags\":";
			Hex(out, flags[i]);
		}
		out += '}';
		if (addrs[i] != 0 && sizes[i] != 0) {
			NoteSubmit(reinterpret_cast<const void*>(addrs[i]), sizes[i], seq);
		}
	}
	out += ']';
	event.Raw("ranges", out);
}

void SubmitPacket(Event& event, uint64_t packet_address, uint64_t seq) {
	MPacket packet {};
	if (packet_address == 0 || !SafeRead(packet_address, &packet, sizeof(packet))) {
		event.Raw("ranges", "[]");
		return;
	}
	Ranges(event, &packet.addr, &packet.dw_num, 1, seq, &packet.flags);
}

void SubmitArrays(Event& event, uint64_t addrs_address, uint64_t sizes_address, uint64_t count, uint64_t seq) {
	count = std::min<uint64_t>(count, 64);
	std::vector<uint64_t> addrs(count);
	std::vector<uint32_t> sizes(count);
	if (count == 0 || !SafeRead(addrs_address, addrs.data(), count * 8) ||
	    !SafeRead(sizes_address, sizes.data(), count * 4)) {
		event.Raw("ranges", "[]");
		return;
	}
	Ranges(event, addrs.data(), sizes.data(), static_cast<uint32_t>(count), seq);
}

void QueueOf(Event& event, uint64_t queue_context) {
	uint32_t queue = 0;
	if (queue_context != 0 && SafeRead(queue_context + 4, &queue, sizeof(queue))) {
		event.X("queue", queue);
	}
}

void Attribute(Event& event, const char* key, uint64_t address) {
	MVideoOutBufferAttribute2 a {};
	if (address == 0 || !SafeRead(address, &a, sizeof(a))) {
		return;
	}
	std::string out = "{";
	Key(out, "w");
	Dec(out, a.width);
	Key(out, "h");
	Dec(out, a.height);
	Key(out, "pitch");
	Dec(out, a.pitch_in_pixel);
	Key(out, "fmt");
	Hex(out, a.pixel_format);
	Key(out, "tiling");
	Dec(out, a.tiling_mode);
	Key(out, "aspect");
	Dec(out, a.aspect_ratio);
	Key(out, "option");
	Hex(out, a.option);
	Key(out, "dcc");
	Hex(out, a.dcc_control);
	Key(out, "dcc_clear");
	Hex(out, a.dcc_cb_register_clear_color);
	out += '}';
	event.Raw(key, out);
}

void CreateShader(const CallInfo& info, Event& event) {
	if (info.argc < 3) {
		return;
	}
	MShader h {};
	if (info.args[1] == 0 || !SafeRead(info.args[1], &h, sizeof(h))) {
		return;
	}
	const uint64_t code = info.args[2];
	event.S("stage", StageName(h.type)).U("type", h.type).X("code", code).U("size", h.shader_size);
	event.U("header_size", h.header_size).X("target", h.target).U("scratch_dw", h.scratch_size_dw_per_thread);
	event.U("ecb_dqw", h.embedded_constant_buffer_size_dqw).U("in", h.num_input_semantics);
	event.U("out", h.num_output_semantics);
	if (h.shader_size != 0 && h.shader_size <= (16u << 20u) && code != 0) {
		std::vector<uint8_t> bytes(h.shader_size);
		if (SafeRead(code, bytes.data(), bytes.size())) {
			const uint64_t hash = ContentHash(bytes.data(), bytes.size());
			char           name[40];
			std::snprintf(name, sizeof(name), "%016" PRIx64, hash);
			event.S("hash", name);
			if ((SelectedChannels() & static_cast<uint32_t>(Channel::Shader)) != 0) {
				const auto root = RootDir();
				if (!root.empty()) {
					const auto      dir = root / "shaders";
					std::error_code ec;
					std::filesystem::create_directories(dir, ec);
					const auto path = dir / (std::string(name) + ".bin");
					if (!std::filesystem::exists(path, ec)) {
						if (FILE* f = std::fopen(path.string().c_str(), "wb")) {
							std::fwrite(bytes.data(), 1, bytes.size(), f);
							std::fclose(f);
						}
					}
					event.S("dump", std::string("shaders/") + name + ".bin");
				}
			}
		}
	}
	std::string regs;
	Regs(regs, 's', h.sh_registers, h.num_sh_registers);
	event.Raw("sh", regs);
	regs.clear();
	Regs(regs, 'c', h.cx_registers, h.num_cx_registers);
	event.Raw("cx", regs);
	MShaderUserData ud {};
	if (h.user_data != 0 && SafeRead(h.user_data, &ud, sizeof(ud))) {
		std::string out = "{";
		Key(out, "eud_dw");
		Dec(out, ud.eud_size_dw);
		Key(out, "srt_dw");
		Dec(out, ud.srt_size_dw);
		Key(out, "direct");
		Dec(out, ud.direct_resource_count);
		Key(out, "sharp");
		out += '[';
		for (int i = 0; i < 4; i++) {
			if (i != 0) {
				out += ',';
			}
			Dec(out, ud.sharp_resource_count[i]);
		}
		out += "]}";
		event.Raw("user_data", out);
	}
	MShaderSpecials sp {};
	if (h.specials != 0 && SafeRead(h.specials, &sp, sizeof(sp))) {
		std::string out = "{";
		Key(out, "dispatch_modifier");
		Hex(out, sp.dispatch_modifier);
		Key(out, "ud");
		out += '[';
		Dec(out, sp.user_data_start);
		out += ',';
		Dec(out, sp.user_data_end);
		out += ']';
		Key(out, "ge_cntl");
		Hex(out, sp.ge_cntl.value);
		Key(out, "stages_en");
		Hex(out, sp.vgt_shader_stages_en.value);
		Key(out, "gs_out_prim");
		Hex(out, sp.vgt_gs_out_prim_type.value);
		Key(out, "user_vgpr_en");
		Hex(out, sp.ge_user_vgpr_en.value);
		Key(out, "draw_modifier");
		Hex(out, (static_cast<uint64_t>(sp.draw_modifier[1]) << 32u) | sp.draw_modifier[0]);
		out += '}';
		event.Raw("specials", out);
	}
}

} // namespace

const Row* FindRow(std::string_view nid) {
	for (const auto& row: kRows) {
		if (nid == row.nid) {
			return &row;
		}
	}
	return nullptr;
}

size_t     RowCount() { return std::size(kRows); }
const Row& RowAt(size_t index) { return kRows[index]; }

const char* RegName(char space, uint32_t offset) {
	switch (space) {
		case 'c': return Lookup(kRegNames_cx, offset);
		case 's': return Lookup(kRegNames_sh, offset);
		case 'u': return Lookup(kRegNames_uc, offset);
		default: return nullptr;
	}
}

const char* PacketOpName(uint32_t opcode) { return Lookup(kRegNames_op, opcode); }

std::string ReadCString(uint64_t address, size_t max) {
	std::string out;
	while (address != 0 && out.size() < max) {
		// Read up to the end of the page so a string near an unmapped page still decodes.
		const size_t chunk = std::min<size_t>({max - out.size(), 0x1000 - (address & 0xfffu), 64});
		char         buf[64];
		if (!SafeRead(address, buf, chunk)) {
			break;
		}
		const void* nul = std::memchr(buf, 0, chunk);
		if (nul != nullptr) {
			out.append(buf, static_cast<const char*>(nul) - buf);
			return out;
		}
		out.append(buf, chunk);
		address += chunk;
	}
	return out;
}

std::string DecodeArgs(const Row* row, const CallInfo& info) {
	std::string out = "{";
	if (row == nullptr) {
		out += "\"raw\":[";
		for (uint32_t i = 0; i < info.argc; i++) {
			if (i != 0) {
				out += ',';
			}
			Hex(out, info.args[i]);
		}
		return out + "]}";
	}
	std::string_view spec = row->params;
	for (uint32_t i = 0; !spec.empty() && i < info.argc; i++) {
		const size_t     comma = spec.find(',');
		std::string_view item  = spec.substr(0, comma);
		spec.remove_prefix(comma == std::string_view::npos ? spec.size() : comma + 1);
		const size_t colon = item.find(':');
		const auto   name  = item.substr(0, colon);
		const auto   kind  = colon == std::string_view::npos ? std::string_view("x") : item.substr(colon + 1);
		Key(out, name);
		Arg(out, kind, info.args[i], info);
	}
	return out + "}";
}

void DecodeExtra(const Row* row, const CallInfo& info, Event& event) {
	if (row == nullptr) {
		return;
	}
	const auto  arg = [&info](uint32_t i) { return i < info.argc ? info.args[i] : 0; };
	std::string out;
	switch (row->extra) {
		case Extra::None: break;
		case Extra::SubmitDcb: SubmitPacket(event, arg(0), info.seq); break;
		case Extra::SubmitAcb:
			event.X("queue", arg(0));
			SubmitPacket(event, arg(1), info.seq);
			break;
		case Extra::SubmitCmd:
			QueueOf(event, arg(0));
			SubmitPacket(event, arg(1), info.seq);
			break;
		case Extra::SubmitMultiDcbs: SubmitArrays(event, arg(0), arg(1), arg(2), info.seq); break;
		case Extra::SubmitMultiCmd:
			QueueOf(event, arg(0));
			SubmitArrays(event, arg(1), arg(2), arg(3), info.seq);
			break;
		case Extra::SubmitMultiAcbs:
			event.X("queue", arg(0));
			SubmitArrays(event, arg(1), arg(2), arg(3), info.seq);
			break;
		case Extra::RegisterOwner: {
			const auto name   = ReadCString(arg(1));
			uint32_t   handle = 0;
			event.S("owner", name);
			if (arg(0) != 0 && SafeRead(arg(0), &handle, sizeof(handle))) {
				event.X("handle", handle);
				std::scoped_lock lock {g_owner_mutex};
				g_owner_names[handle] = name;
			}
			break;
		}
		case Extra::RegisterResource: {
			event.S("name", ReadCString(arg(4))).X("owner_handle", arg(1)).X("addr", arg(2)).U("size", arg(3));
			event.U("type", arg(5)).X("user_data", arg(6));
			{
				std::scoped_lock lock {g_owner_mutex};
				if (auto it = g_owner_names.find(static_cast<uint32_t>(arg(1))); it != g_owner_names.end()) {
					event.S("owner", it->second);
				}
			}
			uint32_t handle = 0;
			if (arg(0) != 0 && SafeRead(arg(0), &handle, sizeof(handle))) {
				event.X("handle", handle);
			}
			break;
		}
		case Extra::CreateShader: CreateShader(info, event); break;
		case Extra::ShRange: {
			const uint64_t count = std::min<uint64_t>(arg(3), 256);
			std::vector<uint32_t> values(count);
			if (count != 0 && SafeRead(arg(2), values.data(), count * 4)) {
				out = "[";
				for (uint64_t i = 0; i < count; i++) {
					if (i != 0) {
						out += ',';
					}
					Reg(out, 's', static_cast<uint32_t>(arg(1) + i), values[i]);
				}
				out += ']';
				event.Raw("regs", out);
			}
			break;
		}
		case Extra::WriteData: {
			const uint64_t count = std::min<uint64_t>(arg(5), 1u << 18u);
			std::vector<uint32_t> values(count);
			if (count != 0 && SafeRead(arg(4), values.data(), count * 4)) {
				out = "[";
				for (uint64_t i = 0; i < std::min<uint64_t>(count, 32); i++) {
					if (i != 0) {
						out += ',';
					}
					Hex(out, values[i]);
				}
				out += ']';
				event.Raw("data", out);
				char hash[24];
				std::snprintf(hash, sizeof(hash), "%016" PRIx64, ContentHash(values.data(), count * 4));
				event.S("data_hash", hash);
			}
			break;
		}
		case Extra::PrimState:
			if (arg(0) != 0) {
				Regs(out, 'c', arg(0), 2);
				event.Raw("cx_out", out);
				out.clear();
			}
			if (arg(1) != 0) {
				Regs(out, 'u', arg(1), 3);
				event.Raw("uc_out", out);
			}
			break;
		case Extra::OutPtr0: {
			uint64_t value = 0;
			if (arg(0) != 0 && SafeRead(arg(0), &value, sizeof(value))) {
				event.X("out", value);
			}
			break;
		}
		case Extra::VoRegisterBuffers2: {
			const auto count = static_cast<uint64_t>(std::clamp<int64_t>(static_cast<int64_t>(arg(4)), 0, 16));
			std::vector<MVideoOutBuffers> buffers(count);
			if (count != 0 && SafeRead(arg(3), buffers.data(), count * sizeof(MVideoOutBuffers))) {
				out = "[";
				for (uint64_t i = 0; i < count; i++) {
					if (i != 0) {
						out += ',';
					}
					out += "{\"index\":";
					SignedDec(out, static_cast<int64_t>(arg(2)) + static_cast<int64_t>(i));
					out += ",\"data\":";
					Hex(out, buffers[i].data);
					out += ",\"metadata\":";
					Hex(out, buffers[i].metadata);
					out += '}';
				}
				out += ']';
				event.Raw("buffers", out);
			}
			Attribute(event, "attribute", arg(5));
			break;
		}
		case Extra::VoAttributeArg2: Attribute(event, "attribute", arg(2)); break;
	}
}

} // namespace SvTrace::Agc
