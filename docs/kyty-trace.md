# Kyty ground-truth tracer (svtrace)

The vendored KytyPS5 boots the retail title to the main menu with its own AGC renderer. That
run is the reference for what the engine does at every hook point. `svtrace` records it, and
records the same facts from a SkylineVice run (arena attached), so the two can be diffed.

It replaces the prototype in `third_party/KytyPS5/src/common/svTrace.h` (commit `4e76b94`).
All Kyty changes ship as `tools/kyty/patches/0008-svtrace.patch`; nothing is active unless
`KYTY_SVTRACE` is set, and a disabled tracer costs one relaxed atomic load per hook.

## What it must answer

1. Which engine code issued each draw, dispatch, clear, resource registration and flip
   (guest return chain as ELF VAs), in recording order.
2. What the GPU executed for each of them: targets, depth, viewport, scissor, blend, raster,
   shaders, textures, buffers, constants; and optionally what the target looked like after it.
3. What any guest instruction saw: registers and memory at chosen guest addresses, without a
   debugger (cdb freezes stock Kyty: it uses access violations for memory tracking).
4. The same three for a SkylineVice run, in the same schema, so a diff names the first engine
   site whose behaviour differs.

## Layout

| Part | Files (Kyty-root relative unless noted) | Owner |
|---|---|---|
| Core | `src/trace/svtrace.h`, `svtrace.cpp`, `svtraceControl.cpp`, `svtraceStack.cpp` | core worker |
| AGC import layer | `src/trace/svtraceAgc.{h,cpp}`, call sites in `src/libs/agc.cpp`, `libAgcDriver.cpp`, `videoOut` HLE | core worker |
| GPU layer | `src/trace/svtraceGpu.{h,cpp}`, call sites in `src/graphics/guest_gpu/**`, `src/graphics/host_gpu/**` | gpu worker |
| Guest probes | `src/trace/svtraceProbe.{h,cpp}`, `svtraceProbeSpec.cpp`, loader hook | probe worker |
| Offline tools | repo `tools/kyty/trace/*.py`, tests in `tools/kyty/trace/tests` | tools worker |
| Arena emitter | repo `crates/sv-core/src/svtrace.rs` + call sites | tools worker |
| Launch | repo `tools/boot/run-kyty.ps1` (`-Stock`, `-Trace*`), `tools/kyty/README.md` | core worker |

## Control

- `KYTY_SVTRACE=<dir>`: output directory (created). Unset: tracer off.
- `KYTY_SVTRACE_CHANNELS=agc,gpu,probe,res,shader,image` (default `agc,gpu,probe,res`).
- `KYTY_SVTRACE_FRAMES=<n>` frames per capture (default 2).
- `KYTY_SVTRACE_AT=<flip index>[,<flip index>...]`: capture automatically at those flips.
- `KYTY_SVTRACE_PROBES=<file>`: probe spec (below). Probes are independent of frame capture
  unless a probe says `when=capture`.
- Control file `<dir>/control`: polled once per flip (and once per second by a low-priority
  thread, for runs that never flip). Commands, one per line, consumed when read:
  `capture [frames]`, `probes reload`, `probe on|off <name>`, `stop`, `mark <text>`.
- Each capture writes `<dir>/cap-<seq>-flip<index>/`: `events.jsonl`, `meta.json`, and
  per-channel side files (`shaders/`, `images/`, `buffers/`).
- `meta.json`: title id, ELF SHA-256, image base and size, module list with bases (PRXs),
  Kyty commit, mode (`stock` or `bridge`), channel list, flip range, clock.

## Event schema (`events.jsonl`, one JSON object per line)

Common fields: `seq` (global, monotonically increasing, assigned under the writer lock),
`t` (ns since capture start), `tid`, `k` (kind). Guest code addresses are written as
`{"m":<module index>,"va":"<hex ELF VA>"}`; data addresses as hex strings.

