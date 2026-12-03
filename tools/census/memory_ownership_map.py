#!/usr/bin/env python3
"""Native memory ownership map from the rendermap memory-consumer tables.

Reads target/rendermap/<run>/memory-consumers.tsv (observed images, buffers and
mappings with their engine producer and access class) and
target/census/census.tsv (per-sink installer coverage) and writes
target/census/memory-ownership-map.tsv: for every engine producer, the native
Vulkan memory class that replaces the console unified-memory model, plus the
engine allocator entry points. Pure data transform: no boot, no IDA.

Usage: python -I tools/census/memory_ownership_map.py [--root D:/SkylineVice]
"""
import argparse
import collections
import csv
from pathlib import Path

csv.field_size_limit(1 << 30)

# (kind, table ownership_class, access_class) -> native placement. The tables
# call "host-visible upload" the CPU-written GPU-read class: it is satisfied
# by a persistently mapped upload slice feeding a device-local resource, never
# by host-visible sampled storage.
DEVICE_LOCAL = "DEVICE_LOCAL"
UPLOAD = "HOST_VISIBLE|HOST_COHERENT staging slice (vk_upload_ring) -> DEVICE_LOCAL"
HOST_BUF = "HOST_VISIBLE|HOST_COHERENT persistent map (CPU-initialised, GPU-read)"
READBACK = "HOST_VISIBLE|HOST_CACHED readback"
RESERVE_ONLY = "address reservation only, no commit"
HEAP_SLAB = "host RAM via checked fixed host mapper (engine CPU heap)"

def native_class(kind, own, access):
    if kind == "image":
        if own == "device-local":
            return DEVICE_LOCAL, "optimal tiling; transient rows alias on one VkDeviceMemory (plan_aliasing)"
        if own == "host-visible upload":
            return UPLOAD, "CPU data uploaded once at first use; resource stays device-local"
        return DEVICE_LOCAL + " (default)", "unclassified: device-local until a CPU writer is proven"
    if kind == "buffer":
        if own == "host-visible upload":
            return HOST_BUF, "payload pointer set at creation; small"
        if own == "device-local":
            return DEVICE_LOCAL, "GPU-written structured buffer"
        return DEVICE_LOCAL + " (default) + upload slice", "unclassified structured/typed buffer: device-local storage buffer, CPU contents via upload slice"
    return "", ""

# Producer (sink function name) -> native owner of that primitive on the base.
OWNERS = {
    "ConfigureRetailTextureBackingAndLayout": "startup_prim_texfamily.rs / startup_row252_placement.rs (texture primitive 01BCC4E0/01BCADB0)",
    "CreateRetailTextureBacking": "startup_prim_texfamily.rs (texture backing primitive)",
    "CreateColorTargetBacking": "startup_targets (render-target backing primitives, p4)",
    "CreateRetailColorTargetBacking": "startup_targets (render-target backing primitives, p4)",
    "CreateKeyedRenderTargetAndView": "startup_prim_keyedtarget.rs (p5)",
    "CreateRetailStructuredBufferWithView": "sink 014C9990 (p2)",
    "CreateRetailTypedDisplayGridBuffer": "startup_prim_typedgrid.rs (025D58D0, p6)",
    "CreateCpuInitialisedBufferAndView": "sink 02C1F370 (p6)",
    "CreateCpuInitialisedBufferAllocating": "sink 02C1F370 chain 02C20E50 (p6)",
}

ALLOCATORS = [
    # entry, name, role, stock calls, native owner state, native memory
    ("0847EC30", "EngineHeapSlabMap (sub_847EC30)", "main/camera/trailing heap slabs; bump cell [0AAF1C00]; 4 callers in 041C5820 (5 slabs seen)",
     "Reserve 08F669E0 @0847EC6C, Allocate 08F669F0 @0847EC91, Map 08F66A10 @0847ECC2",
     "NEW p11: sv_core::startup_heap_slab + skylinevice_engine_heap_slab + installers/abi/attach_ps5_heap_slab.py (wired behind --arm-heap-slab, default off; r22-p6)",
     HEAP_SLAB),
    ("0655AFE0", "InitializeStartupDirectMemoryArena", "20 MiB startup arena @0xFA00000000",
     "Reserve @0655B019, Allocate @0655B042, Map @0655B06A",
     "r22-p6: attach_ps5_startup_arena.py cuts 0655B019..0655B075 onto skylinevice_startup_arena_backing behind --arm-startup-arena (default off)",
     HEAP_SLAB),
    ("08AAF360", "InitializeRetailFixedCpuResourceArena", "13 MiB fixed CPU resource arena @0xF000000000",
     "Reserve @08AAF3B5, Allocate @08AAF3DC, Map @08AAF402",
     "COVERED: attach_ps5_arena.py cut at 08AAF3B5 (3 calls) -> sv_core::startup_resource_arena::backing",
     HEAP_SLAB),
    ("03E0FB40", "AllocateRendererMainDirectPages", "11648 (13648 Trinity) physical 64 KiB page offsets into RendererConsolePhysicalPageOffsets 0E3D1F50",
     "AllocateMainDirectMemory 08F669A0 @03E0FBA3 loop",
     "console physical page table: consumed only by PlanAndMapTransientRendererResources 0853111D (replaced by row 252 native placement); no VkDeviceMemory needed",
     "none (offsets are never dereferenced once row 252 owns placement)"),
    ("08530C20", "PlanAndMapTransientRendererResources", "per-slot transient VA reserve (08530E40) + physical page map (0853111D)",
     "Reserve @08530E40, MapDirectMemory2 @0853111D inside planner body",
     "COVERED: attach_ps5_row252_placement.py replaces call 0852FEF2 and the whole slot body; sites unreachable when native placement answers 1",
     DEVICE_LOCAL + " + aliasing"),
    ("08517CA0", "InitializeAgcDeviceState", "Mprotect 08F677E0 x2, VirtualQuery 08F67810, Mtypeprotect 08F679F0 via 0851D9F0",
     "permission-only calls on console mappings (cpu_w+gpu_r / cpu_r+gpu_r)",
     "no memory produced; permission changes need no native memory (observed once, startup)",
     "none"),
    ("62E5F50", "CreatePsmlReconstructionContexts", "AllocateMainDirectMemory @062E604C/@062E6132 (not observed in menu-x1 or startup-a2)",
     "AllocateMainDirectMemory",
     "UNOBSERVED; census row needed (p15/p16)",
     "undetermined"),
]

