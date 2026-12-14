# Canonical IDA batches and the renderer module map

After the verified canonical publication, text export, pseudo-C refresh and pool update, run `py -3.12 -B tools/zword/retail.py sync` once. See `docs/howto/zword.md` for conflict handling.

Use when folding worker findings (names, roles, vtables) into `_decomp/ps5-retail/retail.i64`. Single writer, one batch, one save, one reopen.

## Fan-out for a whole-binary map

- One shared BRIEF with an exact shard schema: `names.tsv` (`va kind name module role evidence confidence existing_name`), `ranges.tsv`, `vtables.tsv`, `summary.md`; a fixed module vocabulary; `not-renderer` is a valid answer.
- Split into topic packages (device/AGC callers, present, vtables, effects registry, Scarlett cross-match, GPU memory, texture, buffer, shader/state, command context, phases, UI, post, lighting, environment, RT, globals, streaming-GPU, grmodel, module layout) plus address sweeps covering all of .text and the data tail.
- Expect 20-25 min per IDA run when dozens of idat instances share the disk; each worker needs its own `retail-ro.i64` copy.
- Binary facts the shards established: no RTTI or `rage::` strings; IDA leaves `.data.rel.ro` vtables zeroed, so slot targets come from the ELF RELA relative relocations; `.text` is hot-to-cold ordered up to ~`0x4357790` and link-ordered after it, so each RAGE library has a hot part early and a cold part at its link position (grcore cold run ~`084DF900-08553620`). Outputs live in `target/rmap/<pkg>/`.

## Merge shards into one batch

1. Load every shard's `names.tsv`; key by VA.
2. Reject placeholder/structural names as names (keep their role as comment): `sub_`/auto prefixes, `*_<hex VA>` suffixes of 4-8 digits, `...At<8 hex>`, `plt_*`, `UnknownRenderer*`, `GameCode_*`, `*_StrRef`, `Place*Resource_*`, `*Helper_<VA>`, `*If_SlotNN`, `RenderPhaseTypeN_Slot*`. Sweeps emit tens of thousands of these labelled `verified`; check name-pattern frequencies per shard before trusting a count.
3. Rank topic packages above address sweeps regardless of confidence label, then verified before inferred; inferred sweep rows become comments only.
4. Record conflicts (chosen name + alternatives in the comment); keep existing analyst names and add the new name as an alias.
5. Emit comments only for renderer rows and named rows; absence-based `not-renderer` rows are noise in canonical.

## Apply, verify

1. Back up canonical (`retail.i64.bak-<date>-pre-<round>`), hash both.
2. Dry run the apply script on a hash-identical private copy, then a read-only reopen verify (DBFL_KILL) that checks every name and comment. Only then write canonical.
3. Apply rules: rename only addresses whose current name is auto (`not has_user_name`); never force a duplicate (log `taken by`); append repeatable comments (function comment at function starts), skip if the batch marker is already present.
4. Globals inside a larger IDA-guessed data item (e.g. an auto `ymmword_` spanning several real globals) cannot take a name at an interior address: undefine the auto item (`del_items(head, DELIT_SIMPLE, size)`) first; if the head is analyst-named, a struct, or code, annotate the head with `+0x<off> (<va>): <name>` instead. Run a second pass for names that a neighbouring split let IDA re-cover.
5. On error set DBFL_KILL so a partial batch is never saved; otherwise exit normally so IDA saves. Reopen canonical read-only and require all names/comments present; list any residue explicitly for the next batch.


## Apply IDA queues with every integration

Workers only write `target/ida-queue-*.json`; nothing reaches the canonical `retail.i64` unless the parent dispatches a single-writer batch, and no other step in the loop does it, so names silently pile up across rounds. Dispatch the batch worker in the same turn as each integration merge. Its brief: merge every queue into one table (`target/ida-batch-<rounds>.tsv`; queue shapes vary: `va`/`ea`/`elf_va`/`addr`/`pe_rva` (minus 0x10000), name, `comment`/`note`/`evidence`/`limits`, expected bytes under `expected_elf_head_hex`/`expected_hex`/`bytes`/`original_bytes`, and a `{package,note,items}` dict); resolve conflicting names per address (most specific evidenced name wins, others become aliases); check build identity against `eboot.elf`; apply on a scratch copy with byte checks, renaming only default names and keeping analyst names with the new role as a repeatable-comment alias; skip names that land mid-instruction; save, verify in a fresh launch, back up the canonical, swap with a same-volume move; move consumed queues to `target/ida-queue-applied/` and leave queues that appeared mid-run for the next batch. The cycle script lists pending queues among its final reminders.
- Role reviews: when a worker reviews disputed roles of existing analyst names, its queue must say explicitly `rename` for each address it wants renamed; the batch renames a non-default name only on that flag (old name kept as an alias) and otherwise updates the repeatable comment. IDA caps comment length: when an existing comment leaves no room the batch writes a short alias note and the full evidence stays only in the batch TSV, so trim stale comments first when the evidence matters.

## Canonical IDA apply (learned)

- When IDA saves the canonical `retail.i64` while another process is reading it (for example, a worker copying it to a private scratch copy), IDA cannot replace the file. It prints "Leaving database unpacked and packed copy in retail.$$$", and the receipt records the old digest. Check that the hash changed after every apply. If a `.$$$` file appears, move the old `.i64` aside, promote the `.$$$`, and verify against the actual new digest. Apply only while no worker is copying the canonical database.

- Process, writer-conflict, relocation and indirect-call rules for canonical applies: skill `skylinevice-canonical-ida-batch`.
