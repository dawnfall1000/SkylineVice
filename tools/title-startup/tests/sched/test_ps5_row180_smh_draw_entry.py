"""SMH draw-entry offline preflight, generated x64 fixture and scratch attach (never boots)."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import ctypes as c
import os
import struct
import subprocess

from tests.prim.test_ps5_prim_agcdirect import ROOT, observations
from tests.sched.test_ps5_row180_weathering import BASELINE, ELF
import installers.sched.attach_ps5_row180_smh_draw_entry as w

R14 = ROOT / 'target/wk-integ-r14/retail.exe'
OUT = ROOT / 'target/wk-stop-r14-1a'
WINDOWS = (*w.SITES, *w.ANCHORS)


def pe(va):
    return va + 0x10000


def preflight():
    specs = [(va, len(bytes.fromhex(raw))) for va, raw in WINDOWS]
    want = [bytes.fromhex(raw) for _, raw in WINDOWS]
    for path, is_elf in ((ELF, True), (BASELINE, False), (R14, False)):
        found = observations(path, is_elf, specs)
        assert found == want, path
        data = dict(zip((pe(va) for va, _ in specs), found, strict=True))

        def read(rva, size, data=data):
            return data[rva][:size]
        w.validate(read)
        for va, _ in WINDOWS:
            before = data[pe(va)]
            for i in {0, len(before) - 1}:
                data[pe(va)] = before[:i] + bytes([before[i] ^ 1]) + before[i + 1:]
                try:
                    w.validate(read)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'accepted mutation at ELF {va:08X}+{i}')
                finally:
                    data[pe(va)] = before
    # r14 carries the cold native SMH registry cut that leaves the stock map empty.
    smh = observations(R14, False, [(0x0647E19C, 1)])[0]
    assert smh == b'\xe9', 'r14 PE lacks the cold SMH registry call cut'
    spans = sorted((va, va + len(bytes.fromhex(raw))) for va, raw in WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), 'overlapping windows'
    print(f'preflight: {len(WINDOWS)} windows identical in ELF, baseline PE and r14 PE; edge mutations rejected; '
          'r14 carries the cold SMH registry cut')


SENT = {'rbx': 0x1111111111111111, 'rbp': 0x2222222222222222, 'rsi': 0x3333333333333333,
        'rcx': 0x4444444444444444, 'rdx': 0x5555555555555555, 'r8': 0x6666666666666666,
        'r9': 0x7777777777777777, 'r10': 0x8888888888888888, 'r12': 0xAAAAAAAAAAAAAAAA,
        'r13': 0xBBBBBBBBBBBBBBBB, 'r14': 0xCCCCCCCCCCCCCCCC, 'r15': 0xDDDDDDDDDDDDDDDD}
MOV = {'rbx': '48bb', 'rbp': '48bd', 'rsi': '48be', 'rcx': '48b9', 'rdx': '48ba', 'r8': '49b8',
       'r9': '49b9', 'r10': '49ba', 'r12': '49bc', 'r13': '49bd', 'r14': '49be', 'r15': '49bf'}
STORE = (('rax', '498943'), ('rbx', '49895b'), ('rcx', '49894b'), ('rdx', '498953'), ('rsi', '498973'),
         ('rdi', '49897b'), ('rbp', '49896b'), ('r8', '4d8943'), ('r9', '4d894b'), ('r10', '4d8953'),
         ('r12', '4d8963'), ('r13', '4d896b'), ('r14', '4d8973'), ('r15', '4d897b'))
RSP_AT_EXIT = 0x70


def fixture():
    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    SCENE, STATE, ENTRY, EPI = (0x0C000000 + i * 0x10000 for i in range(4))
    image = k.VirtualAlloc(None, 0x0C100000, 0x2000, 4)
    assert image

    def emit(at, blob, protect=0x40):
        assert k.VirtualAlloc(image + at, len(blob), 0x1000, protect)
        c.memmove(image + at, bytes(blob), len(blob))

    def q(at):
        return c.c_uint64.from_address(image + at)

    def imm(op, value):
        return bytes.fromhex(op) + struct.pack('<Q', value)

    def rel(op, at, target):
        return bytes.fromhex(op) + struct.pack('<i', target - at - 5)
    try:
        emit(STATE, bytes(0x400), 4)
        mock_at, mock_iat = SCENE + 0xC000, SCENE + 0xF000
        # export mock: [state+0]=EDI seen, [state+8]++, returns [state+0x10]
        emit(mock_at, imm('49bb', image + STATE) + bytes.fromhex('49893b' '49ff4308' '498b4310' 'c3'))
        emit(mock_iat, struct.pack('<Q', image + mock_at), 4)
        fragment, patches = w.build(SCENE, {'entry': mock_iat})
        assert len(fragment) < 0xC000
        emit(SCENE, bytes(fragment))
        # stock lookup 025244F0: counts calls at [state+0x40], records EDI at +0x48, returns 0x5757
        emit(pe(w.LOOKUP), imm('49bb', image + STATE + 0x40) + bytes.fromhex('49ff03' '49897b08')
             + imm('48b8', 0x5757) + b'\xc3')
        # shared epilogue: store registers/RSP, restore the driver's pushes, return
        epilogue = imm('49bb', image + STATE + 0x100)
        for name, op in STORE:
            offset = [n for n, _ in STORE].index(name) * 8
            epilogue += bytes.fromhex(op) + bytes([offset])
        epilogue += bytes.fromhex('498963') + bytes([RSP_AT_EXIT])        # mov [r11+0x70], rsp
        epilogue += bytes.fromhex('415f415e415d415c5f5e5d5bc3')
        emit(EPI, epilogue)
        sites = {}
        for (site, raw, thunk, _) in patches:
            emit(site, rel('e9', site, thunk) + rel('e9', site + 5, EPI))
            sites[site] = thunk

        def driver(site, n, capacity):
            start = ENTRY + 0x100 * n
            prefix = bytes.fromhex('535556574154415541564157')
            for name, op in MOV.items():
                prefix += imm(op, SENT[name])
            prefix += bytes.fromhex('bf') + struct.pack('<I', capacity)
            prefix += imm('49bb', image + STATE + 0x100)
            prefix += bytes.fromhex('49896378')                            # mov [r11+0x78], rsp (entry)
            emit(start, prefix + rel('e9', start + len(prefix), site))
            return c.WINFUNCTYPE(c.c_uint64)(image + start)

        def check_preserved(skip_rax=True):
            got = {n: q(STATE + 0x100 + 8 * i).value for i, (n, _) in enumerate(STORE)}
            for name, value in SENT.items():
                assert got[name] == value, (name, hex(got[name]))
            assert q(STATE + 0x100 + RSP_AT_EXIT).value == q(STATE + 0x100 + 0x78).value, 'unbalanced stack'
            return got

        for n, (site_va, _) in enumerate(w.SITES):
            site = pe(site_va)
            for capacity, answer, label in ((0, 0xE0F0, 'cold'), (0, 0, 'stock-empty'), (16, 0, 'stock-populated')):
                for off in (0, 8, 0x10, 0x20, 0x40, 0x48):
                    q(STATE + off).value = 0
                q(STATE + 0x10).value = answer
                run = driver(site, 2 * n + (capacity != 0), capacity)
                result = run()
                got = check_preserved()
                assert q(STATE).value == capacity and q(STATE + 8).value == 1, 'export sees EDI'
                if answer:
                    assert got['rax'] == answer and result == answer and q(STATE + 0x40).value == 0, label
                    assert got['rdi'] == capacity
                else:
                    assert got['rax'] == 0x5757 and q(STATE + 0x40).value == 1, label
                    assert q(STATE + 0x48).value == capacity and got['rdi'] == capacity, label
        print(f'x64 fixture: {len(w.SITES)} sites x (cold entry / stock replay with empty map / stock replay with '
              'populated map): result, EDI, all preserved registers and stack balance')
    finally:
        k.VirtualFree(image, 0, 0x8000)


def scratch_attach():
    tools = ROOT / 'tools/title-startup'
    text = (tools / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    anchor = 'from installers.sched.attach_ps5_row180_smh import EXPORTS as ROW180_SMH, install_row180_smh\n'
    assert anchor in text.replace('\r\n', '\n')
    text = text.replace('\r\n', '\n')
    text = text.replace(anchor, anchor + 'from installers.sched.attach_ps5_row180_smh_draw_entry import EXPORTS as ROW180_SMH_DRAW, '
                        'install_row180_smh_draw_entry\n')
    assert text.count('+ ROW180_NAMED_SCOPES + ROW180_SMH + ROW180_HAIR_EXTENT') == 1
    text = text.replace('+ ROW180_NAMED_SCOPES + ROW180_SMH + ROW180_HAIR_EXTENT',
                        '+ ROW180_NAMED_SCOPES + ROW180_SMH + ROW180_SMH_DRAW + ROW180_HAIR_EXTENT')
    call = '    install_row180_smh(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert text.count(call) == 1
    text = text.replace(call, call + call.replace('install_row180_smh(', 'install_row180_smh_draw_entry('))
    script = OUT / 'scratch_attach.py'
    script.write_text(text, encoding='utf-8')
    dest = OUT / 'retail-smh-draw-entry.exe'
    dest.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(dest)], check=True,
                   cwd=ROOT, env={**os.environ, 'PYTHONPATH': str(tools)})
    assert all(x == b'\xe9' for x in observations(dest, False, [(va, 1) for va, _ in w.SITES]))
    print(f'scratch attach: {len(w.SITES)} SMH draw-entry JMPs read back ({dest.name})')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
