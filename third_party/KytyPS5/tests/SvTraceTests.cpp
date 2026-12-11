// svtrace core and AGC decode tables (SkylineVice ground-truth tracer, docs/kyty-trace.md).
// Standalone: links only src/trace/svtrace{,Control,Stack,AgcDecode}.cpp (SVTRACE_STANDALONE).

#include "trace/svtrace.h"
#include "trace/svtraceAgc.h"
#include "trace/svtraceAgcDecode.h"
#include "trace/svtraceHle.h"
#include "trace/svtraceInternal.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <gtest/gtest.h>
#include <memory>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

using namespace SvTrace;

namespace {

std::filesystem::path g_root;

std::string Slurp(const std::filesystem::path& path) {
	std::ifstream      in(path, std::ios::binary);
	std::ostringstream ss;
	ss << in.rdbuf();
	return ss.str();
}

std::string Hex(uint64_t v) {
	char buf[32];
	std::snprintf(buf, sizeof(buf), "%llx", static_cast<unsigned long long>(v));
	return buf;
}

std::string Addr(const void* p) { return Hex(reinterpret_cast<uint64_t>(p)); }

// Fields of an event after the constant "tid":N,"k":"kind" prefix.
std::string Body(const Event& e) {
	const auto fields = std::string(e.Fields());
	const auto k      = fields.find("\"k\":\"");
	const auto end    = fields.find('"', k + 5);
	return fields.substr(end + 1);
}

void WriteControl(const std::string& text) {
	std::ofstream out(g_root / "control", std::ios::binary | std::ios::app);
	out << text;
}

std::vector<std::filesystem::path> Captures() {
	std::vector<std::filesystem::path> out;
	std::error_code                    ec;
	for (const auto& entry: std::filesystem::directory_iterator(g_root, ec)) {
		if (entry.is_directory() && entry.path().filename().string().rfind("cap-", 0) == 0) {
			out.push_back(entry.path());
		}
	}
	std::sort(out.begin(), out.end());
	return out;
}

} // namespace

// ---- JSON writer ----

TEST(SvTraceJson, Escaping) {
	Event kind(Channel::Agc, "k\"ind");
	EXPECT_NE(std::string(kind.Fields()).find("\"k\":\"k\\\"ind\""), std::string::npos) << kind.Fields();
	Event e(Channel::Agc, "x");
	e.S("s", std::string("a\"b\\c\n\t\x01\x7f", 9));
	EXPECT_EQ(Body(e), R"(,"s":"a\"b\\c\n\t\u0001\u007f")");
}

TEST(SvTraceJson, Scalars) {
	Event e(Channel::Agc, "x");
	e.U("u", 18446744073709551615ull).I("i", -5).X("x", 0xABCDEFull).F("f", 1.5).B("t", true).B("n", false);
	e.F("nan", std::nan("")).Raw("o", "{\"a\":1}");
	EXPECT_EQ(Body(e),
	          R"(,"u":18446744073709551615,"i":-5,"x":"abcdef","f":1.5,"t":true,"n":false,"nan":null,"o":{"a":1})");
}

TEST(SvTraceJson, GuestAddrAndChain) {
	Chain c;
	c.count   = 2;
	c.scanned = true;
	c.at[0]   = {1, 0x513D78, true};
	c.at[1]   = {0, 0x7ff612345678, false};
	Event e(Channel::Agc, "x");
	e.G("g", c.at[0]).C(c);
	EXPECT_EQ(Body(e),
	          R"(,"g":{"m":1,"va":"00513D78"},"chain":[{"m":1,"va":"00513D78"},{"host":"7ff612345678"}],"scan":true)");
}

TEST(SvTraceJson, SpillsPastInlineBuffer) {
	Event             e(Channel::Agc, "x");
	const std::string big(3000, 'z');
	e.S("a", big).U("b", 7);
	EXPECT_EQ(Body(e), ",\"a\":\"" + big + "\",\"b\":7");
}

TEST(SvTraceJson, RawFieldsSanitized) {
	Event e(Channel::Agc, "native.draw");
	e.RawFields(", \"site\":\"5f00\",\n\"n\":1");
	EXPECT_EQ(Body(e), R"(,"site":"5f00", "n":1)");
	Event empty(Channel::Agc, "native.draw");
	empty.RawFields("");
	EXPECT_EQ(Body(empty), "");
}

