# Engine Map site

Static React site for the public decompilation knowledge base. It holds names,
locators and usage notes only. It contains no game code, no disassembly and no
assets, and nothing in it runs the game.

## Run

```
npm install
npm run dev       # validate data, then start the dev server
npm run build     # validate data, type-check, build to dist/
npm run check     # validate data only (use this in CI)
```

## Data

Everything the site shows is generated from `data/`:

- `builds.yaml`: supported executables. Addresses are keyed by build id.
- `modules.yaml`: libraries (linker-level groups with a link slot per build) and
  modules (functional labels).
- `entries/*.yaml`: one list of entries per file. Each entry has a `locate` half
  (anchors and per-build addresses) and a `use` half (role, contract, gates, notes),
  plus `calls` edges, a library with how it was assigned, a module and an evidence level.

`scripts/build-data.mjs` validates the data and writes `src/generated/data.json`.
Errors fail the build: unknown ids, bad addresses, and a `link-slot` claim whose
address is outside that library's slot. Warnings become the "Open work" list on the
browse page: entries without an anchor, without a library, or assigned by name only.

## Bulk import

```
node scripts/import-ida-names.mjs [--names <name list>] [--rmap <rmap modules dir>]
```

By default reads the canonical PS5 retail names.tsv export. The --names flag also accepts the older Markdown list. Converts the analyst name list into entries under `data/entries/imported/` (one file
per module) and puts rule-generated labels (shader blobs, import call sites, jump
tables) into `data/tables/generated-labels.yaml`. Public names drop the `Retail`
marker; the original name is kept as an alias. Function starts become `function`
entries, names inside a function become `site` entries that point at their function,
and addresses outside code become `data`, `vtable` or `table`. A library is assigned
only when the address is inside that library's link slot. Imported entries are marked
`unreviewed`. Hand-written entries in `data/entries/*.yaml` win over the import; to
edit an imported entry, move it to a hand-written file first.

## Pages

