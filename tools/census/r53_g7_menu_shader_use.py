"""Join the exact r52-v7 selected passes to host pipeline owners; no GPU/title.

Usage: py -3.12 -B tools/census/r53_g7_menu_shader_use.py D:/SkylineVice
"""

import argparse
import csv
import mmap
from pathlib import Path

from r52_u10_tiled import elf_read, pe_read

HAND = {
    "SF_TexTGCxformEAlphaDither": "startup_ui_menu_lower::Variant::Dither",
    "SF_VertexEAlpha": "startup_ui_menu_lower::Variant::Vertex",
    "SF_BatchVertexCxformEAlpha": "startup_ui_menu_lower::Variant::Batch",
    "CS_BLIT_COLOUR": "startup_ui_prepass_shader::lower_blit_colour / startup_regular_blit",
    "default_pos_cpv": "sv_frame::startup_callback_render::lower_program / startup_menu_providers::Im",
    "default_pos_cpv_tex": "startup_composition rect pipeline (synthesized corners/UV)",
    "SF_TexTG": "startup_ui_material::lower_ui_program / startup_menu_providers::SfTex",
    "SF_BatchTexTG": "startup_ui_restore::batch_textg + hand TexTG specialization",
    "SF_Solid": "startup_ui_material::lower_ui_program / startup_menu_providers::SfSolid",
}


def owner(row):
    name, technique, stages = (row[k] for k in ("effect", "technique", "stages"))
    if technique in HAND:
        state = "hand-conditional" if technique == "SF_BatchTexTG" else "hand-owned"
        detail = (
            "Specializes batch index 0; keep unarmed absent live producer proof."
            if state == "hand-conditional"
            else "Existing specialized owner retained; no new live draw observed."
        )
        return state, HAND[technique], detail
    if name == "deferred_tiled":
        if stages in {"5:283", "5:285"}:
            return "refused", "none", "Native scene RT required; backend rejects before lowering."
        kind = "portal" if stages == "0:161,1:345" else (
            "classification" if stages.startswith("5:") else "conservative proxy"
        )
        return (
            "sv-shader-unarmed", "startup_deferred_tiled_vk::TiledPipeline",
            f"{kind}: r52-u10 backend, now through shared policy; g6 owns upstream admission."
        )
    if name == "firevolumes":
        return (
            "sv-shader-unarmed", "startup_fire_volumes_stencil::StencilProgram",
            "Shared lowering; missing native SRT bindings and stencil-aspect draw scope. "
            + ("Warmup only; also needs actual copied declarations." if stages != "0:281" else "Record-0 layout only.")
        )
    if name == "scattering_transmittance_system":
        return (
            "sv-shader-unarmed", "startup_row181_indices::scattering::build",
            "Added exact 2/64 streamless pair and shared backend build, not a registered provider. "
            "Need 0x88-byte instance slice and other ResourcePath joins, raster/attachments, and same recorder."
        )
    if technique == "draw" and name == "terrain_virtual_texture":
        return "refused", "none", "Warmup only; PS 6100 fails at 0x318 and actual declaration is unproven."
    if stages == "5:2688":
        return "hand-owned", "startup_row181_terrain_compute::Pipeline::new (setup)", "Existing specialized recorder retained."
    if stages in {"5:2689", "5:2690"}:
        return "sv-shader-owned", "startup_row181_terrain_feedback::build_recipe", "Existing typed reflection and recorder; shared lowering."
    if name == "terrain_indirection_texture":
        detail = "Earlier generic refusal does not apply to the engine-proven R16_UINT array (r51-s7)."
        if stages == "5:2691":
            return (
                "hand+sv-shader-owned",
                "startup_row181_terrain_compute::Pipeline::new (pending clear); startup_row181_terrain_indirection (job clear)",
                detail + " D31B pending clear is not the DE05 job payload."
            )
        assert stages in {"5:2692", "5:2693", "5:2694"}, row
        return "sv-shader-owned", "startup_row181_terrain_indirection", detail
    raise ValueError(f"unmapped selected pass: {row}")


# New annotations and the already named declaration instruction are all checked.
SCATTERING = {
    0x06424860: "4981c688000000",
    0x06424A26: "488b3d4309a2050fb6154409a205",
    0x06424AEA: "49c787d021010000000000",
    0x06424BA7: "41c787c023010000000000",
    0x06424C0B: "4585e47460",
    0x06424C14: "8b354610a2054489e2",
    0x06424C25: "e866b5edf9",
}


def main(root):
    target = root / "target"
    with (root / "_decomp/ps5-retail/eboot.elf").open("rb") as elf, \
        (target / "ps5-boot-current/retail.exe").open("rb") as pe, \
        mmap.mmap(elf.fileno(), 0, access=mmap.ACCESS_READ) as e, \
        mmap.mmap(pe.fileno(), 0, access=mmap.ACCESS_READ) as p:
        original, stock = elf_read(e), pe_read(p)
        for site, encoding in SCATTERING.items():
            exact = bytes.fromhex(encoding)
            assert original(site, len(exact)) == exact, hex(site)
            assert stock(site + 0x10000, len(exact)) == exact, hex(site)
    contract = target / "census/r52-menu-pass-contracts-v7.tsv"
    with contract.open(newline="", encoding="utf-8-sig") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    keys = ("effect", "effect_ordinal", "technique", "selector", "variation", "pass", "stages")
    assert len(rows) == len({tuple(row[k] for k in keys) for row in rows}) == 33
    out = target / "census/r53-menu-host-shaders-g7.tsv"
    with out.open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow((*keys, "route", "pipeline_owner", "note"))
        for row in rows:
            writer.writerow((*(row[k] for k in keys), *owner(row)))
    print(f"{len(rows)} exact passes; {len(SCATTERING)} original ELF and stock PE byte windows verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    main(parser.parse_args().root)