TEST(SvTraceJson, ContentHashIsFnv1a64) {
	EXPECT_EQ(ContentHash("", 0), 0xcbf29ce484222325ull);
	EXPECT_EQ(ContentHash("a", 1), 0xaf63dc4c8601ec8cull);
	EXPECT_EQ(Internal::Sha256Hex("abc", 3), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

// ---- Module table ----

TEST(SvTraceModules, RegisterLookupUnregister) {
	static uint8_t image[0x2000];
	static uint8_t prx[0x1000];
	const auto     base = reinterpret_cast<uint64_t>(image);
	RegisterModule("eboot.elf", base, sizeof(image), true);
	RegisterModule("eboot.elf", base, sizeof(image), true); // idempotent
	RegisterModule("libc.prx", reinterpret_cast<uint64_t>(prx), sizeof(prx), false);
	const auto a = ToGuest(base + 0x1234);
	ASSERT_TRUE(a.valid);
	EXPECT_EQ(a.va, 0x1234u);
	const auto b = ToGuest(reinterpret_cast<uint64_t>(prx) + 8);
	ASSERT_TRUE(b.valid);
	EXPECT_NE(a.module, b.module);
	const auto past = ToGuest(base + sizeof(image)); // may be the adjacent libc.prx array
	EXPECT_TRUE(!past.valid || past.module != a.module);
	const auto json = Internal::ModulesJson();
	EXPECT_NE(json.find("\"name\":\"eboot.elf\""), std::string::npos);
	EXPECT_EQ(json.find("eboot.elf", json.find("eboot.elf") + 1), std::string::npos) << json;
	UnregisterModule(reinterpret_cast<uint64_t>(prx));
	EXPECT_FALSE(ToGuest(reinterpret_cast<uint64_t>(prx) + 8).valid);
	RegisterModule("libc.prx", reinterpret_cast<uint64_t>(prx), sizeof(prx), false); // reload: new index
	const auto c = ToGuest(reinterpret_cast<uint64_t>(prx) + 8);
	ASSERT_TRUE(c.valid);
	EXPECT_NE(c.module, b.module);
	EXPECT_TRUE(ToGuest(base).valid);
	EXPECT_EQ(ToGuest(base).module, a.module);
}

// ---- Range attribution ----

TEST(SvTraceRanges, NoteLookupOverlap) {
	Internal::RangeMap map;
	map.Note(0x1000, 0x1010, 1);
	map.Note(0x1010, 0x1020, 2);
	EXPECT_EQ(map.Lookup(0x0fff), 0u);
	EXPECT_EQ(map.Lookup(0x1000), 1u);
	EXPECT_EQ(map.Lookup(0x100c), 1u);
	EXPECT_EQ(map.Lookup(0x1010), 2u);
	EXPECT_EQ(map.Lookup(0x1020), 0u);
	map.Note(0x1008, 0x1018, 3); // reused buffer: overlapping older ranges are dropped
	EXPECT_EQ(map.Lookup(0x1000), 0u);
	EXPECT_EQ(map.Lookup(0x1008), 3u);
	EXPECT_EQ(map.Lookup(0x1017), 3u);
	EXPECT_EQ(map.Lookup(0x1018), 0u);
	EXPECT_EQ(map.Size(), 1u);
	map.Note(0x2000, 0x2000, 4); // empty range ignored
	EXPECT_EQ(map.Size(), 1u);
}

TEST(SvTraceRanges, CommandWritesAndSubmits) {
	static uint32_t cb[64];
	NoteCommandWrite(cb, 8, 41);
	NoteCommandWrite(cb + 8, 4, 42);
	NoteSubmit(cb, 64, 77);
	EXPECT_EQ(CallForPacket(cb + 3), 41u);
	EXPECT_EQ(CallForPacket(cb + 9), 42u);
	EXPECT_EQ(CallForPacket(cb + 12), 0u);
	EXPECT_EQ(SubmitForPacket(cb + 63), 77u);
	EXPECT_EQ(SubmitForPacket(cb + 64), 0u);
}

// ---- Control parsing ----

TEST(SvTraceControl, Lines) {
	Internal::ControlCommand c;
	ASSERT_TRUE(Internal::ParseControlLine("capture", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::Capture);
	EXPECT_EQ(c.frames, 0);
	ASSERT_TRUE(Internal::ParseControlLine("  capture 3\r", c));
	EXPECT_EQ(c.frames, 3);
	EXPECT_FALSE(Internal::ParseControlLine("capture x", c));
	ASSERT_TRUE(Internal::ParseControlLine("probes reload", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::ProbesReload);
	EXPECT_FALSE(Internal::ParseControlLine("probes", c));
	ASSERT_TRUE(Internal::ParseControlLine("probe on ring", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::ProbeOn);
	EXPECT_EQ(c.arg, "ring");
	ASSERT_TRUE(Internal::ParseControlLine("probe off ring", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::ProbeOff);
	EXPECT_FALSE(Internal::ParseControlLine("probe maybe ring", c));
	EXPECT_FALSE(Internal::ParseControlLine("probe on", c));
	ASSERT_TRUE(Internal::ParseControlLine("stop", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::Stop);
	ASSERT_TRUE(Internal::ParseControlLine("mark menu  shown ", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::Mark);
	EXPECT_EQ(c.arg, "menu  shown");
	EXPECT_FALSE(Internal::ParseControlLine("# comment", c));
	EXPECT_FALSE(Internal::ParseControlLine("   ", c));
	EXPECT_FALSE(Internal::ParseControlLine("explode", c));
	ASSERT_TRUE(Internal::ParseControlLine("hle-dump stall at frame end", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::HleDump);
	EXPECT_EQ(c.arg, "stall at frame end");
	ASSERT_TRUE(Internal::ParseControlLine("hle-dump", c));
	EXPECT_EQ(c.kind, Internal::ControlCommand::Kind::HleDump);
	EXPECT_EQ(c.arg, "");
}

TEST(SvTraceControl, ChannelsAndAt) {
	EXPECT_EQ(Internal::ParseChannels("agc,gpu,probe,res"), 1u | 2u | 4u | 8u);
	EXPECT_EQ(Internal::ParseChannels("shader, image"), 16u | 32u);
	EXPECT_EQ(Internal::ParseChannels("agcx,gpus"), 0u); // exact names only
	EXPECT_EQ(Internal::ParseChannels("all"), 63u); // hle is opt-in only
	EXPECT_EQ(Internal::ParseChannels("probe,hle"), 4u | 64u);
	EXPECT_EQ(Internal::ParseAtList("120, 300,x,,7"), (std::vector<uint64_t> {120, 300, 7}));
}

// ---- Guest chains (synthetic code and stacks) ----

namespace {

struct FakeGuest {
	// Code: call sites at known offsets; return addresses are the bytes after them.
	alignas(16) uint8_t code[0x400] {};
	alignas(16) uint64_t stack[64] {};

	uint64_t Base() const { return reinterpret_cast<uint64_t>(code); }

	// Places `bytes` so that it ends at `ret_offset`; returns the return address.
	uint64_t Call(uint32_t ret_offset, std::initializer_list<uint8_t> bytes) {
		std::memcpy(code + ret_offset - bytes.size(), bytes.begin(), bytes.size());
		return Base() + ret_offset;
	}
};

} // namespace

TEST(SvTraceChain, ReturnHeuristic) {
	static FakeGuest g;
	std::memset(g.code, 0x90, sizeof(g.code));
	RegisterModule("chain-heuristic", g.Base(), sizeof(g.code), false);
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0x20, {0xE8, 1, 2, 3, 4})));         // call rel32
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0x40, {0xFF, 0x15, 1, 2, 3, 4})));   // call [rip+d32]
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0x60, {0xFF, 0xD0})));               // call rax
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0x80, {0x41, 0xFF, 0xD3})));         // call r11
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0xA0, {0xFF, 0x50, 0x08})));         // call [rax+8]
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0xC0, {0xFF, 0x54, 0x24, 0x08})));   // call [rsp+8]
	EXPECT_TRUE(Internal::LooksLikeReturn(g.Call(0xE0, {0xFF, 0x90, 1, 2, 3, 4})));   // call [rax+d32]
	EXPECT_FALSE(Internal::LooksLikeReturn(g.Base() + 0x100));                        // nops
	EXPECT_FALSE(Internal::LooksLikeReturn(g.Call(0x120, {0xFF, 0xE0})));             // jmp rax
	EXPECT_FALSE(Internal::LooksLikeReturn(g.Base() + 4));                            // module start
	UnregisterModule(g.Base());
}

