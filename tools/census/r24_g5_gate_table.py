"""R24 package g5 gate table: row 189, row 175 and ProcessDeferredRendererOperations.

Usage: python -I tools/census/r24_g5_gate_table.py <repo> <worktree> <walker-out-dir> <out.tsv>

Inputs
  <walker-out-dir>/static_producers.json   tools/ida/ps5_producer_census.py output for roots
                                           0x081E7720 (row 189), 0x0449DB90 (row 175), 0x000227E0
  <repo>/target/census/census.tsv           r21 per-producer coverage (native|guarded|uncovered)
  <repo>/target/census/menu-x1-observed-producers.tsv   producers executed in the stock menu run
  <worktree>/tools/title-startup/installers, crates   VA index for owner attribution

Every walker producer becomes one row (kind from the r21 census join; rows absent from the
census are classified by an exact installer VA hit, else uncovered). Hand-audited owner
refusal rows come from MANUAL below. The classification is deliberately conservative: a
site is `native` only when the census or an installer window names that exact site.
"""
import collections
import csv
import json
import os
import re
import sys

HEADER = ["pkg", "root", "site_elf", "function", "kind", "owner", "condition",
          "stock_evidence", "observed_or_static", "fix_status", "note"]
ROOT_NAME = {"0x081E7720": "row189:081E7720", "0x0449DB90": "row175:0449DB90",
             "0x000227E0": "deferred:000227E0"}
# Console-free or provider-served bank: sceAgcCreateShader is an AnyPS5 provider import
# (row189-provider-inventory.tsv); the bank is CPU records lowered via startup_toolkit_ops.
STOCK_SAFE_FUNCTIONS = {"00001340": "InitAgcToolkitProgramBank builds CPU program records through the "
                        "provider-served sceAgcCreateShader; its consumers are lowered in "
                        "startup_toolkit_ops.rs (LIVE table) and never reach console metadata"}


def build_index(worktree):
    idx = collections.defaultdict(set)
    hexpat = re.compile(r"0x([0-9A-Fa-f_]{4,10})")
    bare = re.compile(r"(?<![0-9A-Za-z_])([0-9A-F]{8})(?![0-9A-Za-z_])")
    for base in ("tools/title-startup/installers", "crates"):
        for d, _, files in os.walk(os.path.join(worktree, base)):
            if "__pycache__" in d:
                continue
            for f in files:
                if not f.endswith((".py", ".rs")):
                    continue
                path = os.path.join(d, f)
                rel = os.path.relpath(path, worktree).replace("\\", "/")
                with open(path, encoding="utf-8", errors="ignore") as fh:
                    for n, line in enumerate(fh, 1):
                        for m in hexpat.finditer(line):
                            try:
                                idx[int(m.group(1).replace("_", ""), 16)].add((rel, n))
                            except ValueError:
                                pass
                        if f.endswith(".py"):
                            for m in bare.finditer(line):
                                idx[int(m.group(1), 16)].add((rel, n))
    return idx


def first_py(idx, va):
    hits = sorted(h for h in idx.get(va, ()) if h[0].endswith(".py") and "/tests/" not in h[0])
    return f"{hits[0][0]}:{hits[0][1]}" if hits else ""


def stage(p):
    for key, hops in p["paths"].items():
        if key.startswith("0x081E7720") and len(hops) > 1:
            return f"{hops[1][1]}"
    return ""


