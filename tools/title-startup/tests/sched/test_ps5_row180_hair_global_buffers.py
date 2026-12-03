"""Run the hair tail B global buffer owner tests and the installer preflight.

Pass the pinned full-feature ash and anyhow rlibs from the same arena build.
Only a temporary fixture crate is generated: it compiles the real owner
module against the real `startup_font_atlas` allocator and a stub
`renderer_memory` accessor with the integration signature from the handoff.
With --pe, also byte-check the installer against a PE (no output PE written),
and confirm a corrupted anchor or detour site is refused.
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
import json
from pathlib import Path
import subprocess
import sys
import tempfile

STUB = '''
pub(crate) mod renderer_memory {
    use ash::{Device, Instance, vk};
    pub(crate) fn with_startup_row180_hair_global_buffers<T>(
        _work: impl FnOnce(
            &Instance,
            vk::PhysicalDevice,
            &Device,
            &mut crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
        ) -> anyhow::Result<T>,
    ) -> anyhow::Result<Option<T>> {
        Ok(None)
    }
}
'''


def run_rust(args, arena):
    path = lambda name: json.dumps((arena / name).as_posix())
    root = f'''#![allow(dead_code)]
#[path = {path('ui/startup_font_atlas.rs')}]
mod startup_font_atlas;
{STUB}
#[path = {path('sched/startup_row180_hair_global_buffers.rs')}]
mod startup_row180_hair_global_buffers;
'''
    with tempfile.TemporaryDirectory(prefix="row180-hair-global-") as temp:
        source = Path(temp) / "fixture.rs"
        binary = Path(temp) / "fixture.exe"
        source.write_text(root, encoding="utf-8")
        command = ["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)]
        for crate, rlib in {"ash": args.ash.resolve(), "anyhow": args.anyhow.resolve()}.items():
            command += ["-L", f"dependency={rlib.parent}", "--extern", f"{crate}={rlib}"]
        subprocess.run(command, check=True)
        runner = [str(binary), "--nocapture", "startup_row180_hair_global_buffers::"]
        if args.vulkan:
            runner.append("--include-ignored")
        subprocess.run(runner, check=True, timeout=60)


def run_preflight(pe_path):
    sys.path.insert(0, str(_SV_START))
    import struct
    import installers.sched.attach_ps5_row180_hair_global_buffers as module

    data = pe_path.read_bytes()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]

    def reader(image):
        def read_bytes(rva, size):
            for _, va, raw_size, raw in sections:
                if va <= rva and rva + size <= va + raw_size:
                    return bytes(image[raw + rva - va:raw + rva - va + size])
            raise ValueError(f"No file-backed section for {rva:#x}")
        return read_bytes

    def install(image):
        names = list(module.EXPORTS)
        patches, code = [], bytearray()
        detours = module.install_row180_hair_global_buffers(
            code, 0x20000000, lambda name: 0x30000000 + 8 * names.index(name),
            lambda *patch: patches.append(patch), reader(image))
        return detours, patches, code

    detours, patches, code = install(data)
    assert detours == len(patches) == 4 + 4 + len(module._READS), detours
    check_lowering(module, patches, code, 0x20000000)
    # Every detour is a 5-byte JMP into the fragment with NOP padding only.
    assert all(opcode == b"\xe9" and len(bytes.fromhex(original)) >= 5
               for _, original, _, opcode in patches)
    # Patches are only applied after all checks: a corrupt window refuses all.
    for elf in (0x08B89755, 0x08B896CD, 0x06453D32, 0x064DED76):
        rva = elf + 0x10000
        corrupt = bytearray(data)
        for _, va, raw_size, raw in sections:
            if va <= rva < va + raw_size:
                corrupt[raw + rva - va] ^= 0xFF
        try:
            install(corrupt)
        except ValueError:
            continue
        raise AssertionError(f"corrupted ELF {elf:#x} was accepted")
    print(f"preflight: {detours} detours, fragment {len(code)} bytes, corruption refused")


def check_lowering(module, patches, code, base):
    """Structural checks of every reader thunk: which export it calls and where
    it resumes. Uses capstone when available for a full decode."""
    import struct
    names = list(module.EXPORTS)
    iat = {0x30000000 + 8 * i: name.decode() for i, name in enumerate(names)}
    starts = [address for _, _, address, _ in patches] + [base + len(code)]
    assert starts == sorted(starts)
    try:
        import capstone
    except ImportError:
        capstone = None
    reads = {elf + 0x10000: index for elf, _, index in module._READS}
    seen = {"trap": 0, "geometry": 0, "state": 0}
    for number, (site, original, address, _) in enumerate(patches):
        if site not in reads:
            continue
        blob = bytes(code[address - base:starts[number + 1] - base])
        calls = []
        jumps = []
        for at in range(len(blob) - 5):
            if blob[at:at + 2] == b"\xff\x15":
                target = base + (address - base) + at + 6 + struct.unpack_from("<i", blob, at + 2)[0]
                if target in iat:
                    calls.append(iat[target])
        if capstone:
            md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
            offset = 0
            decoded = list(md.disasm(blob, address))
            assert decoded and decoded[-1].mnemonic == "ud2", hex(site)
            assert sum(i.size for i in decoded) == len(blob), f"undecodable thunk {site:#x}"
            for i in decoded:
                if i.mnemonic == "jmp" and i.op_str.startswith("0x"):
                    jumps.append(int(i.op_str, 16))
        elf = site - 0x10000
        if elf in module._GEOMETRY:
            kind = "geometry"
            assert calls == ["skylinevice_row180_hair_global_buffer_geometry_record"], calls
            if capstone:
                assert site + len(bytes.fromhex(original)) in jumps  # resume after the load
        elif elf in module._STATE:
            kind = "state"
            assert calls == ["skylinevice_record_row180_hair_global_buffer_state"], calls
            resume = module._STATE[elf]
            if capstone:
                assert (resume + 0x10000 if resume else site + len(bytes.fromhex(original))) in jumps
        else:
            kind = "trap"
            assert calls == ["skylinevice_row180_hair_global_buffer_status"], calls
        seen[kind] += 1
    assert seen == {"trap": len(module._READS) - len(module._GEOMETRY) - len(module._STATE),
                    "geometry": len(module._GEOMETRY), "state": len(module._STATE)}, seen
    print(f"lowering: {seen}, capstone={'yes' if capstone else 'no'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ash", type=Path, required=True)
    parser.add_argument("--anyhow", type=Path, required=True)
    parser.add_argument("--vulkan", action="store_true", help="also run the real-device test")
    parser.add_argument("--pe", type=Path, help="stock retail.exe for the installer preflight")
    args = parser.parse_args()
    run_rust(args, _SV_ROOT / "crates/skylinevice-arena-host" / "src")
    if args.pe:
        run_preflight(args.pe)


if __name__ == "__main__":
    main()
