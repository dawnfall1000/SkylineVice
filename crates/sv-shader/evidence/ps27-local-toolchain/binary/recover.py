"""Re-read pinned local PE metadata and focused static code. No target execution.
Run with the already-installed Python that provides capstone; uses no PDB cache.
"""
import csv
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import capstone

OUT = Path(__file__).resolve().parent
GXDK = Path('D:/SkylineVice/_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted/2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/GXDK')


def digest(b):
    return hashlib.sha256(b).hexdigest()


class PE:
    def __init__(self, path):
        self.path = path
        self.data = path.read_bytes()
        p = self.u32(0x3c)
        assert self.data[:2] == b'MZ' and self.data[p:p + 4] == b'PE\0\0'
        self.machine = self.u16(p + 4)
        self.timestamp = self.u32(p + 8)
        assert self.u16(p + 24) == 0x20b
        self.base = self.u64(p + 48)
        self.sections = []
        for i in range(self.u16(p + 6)):
            q = p + 24 + self.u16(p + 20) + i * 40
            vs, va, size, off = struct.unpack_from('<4I', self.data, q + 8)
            self.sections.append((va, size, off))

    def u16(self, off):
        return struct.unpack_from('<H', self.data, off)[0]

    def u32(self, off):
        return struct.unpack_from('<I', self.data, off)[0]

    def u64(self, off):
        return struct.unpack_from('<Q', self.data, off)[0]

    def offset(self, rva):
        for va, size, off in self.sections:
            if va <= rva < va + size:
                return off + rva - va
        raise ValueError(hex(rva))

    def text(self, ptr):
        off = self.offset(ptr - self.base)
        return self.data[off:off + 160].split(b'\0')[0].decode('ascii')

    def code(self, start, size):
        off = self.offset(start)
        buf = self.data[off:off + size]
        cs = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        return dict(rva=hex(start), file_offset=hex(off), bytes=size, sha256=digest(buf),
                    instructions=[dict(rva=hex(i.address), mnemonic=i.mnemonic, operands=i.op_str)
                                  for i in cs.disasm(buf, start)])


def labels(pe, off):
    found = []
    for delta in [0, 8, 0x10, 0x18]:
        try:
            found.append(pe.text(pe.u64(off + delta)))
        except (ValueError, UnicodeDecodeError):
            pass
    return found


def main():
    tools = []
    for r in csv.DictReader((OUT / 'artifacts.tsv').open(encoding='utf-8'), delimiter='\t'):
        p = GXDK / r['relative_to_GXDK']
        b = p.read_bytes()
        assert len(b) == int(r['bytes']), p
        assert digest(b) == r['sha256'], p
        tools.append(dict(path=p.as_posix(), sha256=digest(b), bytes=len(b), execution_performed=False))
    xb = PE(GXDK / 'bin/Scarlett/xbsc_xs.dll')
    nb = PE(GXDK / 'gameKit/symbols/Scarlett/newbe_xs.dll')
    records = []
    for arch, addr, plain, deriv in [('GFX10_A', 0x6f9600, 0x6f70d0, 0x6f71b0),
                                      ('GFX10', 0xa67740, 0xa65210, 0xa652f0)]:
        for name, rv in [('sample_a', addr), ('sample', plain), ('sample_d', deriv)]:
            o = xb.offset(rv)
            records.append(dict(architecture=arch, role=name, rva=hex(rv), file_offset=hex(o),
                mnemonic=xb.text(xb.u64(o)), encoding_class=hex(xb.u32(o + 0x14)),
                opcode=hex(xb.u32(o + 0x18)), flags_bytes_1c_27=xb.data[o+0x1c:o+0x28].hex(),
                count_flag_bytes={hex(delta):hex(xb.data[o+delta]) for delta in [0x1d,0x1e,0x20,0x26,0x27,0x29,0x2a,0x32]},
                architecture_view=hex(xb.u32(o+0x68)), sha256=digest(xb.data[o:o+0x70])))
    operand_rows = []
    for arch, rows in [('GFX10_A',[0x486110,0x486220,0x486330]),
                       ('GFX10',[0x7f4b80,0x7f4c90,0x7f4da0])]:
        for rv in rows:
            o = xb.offset(rv)
            operand_rows.append(dict(architecture=arch,rva=hex(rv),file_offset=hex(o),
                header=list(struct.unpack_from('<8I',xb.data,o)),
                operands=[dict(labels=labels(xb, o+delta),type=xb.u32(o+delta+0x20))
                          for delta in [0x20,0x70,0x98,0xc0]],
                sha256=digest(xb.data[o:o+0x110])))
    spans = dict(xbsc_opcode_decode=xb.code(0xd8eb6,0x32),
                 xbsc_mimg_acnt=xb.code(0xd72b0,0x230),
                 xbsc_mimg_acnt_gfx10=xb.code(0xc4ff0,0x230),
                 newbe_sampler_builder=nb.code(0xba3190,0x1d7),
                 newbe_bitfield_helper=nb.code(0xba5c34,0x110))
    analysis_tools = []
    for name in ['llvm-pdbutil','llvm-readobj']:
        p = shutil.which(name)
        assert p
        analysis_tools.append(dict(path=p,sha256=digest(Path(p).read_bytes()),
                                   version=subprocess.check_output([p,'--version'],text=True).strip()))
    result = dict(schema_version=1, tools=tools, analysis_tools=analysis_tools,
                  capstone_version=capstone.__version__,
                  host_pe_machine=hex(xb.machine),host_pe_image_base=hex(xb.base),
                  opcode_records=records,operand_rows=operand_rows,code_spans=spans,
                  limits='Static Xbox comparison only; target binaries never executed. Pseudocode interpretation is in README.md; no PS5 identity inferred.')
    (OUT / 'static-receipt.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8',newline='\n')
    print(json.dumps(dict(verified_artifacts=len(tools),opcode_records=len(records),
                         operand_rows=len(operand_rows),code_spans=len(spans)),indent=2))

if __name__ == '__main__':
    main()