def classify(repo, worktree, outdir):
    producers = json.load(open(os.path.join(outdir, "static_producers.json")))
    cen = collections.defaultdict(list)
    with open(os.path.join(repo, "target/census/census.tsv"), encoding="utf-8") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            cen[r["producer_va"].upper()].append(r)
    obs = set()
    with open(os.path.join(repo, "target/census/menu-x1-observed-producers.tsv"), encoding="utf-8") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            obs.add(r["producer_va"].upper())
    idx = build_index(worktree)
    rows = []
    for p in sorted(producers, key=lambda p: p["site"]):
        site = p["site"].upper()
        roots = sorted({ROOT_NAME.get(k.split(":")[0], k.split(":")[0]) or "" for k in p["paths"]})
        st = stage(p)
        root = "+".join(roots) + (f" stage {st}" if st and "row189:081E7720" in roots else "")
        found = cen.get(site)
        observed = site in obs
        sink_owner = first_py(idx, int(p["sink"], 16))
        exact = first_py(idx, int(site, 16))
        note = f"{p['site_kind']}; sink {p['sink']} {p['sink_name']}"
        if p["function"].upper() in STOCK_SAFE_FUNCTIONS and not exact:
            kind, owner, fix = "stock-safe", "provider import (AnyPS5)", "closed"
            note += "; " + STOCK_SAFE_FUNCTIONS[p["function"].upper()]
        elif p["function"].upper() == "000227E0" and int(site, 16) >= 0x22DF0 and not (found and found[0]["coverage"] != "uncovered"):
            # Every site after 00022DF0 sits behind the normalized-group cut: count zero skips
            # the decoder body (22DE7), a native claim skips it (31964), anything the owner
            # does not admit stops (UD2). Console packet emission is therefore never reached
            # natively; it is not replaced either.
            kind, owner, fix = "guarded", "prim/attach_ps5_reader_deferred.py 00022DF0 cut", "open"
            note += "; behind the 22DF0 gate: typed op records and unknown range flags still STOP (see MANUAL rows)"
        elif found:
            kind = found[0]["coverage"]
            owner = found[0]["nearest_module"]
            fix = "closed" if kind == "native" else "open"
            if kind == "uncovered" and sink_owner:
                note += f"; sink primitive has an installer owner ({sink_owner}); this caller's admission shape is not verified, unclaimed callers replay stock"
        elif exact:
            kind, owner, fix = "native", exact, "closed"
            note += "; installer window named by VA only (not in r21 census)"
        else:
            kind, owner, fix = "uncovered", "", "open"
            if sink_owner:
                note += f"; sink primitive has an installer owner ({sink_owner}); admission for this caller unverified"
        evidence = ("menu-x1 producer executed in stock menu run" if observed
                    else "static may-reach only (r24-g5 census walk, depth 40); not in menu-x1 producers")
        rows.append(["g5", root, site, f"{p['function']} {p['function_name']}", kind, owner,
                     p["site_kind"], evidence, "observed" if observed else "static", fix, note])
    return rows


