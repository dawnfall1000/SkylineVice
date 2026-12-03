"""Row-180 bank reader machine code and keyed-buffer/alias joint Vulkan fixture."""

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
import json
import os
from pathlib import Path
import re
import struct
import subprocess

import capstone
from capstone import x86

import installers.sched.attach_ps5_row180_c07c08 as readers
import tests.sched.test_ps5_row180_ph_g3 as g3
import tests.prim.test_ps5_prim_rawview as rawview

ROOT = g3.ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-c07c08"


def audit_keyed(elf):
    """Re-derive bank keyed calls and their adjacent raw-view call witnesses."""
    owner = (SRC / 'prim/startup_prim_keyedtarget.rs').read_text()
    table = re.search(r'const BUFFER_RETURNS:.*?=\s*&\[(.*?)\];', owner, re.S)[1]
    admitted = {int(word.replace('_', ''), 16) for word in re.findall(r'0x[0-9a-fA-F_]+', table)}
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    result = {}
    for name, lo, hi in [('C06', 0x04248F00, 0x0424C4F6), ('C07', 0x062FEDB0, 0x06301D84),
                         ('C08', 0x063263F0, 0x06329662), ('C09', 0x041EA650, 0x041EB3E7)]:
        code = list(md.disasm(elf[lo + 0x4000:hi + 0x4000], lo))
        calls = []
        for n, instruction in enumerate(code):
            if instruction.mnemonic != 'call' or instruction.operands[0].type != x86.X86_OP_IMM:
                continue
            if instruction.operands[0].imm != 0x0386BC10:
                continue
            assert instruction.address + instruction.size in admitted, hex(instruction.address)
            view = next(i for i in code[n+1:n+45] if i.mnemonic == 'call' and
                        i.operands[0].type == x86.X86_OP_IMM and i.operands[0].imm == 0x0135DB40)
            calls.append((instruction.address, view.address))
        result[name] = calls
    assert {k: len(v) for k, v in result.items()} == {'C06': 46, 'C07': 14, 'C08': 12, 'C09': 0}, result
    print('keyed entry admission:', {k: len(v) for k, v in result.items()}, flush=True)
    return result


def machine():
    code, rva, patches, iats = g3.emit()
    k32 = C.WinDLL('kernel32', use_last_error=True)
    va = k32.VirtualAlloc
    va.argtypes, va.restype = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong], C.c_void_p
    free = k32.VirtualFree
    free.argtypes, free.restype = [C.c_void_p, C.c_size_t, C.c_ulong], C.c_int
    image = va(None, 0x0F200000, 0x2000, 4)
    assert image
    bridge, harness, root = 0x0F180000, 0x0F181000, 0x0F182000
    def put(off, payload):
        aligned = off & ~0xFFF
        assert va(image + aligned, off - aligned + len(payload), 0x1000, 0x40)
        C.memmove(image + off, payload, len(payload))
    def branch(at, target, opcode=b'\xe9'):
        return opcode + struct.pack('<i', target - at - 5)
    def pointer(off):
        return struct.pack('<Q', image + off)
    try:
        put(rva, bytes(code))
        put(iats[readers.EXPORT], pointer(bridge))
        cases = ((0x0630802E, 'esi'), (0x063317EB, 'r15d'))
        for elf, dst in cases:
            orig, cell, _, _ = readers.READERS[elf]
            site, stop = next((p, t) for p, _, t, _ in patches if p == g3.g3._pe(elf))
            put(site, branch(site, stop))
            # Original R8-backed loads in the r15d case use this synthetic local.
            local = 0x0F183000
            put(local + 0xc68, bytes(16))
            put(g3.g3._pe(cell), pointer(root))
            put(root + 8, struct.pack('<I', 1234))
            setup = bytes.fromhex('5356574157b80100000083f802') + b'\x49\xb8' + pointer(local)
            put(harness, setup + branch(harness + len(setup), site))
            # Carry from cmp eax,2 must survive the bridge and replay.
            check = '730a89f0415f5f5e5bc30f0b0f0b' if dst == 'esi' else '730a4489f8415f5f5e5bc30f0b'
            put(site + len(bytes.fromhex(orig)), bytes.fromhex(check))
            for result, expected in ((0, 1234), ((0x6A234567 << 32) | 2, 0x6A234567)):
                abi = [b'\x48\xb8' + pointer(0) + b'\x48\x39\xc7',
                       b'\x81\xfe' + struct.pack('<I', elf), b'\x81\xfa' + struct.pack('<I', cell), b'\x85\xc9']
                stub = b''.join(check + bytes((0x75, 11 + sum(len(x) + 2 for x in abi[n+1:])))
                                for n, check in enumerate(abi))
                put(bridge, stub + b'\x48\xb8' + struct.pack('<Q', result) + b'\xc3\x0f\x0b')
                value = C.WINFUNCTYPE(C.c_uint)(image + harness)()
                assert value == expected, (hex(elf), result, value)

        # Execute the original C08 variant gate, then prove that only its
        # selected, native-owned arm can reach the intentional UD2.
        site, dst, bypass = map(g3.g3._pe, (0x0632F87D, 0x0632F886, 0x0632FB8C))
        start = next(t for p, _, t, _ in patches if p == dst)
        following = min(t for _, _, t, _ in patches if t > start)
        reject = image + following - 2
        assert code[following-rva-2:following-rva] == b'\x0f\x0b'
        put(site, bytes.fromhex(readers.GATES[0x0632F87D]))
        put(dst, branch(dst, start))
        put(dst + 7, bytes.fromhex('b804000000415cc3'))
        put(bypass, bytes.fromhex('b805000000415cc3'))
        put(g3.g3._pe(0x0B3F4040), bytes(8))
        setup = bytes.fromhex('41544189cc')  # push r12; mov r12d,ecx
        put(harness, setup + branch(harness + len(setup), site))
        call = C.WINFUNCTYPE(C.c_uint, C.c_uint)(image + harness)
        put(bridge, bytes.fromhex('31c0c3'))
        assert call(1) == 4
        put(bridge, bytes.fromhex('b801000000c3'))
        assert call(0) == 5
        hit = []
        @C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
        def handle(info):
            record, context = info[0], info[1]
            exception_address = C.c_void_p.from_address(record + 0x10).value
            if C.c_ulong.from_address(record).value != 0xc000001d or exception_address != reject:
                return 0
            hit.append(exception_address)
            C.c_uint64.from_address(context + 0xf8).value = image + dst + 7  # CONTEXT.Rip
            return -1
        add = k32.AddVectoredExceptionHandler
        add.argtypes, add.restype = [C.c_ulong, C.c_void_p], C.c_void_p
        remove = k32.RemoveVectoredExceptionHandler
        remove.argtypes, remove.restype = [C.c_void_p], C.c_ulong
        token = add(1, handle)
        assert token
        try:
            assert call(1) == 4 and hit == [reject]
        finally:
            assert remove(token)
    finally:
        assert free(image, 0, 0x8000)
    print('x64: exact C07/C08 reader ABI, RIP stock replay, count destinations, carry and rejoin', flush=True)


