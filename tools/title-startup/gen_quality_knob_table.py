"""Generate startup_quality_knobs_table.inc.rs from the Scarlett knob table.

Source of truth for the *engine* members is _decomp/knobs/out/knob_table.md (member offsets, ranges,
ctor defaults, console values, apply functions, reset flag). Curation (what the PC settings model
publishes, preset values, the native-replacement dependency of each knob) lives in this file.
The PS5 binding (member offset/apply address in the retail ELF) is NOT generated here: it comes from
startup_quality_knobs_ps5.tsv, which stays 'unverified' until the PS5 recoveries are verified.

Usage: py -3.12 gen_quality_knob_table.py [--check]
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "_decomp/knobs/out/knob_table.md"
OUT = ROOT / "crates/skylinevice-arena-host/src/quality/startup_quality_knobs_table.inc.rs"

SKIP_GROUPS = {"Display and HDR", "World simulation (not graphics)"}
# Resolution/AA group members that are not quality knobs for the PC model.
SKIP_KEYS = {
    "graphics.desiredFPS", "graphics.graphicsQualityPreset",  # engine-wide preset float, no apply fn found
    "advancedGraphics.asyncComputeEnabled", "advancedGraphics.transferQueuesEnabled",
    "advancedGraphics.mapMSAA",
}
# texLodScale_* material/class scales carry engine ranges inconsistent with their defaults; only Global is published.
SKIP_PREFIX = ("advancedGraphics.texLodScale_",)
KEEP_KEYS = {"advancedGraphics.texLodScale_Global"}

DEP = [  # (prefix or exact key, Dep)
    ("advancedGraphics.bvhQuality", "RtScene"),
    ("advancedGraphics.rt", "RtScene"),
    ("graphics.fsrQuality", "TemporalUpscaler"),
    ("graphics.taa", "Taa"),
    ("advancedGraphics.scalingMode", "RenderExtent"),
    ("advancedGraphics.sharpen", "PostFx"),
    ("advancedGraphics.fsrSharpen", "PostFx"),
    ("advancedGraphics.vrsEnabled", "Never"),
    ("graphics.directionalShadowQuality", "ShadowTargets"),
    ("graphics.localShadowQuality", "ShadowTargets"),
    ("advancedGraphics.directionalScreenSpace", "ShadowTargets"),
    ("advancedGraphics.shadow", "ShadowTargets"),
    ("advancedGraphics.terrainShadowQuality", "ShadowTargets"),
    ("advancedGraphics.worldHeightShadow", "ShadowTargets"),
    ("graphics.ambientLighting", "Lighting"),
    ("graphics.globalIllumination", "Lighting"),
    ("graphics.lightingQuality", "Lighting"),
    ("graphics.subsurface", "Lighting"),
    ("advancedGraphics.alphaTransmission", "Lighting"),
    ("advancedGraphics.lensFlares", "Lighting"),
    ("advancedGraphics.ssro", "Lighting"),
    ("advancedGraphics.timecycle", "Lighting"),
    ("graphics.mirrorQuality", "Reflections"),
    ("graphics.reflectionQuality", "Reflections"),
    ("graphics.waterQuality", "Water"),
    ("advancedGraphics.water", "Water"),
    ("graphics.volumetrics", "Volumetrics"),
    ("advancedGraphics.scatteringVolume", "Volumetrics"),
    ("advancedGraphics.volumetrics", "Volumetrics"),
    ("graphics.anisotropicFiltering", "Streaming"),
    ("graphics.textureQuality", "Streaming"),
    ("advancedGraphics.texLodScale", "Streaming"),
    ("advancedGraphics.maxTexUpgrades", "Streaming"),
    ("advancedGraphics.textureStreaming", "Streaming"),
    ("advancedGraphics.pedMaxTexture", "Streaming"),
    ("advancedGraphics.pedPropMaxTexture", "Streaming"),
    ("advancedGraphics.vehicleMaxTexture", "Streaming"),
    ("advancedGraphics.weaponMaxTexture", "Streaming"),
    ("advancedGraphics.manualMipBias", "Streaming"),
    ("advancedGraphics.lodScale", "Streaming"),
    ("advancedGraphics.smallCullThreshold", "Streaming"),
    ("advancedGraphics.vehicleLodBias", "Streaming"),
    ("advancedGraphics.vehicleHDCount", "Streaming"),
    ("advancedGraphics.grassLod", "Streaming"),
    ("graphics.hairQuality", "Hair"),
    ("advancedGraphics.fur", "Hair"),
    ("advancedGraphics.hair", "Hair"),
    ("graphics.particleQuality", "Effects"),
    ("advancedGraphics.damageModels", "Effects"),
    ("advancedGraphics.decalQuality", "Effects"),
    ("advancedGraphics.motionBlur", "Effects"),
    ("advancedGraphics.particleLighting", "Effects"),
    ("graphics.tessellation", "Geometry"),
    ("advancedGraphics.decorationResolutionShift", "Geometry"),
    ("advancedGraphics.deepsurface", "Geometry"),
    ("advancedGraphics.POMQuality", "Geometry"),
    ("advancedGraphics.terrainQuality", "Geometry"),
    ("advancedGraphics.tree", "Geometry"),
    ("advancedGraphics.imposter", "Geometry"),
]

# Preset values Low/Medium/High/Ultra. Anything not listed: QualityLevel enums map level -> clamp(level);
# every other kind stays at the console value ("Console" rule = the preset does not touch it).
FIXED = {
    "graphics.taa": [1, 1, 2, 2],
    "graphics.anisotropicFiltering": [0, 1, 3, 4],
    "advancedGraphics.maxTexUpgradesPerFrame": [5, 6, 8, 10],
    "advancedGraphics.lodScale": [0.75, 0.85, 0.95, 1.0],
    "advancedGraphics.grassLod": [0.5, 0.8, 1.0, 1.4],
    "advancedGraphics.directionalScreenSpaceShadowQuality": [0, 0.3, 0.6, 1.0],
    "advancedGraphics.worldHeightShadowQuality": [0, 0.3, 0.6, 1.0],
    "advancedGraphics.shadowAlphaTintedShadows": [0, 0, 1, 1],
    "advancedGraphics.shadowParticleShadows": [0, 1, 1, 1],
    "advancedGraphics.vehicleHDCount": [0, 2, 4, 8],
    "advancedGraphics.motionBlurLimit": [16, 16, 16, 16],
}
NEVER_PRESET = {  # upscaler, scaling and sharpen are explicit user choices, never preset-driven
    "graphics.fsrQuality", "advancedGraphics.scalingMode", "advancedGraphics.sharpenEnabled",
    "advancedGraphics.sharpenIntensity", "advancedGraphics.fsrSharpen", "advancedGraphics.manualMipBias",
    "advancedGraphics.vrsEnabled", "advancedGraphics.motionBlur", "advancedGraphics.motionBlurLimit",
    "advancedGraphics.motionBlurScale", "advancedGraphics.damageModelsEnabled",
    "advancedGraphics.waterReflectionResX", "advancedGraphics.waterReflectionResY",
    "advancedGraphics.waterSurfaceWaveSimQuality", "advancedGraphics.rtDynamicShadows",
    "advancedGraphics.rtLODLightShadows", "advancedGraphics.smallCullThreshold",
    "advancedGraphics.texLodScale_Global", "advancedGraphics.decorationResolutionShift",
    "advancedGraphics.lensFlaresScreenResDivExponent", "advancedGraphics.ssroSampleCount",
    "advancedGraphics.treeTessellationEnabled", "advancedGraphics.shadowLongShadows",
    "advancedGraphics.waterReflectionSSR", "advancedGraphics.vehicleLodBias",
    "advancedGraphics.volumetricsRaymarchResolutionUnclamped", "advancedGraphics.imposterQuality",
    "advancedGraphics.shadowSoftShadows",
}
# QualityLevel knobs that must not follow the level mapping (their meaning is not Low..Ultra).
NOT_LEVEL = NEVER_PRESET


def num(text):
    m = re.match(r"\s*(-?[0-9.]+)", text)
    return float(m.group(1)) if m else None


def parse():
    group, rows = None, []
    for line in TABLE.read_text(encoding="utf-8").splitlines():
        if line.startswith("#### "):
            group = line[5:].strip()
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) != 10 or not cells[0].startswith("`"):
            continue
        key = cells[0].strip("`")
        rng = cells[5]
        lo = hi = step = None
        m = re.match(r"(-?[0-9.]+)\.\.(-?[0-9.]+)(?: step ([0-9.]+))?", rng)
        if m:
            lo, hi = float(m.group(1)), float(m.group(2))
            step = float(m.group(3)) if m.group(3) else None
        elif rng.startswith("0/1"):
            lo, hi = 0.0, 1.0
        kind = cells[2]
        rows.append(
            dict(
                group=group, key=key, off=int(cells[1], 16), type=kind, ctor=num(cells[3]),
                console=num(cells[4]), lo=lo, hi=hi, step=step, reset=cells[6] == "yes",
                apply=cells[7], conf=cells[9],
            )
        )
    return rows


def kind_of(row):
    t = row["type"]
    if t == "bool":
        return "Bool"
    if t == "uint":
        return "UInt"
    if t == "int":
        return "Int"
    if t == "float":
        return "Float"
    if t == "enum/QualityLevel":
        return "Level"
    if t.startswith("enum/"):
        return "Enum"
    raise ValueError(t)


def dep_of(key):
    for prefix, dep in DEP:
        if key.startswith(prefix):
            return dep
    raise KeyError(f"no dependency recorded for {key}")


def fmt(v):
    return "None" if v is None else f"Some({v!r}_f64)"


def s(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def label(key):
    name = key.split(".", 1)[1].replace("_", " ")
    name = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", name)
    return name[:1].upper() + name[1:]


def published(rows):
    out = []
    for r in rows:
        k = r["key"]
        if r["group"] in SKIP_GROUPS or k in SKIP_KEYS:
            continue
        if k.startswith(SKIP_PREFIX) and k not in KEEP_KEYS:
            continue
        if r["lo"] is None:  # no engine range recovered: not published
            continue
        out.append(r)
    return out


def render(rows):
    pub = published(rows)
    lines = [
        "// @generated by tools/title-startup/gen_quality_knob_table.py from _decomp/knobs/out/knob_table.md.",
        "// Do not edit. Scarlett (Series 1.0.2.1) members; PS5 bindings are in startup_quality_knobs_ps5.tsv.",
        "pub static KNOBS: &[Knob] = &[",
    ]
    for r in pub:
        k = r["key"]
        kind = kind_of(r)
        if k in FIXED:
            preset = "Preset::Fixed([" + ", ".join(f"{float(v)!r}_f64" for v in FIXED[k]) + "])"
        elif kind == "Level" and k not in NOT_LEVEL:
            preset = "Preset::Level"
        else:
            preset = "Preset::Console"
        if k in NEVER_PRESET:
            preset = "Preset::Console"
        step = r["step"] if r["step"] else (1.0 if kind != "Float" else 0.05)
        first_only = "only on first apply" in r["apply"]
        lines.append(
            f"    Knob {{ key: {s(k)}, label: {s(label(k))}, group: {s(r['group'])}, kind: Kind::{kind}, "
            f"min: {r['lo']!r}_f64, max: {r['hi']!r}_f64, step: {step!r}_f64, scarlett_off: {r['off']:#x}, "
            f"scarlett_ctor: {fmt(r['ctor'])}, scarlett_console: {fmt(r['console'])}, reset: {str(r['reset']).lower()}, "
            f"first_apply_only: {str(first_only).lower()}, inferred: {str(r['conf'] != 'V').lower()}, "
            f"apply: {s(r['apply'])}, preset: {preset}, dep: Dep::{dep_of(k)} }},"
        )
    lines.append("];")
    return "\n".join(lines) + "\n", len(pub)


def main():
    text, count = render(parse())
    if "--check" in sys.argv:
        ok = OUT.exists() and OUT.read_text(encoding="utf-8") == text
        print(("up to date" if ok else "STALE"), count)
        sys.exit(0 if ok else 1)
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUT} ({count} knobs)")


if __name__ == "__main__":
    main()
