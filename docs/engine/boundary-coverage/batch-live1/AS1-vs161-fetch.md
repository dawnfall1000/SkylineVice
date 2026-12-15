# Brief AS1: VS161 (portal volume) vertex fetch as an audited fetch case

## Diagnosis (director, live3o)
AR's portal pipeline refuses: `VS161/PS345 pipeline: 0xe4: unsupported: shader reformats V# from load at 0x7c` (`sv-shader/src/reflect.rs:1555`). VS161 `vs_portal_volume_d6ad0ea3_Wrapped` (deferred_tiled, family 0, ordinal 161, stage key `d143205742476d5d`, `target/shader-cache/r380/in/40000-0-161-d143205742476d5d.sga`) is the retail embedded-fetch pattern documented in `sv-shader/src/fetch.rs`:
- `s_load_dword s4, s[14]` is the attribute table word;
- `s_load_dwordx4 s32, s[12]` is the stream V#;
- bits 0..4 V# index, 5..6 routing, 7..13 format override, 14..25 offset, bit 26 vertex/instance;
- a single `buffer_load_format_xyz` at `0xe4`, then `s_endpgm` at `0x1b4`.

The identical shape is already an audited case: `CASES` ordinal 7018 (`loads: &[(0xec, 0, 0, 0, 3)]`, `roots: [4, 6]`, inputs `[0x30900]`). The generic `fetch::stream::prepare` returns no fetches for VS161 (one of its silent bail-outs), so reflection reaches the reformat refusal. Measured: `fnv1a64(code[..0x1b4 + 4])` = `0x44b16428d3f1ad2d`, 440 bytes (code from `sga_code.exe`).

## Change (worktree `G:/sv-wt/AS1-vs161`, branch `w/AS1-vs161` from `integ/live1`)
1. Add a `Case` for ordinal 161 to `sv-shader/src/fetch.rs` `CASES`: `end_pc 0x1b4`, `hash 0x44b16428d3f1ad2d`, `roots [4, 6]` (V# table at user dword 4 → s12, attribute table at 6 → s14), load `(0xe4, semantic 0, Location 0, table slot 0, 3 components)`. `inputs` = the stage's FXDB input semantic words: read them from the mounted FXDB (`reflect_probe` / the FXDB loader under `--features fxdb`, archive `G:/gta6-app0/shaders.rpf` member offset `0x40000`); do not guess. Confirm the FXDB attribute remap with `extension_slot` (semantic 0 → slot 0), as the other cases do. If the inputs or remap differ from the 7018 shape, stop and report the actual values.
2. Unit test (pattern of the existing fetch case tests): lowering VS161's code through `fetch::prepare` yields one `Fetch { location 0, EngineSemantic(0), 3 }`, and reflection no longer refuses at `0xe4`. Use the local SGA file through the existing test-data mechanism the other cases use (if they embed bytes, embed VS161's 440 bytes the same way).

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only; you may run the read-only tools `G:/sv-target-workers/release/{reflect_probe,disasm,sga_code}.exe` on the local SGA files; commit named files only).

Verify (director): `cargo test --release -p sv-shader fetch`; boot: `MV-08 portal draws recorded`.
