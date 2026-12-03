"""Offline entry bytes, x64 replay/return, and native Vulkan owner fixture."""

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
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

import installers.prim.attach_ps5_prim_textureview as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
TOOLS = _SV_START
SRC = _SV_ROOT / "crates/skylinevice-arena-host/src/prim/startup_prim_textureview.rs"
FORMATS = (_SV_ROOT / "crates/sv-vkcore/src/vk_formats.rs")
VIEWLISTS = (_SV_ROOT / "crates/skylinevice-arena-host/src/prim/startup_prim_viewlists.rs")
DEPS = ROOT / "target/arena-host/release/deps"
SCRATCH = Path.home() / "AppData/Local/hermes/cache/scratch"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
PREVIOUS = ROOT / "target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe"
SCENE, IAT, WORK = 0x0B100000, 0x0B101000, 0x0B102000
pe = edge._pe


def assemble(rva, *pieces):
    out = bytearray()
    for p in pieces:
        if isinstance(p, tuple):
            op, to = p
            out.extend(bytes.fromhex(op))
            out.extend(struct.pack("<i", to - rva - len(out) - 4))
        else:
            out.extend(bytes.fromhex(p) if isinstance(p, str) else p)
    return out


def preflight():
    import mmap
    elf = ROOT / "_decomp/ps5-retail/eboot.elf"
    windows = edge.CUTS + edge.ANCHORS
    spans = sorted((site, site + len(stock) // 2) for site, stock in windows)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:]))
    with elf.open("rb") as e, mmap.mmap(e.fileno(), 0, access=mmap.ACCESS_READ) as ei:
        for path in (BASELINE, PREVIOUS):
            with path.open("rb") as p, mmap.mmap(p.fileno(), 0, access=mmap.ACCESS_READ) as pi:
                re, rp = readers(ei, pi)
                for site, stock in windows:
                    expected = bytes.fromhex(stock)
                    assert re(pe(site), len(expected)) == rp(pe(site), len(expected)) == expected, (path, hex(site))
                sibling = re(pe(0x01BC9700), 0x7f)
                assert rp(pe(0x01BC9700), len(sibling)) == sibling
    scene, patches = bytearray(), []
    edge.install_prim_textureview(scene, SCENE, lambda name: IAT if name in edge.EXPORTS else None,
                                  lambda *p: patches.append(p),
                                  lambda rva, size: bytes.fromhex(dict(windows)[rva-0x10000])[:size])
    assert len(patches) == 1
    print(f"{len(windows)} disjoint stock windows match ELF, baseline and previous stage", flush=True)
    return scene, patches[0], sibling


def x64(scene, patch, sibling):
    k = C.WinDLL("kernel32", use_last_error=True)
    allocate = k.VirtualAlloc
    allocate.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    allocate.restype = C.c_void_p
    release = k.VirtualFree
    release.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    base = allocate(None, WORK + 0x4000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, blob):
        if isinstance(blob, str):
            blob = bytes.fromhex(blob)
        for pg in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if not allocate(base + pg, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, bytes(blob), len(blob))

    def q(rva, val):
        put(rva, struct.pack("<Q", val))

    site, stock, target, _ = patch
    caller, bridge, regs, canary = WORK, WORK+0x200, WORK+0x400, WORK+0x600
    try:
        put(SCENE, scene)
        put(site, assemble(site, ("e9", target)).ljust(len(stock)//2, b"\x90"))
        anchor = dict(edge.ANCHORS)
        put(pe(edge.NULL_RESULT), anchor[edge.NULL_RESULT])
        put(pe(0x1bc9cba), anchor[0x1bc9cba])
        q(pe(edge.GUARD_SLOT), base + canary)
        q(canary, 0x4abcde9876543210)
        q(IAT, base + bridge)
        # Stock continuation after the replayed 6-byte prologue. Witness
        # guest args and original stack return+first argument, then unwind it.
        put(site+len(stock)//2, assemble(site+len(stock)//2, ("4c8d15", regs+0x40),
            "49893a4989720849895210488b450849894218488b451049894220", "b8adba0000415f5dc3"))
        # The synthetic host is itself SysV assembly. Deliberately clobber
        # volatile GPRs used by the stock continuation, then return a status.
        put(bridge, assemble(bridge, ("4c8d15", regs),
            "49893a498972084989521049894a184d894220498b422831ff31f631d2c3"))
        # Win64 -> SysV; caller proves its continuation by modifying RAX.
        prefix = bytes.fromhex("56574883ec28" "48c7c71100000048c7c62200000048c7c233000000" "48c7042477000000")
        put(caller, assemble(caller, prefix, ("e8", site), "4805010000004883c4285f5ec3"))
        ret = base + caller + len(prefix) + 5
        run = C.WINFUNCTYPE(C.c_uint64)(base + caller)
        for status, expected in ((0, 0xBAAE), (1, 1), (0x12345000, 0x12345001)):
            q(regs+0x28, status)
            assert run() == expected
            assert (C.c_uint64 * 5).from_address(base+regs)[:] == [base, 0x11, 0x22, 0x33, ret]
        assert (C.c_uint64 * 5).from_address(base+regs+0x40)[:] == [0x11, 0x22, 0x33, ret, 0x77]
        # Execute the real CPU request adapter. Its CALL must enter the same
        # hook and pass its own return word, not the outer caller's return.
        put(pe(0x01BC9700), sibling)
        put(pe(0x09AB0C60), anchor[0x09AB0C60])
        parent = WORK + 0x700
        put(parent, struct.pack("<QQQ", 0, 0x1350, 0x1c << 24))
        prefix = bytes.fromhex("56574883ec2848bf") + struct.pack("<Q", base+parent) + bytes.fromhex("48c7c655000000")
        put(caller, assemble(caller, prefix, ("e8", pe(0x01BC9700)), "4805010000004883c4285f5ec3"))
        q(regs+0x28, 0x12345000)
        assert run() == 0x12345001
        image, backing, request, old, ret = (C.c_uint64 * 5).from_address(base+regs)
        assert (image, backing, old, ret) == (base, 0x1350, 0x55, base+pe(0x01BC9762)) and request
        assert scene.endswith(b"\x0f\x0b")
        print("x64: entry args, exact return word, stock stack/replay, original NULL epilogue, native pointer return and real sibling call", flush=True)
    finally:
        assert release(base, 0, 0x8000)


RUST = r'''
#![allow(dead_code)]
#[path = "__FORMATS__"]
mod vk_formats;
#[path = "__VIEWLISTS__"]
mod startup_prim_viewlists;
#[path = "__ROW252_VIEWS__"]
mod startup_row252_views;
use startup_prim_viewlists as lists;
#[path = "__OWNER__"]
mod owner;
use anyhow::{Context, Result};
use ash::{Entry, Instance, Device, vk};
use std::ffi::CStr;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use owner::*;
static GPU: OnceLock<(Instance, vk::PhysicalDevice, Device)> = OnceLock::new();
mod sched {
    pub(crate) mod row252_placement {
        use super::super::*;
        pub(crate) const STATUS_NATIVE: u32 = 1;
        pub(crate) const STATUS_ALLOCATION: u32 = 3;
        pub(crate) fn place_native_only_slots(_: usize) -> u32 { STATUS_NATIVE }
        pub(crate) fn retire_transient_placements(_: *const u8) -> Result<()> { Ok(()) }
        #[derive(Clone, Copy)]
        pub(crate) struct TransientKey;
        #[derive(Clone, Copy)]
        pub(crate) enum PlacedHandle {
            Image { image:vk::Image, format:vk::Format, usage:vk::ImageUsageFlags, layers:u32, mip_levels:u32 },
            Buffer { buffer:vk::Buffer, size:u64 },
        }
        pub(crate) enum NativeTransientDesc {
            Image { format:vk::Format, extent:vk::Extent2D, layers:u32, mip_levels:u32 },
        }
        pub(crate) fn enroll_native_transient(_: *const u8, _:usize, _:usize, _:u16, _: NativeTransientDesc, _:u32, _:u32) -> Result<()> { Ok(()) }
        pub(crate) struct PlacedTransient { pub slot:usize, pub generation:u64, pub handle:PlacedHandle }
        pub(crate) fn find_placed_transient(_: *const u8, _: TransientKey) -> Result<Option<PlacedTransient>> { Ok(None) }
    }
}
mod vk_device {
    use super::*;
    pub(crate) fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let (i, p, d) = GPU.get().context("missing device")?;
        f(i, *p, d)
    }
}
mod startup_frame_commands {
    use super::*;
    pub(crate) struct FrameGeneration;
    #[derive(Default)]
    pub(crate) struct FrameCommands(pub Vec<Arc<dyn Send + Sync>>);
    impl FrameCommands {
        pub(crate) fn retain(&mut self, _: FrameGeneration, lease: Arc<dyn Send + Sync>) -> Result<()> {
            self.0.push(lease);
            Ok(())
        }
    }
}
// Standalone fixture drives the generic route owner; texfamily has its own fixture.
mod startup_prim_texfamily {
    pub(crate) const DONE: u32 = 1;
    pub(crate) unsafe fn is_native_immediate(_: usize, _: usize) -> bool { false }
    pub(crate) unsafe fn texture_view_of_native(_: usize, _: usize, _: usize, _: usize)
        -> anyhow::Result<(u32, usize)> { anyhow::bail!("unclaimed fixture backing") }
}
struct Lease(Device, vk::Image, vk::DeviceMemory, Arc<AtomicUsize>);
impl Drop for Lease {
    fn drop(&mut self) {
        unsafe { self.0.destroy_image(self.1, None); self.0.free_memory(self.2, None) };
        self.3.fetch_add(1, Ordering::SeqCst);
    }
}
fn request(first: u32, count: u32, layer: u32) -> [u8;28] {
    let mut bytes = [0;28];
    for (i, word) in [2, first, count, layer, 4095u32].into_iter().enumerate() {
        bytes[4*i..4*i+4].copy_from_slice(&word.to_le_bytes());
    }
    bytes
}
fn main() -> Result<()> {
    let e = unsafe { Entry::load()? };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
    let i = unsafe { e.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
    let p = unsafe { i.enumerate_physical_devices()? }.into_iter().find(|p| {
        let props = unsafe { i.get_physical_device_properties(*p) };
        unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_string_lossy().contains("RTX 5080")
    }).context("RTX 5080 not found")?;
    let props = unsafe { i.get_physical_device_properties(p) };
    println!("{}", unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_string_lossy());
    let q = unsafe { i.get_physical_device_queue_family_properties(p) }.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("graphics queue")?;
    let qs = [vk::DeviceQueueCreateInfo::default().queue_family_index(q as u32).queue_priorities(&[1.0])];
    let d = unsafe { i.create_device(p, &vk::DeviceCreateInfo::default().queue_create_infos(&qs), None)? };
    assert!(GPU.set((i.clone(), p, d.clone())).is_ok());
    let format = vk::Format::R8G8B8A8_UNORM;
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
    let shape = Shape { engine_format: 0x1c, mips: 3, layers: 2, force_array: false };
    let info = vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(format)
        .extent(vk::Extent3D { width:32, height:32, depth:1 }).mip_levels(3).array_layers(2)
        .samples(vk::SampleCountFlags::TYPE_1).tiling(vk::ImageTiling::OPTIMAL).usage(usage);
    let image = unsafe { d.create_image(&info, None)? };
    let mem = unsafe { d.get_image_memory_requirements(image) };
    let types = unsafe { i.get_physical_device_memory_properties(p) };
    let memtype = (0..types.memory_type_count).find(|j| mem.memory_type_bits & (1<<j) != 0 && types.memory_types[*j as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)).context("device memory type")?;
    let memory = unsafe { d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(mem.size).memory_type_index(memtype), None)? };
    unsafe { d.bind_image_memory(image, memory, 0)? };
    let dropped = Arc::new(AtomicUsize::new(0));
    let backing = Backing { image, format, usage, shape, lease: Arc::new(Lease(d.clone(), image, memory, dropped.clone())) };
    let key = |n| ViewKey { image: 0x10000000, cell: n, generation: 1 };
    let placement = Arc::new(std::sync::Mutex::new(None::<(u64, Backing)>));
    let arm = |n, schedule, role, root| unsafe { register_route(EntryRoute {
        key:key(n), return_word:0x1000+n, guest_backing:0x51200, schedule, role, shape, backing:root
    }) };
    let queued = || {
        let placement = placement.clone();
        RouteBacking::Deferred(Arc::new(move || Ok(placement.lock().unwrap().as_ref().map(|(g,b)| PlacedBacking {
            placement_generation: *g, backing: b.clone(),
        }))))
    };
    let call = |n, req, old| unsafe { skylinevice_prim_textureview(key(n).image, 0x51200, req, old, 0x1000+n) };
    assert_eq!(call(100, std::ptr::null_mut(), 0), 0);
    arm(1, Schedule::Immediate, Role::Sampled, RouteBacking::Immediate(backing.clone()))?;
    arm(2, Schedule::Deferred(7), Role::Storage, queued())?;
    arm(3, Schedule::Deferred(7), Role::Sampled, queued())?;
    let mut req = request(0, 15, 0);
    let first = call(1, &mut req, 0);
    assert!(first > 2 && first % 16 == 0);
    let record = unsafe { &*(first as *const [u8;32]) };
    assert_eq!(&record[8..16], &0x51200usize.to_le_bytes());
    assert_eq!(record[16], 0x61);
    assert_eq!(record[17], 3);
    assert_eq!(&record[18..24], &[0xff;6]);
    assert_eq!(req[25], 6);
    assert_eq!(req[26], 0x1c);
    let prior = resolve(key(1))?.context("immediate view")?;
    assert_eq!(prior.image, image);
    assert_eq!(prior.range.level_count, 3);
    let mut wrong = request(0, 1, 0); wrong[24] = 2;
    assert_eq!(call(1, &mut wrong, first), 2);
    assert_eq!(call(100, &mut wrong, first), 2); // host record must not escape to stock reuse
    assert!(Arc::ptr_eq(&prior, &resolve(key(1))?.unwrap()));
    assert_eq!(call(1, &mut request(1, 1, 1), 0xDEAD), 2);
    assert_eq!(call(1, &mut request(1, 1, 1), first), first);
    let updated = resolve(key(1))?.context("replacement view")?;
    assert_ne!(prior.view, updated.view);
    assert_eq!((updated.range.base_mip_level, updated.range.base_array_layer), (1,1));
    let mut req = request(9, 15, 1);
    let second = call(2, &mut req, 0);
    assert!(second > 2);
    assert_eq!(req[25], 0); // inferred dimension is not written on the queued branch
    let lk = |n| lists::ViewKey { owner: lists::OwnerKey { image:key(n).image, cell:n as u64, generation:1 }, slot:0 };
    assert!(matches!(lists::resolve(lists::ViewLane::List10, lk(2)), Err(lists::ViewError::NotReady)));
    assert!(resolve(key(2))?.is_none());
    let mut revised = request(1, 1, 1);
    assert_eq!(call(2, &mut revised, second), second);
    *placement.lock().unwrap() = Some((42, backing.clone()));
    assert_eq!(lists::skylinevice_begin_viewlists(key(2).image), 0);
    assert_eq!(startup_row252_views::skylinevice_finish_viewlists(key(2).image), 0);
    let stored = resolve(key(2))?.context("drained storage alias")?;
    assert_eq!((stored.range.base_mip_level, stored.range.level_count, stored.range.layer_count), (1,1,1));
    assert_eq!(stored.image, image);
    // Same root was already placed; enqueue a fresh alias after FINISH.
    let third = call(3, &mut request(0, 1, 0), 0);
    assert!(third > 2);
    assert!(lists::resolve(lists::ViewLane::List10, lk(3)).is_ok());
    let late = resolve(key(3))?.context("late same-generation alias without a second drain")?;
    assert_eq!(late.image, image);
    assert_eq!(call(3, &mut request(1, 1, 1), third), third);
    let late_replaced = resolve(key(3))?.context("atomic late reuse")?;
    assert_ne!(late.view, late_replaced.view);
    assert_eq!(lists::skylinevice_begin_viewlists(key(2).image), 0);
    assert_eq!(startup_row252_views::skylinevice_finish_viewlists(key(2).image), 0);
    assert!(Arc::ptr_eq(&late_replaced, &resolve(key(3))?.unwrap()));
    assert_eq!(startup_row252_views::skylinevice_invalidate_viewlists(key(2).image), 0);
    *placement.lock().unwrap() = None;
    assert!(resolve(key(2))?.is_none());
    *placement.lock().unwrap() = Some((43, backing.clone()));
    assert_eq!(lists::skylinevice_begin_viewlists(key(2).image), 0);
    assert_eq!(startup_row252_views::skylinevice_finish_viewlists(key(2).image), 0);
    assert_ne!(resolve(key(2))?.unwrap().view, stored.view);
    let mut frame = startup_frame_commands::FrameCommands::default();
    stored.retain_for_recording(&mut frame, startup_frame_commands::FrameGeneration)?;
    let mut guest = first;
    assert!(matches!(acquire_publication(key(1).image, 2, guest), Err(_)));
    assert!(Arc::ptr_eq(&updated, &acquire_publication(key(1).image, 1, guest)?.unwrap().unwrap()));
    assert!(!retire_publication(key(1).image, 1, &mut 0xDEADusize)?);
    assert!(retire_publication(key(1).image, 2, &mut guest).is_err());
    assert_eq!(guest, first);
    assert!(retire_publication(key(1).image, 1, &mut guest)?);
    assert_eq!(guest, 0);
    assert!(resolve(key(1))?.is_none());
    for (n, mut publication) in [(2, second), (3, third)] {
        assert!(retire_publication(key(n).image, n, &mut publication)?);
        assert_eq!(publication, 0);
        assert!(resolve(key(n))?.is_none());
        assert!(lists::resolve(lists::ViewLane::List10, lk(n)).is_err());
    }
    *placement.lock().unwrap() = None;
    drop((backing, prior, updated, stored, late, late_replaced));
    assert_eq!(dropped.load(Ordering::SeqCst), 0);
    drop(frame);
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
    unsafe { d.destroy_device(None); i.destroy_instance(None); }
    println!("Vulkan owner: same-image 2D-array sampled/storage aliases, clamping, reuse, List10 drain + late alias, reset and frame-retained backing");
    Ok(())
}
'''


def late_thunk_structure():
    """Offline (no execution): the LATE arm exists, runs stock as a subroutine and resumes at 01BC9786."""
    windows = dict(edge.CUTS + edge.ANCHORS)
    scene, patches = bytearray(), []
    iats = {edge.EXPORTS[0]: 0x0B101000, edge.EXPORTS[1]: 0x0B101008, edge.EXPORTS[2]: 0x0B101010}
    edge.install_prim_textureview(scene, SCENE, lambda name: iats[name],
                                  lambda *p: patches.append(p),
                                  lambda rva, size: bytes.fromhex(windows[rva - 0x10000])[:size])
    assert len(patches) == 1
    code = bytes(scene)
    assert code.count(bytes.fromhex("4883f803")) == 1, "one LATE compare"
    at = code.index(bytes.fromhex("575652"))
    assert code[at + 3] == 0xe8 and code[at + 8:at + 11] == bytes.fromhex("5a5e5f")
    stock_body = code.index(bytes.fromhex(edge.ENTRY[1] + "e9"))
    rel = struct.unpack_from("<i", code, stock_body + 7)[0]
    assert SCENE + stock_body + 11 + rel == pe(edge.ENTRY_RESUME), "stock body resumes at 01BC9786"
    assert bytes.fromhex(windows[edge.ENTRY_RESUME]).startswith(bytes.fromhex("41564155")), "resume anchor is the stock frame setup"
    # the call into the owner's late export goes through its own IAT slot
    print("late arm thunk structure ok", flush=True)


def vulkan(scratch):
    rs, exe = scratch / "textureview.rs", scratch / "textureview.exe"
    rs.write_text(RUST.replace("__OWNER__", SRC.as_posix())
                  .replace("__FORMATS__", FORMATS.as_posix())
                  .replace("__VIEWLISTS__", VIEWLISTS.as_posix())
                  .replace("__ROW252_VIEWS__", (_SV_ROOT / "crates/skylinevice-arena-host/src/sched/startup_row252_views.rs").as_posix()), encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", str(rs), "-o", str(exe),
                    "-L", f"dependency={DEPS}", "--extern", f"ash={DEPS / 'libash-1a73d902eb6b27d5.rlib'}",
                    "--extern", f"anyhow={DEPS / 'libanyhow-f75d33db06c286de.rlib'}"], check=True)
    env = dict(os.environ, VK_LOADER_LAYERS_DISABLE="~implicit~")
    subprocess.run([str(exe)], env=env, check=True, timeout=60)


def integrated(scratch):
    source = (TOOLS / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    row_call = "    install_row252_placement(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)"
    for name in ("viewlists", "textureview"):
        installer = "install_prim_" + name
        if f"{installer}(scene_code," in source:
            continue
        symbol = "PRIM_" + name.upper()
        for anchor in ("from installers.sched.attach_ps5_row252_placement import", "+ TRANSIENT_TRANSITION + ROW252_PLACEMENT", row_call):
            assert source.count(anchor) == 1, anchor
        source = source.replace("from installers.sched.attach_ps5_row252_placement import",
            f"from attach_ps5_prim_{name} import EXPORTS as {symbol}, {installer}\nfrom attach_ps5_row252_placement import")
        source = source.replace("+ TRANSIENT_TRANSITION + ROW252_PLACEMENT",
            f"+ TRANSIENT_TRANSITION + ROW252_PLACEMENT + {symbol}")
        source = source.replace(row_call, row_call +
            f"\n    {installer}(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    scratch_attach = scratch / "installers/abi/attach_ps5_arena.py"
    scratch_attach.write_text(source, encoding="utf-8")
    env = dict(os.environ, PYTHONPATH=os.pathsep.join([str(TOOLS), os.environ.get("PYTHONPATH", "")]))
    staged = scratch / "retail.exe"
    subprocess.run([sys.executable, str(scratch_attach), str(BASELINE), str(staged)], env=env, check=True)
    llvm = shutil.which("llvm-readobj")
    dll = ROOT / "target/wk-prim-textureview/release/skylinevice_arena.dll"
    if "install_prim_textureview(scene_code," in (TOOLS / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8"):
        dll = ROOT / "target/arena-host/release/skylinevice_arena.dll"  # integrated build
    if llvm and dll.is_file():
        import re
        imp = subprocess.check_output([llvm, "--coff-imports", str(staged)], text=True)
        blocks = [b for b in imp.split("Import {") if "Name: skylinevice_arena.dll" in b]
        assert len(blocks) == 1
        symbols = set(re.findall(r"^\s*Symbol: (\S+)", blocks[0], re.M))
        exp = subprocess.check_output([llvm, "--coff-exports", str(dll)], text=True)
        exports = set(re.findall(r"^\s*Name: (\S+)", exp, re.M))
        assert edge.EXPORTS[0].decode() in symbols and symbols <= exports, sorted(symbols - exports)
        print(f"{len(symbols)} arena imports match the scratch release DLL", flush=True)
    print("full integrated attach succeeded without entry overlap", flush=True)


def cargo(scratch):
    src = _SV_ROOT / "crates/skylinevice-arena-host"
    crate = scratch / "arena-host"
    shutil.copytree(src, crate, ignore=shutil.ignore_patterns("target", "__pycache__"))
    manifest = crate / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    for dep in ("native-streaming", "render-capture"):
        text = text.replace(f"../../{dep}", (ROOT / "tools" / dep).as_posix())
    manifest.write_text(text, encoding="utf-8")
    lib = crate / "src/lib.rs"
    text = lib.read_text(encoding="utf-8")
    assert text.count("mod startup_txd_view;") == 1
    modules = "\n".join("#[allow(dead_code)]\nmod " + name + ";" for name in (
        "vk_formats", "startup_prim_viewlists", "startup_prim_textureview"
    ) if f"mod {name};" not in text)
    lib.write_text(text.replace("mod startup_txd_view;", "mod startup_txd_view;\n" + modules), encoding="utf-8")
    subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(manifest),
                    "--release", "--target-dir", str(ROOT / "target/wk-prim-textureview")], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--integrated", action="store_true")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    SCRATCH.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="prim-textureview-", dir=SCRATCH) as path:
        scratch = Path(path)
        if args.integrated:
            integrated(scratch)
        if args.cargo:
            cargo(scratch)
        if not (args.integrated or args.cargo):
            x64(*preflight())
            vulkan(scratch)


if __name__ == "__main__":
    main()
