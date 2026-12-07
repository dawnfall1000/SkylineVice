"""Generate third_party/KytyPS5/src/trace/svtraceAgcTable.inc: the svtrace AGC import table.

One row per LIB_FUNC registration in src/libs/libAgcDriver.cpp and src/libs/libVideoOut.cpp:
NID, sce name (boundary.tsv for title imports, the registration comment for aliases, else
"sce" + Kyty name), event kind, channels, session flag, parameter spec derived from the Kyty
signature (src/libs/agc.cpp, src/graphics/presentation/videoOut.h) and a structured decoder.

Parameter spec: comma-separated name:kind. Kinds (svtraceAgcDecode.cpp): cb (command buffer,
hex), u, i, x (hex), p (data pointer, hex), b, f (float), s (C string), pkt (patched packet:
address, header, opcode), reg.cx|sh|uc (ShaderRegister by value), regs.cx|sh|uc@N (array whose
count is argument N). Re-run after signatures or registrations change:

    py -3 tools/kyty/svtrace_agc_table.py [--boundary target/wk-r71-kytybound/boundary.tsv]
"""

import argparse
import csv
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
KYTY = REPO / "third_party" / "KytyPS5"
OUT = KYTY / "src" / "trace" / "svtraceAgcTable.inc"
MODULES = ("libSceAgc.prx", "libSceAgcDriver.prx", "libSceVideoOut.prx")

HEX_NAMES = re.compile(r"addr|address|offset_or|mask|reference|^data$|gcr_cntl|cb_db_op|modifier|flags|option|"
                       r"pixel_format|color|value\d*$|user_data|immediate|arg\d|^op$|state|reserved|^mode$|"
                       r"policy|predication|stream$|^base$|tiling|dcc|clear")

# Kyty function -> (kind, channels, session, extra decoder)
SPECIAL = {
    "AgcDriverSubmitDcb": ("agc.submit", "Agc", False, "SubmitDcb"),
    "AgcDriverSubmitMultiDcbs": ("agc.submit", "Agc", False, "SubmitMultiDcbs"),
    "AgcDriverSubmitCommandBuffer": ("agc.submit", "Agc", False, "SubmitCmd"),
    "AgcDriverSubmitMultiCommandBuffers": ("agc.submit", "Agc", False, "SubmitMultiCmd"),
    "AgcDriverSubmitAcb": ("agc.submit", "Agc", False, "SubmitAcb"),
    "AgcDriverSubmitMultiAcbs": ("agc.submit", "Agc", False, "SubmitMultiAcbs"),
    "AgcDriverAgrSubmit": ("agc.submit", "Agc", False, "None"),
    "AgcDriverRegisterResource": ("res.register", "Res", True, "RegisterResource"),
    "AgcDriverRegisterOwner": ("res.register", "Res", True, "RegisterOwner"),
    "AgcDriverRegisterDefaultOwner": ("res.register", "Res", True, "None"),
    "AgcDriverUnregisterResource": ("agc.call", "Res", True, "None"),
    "AgcDriverUnregisterOwnerAndResources": ("agc.call", "Res", True, "None"),
    "AgcCreateShader": ("shader.create", "Agc|Res|Shader", True, "CreateShader"),
    "AgcCbSetShRegisterRangeDirect": ("agc.call", "Agc", False, "ShRange"),
    "AgcDcbWriteData": ("agc.call", "Agc", False, "WriteData"),
    "AgcAcbWriteData": ("agc.call", "Agc", False, "WriteData"),
    "AgcCreatePrimState": ("agc.call", "Agc|Res", True, "PrimState"),
    "AgcUpdatePrimState": ("agc.call", "Agc", False, "PrimState"),
    "AgcGetDataPacketPayloadAddress": ("agc.call", "Agc", False, "OutPtr0"),
    "VideoOutRegisterBuffers2": ("agc.call", "Agc|Res", True, "VoRegisterBuffers2"),
    "VideoOutSubmitChangeBufferAttribute2": ("agc.call", "Agc|Res", True, "VoAttributeArg2"),
    "VideoOutSetBufferAttribute2": ("agc.call", "Agc|Res", True, "None"),
    "VideoOutOpen": ("agc.call", "Agc|Res", True, "None"),
    "VideoOutClose": ("agc.call", "Agc|Res", True, "None"),
    "VideoOutSetFlipRate": ("agc.call", "Agc|Res", True, "None"),
    "VideoOutUnregisterBuffers": ("agc.call", "Agc|Res", True, "None"),
    "AgcInit": ("agc.call", "Agc|Res", True, "None"),
    "AgcDriverSetTFRing": ("agc.call", "Agc|Res", True, "None"),
    "AgcDriverSetHsOffchipParam": ("agc.call", "Agc|Res", True, "None"),
    "AgcDriverRegisterWorkloadStream": ("agc.call", "Agc|Res", True, "None"),
}