- `/`: browse and search, group lists, open work.
- `/entry/:id`: one entry.
- `/group/lib/:id`, `/group/mod/:id`: members and boundary of a library or module.
- `/map`: function map built from the `calls` edges (hand-written ones plus
  `data/edges/static-calls.yaml`, generated from the disassembler's call graph). It
  never draws every function at once; it has four levels:
  - overview: modules or libraries as boxes with the calls between them added up,
    as a graph or as a sortable matrix;
  - group (`?group=mod:<id>` or `lib:<id>`): one group's functions, with every other
    group folded into one box on the calling or the called side;
  - link: exactly which functions of one group call which functions of another;
  - focus (`?select=<entry id>`): one function and what is within a few calls of it.

  Functions with many callers are treated as shared helpers and calls into them are
  hidden unless switched on, because they tie every group to every other.

## Renderer coverage

Open `/#/renderer` for the PS5 1.00 static boundary treemap. One tile represents
one inventory site, grouped by the target subsystem. The percentage counts
sites intercepted at the caller, target or site plus those covered by internal
patch or stock-path rules. It does not measure rendered frames or GPU completion.

Refresh the checked-in snapshot from a PS5 1.00 boundary scan with
`node scripts/import-renderer.mjs ../target/world72zfc` (replace the directory
with the desired report). The importer verifies the inventory and edge hashes,
joins every site once and checks the status totals. It publishes only names,
addresses, branch kinds, classifications and scan metadata. The date comes
from the edge file modification time. Normal site builds need no local scan.

## Maintainer refresh

Every imported entry needs an anchor on the pinned build. The refresh checks each location against the original ELF load segments and stores the result in `data/pinned-map.json`. File-backed locations include a SHA-256 digest of up to 16 bytes. Zero-filled locations use a segment and offset. A direct jump names its target. An indirect jump names only the pointer slot. Where available, the map includes a containing function, caller or data reference. These checks locate entries independently of role review.

The public map contains no argument samples. See [AnyKyty diagnostics](../tools/anykyty/README.md) for local import tracing.

The **AnyKyty import trace** filter shows the last published reference capture. A site count records observed import calls at one decoded instruction. A producer count includes all such sites in that function. The counts overlap. A missing count means the snapshot gave no matching evidence. The snapshot is independent of the current native renderer scan and survives normal refreshes.

For the pinned executable, a matching original instruction window in the installer manifest also anchors an entry. The stock-window recipe records a digest and length for independent verification. Only an observed staged branch earns the installed hook badge.

The map accepts an installed hook as a verified anchor on the pinned build. Select **Hook verified on pinned build** to browse these entries. The check compares the exact named instruction in the baseline and staged PE and follows a changed direct call or jump into executable `.svtext`. A nearby patch or a hook-like name does not qualify. This verifies installation. Runtime execution and review of the engine role have separate evidence.

`data/anchors.json` contains the PE hashes, branch destinations, scheduler registration recipes and unique AGC import signatures. The refresh promotes matching labels from the generated tables into searchable entries. It requires the pinned ELF, Python Capstone, the module dump and `target/rdecomp/agc-callsites.tsv`. The public build checks that every installed hook has a map entry and that the renderer snapshot matches the staged hash.

From community-site in the Windows workspace after staging a renderer and exporting IDA, run `npm run refresh` followed by `npm run build`. The refresh reruns the boundary census, checks both PE hashes, imports renderer coverage and the engine map, and validates entries. To name the receipt directory use `npm run refresh -- ../target/city1-coverage`. Commit the generated data with the corresponding renderer changes. The public builder only needs the checked-in snapshots.


### Installed hook documentation

The PS5 build joins each verified installed call or jump to a reviewed row in
`data/contracts/*.json` by original ELF VA. The generated IDA files can be
refreshed independently. Each row gives the eight-digit hex `va`, what the
installed handler does in `role`, its `inputs` and `outputs`, and the repository
path of the implementation in `source`. Include skipped work, continuation,
side effects and failure returns where applicable. A verified installation
does not establish that a path ran or produced visible output.

Run `node --test scripts/*.test.mjs` to test the loaders and
`npm run check` to check publication coverage. Missing
hooks are listed by address. Inactive rows are retained for review and never
attached to a stock location. Existing engine descriptions remain in Notes.

For reviewed blocks, retained functions and original targets, add a row in
`data/coverage/*.json` with `va`, `role`, `inputs`, `outputs` and a repository
path in `source`. A caller block describes the operation inside the caller.
Other orange rules describe the target. Each build requires complete fields
for both the covered operation and the original target. Caller pages group
the exact call addresses by operation and target. An unnamed caller keeps
its unreviewed status until its own contract is established.

The renderer inspector links to the intercepted address on each installed
edge. A caller cut uses the caller entry, a callee cut uses the target entry
and a site arm uses the call instruction. The refresh verifies each of these
against both PE files even when canonical IDA has no name for that address.
Labels generated from renderer edges are navigation aids. A later canonical
name supersedes the generated label without losing the VA-based contract.
Standalone site builds need only this directory. The full repo also checks
that each implementation file exists.

## Flow Map

The `#/flow` page uses one ordered stock Kyty capture. The URL accepts
`?seq=5` after the hash route. Grouping collapses adjacent calls on one
thread. Stepping always selects a single event and its own captured stack.

After generating the site data, rebuild the checked-in capture from the
repository root with the pinned ELF and mapped function ranges available.

```powershell
py -3.12 -B tools/anykyty/boot_flow.py target/svtrace/city125-stock/session.jsonl community-site/data/boot-flow.json
py -3.12 -B -m unittest tools.anykyty.test_boot_flow
```

The export keeps the first sequence number and alternating nanosecond
deltas and path indices. Each path references one anonymized thread,
an import and an outermost-first array of frame indices. Frames hold the
return address, decoded call site and containing function. Raw arguments,
registers and host thread IDs stay local. The exporter rejects sequence gaps,
clock reversals and non-title frames. Keep the capture label in FlowPage
in sync if replacing the source. Never merge independent boots.