KEYED = r'''
use crate::owner as startup_prim_rawview;

mod startup_output {
    pub mod startup_transient_transition {
        use ash::vk;
        use std::sync::Arc;
        #[derive(Clone, Copy)]
        pub(crate) struct TransientViews {
            pub sampled: Option<vk::ImageView>,
            pub storage: Option<vk::ImageView>,
            pub attachment: Option<vk::ImageView>,
        }
        pub(crate) fn publish_transient_texture(_: *const u8, _: usize, _: u16, _: u16,
            _: vk::Image, _: TransientViews, _: Arc<dyn Send + Sync>) -> anyhow::Result<()> {
            unreachable!("buffer fixture must not call texture publishing")
        }
        pub(crate) fn retire_transient_texture(_: *const u8, _: usize) -> anyhow::Result<()> { Ok(()) }
    }
}

thread_local! { static SYNTHETIC_GUEST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
unsafe extern "sysv64" fn stock_buffer(key: u32, count: u32, stride: u32, fmt: u32,
    usage: u32, selector: u32, _: u64) -> usize {
    assert_eq!((key, count, stride, fmt, usage, selector), (0x490046, 384, 4, 0x2a, 0x88, 0xff));
    SYNTHETIC_GUEST.get()
}

#[test]
fn keyed_buffer_and_rawview_share_one_allocation() -> anyhow::Result<()> { unsafe {
    use startup_prim_keyedtarget as keyed;
    use startup_prim_rawview as raw;
    use startup_row180_c07c08::keyed_buffer_root as resolve;
    let loader = ash::Entry::load()?;
    let i = loader.create_instance(&vk::InstanceCreateInfo::default(), None)?;
    let p = i.enumerate_physical_devices()?.into_iter().find(|&p|
        i.get_physical_device_properties(p).device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080"))
        .expect("RTX 5080 not present");
    println!("keyed/rawview device: {}", i.get_physical_device_properties(p).device_name_as_c_str()?.to_string_lossy());
    let q = i.get_physical_device_queue_family_properties(p).iter().position(|f| f.queue_count > 0).unwrap() as u32;
    let queue = [vk::DeviceQueueCreateInfo::default().queue_family_index(q).queue_priorities(&[1.0])];
    let d = i.create_device(p, &vk::DeviceCreateInfo::default().queue_create_infos(&queue), None)?;
    *vk_device::GPU.lock().unwrap() = Some((i.clone(), p, d.clone()));
    raw::register_root_resolver(resolve)?;
    let image = 0x7_0000_0000usize;
    let w64 = |p: usize, n: usize| (p as *mut usize).write_unaligned(n);
    let mut guest = [0u64; 10];
    let mut planner = [0u64; 8];
    let mut record = [0u64; 4];
    let mut recipe = [0u32, 384, 0];
    let root = guest.as_mut_ptr().addr();
    let node = planner.as_mut_ptr().addr();
    let view = record.as_mut_ptr().addr();
    let recipe = recipe.as_mut_ptr().addr();
    guest[1] = 384 | (4 << 32) | (0x88 << 48);
    guest[2] = ((0x2a << 7) | 1) | (3 << 16);
    guest[6] = (node + 0x18) as u64;
    planner[2] = root as u64;
    planner[3] = 2;
    planner[4] = 0x46 | (0x49 << 32);
    record[0] = (image + 0x10000 + 0x0a295f50) as u64;
    record[1] = root as u64;
    record[2] = 0x14;
    SYNTHETIC_GUEST.set(root);
    let mut spill = [0usize; 30];
    spill[3] = 0x88; // r8
    spill[2] = 0xff; // r9
    spill[4] = 0x490046; spill[5] = 384; spill[6] = 4; spill[7] = 0x2a;
    spill[26] = image + 0x10000 + 0x062FF810;
    let saved = std::hint::black_box(spill.as_mut_ptr().addr());
    assert_eq!(keyed::skylinevice_prim_keyedtarget_entry(image, keyed::BUFFER_ENTRY, saved,
               stock_buffer as *const () as usize, 0), 1);
    let backing = resolve(image, root).expect("missing keyed allocation");
    assert_eq!(backing.size, 1536);
    assert!(resolve(image + 8, root).is_none());
    w64(saved + 0x20, root); w64(saved + 0x28, recipe);
    assert_eq!(raw::skylinevice_prim_rawview_entry(image, saved), 4);
    w64(saved + 0x40, view);
    assert_eq!(raw::skylinevice_prim_rawview_late(image, saved), 1);
    let alias = raw::acquire(image, view)?.unwrap();
    assert_eq!((alias.buffer, alias.range), (backing.buffer, 1536));
    assert_eq!(alias.backing_generation, backing.generation);
    assert_eq!(record[3], 0);
    assert_eq!(raw::skylinevice_prim_rawview_retire(image, view), 1);
    assert!(keyed::skylinevice_prim_keyedtarget_retire(image, root));
    assert!(raw::acquire(image, view)?.is_none() && resolve(image, root).is_none());
    assert_ne!(alias.buffer, vk::Buffer::null());
    drop((alias, backing));
    *vk_device::GPU.lock().unwrap() = None;
    d.destroy_device(None);
    i.destroy_instance(None);
    Ok(())
} }
'''


