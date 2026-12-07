"""Preflight, x64 thunk fixture and Rust/RTX tests for the ambient_map grid arm.

Usage: py -3.12 tools/title-startup/tests/post/test_ps5_ambient_compute.py --scratch <dir> [--vulkan]
The Rust tests read the local dump ($SKYLINEVICE_DUMP/shaders.rpf, or
SKYLINEVICE_SHADERS_RPF). No title shader bytes are stored in the repository.
"""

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
import ctypes as C
import mmap
import os
from pathlib import Path
import struct
import subprocess
import tempfile

import installers.post.attach_ps5_ambient_compute as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
PES = [ROOT / f'target/{stage}/retail.exe' for stage in (
    'ps5-boot-current',)]

# Stock arm facts the detour relies on (ELF VA, bytes).
ARM_FACTS = (
    (0x02D75B51, '803dadfa330a01'),   # cmp byte [D0B5605], 1
    (0x02D75B58, '0f85c6020000'),     # jnz 02D75E24 (other arm)
    mod.WINDOW,
    mod.ARGS_ACCESS,
    mod.LIST_ACCESS,                  # r60: early list access owned by this installer (was readers)
    (mod.ARGS_ACCESS_JOIN, '803de7fb330a01'),
    (0x01BC5054, 'e87708a100'),       # args root factory, return 01BC5059
    (0x01BC505D, '488905b4044f0b'),   # publish D0B5518
    (0x01BC50A5, 'e8968a79ff'),       # args alias factory, return 01BC50AA
    (0x01BC50AA, '4889058f044f0b'),   # publish D0B5540
    (0x01BC55F3, '488b3d46ff4e0b'),   # rebuild alias (native retired at list alias window)
    (0x01BC5619, '488b3df8fe4e0b'),   # rebuild args root
    (0x062F3A55, '488b1de41adc06'),   # teardown args alias
    (0x062F3AB4, '488b3d5d1adc06'),   # teardown args root
    (0x03184BFE, 'e8fd5c0efd'),       # engine CPU ambient constant upload (not patched)
    (0x031845C3, '899dacf8ffff'),     # engine ambient width at uniform+12
    (0x00137474, 'c4e2599e0503479709'), # CPU camera origin FNMADD
    (0x00137639, 'c5f811ac24a0010000'), # shared camera record+0xC0
    (0x06547443, 'bfe425876e'),       # semantic 0x6E8725E4
    (0x06547472, '6689051bf6ae05'),   # publish semantic ID C036A94
    (0x06549C8A, '4a894ceb40'),       # bind selected ring descriptor by semantic
    (0x03950629, 'e862f9ffff'),       # 0x800-byte engine ring initialization
    (0x0131FDE9, '488905886bd10a'),   # publish CPU map C036978
    (0x0132577C, 'c5d22a3d74e6440d'), # signed bound E773DF8 -> f32
    (0x0132579A, 'c5d22a2562e6440d'), # signed bound E773E04 -> f32
    (0x01325883, 'c5fa11b8d0060000'), # write table+0x6D0
    (0x01325962, 'c5fa11a0dc060000'), # write table+0x6DC

    (0x02D75BF3, 'ff9068010000'),     # +168 ClassifyClear (1,1,1)
    (0x02D75C0B, 'ff90b0010000'),     # +1B0 list view, 5
    (0x02D75C23, 'ff90b0010000'),     # +1B0 args view, 5
    (0x02D75CCA, 'ff9068010000'),     # +168 Classify (n,n,1)
    (0x02D75CE1, 'ff90a0020000'),     # +2A0 root inline view
    (0x02D75CF9, 'ff9098010000'),     # +198 args view, 6
    (0x02D75D13, '488d1d7696650b'),   # lea rbx, E3CF390
    (0x02D75D9F, 'ff9070010000'),     # +170 indirect, args+0
    (0x02D75E19, 'ff9070010000'),     # +170 indirect, args+0x20
    (0x02D75E1F, 'e9a7000000'),       # jmp 02D75ECB
    (mod.JOIN, '803d2ff7330a00'),     # join: cmp byte [D0B5601], 0
    (0x02D75F97, '4989dd'),           # mov r13, rbx (RBX live at join)

    # --- live ambient upload (03180380) and the skipped stock region -------------------------
    mod.LIVE_WINDOW,
    (mod.LIVE_JOIN, '803d4e7a200901'),  # cmp byte [C38C658], 1 after the stock call
    (0x03184B6E, '488bb8d8ffffff'),   # mov rdi, [rax-28h]  (ctx = [fs:-0x28])
    (0x03184B75, 'c6872421010001'),   # mov byte [rdi+12124h], 1 (dirty byte replayed natively)
    (0x03184BBF, 'c6872421010001'),   # same store in the descriptor setup
    (0x03184BFE, 'e8fd5c0efd'),       # call 0026A900: payload [rbp-0x760], 0x120 bytes
    (0x03184BEA, '48c7421020010000'), # mov qword [rdx+10h], 120h (copy size)
    (0x03184BA6, '488d8da0f8ffff'),   # lea rcx, [rbp-0x760] (source payload)
    (0x03184BB8, '488d05e908f309'),   # lea rax, D0B54A8 (destination resource)
    (0x0318459A, '488b0d470ff309'),   # D0B54E8 width source for payload+0xC
    (0x031845C3, '899dacf8ffff'),     # mov [rbp-0x754], ebx (payload+0xC)

    # --- Sky inputs: engine producers behind each table slot ---------------------------------
    # +0xB60 pointer (B78C557C, id BE4542E): +A0(ctx, id, &BE3CE20)
    (0x0164F222, '0fb73505627f0a'),   # movzx esi, word [BE4542E]
    (0x0164F22C, '488d15eddb7e0a'),   # lea rdx, BE3CE20
    (0x0164F236, 'ff90a0000000'),     # call [rax+0A0h]
    # +0x710 texture (25C9B0D4, id BE453D0): +D8(ctx, id, [[BE45A28]+8]+0x28)
    (0x0164F81D, '488b0504627f0a'),   # mov rax, [BE45A28]
    (0x0164F824, '0fb735a55b7f0a'),   # movzx esi, word [BE453D0]
    (0x0164F82E, '488b4008'),         # mov rax, [rax+8]
    (0x0164F832, '488b5028'),         # mov rdx, [rax+28h]
    (0x0164F839, 'ff90d8000000'),     # call [rax+0D8h]
    (0x06418AEA, 'c74106011aff00'),   # BE45A28 request: engine format 0x1A
    (0x06418B02, 'e839da7afb'),       # call 01BC6540 (texture factory)
    (0x06418B8B, '48891d96cea205'),   # mov [BE45A28], rbx
    # +0x60 V# (DAAF2AC8, id C036B20): average-luminance ring [BF03728 + 0x38 + 8*BF03ABC]
    (0x0164EBE8, '486305cd4e8b0a'),   # movsxd rax, dword [BF03ABC]
    (0x0164EBFB, '440fb7351d7f9e0a'), # movzx r14d, word [C036B20]
    (0x0164EC06, '488b44c238'),       # mov rax, [rdx+rax*8+38h]
    (0x0164EC18, '4c8b6828'),         # mov r13, [rax+28h]
    (0x0164EC52, '4e896ce340'),       # mov [rbx+r12*8+40h], r13 (bind into ctx)
    # +0x80 V# (0048742C, id C036A96): 0x7FC-byte row C032C40 + 0x7FC*(tls[-0x144]+tls[-0x3F8])
    (0x01207BD6, '0fb68008fcffff'),   # movzx eax, byte [rax-3F8h]
    (0x01207BEA, '440fb725a4eee20a'), # movzx r12d, word [C036A96]
    (0x01207C14, '4869c0fc070000'),   # imul rax, rax, 7FCh
    (0x01208E51, '488d35e89de20a'),   # lea rsi, C032C40 (memcpy source)
    (0x01208E58, 'bafc070000'),       # mov edx, 7FCh
    # SRT+0x30 camera block: copied at 0013792A, bound at ctx+0x5540+8*(E3D1D12>>2)
    (0x00137939, '0fb71dd2a3290e'),   # movzx ebx, word [E3D1D12]
    (0x0013799D, '4f89bcee40550000'), # mov [r14+r13*8+5540h], r15
    (0x001379A5, '6643c7846e80700000e001'),  # mov word [r14+r13*2+7080h], 1E0h
    # Output [D0B5520]: default alias of [D0B54E8]'s backing; engine format 0x0A, 7 layers
    (0x01BC4F04, '41c74706010aff00'), # [r15+6] = 0xFF0A01 (format 0x0A)
    (0x01BC4F13, '6641c747040700'),   # [r15+4] = 7 (layers)
    (0x01BC4F2B, '488905b6054f0b'),   # mov [D0B54E8], rax
    (0x01BC4F3C, 'e8bf470000'),       # call ConstructDefaultAliasOfViewBacking (01BC9700)
)