TEST(SvTraceChain, FramePointerWalk) {
	static FakeGuest g;
	std::memset(g.code, 0x90, sizeof(g.code));
	RegisterModule("chain-fp", g.Base(), sizeof(g.code), true);
	const uint64_t r0 = g.Call(0x100, {0xE8, 0, 0, 0, 0});
	const uint64_t r1 = g.Call(0x200, {0xE8, 0, 0, 0, 0});
	const uint64_t r2 = g.Call(0x300, {0xFF, 0x15, 0, 0, 0, 0});
	const uint64_t r3 = g.Call(0x380, {0xFF, 0xD0});
	auto*          s  = g.stack;
	const auto     at = [s](int i) { return reinterpret_cast<uint64_t>(&s[i]); };
	// rsp = &s[0]; frames at s[4] -> s[10] -> s[20] -> end (saved rbp 0).
	s[4]  = at(10);
	s[5]  = r1;
	s[10] = at(20);
	s[11] = r2;
	s[20] = 0;
	s[21] = r3;
	Chain c;
	CaptureChain(r0, at(0), at(4), c);
	ASSERT_EQ(c.count, 4u);
	EXPECT_FALSE(c.scanned);
	EXPECT_EQ(c.at[0].va, 0x100u);
	EXPECT_EQ(c.at[1].va, 0x200u);
	EXPECT_EQ(c.at[2].va, 0x300u);
	EXPECT_EQ(c.at[3].va, 0x380u);

	// HLE entry: host frame {guest rbp, return address} directly below the guest stack.
	s[2] = at(4);
	s[3] = r0;
	Chain h;
	CaptureChain(reinterpret_cast<void*>(r0), &s[2], h);
	ASSERT_EQ(h.count, 4u);
	EXPECT_FALSE(h.scanned);
	EXPECT_EQ(h.at[1].va, 0x200u);

	// Win64 layout: the frame address is the bottom of the host frame, 48 bytes below the saved
	// rbp (clang ".seh_setframe rbp, 48"); the return slot is found by value.
	s[40] = 0x1111; // host spill slots
	s[41] = 0x2222;
	s[46] = at(4);  // pushed guest rbp
	s[47] = r0;     // return address; guest rsp at the call = &s[48]
	s[48] = at(50); // guest frame records upward: s[48] -> s[50] -> s[52]
	s[49] = r1;
	s[50] = at(52);
	s[51] = r2;
	s[52] = 0;
	s[53] = r3;
	Chain w;
	CaptureChain(reinterpret_cast<void*>(r0), &s[40], w);
	EXPECT_TRUE(w.scanned) << "rbp s[4] lies below the guest rsp: the walk stops, the scan runs";
	EXPECT_EQ(w.count, 4u);
	s[46] = at(48);
	CaptureChain(reinterpret_cast<void*>(r0), &s[40], w);
	ASSERT_EQ(w.count, 4u);
	EXPECT_FALSE(w.scanned);
	EXPECT_EQ(w.at[1].va, 0x200u);
	EXPECT_EQ(w.at[2].va, 0x300u);

	// A frame pointing below rsp, misaligned, or whose return is not after a call stops the walk.
	s[10] = at(20) + 3;
	CaptureChain(r0, at(0), at(4), c);
	EXPECT_EQ(c.count, 3u);
	EXPECT_FALSE(c.scanned);
	s[10] = at(20);
	UnregisterModule(g.Base());
}

TEST(SvTraceChain, ScanFallback) {
	static FakeGuest g;
	std::memset(g.code, 0x90, sizeof(g.code));
	RegisterModule("chain-scan", g.Base(), sizeof(g.code), true);
	const uint64_t r0 = g.Call(0x100, {0xE8, 0, 0, 0, 0});
	const uint64_t r1 = g.Call(0x200, {0xE8, 0, 0, 0, 0});
	const uint64_t r2 = g.Call(0x300, {0xFF, 0xD2});
	auto*          s  = g.stack;
	std::memset(s, 0, sizeof(g.stack));
	s[1] = g.Base() + 0x150; // into the module but not after a call: ignored
	s[3] = r1;
	s[7] = 0x12345678;       // not a module address
	s[9] = r2;
	Chain c;
	// rbp is a general register here (not a frame): the walk fails, the scan takes over.
	CaptureChain(r0, reinterpret_cast<uint64_t>(&s[0]), 0x42, c);
	EXPECT_TRUE(c.scanned);
	ASSERT_EQ(c.count, 3u);
	EXPECT_EQ(c.at[0].va, 0x100u);
	EXPECT_EQ(c.at[1].va, 0x200u);
	EXPECT_EQ(c.at[2].va, 0x300u);
	UnregisterModule(g.Base());
}

TEST(SvTraceChain, SafeRead) {
	uint64_t value = 0x1122334455667788ull;
	uint64_t out   = 0;
	EXPECT_TRUE(SafeRead(reinterpret_cast<uint64_t>(&value), &out, sizeof(out)));
	EXPECT_EQ(out, value);
	EXPECT_FALSE(SafeRead(0, &out, sizeof(out)));
	EXPECT_FALSE(SafeRead(0x10, &out, sizeof(out)));
	EXPECT_FALSE(SafeRead(~0ull - 4, &out, sizeof(out)));
}

// ---- AGC decode tables (golden) ----

namespace {

std::string Decode(const char* nid, std::initializer_list<uint64_t> args, uint64_t result = 0) {
	const auto* row = Agc::FindRow(nid);
	EXPECT_NE(row, nullptr) << nid;
	Agc::CallInfo info;
	info.args       = args.begin();
	info.argc       = static_cast<uint32_t>(args.size());
	info.result     = result;
	info.has_result = true;
	return Agc::DecodeArgs(row, info);
}

std::string Extra(const char* nid, std::initializer_list<uint64_t> args, uint64_t seq) {
	const auto*   row = Agc::FindRow(nid);
	Agc::CallInfo info;
	info.args = args.begin();
	info.argc = static_cast<uint32_t>(args.size());
	info.seq  = seq;
	Event e(Channel::Agc, row != nullptr ? row->kind : "?");
	Agc::DecodeExtra(row, info, e);
	return Body(e);
}

} // namespace