def keyed_vulkan():
    torch = rawview.FIXTURE
    for token, path in (('ALLOC', 'ui/startup_font_atlas.rs'), ('FRAME', '../../sv-frame/src/startup_frame_commands.rs'),
                        ('OWNER', 'prim/startup_prim_rawview.rs'), ('FORMATS', '../../sv-vkcore/src/vk_formats.rs')):
        torch = torch.replace('@' + token + '@', json.dumps((SRC / path).as_posix()))
    for mod in ('startup_prim_keyedtarget', 'startup_row180_c07c08'):
        torch += f'\n#[path = {json.dumps((SRC / (mod + ".rs")).as_posix())}] mod {mod};\n'
    source, binary = OUT / 'keyed_fixture.rs', OUT / 'keyed_fixture.exe'
    source.write_text(torch + KEYED, encoding='utf-8')
    rustc = ['rustc', '--edition=2024', '--cfg', 'c07c08_fixture', '--test', str(source), '-o', str(binary), '-L', f'dependency={g3.DEPS}']
    for name, suffix in (('ash', '1a73d902eb6b27d5'), ('anyhow', 'f75d33db06c286de')):
        rustc += ['--extern', f'{name}={g3.DEPS / f"lib{name}-{suffix}.rlib"}']
    subprocess.run(rustc, check=True)
    subprocess.run([str(binary), 'keyed_buffer_and_rawview_share_one_allocation', '--nocapture'], check=True,
                   env={**os.environ, 'VK_LOADER_LAYERS_DISABLE': '~implicit~'}, timeout=90)


