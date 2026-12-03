"""ELF/PE and x64 lane-ticket fixture, optional isolated build and RTX fixture."""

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
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

from installers.frame.attach_ps5_lane_tickets import EXPORTS, WINDOW, emit_entry
from installers.sched.attach_ps5_row188_189 import _pe
from tests.frame.test_ps5_cmd_recorders import BASELINE, HERE, ROOT, SRC, STAGED, replace_once
from tests.frame.test_ps5_frame_completion import K32
from tests.prim.test_ps5_prim_agcdirect import observations

WORK = ROOT / 'target/wk-tickets'
SCRATCH = Path('C:/Users/n1ght/AppData/Local/hermes/cache/scratch')


def preflight():
    elf, original = WINDOW
    for path, is_elf in ((ROOT / '_decomp/ps5-retail/eboot.elf', True), (BASELINE, False), (STAGED, False)):
        raw = bytes.fromhex(original)
        assert observations(path, is_elf, [(elf, len(raw))]) == [raw], path
        print(f'preflight: {path.parent.name}/{path.name} matches {elf:#x}')


def x64():
    va, original = WINDOW
    image = K32.VirtualAlloc(None, 0x02000000, 0x3000, 0x40)
    if not image:
        raise c.WinError(c.get_last_error())
    thunk, mock, iat, data, shim, recovery = 0x4000, 0x2000, 0x3800, 0x3000, 0x1000, 0x1800
    code = emit_entry(thunk, iat)
    trap = image + thunk + len(code) - 2
    hits = []

    def write(rva, raw):
        c.memmove(image + rva, bytes(raw), len(raw))

    words = (c.c_uint64 * 32).from_address(image + data)
    put64 = lambda n: struct.pack('<Q', n)
    # Record image and the six live saved slots and original return/arg7, then
    # write a result to saved RAX. The status resides at word(12).
    capture = b''.join(
        b'\x48\x8b\x96' + struct.pack('<I', off) + bytes((0x48, 0x89, 0x50, (i + 1) * 8))
        for i, off in enumerate((0x20, 0x28, 0x30, 0x38, 0x18, 0x10, 0xd0, 0xd8))
    )
    write(mock, b'\x48\xb8' + put64(image + data) + bytes.fromhex('488938') + capture
          + bytes.fromhex('488b5058488956408b4060c3'))
    write(iat, put64(image + mock))
    write(thunk, code)
    # Stock continuation returns the original arg7 from the replayed RBP frame.
    write(_pe(va) + len(bytes.fromhex(original)), bytes.fromhex('488b4510415f5dc3'))
    write(recovery, bytes.fromhex('b8adde0000c3'))
    sentinels = (0x1234, 0x2345, 0x3456, 0x4567, 0x5678, 0x6789, 0x789a)
    # Preserve Win64 RDI/RSI and place SysV arg7 on the outgoing stack.
    prefix = bytes.fromhex('57564883ec1848b8') + put64(sentinels[-1]) + bytes.fromhex('48890424')
    for opcode, value in zip(('48bf', '48be', '48ba', '48b9', '49b8', '49b9'), sentinels):
        prefix += bytes.fromhex(opcode) + put64(value)
    ret = shim + len(prefix) + 5
    write(shim, prefix + b'\xe8' + struct.pack('<i', thunk - ret) + bytes.fromhex('4883c4185e5fc3'))

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1] + 0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value != trap:
            return 0
        hits.append(rip.value)
        rip.value = image + recovery
        return -1

    cookie = K32.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        fn = c.WINFUNCTYPE(c.c_uint64)(image + shim)
        words[11] = 8 << 56
        for status, expected in ((0, sentinels[-1]), (1, words[11]), (2, 0xdead), (3, 0xdead)):
            words[12] = status
            assert fn() == expected, status
            assert tuple(words[:9]) == (image, *sentinels[:6], image + ret, sentinels[-1])
        assert hits == [trap, trap]
    finally:
        K32.RemoveVectoredExceptionHandler(cookie)
        K32.VirtualFree(image, 0, 0x8000)
    print('x64: six GPRs + stack arg and return, stock prologue, logical zero-counter return, exact UD2')


def overlay_rust(src):
    def edit(file, transform):
        path = src / file
        path.write_text(transform(path.read_text(encoding='utf-8')), encoding='utf-8')

    edit('lib.rs', lambda s: s + '\n#[cfg(all(windows, target_arch = "x86_64"))]\nmod startup_lane_tickets;\n')
    edit('frame/startup_cmd_recorders.rs', lambda s: replace_once(s, '    fn with_timeline<T>(', '    pub(crate) fn with_timeline<T>('))

    def readers(s):
        s = replace_once(s, '        let complete = with_ledger(|ledger| ledger.is_complete(stamp))?', '''        if crate::startup_lane_tickets::logical_lane(split(stamp).0) {
            let complete = crate::startup_lane_tickets::resolve(image, stamp, false)?.is_some();
            unsafe { out.write(u64::from(complete)) };
            return Ok(1);
        }
        let complete = with_ledger(|ledger| ledger.is_complete(stamp))?''')
        return replace_once(s, '        loop {\n            let (gate, device) = {', '''        if crate::startup_lane_tickets::logical_lane(split(stamp).0) {
            let retired = crate::startup_lane_tickets::resolve(image, stamp, true)?
                .context("blocking aggregate wait did not retire")?;
            unsafe { out.write(retired) };
            return Ok(1);
        }
        loop {
            let (gate, device) = {''')

    edit('frame/startup_frame_completion.rs', readers)


