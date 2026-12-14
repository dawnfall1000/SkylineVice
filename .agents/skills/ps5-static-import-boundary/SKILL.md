---
name: ps5-static-import-boundary
description: Use when matching ELF imports to converted PE slots.
---

- Parse ELF dynamic relocations, preserve NID library/module scope, and separate imported objects from functions.
- Distinguish the ordinary Windows IAT from a relinker's guest GOT. Match emitted startup lookup and write instructions to ELF slot RVAs; validate ordered searches against staged exports and bundled guest PRXs, recording the provenance of any reference binaries.
- In SkylineVice, join `evidence/ps5-library-sites.tsv` and validate direct calls and tail jumps against stock bytes. The relinker registry may count the PLT thunk instead of callers.
- Match Kyty HLE by scoped NID with its `SymbolDatabase` normalization. Verify registration scope where preprocessor branches break lexical brace parsing. A fixed-size packet query is real if consistent with its writer; unresolved fallback thunks are not implementations.
- Verify native bypass at an actual engine patch site rather than assigning whole-library coverage. A stock import slot and a native per-caller bypass can coexist.