# This historical staged PE already replaced parts of the semantic init and
# cold root constructor. These are comparison facts, not installer windows.
HISTORICAL_STAGE_FACTS = {
    0x06547443: '4ffd4883ec',
    0x06547472: '15c5b8a2fd4c39',
    0x03950629: '4883ec0848',
}


def preflight():
    with (ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, \
            mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, hex_bytes in ARM_FACTS:
            assert elf_bytes(elf, va, len(hex_bytes) // 2) == bytes.fromhex(hex_bytes), hex(va)
    for path in PES:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            for va, hex_bytes in ARM_FACTS:
                expected = hex_bytes  # PES contains pristine converted images only.
                assert read(va + 0x10000, len(expected) // 2) == bytes.fromhex(expected), (path, hex(va))
            patches = []
            code = bytearray()
            assert mod.install_ambient_compute(code, 0x20000000, lambda _: 0x30000000,
                                               lambda *p: patches.append(p), read) == 4
            sites = [mod.ARM + 0x10000, mod.ARGS_ACCESS[0] + 0x10000, mod.LIVE_WINDOW[0] + 0x10000,
                     mod.LIST_ACCESS[0] + 0x10000]
            assert [p[0] for p in patches] == sites
            assert [bytes(p[1]) if not isinstance(p[1], str) else bytes.fromhex(p[1]) for p in patches] == [
                bytes.fromhex(w[1]) for w in (mod.WINDOW, mod.ARGS_ACCESS, mod.LIVE_WINDOW, mod.LIST_ACCESS)]
            assert all(p[3] == b'\xe9' for p in patches)
            for site in sites:
                bad = lambda r, n: b'\xcc' * n if r == site else read(r, n)
                code = bytearray()
                try:
                    mod.install_ambient_compute(code, 0x20000000, lambda _: 0x30000000,
                                                lambda *_: (_ for _ in ()).throw(AssertionError('partial')), bad)
                    raise AssertionError('corrupt window accepted')
                except ValueError:
                    assert not code
                # One wrong byte (last byte of the window) must also refuse before any patch.
                one = lambda r, n: (read(r, n)[:-1] + b'\xcc') if r == site else read(r, n)
                code = bytearray()
                try:
                    mod.install_ambient_compute(code, 0x20000000, lambda _: 0x30000000,
                                                lambda *_: (_ for _ in ()).throw(AssertionError('partial')), one)
                    raise AssertionError('one-byte corrupt window accepted')
                except ValueError:
                    assert not code
    print(f'preflight: {len(ARM_FACTS)} arm facts in ELF and {len(PES)} PEs; window refuses corruption', flush=True)


def exercise_thunk():
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k32.VirtualFree.restype = C.c_int
    image = k32.VirtualAlloc(None, 0x0E400000, 0x2000, 0x01)
    assert image
    committed = set()

    def put(rva, data):
        for page in range(rva & ~0xfff, rva + len(data), 0x1000):
            if page not in committed:
                assert k32.VirtualAlloc(image + page, 0x1000, 0x1000, 0x40) == image + page
                committed.add(page)
        C.memmove(image + rva, bytes(data), len(data))

    calls, access_calls, live_calls, status = [], [], [], [0]
    TLS_CELL, FAKE_TLS = 0x2A00, 0x5150_0000_9999

    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t, C.c_size_t)
    def arm(base, wrapper, tls):
        calls.append((base, wrapper, tls))
        return status[0]

    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t)
    def access(base):
        access_calls.append(base)
        return status[0]

    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t, C.c_size_t)
    def live(base, frame, tls):
        live_calls.append((base, frame, tls))
        return status[0]

    def sysv3_to_win64(fn):
        # SysV (RDI, RSI, RDX) -> Win64 (RCX, RDX, R8).
        return (bytes.fromhex('4883ec2849 89d0 4889f9 4889f2 48b8'.replace(' ', ''))
                + struct.pack('<Q', C.cast(fn, C.c_void_p).value) + bytes.fromhex('ffd04883c428c3'))

    # The stage rewrote `mov rax, fs:0`; the real thunk derives the guest FS base from the Windows TLS
    # vector. The fixture replaces only that helper by a read of a cell holding a fake guest FS base.
    real_tls = mod._guest_tls
    mod._guest_tls = lambda t: t.rel('488b05', TLS_CELL)
    try:
        wrapper = 0x5150_0000_1234
        put(0x1800, sysv3_to_win64(arm))
        put(0x2800, struct.pack('<Q', image + 0x1800))
        put(TLS_CELL, struct.pack('<Q', FAKE_TLS))
        site = 0x3000
        put(site, mod.arm_thunk(site, 0x2800))
        # push rbx/rsi/rdi/r15; keep the stock entry alignment; mov r15, imm64; call thunk
        caller = bytes.fromhex('53565741574883ec08') + b'\x49\xbf' + struct.pack('<Q', wrapper) + b'\xe8'
        caller += struct.pack('<i', site - (0x1100 + len(caller) + 4)) + bytes.fromhex('4883c408415f5f5e5bc3')
        put(0x1100, caller)
        put(0x10000 + 0x0D0B55D6, struct.pack('<H', 0xBEEF))       # semantic word the stock load reads
        put(0x10000 + mod.ARM + 7, bytes.fromhex('89f0c3'))         # stock continuation: return ESI
        put(0x10000 + mod.JOIN, bytes.fromhex('4889d8c3'))          # join: return RBX
        call = C.WINFUNCTYPE(C.c_size_t)(image + 0x1100)
        status[0] = 0
        assert call() == 0xBEEF, 'stock replay must load the semantic word'
        status[0] = 1
        assert call() == image + 0x10000 + mod.RBX_AT_JOIN, 'native skip must set RBX and resume at the join'
        assert calls == [(image, wrapper, FAKE_TLS)] * 2, calls
        # Exact pre-arm args access: verify staged stock view+8 value and the
        # native skip with a null guest slot (no dereference).
        put(0x1900, bytes.fromhex('4883ec284889f948b8') + struct.pack('<Q', C.cast(access, C.c_void_p).value)
            + bytes.fromhex('ffd04883c428c3'))
        put(0x2900, struct.pack('<Q', image + 0x1900))
        access_site = 0x4000
        put(access_site, mod.args_access_thunk(access_site, 0x2900))
        caller = bytes.fromhex('4883ec28e8') + struct.pack('<i', access_site - (0x1200 + 9)) + bytes.fromhex('4883c428c3')
        put(0x1200, caller)
        put(0x5008, struct.pack('<Q', 0xdecafbad))
        argcell = 0x10000 + 0x0D0B5540
        put(argcell, struct.pack('<Q', image + 0x5000))
        put(mod.ARGS_ACCESS[0] + 0x10000 + 11, bytes.fromhex('4889d0c3'))
        put(mod.ARGS_ACCESS_JOIN + 0x10000, bytes.fromhex('b878563412c3'))
        check_access = C.WINFUNCTYPE(C.c_size_t)(image + 0x1200)
        status[0] = 0
        assert check_access() == 0xdecafbad
        status[0] = 1
        put(argcell, bytes(8))
        assert check_access() == 0x12345678
        assert access_calls == [image, image]
        assert mod.args_access_thunk(access_site, 0x2900).endswith(bytes.fromhex('0f0b'))
        # r60 early list access at 02D75983: stock replays all 11 bytes then continues at +11 (rdx = [[D0B5538]+8]);
        # native resumes at the args window 02D759CC without running the stock load.
        list_site = 0x4800
        put(list_site, mod.list_access_thunk(list_site, 0x2900))
        put(0x1280, bytes.fromhex('4883ec28e8') + struct.pack('<i', list_site - (0x1280 + 9)) + bytes.fromhex('4883c428c3'))
        put(0x10000 + 0x0D0B5538, struct.pack('<Q', image + 0x5000))   # list view whose +8 is 0xdecafbad
        put(mod.LIST_ACCESS[0] + 0x10000 + 11, bytes.fromhex('4889d0c3'))   # stock continuation: return RDX
        put(mod.ARGS_ACCESS[0] + 0x10000, bytes.fromhex('b878563412c3'))   # native join at 02D759CC
        check_list = C.WINFUNCTYPE(C.c_size_t)(image + 0x1280)
        before = len(access_calls)
        status[0] = 0
        assert check_list() == 0xdecafbad, 'list stock replay must load view+8 and continue at +11'
        status[0] = 1
        put(0x10000 + 0x0D0B5538, bytes(8))
        assert check_list() == 0x12345678, 'native list access must skip the stock load and join at 02D759CC'
        assert access_calls[before:] == [image, image]
        assert mod.list_access_thunk(list_site, 0x2900).endswith(bytes.fromhex('0f0b')), 'status > 1 must UD2'
        code = mod.arm_thunk(site, 0x2800)
        assert code.endswith(b'\x0f\x0b'), 'status > 1 must reach the focused UD2'

        # Live ambient upload at 03184B3A: stock replay returns the RIP-relative word; native status
        # skips to 03184C03 without running the stock upload region; the callback sees RBP and guest TLS.
        put(0x1A00, sysv3_to_win64(live))
        put(0x2A10, struct.pack('<Q', image + 0x1A00))
        live_site = 0x6000
        put(live_site, mod.live_upload_thunk(live_site, 0x2A10))
        frame = 0x7000_0000_1111
        entry = (bytes.fromhex('55') + b'\x48\xbd' + struct.pack('<Q', frame) + b'\xe9'
                 + struct.pack('<i', live_site - (0x1300 + 1 + 10 + 5)))
        put(0x1300, entry)
        put(0x10000 + 0x0D0B54BA, struct.pack('<H', 0xCAFE))      # word [D0B54BA] the window loads
        put(0x10000 + mod.LIVE_WINDOW[0] + 7, bytes.fromhex('5dc3'))        # stock continuation: pop rbp; ret (EAX = word)
        put(0x10000 + mod.LIVE_JOIN, bytes.fromhex('b8785634125dc3'))       # join: eax = 0x12345678; pop rbp; ret
        enter = C.WINFUNCTYPE(C.c_uint32)(image + 0x1300)
        status[0] = 0
        assert enter() == 0xCAFE, 'stock replay must load the RIP-relative word'
        status[0] = 1
        assert enter() == 0x12345678, 'native capture must skip to 03184C03'
        assert live_calls == [(image, frame, FAKE_TLS)] * 2, live_calls
        assert mod.live_upload_thunk(live_site, 0x2A10).endswith(bytes.fromhex('0f0b')), 'status > 1 must UD2'
    finally:
        mod._guest_tls = real_tls
        assert k32.VirtualFree(image, 0, 0x8000)
    # The real helper derives RDX exactly like the stage's fs:0 shim (TEB TLS vector, title TLS index, +0x1340).
    code = mod.arm_thunk(0x3000, 0x2800)
    assert bytes.fromhex('65488b042558000000') in code and bytes.fromhex('488b04c8488d8040130000') in code
    print('x64: stock replays, args null-view skip, native arm join with RBX and guest TLS, list access stock/native/UD2, live upload '
          'capture skip, UD2 tails', flush=True)


