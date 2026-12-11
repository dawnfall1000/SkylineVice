# PS5 retail AWC multichannel Opus: engine contract and native decode check

The menu music bank is a multichannel streaming AWC whose stems are Opus. At run time the stock engine parses the container, walks its pages, and submits packet groups through its own AJM calls. Current title imports route to native `sv-audio`: its AJM batch service decodes Opus using Rust, and the engine mixes the returned PCM before native AudioOut2 submits it to SDL3. See [current architecture](audio-native/README.md) and [API migration](audio-native/api-migration.md). The AnyPS5/FFmpeg provider and DecodeSplit adapter described in [historical AJM](ps5-retail-ajm.md) and [historical AudioOut2](ps5-retail-audio-out2.md) are no longer the runtime path.

The addresses, bank measurements, r49 witness and FFmpeg comparisons below are historical contract evidence, not post-removal title-playback verification.

`crates/sv-awc` is a CPU-only development tool. It does not take part in the runtime. It reproduces the engine's header walk and page framing and decodes every stem with a pure-Rust Opus decoder. This shows, before a boot, that the bank in the local dump meets every contract on the voice → AJM → AudioOut2 path. No title bytes are embedded; the tool reads the user's dump.

## Container (engine parser `0x0837CD30`)

| Field | Engine site | Rule |
|---|---|---|
| magic / version | `0x0837CF49`, `0x0837CFB7` | Little-endian `ADAT`; version must be 1 |
| flags `0x40` | `0x0837D068` | u32 at `+0x10`; later fields start at `+0x14` |
| flags `0x01` | `0x0837D081` | u16 chunk index per stream |
| flags `0x20` | `0x0837D093`..`0x0837D0D3` | u32, then u32 per stream |
| stream info | `[hdr+0x40]` | u32: id = low 29 bits, chunk count = top 3 bits |
| chunk record | — | u64: type = top 8 bits, size = next 28, offset = low 28 |
| header end | `0x0837D12C` | dword `+0xC` equals the end of the chunk table |

These prefix rules hold for all 7,160 AWC headers in `audio_concat.rpf`: 3,008 multichannel (`0xFF25`), 2,071 `0xFF02`, 1,271 `0xFF21` and 810 `0xFF61`. Every multichannel bank uses codec 11 (Opus).

The multichannel stream 0 carries three chunks:

- Chunk `0x48`, stream format: `{block_count, block_size, channels}`, then 16 bytes per stem `{id, samples, headroom i16 (1/100 dB), rate u16, codec u8, stem_channels u8, u16}`.
- Chunk `0xA3`, seek table: the start sample of each block.
- Chunk `0x55`, data.

Each block starts with one 24-byte record per stem `{start_entry=-1, page_count, skip_samples, block_samples, 0, 0}`, followed by `page_count` u32 page start samples per stem. That header is padded to `0x800`. Then come the `0x800`-byte pages of each stem, one stem after another. A page holds packets, each prefixed with a signed little-endian u16 length; a zero length ends the page.

- For every non-final block, `block_samples - skip_samples` equals the seek-table delta to the next block. This holds for all stems of all three 8-stem banks, so `skip_samples` is per-block pre-roll.
- `stem_channels` matches the Opus TOC stereo bit of every packet: 1 means mono, 2 means stereo. Its name is inferred from that match.
- Stereo stems count samples interleaved.

## Engine voice path (retail ELF VAs, stock bytes)

| Site | Contract | Local banks |
|---|---|---|
| `0x00B099EA` | Voice format `0xB` is Opus | codec 11 → format 0xB |
| `0x00B09B45` | Ring is `0x3C00` bytes per channel in a fixed `0x7800` buffer, so a voice has at most 2 channels | stems have 1 or 2 channels |
| `0x00B09BF9` | `sceAjmInstanceCreate(24, ch & 0x7F)`; provider PCM encoding `(flags>>7)&7 = 0`, i.e. s16 | ch 1 or 2 → s16 |
| `0x00B09C8E` | Initialize `{ch, [voice+0xDC], family 0}`; provider requires 48000 Hz and at most 2 channels for family 0 | 48000 Hz, ch ≤ 2 |
| `0x0078A971`, `0x0078A97F`, `0x0078AD22` | `0x800` page; signed LE u16 lengths; zero ends the page and advances `[state+0x4C]` | all pages parse |
| `0x0078A9D8`..`0x0078AA13` | A group of up to 4 packets is admitted only if more than `8*[voice+0xD4]` = 4 × 960 s16 frames of ring space is free | every packet is a single 20 ms frame (≤ 960 samples per channel) |
| `0x0078ACB9`, `0x0078ACD8` | DecodeSplit of the group; the cursor advances by the whole group | needs the provider DecodeSplit adapter |
| `0x0078AAB7`, `0x0078AE3D`, `0x0078B006` | Discard `[state+0x40]` pre-roll samples from produced PCM before publishing at `0x0078AB28` | the per-block skip is consistent with the seek table (see below) |

The PE bytes at all 18 checked sites are unchanged from the original ELF bytes, at PE RVA = ELF + `0x10000`, in both the stock `ps5-boot-current/retail.exe` and the r49 witness PE.

The source of `[state+0x40]` is only partly mapped. At reset, `0x0078AFC8` loads voice `+0xD8`. That the per-block load reads record `+8` (`skip_samples`) is an inference. Confirm it with the witness below.

## Results on the local dump

`sv-awc-probe scan` found three 8-stem 48 kHz Opus banks:

| Offset in `audio_concat.rpf` | Stems × channels | Blocks × size | Length |
|---|---|---|---|
| `0xA904D80` | 8 × mono | 8 × `0x80000` | 120.49 s |
| `0x320B1F320` | 8 × stereo | 21 × `0x1B9000` | 537.34 s |
| `0x6BEC5AD20` | 8 × stereo | 127 × `0x80000` | 470.89 s |

`sv-awc-probe decode` passed all 24 stems:

- Pure-Rust decode had 0 errors and no framing or contract violations.
- Every block's packet samples match its `block_samples`. The final block carries 1 frame of padding.
- The play span after pre-roll matches the seek table on every block.
- The header length falls within 2 frames of the decoded play span: the end trims are 1408, 2242 and 3256.
- Peaks are 24,688–29,742. RMS is −19.5 to −32.0 dBFS.

For bank `0xA904D80`, FFmpeg, the decoder inside the provider, decoded the same packets without error. RMS agrees within 0.1 dB on every stem. Peaks are identical on the CELT-dominant stems 0–3 and within 2.2% on the hybrid (SILK+CELT) stems 4–7, where decoder implementations legitimately differ.

The TOC is encrypted, so the identity of `menu_music_om7_rev2.awc` (TOC hash `0x32AE91A2` = `joaat("menu_music_om7_rev2.awc")`) among these banks is still open. It needs a runtime receipt of the stream header pointer at `0x0837CF5D`, matched to these file offsets through the mounted range.

## Reproduce (CPU only)

```text
set CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r52-u11
cargo build --release --offline --manifest-path crates/sv-awc/Cargo.toml
sv-awc-probe scan  $SKYLINEVICE_DUMP/audio_concat.rpf --min-channels 8
sv-awc-probe decode $SKYLINEVICE_DUMP/audio_concat.rpf a904d80 [--wav-dir <private dir>]
py -3.12 -I tools/census/r52_u11_awc_ffmpeg_crosscheck.py --archive $SKYLINEVICE_DUMP/audio_concat.rpf --offset 0xa904d80 --scratch <private dir>
```

WAV and Ogg output is title-derived audio and stays local.
