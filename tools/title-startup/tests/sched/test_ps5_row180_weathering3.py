"""Weathering3 offline preflight, generated x64 fixture and scratch attach (never boots)."""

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
from tests.sched.test_ps5_row180_weathering import BASELINE, ELF, stock_windows
import installers.sched.attach_ps5_row180_weathering3 as w
import installers.sched.attach_ps5_row180_weathering as v1

R13 = ROOT / 'target/ps5-boot-current/retail.exe'
SMH = ROOT / 'target/ps5-boot-current/retail.exe'
OUT = ROOT / 'target/wk-stop-r16-1a'
OWN = (w.UPDATE, w.RETIRE, *w.READERS, w.EXTENT)  # windows no other round has patched
V1_SPECS = (v1.DECLARE, v1.SECOND, v1.BUFFER, v1.RECIPE, *v1.SEM_WINDOWS)


def preflight():
    specs = [(va, len(bytes.fromhex(raw))) for va, raw in (*w.WINDOWS, *w.ANCHORS)]
    want = [bytes.fromhex(raw) for _, raw in (*w.WINDOWS, *w.ANCHORS)]
    for path, is_elf in ((ELF, True), (BASELINE, False), (SMH, False)):
        data, body = stock_windows(path, is_elf)
        found = observations(path, is_elf, specs)
        assert found == want, path
        data.update(zip((w._pe(va) for va, _ in specs), found, strict=True))

        def read(rva, size, data=data, body=body):
            value = body if rva == w._pe(0x0252F350) and size == len(body) else data[rva]
            return value[:size]
        w.validate(read)
        for va, raw in (*w.WINDOWS, *w.ANCHORS):
            rva, before = w._pe(va), data[w._pe(va)]
            for i in {0, len(before) - 1}:
                data[rva] = before[:i] + bytes([before[i] ^ 1]) + before[i + 1:]
                try:
                    w.validate(read)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'accepted mutation at RVA {rva + i:08X}')
                finally:
                    data[rva] = before
    # The integrated r13 PE: v1 windows are already the weathering2 (v1) JMPs, the
    # new windows are untouched original bytes.
    patched = observations(R13, False, [(va, 1) for va, _ in V1_SPECS])
    assert all(b == b'\xe9' for b in patched), 'r13 PE does not carry the v1/v2 arm'
    mine = observations(R13, False, [(va, len(bytes.fromhex(raw))) for va, raw in (*OWN, *w.ANCHORS[-1:])])
    assert mine == [bytes.fromhex(raw) for _, raw in (*OWN, *w.ANCHORS[-1:])], 'r13 new windows differ'
    # 03160A1F is a call to 026A900 and 0633A1FE to 0330C590.
    for (va, raw), callee in ((w.UPDATE, 0x026A900), (w.RETIRE, 0x0330C590)):
        assert va + 5 + struct.unpack('<i', bytes.fromhex(raw)[1:])[0] == callee
    spans = sorted((va, va + len(bytes.fromhex(raw))) for va, raw in w.WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), 'overlapping windows'
    print(f'preflight: {len(w.WINDOWS)} windows + {len(w.ANCHORS)} anchors identical in ELF, baseline, SMH PE; '
          f'r13 PE: v1 arm present, {len(OWN)} new windows original; edge mutations rejected')