def run_rust(scratch, vulkan):
    arena = ROOT / 'crates/skylinevice-arena-host/src'
    dep = ROOT / 'target/arena-host/release/deps'
    mods = ('startup_font_atlas', 'startup_frame_commands', 'startup_frame_completion', 'startup_cmd_recorders',
            'startup_prim_typedgrid', 'startup_effect_db', 'startup_effect_readiness', 'startup_ambient_sky', 'startup_ambient_compute')
    fixture = '''#![allow(dead_code)]
mod renderer_memory {
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("renderer entry routing is not installed in the fixture") }
}
''' + ''.join(f'#[path = "{(arena / (m + ".rs")).as_posix()}"]\nmod {m};\n' for m in mods)
    with tempfile.TemporaryDirectory(prefix='ambient-', dir=scratch) as out:
        source, binary = Path(out, 'fixture.rs'), Path(out, 'fixture.exe')
        source.write_text(fixture, encoding='utf-8')
        subprocess.run(['rustc', '--edition=2024', '--test', str(source), '-o', str(binary),
                        '-C', 'opt-level=2', '-C', 'debug-assertions=on', '-L', f'dependency={dep}', '--extern', f'ash={dep / "libash-1a73d902eb6b27d5.rlib"}',
                        '--extern', f'anyhow={dep / "libanyhow-f75d33db06c286de.rlib"}'], check=True)
        env = dict(os.environ, VK_LOADER_LAYERS_DISABLE='~implicit~')
        cases = ['startup_ambient_compute::', 'startup_prim_typedgrid::tests::rtx5080_grid_alias_and_gpu_lease'] if vulkan else ['startup_ambient_compute::']
        for case in cases:
            subprocess.run([str(binary), '--nocapture', '--test-threads=1', case]
                           + (['--include-ignored'] if vulkan else []), check=True, timeout=300, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--scratch', required=True, type=Path)
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    preflight()
    exercise_thunk()
    run_rust(args.scratch, args.vulkan)


if __name__ == '__main__':
    main()
