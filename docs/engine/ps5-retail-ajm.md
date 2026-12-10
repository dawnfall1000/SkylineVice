# AJM decode: PS5 retail Windows provider

> **Historical AnyPS5-era implementation and trace evidence, not current integration instructions.** The current title imports route to `crates/sv-audio` (engine-native PCL over SDL3); Kyty's audio layer has been removed. Use [current architecture and migration](audio-native/README.md) and [QA verification](audio-native/verification.md). The old PRX build, fallback and debugger commands below apply only to that historical provider.

The pinned AnyPS5 `libSceAjm.native.prx` already owns the guest AJM context, decoder handles, private batch records and result receipts. It decodes using FFmpeg (Opus and MP3); there is no second decoder registry or SDL endpoint. The companion `libSceAjm.prx` compiles the same AJM translation unit. Apply `ajm-opus-split-provider.cmake` to both targets when configuring AnyPS5 at `184c5100c16702818cf09639a47ff1b17024943a`. The title still calls the same guest NIDs and supplies the same batch, input, output and sideband storage. Neither the arena hook list nor its exports change.

## Retail evidence

Addresses below are original ELF VAs. The guest GOT RVAs come from `target/census/boundary.tsv` and are populated by the relinker, not Win32 `.idata`. The lists include static branches adjoining the sampled calls; they are not additional runtime observations.

| Guest NID | Stub VA / guest GOT RVA | Engine producer and contract |
| --- | --- | --- |
| `dl+4eHSzUu4` | `08F66E80` / `0A3FA4F8` | `0834DF10 → 0419DC40 → 08385720`, call `08385933`: initialize with `4`, publishing context at `0DD36380`; zero return gates registration. |
| `Q3dyFuwGn64` | `08F66D90` / `0A3FA480` | Same initialization root; `0838596F` and `08385988`: register IDs `0` (MP3) and `24` (Opus); any nonzero return exits the startup operation. MP3 registration is observed, not MP3 decoding. The pinned registration validates the reserved argument and does not allocate a module object. |
| `AxoDrINp4J8` | `08F66DB0` / `0A3FA490` | `00AF1BC0 → 00B00480 → 00B099D0`, call `00B09BF9`: create Opus with the engine channel field masked by `0x7f` (observed flag `1`); publish ID at voice `+0x79B0`; nonzero return goes to `00B09E15`. |
| `ezM2OhNxzck` | `08F66DE0` / `0A3FA4A8` | Same voice creation root, call `00B09C8E`: only a writable state-1 batch admits the 12-byte `{channels, sample_rate, mapping_family=0}` at voice `+0x79B4`; result at `+0x79D0`; success associates the voice with the batch and increments the engine reference count. `48000` was observed in the sampled path. |
| `MmpF1XsQiHw` | `08F66E50` / `0A3FA4E0` | `00B09E72` (voice initialization), `0078AE0D` (stream refill), `0078A85A` (clear/seek) prepare the selected slot with 0x5000 bytes of title-owned batch storage. |
| `uJ3m8INuikg` | `08F66DF0` / `0A3FA4B0` | `0078A80A`, `006049F0 → 0078A7A0`: seek/reset queues an instance clear; the batch resets Opus history, pending PCM and decoded-sample counters. |
| `SJ3i0DXP8vg` | `08F66E00` / `0A3FA4B8` | `006049F0 → 0078A8B0`, call `0078ACB9`: input group is at most four little-endian 16-bit length-prefixed packets (`0078A97F`–`0078A9D8`). Requires a free slot, input beyond the two-byte prefix, output capacity and a writable batch. Submits one input span and one or two PCM ring spans. `0078ACD8` advances by the full submitted input size; the consumer at `0078AA95` reads produced PCM bytes, and `0078AB28`–`0078AB58` publishes signed 16-bit ring data and updates fill. A nonzero enqueue status branches to `0078B0CF`, not the live publication path. |
| `5tOfnaClcqM` | `08F66E60` / `0A3FA4E8` | `00ADB660` and `08381CF0` reach `00ADA510`; static `00ADA556` plus observed `00ADA595` submit state-1 slots at priority `0x28`, return to the title to set slot state 2 (success) or 4 (failed), and queue the slot for retirement. `0x28` in `edx` is priority, not a byte count. |
| `-qLsfDAywIY` | `08F66E70` / `0A3FA4F0` | Both service roots reach `00ADADD0`, call `00ADAE60`: poll batch with timeout 0 using the receipt written at Start. The title returns to its slot-state and retirement path; a finished batch can be consumed only once. |
| `RbLbuKv8zho` | `08F66DC0` / `0A3FA498` | Call `00ADA67A` under `00ADA510`: consume queued retirement IDs; native destroy erases the instance and drops FFmpeg state under the existing lock. |

Static, not observed in the sampled menu chain: the same voice factory has a separate MP3 (`esi=0`) arm at `00B09DF6`; `083804F0` also creates MP3 at `08380520` for engine format `7`. `08380210` creates module 24 at `0838031F`; the second Opus Split call at `0838189C` prepares one input and up to two output spans for the same provider. No additional call-site hooks are needed.

Provider comparison: KytyPS5 recognizes IDs 0/24 and processes multiple packets for Split, but runs decode at job-build time and stubs Start/Wait. AnyPS5 serializes jobs into title-owned storage, executes natively at Start, and publishes before returning a Wait receipt. The result footprint stays 24 bytes for this PS5 helper; Kyty's larger sideband is not used. No Kyty code is incorporated. No packet payload was retained by menu-x1; stream framing is proved statically and exercised with fixture-generated Opus, not asserted from a title payload dump.

## Change and lifetime

Pinned `sceAjmBatchJobDecodeSplit` used the ordinary single-packet Opus path. When the game submitted a group, that path reported success after only packet one, while the game advanced the entire group. The adapter now tags the private job as DecodeSplit, allowing the Opus loop to consume successive complete packets that fit while preserving the original 24-byte sideband. Other codecs and ordinary Decode/DecodeSingle/RunSplit keep their original dispatch and flags. FFmpeg owns and pads each encoded input packet; the temporary reference is released after submission. A malformed length still returns the existing partial-input result without publishing PCM for the missing packet.

Lock audit: `g_lock` serializes instance create/destroy and job execution, including FFmpeg and guest PCM copies. No new lock, worker, host callback, or lock-order edge is added. Split can extend the existing decode hold for the size of one submitted group; the retail producer groups at most four. `g_batchLock` is acquired after execution to publish the receipt, then independently on Wait to remove it; the locks are never nested on this path. The title's input/output spans and their ownership are unchanged. The output consumer is the title, not a Rust or SDL callback; p13 receives its normal AudioOut2 submissions.

## Reproduction

Build both Windows AJM provider aliases with the normal pinned provider configure step and run `python tools/title-startup/tests/av/test_ps5_ajm_opus_split.py --provider <patched-native.prx> --dependencies <provider-libs-dir> --scratch <private-path>` (Windows x64, clang++, FFmpeg with libopus). The fixture invokes the guest NIDs via the SysV ABI, not a mock. It covers a generated four-packet group into two discontiguous PCM spans, sideband extent, malformed input, clear/redecode, destroy and one-shot batch receipt retirement. Re-run with `libSceAjm.prx` to cover the companion alias.

Next integrated normal run: correlate `APS5_TRACE_AJM` first Opus initialize/group result, retail ring publication, AudioOut2 advance/push, and p13's SDL3 nonzero PCM witness. A synthetic decode proves the provider path, not actual menu PCM or audible playback.
