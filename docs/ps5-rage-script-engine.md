# RAGE scripting: PS5 retail, Leonida and Americas

Addresses below are original **ELF virtual addresses**, not converted PE RVAs. Menu addresses are relative to their own images. All results are static. Neither menu was executed. No runtime or IDA database edits are required to reproduce the maps.

## Retail interpreter → native handler

`0x0124F3E4` publishes the execution object in TLS, calls `0x00F8ECA0` at `0x0124F3EC`, and restores the previous TLS pointer on return. Inside the interpreter, `0x00F8ED27` reads a 16-bit opcode; the adjacent operand bytes are transformed separately. At `0x00F8ED92..EDA9`, the index is `(opcode * 0x3315) & 0xFFFF`. The pointer table at `0x09ED8230` contains 530 consecutive ELF relative relocations to 484 distinct interior labels. The exported encoding for a slot is the modular inverse, not a guess based on handler order. Aliases retain their separate slots.

`0xCD1F` selects slot `0x8B`, retail `0x00F953F0`. The handler takes the low 32-bit operand as an unsigned offset, adds the qword at `0x0E5462E0` (`0x00F95442`), constructs a stack-local call context, then calls the result at `0x00F954D4`. Its first two pointers are argument and return storage; the next two 32-bit fields are argument and result counts. The argument pointer is the VM stack top minus eight times the argument count; the return pointer is null when no result is requested. This instruction path does **not** look up the handler by hash. At `0x0239EA7D..EAA1` the title conditionally publishes the native base, computing a code anchor minus the XOR of a rotated program field and another program field. At `0x0239EAB2..EAD2` the same routine stores the program into object slots `+0x270/+0x278` and increments its reference count. Do not equate the native-base global's contents with any fixed runtime address without a witness.

## Americas' lookup table

In the FW 7.xx PRX, the search at `0x29570` operates on a sorted 16-byte table, 6,472 rows. `0x295D0` searches it; `0x296CD..296E0` reads the 32-bit handler offset from row `+8`, adds the stored title base, and calls the result. This menu-owned index is not evidence that the game registers natives by hash. The menu also contains a separate function-pointer resolver/cache at `0x29910`; it is not the table used at `0x296CD`.

For **6,469 rows**, the indicated retail entry is exactly the start of an ELF unwind range, and the same 64-bit literal occurs **inside that range**. This verifies address/literal correspondence; it does not name every routine or show that every native executed. Three rows fail the entry test: `0100000000000000` at `06C97746`, `3F800000FFFFFFFF` at `06B84046`, and `AAAAAAAAAAAAAAAB` at `06B8615A`. Do not promote those rows on literal matches. The old 4,623-row opcode-pattern search is superseded, not added to this count.

The 13 inferred names in the Scarlett `_decomp/script7/symbols-1.0.2.1.tsv` all match retail by exact 64-bit hash. Examples: `PLAYER_PED_ID` → `06C7C1D0`, `GET_ENTITY_COORDS` → `06B5D2E0`, `GET_ENTITY_HEADING` → `06B5EAF0`. Name confidence remains that of the source; no Scarlett addresses were reused. The Americas diagnostic independently pairs `SET_VEHICLE_PRESET` with `6641A3E95C5A9BCF` (`06DB2DF0`). Its negative signed dword branch at context `+0x10` writes the literal through context `+0` **then rejoins the ordinary body**; do not describe it as a side-effect-free query.

## What Leonida actually calls

The embedded ELF starts at outer file offset `0x8EBE0`. Inside it, the animal diagnostic block calls `0x38F89` at `0x23439` with `EDI=0x06B5FA60` and argument count 3. That helper builds the args/result/count context and calls the supplied offset plus `0x400000` at `0x38FF4`. The Americas row for the same retail target has hash `BA3B9AE430D463F9`, independently present inside the retail function. Two other branches in this menu code use `06D1DB30` (`E9500D321E10C3ED`, through the four-slot helper at `0x43FC8`) and `06B5D3F0` (`158C3F087DC97878`). Thus the shown Leonida path calls retail native wrappers directly, not by executing VM bytecode. The gameplay name of each individual operation is not established by proximity to the animal diagnostic.

A bounded static sweep finds 559 candidate direct call/tail-transfer sites to those two helpers; 529 have a nearby straight-line constant destination matching one of the retail ranges (216 distinct). Remaining sites are not labeled. This is coverage of two helpers, not every menu feature or path.

## Thread collection, not the VM execution object

Americas reads a pointer array at title `0x0E546320` and a 16-bit count at `0x0E546328` (`0x1B5CA..1B5D2` in PRX). Independently, retail grows/copies the pointer array at `0x0262C4FB..C539`, iterates it at `0x06E52D15`, skips zero IDs at `+0x350`, and branches on state at `+0x34C`. For state 5/6 it calls virtual slot `+0x58`; another eligible path calls slot `+0x20` at `0x06E52DE6`. Shutdown calls slot `+8`, frees the array and clears count/capacity (`0x06E3090E..0953`).

The PRX diagnostic at `0x1C59C..1C6EF` reads thread `+0x270` as program, `+0x2C0` as statics pointer, `+0x2D8` as the byte it labels live, `+0x34C` state, `+0x350` ID, and program `+0x118` as the byte span used to validate statics. The retail pool, ID, state and program pointer have independent evidence above. The meanings of the live byte and size field remain menu-attributed. The collection element, program and interpreter execution object are not interchangeable types.

## Reproduction and limits

Use `tools/census/menu_native_map.py <Americas ZIP> <retail ELF> <out.tsv>` and `tools/census/retail_script_dispatch.py <retail ELF> <out.tsv>`. Both pin input identities and verify the full TSV on readback. For the local `target/v1002-backport/eboot.bin`, the executable SELF segment contains byte-identical copies of the entire interpreter unwind range and all 6,469 matched native ranges at their corresponding offsets. The executable segment as a whole is **not** identical. This comparison does not authenticate the provenance of the backport or establish equivalence to every update.

Unresolved: semantics of the remaining opcode bodies, names for most native hashes, the concrete virtual target from each thread subtype into VM execution, how the negative native context is produced, and runtime reachability. No runtime traces were inferred from static imports or diagnostic strings.