TEST(SvTraceAgc, TableCoversTitleImports) {
	size_t titled = 0;
	for (size_t i = 0; i < Agc::RowCount(); i++) {
		const auto& row = Agc::RowAt(i);
		titled += row.title_sites != 0 ? 1 : 0;
		std::string_view spec = row.params;
		while (!spec.empty()) {
			const auto comma = spec.find(',');
			const auto item  = spec.substr(0, comma);
			spec.remove_prefix(comma == std::string_view::npos ? spec.size() : comma + 1);
			EXPECT_NE(item.find(':'), std::string_view::npos) << row.fn << " " << row.params;
		}
		EXPECT_NE(row.channels, 0u) << row.fn;
	}
	EXPECT_EQ(titled, 101u); // libSceAgc 78 + libSceAgcDriver 6 + libSceVideoOut 17 (boundary.tsv)
	EXPECT_STREQ(Agc::FindRow("q88lQ+GP5Yk")->fn, "sceAgcDcbDrawIndex");
	EXPECT_STREQ(Agc::FindRow("UglJIZjGssM")->kind, "agc.submit");
	EXPECT_STREQ(Agc::FindRow("W5z4eZrjEas")->kind, "res.register");
	EXPECT_STREQ(Agc::FindRow("f3dg2CSgRKY")->kind, "shader.create");
	EXPECT_STREQ(Agc::FindRow("k-JpyR2dYAM")->fn, "sceAgcAsyncCondExecPatchSetEnd");
}

TEST(SvTraceAgc, GoldenDraws) {
	EXPECT_EQ(Decode("q88lQ+GP5Yk", {0x1000, 6, 0x2000, 0}),
	          R"({"buf":"1000","index_count":6,"index_addr":"2000","modifier":"0"})");
	EXPECT_EQ(Decode("Yw0jKSqop+E", {0x1000, 3, 0x40}), R"({"buf":"1000","index_count":3,"modifier":"40"})");
	EXPECT_EQ(Decode("k3GhuSNmBLU", {0x1000, 120, 68, 1, 0}),
	          R"({"buf":"1000","thread_group_x":120,"thread_group_y":68,"thread_group_z":1,"modifier":"0"})");
	EXPECT_EQ(Decode("YUeqkyT7mEQ", {0x1000, 7, static_cast<uint64_t>(-1), 1, 0x55}),
	          R"({"buf":"1000","video_out_handle":7,"display_buffer_index":-1,"flip_mode":1,"flip_arg":85})");
	EXPECT_EQ(Decode("U46NwOiJpys", {1, 2, 1, 9}), R"({"handle":1,"index":2,"flip_mode":1,"flip_arg":9})");
}

TEST(SvTraceAgc, GoldenRegisters) {
	// ShaderRegister by value: offset in the low word, value in the high word.
	EXPECT_EQ(Decode("LHFXRrlTPD8", {0x1000, (0x12ull << 32u) | 0x200}),
	          R"({"buf":"1000","reg":{"r":"200","n":"DB_DEPTH_CONTROL","v":"12"}})");
	static const Agc::MRegister regs[] = {{0x1b3, 0x2}, {0x7ff, 0x3}};
	EXPECT_EQ(Decode("ZvwO9euwYzc", {0x1000, reinterpret_cast<uint64_t>(regs), 2}),
	          R"({"buf":"1000","regs":[{"r":"1b3","n":"SPI_PS_INPUT_ENA","v":"2"},{"r":"7ff","v":"3"}],"num_regs":2})");
	EXPECT_EQ(Decode("-HOOCn0JY48", {0x1000, 0, 0}), R"({"buf":"1000","regs":[],"num_regs":0})");
	EXPECT_EQ(Decode("-HOOCn0JY48", {0x1000, 0x10, 1}), R"({"buf":"1000","regs":null,"num_regs":1})");
	static const uint32_t values[] = {0xaa, 0xbb};
	EXPECT_EQ(Extra("n2fD4A+pb+g", {0x1000, 0x2, reinterpret_cast<uint64_t>(values), 2}, 0),
	          R"(,"regs":[{"r":"2","n":"SPI_SHADER_USER_DATA_ADDR_LO_PS","v":"aa"},{"r":"3","n":"SPI_SHADER_USER_DATA_ADDR_HI_PS","v":"bb"}])");
	EXPECT_STREQ(Agc::RegName('u', 0x242), "VGT_PRIMITIVE_TYPE");
	EXPECT_EQ(Agc::RegName('c', 0x7ff), nullptr);
}

TEST(SvTraceAgc, GoldenPatchesAndStrings) {
	static uint32_t packet[3] = {0xC0011000u, 0, 0}; // IT_NOP, 3 dwords
	EXPECT_EQ(Decode("K2mciNVxUCE", {reinterpret_cast<uint64_t>(packet)}),
	          "{\"packet\":{\"addr\":\"" + Addr(packet) + R"(","hdr":"c0011000","op":"IT_NOP","dw":3}})");
	static const char marker[] = "Scaleform \"UI\"";
	EXPECT_EQ(Decode("+kSrjIVxKFE", {0x1000, reinterpret_cast<uint64_t>(marker), 0xff}),
	          R"({"buf":"1000","str":"Scaleform \"UI\"","color":"ff"})");
	EXPECT_EQ(Decode("+kSrjIVxKFE", {0x1000, 0, 0}), R"({"buf":"1000","str":null,"color":"0"})");
	EXPECT_EQ(Agc::DecodeArgs(nullptr, Agc::CallInfo {}), R"({"raw":[]})");
}