def read(path):
    return path.read_bytes().decode("utf-8").replace("\r\n", "\n")


def signatures():
    sigs = {}
    src = read(KYTY / "src/libs/agc.cpp")
    for m in re.finditer(r"^([\w:\*<> ]+?)\s*KYTY_SYSV_ABI\s*\n?\s*(Agc\w+)\s*\(([^)]*)\)\s*\{", src, re.M):
        sigs[m.group(2)] = " ".join(m.group(3).split())
    header = read(KYTY / "src/graphics/presentation/videoOut.h")
    for m in re.finditer(r"KYTY_SYSV_ABI\s+([\w:\*<> ]+?)\s+(VideoOut\w+)\s*\(([^)]*)\);", header):
        sigs[m.group(2)] = " ".join(m.group(3).split())
    return sigs


def registrations():
    regs = []
    for name in ("src/libs/libAgcDriver.cpp", "src/libs/libVideoOut.cpp"):
        text = read(KYTY / name)
        text = re.sub(r"LIB_FUNC\(\"([^\"]+)\",\s*\n\s*", r'LIB_FUNC("\1", ', text)
        for m in re.finditer(r'(?:LIB_FUNC|SVTRACE_LIB_FUNC)\("([^"]+)",\s*([\w:]+)\);(?:\s*//\s*(\w+))?', text):
            regs.append((m.group(1), m.group(2).split("::")[-1], m.group(3)))
    return regs


def parse_params(text):
    if not text.strip() or text.strip() == "void":
        return []
    out = []
    for i, p in enumerate(text.split(",")):
        p = re.sub(r"/\*\s*(\w+)\s*\*/", r"\1", p.strip())
        m = re.match(r"(.*?)(\w+)$", p)
        typ, name = m.group(1).strip(), m.group(2)
        if not typ:
            typ, name = name, f"a{i}"
        out.append((typ, name))
    return out


def space_of(fn):
    for space, key in (("cx", "Cx"), ("sh", "Sh"), ("uc", "Uc")):
        if key in fn:
            return space
    return "cx"


def kind_for(fn, index, typ, name, params):
    t = typ.replace("const", "").replace("volatile", "").strip()
    if t == "CommandBuffer*":
        return "cb"
    if t == "ShaderRegister":
        return "reg." + space_of(fn)
    if t == "ShaderRegister*" and name == "regs":
        names = [p[1] for p in params]
        return f"regs.{space_of(fn)}@{names.index('num_regs')}" if "num_regs" in names else "p"
    if t == "char*":
        return "s"
    if t == "float":
        return "f"
    if t == "bool":
        return "b"
    if "*" in t:
        if index == 0 and name in ("cmd", "packet", "start") and t.startswith("uint32_t"):
            return "pkt"
        return "p"
    if t in ("int", "int32_t", "int64_t", "int16_t", "int8_t"):
        return "i"
    if t.startswith("uint"):
        return "x" if HEX_NAMES.search(name) else "u"
    return "p" if "Equeue" in t else "x"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--boundary", default=str(Path("D:/SkylineVice/target/wk-r71-kytybound/boundary.tsv")))
    args = parser.parse_args()
    titled = {}
    boundary = Path(args.boundary)
    if boundary.exists():
        with boundary.open(encoding="utf-8") as f:
            for row in csv.reader(f, delimiter="\t"):
                if row and row[0] in MODULES:
                    titled[row[1]] = (row[2], row[3])
    sigs = signatures()
    lines = ["// Generated by tools/kyty/svtrace_agc_table.py. Do not edit; re-run the generator.",
             "// {nid, sce name, Kyty function, kind, channels, session, title call sites, params, decoder}",
             "// clang-format off"]
    for nid, fn, alias in registrations():
        params = parse_params(sigs[fn])
        spec = ",".join(f"{n}:{kind_for(fn, i, t, n, params)}" for i, (t, n) in enumerate(params))
        sce = titled[nid][0] if nid in titled else (alias or "sce" + fn)
        sites = titled[nid][1] if nid in titled else "0"
        kind, channels, session, extra = SPECIAL.get(fn, ("agc.call", "Agc", False, "None"))
        mask = "|".join(f"Ch({c})" for c in channels.split("|"))
        lines.append(f'\t{{"{nid}", "{sce}", "{fn}", "{kind}", {mask}, {"true" if session else "false"}, '
                     f'{sites}, "{spec}", Extra::{extra}}},')
    lines.append("// clang-format on")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"wrote {OUT} ({len(lines) - 4} rows, {len(titled)} title imports)")


if __name__ == "__main__":
    main()