class Rig:
    """Win64 process hosting the generated thunks at ELF-shaped RVAs."""
    SCENE, STATE, LANE, ENTRY = (0x0C000000 + i * 0x10000 for i in range(4))

    def __init__(self):
        k = self.k = c.WinDLL('kernel32', use_last_error=True)
        k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
        k.VirtualAlloc.restype = c.c_void_p
        k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
        k.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
        k.AddVectoredExceptionHandler.restype = c.c_void_p
        k.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
        self.image = k.VirtualAlloc(None, 0x0C100000, 0x2000, 4)
        assert self.image
        self.caught = []
        self.ud2 = set()
        self.repaired = self.ENTRY + 0xF00
        self.keys = {key: self.STATE + 0x40 * i for i, key in enumerate(w._KEYS)}
        self.mock_at = {key: self.SCENE + 0xC000 + 0x40 * i for i, key in enumerate(w._KEYS)}
        self.iat_at = self.SCENE + 0xF000
        self.emit(self.STATE, bytes(0x400), 4)
        self.emit(self.LANE, bytes(0x400), 4)
        for cell in (0x0B3F4EB8, 0x0B3F4EC0, 0x0B3F54B8, 0x0B3F55DC, 0x0B3F4F20, 0x0B3F4FA0):
            self.emit(w._pe(cell), bytes(0x400), 4)
        iats = {}
        for i, key in enumerate(w._KEYS):
            # mock: record RDI,RSI,RDX,RCX at +0..0x18, return [state+0x20]; count calls at +0x28
            code = (self.imm('49bb', self.image + self.keys[key])
                    + bytes.fromhex('49893b4989730849895310 49894b18 49ff4328 498b4320c3'.replace(' ', '')))
            self.emit(self.mock_at[key], code)
            self.emit(self.iat_at + 8 * i, struct.pack('<Q', self.image + self.mock_at[key]), 4)
            iats[key] = self.iat_at + 8 * i
        self.fragment, self.patches = w.build(self.SCENE, iats)
        assert len(self.fragment) < 0xC000, len(self.fragment)
        self.emit(self.SCENE, bytes(self.fragment))
        bases = [p[2] for p in self.patches] + [self.SCENE + len(self.fragment)]
        self.thunk = {}
        for (site, raw, base, _), end in zip(self.patches, bases[1:]):
            self.thunk[site] = (base, end)
            self.ud2.add(self.image + end - 2)
        self.pad = False
        self.r14 = False                      # driver saves r14 (callee-saved) so a test may set it
        self.emit(self.repaired + 0x80, bytes.fromhex('b8dec00000415e') + self.EPILOGUE())
        self.emit(self.repaired, bytes.fromhex('b8dec00000') + self.EPILOGUE())
        self.emit(self.repaired + 0x40, bytes.fromhex('b8dec00000') + self.EPILOGUE(True))
        self.sites = {}
        self.driver_at = self.ENTRY

    @staticmethod
    def imm(op, value):
        return bytes.fromhex(op) + struct.pack('<Q', value)

    @staticmethod
    def rel(op, at, target):
        return bytes.fromhex(op) + struct.pack('<i', target - at - 5)

    def emit(self, at, blob, protect=0x40):
        assert self.k.VirtualAlloc(self.image + at, len(blob), 0x1000, protect)
        c.memmove(self.image + at, bytes(blob), len(blob))

    def q(self, at):
        return c.c_uint64.from_address(self.image + at)

    def b(self, at):
        return c.c_uint8.from_address(self.image + at)

    def state(self, key, off):
        return self.q(self.keys[key] + off)

    def set_return(self, key, value):
        self.state(key, 0x20).value = value

    def calls(self, key):
        return self.state(key, 0x28).value

    def reset(self):
        for key in w._KEYS:
            for off in range(0, 0x30, 8):
                self.state(key, off).value = 0

    def stage(self, spec, *, resume_to=None, tail=b'', regs='', stack_pad=False, stock_marker=0xD7):
        """JMP-patched site; the resume point (and the stock callee) is an epilogue."""
        va, raw = spec
        site, size = w._pe(va), len(bytes.fromhex(raw))
        base, _ = self.thunk[site]
        self.emit(site, self.rel('e9', site, base).ljust(size, b'\x90') + tail + self.EPILOGUE(stack_pad))
        return site, size

    @staticmethod
    def EPILOGUE(pad=False):
        return (b'\x48\x83\xc4\x10' if pad else b'') + bytes.fromhex('415f5f5e5d5bc3')

    def driver(self, site, n, *, extra='', pad=False, r14=None):
        start = self.ENTRY + 0x100 * n
        prefix = (bytes.fromhex('535556574157') + self.imm('48bb', self.image + self.LANE)
                  + self.imm('48bd', self.image + self.LANE + 0x200) + self.imm('48bf', 0xFEDCBA9988776655)
                  + self.imm('49bf', 0x123405678) + (bytes.fromhex('4156' '49c7c6') + struct.pack('<i', r14) if r14 is not None else b'')
                  + bytes.fromhex(extra)
                  + (bytes.fromhex('4883ec08' '6a00') if pad else b''))
        self.emit(start, prefix + self.rel('e9', start + len(prefix), site))
        return c.WINFUNCTYPE(c.c_uint64)(self.image + start)

    def handler(self):
        @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
        def handler(info):
            rip = c.c_uint64.from_address(info[1] + 0xF8)
            if c.c_uint32.from_address(info[0]).value != 0xC000001D or rip.value not in self.ud2:
                return 0
            self.caught.append(rip.value)
            rip.value = self.image + self.repaired + (0x80 if self.r14 else 0x40 if self.pad else 0)
            return -1
        self.h = handler
        self.cookie = self.k.AddVectoredExceptionHandler(1, handler)
        assert self.cookie

    def close(self):
        self.k.RemoveVectoredExceptionHandler(self.cookie)
        self.k.VirtualFree(self.image, 0, 0x8000)