TEST(SvTraceAgc, GoldenSubmitAndResources) {
	static uint32_t     dcb[16];
	static Agc::MPacket packet {reinterpret_cast<uint64_t>(dcb), 16, 1, {}};
	EXPECT_EQ(Extra("UglJIZjGssM", {reinterpret_cast<uint64_t>(&packet)}, 900),
	          ",\"ranges\":[{\"addr\":\"" + Addr(dcb) + R"(","dw":16,"flags":"1"}])");
	EXPECT_EQ(SubmitForPacket(dcb + 15), 900u);
	static uint32_t* const addrs[] = {dcb, dcb + 8};
	static const uint32_t  sizes[] = {8, 8};
	EXPECT_EQ(Extra("6UzEidRZwkg", {reinterpret_cast<uint64_t>(addrs), reinterpret_cast<uint64_t>(sizes), 2}, 901),
	          ",\"ranges\":[{\"addr\":\"" + Addr(dcb) + "\",\"dw\":8},{\"addr\":\"" + Addr(dcb + 8) + "\",\"dw\":8}]");
	EXPECT_EQ(SubmitForPacket(dcb + 9), 901u);

	static uint32_t owner = 0x51;
	EXPECT_EQ(Extra("X-Nm5KLREeg", {reinterpret_cast<uint64_t>(&owner), reinterpret_cast<uint64_t>("Scaleform")}, 0),
	          R"(,"owner":"Scaleform","handle":"51")");
	static uint32_t handle = 7;
	static uint8_t  memory[64];
	EXPECT_EQ(Extra("W5z4eZrjEas", {reinterpret_cast<uint64_t>(&handle), 0x51, reinterpret_cast<uint64_t>(memory), 64,
	                                reinterpret_cast<uint64_t>("menu RT"), 2, 0},
	                0),
	          ",\"name\":\"menu RT\",\"owner_handle\":\"51\",\"addr\":\"" + Addr(memory) +
	              R"(","size":64,"type":2,"user_data":"0","owner":"Scaleform","handle":"7")");
	EXPECT_EQ(Decode("W5z4eZrjEas", {0, 0x51, 0x9000, 64, reinterpret_cast<uint64_t>("x"), 2, 0}),
	          R"({"resource_handle":"0","owner_handle":81,"memory":"9000","size":64,"name":"x","type":2,"user_data":"0"})");
}

TEST(SvTraceAgc, GoldenVideoOutAndShader) {
	static Agc::MVideoOutBuffers          buffers[2] = {{0xA000, 0, {}}, {0xB000, 0xC000, {}}};
	static Agc::MVideoOutBufferAttribute2 attribute {};
	attribute.width        = 3840;
	attribute.height       = 2160;
	attribute.pitch_in_pixel = 3840;
	attribute.pixel_format = 0x8000000022000000ull;
	EXPECT_EQ(Extra("rKBUtgRrtbk", {1, 0, 0, reinterpret_cast<uint64_t>(buffers), 2,
	                                reinterpret_cast<uint64_t>(&attribute), 0, 0},
	                0),
	          R"(,"buffers":[{"index":0,"data":"a000","metadata":"0"},{"index":1,"data":"b000","metadata":"c000"}],)"
	          R"("attribute":{"w":3840,"h":2160,"pitch":3840,"fmt":"8000000022000000","tiling":0,"aspect":0,"option":"0","dcc":"0","dcc_clear":"0"})");

	static uint8_t          code[8] = {1, 2, 3, 4, 5, 6, 7, 8};
	static Agc::MRegister   sh[2]   = {{0x8, 0x1234}, {0x9, 0}};
	static Agc::MShader     shader {};
	shader.type             = 1;
	shader.shader_size      = sizeof(code);
	shader.sh_registers     = reinterpret_cast<uint64_t>(sh);
	shader.num_sh_registers = 2;
	const auto body = Extra("f3dg2CSgRKY", {0, reinterpret_cast<uint64_t>(&shader), reinterpret_cast<uint64_t>(code)}, 0);
	char hash[24];
	std::snprintf(hash, sizeof(hash), "%016llx", static_cast<unsigned long long>(ContentHash(code, sizeof(code))));
	EXPECT_NE(body.find(R"("stage":"ps","type":1,"code":")" + Addr(code) + R"(","size":8)"), std::string::npos) << body;
	EXPECT_NE(body.find(std::string("\"hash\":\"") + hash + "\""), std::string::npos) << body;
	EXPECT_NE(body.find(R"("sh":[{"r":"8","n":"SPI_SHADER_PGM_LO_PS","v":"1234"},{"r":"9","n":"SPI_SHADER_PGM_HI_PS","v":"0"}],"cx":[])"),
	          std::string::npos)
	    << body;
}

// ---- Writer, control file and C ABI (KYTY_SVTRACE set in main) ----

TEST(SvTraceWriter, InertWithoutCapture) {
	ASSERT_TRUE(Enabled());
	EXPECT_EQ(g_active_channels.load(), 0u);
	EXPECT_EQ(sv_trace_capture_active(0), 0);
	EXPECT_EQ(sv_trace_emit("native.draw", "\"n\":1"), 0u);
	EXPECT_EQ(sv_trace_capture_dir(nullptr, 0), 0u);
	EXPECT_EQ(Event(Channel::Agc, "agc.call").Commit(), 0u); // dropped: no capture, not session
	EXPECT_NE(Event(Channel::Res, "res.register").ToSessionLog().Commit(), 0u);
	Flush();
	EXPECT_NE(Slurp(g_root / "session.jsonl").find("\"k\":\"res.register\""), std::string::npos);
}

