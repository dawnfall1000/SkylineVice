// SkylineVice bridge for KytyPS5. See sv_kyty_bridge.h and tools/kyty/README.md.
//
// Plan format (little endian, tools/kyty/export_kyty_plan.py, version 2):
//   "SVKP" u32 version u64 elf_identity_fnv1a64 u64 pe_bias u32 tls_block
//   u32 nsections { u32 rva u32 vsize u32 prot u32 nbytes bytes[nbytes] }
//   u16 n dll[n] u32 nimports { u32 iat_rva u16 n name[n] }
//   u32 ntls { u32 rva }                       // u32 at rva <- TcbGsOffset()
//   u32 nwrites { u64 elf_va u32 n expected[n] mask[n] new[n] }
//   u64 fnv1a64(all preceding bytes)
//
// Dry-run dump (SKYLINEVICE_KYTY_DUMP, read by tools/kyty/verify_kyty_plan.py):
//   "SVKD" u32 version=1 u64 kyty_base u64 pe_base u32 tcb_gs_offset u32 nregions
//   { u32 pe_rva u32 kind u64 size bytes[size] }   kind: 0 ELF PT_LOAD, 1 plan section
//   u32 nimports { u32 iat_rva u64 bound u64 dll_base u64 dll_end }
#include "sv_kyty_bridge.h"

#include "common/abi.h"
#include "common/archive.h"
#include "common/emulatorConfig.h"
#include "common/file.h"
#include "common/logging/log.h"
#include "common/stringUtils.h"
#include "common/virtualMemory.h"
#include "kernel/fileSystem.h"
#include "kernel/memory.h"
#include "kernel/pthread.h"
#include "libs/errno.h"
#include "loader/elf.h"
#include "loader/runtimeLinker.h"
#include "loader/symbolDatabase.h"
#include "trace/svtraceHle.h"

#include <fmt/format.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <memory>
#include <mutex>
#include <new>
#include <optional>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

#if defined(_WIN32)
#include <windows.h>
#endif

namespace Libs::AprShared {
// third_party/KytyPS5/src/libs/libAmpr.cpp (SkylineVice accessor).
bool SkylineViceAprHostFile(uint32_t file_id, std::filesystem::path* path, uint64_t* size);
} // namespace Libs::AprShared

