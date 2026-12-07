"""Checked row 180 hair tail B global buffer/view pairs (retail ELF 08B895E0).

Pair 0: root 0E676640 (08B8969B -> 025D58D0), alias 0E676648 (08B896CD ->
0135DB40), stride 4, tag 0x27. Pair 1: root 0E676630 (08B896FE), alias
0E676638 (08B89723), stride 0x24, tag 0x2D. Both are kind 1, options 0x88,
null source, full {0, UINT_MAX, 0} alias over the returned root; counts follow
config selector u32(+0xC8) read at 08B89644.

Same guest representation as attach_ps5_row180_tiled_raw_buffers: an admitted
pair is owned by the arena host, the stock stores publish null, and every
direct RIP reader of the four cells traps while native ownership (or its
tombstone) exists. Native allocation failure stores the same null root as the
failed stock factory, so the alias edge replays stock 0135DB40 and reaches
its original null-root diagnostic (0135DB6C -> 0135E038). Readers on the cold
and empty-frame paths are lowered (see _GEOMETRY and _STATE below); the rest
trap. The three 0x68-byte
key banks (08B89370 and callees) and the TLS -1 history stamps after the
stores (08B89755..08B897AD) are not patched.

Run as a script for a byte-check preflight: it applies the installer to an
in-memory copy of a PE with placeholder IAT slots and writes a JSON report.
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


from installers.symbols import sym
import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_hair_global_buffer",
    "alias": b"skylinevice_publish_row180_hair_global_buffer_alias",
    "retire": b"skylinevice_retire_row180_hair_global_buffer",
    "status": b"skylinevice_row180_hair_global_buffer_status",
    # Added with the cold/empty-frame lowering (hairB1b); the first four keep
    # their names and ABI.
    "geometry": b"skylinevice_row180_hair_global_buffer_geometry_record",
    "state": b"skylinevice_record_row180_hair_global_buffer_state",
}
EXPORTS = tuple(_SYMBOLS.values())

# Return words of 08B895E0 that admit native ownership: the ordinary call at
# 0647E37E and the 0647E7C0 recreation callback, which tail-JMPs at 0647E987
# and so returns to its own caller 0852FD9B (call [rdi+0x18]).
_CALLER_RETURNS = (sym("Row180HairGlobalBuffersCallerReturnsSite1"), sym("Row180HairGlobalBuffersCallerReturnsSite2"))

# (index, root call, alias call, alias cell, stride, stack tag)
_PAIRS = (
    (0, sym("Row180HairGlobalBuffersPairsSite19"), "e830c2a4f9", sym("Row180HairGlobalBuffersPairsSite20"), "e86e447df8", sym("Row180HairGlobalBuffersPairsGlobal21"), 0x04, 0x27),
    (1, sym("Row180HairGlobalBuffersPairsSite22"), "e8cdc1a4f9", sym("Row180HairGlobalBuffersPairsSite23"), "e818447df8", sym("Row180HairGlobalBuffersPairsGlobal24"), 0x24, 0x2D),
)

# Stock 064DEBBC..064DEDA3 releases alias 648, alias 638, root 640, root 630,
# then zeroes the four cells at 064DED9C. Retire exactly that part at its load
# and replay the load (null on the native arm, so stock skips its release).
# (site, load, following bytes, index, part: 0 alias / 1 root)
_TEARDOWN = (
    (sym("Row180HairGlobalBuffersTeardownAnchor25"), "4c8b3588791908", "48c7052d78190800000000", 0, 0),
    (sym("Row180HairGlobalBuffersTeardownAnchor26"), "4c8b350e791908", "4d85f67447", 1, 0),
    (sym("Row180HairGlobalBuffersTeardownAnchor27"), "488b3dc3781908", "e8ee697bfa", 0, 1),  # 00C95770 tests null RDI
    (sym("Row180HairGlobalBuffersTeardownAnchor28"), "488b3da7781908", "e8e2697bfa", 1, 1),
)

# Every direct RIP load of the four cells outside the producer and teardown
# (whole-image rel32 scan of .elf0/.gtcode/.entry; no LEA-based aliases of the
# cells exist). Seven are lowered for the cold/empty-frame paths (_GEOMETRY:
# the CPU reads of 06288250, _STATE: 06405A0D, 02AB54A3) and four enumeration
# edges are made native-aware although empty-mask-gated (_STATE). The other
# 25 are dominated by nonempty-work gates (binds behind 0E676618 != 0, the
# hair body behind 030F299B/29A9, 064539C5 behind the 02AB5370/030F bind arms)
# and trap on native ownership.
_READS = (
    (sym("Row180HairGlobalBuffersReadsAnchor29"), "488b0d5917d50d", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor30"), "488b0dcaa9d40d", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor31"), "488b0d0fcad30d", 0),  # alias 0E676648
    (sym("Row180HairGlobalBuffersReadsAnchor32"), "488b0dc5c9d30d", 1),  # alias 0E676638
    (sym("Row180HairGlobalBuffersReadsAnchor33"), "488b0d83c9d30d", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor34"), "488b0dd7c7d30d", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor35"), "488b353c29cb0b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor36"), "488b35e828cb0b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor37"), "488b159611bc0b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor38"), "488b35233a580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor39"), "488b356f35580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor40"), "488b351833580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor41"), "488b35f032580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor42"), "488b35ab30580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor43"), "488b359f27580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor44"), "488b353723580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor45"), "488b35b020580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor46"), "488b355a1e580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor47"), "488b35be1b580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor48"), "488b354a16580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor49"), "488b35bb13580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor50"), "488b359313580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor51"), "488b35560f580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor52"), "488b354a0e580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor53"), "488b35fa0c580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor54"), "488b35e90b580b", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor55"), "488b35c10b580b", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor56"), "4c8b3defe23e08", 0),  # close callback: stride at 06288361
    (sym("Row180HairGlobalBuffersReadsAnchor57"), "488b054ce23e08", 1),
    (sym("Row180HairGlobalBuffersReadsAnchor58"), "488b054cda3e08", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor59"), "488b0590d63e08", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor60"), "4c8b3de5cf3e08", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor61"), "488b052c0c2708", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor62"), "488b35742c2208", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor63"), "488b3507292208", 0),
    (sym("Row180HairGlobalBuffersReadsAnchor64"), "488b35b3282208", 1),
)

# Readers lowered for the cold and empty-frame paths (hairB1b). Every other
# entry of _READS stays an owner-qualified trap: each of those is dominated by
# a nonempty-work gate (see target/handoff-hairB1b.md).
#
# CPU count/stride loads of the close callback 06288250. Register tracking
# over every def-use path found only `[reg+8]` (count) and `[reg+0xC]` (stride
# in the low 12 bits) uses, so the native arm loads the register with the
# address of an immutable 16-byte geometry record instead of the root.
_GEOMETRY = {
    sym("Row180HairGlobalBuffersReadsAnchor56"): "r15",
    sym("Row180HairGlobalBuffersReadsAnchor57"): "rax",
    sym("Row180HairGlobalBuffersReadsAnchor58"): "rax",
    sym("Row180HairGlobalBuffersReadsAnchor59"): "rax",
    sym("Row180HairGlobalBuffersReadsAnchor60"): "r15",
}

# State enumeration edges. site -> (resume ELF, or None to replay the original
# load). The native arm records the state request in the registry and skips
# the stock callback (which dereferences root+0x12 or root+0x28 and would fault
# on the null cell) by resuming where the stock `call r9` returns. At 02AB54A3
# the stock null path (`test rdx, rdx; jz`) is already correct, so the load is
# replayed and reads the null cell. Resume points were checked by register
# liveness: only RBX is live in, and it is callee-saved.
_STATE = {
    sym("Row180HairGlobalBuffersReadsAnchor63"): sym("Row180HairGlobalBuffersReadsAnchor64"),
    sym("Row180HairGlobalBuffersReadsAnchor64"): sym("Row180HairGlobalBuffersStateSite15"),
    sym("Row180HairGlobalBuffersReadsAnchor35"): sym("Row180HairGlobalBuffersReadsAnchor36"),
    sym("Row180HairGlobalBuffersReadsAnchor36"): sym("Row180HairGlobalBuffersStateSite17"),
    sym("Row180HairGlobalBuffersReadsAnchor61"): sym("Row180HairGlobalBuffersStateSite18"),
    sym("Row180HairGlobalBuffersReadsAnchor37"): None,
}

# Check-only windows: producer setup and stores, selector table, stock
# failure path, both entry edges, the release null test and the slot clear,
# and the untouched TLS/history logic (PE bytes: 08B8976A is a TLS shim JMP).
_ANCHORS = (
    (sym("Row180HairGlobalBuffersAnchorsAnchor65"), "8b83c8000000ffc883f802771a69f80000780089c0488d0d4ccd31018b1c8181c70000f000"
                 "eb0abbf0490200bf0000b4004883ec084531e4be04000000ba0100000031c941b888000000"
                 "4531c9ff35a9cfae0541546a27"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor66"), "4883c42048890595cfae054c8d75c449bd00000000ffffffff4889c7488b1585cfae05"
                 "4c89f64d892e45896608"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor67"), "4889056fcfae054883ec0889dfbe24000000ba0100000031c941b8880000004531c9"
                 "ff3536cfae0541546a2d"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor68"), "4883c42048890522cfae05488d75c44889c74d892e45896608488b1515cfae05"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor69"), "48890509cfae05"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor70"), "4883f8ff745248833d35058601007405e8966847f7"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor71"), "8b8010ffffffa8067409488b0544bcc305eb07488d052fbcc305b901ffffff0308"
                 "890d7ecfae05890d7ccfae05890d7acfae05c6057dcfae0502"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor72"), "90d003003057050040ef0700"),  # 250000, 350000, 520000
    (sym("PrimRawviewAnchorsAnchor7"), "4885ff0f84c6040000"),  # alias null root -> 0135E038
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff"),
    (sym("AssertRetailDisplayGridViewDescriptorFailure"), "cd414531e4e949fdffff"),  # raw view pool diagnostic
    (sym("Row180HairGlobalBuffersAnchorsAnchor76"), "488b304885f60f84e5feffff488b50084c89efe89c1c9906e9d4feff"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor77"), "4889dfe8e8f0dcfd31dbe93bffffffcd41e934ffffff"),  # stock null root
    (sym("Row180HairGlobalBuffersAnchorsAnchor78"), "e85db27002"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor79"), "e954ac7002"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor80"), "ff5718"),
    (sym("Row180ComputeGraphAnchorsAnchor27"), "4885ff0f845e010000"),
    (sym("Row180HairGlobalBuffersAnchorsAnchor82"), "c5fe7f058c781908"),
)


def install_row180_hair_global_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_bytes):
    """Append byte-checked detours using the SysV image/index ownership APIs."""
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 hair global buffer bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def invoke(t, index, name):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", index))
        t.call(name)

    def require_equal(t, comparisons):
        for compare in comparisons:
            t.emit(compare)
            t.rel("0f85", "stock_if_unowned")

    def require_caller(t):
        # RBP is 08B895E0's frame; [rbp+8] is its return word.
        for address in _CALLER_RETURNS:
            t.rel("4c8d15", _pe(address))  # lea r10, [image + return]
            t.emit("4c395508")  # cmp [rbp+8], r10
            t.rel("0f84", "caller")
        t.rel("e9", "stock_if_unowned")
        t.at("caller")

    def finish_constructor(t, site, index):
        # 1 native, 3 failed native allocation: both store the stock null.
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.emit("85c0")
        t.rel("0f84", "stock_if_unowned")
        t.emit("83f803")
        t.rel("0f87", "reject")
        t.restore()
        t.emit("b800000000")
        t.resume()
        t.at("stock_if_unowned")
        invoke(t, index, "status")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        # Original return word and stack arguments, not a call from the thunk.
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, t.original)
        t.emit(stock.code)
        fragment.extend(t.finish())

    def retire(t, index, part, *, required=False):
        t.emit(b"\xba" + struct.pack("<I", part))
        invoke(t, index, "retire")
        t.emit("83f801")
        t.rel("0f85" if required else "0f87", "reject")

    for site, original in _ANCHORS:
        check(site, original)

    for index, root, root_bytes, alias, alias_bytes, alias_cell, stride, tag in _PAIRS:
        t = begin(root, root_bytes)
        require_caller(t)
        # At the JMP detour the return word is not pushed: _SAVE's spill
        # pointer +0xd0 is the pre-CALL RSP holding (tag, 0, prior root).
        t.emit("4c8b9c2400020000")
        require_equal(t, (f"83fe{stride:02x}", "83fa01", "85c9", "4181f888000000", "4585c9",
                          f"4983bbd0000000{tag:02x}", "4983bbd800000000",
                          "4983bbe000000000"))
        t.rel("4c8d1d", _pe(alias_cell))
        require_equal(t, ("49833b00",))
        # Native recreation: cells stay null; retire alias then root of the
        # previous generation before the new one, as 025D58D0 replaces inline.
        invoke(t, index, "status")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "prepare")
        retire(t, index, 0, required=True)
        retire(t, index, 1, required=True)
        t.at("prepare")
        t.emit("4c8b9c2400020000418b5320")  # EDX = saved live EDI (count).
        # ECX = live RBX: the second count at index 0 (selector check).
        t.emit("89d9" if index == 0 else "31c9")
        invoke(t, index, "prepare")
        finish_constructor(t, root, index)

        t = begin(alias, alias_bytes)
        require_caller(t)
        t.emit("4c8d5dc4")  # r11 = rbp-0x3c, the {0, -1, 0} view recipe
        require_equal(t, ("4885ff", "4885d2", "4c39de", "833e00", "837e04ff", "837e0800"))
        invoke(t, index, "alias")
        finish_constructor(t, alias, index)

    for site, original, following, index, part in _TEARDOWN:
        check(site + len(bytes.fromhex(original)), following)
        t = begin(site, original)
        retire(t, index, part)
        t.restore()
        t.replay(3, len(t.original))
        fragment.extend(t.finish())

    def geometry_reader(t, index, register):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", index))
        t.call("geometry")
        t.emit("4885c0")  # 0 stock, 1 refuse, else the geometry record
        t.rel("0f84", "stock_reader")
        t.emit("4883f801")
        t.rel("0f84", "reject")
        if register == "rax":
            t.keep_result()
        else:
            t.emit({"r15": "4989c7"}[register])
        t.restore()
        t.resume()
        t.at("stock_reader")
        t.restore()
        t.replay(3, len(t.original))

    def state_reader(t, site, index, resume):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", index))
        t.emit(b"\xba" + struct.pack("<I", site))
        t.emit("4889d9" if site != sym("Row180HairGlobalBuffersReadsAnchor37") else "31c9")  # rcx = RBX descriptor
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.emit("85c0")
        t.rel("0f84", "stock_reader")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        if resume is None:
            t.replay(3, len(t.original))
        else:
            t.resume(resume)
        t.at("stock_reader")
        t.restore()
        t.replay(3, len(t.original))

    for site, original, index in _READS:
        t = begin(site, original)
        if site in _GEOMETRY:
            geometry_reader(t, index, _GEOMETRY[site])
        elif site in _STATE:
            state_reader(t, site, index, _STATE[site])
        else:
            invoke(t, index, "status")
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(3, len(t.original))
        fragment.extend(t.finish())

    sites = sorted((site, len(bytes.fromhex(original))) for site, original, *_ in patches)
    for (a, size), (b, _) in zip(sites, sites[1:]):
        if a + size > b:
            raise ValueError(f"Overlapping row 180 hair global buffer detours at PE {a:#x}")

    # Complete all byte/branch checks before changing either output.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)


def _preflight():
    import argparse
    import hashlib
    import json
    from pathlib import Path

    parser = argparse.ArgumentParser(description="Byte-check the hair global buffer installer.")
    parser.add_argument("input", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    data = bytearray(args.input.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]

    def file_offset(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(f"No file-backed section for {rva:#x}")

    def read_bytes(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    retargets = []

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected app instructions at {site:#x}")
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(
            len(expected), b"\x90")
        retargets.append({"pe_rva": f"{site:#x}", "elf": f"{site - 0x10000:#010x}",
                          "original": original, "thunk_rva": f"{target:#x}"})

    # Placeholder cave/IAT RVAs past the image: only the byte checks and the
    # encodings are exercised; the output PE is not written.
    scene_rva = 0x20000000
    names = list(EXPORTS)
    scene_code = bytearray()
    patched = install_row180_hair_global_buffers(
        scene_code, scene_rva, lambda name: 0x30000000 + 8 * names.index(name),
        app_retarget, read_bytes)
    report = {
        "input": str(args.input),
        "input_sha256": hashlib.sha256(args.input.read_bytes()).hexdigest(),
        "anchors": len(_ANCHORS),
        "detours": patched,
        "fragment_bytes": len(scene_code),
        "fragment_sha256": hashlib.sha256(scene_code).hexdigest(),
        "exports": [name.decode() for name in EXPORTS],
        "retargets": retargets,
    }
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(f"verified {len(_ANCHORS)} anchors and {patched} detours; fragment {len(scene_code)} bytes")


if __name__ == "__main__":
    _preflight()
