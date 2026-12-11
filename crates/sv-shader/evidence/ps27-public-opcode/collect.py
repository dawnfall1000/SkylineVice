#!/usr/bin/env python3
"""CPU-only public-source lineage/corpus collector; never executes fetched code.

Only source bytes under immutable URLs from sources.json are fetched. Downloaded
text stays in ignored .cache. No shader/SDK payload is needed, emitted or run.
A source observation is not a PS5 hardware/operand semantics proof.
"""
from __future__ import annotations

import argparse
import collections
import concurrent.futures
import datetime
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
BASELINE = "7e9e7b931de5099160537e1f0b61fc58fedc67d0"
PRIOR = "crates/sv-shader/evidence/ps27-derivative/"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def acquire(spec: dict, offline: bool) -> tuple[str, bytes]:
    url = spec["source"]
    if not url.startswith(("https://raw.githubusercontent.com/", "https://api.github.com/repos/",
                           "https://gist.githubusercontent.com/")):
        raise ValueError(f"Not an allowed primary source: {url}")
    # Refuse mutable branch names, even if a manifest happens to hash them.
    if not re.search(r"/[0-9a-f]{40}(?:/|$)", url):
        raise ValueError(f"Not a commit-pinned URL: {url}")
    cache = ROOT / ".cache" / spec["sha256"]
    if cache.exists():
        data = cache.read_bytes()
    elif offline:
        raise FileNotFoundError(cache)
    else:
        with urllib.request.urlopen(url, timeout=90) as response:
            data = response.read()
        if digest(data) != spec["sha256"] or len(data) != spec["bytes"]:
            raise ValueError(f"Source changed: {spec['id']}")
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_bytes(data)
    if digest(data) != spec["sha256"] or len(data) != spec["bytes"]:
        raise ValueError(f"Source cache differs: {spec['id']}")
    return spec["id"], data


def corpus(data: bytes) -> dict:
    """Decode only explicit LLVM encoding comments, not arbitrary 0xa0 text.

    This is not a general ISA stream scanner. Every record has an explicit
    encoding boundary supplied by LLVM's MC fixture. Bytes after the instruction
    word are never mistaken for a new instruction.
    """
    records = []
    for number, line in enumerate(data.decode("utf-8").splitlines(), 1):
        match = re.search(r"encoding:\s*\[([^]]+)\]", line)
        if match is None:
            continue
        values = match[1].split(",")
        if not all(re.fullmatch(r"\s*0x[0-9a-fA-F]{2}\s*", v) for v in values):
            raise ValueError(f"Unsupported encoding placeholder at line {number}")
        raw = bytes(int(v.strip(), 16) for v in values)
        if len(raw) < 8:
            continue
        word0 = int.from_bytes(raw[:4], "little")
        if word0 >> 26 != 0x3C:
            continue
        op = ((word0 >> 18) & 0x7F) | ((word0 & 1) << 7)
        records.append({"line": number, "opcode": op, "nsa": (word0 >> 1) & 3})
    counts = collections.Counter(r["opcode"] for r in records)
    return {
        "mimg_encoding_records": len(records),
        "distinct_opcodes": len(counts),
        "opcode_counts": {f"0x{k:02x}": v for k, v in sorted(counts.items())},
        "nsa_counts": dict(sorted(collections.Counter(r["nsa"] for r in records).items())),
        "opcode_a0_records": [r for r in records if r["opcode"] == 0xA0],
        "opcode_a2_records": [r for r in records if r["opcode"] == 0xA2],
        "all_record_spans": [r["line"] for r in records],
        "scope": "This one pinned MC file only; absence is not hardware illegality or global compiler completeness.",
    }