TEST(SvTraceWriter, ControlCaptureAndCAbi) {
	OnFlip(-1); // flips are recent: a control-file capture waits for a flip boundary
	const auto before = Captures().size();
	WriteControl("capture 2\nmark hello\n");
	// The poll thread may take the file first; the capture starts at this or the next flip.
	for (int i = 0; i < 3 && sv_trace_capture_active(0) == 0; i++) {
		OnFlip(i);
	}
	ASSERT_EQ(sv_trace_capture_active(static_cast<uint32_t>(Channel::Agc)), 1);
	EXPECT_EQ(sv_trace_capture_active(static_cast<uint32_t>(Channel::Image)), 0);
	char      dir[512];
	const auto len = sv_trace_capture_dir(dir, sizeof(dir));
	ASSERT_GT(len, 0u);
	const std::filesystem::path cap = dir;
	const uint64_t              seq = sv_trace_emit("native.draw", "\"site\":\"5f00\"");
	EXPECT_NE(seq, 0u);
	const uint64_t reserved = ReserveSeq();
	EXPECT_EQ(Event(Channel::Agc, "agc.call").WithSeq(reserved).Commit(), reserved);
	OnFlip(7);
	EXPECT_EQ(sv_trace_capture_active(0), 1);
	OnFlip(8);
	EXPECT_EQ(sv_trace_capture_active(0), 0); // 2 frames
	ASSERT_EQ(Captures().size(), before + 1);
	const auto events = Slurp(cap / "events.jsonl");
	EXPECT_NE(events.find("\"k\":\"native.draw\",\"site\":\"5f00\""), std::string::npos) << events;
	EXPECT_NE(events.find("\"phase\":\"begin\""), std::string::npos);
	EXPECT_NE(events.find("\"phase\":\"end\""), std::string::npos);
	// Every line is one object.
	std::istringstream lines(events);
	std::string        line;
	int                count = 0;
	while (std::getline(lines, line)) {
		EXPECT_EQ(line.front(), '{');
		EXPECT_EQ(line.back(), '}');
		count++;
	}
	EXPECT_GE(count, 6);
	const auto meta = Slurp(cap / "meta.json");
	EXPECT_NE(meta.find("\"status\":\"done\""), std::string::npos) << meta;
	EXPECT_NE(meta.find("\"mode\":\"stock\""), std::string::npos) << meta;
	EXPECT_NE(meta.find("\"channels\":[\"agc\",\"gpu\",\"probe\",\"res\",\"hle\"]"), std::string::npos) << meta;
	EXPECT_NE(meta.find("\"elf_sha256\":"), std::string::npos);
	EXPECT_NE(meta.find("\"modules\":["), std::string::npos);
	// The mark landed in the capture or (if taken before it started) in probes.jsonl.
	Flush();
	EXPECT_TRUE(events.find("hello") != std::string::npos ||
	            Slurp(g_root / "probes.jsonl").find("hello") != std::string::npos);
}

TEST(SvTraceWriter, CaptureAtFlipAndStop) {
	// KYTY_SVTRACE_AT=20 (main): flips up to 20 start exactly one capture there.
	while (FlipIndex() < 20) {
		OnFlip(0);
	}
	EXPECT_EQ(sv_trace_capture_active(0), 0);
	OnFlip(0); // flip 20
	ASSERT_EQ(sv_trace_capture_active(0), 1);
	char dir[512];
	sv_trace_capture_dir(dir, sizeof(dir));
	EXPECT_NE(std::string(dir).find("flip20"), std::string::npos) << dir;
	WriteControl("stop\n");
	for (int i = 0; i < 3 && sv_trace_capture_active(0) == 1; i++) {
		std::this_thread::sleep_for(std::chrono::milliseconds(1200)); // poll thread
	}
	EXPECT_EQ(sv_trace_capture_active(0), 0);
	EXPECT_NE(Slurp(std::filesystem::path(dir) / "meta.json").find("\"status\":\"stopped\""), std::string::npos);
}

TEST(SvTraceWriter, FliplessCapture) {
	std::this_thread::sleep_for(std::chrono::milliseconds(2200)); // no flips for > 2 s
	const auto before = Captures().size();
	WriteControl("capture 1\n");
	for (int i = 0; i < 6 && Captures().size() == before; i++) {
		std::this_thread::sleep_for(std::chrono::milliseconds(500));
	}
	ASSERT_EQ(Captures().size(), before + 1);
	const auto cap = Captures().back();
	EXPECT_NE(cap.filename().string().find("noflip"), std::string::npos);
	for (int i = 0; i < 6 && sv_trace_capture_active(0) == 1; i++) {
		std::this_thread::sleep_for(std::chrono::milliseconds(500));
	}
	EXPECT_EQ(sv_trace_capture_active(0), 0);
	EXPECT_NE(Slurp(cap / "events.jsonl").find("\"phase\":\"tick\""), std::string::npos);
}

// ---- The real thunk (compiled exactly as for Kyty), called from "guest" code in this exe ----

#ifdef _WIN32
extern "C" __declspec(dllimport) void* __stdcall GetModuleHandleW(const wchar_t*);
#endif

namespace {

uint32_t g_fake_cb[16];

extern "C" KYTY_SYSV_ABI uint32_t* FakeDrawIndex(void* buf, uint32_t count, const volatile void* index,
                                                 uint64_t modifier) {
	(void)buf;
	(void)index;
	(void)modifier;
	Agc::NoteAlloc(g_fake_cb, 4); // CommandBuffer::AllocateDW
	g_fake_cb[0] = 0xC0022A00u | count;
	return g_fake_cb;
}

using DrawFn = KYTY_SYSV_ABI uint32_t* (*)(void*, uint32_t, const volatile void*, uint64_t);

[[gnu::noinline]] uint32_t* GuestCaller(DrawFn fn) {
	return fn(reinterpret_cast<void*>(0x1000), 6, reinterpret_cast<const void*>(0x2000), 0);
}

} // namespace

TEST(SvTraceAgcThunk, CallEventChainAndAttribution) {
#ifdef _WIN32
	const auto base   = reinterpret_cast<uint64_t>(GetModuleHandleW(nullptr));
	const auto lfanew = *reinterpret_cast<const uint32_t*>(base + 0x3c);
	const auto size   = *reinterpret_cast<const uint32_t*>(base + lfanew + 24 + 56); // SizeOfImage
	RegisterModule("svtrace_tests.exe", base, size, false);
	const auto fn = reinterpret_cast<DrawFn>(Agc::Install<&FakeDrawIndex, __LINE__>("q88lQ+GP5Yk", "FakeDrawIndex"));
	ASSERT_NE(reinterpret_cast<uint64_t>(fn), reinterpret_cast<uint64_t>(&FakeDrawIndex)); // wrapped
	EXPECT_EQ(GuestCaller(fn), g_fake_cb); // no capture: plain call
	RequestCapture(1);
	OnFlip(0);
	ASSERT_EQ(sv_trace_capture_active(0), 1);
	char dir[512];
	sv_trace_capture_dir(dir, sizeof(dir));
	EXPECT_EQ(GuestCaller(fn), g_fake_cb);
	const uint64_t call = CallForPacket(g_fake_cb + 2);
	EXPECT_NE(call, 0u);
	OnFlip(0);
	ASSERT_EQ(sv_trace_capture_active(0), 0);
	const auto events = Slurp(std::filesystem::path(dir) / "events.jsonl");
	const auto line   = events.substr(events.find("\"k\":\"agc.call\""));
	EXPECT_NE(line.find(R"("fn":"sceAgcDcbDrawIndex","nid":"q88lQ+GP5Yk","ret":{"m":)"), std::string::npos) << line;
	EXPECT_NE(line.find(R"("args":{"buf":"1000","index_count":6,"index_addr":"2000","modifier":"0"})"),
	          std::string::npos)
	    << line;
	EXPECT_NE(line.find("\"cb\":{\"addr\":\"" + Addr(g_fake_cb) + "\",\"dw\":4,\"n\":1}"), std::string::npos) << line;
	EXPECT_NE(line.find("\"result\":\"" + Addr(g_fake_cb) + "\""), std::string::npos) << line;
	EXPECT_NE(events.find("{\"seq\":" + std::to_string(call) + ","), std::string::npos);
	// chain[0] is the return address into GuestCaller, inside the registered module.
	const auto chain = line.find("\"chain\":[{\"m\":");
	EXPECT_NE(chain, std::string::npos) << line;
	UnregisterModule(base);
#endif
}


