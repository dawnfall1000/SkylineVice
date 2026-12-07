#!/usr/bin/env python3
"""Rebuild the row 252 format census from the retail ELF and pinned AnyPS5 source.

This is the format-only part of the original row 252 emit.py/finish.py census;
it does not need IDA, either staged PE, or a running title. Requires Capstone.
"""

import argparse
import csv
import hashlib
import mmap
from pathlib import Path
import re
import struct

import capstone

from format_agc_engine import elf_reader


RETAIL_SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"


def H(value):
    return f"{value:08X}"


def build_rows(elf, texture_format_cpp):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True

    def inst(address):
        return next(md.disasm(elf(address, 15), address, 1))

    # Domain evidence: row codes are read from the ELF, not reconstructed from Vulkan enum names.
    provider_formats = {
        int(hw): name for hw, name in re.findall(
            r"\{(\d+), (VK_FORMAT_\w+), \d+, (?:true|false)\}",
            texture_format_cpp.read_text(encoding="utf-8"),
        )
    }
    remap = {30, 34, 36, 37, 41, 43, 44, 48, 131}

    def switch(code):
        if not 2 <= code <= 127:
            return 0, 0
        table = 0x09D4ED38
        displacement, = struct.unpack("<i", elf(table + (code - 2) * 4, 4))
        entry = address = table + displacement
        result = 0
        # ESI is fixed to 2 for the base view, so CMOVNE does not replace the route.
        for _ in range(10):
            insn = inst(address)
            address += insn.size
            immediate = [op.imm for op in insn.operands if op.type == capstone.CS_OP_IMM]
            match insn.mnemonic:
                case "ret":
                    return entry, result
                case "mov" | "movabs":
                    result = immediate[0]
                case "jmp":
                    address = immediate[0]
                case "cmp" if insn.op_str == "esi, 2":
                    pass
                case "cmovne":
                    pass
                case "shl":
                    result <<= immediate[0]
                case "inc":
                    result += 1
                case "or":
                    result |= immediate[0]
                case "add":
                    result += immediate[0]
                case _:
                    raise ValueError((H(insn.address), insn.mnemonic, insn.op_str))
        raise ValueError(f"sampled format switch did not return for selector {code:#x}")

    def hfmt(hw):
        if hw == 0:
            return "-"
        if hw == 36:
            return ("VK_FORMAT_B10G11R11_UFLOAT_PACK32 (physical; AnyPS5 DccClearTextureFormat, "
                    "generic resolve uses R32_UINT backing)")
        if hw in remap:
            return "VK_FORMAT_R32_UINT (AnyPS5 packed backing; logical format not inferred)"
        return provider_formats.get(hw, "unmapped by AnyPS5 TextureFormat.cpp")

    def layout(hw):
        record = 0x09EC51A0 + hw * 8
        index, numeric = struct.unpack("<II", elf(record, 8))
        address = 0x09EC5760 + index * 10
        return f"{H(record)}:{index}/{numeric};{H(address)}:{elf(address, 10).hex()}"

    pformats={0x03:'row189 visibility; register shape 03/0FAC',0x0A:'half-pair source; 0A reaches stock descriptor path',0x1A:'A9-AA transient bank, packed-float route',0x14:'depth-special checks at 040D41F4,0853061C,08530A1D',0x37:'registration format whitelist mask 040D41D0',0x38:'same base code/route as 37; alias equivalence not proven',0x76:'depth-special checks at 040D41FA/465F,0853062D,08530A33',0x0C:'typed alias variant, row180 UINT16 lane handoff',0x77:'fixture rejection only; not a title witness'}
    formats = []
    for code in range(128):
        base = 0x09E8DF00 + (code - 2) * 8 if code >= 2 else None
        hw, route = struct.unpack("<II", elf(base, 8)) if base else (0, 0)
        stride_entry = 0x09E8DC40 + (code - 1) * 4 if code else None
        stride = struct.unpack("<I", elf(stride_entry, 4))[0] if stride_entry else None
        case, packed = switch(code)
        view_hw, view_route = packed & 0xFFFFFFFF, packed >> 32
        supplemental = ""
        if code == 0x14:
            supplemental = ("; depth attachment D32_SFLOAT_S8_UINT candidate (row180 PH G4); "
                            "separate R32_SFLOAT sampled plane")
        elif code == 0x28:
            supplemental = ("; depth attachment D32_SFLOAT candidate (row180 PH G4); "
                            "separate R32_SFLOAT sampled plane")
        elif code in (0x37, 0x76):
            supplemental = ("; depth attachment D16_UNORM candidate (row180 PH G4) when used as depth; "
                            "sampled R16_UNORM")
        elif code == 0x3D:
            supplemental = "; view route selects 0204 iff ESI=2, else ESI; not a constant swizzle"
        elif code == 0:
            supplemental = "; inherit root for texture view, backing stride/untyped for buffer, no root texture mapping"
        if hw:
            domain = "base+view" if view_hw else "base only"
        elif view_hw:
            domain = "view override only"
        else:
            domain = "stride/selector sentinel" if stride or code == 0 else "table hole"
        formats.append((
            "engine-format", f"{code:02X}", domain,
            H(base) if base else "-", f"{hw:02X}/{route:04X}" if base else "-",
            layout(hw) if hw else "-", H(stride_entry) if stride_entry else "-",
            str(stride) if stride is not None else "-",
            f"{H(case)}:{view_hw:02X}/{view_route:04X}" if case else "-",
            hfmt(hw) + supplemental, hfmt(view_hw),
            "native base only" if code in (0x03, 0x0A, 0x1A) else "not lowered",
            pformats.get(code, "admission/table domain; actual row data unknown"),
        ))

    def mode(category,val,gate,vulkan,coverage,evidence):
     formats.append((category,val,gate,'-','-','-','-','-','-',vulkan,'-',coverage,evidence))
    mode('texture-view-mode','00','default full or subrange','VkImageView same-format; clamp mip/layer','native for dimension 0 + format inherit/same','08530268/71;08530872/7B; texture_recipe')
    mode('texture-view-mode','01','full range special (14 or 76 root); partial uses packed logical bookkeeping','depth-plane/format candidate; check aspect, not identical to color view','not lowered','08530611..7D;08530A15..7E')
    mode('texture-view-mode','02','records bit 4; alternate plane or interpretation path','stencil/alternate plane candidate, no universal VkFormat','not lowered','08530665;08530A67;0853057C')
    for val,site,off in [('03','01BCAE01','5C'),('04','01BCB188','5A'),('05','01BCB13D','57'),('06','01BCB164','5A')]:
     mode('texture-view-mode',val,'when recipe dimension==1: explicit 01BCADFF case',f'metadata plane offset based on backing+{off}; no standalone VkFormat/ordinary sampled view proven','not lowered',site+';01BCADFF switch;01BCB234 raw pool')
    mode('texture-view-mode','07..FF','no distinct case in drain compare; 01BCADFF default if dimension 1','unverified reserved/default fallthrough, do not infer Vk mapping','not lowered','08530268/71;0853086D/77;01BCADFF')
    for dim,vk,gate,where in [('00','inherit backing dimensions','1D,2D,cube,3D backing split','085301D4..F7;08530558..;0853063F'),('01..07','not established','default remaining nonzero override; direct descriptor decode needed','085305EC..;0853071B'),('08/09','VkImageViewType cube or cube-array candidate only if backing/descriptor corroborate','explicit pair shares divide-by-six layer path','08530605;08530725;08530A09;08530B1C'),('0A','not established','remaining nonzero override','085305EC;0853071B'),('0B','VkImageViewType 3D candidate on dimension-3 roots','special 0B: count=1 unless backing dimension 3','085305E2;08530705;085309E6;08530AFD'),('0C..FF','not established','remaining nonzero override; reserved values not asserted valid','085305EC;0853071B')]:
     mode('texture-view-dimension',dim,gate,vk,'native 2D only' if dim=='00' else 'not lowered',where)
    for dim,vk in [('00','VK_IMAGE_TYPE_1D candidate'),('01','VK_IMAGE_TYPE_2D'),('02','2D cube-compatible image; six-face divisor'),('03','VK_IMAGE_TYPE_3D; depth is extent, not array size'),('04..FF','invalid/unverified domain; not a new mapped dimension')]:
     mode('texture-root-dimension',dim,'backing+3E',vk,'native if 01 and samples byte 0' if dim=='01' else 'not lowered','0381936D..93FD;01BCC514..559B;0853063F..657')
    mode('texture-view-option','recipe+1B=01','08516E77..98: backing+4B nonzero selects a second format/route using 01342F90','separate view/shader interpretation must be proved; no implicit Vulkan reinterpretation','not modeled; default-mode/dimension native path does not check this byte','full node+18 0x1C-byte recipe; 08516E77..98; texture_recipe')
    for v,gate,vk,c,e in [
     ('sampled-raw','F08; backing not 0980/1600','storage-buffer range candidate only after shader role/byte semantics','not lowered','08530402->014CA270; pool INT41 014CA5DB'),
     ('typed-1600','F08/F10; kind mask 1600; node+3C nonzero','VkBufferView if shader/format features/limits permit; otherwise equivalent storage-buffer load/store lowering','not lowered','08530358;08530542;08530979/DC;085306AD/AAE'),
     ('untyped-1600','F08/F10; node+3C zero','VkDescriptorBufferInfo with offset/range','native','085302CB..030A;085308D5..'),
     ('raw-storage','F10; other buffer +0E bit 7; node+3C zero','VkDescriptorBufferInfo with offset/range','native','08530932/3B->0135E150'),
     ('color-final','F18; usage bit 5 if not depth branch','VK_IMAGE_ASPECT_COLOR_BIT attachment view','native full single mip/layer/identical format only','08530B9E->08517340'),
     ('depth-final','F18; usage bit 6 and view+12 bits 0/7 clear','VK_IMAGE_ASPECT_DEPTH_BIT and stencil when format/selector requires','not lowered','08530B8E->08517A80'),
     ('compound-final','F18; usage bit 6 and view+12 bit 0 clear, bit 7 set','per-subresource attachment/view array; inventory layout and lifetime before mapping','not lowered','08530BB4->01BC9F70; nonnull RDX selects existing-record rebuild'),
     ('samples','nonzero backing+41','format-specific VkSampleCountFlagBits, no ordinal equivalence assumed','not lowered','0381939D..93AE;01BCC535..C546'),
    ]:mode('view-kind',v,gate,vk,c,e)
    return formats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("texture_format_cpp", type=Path,
                        help="pinned AnyPS5 libSceAgcDriver/Graphics/src/TextureFormat.cpp")
    parser.add_argument("output", type=Path, help="new TSV path (will not overwrite)")
    args = parser.parse_args()
    with args.elf.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if hashlib.sha256(data).hexdigest() != RETAIL_SHA256:
            parser.error("retail ELF SHA-256 does not match the census build")
        rows = build_rows(elf_reader(data), args.texture_format_cpp)
    columns = ("type code class base_entry base_agc_route layout_class_and_layout_record stride_entry_bits stride_bits sampled_switch_case_agc_route vulkan_base_or_role vulkan_view_override placement_coverage evidence").split()
    if len(rows) != 156 or any(len(row) != len(columns) for row in rows):
        raise ValueError("unexpected census shape (expected 156 rows and 13 columns)")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open("x", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n", quotechar=None,
                            quoting=csv.QUOTE_NONE)
        writer.writerow(columns)
        writer.writerows(rows)


if __name__ == "__main__":
    main()
