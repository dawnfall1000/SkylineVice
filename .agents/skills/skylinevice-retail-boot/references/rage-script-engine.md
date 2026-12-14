# RAGE script engine on the PS5 retail build

How to find and dump the script VM, the natives and the compiled scripts. Split the work four ways in parallel (VM and opcodes, native table, native names, script assets) and share through `target/script/`.

## What differs from the PC knowledge

- Do not look for native registration by hash. PS5 compiled scripts call natives by direct address: the NATIVE opcode (slot 139) operand is the handler's ELF VA (every one is an exact `.eh_frame_hdr` function start, zero shift). The interpreter adds the image base and calls through a register. Old Scarlett offsets and keys do not apply.
- Opcodes are obfuscated per build: decode as `raw_u16 * 0x3315 mod 2^16`, operand bytes as `(stored XOR cycle_key) * 0x6d mod 256`, then prove each mnemonic from its handler in the opcode table (ELF `0x9ED8230`, NATIVE handler `0xF953F0`, dispatch `call r12` at `0xF954D4`, text multiply sites in `0xF8ECA0`). Never assume PC opcode numbering.
- The two operand bytes after a NATIVE address are the argc/retc candidates; confirm against the handler's call-context reads.
- Names: each native wrapper has a sign gate (`cmp dword ptr [ctx+0x10],0; js`) whose branch stores a 64-bit `movabs` constant to `**ctx` (example `0x6ADF2B0` -> `0xA8423A60990371F0`). That constant is the join key to the public native databases; establish its hash generation by matching a sample before naming everything.

## Where the scripts are

- Compiled scripts are `.zscript` entries in `G:/GTAVIPS5/pack/story000/story000_script_concat.rpf` and siblings, raw-deflate coded; the extractor in `tools/script/` (branch `script/assets`) reads them through the archive layout. About 750 programs, about 6,800 distinct native addresses used.
- Scripts listed only as `hash_XXXXXXXX` get names from string operands of other scripts (start-script calls) and data files, hashed with the archive's name hash.

## Deliverables per package

`opcodes.tsv` and VM struct layouts; `natives.tsv` (va, hash, argc, retc, size, stub, referenced) plus a full-ELF sweep for unreferenced wrappers; `natives-named.tsv` and `natives.h`; `scripts.tsv`, per-script native usage and listings. Each package also writes an IDA queue JSON for the parent's single-writer batch.