def c09_bind():
    """C09 sampled-binding reader (0633CB02): byte preflight on the ELF and both PEs, executed x64 thunk."""
    import mmap
    from tests.sched.test_ps5_row180_ph_g1 import elf_reader, pe_reader
    PE, SCENE = 0x10000, 0x20000000
    iat = lambda name: 0x30000000
    files = (ROOT / '_decomp/ps5-retail/eboot.elf', ROOT / 'target/ps5-boot-current/retail.exe',
             ROOT / 'target/ps5-boot-native-menu-graph-g345/retail.exe')
    built = []
    for path, factory in zip(files, (elf_reader, pe_reader, pe_reader), strict=True):
        with path.open('rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
            read = factory(blob)
            staged, scene = [], bytearray()
            assert readers.install_row180_c09_bind(scene, SCENE, iat, lambda *p: staged.append(p), read) == 1
            assert readers.install_row180_c09_bind(bytearray(), SCENE, iat, lambda *p: None, read, enable=False) == 0
            built.append((staged, bytes(scene)))
            for va in [readers.C09_BIND[0], 0x0633CAC3 + 8, readers.C09_BIND_REJOIN + 9, 0x0633CBA6]:
                def corrupt(rva, n, va=va, read=read):
                    original = read(rva, n)
                    if rva <= va + PE < rva + n:
                        i = va + PE - rva
                        return original[:i] + bytes((original[i] ^ 0xFF,)) + original[i + 1:]
                    return original
                try:
                    readers.install_row180_c09_bind(bytearray(), SCENE, iat, lambda *p: None, corrupt)
                except ValueError as error:
                    assert 'Unexpected' in str(error)
                else:
                    raise AssertionError(f'corrupt byte at {va:08X} accepted')
            print(f'{path.name} ({path.parent.name}): C09 bind window + anchors verified', flush=True)
    assert built[0] == built[1] == built[2]
    staged, code = built[0]
    assert len(staged) == 1 and staged[0][0] == readers.C09_BIND[0] + PE

    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes, k.VirtualAlloc.restype = [C.c_void_p, C.c_size_t, C.c_uint32, C.c_uint32], C.c_void_p
    k.VirtualFree.argtypes, k.VirtualFree.restype = [C.c_void_p, C.c_size_t, C.c_uint32], C.c_int
    image = k.VirtualAlloc(None, 0x30001000, 0x2000, 4)
    assert image
    entry, bridge = 0x10000, 0x10200
    addr = lambda rva: struct.pack('<Q', image + rva)

    def put(rva, data):
        page = rva & ~4095
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        C.memmove(image + rva, bytes(data), len(data))
    site, original, cell = readers.C09_BIND
    try:
        put(SCENE, code)
        put(iat(None), addr(bridge))
        put(site + PE, b'\xe9' + struct.pack('<i', staged[0][2] - (site + PE) - 5) + b'\x90\x90')
        put(site + 7 + PE, bytes.fromhex('488b4028c3'))          # stock `mov rax,[rax+28h]` then ret
        put(readers.C09_BIND_REJOIN + PE, bytes.fromhex('c3'))   # native rejoin: rax must be null
        invoke = C.WINFUNCTYPE(C.c_uint64)(image + entry)
        obj = 0x40000

        def stub(status):
            abi = b'\x48\xb8' + addr(0) + b'\x48\x39\xc7'
            body = abi + b'\x74\x06\xb8\xff\x00\x00\x00\xc3'
            for compare in ('81fe' + struct.pack('<I', site).hex(), '81fa' + struct.pack('<I', cell).hex()):
                body += bytes.fromhex(compare + '7406b8ff000000c3')
            put(bridge, body + b'\xb8' + struct.pack('<I', status) + b'\xc3')

        def run():
            put(entry, b'\xe9' + struct.pack('<i', site + PE - entry - 5))
            return invoke() & 0xFFFFFFFFFFFFFFFF
        put(obj + 0x28, struct.pack('<Q', 0x777))
        put(cell + PE, addr(obj))
        stub(0)
        assert run() == 0x777, 'stock replay must load [cell] then [rax+28h]'
        put(cell + PE, b'\x00' * 8)
        stub(1)
        assert run() == 0, 'native owner: null descriptor and rejoin at 0633CB6E'
        stub(2)
        try:
            run()
        except OSError as error:
            assert error.winerror & 0xFFFFFFFF == 0xC000001D
        else:
            raise AssertionError('status 2 must stop')
        print('actual x64: C09 bind thunk replays stock, takes the native null-descriptor arm, stops on refusal', flush=True)
    finally:
        assert k.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stage', action='store_true')
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    g3.OUT = OUT
    OUT.mkdir(exist_ok=True, parents=True)
    keyed = audit_keyed(g3.ELF.read_bytes())
    (OUT / 'keyed-entry-audit.json').write_text(json.dumps(keyed, indent=2), encoding='utf-8')
    g3.preflight(args.stage)
    machine()
    c09_bind()
    if args.vulkan:
        g3.vulkan_test()
        keyed_vulkan()