| `k` | Fields |
|---|---|
| `frame` | `flip`, `phase` (`begin`/`end`) |
| `agc.call` | `fn`, `ret`, `chain[]` (frame-pointer walk first, validated; falls back to a stack scan and sets `"scan":true`), `args{}` (decoded per function), `cb` (command-buffer address the call wrote, with `dw`), `result` |
| `agc.submit` | `fn`, `ret`, `chain[]`, `ranges[]` (`addr`,`dw`) |
| `res.register` | owner/resource name strings, address, size, type, `ret`, `chain[]` |
| `shader.create` | stage, guest address, size, content hash, reflection summary; dumps `shaders/<hash>.bin` (+ `.spv` when the recompiler produced one) |
| `gpu.packet` | `addr`, `hdr`, `op` (name), `submit` (seq of the `agc.submit`), `call` (seq of the `agc.call` whose `cb` range contains `addr`, when known) |
| `gpu.draw` | `op`, `call`, `count`/`instances`, `prim`, `index{addr,type}`, `rt[]` (`addr,w,h,fmt,mip,slice,mask`), `depth{...}`, `viewport`, `scissor`, `blend[]`, `raster`, `ds`, `shaders{vs,ps,gs,hs,cs}` (guest addr + content hash), `tex[]` (stage, slot, addr, w, h, fmt, mips), `buf[]`, `const[]` (addr, size, hash), `vtx[]` |
| `gpu.dispatch` | as `gpu.draw` with `groups` and the compute bindings |
| `gpu.flip` | handle, buffer index, source address, w, h, fmt |
| `image` | `draw` (seq), `path` (PNG of the bound colour target after the draw; channel `image` only) |
| `probe` | `name`, `at`, `hit`, `regs{}`, `vals{}` (expression results), `chain[]` |
| `native.*` | SkylineVice-side records, emitted by the arena (same envelope) |
| `mark` | free text |

Every event that originates in guest code carries a `chain`. A `gpu.*` event carries the
`call` seq that produced its packet, so a draw is always attributable to engine code.

## Core API (`src/trace/svtrace.h`): fixed, other parts code against it

```cpp
namespace SvTrace {
enum class Channel : uint32_t { Agc = 1, Gpu = 2, Probe = 4, Res = 8, Shader = 16, Image = 32 };

bool Enabled();                         // KYTY_SVTRACE set
bool On(Channel c);                     // capture active and channel selected (relaxed atomic)
bool ProbesOn();                        // probe channel enabled (independent of capture)
void OnFlip(int flip_index);            // GPU thread, once per flip: control + frame events
void OnGuestImageMapped();              // loader: main image relocated (and plan applied in bridge mode)

struct GuestAddr { uint32_t module; uint64_t va; bool valid; };
GuestAddr ToGuest(uint64_t host_address);            // module table lookup
struct Chain { uint32_t count; bool scanned; GuestAddr at[24]; };
// frame = __builtin_frame_address(0) of an HLE function called directly from guest code.
void CaptureChain(void* return_address, void* frame, Chain& out);
// From an arbitrary register context (probes).
void CaptureChain(uint64_t rip, uint64_t rsp, uint64_t rbp, Chain& out);

class Event {                           // builds one JSON line; cheap, no heap in the common case
public:
	Event(Channel c, const char* kind);
	Event& U(const char* key, uint64_t v);
	Event& X(const char* key, uint64_t v);          // hex string
	Event& S(const char* key, std::string_view v);
	Event& F(const char* key, double v);
	Event& G(const char* key, GuestAddr v);
	Event& C(const Chain& chain);
	Event& Raw(const char* key, std::string_view json);  // caller-built object/array
	uint64_t Commit();                               // assigns seq, writes, returns seq
};

// Command-buffer attribution: the AGC layer records which call wrote which dwords; the GPU
// layer resolves an executed packet address back to the call and submit seq.
void     NoteCommandWrite(const void* addr, uint32_t dw, uint64_t call_seq);
void     NoteSubmit(const void* addr, uint32_t dw, uint64_t submit_seq);
uint64_t CallForPacket(const void* addr);          // 0 when unknown
uint64_t SubmitForPacket(const void* addr);

std::filesystem::path CaptureDir();                // current capture directory
std::filesystem::path SideFile(std::string_view subdir, std::string_view name);
} // namespace SvTrace
```

Writer: one buffered file per capture, a mutex around `Commit`, flush at frame end and on
`stop`. Events committed while no capture is active are dropped, except `probe` events,
which go to `<dir>/probes.jsonl` when the probe is not `when=capture`.

## AGC import layer

- Every exported function of `libSceAgc`, `libSceAgcDriver` and `libSceVideoOut` that the
  title imports (`target/wk-r71-kytybound/boundary.tsv`) emits `agc.call` with decoded
  arguments. Argument decoding is table-driven (`svtraceAgc.cpp`: name, kinds), not ad hoc
  format strings; functions without a table row still log name, return address and chain.
- `CommandBuffer::AllocateDW` reports the range to `NoteCommandWrite` for the current call
  (thread-local "current call seq" set by the entry macro).
- `sceAgcDriverSubmitDcb/Acb/...` emit `agc.submit` and `NoteSubmit`.
- `sceAgcDriverRegisterResource/Owner`, `sceAgcCreateShader`, `sceAgcCreatePrimState`,
  `sceVideoOutRegisterBuffers*`, `sceVideoOutSubmitFlip`, `sceAgcDcbSetFlip` are decoded in
  full (names, addresses, sizes, formats).
- Works in bridge mode too: there the AGC entry points trap (patch 0003), so only the calls
  the arena leaves on the base appear. That is expected and useful (it shows what still
  reaches the console layer).