// ---- HLE import-call tracer (channel hle, svtraceHle.cpp) ----

namespace {

struct HleSeen {
	uint64_t a[6]    = {};
	double   x[8]    = {};
	uint64_t s[2]    = {};
	uint64_t ret     = 0;
	uint64_t real    = 0;
};
HleSeen g_hle_seen;

// Six integer, eight vector and two stack arguments: everything the thunk must pass through.
extern "C" [[gnu::noinline]] __attribute__((sysv_abi)) uint64_t
HleTestTarget(uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5, double x0, double x1,
              double x2, double x3, double x4, double x5, double x6, double x7, uint64_t s0, uint64_t s1) {
	g_hle_seen = HleSeen {{a0, a1, a2, a3, a4, a5}, {x0, x1, x2, x3, x4, x5, x6, x7}, {s0, s1}};
	g_hle_seen.ret  = reinterpret_cast<uint64_t>(__builtin_return_address(0));
	g_hle_seen.real = Hle::RealReturn(g_hle_seen.ret, 0);
	return a0 + a5 + s1;
}

struct HlePair {
	uint64_t lo;
	uint64_t hi;
};
extern "C" [[gnu::noinline]] __attribute__((sysv_abi)) HlePair HleTestPair(uint64_t a) { return {a, ~a}; }
extern "C" [[gnu::noinline]] __attribute__((sysv_abi)) double HleTestDouble(double a, double b) { return a * b; }

using TargetFn = uint64_t(__attribute__((sysv_abi))*)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                                      double, double, double, double, double, double, double, double,
                                                      uint64_t, uint64_t);
using PairFn   = HlePair(__attribute__((sysv_abi))*)(uint64_t);
using DoubleFn = double(__attribute__((sysv_abi))*)(double, double);

uint64_t                 g_nested_thunk = 0;
extern "C" [[gnu::noinline]] __attribute__((sysv_abi)) uint64_t HleTestNested(uint64_t depth) {
	if (depth == 0) {
		return 7;
	}
	return reinterpret_cast<uint64_t(__attribute__((sysv_abi))*)(uint64_t)>(g_nested_thunk)(depth - 1) + 1;
}

std::atomic<int>  g_block_state {0};
extern "C" [[gnu::noinline]] __attribute__((sysv_abi)) uint64_t HleTestBlock(uint64_t a) {
	g_block_state.store(1);
	while (g_block_state.load() != 2) {
		std::this_thread::sleep_for(std::chrono::milliseconds(1));
	}
	return a;
}

// An hle-N.json whose reason is `reason`, else empty.
std::filesystem::path HleDumpWithReason(const std::string& reason) {
	std::error_code ec;
	for (const auto& entry: std::filesystem::directory_iterator(g_root, ec)) {
		const auto name = entry.path().filename().string();
		if (name.rfind("hle-", 0) == 0 && entry.path().extension() == ".json" &&
		    Slurp(entry.path()).find("\"reason\":\"" + reason + "\"") != std::string::npos) {
			return entry.path();
		}
	}
	return {};
}

} // namespace

TEST(SvTraceHle, WrapPolicy) {
	ASSERT_TRUE(Hle::On());
	const auto target = reinterpret_cast<uint64_t>(&HleTestTarget);
	const auto thunk  = Hle::Wrap(target, "AbCdEfGhIjk[libTest][libTest][Func]", "Test::HleTestTarget");
	EXPECT_NE(thunk, target);
	EXPECT_EQ(Hle::Wrap(target, "other", "other"), thunk); // one thunk per target
	EXPECT_EQ(Hle::Unwrap(thunk), target);
	EXPECT_EQ(Hle::Unwrap(target), target);
	// Outside the host image (LLE guest code, JIT stubs): not wrapped.
	static uint8_t heap_like[16];
	auto           outside = std::make_unique<uint8_t[]>(16);
	EXPECT_EQ(Hle::Wrap(reinterpret_cast<uint64_t>(outside.get()), "x", "x"),
	          reinterpret_cast<uint64_t>(outside.get()));
	(void)heap_like;
	EXPECT_EQ(Hle::Wrap(0, "x", "x"), 0u);
	EXPECT_EQ(Hle::RealReturn(0x1234, 0), 0x1234u);
}