def evidence_rows(spec: dict, data: bytes, terms: list[str]) -> dict:
    rows = [i for i, line in enumerate(data.decode("utf-8").splitlines(), 1)
            if any(term in line for term in terms)]
    return {"source": spec["source"], "sha256": digest(data), "matching_lines": rows,
            "terms": terms, "line_count": len(data.decode("utf-8").splitlines())}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true", help="Use hash-verified source cache only")
    parser.add_argument("--output", type=Path, default=ROOT / "tool-receipt.json")
    args = parser.parse_args()
    manifest_bytes = (ROOT / "sources.json").read_bytes()
    manifest = json.loads(manifest_bytes)
    specs = {row["id"]: row for row in manifest["sources"]}
    if len(specs) != len(manifest["sources"]):
        raise ValueError("Duplicate source IDs")
    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        data = dict(pool.map(lambda row: acquire(row, args.offline), specs.values()))
    prior = {}
    prior_data = {}
    for name in ("README.md", "primary-xml-audit.json", "provenance.json"):
        blob = subprocess.check_output(["git", "show", f"{BASELINE}:{PRIOR}{name}"], cwd=ROOT)
        prior[name] = {"source": f"git:{BASELINE}:{PRIOR}{name}", "sha256": digest(blob),
                       "bytes": len(blob)}
        prior_data[name] = blob
    stage = json.loads(prior_data["primary-xml-audit.json"])["actual_stage"]
    if stage["key"] != "734c34ed9656097d" or stage["sample_pc"] != "0x1d0":
        raise ValueError("Wrong prior stage/site")
    if stage["xml_field_values"]["OP"] != 0xA0:
        raise ValueError("Prior source is not the full split-field A0 opcode")
    # Extract the actual body of the compile-only fixture, not an adjacent A16 test.
    test_text = data["ky-tests"].decode("utf-8")
    name = "TestCase ImageSampleOpcodeAliasUsesNormalCoords()"
    start = test_text.index(name)
    end = test_text.index("\n}\n", start) + 2
    fixture = test_text[start:end]
    if "test.compile_only = true;" not in fixture:
        raise ValueError("Consulted A0 fixture no longer has the documented scope")
    line = test_text[:start].count("\n") + 1
    observations = {}
    for key, terms in {
        "ky-first-image": ["0xa0u", "ImageSampleAddressComponents"],
        "ky-image": ["0xa0u", "ImageSampleAddressComponents", "data_dwords", "word0 & 1u"],
        "ky-resource": ["SamplerDword3ReservedMask", "CanonicalizeSampleAdjustDword3", "ImageSampleFlagAdjust"],
        "ky-emit": ["OpImageSampleImplicitLod", "OpImageSampleExplicitLod", "ImageSampleFlagAdjust"],
        "any-image": ["0xa0u", "components +=", "dataComponents ="],
        "llvm-mimg": ["mimgopc<0x20,", "IMAGE_SAMPLE_D_G16", "MIMG_Sampler_WQM"],
        "llvm-project-SIWholeQuadMode.cpp": ["inactive lanes", "undefined value in the helper"],
        "pc-vector": ["id - 0x80", "image_sample_flags.adjust"],
        "PS5PCEM-rdna2.md": ["IMAGE_SAMPLE_A", "gradient-free"],
        "rps-decode.rs": ["0xA0 => ImageSampleA"],
        "rps-tracker.rs": ["canonicalize_sample_adjust_dword3"],
        "rocm-sample": ["state.exec_mask & quad_mask", "quad.right()", "quad.bottom()", "sampler.derivative_adjust"],
        "rocm-generator": ["options - {", "'coarse_derivatives'"],
        "rocm-rdna2-decode": ["ImageSampleA", "image_sample_a"],
        "rocm-tests": ["Independent gfx1100/gfx1201", "wf_->set_exec(15)"],
        "rocm-address": ["ImageDerivativeQuad", "origin + 1", "origin + 2", "linear_image_needs_implicit_lod"],
    }.items():
        observations[key] = evidence_rows(specs[key], data[key], terms)
    receipt = {
        "schema_version": 1,
        "collected_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "python": platform.python_version(),
        "collector_sha256": digest(Path(__file__).read_bytes()),
        "source_manifest_sha256": digest(manifest_bytes),
        "sources_verified": len(data),
        "verified_source_ids": sorted(data),
        "prior_evidence": prior,
        "actual_stage_from_prior_audit_not_reextracted_here": stage,
        "llvm_corpora": {key: corpus(data[key]) for key in ("llvm-project-gfx10_asm_mimg.s", "llvm-gfx1013")},
        "source_observations": observations,
        "kyty_a0_fixture": {"name": name, "span": f"L{line}-L{line + fixture.count(chr(10))}",
                            "compile_only": True, "ps5_hardware_measurement": False},
        "anyps5_origin_commit_message": json.loads(data["any-origin"])["commit"]["message"],
        "kyty_adjust_commit_message": json.loads(data["ky-origin"])["commit"]["message"],
        "semantic_scope": "Primary implementation facts and bounded corpus census; no PS5 A0 execution proof",
        "shader_acceptance": False,
        "tests_executed": False,
        "build_executed": False,
        "gpu_executed": False,
        "title_executed": False,
        "downloaded_code_executed": False,
    }
    args.output.resolve().relative_to(ROOT)  # Keep writes in the owned evidence directory.
    args.output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(json.dumps({"sources_verified": len(data), "output": str(args.output),
                      "mimg_counts": {k: v["mimg_encoding_records"] for k, v in receipt["llvm_corpora"].items()},
                      "a0_records": {k: len(v["opcode_a0_records"]) for k, v in receipt["llvm_corpora"].items()},
                      "kyty_a0_compile_only": True, "shader_acceptance": False,
                      "tests_executed": False, "gpu_executed": False}))


if __name__ == "__main__":
    main()