def load(path):
    with open(path, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh, delimiter="\t"))

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    ap.add_argument("--data", help="root holding target/rendermap and census (defaults to --root)")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    root = Path(args.root)
    data = Path(args.data) if args.data else root
    runs = {n: load(data / f"target/rendermap/{n}/memory-consumers.tsv") for n in ("menu-x1", "startup-a2")}
    census = load(data / "target/census/census.tsv")
    cov = collections.defaultdict(collections.Counter)
    for r in census:
        cov[r["sink"].upper().lstrip("0")][r["coverage"]] += 1

    groups = collections.OrderedDict()
    for run, rows in runs.items():
        for r in rows:
            if r["kind"] not in ("image", "buffer"):
                continue
            key = (r["kind"], r["producer_name"] or "(no creation hook: transient/keyed/late placement)",
                   r["producer_fn"], r["ownership_class"], r["access_class"])
            g = groups.setdefault(key, {"menu-x1": [0, 0], "startup-a2": [0, 0]})
            g[run][0] += 1
            g[run][1] += int(r["bytes"] or 0)

    out = Path(args.out) if args.out else data / "target/census/memory-ownership-map.tsv"
    out.parent.mkdir(parents=True, exist_ok=True)
    cols = ["section", "kind", "producer", "producer_fn", "table_class", "access_class", "native_memory",
            "native_rule", "menu_count", "menu_bytes", "startup_count", "startup_bytes", "census_coverage",
            "native_owner"]
    with open(out, "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(cols)
        for (kind, name, fn, own, access), g in sorted(groups.items(), key=lambda kv: -kv[1]["menu-x1"][1]):
            mem, rule = native_class(kind, own, access)
            c = cov.get(fn.upper().replace("0X", "").lstrip("0"), {})
            w.writerow(["consumer", kind, name, fn, own, access, mem, rule, *g["menu-x1"], *g["startup-a2"],
                        ";".join(f"{k}={v}" for k, v in sorted(c.items())) if c else "",
                        OWNERS.get(name, "")])
        # mappings: classes only (sizes of whole pools)
        for run, rows in runs.items():
            agg = collections.defaultdict(lambda: [0, 0])
            for r in rows:
                if r["kind"] != "mapping":
                    continue
                if "reservation" in r["kind"]:
                    continue
                own = r["ownership_class"] or "(permission/unattributed)"
                agg[own][0] += 1
                agg[own][1] += int(r["bytes"] or 0)
            for own, (n, b) in sorted(agg.items(), key=lambda kv: -kv[1][1]):
                if own.startswith("device-local pool"):
                    mem, rule = "none: pool carries GPU-written consumers; each consumer owns its DEVICE_LOCAL resource", "slab backs CPU heap only"
                elif own.startswith("host-visible"):
                    mem, rule = HEAP_SLAB, "CPU-side consumers only"
                elif own == "no tied consumer":
                    mem, rule = RESERVE_ONLY + " (commit on first touch)", "no observed consumer: reservation or unused heap pages"
                else:
                    mem, rule = RESERVE_ONLY + " / permission only", "log-line remaps inside the 26 GiB reservation M012 and protects"
                w.writerow(["mapping:" + run, "mapping", "sceKernelMapDirectMemory family", "", own, "", mem, rule,
                            n if run == "menu-x1" else "", b if run == "menu-x1" else "",
                            n if run == "startup-a2" else "", b if run == "startup-a2" else "", "", "sv_core::startup_heap_slab (0847EC30 slabs)"])
        for entry, name, role, calls, state, mem in ALLOCATORS:
            w.writerow(["allocator", "entry", f"{entry} {name}", entry, role, calls, mem, state, "", "", "", "", "", state])
    print(out)

if __name__ == "__main__":
    main()