TEST(SvTraceHle, ThunkPreservesArgumentsAndResults) {
	ASSERT_TRUE(Hle::On());
	auto* fn = reinterpret_cast<TargetFn>(
	    Hle::Wrap(reinterpret_cast<uint64_t>(&HleTestTarget), "AbCdEfGhIjk[libTest][libTest][Func]", "Test::HleTestTarget"));
	const uint64_t r = fn(1, 2, 3, 0xffff'ffff'ffff'fff4ull, 5, 6, 0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 0x7777, 0x8888);
	EXPECT_EQ(r, 1u + 6u + 0x8888u);
	EXPECT_EQ(g_hle_seen.a[0], 1u);
	EXPECT_EQ(g_hle_seen.a[1], 2u);
	EXPECT_EQ(g_hle_seen.a[2], 3u);
	EXPECT_EQ(g_hle_seen.a[3], 0xffff'ffff'ffff'fff4ull);
	EXPECT_EQ(g_hle_seen.a[4], 5u);
	EXPECT_EQ(g_hle_seen.a[5], 6u);
	for (int i = 0; i < 8; i++) {
		EXPECT_EQ(g_hle_seen.x[i], 0.5 + i) << i;
	}
	EXPECT_EQ(g_hle_seen.s[0], 0x7777u);
	EXPECT_EQ(g_hle_seen.s[1], 0x8888u);
	// The callee sees the exit stub as its return address; RealReturn maps it back to the caller.
	EXPECT_EQ(g_hle_seen.ret, Hle::ExitStub());
	EXPECT_NE(g_hle_seen.real, Hle::ExitStub());
	EXPECT_NE(g_hle_seen.real, 0u);

	auto* pair = reinterpret_cast<PairFn>(
	    Hle::Wrap(reinterpret_cast<uint64_t>(&HleTestPair), "PaIrPaIrPaI[libTest][libTest][Func]", "Test::HleTestPair"));
	const HlePair p = pair(0x1122334455667788ull);
	EXPECT_EQ(p.lo, 0x1122334455667788ull); // rax
	EXPECT_EQ(p.hi, ~0x1122334455667788ull); // rdx
	auto* dbl = reinterpret_cast<DoubleFn>(
	    Hle::Wrap(reinterpret_cast<uint64_t>(&HleTestDouble), "DoUbLeDoUbL[libTest][libTest][Func]", "Test::HleTestDouble"));
	EXPECT_EQ(dbl(1.25, 4.0), 5.0); // xmm0

	g_nested_thunk = Hle::Wrap(reinterpret_cast<uint64_t>(&HleTestNested), "NeStEdNeStE[libTest][libTest][Func]",
	                           "Test::HleTestNested");
	EXPECT_EQ(reinterpret_cast<uint64_t(__attribute__((sysv_abi))*)(uint64_t)>(g_nested_thunk)(20), 27u);
	// Deeper than the 256-entry shadow stack: the excess calls run unwrapped (no exit capture).
	EXPECT_EQ(reinterpret_cast<uint64_t(__attribute__((sysv_abi))*)(uint64_t)>(g_nested_thunk)(300), 307u);
	EXPECT_EQ(Hle::RealReturn(Hle::ExitStub(), 0), Hle::ExitStub()); // nothing in flight here

	std::thread other([fn] { EXPECT_EQ(fn(10, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2), 13u); });
	other.join();
}

TEST(SvTraceHle, DumpShowsInFlightAndEvents) {
	ASSERT_TRUE(Hle::On());
	auto* block = reinterpret_cast<uint64_t(__attribute__((sysv_abi))*)(uint64_t)>(Hle::Wrap(
	    reinterpret_cast<uint64_t>(&HleTestBlock), "BlOcKbLoCkB[libTest][libTest][Func]", "Test::HleTestBlock"));
	g_block_state.store(0);
	std::thread blocked([block] { EXPECT_EQ(block(0xabcdef), 0xabcdefu); });
	while (g_block_state.load() != 1) {
		std::this_thread::sleep_for(std::chrono::milliseconds(1));
	}
	const auto path = Hle::Dump("unit test");
	g_block_state.store(2);
	blocked.join();
	ASSERT_FALSE(path.empty());
	const auto json = Slurp(path);
	EXPECT_NE(json.find("\"format\":\"svtrace-hle-1\""), std::string::npos);
	EXPECT_NE(json.find("\"reason\":\"unit test\""), std::string::npos);
	// The blocked thread is inside HleTestBlock with its argument.
	const auto in_flight = json.find("\"in_flight\":[{\"id\":");
	ASSERT_NE(in_flight, std::string::npos) << json.substr(0, 4000);
	const auto blocked_entry = json.find("\"name\":\"libTest::Test::HleTestBlock\",\"entered_tsc\":");
	EXPECT_NE(blocked_entry, std::string::npos);
	EXPECT_NE(json.find("\"args\":[\"abcdef\",", blocked_entry), std::string::npos);
	// Earlier calls: entry and exit events and per-import counts.
	EXPECT_NE(json.find("\"k\":\"exit\",\"id\":"), std::string::npos);
	EXPECT_NE(json.find("\"k\":\"enter-noexit\""), std::string::npos); // the 300-deep recursion
	EXPECT_NE(json.find("\"nid\":\"AbCdEfGhIjk\",\"library\":\"libTest\",\"module\":\"libTest\""), std::string::npos);
	EXPECT_EQ(json.find("\"calls\":0}"), std::string::npos) << "every wrapped test import was called";

	// Main control file verb and control-hle (polled every 250 ms by the hle thread).
	{
		std::ofstream out(g_root / "control-hle", std::ios::binary);
		out << "# comment\nhle-dump from control-hle\n";
	}
	std::filesystem::path found;
	for (int i = 0; i < 300 && found.empty(); i++) {
		std::this_thread::sleep_for(std::chrono::milliseconds(10));
		found = HleDumpWithReason("from control-hle");
	}
	EXPECT_FALSE(found.empty()) << "control-hle was not taken within 3 s";
	Internal::ApplyControl({Internal::ControlCommand {Internal::ControlCommand::Kind::HleDump, 0, "main control"}},
	                       false);
	EXPECT_FALSE(HleDumpWithReason("main control").empty());
	EXPECT_EQ(sv_trace_hle_dump("abi"), 1);
	EXPECT_FALSE(HleDumpWithReason("abi").empty());
}

int main(int argc, char** argv) {
	g_root = std::filesystem::temp_directory_path() /
	         ("svtrace-tests-" + std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
	std::filesystem::create_directories(g_root);
#ifdef _WIN32
	_putenv_s("KYTY_SVTRACE", g_root.string().c_str());
	_putenv_s("KYTY_SVTRACE_AT", "20");
	_putenv_s("KYTY_SVTRACE_CHANNELS", "agc,gpu,probe,res,hle");
	_putenv_s("KYTY_SVTRACE_MODE", "");
	_putenv_s("SKYLINEVICE_KYTY_PLAN", "");
#else
	setenv("KYTY_SVTRACE", g_root.string().c_str(), 1);
	setenv("KYTY_SVTRACE_AT", "20", 1);
	setenv("KYTY_SVTRACE_CHANNELS", "agc,gpu,probe,res,hle", 1);
#endif
	testing::InitGoogleTest(&argc, argv);
	const int result = RUN_ALL_TESTS();
	std::printf("svtrace test output: %s\n", g_root.string().c_str());
	return result;
}
