#ifndef KYTY_TRACE_SVTRACEHLE_H_
#define KYTY_TRACE_SVTRACEHLE_H_

// svtrace channel "hle": every guest call into a Kyty HLE import, entry and exit, per thread.
// Design, file format and controls: docs/howto/kyty-trace.md ("HLE import calls") in the
// SkylineVice repository. Inert unless KYTY_SVTRACE is set and KYTY_SVTRACE_CHANNELS names hle.
//
// RelocateRecord patches the guest GOT with a per-import JIT thunk instead of the host function.
// The thunk records {tsc, import id, rdi, rsi, rdx, guest return address} into the calling
// thread's ring, swaps the guest return address for a shared exit stub (the real one goes on a
// per-thread shadow stack) and tail-jumps to the HLE function with every argument register and the
// guest stack unchanged. The exit stub records {tsc, id, rax, rdx} and returns to the real address.

#include "trace/svtrace.h"

#include <cstdint>
#include <string>
#include <string_view>

namespace SvTrace::Hle {

// True when the hle channel is selected (KYTY_SVTRACE + KYTY_SVTRACE_CHANNELS contains "hle").
// The first true call starts the hle control thread (control-hle polling, periodic dumps).
bool On();

// Executable-memory allocator for thunk pages (runtimeLinker: Kyty runtime memory). Without one,
// VirtualAlloc / mmap is used.
using AllocExecFn = uint64_t (*)(uint64_t size);
void SetAllocator(AllocExecFn fn);

// The address to patch in place of `target`: its thunk (one per target, shared by every relocation
// that binds it), or `target` itself when the channel is off, `target` lies outside the host
// executable image (LLE guest code), or the import table is full. `symbol` is Kyty's symbol record
// name (`NID[library][module][Func]`), `dbg_name` the Kyty function name.
uint64_t Wrap(uint64_t target, std::string_view symbol, std::string_view dbg_name);

// The wrapped function when `address` is an hle thunk, else `address`.
uint64_t Unwrap(uint64_t address);

// `value` read from a return-address slot at `slot`: the real guest return address when `value` is
// the hle exit stub (the calling thread's shadow stack, matched by slot; slot 0 = innermost call),
// else `value`.
uint64_t RealReturn(uint64_t value, uint64_t slot);

// Address of the shared exit stub (diagnostics and tests).
uint64_t ExitStub();

// Writes <svtrace dir>/hle-<seq>.json; returns its path, empty when the channel is off or another
// dump holds the dump lock for more than a second.
std::string Dump(const char* reason);

// Fatal path (common/assert.cpp): Dump("fatal") when the channel is on; never starts the thread.
void DumpOnFatal();

// Number of imports wrapped so far.
uint32_t ImportCount();

} // namespace SvTrace::Hle

extern "C" {
// Host C ABI (skylinevice_arena.dll, tools): write an hle dump now. Returns 1 when written.
SVTRACE_EXPORT int sv_trace_hle_dump(const char* reason);
}

#endif
