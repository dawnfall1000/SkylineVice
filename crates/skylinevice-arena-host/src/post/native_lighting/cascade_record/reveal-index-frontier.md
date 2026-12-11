# Historical reveal sampled-index frontier — RESOLVED

Sourcec65dd5cd and scene13 service11c1175e close this frontier; checked all18 direct-binding implementation is delivered in [delivery.md](delivery.md). The following is the preserved original diagnosis, not current admission policy.

The checked argument allocation/producer/storage/output joins do **not** close the
native source of every sampled-table index. This contradicts an inference in the
original implementation brief, not the recovered 800-byte/25-slot argument ABI.
No title/GPU run was used to discover this issue.

## Independently inspected original source

Read-only existing task0 disassembly:
`D:/SkylineVice/.worktrees/t_4864aa68/target/selected-joins/{5-137,5-138}.isa`.
Original shader identities are already pinned in `../contracts/evidence.json`
under `stage_identities["5:137"]` and `["5:138"]` (not the PS ordinals):

| CS | Original code SHA256 | Actual source-index path |
|---|---|---|
|137|2523ed941f46191d941c558a15a995d6b28800207b095a1b1485f1cb9ab8d980|PC2C90 loads USER2+6B8 pointer; PC2CA0 loads its u32+218 into s22; PC2CC0 shifts s22 by5; PC2CD4 fetches an eight-dword image descriptor through the USER0+10 bank loaded at2C68; image sample at2CE0.|
|138|42be3abdab534a5a328bb3ce54f06036b25067257a2af7b7fb07a88757db18df|PC1A44 loads u32+218; PC1A64 shifts s22 by5; PC1A78 fetches the descriptor through the bank loaded at1A38; samples follow.|

These are concrete index-producing loads, not a proof that a dense native table
can be indexed with that original word. The full remaining 16 variants still
need their exact source-index/consumer census; they must not be inferred to have
identical PCs from these two examples.

## CPU binding join already checked

* `contracts/semantic-routes.tsv`: common class-F hash **BC56297B** is the pointer
  semantic at6B8 (source block/user SGPR changes by pass).
* Original `P:0252BD20.c:262`: class3 registration3159763323 (BC56297B) writes
  `word_B9AAE5C`.
* `P:009289C0.c:52–65`: this semantic binds the actual engine buffer object
  **&qword_B9AAE60** as a constant slot, not a native image ordinal.
* `P:041FD000.c:2065–2073`: the buffer is initialized as34×16=544bytes,
  with initialization data passed through a stack-local pointer. This confirms
  that+218 is inside the real source block, but does **not** identify the actual
  image/view producer represented by that word. The decompiler's aliased stack
  pointer is not sufficient to invent its value or its engine resource identity.

The original source/ELF/archive exist. No claim is made that this fact is lost or
impossible to recover. Under the worker's finished-diagnosis contract, the parent
must close that producer (including initialization/refresh and the view lease)
then provide the exact source-pinned adapter/typed native publication.

## What the actual implementation refuses

`PreparedCompute::prepare` verifies original code/header/selector and local size,
then calls `require_original_stage_without_arrays` **before** the binding callback
or pipeline creation. Any original dynamic descriptor/RuntimeSampledImageArray
is a named unsupported native-index path. There is deliberately no unsafe
`prepare_with_arrays` escape hatch. A `SampledArrayProof` verifies count and
ordered descriptor contents, not the provenance of the index computed by stock
ISA; it alone cannot authorize reveal.

`PreparedReveal` still implements all18 exact argument slots, selected shader
storage/list/image joins, resource epochs and real indirect recording/barriers.
It cannot currently be constructed successfully from all18 original stages:
the source-index frontier above prevents false full-reveal admission. The new
CS124 N1 adapter does **not** solve this independent common-constant+218 input.
Do not bind a dummy texture, preserve console heap words as native ordinals,
force a gate off, omit a variation, or treat a ready label as output.

## Exact resume requirement

Provide the engine resource identity and publication represented by
BC56297B+218, plus the complete original CS137..154 indexed fetch census. A checked
adapter must leave numeric neighbors/control flow unchanged and replace only
its console resource representation with a native ordinal or direct native
binding backed by that real leased producer. Feed that representation through
the existing shared TiledPipeline/BindTables/ring. Then author/compile original-
source transform/reflection and argument→consumer fixtures; the parent alone
executes tests/GPU/title. This is a new diagnosis input, not a request for a human
architecture choice.
