# Chunk 27 — renderer device, presentation and command storage

Static retail ELF VAs. An installed cut is not proof of title coverage.

## Ownership map

- The boot device stage is `06F64750 -> 084E4C80 -> 085434B0 -> 08517CA0`. The last call site is redirected by the startup installer even though it is absent from the staged cut census. The stock callee owns mixed CPU pools and console initialization: do not infer every subsystem it initializes is covered by replacing that call.
- `0851D9B0` is an engine startup shim, not a PSR SDK routine. Its four u16 packet-size cells are console bookkeeping; the AtomicMem call has no visible store in this body, and Rewind is a tail return. `0851D9F0` publishes base/count/stride/backing span at `0E3BED90/A0/A4/A8` and an independent 0x50-byte row array at `0E3BED98`, then emits ACB/DCB cache/order packets. Those encodings have no native consumer once recording moves to Vulkan.
- Startup and the `044A2E60` reconfiguration callback use the same output-bank constructor. `041E2DC0` takes the callback address, with direct lifecycle callers `0183A540` and `04498740`. Logical format is separate from the attributes sent to VideoOut; secondary is gated on `==1`, uses a separate bank and follows the primary flip master.
- `0851E1F0` is reached by entry pointer, not by normal direct call. It publishes the video flip timestamp at pacing row +0x78. `08521C10` is a different begin/end timing producer: CPU samples plus optional event 57 at `backing + slot*256 + 8` and release event 40 at `backing + slot*32`. Do not equate queue completion and presentation completion when replacing these producers.
- Regular frame end tail-jumps into `08521F70`; marker worker `08BD10E0` also enters this function directly. The prologue cut matters independently of the regular wrapper. Output retirement and config promotion are not equivalent to replacing the two flip imports. `084E4DA0` tail-enters legacy shutdown via `084E5998`; lifecycle callers of its upstream `06F663F0` include `0183A540` and `04498740`.

## Shader and command boundaries

- The linked-pass AGC builder belongs below `08514DC0`, shared by FXDB deserialize, boot linking and mode-two map recipes. Build native pipeline/interface data from logical stages; the AGC mapping/primitive bytes are interning inputs in stock, not Vulkan pipeline inputs. Hex-Rays splits the contiguous stack region used by the 272-byte hash/copy; don't treat its apparent 256-byte local as the whole output contract.
- The two DCB helpers are *constant materializers*, despite their existing packet-centric names. Both subtract the byte count from tail +0x18 and align down to 16, checking cursor +0x10 plus the reserve at +0x30. They copy source bytes, then publish distinct slot-indexed pointers and descriptor addresses. In qword indices relative to DCB, base indices are `(slot-2002, 4*slot+6214)` versus `(slot-2410, 8*slot-5706)`. These are decompiler-relative indices, not recovered engine struct definitions. `01208090` exceeds the caller cutoff; common families include compute flush, SR, regular draw and phase callbacks. The small variant is also reached via regular and alternate output callbacks through `01140C00`. The resource-null fallback (`085267F0`) is a distinct feeder and must not be dropped.
- `08524480` handles already encoded ACB state at context +0x121B0. The direct calls and address-taking refs identify both allocation/dispatch helpers and inlined paths across draw, compute and transient publication; resolving all runtime invocations of the callback pointer is outside static evidence here. It is not the native cut for an engine pass.
- `08524CC0` fixes up the aggregate EOP packet before submission, publishes the last issued label and releases the CPU ring slot. The submit hook alone cannot own the logical batch or prove Vulkan completion. Its upstream drain route `08524B60 <- 00CC5050` is also fed by `0009B250`, `012DADD0` and `0158DA20`. Preserve empty/nonempty behavior and completion identity when moving submission above packetization.

## Open work

- Recover the two shader-visible constant binding layouts and their consuming stages, then share a native transient allocator rather than reimplementing DCB tail jumps.
- Complete or verify native aggregate async submission/retirement and preserve its ticket and label consumers; the current site hooks and empty completion arm are partial evidence only.
- Verify full reconfiguration, pacing and shutdown callback coverage, especially optional secondary output and present-vs-GPU completion. Establish actual engine consumers for the startup PSR path before assigning native work.
- No database writes, builds, tests or title runs.
