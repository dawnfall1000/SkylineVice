// SkylineVice bridge compiled into the vendored KytyPS5 (third_party/KytyPS5).
//
// KytyPS5 maps the retail ELF at Program::base_vaddr. The SkylineVice attach
// plan (tools/kyty/export_kyty_plan.py, ".svkp") is expressed in the converted
// PE's RVA space, PE RVA = ELF VA + pe_bias (0x10000). Placing the plan's
// .svboot/.svtext at base_vaddr - pe_bias + rva keeps every RIP-relative edge
// between the title, .svboot, .svtext and skylinevice_arena.dll identical to
// the PE the attachment produced and verified.
//
// Without a plan there is no title audio: Kyty's audio HLE is not registered.
// All attached plans must supply the complete native audio import set.
// Environment (see tools/kyty/README.md):
//   SKYLINEVICE_KYTY_PLAN       plan file; enables the bridge
//   SKYLINEVICE_KYTY_ARENA      skylinevice_arena.dll path (default: the plan's DLL name)
//   SKYLINEVICE_KYTY_DRY_RUN=1  map, apply and verify the plan, then exit before any title code
//   SKYLINEVICE_KYTY_DUMP       dry-run: write the attached image regions here (verify_kyty_plan.py)
//   SKYLINEVICE_KYTY_PRESENTER  "kyty" keeps Kyty's window/VideoOut/GPU (diagnostic only);
//                               default: the arena owns window, swapchain and pad input
#ifndef SKYLINEVICE_KYTY_BRIDGE_H_
#define SKYLINEVICE_KYTY_BRIDGE_H_

#include <cstdint>

namespace Loader {
struct Program;
class RuntimeLinker;
} // namespace Loader

namespace SkylineVice::Kyty {

// SKYLINEVICE_KYTY_PLAN is set (the plan is parsed and validated on first use).
bool Active();

// Native input owns physical port occupancy for bridged Pad plans. Returns false
// when no such plan is attached, so stock UserService retains its normal provider.
bool NativeInputLoginState(int player, bool* logged_in);

// Probe patch exclusion: half-open ELF VA window in the already-attached main image.
// This includes text replacements and any TLS operand fixup touching that window.
bool OverlapsPlanWrite(uint64_t elf_va, uint64_t size);

// Active() and the arena owns presentation: Kyty must not create its window,
// Vulkan device, VideoOut driver or SDL gamepad/keyboard input.
bool ExternalPresenter();

// LoadProgramToMemory, main (non-shared) program, before AllocateProgramMemory.
// `reserved_end` is what Kyty needs past base_vaddr (image plus instruction
// trampolines). Returns 0 when inactive, otherwise the mapping size that also
// covers the plan's sections. Exits on an unreadable plan or an overlap.
uint64_t MainProgramMapSize(uint64_t reserved_end);

// RuntimeLinker::Execute after RelocateAll and before game patches, TLS, libc
// init and the entry point. Verifies the image identity and every expected
// byte, loads skylinevice_arena.dll, binds the plan's import table, lowers the
// TLS fixups to Kyty's TCB slot and applies the text writes. Initializes native audio
// after applying the plan. Returns false on failure; the caller must not run the title.
// In dry-run mode it re-verifies the attached image and exits without starting audio.
bool AttachMainProgram(Loader::RuntimeLinker* rt, Loader::Program* program, uint32_t tcb_gs_offset);

// Only from normal KytyClose, before clearing guest modules and kernel state.
// Never from the emergency or DLL detach paths.
void ShutdownNativeAudio();

// Host main thread when ExternalPresenter(): Kyty has no window loop to run.
[[noreturn]] void ParkHostMainThread();

// Focused trap for a Kyty presentation/GPU entry point reached while the
// arena owns presentation. Names the operation and exits.
[[noreturn]] void ExternalPresenterTrap(const char* what);

} // namespace SkylineVice::Kyty

#endif // SKYLINEVICE_KYTY_BRIDGE_H_