namespace SkylineVice::Kyty {
namespace {

constexpr uint32_t kVersion    = 3;
constexpr uint8_t  kGsOffset   = 1; // mask kind: runtime gs offset byte (Kyty PatchGuestCode)
constexpr uint64_t kPageAlign  = 0x4000;
constexpr uint32_t kHostAbi    = 1; // sv_core::startup_core_win32::KYTY_HOST_ABI
constexpr uint32_t kDumpMagicV = 1;

struct Section {
	uint32_t             rva   = 0;
	uint32_t             vsize = 0;
	uint32_t             prot  = 0;
	std::vector<uint8_t> bytes;
};

struct Import {
	uint32_t    iat_rva = 0;
	std::string name;
};

struct Write {
	uint64_t             elf_va = 0;
	std::vector<uint8_t> expected;
	std::vector<uint8_t> mask;
	std::vector<uint8_t> replacement;
};

struct Plan {
	std::string           path;
	uint64_t              identity  = 0;
	uint64_t              pe_bias   = 0;
	uint32_t              tls_block = 0;
	std::vector<Section>  sections;
	std::string           dll;
	std::vector<Import>   imports;
	std::vector<uint32_t> tls_fixups;
	std::vector<Write>    writes;
	uint64_t              first_rva = UINT64_MAX;
	uint64_t              end_rva   = 0;
};

using NativeUserForPort = int32_t (*)(int32_t);
std::atomic<NativeUserForPort> g_native_user_for_port {nullptr};

#if defined(_WIN32)
using NativeAudioInitialize = KYTY_MS_ABI int32_t (*)();
using NativeAudioShutdown = KYTY_MS_ABI void (*)();
std::atomic<NativeAudioShutdown> g_native_audio_shutdown {nullptr};

using AudioWorkerBody = KYTY_MS_ABI void (*)(void*);
struct AudioWorkerJob {
	AudioWorkerBody body;
	void* arg;
};

void* KYTY_SYSV_ABI RunAudioWorker(void* opaque) {
	std::unique_ptr<AudioWorkerJob> job(static_cast<AudioWorkerJob*>(opaque));
	const auto [body, arg] = *job;
	job.reset();
	body(arg);
	return nullptr;
}

void* KYTY_SYSV_ABI RunAudioShutdown(void* opaque) {
	(*static_cast<NativeAudioShutdown*>(opaque))();
	return nullptr;
}
#endif

std::atomic<uint64_t>  g_pe_base {0};
std::atomic<uint64_t>  g_image_end {0};
std::atomic<uint32_t>  g_tcb_gs_offset {0};
Loader::RuntimeLinker* g_rt = nullptr;

uint64_t Fnv1a64(const uint8_t* data, size_t size, uint64_t h = 0xCBF29CE484222325ull) {
	for (size_t i = 0; i < size; i++) {
		h = (h ^ data[i]) * 0x100000001B3ull;
	}
	return h;
}

void Report(const std::string& text) {
	Log::WriteToConsoleAndLog("SkylineVice: " + text + "\n");
}

#if defined(_WIN32)
// Keep in sync with EXPORTS in installers/av/attach_ps5_native_audio.py.
constexpr std::string_view kNativeAudioExports[] = {
    "skylinevice_native_audio_out_open",
    "skylinevice_native_audio_out_output",
    "skylinevice_native_audio_out_close",
    "skylinevice_native_audio_out_set_volume",
    "skylinevice_native_audio_out_set_mix_level_pad_speaker",
    "skylinevice_native_audio_out2_port_create",
    "skylinevice_native_audio_out2_port_get_state",
    "skylinevice_native_audio_out2_port_set_attributes",
    "skylinevice_native_audio_out2_initialize",
    "skylinevice_native_audio_out2_context_reset_param",
    "skylinevice_native_audio_out2_context_query_memory",
    "skylinevice_native_audio_out2_context_create",
    "skylinevice_native_audio_out2_context_set_attributes",
    "skylinevice_native_audio_out2_user_create",
    "skylinevice_native_audio_out2_set_3d_latency",
    "skylinevice_native_audio_out2_get_speaker_array_memory_size",
    "skylinevice_native_audio_out2_speaker_array_create",
    "skylinevice_native_audio_out2_user_destroy",
    "skylinevice_native_audio_out2_context_destroy",
    "skylinevice_native_audio_out2_speaker_array_destroy",
    "skylinevice_native_audio_out2_context_advance",
    "skylinevice_native_audio_out2_context_push",
    "skylinevice_native_audio_out2_get_speaker_info",
    "skylinevice_native_audio_out2_port_destroy",
    "skylinevice_native_ajm_module_register",
    "skylinevice_native_ajm_module_unregister",
    "skylinevice_native_ajm_instance_create",
    "skylinevice_native_ajm_instance_destroy",
    "skylinevice_native_ajm_batch_job_decode",
    "skylinevice_native_ajm_batch_job_initialize",
    "skylinevice_native_ajm_batch_job_clear_context",
    "skylinevice_native_ajm_batch_job_decode_split",
    "skylinevice_native_ajm_batch_initialize",
    "skylinevice_native_ajm_batch_start",
    "skylinevice_native_ajm_batch_wait",
    "skylinevice_native_ajm_initialize",
    "skylinevice_native_ajm_finalize",
    "skylinevice_native_acm_fft",
    "skylinevice_native_acm_context_create",
    "skylinevice_native_acm_context_destroy",
    "skylinevice_native_acm_batch_wait",
    "skylinevice_native_acm_batch_start_buffers",
    "skylinevice_native_acm_conv_reverb_shared_input",
    "skylinevice_native_avplayer_init_ex",
    "skylinevice_native_avplayer_post_init",
    "skylinevice_native_avplayer_stream_count",
    "skylinevice_native_avplayer_get_stream_info",
    "skylinevice_native_avplayer_enable_stream",
    "skylinevice_native_avplayer_start",
    "skylinevice_native_avplayer_stop",
    "skylinevice_native_avplayer_close",
    "skylinevice_native_avplayer_get_audio_data",
    "skylinevice_native_avplayer_add_source",
    "skylinevice_native_avplayer_is_active",
    "skylinevice_native_avplayer_jump_to_time",
    "skylinevice_native_avplayer_get_video_data_ex",
    "skylinevice_native_avplayer_pause",
    "skylinevice_native_avplayer_resume",
    "skylinevice_native_voice_delete_port",
    "skylinevice_native_voice_start",
    "skylinevice_native_voice_get_bit_rate",
};
static_assert(std::size(kNativeAudioExports) == 61);

bool CheckNativeAudioImports(const Plan& plan) {
	for (const auto name: kNativeAudioExports) {
		if (std::none_of(plan.imports.begin(), plan.imports.end(),
		                 [name](const Import& imp) { return imp.name == name; })) {
			Report(fmt::format("plan lacks native title audio import {}; regenerate the attach plan "
			                   "(no Kyty HLE audio fallback)", name));
			return false;
		}
	}
	return true;
}
#endif

const char* Env(const char* name) {
	const char* value = std::getenv(name);
	return value != nullptr && *value != '\0' ? value : nullptr;
}

bool EnvFlag(const char* name) {
	const char* value = Env(name);
	return value != nullptr && std::string_view(value) == "1";
}

class Reader {
public:
	explicit Reader(const std::vector<uint8_t>& data): m_data(data) {}
	template <typename T>
	bool Get(T* out) {
		if (m_at + sizeof(T) > m_data.size()) {
			return false;
		}
		std::memcpy(out, m_data.data() + m_at, sizeof(T));
		m_at += sizeof(T);
		return true;
	}
	bool Bytes(size_t n, std::vector<uint8_t>* out) {
		if (n > m_data.size() || m_at + n > m_data.size()) {
			return false;
		}
		out->assign(m_data.begin() + static_cast<ptrdiff_t>(m_at),
		            m_data.begin() + static_cast<ptrdiff_t>(m_at + n));
		m_at += n;
		return true;
	}
	bool String(size_t n, std::string* out) {
		std::vector<uint8_t> bytes;
		if (!Bytes(n, &bytes)) {
			return false;
		}
		out->assign(bytes.begin(), bytes.end());
		return true;
	}
	[[nodiscard]] size_t Offset() const { return m_at; }

private:
	const std::vector<uint8_t>& m_data;
	size_t                      m_at = 0;
};

std::optional<Plan> ParsePlan(const std::vector<uint8_t>& data, std::string* error) {
	if (data.size() < 40 || std::memcmp(data.data(), "SVKP", 4) != 0) {
		*error = "not an SVKP plan";
		return std::nullopt;
	}
	uint64_t stored = 0;
	std::memcpy(&stored, data.data() + data.size() - 8, 8);
	if (Fnv1a64(data.data(), data.size() - 8) != stored) {
		*error = "plan checksum mismatch";
		return std::nullopt;
	}
	Reader   r(data);
	uint32_t magic = 0, version = 0, count = 0;
	Plan     plan;
	if (!r.Get(&magic) || !r.Get(&version) || (version != 2 && version != kVersion) || !r.Get(&plan.identity) ||
	    !r.Get(&plan.pe_bias) || !r.Get(&plan.tls_block) || !r.Get(&count)) {
		*error = fmt::format("unsupported plan header (bridge reads version {})", kVersion);
		return std::nullopt;
	}
	for (uint32_t i = 0; i < count; i++) {
		Section  s;
		uint32_t n = 0;
		if (!r.Get(&s.rva) || !r.Get(&s.vsize) || !r.Get(&s.prot) || !r.Get(&n) || n > s.vsize ||
		    !r.Bytes(n, &s.bytes)) {
			*error = "truncated section";
			return std::nullopt;
		}
		plan.first_rva = std::min<uint64_t>(plan.first_rva, s.rva);
		plan.end_rva   = std::max<uint64_t>(plan.end_rva, uint64_t {s.rva} + s.vsize);
		plan.sections.push_back(std::move(s));
	}
	uint16_t dll_len = 0;
	if (!r.Get(&dll_len) || !r.String(dll_len, &plan.dll) || !r.Get(&count)) {
		*error = "truncated import header";
		return std::nullopt;
	}
	for (uint32_t i = 0; i < count; i++) {
		Import   imp;
		uint16_t n = 0;
		if (!r.Get(&imp.iat_rva) || !r.Get(&n) || !r.String(n, &imp.name)) {
			*error = "truncated import";
			return std::nullopt;
		}
		plan.imports.push_back(std::move(imp));
	}
	if (!r.Get(&count)) {
		*error = "truncated TLS fixups";
		return std::nullopt;
	}
	plan.tls_fixups.resize(count);
	for (auto& rva: plan.tls_fixups) {
		if (!r.Get(&rva)) {
			*error = "truncated TLS fixups";
			return std::nullopt;
		}
	}
	if (!r.Get(&count)) {
		*error = "truncated writes";
		return std::nullopt;
	}
	for (uint32_t i = 0; i < count; i++) {
		Write    w;
		uint32_t n = 0;
		if (!r.Get(&w.elf_va) || !r.Get(&n) || !r.Bytes(n, &w.expected) || !r.Bytes(n, &w.mask) ||
		    !r.Bytes(n, &w.replacement)) {
			*error = "truncated write";
			return std::nullopt;
		}
		plan.writes.push_back(std::move(w));
	}
	if (r.Offset() + 8 != data.size()) {
		*error = "trailing plan bytes";
		return std::nullopt;
	}
	if (plan.sections.empty() || plan.imports.empty()) {
		*error = "plan has no sections or no arena imports";
		return std::nullopt;
	}
	return plan;
}

const Plan* LoadedPlan() {
	static const std::optional<Plan> plan = []() -> std::optional<Plan> {
		const char* path = Env("SKYLINEVICE_KYTY_PLAN");
		if (path == nullptr) {
			return std::nullopt;
		}
		std::ifstream file(std::filesystem::u8path(path), std::ios::binary);
		if (!file) {
			Report(std::string("cannot read plan ") + path);
			std::_Exit(3);
		}
		std::vector<uint8_t> data((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
		std::string          error;
		auto                 parsed = ParsePlan(data, &error);
		if (!parsed) {
			Report(std::string("invalid plan ") + path + ": " + error);
			std::_Exit(3);
		}
		parsed->path = path;
		Report(fmt::format("plan {} sections={} imports={} tls={} writes={}", path, parsed->sections.size(),
		                   parsed->imports.size(), parsed->tls_fixups.size(), parsed->writes.size()));
		return parsed;
	}();
	return plan ? &*plan : nullptr;
}

uint64_t AlignUp(uint64_t v, uint64_t a) {
	return (v + a - 1) & ~(a - 1);
}

#if defined(_WIN32)
struct ModuleSpan {
	uint64_t base = 0;
	uint64_t end  = 0;
};

ModuleSpan SpanOf(HMODULE module) {
	const auto  base = reinterpret_cast<uint64_t>(module);
	const auto* dos  = reinterpret_cast<const IMAGE_DOS_HEADER*>(module);
	const auto* nt   = reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
	return {base, base + nt->OptionalHeader.SizeOfImage};
}
#endif

// Re-read the attached image and check it against the plan. Dry-run only.
size_t VerifyAttached(const Plan& plan, const Loader::Program& program, uint64_t pe_base, uint32_t tcb_gs_offset,
                      const std::vector<uint64_t>& bound, uint64_t dll_base, uint64_t dll_end) {
	size_t     bad  = 0;
	const auto base = program.base_vaddr;
	for (const auto& w: plan.writes) {
		auto expected = w.replacement;
		const uint64_t rva_begin = w.elf_va + plan.pe_bias;
		for (const auto rva: plan.tls_fixups) {
			if (rva >= rva_begin && rva + 4 <= rva_begin + expected.size()) {
				std::memcpy(expected.data() + (rva - rva_begin), &tcb_gs_offset, 4);
			}
		}
		if (std::memcmp(reinterpret_cast<const void*>(base + w.elf_va), expected.data(), expected.size()) != 0) {
			if (bad++ < 16) {
				Report(fmt::format("dry-run: write at ELF {:#x} did not stick", w.elf_va));
			}
		}
	}
	// Section bytes, except the IAT slots and TLS operands that were bound at runtime.
	std::vector<std::pair<uint32_t, uint32_t>> runtime;
	for (const auto& imp: plan.imports) {
		runtime.emplace_back(imp.iat_rva, 8);
	}
	for (const auto rva: plan.tls_fixups) {
		runtime.emplace_back(rva, 4);
	}
	for (const auto& s: plan.sections) {
		const auto* live = reinterpret_cast<const uint8_t*>(pe_base + s.rva);
		for (uint32_t i = 0; i < s.vsize; i++) {
			const uint32_t rva      = s.rva + i;
			bool           is_bound = false;
			for (const auto& [lo, n]: runtime) {
				if (rva >= lo && rva < lo + n) {
					is_bound = true;
					break;
				}
			}
			const uint8_t want = i < s.bytes.size() ? s.bytes[i] : 0;
			if (!is_bound && live[i] != want && bad++ < 16) {
				Report(fmt::format("dry-run: section byte at RVA {:#x} is {:02x}, plan {:02x}", rva, live[i], want));
			}
		}
	}
	for (size_t i = 0; i < plan.imports.size(); i++) {
		uint64_t slot = 0;
		std::memcpy(&slot, reinterpret_cast<const void*>(pe_base + plan.imports[i].iat_rva), 8);
		if (slot != bound[i] || slot < dll_base || slot >= dll_end) {
			if (bad++ < 16) {
				Report(fmt::format("dry-run: IAT {:#x} ({}) holds {:#x}", plan.imports[i].iat_rva,
				                   plan.imports[i].name, slot));
			}
		}
	}
	for (const auto rva: plan.tls_fixups) {
		const auto* at   = reinterpret_cast<const uint8_t*>(pe_base + rva);
		uint32_t    slot = 0;
		std::memcpy(&slot, at, 4);
		// mov r64, gs:[disp32] = 65 REX.W 8B modrm(00 reg 100) 25 disp32
		const bool shape = at[-5] == 0x65 && (at[-4] & 0xFB) == 0x48 && at[-3] == 0x8B && (at[-2] & 0xC7) == 0x04 &&
		                   at[-1] == 0x25;
		if (!shape || slot != tcb_gs_offset) {
			if (bad++ < 16) {
				Report(fmt::format("dry-run: TLS fixup at RVA {:#x} is not mov r64,gs:[{:#x}]", rva, tcb_gs_offset));
			}
		}
	}
	return bad;
}

bool WriteDump(const char* path, const Plan& plan, const Loader::Program& program, uint64_t pe_base,
               uint32_t tcb_gs_offset, const std::vector<uint64_t>& bound, uint64_t dll_base, uint64_t dll_end) {
	std::ofstream out(std::filesystem::u8path(path), std::ios::binary);
	if (!out) {
		return false;
	}
	auto put = [&](const auto& v) { out.write(reinterpret_cast<const char*>(&v), sizeof(v)); };
	struct Region {
		uint32_t rva;
		uint32_t kind;
		uint64_t addr;
		uint64_t size;
	};
	std::vector<Region> regions;
	const auto*         ehdr = program.elf->GetEhdr();
	const auto*         phdr = program.elf->GetPhdr();
	for (int i = 0; i < ehdr->e_phnum; i++) {
		if (phdr[i].p_type == 1 /* PT_LOAD */ && phdr[i].p_filesz != 0 && phdr[i].p_flags != 0) {
			regions.push_back({static_cast<uint32_t>(phdr[i].p_vaddr + plan.pe_bias), 0,
			                   program.base_vaddr + phdr[i].p_vaddr, phdr[i].p_filesz});
		}
	}
	for (const auto& s: plan.sections) {
		regions.push_back({s.rva, 1, pe_base + s.rva, s.vsize});
	}
	out.write("SVKD", 4);
	put(kDumpMagicV);
	put(program.base_vaddr);
	put(pe_base);
	put(tcb_gs_offset);
	put(static_cast<uint32_t>(regions.size()));
	for (const auto& r: regions) {
		put(r.rva);
		put(r.kind);
		put(r.size);
		out.write(reinterpret_cast<const char*>(r.addr), static_cast<std::streamsize>(r.size));
	}
	put(static_cast<uint32_t>(plan.imports.size()));
	for (size_t i = 0; i < plan.imports.size(); i++) {
		put(plan.imports[i].iat_rva);
		put(bound[i]);
		put(dll_base);
		put(dll_end);
	}
	return static_cast<bool>(out);
}

// ---- KytyPS5 counterparts of the AnyPS5 provider bridges the arena DLL uses ----

// libc.prx skylinevice_fixed_host_arena_nid_no_patch (tools/title-startup/fixed-host-arena-anyps5.cpp):
// claim or release an exact, 64 KiB aligned range through Kyty's guest memory owner.
extern "C" uint32_t SvFixedHostArena(void* base, size_t bytes, bool release) noexcept {
	constexpr uint64_t granule = 0x10000;
	const auto         addr    = reinterpret_cast<uint64_t>(base);
	if (addr == 0 || bytes == 0 || (addr & (granule - 1)) != 0 || (bytes & (granule - 1)) != 0) {
		return 1; // invalid_range
	}
	if (release) {
		return Libs::LibKernel::Memory::FreeGuestMemory(addr, bytes) ? 0 : 4; // reset_failed
	}
	const auto got = Libs::LibKernel::Memory::AllocateRuntimeMemory(
	    addr, bytes, Common::VirtualMemory::Mode::ReadWrite, "SkylineVice fixed host arena", true);
	if (got != addr) {
		Report(fmt::format("fixed host arena claim {:#x}+{:#x} refused by Kyty's memory owner", addr, bytes));
		return 2; // claim_failed
	}
	return 0;
}

#if defined(_WIN32)
// libkernel.prx skylinevice_open_registered_apr_backing_nid_no_patch
// (tools/title-startup/apr-physical-backing-anyps5.patch): a fresh overlapped
// handle on the loose host file behind a registered APR id, length-checked.
extern "C" HANDLE SvOpenRegisteredAprBacking(uint32_t id, uint64_t expected_size) noexcept {
	std::filesystem::path path;
	uint64_t              size = 0;
	if (!Libs::AprShared::SkylineViceAprHostFile(id, &path, &size) || size != expected_size) {
		return nullptr;
	}
	HANDLE handle = CreateFileW(path.wstring().c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
	                            FILE_FLAG_OVERLAPPED, nullptr);
	if (handle == INVALID_HANDLE_VALUE) {
		return nullptr;
	}
	LARGE_INTEGER actual {};
	if (GetFileType(handle) == FILE_TYPE_DISK && GetFileSizeEx(handle, &actual) && actual.QuadPart >= 0 &&
	    static_cast<uint64_t>(actual.QuadPart) == expected_size) {
		return handle;
	}
	CloseHandle(handle);
	return nullptr;
}

// skylinevice_open_registered_apr_backing_range_nid_no_patch: like SvOpenRegisteredAprBacking,
// but also serves an APR id whose backing is a member of a mounted .pkg, when sv-pkgfs reports it
// stored raw and contiguous there: the handle is then a fresh overlapped handle on the package
// itself and *base_offset is the member's absolute offset in it (0 for a loose host file). Read
// member byte X at package offset *base_offset + X. Compressed members return null (the caller
// keeps the archive fallback).
extern "C" HANDLE SvOpenRegisteredAprBackingRange(uint32_t id, uint64_t expected_size, uint64_t* base_offset) noexcept {
	if (base_offset == nullptr) {
		return nullptr;
	}
	*base_offset = 0;
	std::filesystem::path path;
	uint64_t              size = 0;
	if (!Libs::AprShared::SkylineViceAprHostFile(id, &path, &size) || size != expected_size) {
		return nullptr;
	}
	if (!Common::IsArchivePath(path)) {
		return SvOpenRegisteredAprBacking(id, expected_size);
	}
	std::filesystem::path archive;
	uint64_t              offset = 0;
	uint64_t              length = 0;
	if (!Common::GetArchiveMemberHostRange(path, &archive, &offset, &length) || length != expected_size) {
		return nullptr;
	}
	HANDLE handle = CreateFileW(archive.wstring().c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
	                            FILE_FLAG_OVERLAPPED, nullptr);
	if (handle == INVALID_HANDLE_VALUE) {
		return nullptr;
	}
	LARGE_INTEGER actual {};
	if (GetFileType(handle) == FILE_TYPE_DISK && GetFileSizeEx(handle, &actual) && actual.QuadPart >= 0 &&
	    offset + length >= offset && offset + length <= static_cast<uint64_t>(actual.QuadPart)) {
		*base_offset = offset;
		return handle;
	}
	CloseHandle(handle);
	return nullptr;
}
#endif

#if defined(_WIN32)
// r152 native AMPR provider (crates/sv-stream-bridge/src/ampr_provider.rs): file identity, size
// and package storage stay with Kyty. skylinevice_apr_file_size_nid_no_patch: size of a registered
// APR id (1 known, 0 unknown). The arena then opens a raw overlapped range through
// skylinevice_open_registered_apr_backing_range_nid_no_patch.
extern "C" uint32_t SvAprFileSize(uint32_t id, uint64_t* size) noexcept {
	std::filesystem::path path;
	uint64_t              bytes = 0;
	if (size == nullptr || !Libs::AprShared::SkylineViceAprHostFile(id, &path, &bytes)) {
		return 0;
	}
	*size = bytes;
	return 1;
}

// skylinevice_read_apr_file_nid_no_patch: synchronous read through Kyty's file layer (package
// members that are not stored raw). Reference semantics (libAmpr ReadHostFileToGuest): an offset at
// or past the end reads nothing, a short tail reads the prefix, both return 0.
extern "C" int32_t SvReadAprFile(uint32_t id, uint64_t offset, void* destination, uint64_t size,
                                 uint64_t* read) noexcept {
	constexpr int32_t kEnoent = -2147352574; // 0x80020002
	constexpr int32_t kEinval = -2147352554; // 0x80020016
	if (read == nullptr || (destination == nullptr && size != 0)) {
		return kEinval;
	}
	*read = 0;
	std::filesystem::path path;
	uint64_t              bytes = 0;
	if (!Libs::AprShared::SkylineViceAprHostFile(id, &path, &bytes)) {
		return kEnoent;
	}
	Common::File file;
	if (!file.Open(path, Common::File::Mode::Read)) {
		return kEnoent;
	}
	const uint64_t file_size = file.Size();
	if (offset >= file_size || size == 0) {
		file.Close();
		return 0;
	}
	if (!file.Seek(offset)) {
		file.Close();
		return kEinval;
	}
	const uint64_t readable = std::min<uint64_t>(size, file_size - offset);
	while (*read < readable) {
		const auto request = static_cast<uint32_t>(std::min<uint64_t>(4u * 1024u * 1024u, readable - *read));
		uint32_t   got     = 0;
		file.Read(static_cast<uint8_t*>(destination) + *read, request, &got);
		if (got == 0) {
			break;
		}
		*read += got;
	}
	file.Close();
	return 0;
}

// The title's libSceAmpr and libkernel APR-execution imports the arena serves natively. Their
// PLT entries are retargeted by the plan (installers/stream/attach_ps5_native_ampr.py); the GOT
// slots Kyty bound are rebound to this trap so Kyty's libAmpr never runs for the title.
constexpr const char* kNativeAmprNids[] = {
    "8aI7R7WaOlc", "GuchCTefuZw", "baQO9ez2gL4", "N-FSPA4S3nI", "RPCAhx-aabE", "GnxKOHEawhk",
    "cQb8Zr8Q0Y0", "j0+3uJMxYJY", "jK+yuYCI7MA", "a8uLzYY--tM", "Qs1xtplKo0U", "mQ16-QdKv7k",
    "EDq5bqCqYpA", "pvUFDOHilnE", "ZJCgt+aPHAU", "d3lKWPM6odc", "3A2X6OCHtnA", "wkQR9+xTFKY",
    "Q07J7XpvhrU", "lwS-7y3jcBI", "eE4Szl8sil8", "ASoW5WE-UPo", "rqwFKI4PAiM",
};

extern "C" KYTY_SYSV_ABI void SvKytyAmprTrap() {
	const auto caller = reinterpret_cast<uint64_t>(__builtin_return_address(0));
	Report(fmt::format("trap: a title libSceAmpr/APR import reached Kyty's binding (caller {:#x}); the "
	                   "native AMPR provider owns these imports and the plan must retarget their PLT entries",
	                   caller));
	std::fflush(nullptr);
	std::_Exit(87);
}
#endif

struct ProviderEntry {
	const char* module;
	const char* name;
	const void* (*resolve)(const char* name);
};

const void* ResolveHleNid(const char* nid) {
	auto* rt = g_rt;
	if (rt == nullptr) {
		return nullptr;
	}
	for (auto type: {Loader::SymbolType::Func, Loader::SymbolType::Object, Loader::SymbolType::NoType}) {
		if (const auto* record = rt->Symbols()->FindByNid(nid, type); record != nullptr) {
			return reinterpret_cast<const void*>(record->vaddr);
		}
	}
	return nullptr;
}

// Every AnyPS5 provider lookup the arena DLL makes (rg provider_export crates/).
// Title-facing NIDs resolve to Kyty HLE (sysv64, same contract as the AnyPS5
// export); SkylineVice host bridges map to the functions above; desktop
// keyboard/mouse/IME publishers have no Kyty counterpart and stay null, which
// the arena treats as "provider absent".
constexpr ProviderEntry kProviders[] = {
    {"libSceAppContent.prx", "99b82IKXpH4", ResolveHleNid}, // sceAppContentAppParamGetInt
    {"libkernel.prx", "uWyW3v98sU4", ResolveHleNid},        // sceKernelCheckReachability
    {"libc.prx", "skylinevice_fixed_host_arena_nid_no_patch",
     [](const char*) { return reinterpret_cast<const void*>(&SvFixedHostArena); }},
#if defined(_WIN32)
    {"libkernel.prx", "skylinevice_open_registered_apr_backing_nid_no_patch",
     [](const char*) { return reinterpret_cast<const void*>(&SvOpenRegisteredAprBacking); }},
    {"libkernel.prx", "skylinevice_open_registered_apr_backing_range_nid_no_patch",
     [](const char*) { return reinterpret_cast<const void*>(&SvOpenRegisteredAprBackingRange); }},
    {"libkernel.prx", "skylinevice_apr_file_size_nid_no_patch",
     [](const char*) { return reinterpret_cast<const void*>(&SvAprFileSize); }},
    {"libkernel.prx", "skylinevice_read_apr_file_nid_no_patch",
     [](const char*) { return reinterpret_cast<const void*>(&SvReadAprFile); }},
    {"libkernel.prx", "9BcDykPmo1I", ResolveHleNid}, // __error (native AMPR provider errno)
#endif
};

void PublishLayout(const Plan& plan, const Loader::Program& program, uint64_t pe_base, uint64_t map_end);

#if defined(_WIN32)
// r152: rebind the main ELF's GOT slots of the natively served AMPR NIDs to SvKytyAmprTrap.
size_t RebindNativeAmprSlots(const Loader::Program& program) {
	const auto* info = program.dynamic_info.get();
	if (info == nullptr || info->jmprela_table == nullptr || info->symbol_table == nullptr ||
	    info->str_table == nullptr) {
		return 0;
	}
	const uint64_t trap  = reinterpret_cast<uint64_t>(&SvKytyAmprTrap);
	size_t         bound = 0;
	const size_t   count = info->jmprela_table_size / sizeof(Loader::Elf64_Rela);
	for (size_t i = 0; i < count; i++) {
		const auto&      rela = info->jmprela_table[i];
		const auto*      sym  = &info->symbol_table[rela.GetSymbol()];
		std::string_view name(info->str_table + sym->st_name);
		const auto       nid = name.substr(0, name.find('#'));
		if (std::any_of(std::begin(kNativeAmprNids), std::end(kNativeAmprNids),
		                [&](const char* served) { return nid == served; })) {
			std::memcpy(reinterpret_cast<void*>(program.base_vaddr + rela.r_offset), &trap, 8);
			bound++;
		}
	}
	return bound;
}
#endif

#if defined(_WIN32)
// Dry-run census of the main ELF's PLT bindings after RelocateAll: Kyty HLE (inside the emulator
// image), LLE (a loaded guest module such as libc.prx), or Kyty's unresolved-import thunk.
// Writes `<dump>.imports.tsv` (status, nid#lib#module) when a dump path is given.
void ImportCensus(Loader::RuntimeLinker* rt, const Loader::Program& program, const char* dump) {
	const auto* info = program.dynamic_info.get();
	if (info == nullptr || info->jmprela_table == nullptr || info->symbol_table == nullptr) {
		Report("dry-run: no PLT relocations to census");
		return;
	}
	const auto host = SpanOf(GetModuleHandleW(nullptr));
	size_t     hle = 0, lle = 0, unresolved = 0;
	std::string tsv = "status\tslot_elf\tsymbol\n";
	std::vector<std::string> missing;
	const size_t count = info->jmprela_table_size / sizeof(Loader::Elf64_Rela);
	for (size_t i = 0; i < count; i++) {
		const auto& rela   = info->jmprela_table[i];
		const auto* sym    = &info->symbol_table[rela.GetSymbol()];
		const char* name   = info->str_table != nullptr ? info->str_table + sym->st_name : "?";
		uint64_t    target = 0;
		std::memcpy(&target, reinterpret_cast<const void*>(program.base_vaddr + rela.r_offset), 8);
		target             = SvTrace::Hle::Unwrap(target); // svtrace hle thunk -> the HLE function
		const char* status = "unresolved";
		if (target >= host.base && target < host.end) {
			status = "hle";
			hle++;
		} else if (rt->FindProgramByAddr(target) != nullptr) {
			status = "lle";
			lle++;
		} else {
			unresolved++;
			if (missing.size() < 12) {
				missing.emplace_back(name);
			}
		}
		tsv += fmt::format("{}\t{:#x}\t{}\n", status, rela.r_offset, name);
	}
	std::string first;
	for (const auto& m: missing) {
		first += (first.empty() ? "" : ", ") + m;
	}
	Report(fmt::format("dry-run: main ELF PLT slots {}: {} Kyty HLE, {} LLE (title PRXs), {} unresolved thunk{}{}",
	                   count, hle, lle, unresolved, unresolved != 0 ? ": " : "", first));
	if (dump != nullptr) {
		std::ofstream out(std::filesystem::u8path(std::string(dump) + ".imports.tsv"), std::ios::binary);
		out << tsv;
	}
}
#endif

} // namespace

bool Active() {
	return LoadedPlan() != nullptr;
}

bool NativeInputLoginState(int player, bool* logged_in) {
	const auto user_for_port = g_native_user_for_port.load();
	if (user_for_port == nullptr || player < 0 || player >= Config::MAX_PLAYERS) {
		return false;
	}
	*logged_in = user_for_port(player) >= 0;
	return true;
}

bool OverlapsPlanWrite(uint64_t elf_va, uint64_t size) {
	const auto* plan = LoadedPlan();
	if (!plan || !size) return false;
	const auto overlaps = [=](uint64_t start, uint64_t length) {
		return length != 0 && (start <= elf_va ? elf_va - start < length : start - elf_va < size);
	};
	for (const auto& w: plan->writes) {
		if (overlaps(w.elf_va, w.replacement.size())) return true;
	}
	for (const auto rva: plan->tls_fixups) {
		if (rva >= plan->pe_bias && overlaps(rva - plan->pe_bias, 4)) return true;
	}
	return false;
}

bool ExternalPresenter() {
	static const bool external = [] {
		if (!Active()) {
			return false;
		}
		const char* presenter = Env("SKYLINEVICE_KYTY_PRESENTER");
		const bool  kyty      = presenter != nullptr && std::string_view(presenter) == "kyty";
		Report(kyty ? "Kyty presenter kept (SKYLINEVICE_KYTY_PRESENTER=kyty; diagnostic only)"
		            : "external presenter: skylinevice_arena.dll owns window, swapchain and pad input; "
		              "Kyty window/VideoOut/GPU/SDL input are disabled");
		return !kyty;
	}();
	return external;
}

void ParkHostMainThread() {
	Report("host main thread parked (the title's main thread pumps the arena's SDL window)");
	for (;;) {
		std::this_thread::sleep_for(std::chrono::hours(24));
	}
}

void ExternalPresenterTrap(const char* what) {
	Report(fmt::format("trap: Kyty {} reached while the arena owns presentation. Its engine producer needs a "
	                   "native owner (or run with SKYLINEVICE_KYTY_PRESENTER=kyty to diagnose).",
	                   what));
	std::fflush(nullptr);
	std::_Exit(86);
}

uint64_t MainProgramMapSize(uint64_t reserved_end) {
	const auto* plan = LoadedPlan();
	if (plan == nullptr) {
		return 0;
	}
	if (plan->first_rva < plan->pe_bias || plan->first_rva - plan->pe_bias < reserved_end) {
		Report(fmt::format("plan sections start at base+{:#x}, inside Kyty's image/trampolines (end {:#x})",
		                   plan->first_rva - plan->pe_bias, reserved_end));
		std::_Exit(3);
	}
	return AlignUp(plan->end_rva - plan->pe_bias, kPageAlign);
}

bool AttachMainProgram(Loader::RuntimeLinker* rt, Loader::Program* program, uint32_t tcb_gs_offset) {
	const auto* plan = LoadedPlan();
	if (plan == nullptr) {
		Report("no attach plan: title audio is unavailable (Kyty audio HLE is disabled)");
		return true;
	}
#if !defined(_WIN32)
	Report("the arena DLL attachment is Windows-only");
	return false;
#else
	const bool dry_run = EnvFlag("SKYLINEVICE_KYTY_DRY_RUN");
	if (program == nullptr || program->elf == nullptr || program->elf->IsShared()) {
		Report("no main program to attach");
		return false;
	}
	const auto* ehdr     = program->elf->GetEhdr();
	const auto* phdr     = program->elf->GetPhdr();
	uint64_t    identity = Fnv1a64(reinterpret_cast<const uint8_t*>(ehdr), sizeof(*ehdr));
	identity = Fnv1a64(reinterpret_cast<const uint8_t*>(phdr), sizeof(*phdr) * ehdr->e_phnum, identity);
	if (identity != plan->identity) {
		Report(fmt::format("ELF identity {:016x} != plan {:016x}; load the retail ELF the plan was exported from",
		                   identity, plan->identity));
		return false;
	}
	if (!CheckNativeAudioImports(*plan)) {
		return false;
	}
	if (program->instruction_trampoline_size != 0) {
		Report("Kyty guest instruction patches are enabled (--redzone/--amd-cpu/--guest-tsc); they rewrite the "
		       "text the plan verifies. Run without them.");
		return false;
	}
	if (program->tls.image_size != plan->tls_block) {
		Report(fmt::format("Kyty static TLS block {:#x} != plan {:#x}; the .svtext TLS lowering would be wrong",
		                   program->tls.image_size, plan->tls_block));
		return false;
	}

	const uint64_t base    = program->base_vaddr;
	const uint64_t pe_base = base - plan->pe_bias;
	const uint64_t map_end = base + program->mapped_size;
	auto           in_map  = [&](uint64_t rva, uint64_t size) {
        const uint64_t at = pe_base + rva;
        return at >= base && at + size <= map_end;
	};

	// 1. Verify every checked write against the Kyty-mapped bytes before touching anything.
	size_t mismatches = 0;
	for (const auto& w: plan->writes) {
		if (w.elf_va + w.replacement.size() > program->base_size) {
			Report(fmt::format("write at ELF {:#x} is outside the image", w.elf_va));
			return false;
		}
		const auto* live = reinterpret_cast<const uint8_t*>(base + w.elf_va);
		for (size_t i = 0; i < w.expected.size(); i++) {
			if (w.mask[i] == kGsOffset) {
				// The four masked bytes hold TcbGsOffset() after Kyty's fs:[0] rewrite.
				if (i + 4 <= w.expected.size() && (i == 0 || w.mask[i - 1] != kGsOffset)) {
					uint32_t slot = 0;
					std::memcpy(&slot, live + i, 4);
					if (slot != tcb_gs_offset && mismatches++ < 16) {
						Report(fmt::format("ELF {:#x}+{:#x}: gs operand {:#x}, expected TcbGsOffset {:#x}", w.elf_va,
						                   i, slot, tcb_gs_offset));
					}
				}
				continue;
			}
			if (live[i] != w.expected[i] && mismatches++ < 16) {
				Report(fmt::format("ELF {:#x}+{:#x}: live {:02x} expected {:02x}", w.elf_va, i, live[i],
				                   w.expected[i]));
			}
		}
	}
	if (mismatches != 0) {
		Report(fmt::format("{} byte(s) differ from the plan; refusing to attach", mismatches));
		return false;
	}

	// The resolver's symbol sidecar follows the plan, not the separately located arena DLL.
	auto symbol_path = std::filesystem::u8path(plan->path);
	symbol_path.replace_extension(".svsym");
	std::error_code symbol_error;
	if (!std::filesystem::is_regular_file(symbol_path, symbol_error) ||
	    !SetEnvironmentVariableW(L"SKYLINEVICE_RUNTIME_SYMBOLS", symbol_path.c_str())) {
		Report(fmt::format("cannot select arena symbol sidecar {}", symbol_path.string()));
		return false;
	}

	// 2. Load the arena DLL before any write so a missing export leaves the image stock.
	const char*  dll_env = Env("SKYLINEVICE_KYTY_ARENA");
	std::wstring dll =
	    dll_env != nullptr ? std::filesystem::u8path(dll_env).wstring() : std::filesystem::u8path(plan->dll).wstring();
	g_pe_base.store(pe_base);
	g_image_end.store(map_end);
	g_tcb_gs_offset.store(tcb_gs_offset);
	g_rt = rt;
	HMODULE arena =
	    LoadLibraryExW(dll.c_str(), nullptr, std::filesystem::path(dll).is_absolute() ? LOAD_WITH_ALTERED_SEARCH_PATH : 0);
	if (arena == nullptr) {
		Report(fmt::format("LoadLibrary({}) failed: {}", std::filesystem::path(dll).string(), GetLastError()));
		return false;
	}
	const auto audio_initialize = reinterpret_cast<NativeAudioInitialize>(
	    GetProcAddress(arena, "skylinevice_native_audio_initialize"));
	const auto audio_shutdown = reinterpret_cast<NativeAudioShutdown>(
	    GetProcAddress(arena, "skylinevice_native_audio_shutdown"));
	if (audio_initialize == nullptr || audio_shutdown == nullptr) {
		Report("arena native audio lifecycle exports missing; refusing to attach");
		return false;
	}
	const auto            span = SpanOf(arena);
	std::vector<uint64_t> bound(plan->imports.size());
	size_t                missing = 0;
	for (size_t i = 0; i < plan->imports.size(); i++) {
		const auto& imp = plan->imports[i];
		auto*       fn  = GetProcAddress(arena, imp.name.c_str());
		if (fn == nullptr || !in_map(imp.iat_rva, 8)) {
			if (missing++ < 16) {
				Report(fmt::format("arena export {} missing or IAT slot {:#x} unmapped", imp.name, imp.iat_rva));
			}
			continue;
		}
		bound[i] = reinterpret_cast<uint64_t>(fn);
	}
	if (missing != 0) {
		Report(fmt::format("{} arena import(s) unresolved; refusing to attach", missing));
		return false;
	}
	for (const auto& s: plan->sections) {
		if (!in_map(s.rva, s.vsize)) {
			Report(fmt::format("section {:#x}+{:#x} outside the program mapping", s.rva, s.vsize));
			return false;
		}
	}
	for (const auto rva: plan->tls_fixups) {
		if (!in_map(rva - 5, 9)) {
			Report(fmt::format("TLS fixup {:#x} outside the program mapping", rva));
			return false;
		}
	}

	// Native Pad/UserService share Kyty's immutable configured player IDs. Do
	// this before any write; an old arena without the binding must not boot.
	NativeUserForPort native_user_for_port = nullptr;
	if (std::any_of(plan->imports.begin(), plan->imports.end(), [](const Import& imp) {
		    return imp.name.starts_with("sv_input_pad_") || imp.name.starts_with("sv_input_user_");
	    })) {
		using BindUsers = int32_t (*)(int32_t, int32_t, int32_t, int32_t);
		static_assert(Config::MAX_PLAYERS == 4);
		const auto bind = reinterpret_cast<BindUsers>(GetProcAddress(arena, "sv_input_bind_kyty_users"));
		const auto lookup = reinterpret_cast<NativeUserForPort>(GetProcAddress(arena, "sv_input_user_for_port"));
		if (bind == nullptr || lookup == nullptr ||
		    bind(Config::GetPlayerUserId(0), Config::GetPlayerUserId(1), Config::GetPlayerUserId(2),
		         Config::GetPlayerUserId(3)) != 1) {
			Report("arena native input rejected Kyty's player IDs; refusing to attach");
			return false;
		}
		native_user_for_port = lookup;
	}

	// 3. Copy .svboot/.svtext to pe_base + rva and bind the IAT.
	for (const auto& s: plan->sections) {
		auto* dst = reinterpret_cast<uint8_t*>(pe_base + s.rva);
		std::memcpy(dst, s.bytes.data(), s.bytes.size());
		std::memset(dst + s.bytes.size(), 0, s.vsize - s.bytes.size());
	}
	for (size_t i = 0; i < plan->imports.size(); i++) {
		std::memcpy(reinterpret_cast<void*>(pe_base + plan->imports[i].iat_rva), &bound[i], 8);
	}
	for (const auto& s: plan->sections) {
		Common::VirtualMemory::FlushInstructionCache(pe_base + s.rva, s.vsize);
	}
	// 3b. r152: the arena's native AMPR provider owns the title's libSceAmpr imports.
	if (std::any_of(plan->imports.begin(), plan->imports.end(), [](const Import& imp) {
		    return imp.name.starts_with("skylinevice_ampr_");
	    })) {
		const size_t trapped = RebindNativeAmprSlots(*program);
		Report(fmt::format("native AMPR provider: {} of {} Kyty libSceAmpr/APR GOT slots rebound to the trap",
		                   trapped, std::size(kNativeAmprNids)));
	}

	// 4. Apply the text writes (Kyty keeps executable program pages host-writable).
	uint64_t bytes = 0;
	for (const auto& w: plan->writes) {
		std::memcpy(reinterpret_cast<void*>(base + w.elf_va), w.replacement.data(), w.replacement.size());
		Common::VirtualMemory::FlushInstructionCache(base + w.elf_va, w.replacement.size());
		bytes += w.replacement.size();
	}
	// 5. Bind TLS operands after both section copies and checked text writes.
	for (const auto rva: plan->tls_fixups) {
		std::memcpy(reinterpret_cast<void*>(pe_base + rva), &tcb_gs_offset, 4);
		Common::VirtualMemory::FlushInstructionCache(pe_base + rva, 4);
	}
	PublishLayout(*plan, *program, pe_base, map_end);
	Report(fmt::format("attached {} at base {:#x} (pe base {:#x}, map end {:#x}, tcb gs {:#x}): {} imports, {} TLS "
	                   "fixups, {} writes / {} bytes",
	                   std::filesystem::path(dll).filename().string(), base, pe_base, map_end, tcb_gs_offset,
	                   plan->imports.size(), plan->tls_fixups.size(), plan->writes.size(), bytes));

	if (dry_run) {
		size_t bad = VerifyAttached(*plan, *program, pe_base, tcb_gs_offset, bound, span.base, span.end);
		// The title's own PRXs replace 185 libc/NpCppWebApi imports Kyty has no HLE for; libc.prx is
		// loaded by Execute before this hook, NpCppWebApi on sceSysmoduleLoadModule(0x0115).
		for (const char* prx: {"/app0/sce_module/libc.prx", "/app0/sce_module/libSceNpCppWebApi.prx"}) {
			const auto host = Libs::LibKernel::FileSystem::GetRealFilename(prx);
			const auto* lle = rt->FindProgramByFileName(host);
			// Archive members (/app0 mounted from a .pkg) are not host files.
			const bool  present = Common::File::IsFileExisting(host);
			Report(fmt::format("dry-run: {}{} {}", prx, Common::IsArchivePath(host) ? " (package)" : "",
			                   lle != nullptr ? fmt::format("LLE-loaded at {:#x}", lle->base_vaddr)
			                   : present      ? std::string("present (loaded on demand)")
			                                  : std::string("MISSING")));
			if (!present || (lle == nullptr && std::string_view(prx).ends_with("libc.prx"))) {
				bad++;
			}
		}
		ImportCensus(rt, *program, Env("SKYLINEVICE_KYTY_DUMP"));
		if (const char* dump = Env("SKYLINEVICE_KYTY_DUMP"); dump != nullptr) {
			const bool ok = WriteDump(dump, *plan, *program, pe_base, tcb_gs_offset, bound, span.base, span.end);
			Report(fmt::format("dry-run: dump {} {}", dump, ok ? "written" : "FAILED"));
		}
		Report(fmt::format("dry-run {}: {} writes, {} sections, {} imports bound into {:#x}..{:#x}, {} TLS fixups; "
		                   "{} verification failure(s). No title code ran.",
		                   bad == 0 ? "PASS" : "FAIL", plan->writes.size(), plan->sections.size(),
		                   plan->imports.size(), span.base, span.end, plan->tls_fixups.size(), bad));
		std::fflush(nullptr);
		std::_Exit(bad == 0 ? 0 : 1);
	}
	// The image is attached and the loader lock is no longer held. No guest code has run.
	const auto audio_result = audio_initialize();
	if (audio_result != 0) {
		Report(fmt::format("arena native audio initialization failed ({}); refusing to run the title",
		                   audio_result));
		return false;
	}
	g_native_audio_shutdown.store(audio_shutdown);
	g_native_user_for_port.store(native_user_for_port);
	return true;
#endif
}

void ShutdownNativeAudio() {
#if defined(_WIN32)
	if (auto shutdown = g_native_audio_shutdown.exchange(nullptr); shutdown != nullptr) {
		using namespace Libs::LibKernel;
		if (PthreadSelfOrNull() != nullptr) {
			shutdown();
			return;
		}
		// AvPlayer frees title-owned frames here. Those allocators require guest TLS;
		// KytyClose itself normally runs on the host main thread.
		PthreadAttr attr = nullptr;
		Pthread thread = nullptr;
		int result = PthreadAttrInit(&attr);
		if (result == 0) {
			// Nonzero affinity avoids PthreadCreate inheriting from an absent guest parent.
			result = PthreadAttrSetaffinity(&attr, 1);
		}
		if (result == 0) {
			result = PthreadCreate(&thread, &attr, RunAudioShutdown, &shutdown, "SvAudioShutdown");
		}
		if (attr != nullptr) {
			PthreadAttrDestroy(&attr);
		}
		if (result == 0) {
			result = PthreadJoin(thread, nullptr);
		}
		if (result != 0) {
			Report(fmt::format("native audio normal shutdown failed: {}", result));
		}
	}
#endif
}

} // namespace SkylineVice::Kyty

// Host exports for skylinevice_arena.dll (sv_core::startup_core_win32). They
// replace the AnyPS5 process-image and provider-DLL lookups.
#if defined(_WIN32)
#define SV_KYTY_EXPORT extern "C" __declspec(dllexport)
#else
#define SV_KYTY_EXPORT extern "C" __attribute__((visibility("default")))
#endif

#if defined(_WIN32)
SV_KYTY_EXPORT int KYTY_MS_ABI skylinevice_kyty_audio_spawn(SkylineVice::Kyty::AudioWorkerBody body,
                                                           void* arg, void** out) {
	using namespace Libs::LibKernel;
	using namespace SkylineVice::Kyty;
	if (out == nullptr) {
		return KERNEL_ERROR_EINVAL;
	}
	*out = nullptr;
	if (body == nullptr || PthreadSelfOrNull() == nullptr) {
		return KERNEL_ERROR_EINVAL;
	}
	auto job = std::unique_ptr<AudioWorkerJob>(new (std::nothrow) AudioWorkerJob {body, arg});
	if (job == nullptr) {
		return KERNEL_ERROR_ENOMEM;
	}
	// The callback can finish before PthreadCreate returns. A failed create starts no worker.
	auto* transfer = job.release();
	Pthread thread = nullptr;
	const int result = PthreadCreate(&thread, nullptr, RunAudioWorker, transfer, "SvAudio");
	if (result != 0) {
		job.reset(transfer); // Reclaim the adapter, not the caller's opaque job.
		return result;
	}
	*out = thread;
	return 0;
}

SV_KYTY_EXPORT int KYTY_MS_ABI skylinevice_kyty_audio_join(void* thread) {
	return Libs::LibKernel::PthreadJoin(static_cast<Libs::LibKernel::Pthread>(thread), nullptr);
}

// Resolves only; the caller opens the file. A size probe or short buffer does not write.
SV_KYTY_EXPORT size_t KYTY_MS_ABI skylinevice_kyty_audio_resolve(const char* path, char* output,
                                                               size_t capacity) {
	if (path == nullptr || *path == '\0') {
		return 0;
	}
	try {
		const auto resolved = Libs::LibKernel::FileSystem::GetRealFilename(path);
		if (resolved.empty()) {
			return 0;
		}
		const auto utf8 = Common::PathToString(resolved);
		const size_t required = utf8.size() + 1;
		if (output != nullptr && capacity >= required) {
			std::memcpy(output, utf8.c_str(), required);
		}
		return required;
	} catch (...) {
		return 0; // Do not unwind a path-conversion failure over the arena ABI.
	}
}
#endif

// Title layout for debuggers (tools/title-startup/ps5-survey.js kytyImage()): magic "SVKT",
// pe_base, image_end, ELF text [begin, end), .svtext [begin, end). Zero until attached.
SV_KYTY_EXPORT volatile uint64_t skylinevice_kyty_title_layout[7] = {};

SV_KYTY_EXPORT uint32_t skylinevice_kyty_host_abi() {
	return SkylineVice::Kyty::kHostAbi;
}

SV_KYTY_EXPORT uint64_t skylinevice_kyty_pe_base() {
	return SkylineVice::Kyty::g_pe_base.load();
}

SV_KYTY_EXPORT uint64_t skylinevice_kyty_image_end() {
	return SkylineVice::Kyty::g_image_end.load();
}

SV_KYTY_EXPORT uint32_t skylinevice_kyty_tcb_gs_offset() {
	return SkylineVice::Kyty::g_tcb_gs_offset.load();
}

SV_KYTY_EXPORT const void* skylinevice_kyty_provider_export(const char* module, const char* name) {
	using namespace SkylineVice::Kyty;
	if (module == nullptr || name == nullptr) {
		return nullptr;
	}
	for (const auto& entry: kProviders) {
		if (_stricmp(entry.module, module) == 0 && std::strcmp(entry.name, name) == 0) {
			return entry.resolve(name);
		}
	}
	static std::mutex       mutex;
	static std::vector<std::string> reported;
	std::lock_guard         lock(mutex);
	std::string             key = std::string(module) + "!" + name;
	if (std::find(reported.begin(), reported.end(), key) == reported.end()) {
		reported.push_back(key);
		Report("provider " + key + " has no Kyty counterpart (arena sees it as absent)");
	}
	return nullptr;
}

namespace SkylineVice::Kyty {
namespace {
void PublishLayout(const Plan& plan, const Loader::Program& program, uint64_t pe_base, uint64_t map_end) {
	uint64_t    text_begin = 0, text_end = 0, sv_begin = 0, sv_end = 0;
	const auto* ehdr       = program.elf->GetEhdr();
	const auto* phdr       = program.elf->GetPhdr();
	for (int i = 0; i < ehdr->e_phnum; i++) {
		if (phdr[i].p_type == 1 /* PT_LOAD */ && (phdr[i].p_flags & 1u) != 0) {
			text_begin = program.base_vaddr + phdr[i].p_vaddr;
			text_end   = text_begin + phdr[i].p_filesz;
		}
	}
	for (const auto& s: plan.sections) {
		if (s.prot == 5) {
			sv_begin = pe_base + s.rva;
			sv_end   = sv_begin + s.vsize;
		}
	}
	const uint64_t values[] = {pe_base, map_end, text_begin, text_end, sv_begin, sv_end};
	for (size_t i = 0; i < std::size(values); i++) {
		skylinevice_kyty_title_layout[i + 1] = values[i];
	}
	skylinevice_kyty_title_layout[0] = 0x544b5653; // "SVKT", written last
}
} // namespace
} // namespace SkylineVice::Kyty