def fixture():
    r = Rig()
    r.handler()
    img, lane = r.image, r.LANE
    parent = lane + 0x200
    pe = w._pe
    snap = lane + 0x300
    try:
        r.emit(snap, bytes([3, 5, 7, 9]), 4)
        r.q(lane + 0x208).value = 0xCAFE                 # [rbp+8], the parent return word

        def caught():
            return len(r.caught)

        # ---------------- declaration 0252F389
        r.emit(pe(0x03948FC0), bytes.fromhex('b8d7000000c3'))       # stock registry call
        r.emit(pe(0x0252F3DC), bytes.fromhex('0fb6c2') + r.EPILOGUE())  # returns DL (selector 1)
        site, _ = r.stage(w.DECLARE)                                  # site+5 = 0252F38E epilogue
        decl = r.driver(site, 0, extra='48c7c6aa000000')              # RSI=flags (orig), RDI=name
        r.reset()
        r.set_return('prepare', 0)
        assert decl() & 0xFFFFFFFF == 0xD7 and r.calls('prepare') == 1 and r.calls('effect') == 0
        assert r.q(lane + 0x70).value == 0 and r.q(pe(0x0B3F4EB8)).value == 0
        assert [r.state('prepare', o).value for o in (0, 8, 0x10, 0x18)] == [
            img, 0xFEDCBA9988776655, 0xAA, 0xCAFE]
        r.set_return('prepare', img + snap)
        r.set_return('effect', 0xE0F0)
        assert decl() == 5                                            # DL = selector 1, resumed at 0252F3DC
        assert r.q(pe(0x0B3F4EB8)).value == 0xE0F0 and r.b(pe(0x0B3F4EC0)).value == 3
        assert r.q(lane + 0x70).value == img + snap and r.state('effect', 0).value == img
        r.set_return('effect', 0)
        before = caught()
        assert decl() == 0xC0DE and caught() == before + 1
        print('x64 declaration: stock replay, native publish (effect cell, selector, snapshot), focused stop')

        # ---------------- second selector pair 0252F83C
        r.reset()
        site, _ = r.stage(w.SECOND)
        r.emit(pe(0x0252F894), bytes.fromhex('0fb6c2') + r.EPILOGUE())
        second = r.driver(site, 1, extra='48c7c034120000')
        r.q(lane + 0x70).value = 0
        r.q(pe(0x0B3F4EB8)).value = 0x5151
        r.emit(site + 7, bytes.fromhex('4889c8' '4889c8') + r.EPILOGUE())  # rax = rcx (replayed load)
        assert second() == 0x5151
        r.q(lane + 0x70).value = img + snap
        assert second() == 9                                           # DL = selector 3
        assert r.b(pe(0x0B3F54B8)).value == 7 and r.q(pe(0x0B3F55DC)).value & 0xFFFF == 0x1234
        print('x64 second selector pair: stock replay and native publication')

        # ---------------- seed 0252F803
        r.reset()
        r.q(lane + 0x70).value = 0
        site, _ = r.stage(w.BUFFER, stack_pad=True)
        r.pad = True
        r.emit(pe(0x02C1F370), bytes.fromhex('b8d7000000c3'))
        seed = r.driver(site, 2, pad=True)
        assert seed() & 0xFF == 0xD7 and r.calls('seed') == 0         # no snapshot: stock replay
        r.q(lane + 0x70).value = img + snap
        r.set_return('seed', 1)
        assert seed() & 0xFF == 1 and r.calls('seed') == 1            # native: AL=1
        assert (r.state('seed', 0).value, r.state('seed', 8).value, r.state('seed', 0x18).value) == (
            img, img + snap, img + parent)
        spill = r.state('seed', 0x10).value
        assert c.c_uint64.from_address(spill + 0xD0).value == 0       # stack mode word
        assert c.c_uint64.from_address(spill + 0x20).value == 0xFEDCBA9988776655  # RDI
        r.set_return('seed', 3)
        before = caught()
        assert seed() & 0xFF == 0 and caught() == before             # allocation failure: false
        r.set_return('seed', 2)
        assert seed() == 0xC0DE and caught() == before + 1
        r.pad = False
        print('x64 seed: stock replay, native AL=1, allocation failure AL=0, focused reject, spill ABI')

        # ---------------- recipe gate 0252F993
        r.reset()
        site, _ = r.stage(w.RECIPE)                                    # site+7 = 0252F99A epilogue
        r.q(pe(0x0B3F4EB8)).value = 0x7B7B
        r.emit(site + 7, bytes.fromhex('415e') + r.EPILOGUE())      # driver saved r14
        r.r14 = True
        gate = r.driver(site, 3, r14=0x40)
        r.q(lane + 0x70).value = 0
        assert gate() == 0x7B7B and r.calls('gate') == 0              # stock replay (rax = cell)
        r.q(lane + 0x70).value = img + snap
        r.set_return('gate', 1)
        assert gate() == 0x7B7B and r.calls('gate') == 1              # loop continues in stock
        assert [r.state('gate', o).value for o in (0, 8, 0x10, 0x18)] == [
            img, img + snap, img + lane, img + parent]
        r.reset()
        first = r.driver(site, 20, r14=0x40)           # r14 = 0x40: iteration 0
        r.set_return('gate', 1)
        assert first() == 0x7B7B and r.calls('gate') == 1
        r.set_return('gate', 2)
        before = caught()
        assert first() == 0xC0DE and caught() == before + 1           # refusal on iteration 0 only
        for n, r14 in enumerate((0x41, 0x7F, 0x140)):                 # iterations 1..63: stock body, no gate
            r.reset()
            r.set_return('gate', 2)
            skip = r.driver(site, 21 + n, r14=r14)
            before = caught()
            assert skip() == 0x7B7B and r.calls('gate') == 0 and caught() == before
        r.r14 = False
        print('x64 recipe gate: stock replay, iteration-0-only gate, pass-through to the stock loop, focused stop')

        # ---------------- update 03160A1F
        r.reset()
        site, _ = r.stage(w.UPDATE)
        r.emit(pe(0x026A900), bytes.fromhex('b8d7000000c3'))
        update = r.driver(site, 4, extra='48c7c611110000' '48c7c222220000' '48c7c0aa000000')
        r.set_return('update', 0)
        assert update() & 0xFFFFFFFF == 0xD7
        assert [r.state('update', o).value for o in (0, 8, 0x10)] == [img, 0x1111, 0x2222]
        r.set_return('update', 1)
        assert update() & 0xFF == 0xAA                                  # stock skipped, RAX preserved
        r.set_return('update', 2)
        before = caught()
        assert update() == 0xC0DE and caught() == before + 1
        print('x64 update: stock replay, native skip with registers preserved, focused reject')

        # ---------------- retire 0633A1FE
        r.reset()
        site, _ = r.stage(w.RETIRE)
        r.emit(pe(0x0330C590), bytes.fromhex('b8d7000000c3'))
        retire = r.driver(site, 5, extra='48c7c744332211')
        r.set_return('retire', 1)
        assert retire() & 0xFF == 0xD7                                  # stock destructor always runs
        assert [r.state('retire', o).value for o in (0, 8)] == [img, 0x11223344]
        assert r.calls('retire') == 1
        print('x64 retire: owner released first, stock destructor replayed')

        # ---------------- readers (reset, accumulate, classifier and generator are cuts, tested below)
        cuts = (w.GENERATOR, w.RESET, w.ACCUMULATE, w.CLASSIFIER)
        readers = [spec for spec in w.READERS if spec not in cuts]
        for n, spec in enumerate(readers):
            r.reset()
            dest = (bytes.fromhex(spec[1])[2] >> 3) & 7
            r.q(pe(0x0B3F4EB8)).value = 0x9000 + n
            site, _ = r.stage(spec, tail=bytes([0x48, 0x89, 0xC0 | (dest << 3)]))
            reader = r.driver(site, 6 + n)
            r.set_return('reader', 0)
            assert reader() == 0x9000 + n
            assert [r.state('reader', o).value for o in (0, 8)] == [img, img + site]
            r.set_return('reader', 2)
            before = caught()
            assert reader() == 0xC0DE and caught() == before + 1
        print(f'x64 readers: {len(readers)} sites replay the exact load or take the focused stop')

        # ---------------- generator cut 0633C8E8 (r54-p9): rdx = guest R14, join 0633CA6F
        r.reset()
        r.q(pe(0x0B3F4EB8)).value = 0x9100
        site, _ = r.stage(w.GENERATOR)
        r.emit(site + 7, bytes.fromhex('415e') + r.EPILOGUE())       # stock continuation: rax = cell
        r.emit(pe(w.GENERATOR_JOIN), bytes.fromhex('b8a5a50000' '415e') + r.EPILOGUE())
        r.r14 = True
        cut = r.driver(site, 40, r14=0x7777)
        r.set_return('generator', 0)
        assert cut() == 0x9100 and r.calls('generator') == 1          # status 0: stock load replays
        assert [r.state('generator', o).value for o in (0, 8, 0x10)] == [img, img + site, 0x7777]
        r.set_return('generator', 1)
        assert cut() & 0xFFFFFFFF == 0xA5A5                           # status 1: skip to the join
        r.set_return('generator', 2)
        before = caught()
        assert cut() == 0xC0DE and caught() == before + 1             # anything else: focused stop
        r.r14 = False
        print('x64 generator cut: stock replay, native resume at 0633CA6F, focused stop, ctx = R14')

        # ---------------- reset cut 0315DCFC (r55-n3): rdx = guest R12, join 0315DEDE with R14D and
        # [RSP+0x60] reproduced: r14d = ((r14d >> ebx) >> 1) + 7, [rsp+0x60] = (r9d >> 1) + 7
        r.reset()
        r.q(pe(0x0B3F4EB8)).value = 0x9200
        guard = '4154' '49c7c477770000' '4881ec00010000'               # push r12; r12 = ctx; sub rsp,0x100
        regs = guard + 'bb01000000' '49c7c1c0030000'                   # ebx = 1, r9 = 960
        unwind = '4881c400010000' '415c' '415e'                          # add rsp,0x100; pop r12; pop r14
        site, size = r.stage(w.RESET, tail=bytes.fromhex(unwind))
        r.emit(pe(w.RESET_JOIN), bytes.fromhex('8b442460' '48c1e020' '4489f1' '4809c8' + unwind) + r.EPILOGUE())
        r.r14 = True
        cut = r.driver(site, 42, r14=1080, extra=regs)
        r.set_return('reset', 0)
        assert cut() == 0x9200 and r.calls('reset') == 1               # status 0: stock load replays
        assert [r.state('reset', o).value for o in (0, 8, 0x10)] == [img, img + site, 0x7777]
        r.set_return('reset', 1)
        result = cut()
        assert result & 0xFFFFFFFF == ((1080 >> 1) >> 1) + 7 == 277, hex(result)      # r14d at the join
        assert result >> 32 == (960 >> 1) + 7 == 487, hex(result)                      # [rsp+0x60] at the join
        assert bytes.fromhex(w.RESET_LIVE)[:5] == bytes.fromhex('c44263f7f6')           # the stock shrx at 0315DD0F
        r.r14 = False
        print('x64 reset cut: stock replay, native resume at 0315DEDE with r14d=277 and [rsp+0x60]=487, ctx = R12')

        # ---------------- accumulate / classifier cuts (r55-n3): rdx = guest RBX / R14, joins 0633B0F8 / 0633C15F
        for n, (spec, join, name, ctx) in enumerate(((w.ACCUMULATE, 0x0633B0F8, 'accumulate', None),
                                                     (w.CLASSIFIER, w.CLASSIFIER_JOIN, 'classifier', 0x6666))):
            r.reset()
            r.q(pe(0x0B3F4EB8)).value = 0x9300 + n
            site, _ = r.stage(spec)
            r.emit(site + 7, bytes.fromhex('415e') + r.EPILOGUE() if ctx else r.EPILOGUE())
            r.emit(pe(join), bytes.fromhex('b8b1b10000') + (bytes.fromhex('415e') if ctx else b'') + r.EPILOGUE())
            if ctx:
                r.r14 = True
            cut = r.driver(site, 43 + n, r14=ctx)
            r.set_return(name, 0)
            assert cut() & 0xFFFFFFFF == 0x9300 + n and r.calls(name) == 1
            if ctx:
                assert [r.state(name, o).value for o in (0, 8, 0x10)] == [img, img + site, ctx]
            else:
                assert [r.state(name, o).value for o in (0, 8)] == [img, img + site]
                assert r.state(name, 0x10).value == img + r.LANE      # ctx = guest RBX (the driver sets it to the lane)
            r.set_return(name, 1)
            assert cut() & 0xFFFF == 0xB1B1
            r.set_return(name, 2)
            before = caught()
            assert cut() == 0xC0DE and caught() == before + 1
            r.r14 = False
        print('x64 accumulate and classifier cuts: stock replay, native resume at the joins, focused stop')

        # ---------------- pixel extent capture 041EAFBB: esi = r14d (w + 31), edx = r12d (h)
        r.reset()
        site, _ = r.stage(w.EXTENT, tail=bytes.fromhex('415c415e'))
        r.r14 = True
        capture = r.driver(site, 41, r14=1951, extra='4154' '49c7c438040000')   # r14d = 1920 + 31, r12 = 1080
        r.set_return('extent', 0)
        assert capture() & 0xFFFFFFFF == 1080 + 31                    # the factory's own lea replays
        assert [r.state('extent', o).value for o in (0, 8, 0x10)] == [img, 1951, 1080]
        r.r14 = False
        print('x64 extent capture: (w + 31, h) published, original lea replayed')
    finally:
        r.close()


def scratch_attach():
    tools = ROOT / 'tools/title-startup'
    text = (tools / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    if 'install_row180_weathering3(' not in text:    # tree still on round 2: swap it in
        assert 'install_row180_weathering2(' in text, 'tree carries neither weathering2 nor 3'
        text = text.replace('attach_ps5_row180_weathering2 import', 'attach_ps5_row180_weathering3 import')
        text = text.replace('install_row180_weathering2', 'install_row180_weathering3')
    OUT.mkdir(parents=True, exist_ok=True)
    script = OUT / 'scratch_attach.py'
    script.write_text(text, encoding='utf-8')
    dest = OUT / 'retail-weathering3.exe'
    dest.unlink(missing_ok=True)
    subprocess.run([_SV_sys.executable, '-B', str(script), str(BASELINE), str(dest)], check=True,
                   cwd=ROOT, env={**os.environ, 'PYTHONPATH': str(tools)})
    sites = [(va, 1) for va, _ in w.WINDOWS]
    assert len({a for a, _ in sites}) == len(sites)
    assert all(x == b'\xe9' for x in observations(dest, False, sites))
    print(f'scratch attach: {len(sites)} weathering3 JMPs read back ({dest.name})')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    args = parser.parse_args()
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