# kind, owner, condition, evidence, observed, fix, note  -- hand audited against the Rust owners
MANUAL = [
    # ---- ProcessDeferredRendererOperations (000227E0) normalized-group owner and deferred ops
    ("deferred:000227E0", "00022DF0", "ProcessDeferredRendererOperations normalized group (range records 0x20/0x40/0x60)",
     "owner-refusal", "prim/startup_reader_deferred.rs barrier_group (+ attach_ps5_reader_deferred.py)",
     "range record low-29 bits outside {0,0x40} -> 'unlowered deferred record' -> STOP",
     "22EE5..22EF8 counts bits 5/6; 23006 test r15b,60h; 230E7 maps bit5->0x20380 and bit6->GCR 0x20; 23127 one global AcquireMem; handoff-bindblock.md already accepts 0x20|0x40|0x60",
     "static", "closed", "r24-g5: barrier_group now admits 0, 0x20, 0x40, 0x60 and records one same-queue memory barrier for any nonzero"),
    ("deferred:000227E0", "00022DF0", "normalized group with any other range flag (bits 8/10 lanes, 0x1000...)",
     "owner-refusal", "prim/startup_reader_deferred.rs barrier_group",
     "flags & ~0x60 nonzero on a non-op record -> STOP",
     "static: bextr lanes at 22EC1/22ECD (bits 8,10) feed the data-range AcquireMem at 2358A; no stock header words captured for the menu run",
     "static", "open", "witness: DEFERRED_NORMALIZED lines of target/census/deferred-witness.cdb on one normal boot (first nonempty group header words); then widen or lower exactly those"),
    ("deferred:000227E0", "00022DF0", "normalized group containing a typed op record (bit 29 set, ids 0..6)",
     "owner-refusal", "prim/startup_reader_deferred.rs barrier_group + deferred-ops.tsv",
     "OP_RECORD set -> STOP for every id (0 materialize, 1 copy, 2 selected image, 3 clear, 4 depth dep, 5 clear, 6 DMA)",
     "menu-x1 stock executed sink sites 0002DDBC (op0 -> 001945B0), 0003E5DB (op1 helper fill), 00038443/000381BB (HTILE/DCC dispatch arms), 00023739, 00023FDF",
     "observed", "open", "typed ops need a verified (header, +8 selector, +10 backing/range) producer; witness: deferred-witness.cdb DEFERRED_NORMALIZED opcode and operand pair; producers of ctx+12690 are 0022AA90/00240EF0 (not observed, not covered)"),
    ("deferred:000227E0", "00022DF0", "deferred recorder off the renderer worker thread",
     "owner-refusal", "startup_output.rs deferred_recorder (WORKER_CONTEXT.binding)",
     "context.binding None -> Err 'deferred operation not on the renderer worker' -> STOP",
     "011F7180 -> 227E0 is reached from scheduler-worker callers (EvaluateRetailCameraAgainstTlsActiveCamera 01964ED6 depth 13-15 from rows 180/181/189 via 05DFC780) as well as the renderer thread",
     "static", "open", "witness: tid/ctx of the first nonempty 22DF0 call on a non-renderer thread (DEFERRED_FRAME_INPUT vs DEFERRED_NORMALIZED); a non-owning context may only be called stock with that evidence"),
    ("deferred:000227E0", "00022DF0", "deferred recorder before first frame / between frames",
     "owner-refusal", "startup_output.rs deferred_recorder (first_frame, deferred_identity)",
     "first_frame None / deferred_identity None / owner changed -> Err 'no native deferred frame' / 'unbound deferred frame'",
     "r23d: regular frame begin declined from epoch 2 (g2 owns begin) so identity may be stale or absent while stock keeps draining",
     "static", "open", "depends on g1/g2 frame begin/end; no independent fix"),
    ("deferred:000227E0", "00022DF0", "deferred call with a context that is not the worker TLS frame context",
     "owner-refusal", "prim/startup_reader_deferred.rs record_on_frame",
     "ctx==0 || ctx!=owner.guest_ctx || ctx!=live TLS ctx -> STOP; menu UI rollover 01A21431 passes HAL ctx R14=[HAL+9BA0], not TLS[-0x28] (static; HAL!=TLS unproven)",
     "01A21269 loads [HAL+9BA0]; 019886B8/0318C8BB read FS:[0]-0x28; startup_output.rs:374 asserts TLS[-0x28]==0 at post-default init",
     "static", "open", "witness: DEFERRED_MENU_ROLLOVER ctx vs DEFERRED_FRAME_INPUT ctx in deferred-witness.cdb; menu UI ownership is g10"),
    ("deferred:000227E0", "08535088", "GraphicsDepthClearAfterDeferredDrain (08534F70)",
     "owner-refusal", "prim/startup_reader_deferred.rs skylinevice_reader_deferred_depth_clear",
     "unresolved backing -> stock; packed not 0x210000|0x310000, mips/layers !=1, format not D16/D32, no creation clear -> STOP; D32S8 mirror token (0645A54B) never resolves a TexFamily root",
     "reached from 0026C174 (initial frame via 026A900) and 0645A54B (mirror); static",
     "static", "open", "mirror D32/S8 combined clear remains the open cut (handoff-reader-deferred.md 'Graphics-clear blocker'); initial-frame single-mip depth is served"),
    ("deferred:000227E0", "0002DDBC", "MaterializeColorTargetClear (001945B0) in typed op 0",
     "guarded", "prim/attach_ps5_reader_chokes.py (native -> UD2)",
     "native backing reaching the stock materializer -> UD2",
     "menu-x1 observed 0002DDBC in stock", "observed", "open", "guard only; lowering needs the typed op 0 producer (see typed-op row)"),
    ("deferred:000227E0", "00001340", "InitAgcToolkitProgramBank first-use construction (23A75)",
     "stock-safe", "provider import sceAgcCreateShader (AnyPS5) + startup_toolkit_ops.rs",
     "lazy bank build on first typed Toolkit program use",
     "menu-x1 observed 9 bank sites (00001394..00001F76)", "observed", "closed",
     "provider NID f3dg2CSgRKY maps shader creation (row189-provider-inventory.tsv); runtime success on the tip unobserved"),
    # ---- row 189 owners
    ("row189:081E7720 stage 025235B0", "025235BE", "VFX vbuffer root + raw alias (025235B0)",
     "native", "sched/startup_row189_vfx_vbuffer.rs prepare",
     "caller return must be 025235C3-class; occupied view cell -> stock; duplicate owner / SIZE > max_storage_buffer_range / allocation failure -> REJECT",
     "static: cold cell, SIZE 0xC000 << storage range limit", "static", "closed", "stock 0xC000 backing; guest view stays null"),
    ("row189:081E7720 stage 025235B0", "002F0F98;002F1472;0092161E;020784B0;02078521;020814FD;023FDEFE;064904D1;02F9266D;02F93028;031D8AD6;031D98FA;06F6DAF2",
     "VFX vbuffer consumer guards (capacity readers, binders, trackers)",
     "owner-refusal", "sched/startup_row189_vfx_vbuffer.rs guard",
     "native owner present when any listed reader executes -> bail 'needs native lowering' -> REJECT",
     "IDA reachability (r24-g5): 031D86A0 (031D8AD6/98FA) reachable from scene batch draw 03256CB0; the others have no direct-call path from regular-callback, menu-ui or row roots (indirect frontier)",
     "static", "open", "witness: any hit on the 13 sites during a menu frame (cdb bp list = these VAs); lower at the bind builders if hit"),
    ("row189:081E7720 stage 025235B0", "0386D4B3", "keyed visibility attachment image 002E002E (producer)",
     "native", "sched/startup_row189_visibility_attachment.rs prepare",
     "return must be 025235F4, guest cell and prior null, recipe options byte-equal, clear zero; duplicate owner -> REJECT; extent over Vulkan limit/format features -> original INT41 class",
     "menu-x1 producer-first-hit lists 0386D430 (stock executes it); shard-row189.md recipe bytes", "observed", "closed", "stock result is the null publication; placement via row252"),
    ("row189:081E7720 stage 025235B0", "025310F1;02531119", "visibility recipe reader in 02530E60 (reached 03C5E790>03C5BA00>02F33780>02530E60)",
     "owner-refusal", "sched/startup_row189_visibility_attachment.rs guard + attach_ps5_row189_visibility_attachment.py",
     "native owner with nonzero extent -> bail 'requires native lowering' -> UD2 (reached inside row 189 itself, IDA depth 4)",
     "IDA: 025310F1 mov rsi,[D069C00]; jz 025311EF skips the two 025238A0 pass registrations at 0253118F/025311DE and the 025234E0 copy; 025234E0 is null-safe and yields zero for the zero +0x13 metadata",
     "static", "closed", "r24-g5: installer selects the registration arm (RSI=1) and emulates 025234E0 for a null-equivalent view; Rust guard returns 1 for owner+nonzero extent; byte test + fixture lines updated, not run"),
    ("row189:081E7720 stage 025235B0", "02523727;02523735;025237A5;025237EE;0252387C", "visibility metadata read and pass registration (2523700)",
     "native", "sched/startup_row189_visibility_attachment.rs guard (REGISTRATIONS)",
     "owner present: allowed only while guest cell==0; otherwise bail", "static; original 025238A0 CPU registration preserved", "static", "closed", ""),
    ("row189:081E7720 stage 025235B0", "011D8BE6;011DC21F;011DC7E3;011EC4B9;02F921E7;02F92362", "visibility cell consumers (11D89B0/11DB0C0/2F921C0)",
     "owner-refusal", "sched/startup_row189_visibility_attachment.rs guard",
     "native owner present -> bail 'requires native lowering'",
     "IDA reachability: 11DB0C0 caller 1917610 only; no direct path from regular-callback/menu-ui/row189 roots (indirect frontier)",
     "static", "open", "witness: any hit of these sites on a menu frame; lower at the shared bind choke once a consumer is observed"),
    ("row189:081E7720 stage 03C5CE50", "03C5CE9E;03C5CFB2;03257B2E", "vehicle depth state key + warmup; gate 03257B2E",
     "owner-refusal", "sched/startup_row189_rest.rs + startup_row189_readers.rs",
     "vehicle cuts inert unless SKYLINEVICE_ROW189_VEHICLE_CUTS=1; gate list nonempty with active cuts -> STOP",
     "03257B2E count D65C1C4 is cleared per frame by 0627EB70 and nonzero only for a visible vehicle interior (IDA flow chart in module doc)",
     "static", "closed", "default replays stock, so the stock vehicle depth state key and warmup stay console-free CPU; native cut is opt-in and the draw lowering is out of scope here"),
    ("row189:081E7720 stage 03C56960", "03C56F71;03C57B90;03C62835;081D80BC;081D80EE", "sky/ambient upload and cleared storage pair",
     "owner-refusal", "sched/startup_row189_rest.rs skylinevice_row189_rest_buffer",
     "operand shape checks (rdi/rdx/rsi frame offsets, [0,u32::MAX,0] record) -> bail on mismatch -> REJECT",
     "handoff-row189-rest-2.md: sky/ambient lookups are CPU; uploads owned; operand shapes checked statically", "static", "open",
     "witness: first row 189 boot (row 189 has never been invoked in any log; it waits on rows 188 and 181 behind row 180)"),
    ("row189:081E7720 stage 03C5E833", "03709C18;03C653D0", "conditional PMT material load (03C64E00 -> 03709B80 -> 03708800)",
     "uncovered", "", "registry key 0x228 entry+0x94 != -1 -> .pmt parse/load through 03708AEB>00AAC02C>00AAC695>014C87A3>014CA090>014C9990",
     "runtime registry contents decide the arm; not decidable statically", "static", "open",
     "witness: 03C64E00 entry+0x94 value at 03C5E833 on first row 189 boot (cdb bp 03C64E00 poi(entry+0x94)); if not -1 lower the PMT loader at its structured-buffer primitive"),
    ("row189:081E7720 stage 03C5E790", "03C5E790 scheduling", "row 189 dependency order",
     "owner-refusal", "scheduler row table (037984EE/03798513/03798553)",
     "row 189 starts only after rows 188 (64F9373C) and 181 (2F4335A5) retire; 181 waits on 180",
     "r23d stops in row 180 (g3); row 189 never started", "observed", "open", "closes when g3/g6 close rows 180/181; no row-189-local cause"),
    # ---- row 175
    ("row175:0449DB90", "0449DB94;0449DB9E", "InitializeRetailBlur / LoadRetailBlurWorker (blur owner, configs, blob)",
     "native", "abi/attach_ps5_arena.py (skylinevice_prepare_startup_blur_*), post/startup_blur_effect.rs, startup_blur_recipes.rs, startup_blur_resources.rs",
     "missing mounted BlurFilters / selector fields / complete graphics pair / storage already published -> bail",
     "r23d log lines 793/796/799/836: mounted BlurFilters effect 10 (49 techniques), source buffers [true,true], 288 CPU configurations interned", "observed", "closed",
     "all three owners ran to completion in r23d; the 40 uncovered 014C9990 callers under 03944BD0 are inside InitializeRetailBlur and pass without a refusal in r23d"),
    ("row175:0449DB90", "014C9990 callers under 03944B30/03944BD0", "structured buffer creations in blur effect materialization",
     "native", "prim/attach_ps5_prim_misc.py (014C9990) + startup_blur_resources.rs",
     "primitive-level owner (014C9990 entry owned by prim_misc); blur-specific buffers by blur_resources", "r23d completed past these calls", "observed", "closed", "per-site admission inferred from the completed r23d run, not individually witnessed"),
]


def main(repo, worktree, outdir, out):
    rows = classify(repo, worktree, outdir)
    for root, site, fn, kind, owner, cond, ev, obs, fix, note in MANUAL:
        rows.append(["g5", root, site, fn, kind, owner, cond, ev, obs, fix, note])
    with open(out, "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(HEADER)
        w.writerows(rows)
    c = collections.Counter((r[4], r[9]) for r in rows)
    print(len(rows), "rows")
    for k, v in sorted(c.items()):
        print(v, k)


if __name__ == "__main__":
    main(*sys.argv[1:5])