## GPU layer

- `gpu.packet` for every executed PM4 packet (name table from `pm4.h`), with `call`/`submit`.
- `gpu.draw` / `gpu.dispatch` state snapshot taken where the renderer resolves the draw, so
  the values are the ones actually used (after register decode, not raw register dumps):
  targets and depth, viewport, scissor, blend, raster, depth-stencil, shader stages with
  content hashes, texture and buffer bindings resolved from the shader resource tables,
  vertex inputs, constant blocks (hash; bytes to `buffers/` only with channel `shader`).
- Channel `image`: after each draw, read back colour target 0 to `images/<seq>.png`
  (staging copy on the render thread; expected to be slow; capture is 1 or 2 frames).
- `gpu.flip` with the presented buffer.

## Guest probes

A probe logs registers and memory when the guest executes a given instruction, without a
debugger and without changing guest behaviour.

Spec file (`KYTY_SVTRACE_PROBES`), one probe per line, `#` comments:

```
<name> <module>:<hex ELF VA> [limit=<n>] [every=<n>] [when=capture|always] [chain] \
       [if=<expr>] <label>=<expr> ...
```

Expressions: registers (`rax`..`r15`, `rip`, `eflags`, `xmm0`..`xmm15` as hex), integer
literals, `+ - * & | ^ << >> == != < >`, parentheses, and dereference `u8/u16/u32/u64[<expr>]`
(guarded: an unreadable address yields `null`, never a fault). `str[<expr>,<max>]` reads a C string and `hex[<expr>,<bytes>]` dumps up to 128 raw bytes as a hex string (use several fields for larger ranges; a probe has at most 24 fields). Example:

```
ring main:00513D78 limit=8 chain flags=u32[rbx+0x5c] count=u32[rbx+0xfc4] cap=u32[rbx+0xfc0]
```

Mechanism: at `OnGuestImageMapped` (and on `probes reload`) each probe site is decoded with
Zydis; enough whole instructions to cover a 5-byte `jmp rel32` (or a 14-byte absolute jump
when no trampoline page is reachable within 2 GiB) are relocated into an Xbyak trampoline
that saves the full register state (GPRs, flags, xmm/ymm), calls the logger, restores, runs
the relocated instructions (RIP-relative operands and relative branches re-encoded), and
jumps back. A site is refused, with a logged reason, when: a branch target lies inside the
overwritten window, the bytes are not decodable, the window crosses a function boundary
marker, or (bridge mode) it overlaps a SkylineVice plan write. Installation and removal stop
all guest threads or use the atomic 5-byte swap only on sites where no thread's RIP is inside
the window. Probes never use `int3` or hardware breakpoints.

## Offline tools (`tools/kyty/trace/`)

- `svtrace_symbolize.py`: maps ELF VAs to names from `IDA-Names-PS5-Retail.md` and
  `tools/title-startup/installers/retail-1.0-symbols.tsv`, and marks each address with the
  installer that patches it (from a stage `*-app-windows.tsv`).
- `svtrace_report.py <capture>`: ordered frame report: passes (grouped by target), each draw
  with its engine chain, shaders, textures, counts; Markdown and JSON.
- `svtrace_diff.py <stock capture> <skylinevice capture>`: aligns the two by engine site
  (chain suffix) and order; reports sites present in stock and absent or different in the
  SkylineVice run (not called, called but no `native.draw`, different counts/targets).
- `svtrace_probe_diff.py`: same probe spec run on both; first diverging value per probe.

## Arena emitter

`crates/sv-core/src/svtrace.rs`: same envelope, same output directory layout, enabled by the
same environment variables (the arena reads them; bridge mode sets them for both). Native
owners emit `native.draw`, `native.clear`, `native.dispatch`, `native.present` with the
engine site (ELF VA of the hooked call) and, where the hook thunk provides it, the guest
return chain. First call sites: UI batches, im draws, clears, composite, Bink, present.
Capture windows are driven by the Kyty side through an exported host function, so both
writers cut at the same flips.

## Verification

- Unit tests: expression parser, spec parser, instruction relocation (table of real
  instruction encodings from the title ELF), JSON writer, module table, symbolizer, diff.
- Kyty builds with the tracer compiled in; a run with `KYTY_SVTRACE` unset is byte-for-byte
  the same control flow (hooks are a single predicted-not-taken branch).
- Integrator acceptance: stock menu capture with channels `agc,gpu,probe,res,shader,image`
  reproduces the known menu frame (1 dispatch, 2 clears, 1 im triangle, 13 Scaleform indexed
  draws, 1 composite, flip) with every draw attributed to its engine chain; the example
  probe above reports `flags=0x42f` in stock and `flags=0` in the current SkylineVice build.