def overlay_attach(scratch):
    old = (HERE / "installers/frame/attach_ps5_cmd_recorders.py").read_text(encoding='utf-8')
    (scratch / "installers/frame/attach_ps5_cmd_recorders.py").write_text(replace_once(
        old, '    (0x0158DA20, "554889e54157", 1, "89d2"),\n', ''), encoding='utf-8')
    driver = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    driver = replace_once(driver, 'from installers.frame.attach_ps5_cmd_recorders import ',
                          'from installers.frame.attach_ps5_lane_tickets import EXPORTS as LANE_TICKETS, install_lane_tickets\nfrom attach_ps5_cmd_recorders import ')
    # Append at the end of the names tuple, preserving existing slot indices.
    anchor = '    install_cmd_recorders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    driver = replace_once(driver, anchor, anchor + anchor.replace('install_cmd_recorders', 'install_lane_tickets'))
    return driver


def attach(scratch):
    driver = overlay_attach(scratch)
    driver = replace_once(driver, '    table_size = (len(names) + 1) * 8', '    names += LANE_TICKETS\n    table_size = (len(names) + 1) * 8')
    script = scratch / 'attach_scratch.py'
    script.write_text(driver, encoding='utf-8')
    out = scratch / 'retail.exe'
    subprocess.run([sys.executable, str(script), str(BASELINE), str(out)], cwd=HERE,
                   env={**os.environ, 'PYTHONPATH': str(HERE)}, check=True)
    assert observations(out, False, [(va, 1) for va in (0x158DA20, 0x12DADD0, 0xB46E5, 0x70, 0x255CC0)]) == [b'\xe9'] * 5
    imports = subprocess.check_output(['llvm-readobj', '--coff-imports', str(out)])
    assert all(imports.count(symbol) == 1 for symbol in EXPORTS)
    print('scratch full attach: entry transferred, DCB/group guards and completion readers still attached')


def build(scratch, gpu, full):
    crate = scratch / 'arena-host'
    shutil.copytree(SRC, crate / 'src')
    manifest = (_SV_ROOT / "crates/skylinevice-arena-host/Cargo.toml").read_text(encoding='utf-8')
    for dep in ('native-streaming', 'render-capture'):
        manifest = manifest.replace('../../' + dep, (ROOT / 'tools' / dep).as_posix())
    (crate / 'Cargo.toml').write_text(manifest, encoding='utf-8')
    shutil.copyfile(_SV_ROOT / "Cargo.lock", crate / 'Cargo.lock')
    overlay_rust(crate / 'src')
    args = ['--locked', '--release', '--manifest-path', str(crate / 'Cargo.toml'), '--target-dir', str(WORK)]
    env = {**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1'}
    deps = WORK / 'release/deps'
    if full or not list(deps.glob('libanyhow-*.rlib')):
        subprocess.run(['cargo', 'build', *args], env=env, check=True)
        exports = subprocess.check_output(['llvm-readobj', '--coff-exports', str(WORK / 'release/skylinevice_arena.dll')])
        assert all(symbol in exports for symbol in EXPORTS)
    if gpu:
        # Compile these real snapshot modules apart from unrelated arena unit tests.
        wrapper = scratch / 'tickets_fixture.rs'
        wrapper.write_text('\n'.join(f'#[path = "{(crate / "src" / (name + ".rs")).as_posix()}"] mod {name};' for name in (
            'startup_frame_commands', 'startup_frame_completion', 'startup_cmd_recorders', 'startup_lane_tickets',
        )), encoding='utf-8')
        externs = []
        for name in ('anyhow', 'ash'):
            paths = [deps / f'lib{p.parent.name}.rlib'
                     for p in (deps.parent / '.fingerprint').glob(f'{name}-*/lib-{name}.json')
                     if name != 'ash' or {'loaded', 'debug'} <= set(json.loads(json.loads(p.read_bytes())['features']))]
            assert len(paths) == 1 and paths[0].is_file(), (name, paths)
            externs += ['--extern', f'{name}={paths[0]}']
        exe = scratch / 'tickets_fixture.exe'
        subprocess.run(['rustc', '--edition=2024', '--test', '-A', 'dead_code', '-L', f'dependency={deps}',
                        *externs, '-o', str(exe), str(wrapper)], check=True)
        subprocess.run([str(exe), 'startup_lane_tickets::tests', '--test-threads=1', '--nocapture'], check=True, timeout=90)


def main():
    args = argparse.ArgumentParser()
    for flag in ('attach', 'build', 'gpu'):
        args.add_argument('--' + flag, action='store_true')
    opts = args.parse_args()
    preflight()
    x64()
    with tempfile.TemporaryDirectory(prefix='lane-tickets-', dir=SCRATCH) as scratch:
        if opts.attach:
            attach(Path(scratch))
        if opts.build or opts.gpu:
            build(Path(scratch), opts.gpu, opts.build)


if __name__ == '__main__':
    main()
