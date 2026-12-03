"""Offline preflight, full scratch attach, and RTX fixture for Scaleform producer taps.

    py -3.12 tools/title-startup/tests/ui/test_ps5_sf_publish.py [--attach] [--no-gpu]

Reuses the menu provider's Vulkan/FXDB fixture with a synthetic title stack,
actual producer+reader thunks and a fixture texture/sampler owner. No title boot.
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
import os
from pathlib import Path
import struct
import subprocess
import sys

import capstone
import installers.ui.attach_ps5_sf_publish as sf
import tests.av.test_ps5_menu_providers as menu
from tests.ui.test_ps5_prim_menugaps import HERE, PES, pe_reader

ROOT, SRC, DEPS = menu.ROOT, menu.SRC, menu.DEPS
OUT = ROOT / 'target/wk-sfpub'


def replace(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new, 1)


# Small cross-module changes required for integration. Apply only to scratch sources.
PROVIDER_HELPERS = '''
pub(crate) fn clear_sf_draw(ctx: usize) -> Result<()> {
    with_state(|s| { s.constants.remove(&ctx); Ok(()) })
}

pub(crate) unsafe fn scaleform_draw_matches(hal: usize, kind: Kind, pass: usize) -> Result<bool> {
    with_state(|s| {
        let effects = unsafe { rd::<usize>(hal + HAL_EFFECTS) };
        let (row, ordinal) = match kind {
            Kind::SfSolid => (SF_SOLID_ROW, s.ordinals[0]),
            Kind::SfTex => (SF_TEX_ROW, s.ordinals[1]),
            Kind::Im => return Ok(false),
        };
        Ok(effects != 0 && unsafe {
            draws::bound_pass_is(rd::<usize>(effects + 8 * row), ordinal, 0, pass)
        })
    })
}
'''


def preflight():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw, target in sf.SITES:
        data = bytes.fromhex(raw)
        assert menu.elf_bytes(elf, va, len(data)) == data
        decoded = list(md.disasm(data, va))
        assert sum(ins.size for ins in decoded) == len(data)
        if target is not None:
            assert len(decoded) == 1 and decoded[0].mnemonic == 'call'
            assert int(decoded[0].op_str, 16) == target
    for name, pe in PES.items():
        read = pe_reader(pe)
        for va, raw in sf.WINDOWS:
            assert read(va, len(raw)//2) == bytes.fromhex(raw), (name, hex(va))
    for va, raw in sf.WINDOWS:
        for n in range(len(raw) // 2):
            def corrupt(r, size):
                b = bytearray(menu.elf_bytes(elf, r - 0x10000, size))
                if r == va + 0x10000:
                    b[n] ^= 1
                return bytes(b)
            scene = bytearray()
            try:
                sf.install_sf_publish(scene, 0, lambda _: 0, lambda *_: None, corrupt)
            except ValueError:
                assert not scene
            else:
                raise AssertionError((va, n))
    for bank_slot, start, store, axis_key, filter_key in (
        (0, 0x03866787, 0x038667D4, 0x03010100, 0x101),
        (1, 0x0386681A, 0x0386686A, 0x03030300, 0x101),
        (2, 0x038668B0, 0x03866900, 0x03020200, 0x101),
        (3, 0x038667CF, 0x0386681F, 0x03010100, 0x150101),
        (4, 0x03866865, 0x038668B5, 0x03030300, 0x150101),
        (5, 0x038668FB, 0x03866946, 0x03020200, 0x150101),
    ):
        code = menu.elf_bytes(elf, start, store-start+7)
        assert b'\xb8' + menu.U32.pack(axis_key) in code
        assert b'\xb8' + menu.U32.pack(filter_key) in code
        assert bytes.fromhex('4589') in code[-7:]
        assert code[-4:] == menu.U32.pack(0x1E8+4*bank_slot)
    table = menu.elf_bytes(elf, 0x09E8CFA0, 24)
    assert [v & 7 for v in struct.unpack('<3Q', table)] == [0, 1, 2]
    print(f'Preflight: {len(sf.SITES)} windows in ELF and {len(PES)} PEs; every one-byte corruption rejected; six authored sampler keys', flush=True)


def attach():
    original = HERE / "installers/abi/attach_ps5_arena.py"
    code = original.read_text(encoding='utf-8')
    code = replace(code, 'from installers.prim.attach_ps5_reader_draws import',
        'from installers.ui.attach_ps5_sf_publish import EXPORTS as SF_PUBLISH, install_sf_publish\nfrom attach_ps5_reader_draws import')
    code = replace(code, ' + READER_DRAWS + SCENE_RETIRE', ' + READER_DRAWS + SCENE_RETIRE + SF_PUBLISH')
    line = '    install_reader_draws(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    code = replace(code, line, line + '\n    install_sf_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    baseline = PES['ps5-boot-current']
    exe = OUT / 'sf-publish-retail.exe'
    script = OUT / 'attach_integrated.py'
    script.write_text(code, encoding='utf-8')
    env = {**os.environ, 'PYTHONPATH': str(HERE)}
    runner = 'import sys; _,p,*sys.argv=sys.argv; f=sys.argv[0]; exec(compile(open(p, encoding="utf-8").read(), f, "exec"), {"__file__":f,"__name__":"__main__"})'
    try:
        subprocess.run([sys.executable, '-c', runner, str(script), str(original), str(baseline), str(exe)],
                       check=True, cwd=ROOT, env=env)
        read = pe_reader(exe)
        assert all(read(va, 1) == b'\xe9' for va, _ in sf.WINDOWS)
        print('Full scratch attach: all taps installed after existing window checks', flush=True)
    finally:
        exe.unlink(missing_ok=True)
        script.unlink(missing_ok=True)


FIXTURE_OWNERS = '''
mod renderer_memory {
    use super::*;
    pub fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let g = GPU.lock().unwrap();
        let gpu = g.as_ref().context("missing fixture device")?;
        f(&gpu.instance, gpu.physical, &gpu.device)
    }
}
// Synthetic texfamily registry: exact identities, real GPU image.
mod startup_prim_texfamily {
    use super::*;
    #[derive(PartialEq, Eq)] pub enum Role { Sampled }
    pub struct NativeImage { pub image: vk::Image, pub usage: vk::ImageUsageFlags }
    pub struct NativeBacking { pub image: Arc<NativeImage>, pub generation: u64 }
    pub struct Entry(pub usize, pub usize, pub usize, pub vk::ImageView, pub Arc<NativeBacking>);
    pub static ENTRY: Mutex<Option<Entry>> = Mutex::new(None);
    pub fn resolve_backing(image: usize, backing: usize) -> Option<Arc<NativeBacking>> {
        let g = ENTRY.lock().ok()?;
        let v = g.as_ref()?;
        (v.0 == image && v.1 == backing).then(|| v.4.clone())
    }
    pub fn resolve_token(token: usize) -> Option<(usize, usize, usize, Role, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)> {
        let g = ENTRY.lock().ok()?;
        let v = g.as_ref()?;
        (token == 0x123450).then(|| (v.0, v.2, v.1, Role::Sampled, v.3, v.4.image.clone(), color_range()))
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_set_sf_plane(image: usize, backing: usize, record: usize, tex: usize) -> u32 {
    use startup_prim_texfamily::*;
    let g = GPU.lock().unwrap();
    let Some(gpu) = g.as_ref() else { return 1 };
    let (native, _, view, _) = gpu.images[tex];
    let image_owner = Arc::new(NativeImage {image: native, usage: vk::ImageUsageFlags::SAMPLED});
    *ENTRY.lock().unwrap() = Some(Entry(image, backing, record, view,
        Arc::new(NativeBacking {image: image_owner, generation: 17})));
    0
}
'''


def build_dll():
    for filename in ['prim/startup_reader_chokes.rs', 'prim/startup_reader_draws.rs', 'frame/startup_callback_render.rs', 'ui/startup_menu_providers.rs']:
        source = (SRC / filename).read_text(encoding='utf-8')
        if filename == 'prim/startup_reader_chokes.rs' and 'pub(crate) enum ImageUse' not in source:
            block = (ROOT / 'target/wk-reader-draws/reader_chokes_integration.rs').read_text(encoding='utf-8')
            source = replace(source, 'fn with_recording(image: usize', 'pub(crate) fn with_recording(image: usize')
            source = replace(source, menu.MARKER, block+'\n'+menu.MARKER)
        if filename == 'prim/startup_reader_draws.rs' and 'pub extra_vertex:' not in source:
            source = replace(source, 'fn upload(image: usize', 'pub(crate) fn upload(image: usize')
            source = replace(source, '    pub lease: Lease,\n}\n\n/// Ok(None)',
                             '    pub lease: Lease,\n    pub extra_vertex: Vec<(u32, BufferSlice)>,\n}\n\n/// Ok(None)')
            source = replace(source, '    for (key, view) in request.slots {\n        let target = pipeline',
                             '    draw.vertex.extend(pipeline.extra_vertex.iter().cloned());\n    for (key, view) in request.slots {\n        let target = pipeline')
        if filename == 'frame/startup_callback_render.rs' and 'pub(crate) fn lower_program(' not in source:
            source = replace(source, 'fn lower_program(', 'pub(crate) fn lower_program(')
        if filename == 'ui/startup_menu_providers.rs' and 'pub(crate) fn clear_sf_draw(' not in source:
            source += PROVIDER_HELPERS
        (OUT / filename).write_text(source, encoding='utf-8')
    source = (SRC.parent / 'tests/startup_menu_providers_fixture.rs').read_text(encoding='utf-8')
    for name in ['prim/startup_reader_chokes.rs', 'prim/startup_reader_draws.rs', 'frame/startup_callback_render.rs', 'ui/startup_menu_providers.rs']:
        source = replace(source, f'"../src/{name}"', f'"{name}"')
    source = source.replace('"../src/', f'"{SRC.as_posix()}/')
    source += '\nuse startup_menu_providers as startup_ui_menu_graphics;\n'
    source += f'\n#[path = "{(SRC / "ui/startup_sf_publish.rs").as_posix()}"]\nmod startup_sf_publish;\n' + FIXTURE_OWNERS
    rs = OUT / 'sf_publish_fixture.rs'
    rs.write_text(source, encoding='utf-8')
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--cfg', 'reader_chokes_fixture', '--crate-name', 'sf_publish_fixture', str(rs),
                    '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
                    '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
                    '-L', f'dependency={DEPS}', '--out-dir', str(OUT)], check=True)
    return OUT / 'sf_publish_fixture.dll'


INSTALL_FIXTURE = '''
    for va, raw in sf.WINDOWS:
        commit(PE(va), len(raw)//2 + 8)
        put(PE(va), bytes.fromhex(raw))
    for va, raw, callee in sf.SITES:
        if callee is not None and callee != mod.OP_DRAW_INDEXED:
            commit(PE(callee), 32)
            # Assert the original guest return word is on the stack, then return.
            addr = PE(callee)
            put(addr, bytes.fromhex('488d05') + I32.pack(PE(va)+5-addr-7)
                + bytes.fromhex('483904247401ccc3'))
    for va, raw, _ in sf.SITES:
        if va != 0x01A21276 and va != 0x01A2127B:
            put(PE(va) + len(raw)//2, b'\\xc3')
    put(PE(0x01A21282), b'\\xc3')
    sym = sf.EXPORTS[0]
    iat_slots[sym] = IAT + 0x80
    ptr = k.GetProcAddress(handle, sym)
    assert ptr
    put(iat_slots[sym], U64.pack(ptr))
    assert sf.install_sf_publish(scene, SCENE, lambda n: iat_slots[n], retarget, read) == len(sf.SITES)
'''

STOCK_OBJECTS = '''
    HAL, HAL_ARRAY = D(0x70000), D(0x6100)
    FRAME, VT, BATCH, PRIM, CACHE, FILL, WRAP, PLANE, BACKING, MANAGER, HOLDER, CPU_RECIPE = (D(x) for x in (
        0x7B200, 0x7C000, 0x7D000, 0x7D100, 0x7D200, 0x7D300, 0x7D400, 0x7D500, 0x7D600, 0x7D700, 0x7D800, 0x7D900))
    writeptr = lambda p, x: putp(p, U64.pack(x))
    for off, value in [(8, base+PE(0x513FC8)), (-0xB0, HAL), (-0x128, PRIM), (-0x120, BATCH),
                      (-0x140, BATCH+0xF0), (-0xE0, CACHE), (-0xF8, FILL)]:
        writeptr(FRAME+off, value)
    for p, q in [(HAL, VT), (VT+0x118, base+PE(0x01A1E6E0)), (VT+0x380, base+PE(0x08CF8080)),
                 (HAL+0x9BA0, CTX), (BATCH+8, BATCH+0xF0), (BATCH+0x40, PRIM), (BATCH+0x20, CACHE), (PRIM+0x18, FILL),
                 (FILL+0x20, WRAP), (WRAP+0x60, PLANE), (WRAP+0x28, HOLDER), (HOLDER+0x10, MANAGER),
                 (PLANE, BACKING), (BACKING+0x28, D(0x9000)), (WRAP, base+PE(0x0A3E5C50)),
                 (HAL+0x2568, CPU_RECIPE), (HAL+0x2560, HAL), (HAL+0x9E80, MANAGER)]:
        writeptr(p, q)
    for p, val in [(HAL+0x5C, 0x28), (BATCH+0x48, 1), (PRIM+0x40, 1), (CACHE+0x5C, 6)]:
        putp(p, U32.pack(val))
    putp(WRAP+0x45, b'\\x01')
    writeptr(D(0x9000)+0x18, 0x123450)
'''

PUBLISH_FIXTURE = '''
        pending = False
        def publish(pos, uv, rgba, sampler):
            nonlocal pending
            pending = True
            textured = dq(CTX + 0x121D8) == PASS_TEX
            putp(FILL+0x10, U32.pack(5 if textured else 2))
            selector = 1 if textured else 0x800000
            call(PE(0x01A2043B), {'rbp': FRAME, 'rdi': HAL+0x1248, 'rsi': selector})
            if textured:
                writeptr(MANAGER, 0 if sampler is False else base+PE(0x0A3E59A8))
                putp(FILL+0x18, struct.pack('<H', 0x0102 if sampler is True else sampler))
                putp(WRAP+0x9A, struct.pack('<H', (SL_B << 2) | 1))
                call(PE(0x01A204F2), {'rbp': FRAME, 'rdi': WRAP, 'rsi': 1})
            else:
                putp(FRAME-0x70, f32(*rgba))
                call(PE(0x01A22184), {'rbp': FRAME, 'rdi': HAL+0x1248, 'rdx': 8, 'rcx': FRAME-0x70})
            putp(FRAME-0x70, f32(*pos))
            call(PE(0x01A206D7), {'rbp': FRAME, 'rdi': HAL+0x2568})
            if textured:
                putp(FRAME-0x70, f32(*uv))
                call(PE(0x01A20BC4), {'rbp': FRAME, 'rdi': HAL+0x2568})
'''

DRAW_FIXTURE = '''
        def draw_indexed(n=6):
            nonlocal pending
            entry = 0x01A21276 if pending else mod.OP_DRAW_INDEXED
            pending = False
            return call(PE(entry), {'rbp': FRAME, 'r14': CTX, 'rdi': CTX, 'rsi': n, 'rdx': 0, 'rcx': 0})
'''


def run(dll_path):
    source = (HERE / "tests/av/test_ps5_menu_providers.py").read_text(encoding='utf-8')
    source = replace(source, '    put(SCENE, scene)', INSTALL_FIXTURE + '    put(SCENE, scene)')
    source = replace(source, "'rbx': '48bb',", "'rbx': '48bb', 'rbp': '48bd', 'r14': '49be',")
    source = replace(source, '    HAL, HAL_ARRAY = D(0x6000), D(0x6100)', STOCK_OBJECTS)
    source = replace(source, '''        def publish(pos, uv, rgba, sampler):
            arr = (C.c_float * 20)(*pos, *uv, *rgba)
            assert dll.fixture_publish_sf(CTX, arr, 1 if sampler else 0) == 0
''', PUBLISH_FIXTURE)
    source = replace(source, "        draw_indexed = lambda n=6: call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': n, 'rdx': 0, 'rcx': 0})\n", DRAW_FIXTURE)
    source = replace(source, "        putp(CTX, b'\\0' * 0x4A000)",
        "        putp(CTX, b'\\0' * 0x4A000)\n        writeptr(CTX+0x12118, CPU_RECIPE+0x80)"
        "\n        putp(CPU_RECIPE+0x80, U32.pack(0x04000000))")
    source = replace(source, '        add(SAMPLED_TEX, 2, tex)', '''        add(SAMPLED_TEX, 2, tex)
        dll.fixture_set_sf_plane.argtypes = [C.c_size_t]*4
        assert dll.fixture_set_sf_plane(img, BACKING, SAMPLED_TEX, tex) == 0''')
    source = replace(source, "        print(f'Vulkan device: {name.value.decode()}', flush=True)",
                              "        assert b'RTX 5080' in name.value\n        print(f'Vulkan device: {name.value.decode()}', flush=True)")
    extra = '''
        limit = PE(0x0ABA4028)
        commit(limit, 4)
        put(limit, U32.pack(20))
        def sample_bank(control, u):
            target = D(0x8600)
            assert dll.fixture_begin() == 0
            set_ctx(target, pass_ptr=PASS_TEX, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=tex_slots)
            stream(8)
            traps.clear()
            publish(pos_left, [0,0,0,u,0,0,0,0.5], (0,0,0,0), control)
            assert draw_indexed() == 0x1111 and not traps
            assert dll.fixture_submit() == 0
            return texel(tidx[6], 0, 5, 12)

        for index, control in enumerate([0, 1, 2, 0x0100, 0x0101, 0x0102]):
            expected = (TA, TB, TB)[index % 3]
            got = sample_bank(control, 1.25)
            check(f'RTX: bank {index} address from control {control:#06x} produced {got}', near(got, expected))
        mirror = sample_bank(0x0102, 1.75)
        clamp = sample_bank(0x0101, 1.75)
        check(f'RTX: mirrored repeat {mirror} differs from clamp-last {clamp}', near(mirror, TA) and near(clamp, TB))
        nearest = sample_bank(0x0000, 0.5)
        linear = sample_bank(0x0100, 0.5)
        midpoint = [(a+b)*0.5 for a,b in zip(TA, TB)]
        check(f'RTX: point {nearest} vs linear {linear}', near(nearest, TB) and near(linear, midpoint))
        wrapped_control = sample_bank(0x01FD, 1.25)
        check(f'RTX: control arithmetic truncates to a byte before mod 6: {wrapped_control}', near(wrapped_control, TA))

        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[7], pass_ptr=PASS_TEX, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=tex_slots)
        stream(8)
        traps.clear()
        publish(pos_left, uv, (0,0,0,0), True)
        writeptr(SAMPLED_TEX+0x18, 0x444440)
        r = draw_indexed()
        writeptr(SAMPLED_TEX+0x18, 0x123450)
        check('stale sampled token -> focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0

        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[7], pass_ptr=PASS_TEX, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=tex_slots)
        stream(8)
        traps.clear()
        publish(pos_left, uv, (0,0,0,0), True)
        putp(WRAP+0x9A, struct.pack('<H', (SL_B+1) << 2))
        r = draw_indexed()
        check('slot reassigned after bind -> no publication, focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0

        for label, field, invalid in [('wrong enclosing HAL caller', FRAME+8, base+PE(0x513FCD)),
                                      ('absent original command continuation', CTX+0x12118, 0),
                                      ('legacy rollover required', CPU_RECIPE+0x80, 0x02000B00),
                                      ('legacy poll required', CPU_RECIPE+0x80, 0x00000B00)]:
            assert dll.fixture_begin() == 0
            set_ctx(TARGETS[7], pass_ptr=PASS_SOLID, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots)
            stream(8)
            traps.clear()
            stock = dq(field)
            writeptr(field, invalid)
            publish(pos_left, [0]*8, colour, False)
            r = draw_indexed()
            writeptr(field, stock)
            check(f'{label} -> no publication, focused UD2', r == 0xdead and len(traps) == 1)
            assert dll.fixture_submit() == 0
'''
    anchor = '        # ------------------------------------------------------------ im/default_pos_cpv'
    source = replace(source, anchor, extra + '\n' + anchor)
    # The reader trap's fixture landing returns to the guest original continuation;
    # that path also exercises receipt cleanup before returning to the Python shim.
    g = {'__name__': 'sf_fixture', '__file__': menu.__file__, 'sf': sf}
    exec(compile(source, menu.__file__, 'exec'), g)
    return g['run'](dll_path)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    parser.add_argument('--no-gpu', action='store_true')
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    if args.attach:
        attach()
    sys.exit(0 if args.no_gpu or run(build_dll()) else 1)
