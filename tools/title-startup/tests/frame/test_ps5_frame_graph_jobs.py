"""Offline byte checks for the S5 render-job consumer cut (r362). No GPU, no boot.

    py -3.12 test_ps5_frame_graph_jobs.py <eboot.elf> [<stock retail.exe>]

The optional baseline (default ``SKYLINEVICE_BASELINE_PE``) runs the whole arena
installer chain and checks both windows became the thunk jumps.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct
import sys
from pathlib import Path

import installers.frame.attach_ps5_frame_graph_jobs as m
from installers.symbols import sym

SCENE, IAT = 0x10010000, 0x10020000
PE = 0x10000


def elf_reader(data):
    segs = []
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    ent, num = struct.unpack_from("<HH", data, 0x36)
    for i in range(num):
        t, fl, off, va, pa, fs, ms, al = struct.unpack_from("<IIQQQQQQ", data, phoff + i * ent)
        if t == 1:
            segs.append((va, off, fs))

    def read(va, n):
        for v, o, fs in segs:
            if v <= va and va + n <= v + fs:
                return data[o + va - v:o + va - v + n]
        raise KeyError(hex(va))
    return read


def rel_targets(code, base, limit=None):
    """Every e8/e9/0f8x rel32 target in the thunk (byte scan, like the siblings)."""
    out = set()
    end = len(code) if limit is None else min(limit, len(code))
    for i in range(end):
        if code[i] in (0xE8, 0xE9) and i + 5 <= len(code):
            out.add(base + i + 5 + struct.unpack_from("<i", code, i + 1)[0])
        if code[i] == 0x0F and i + 6 <= len(code) and 0x80 <= code[i + 1] <= 0x8F:
            out.add(base + i + 6 + struct.unpack_from("<i", code, i + 2)[0])
    return out


def pe_reader(pe):
    nt, = struct.unpack_from("<I", pe, 0x3C)
    count, = struct.unpack_from("<H", pe, nt + 6)
    opt, = struct.unpack_from("<H", pe, nt + 20)
    sections = [struct.unpack_from("<III", pe, nt + 24 + opt + 40 * i + 12) for i in range(count)]

    def read(rva, n):
        for start, raw, off in sections:
            if start <= rva and rva + n <= start + raw:
                return bytes(pe[off + rva - start:off + rva - start + n])
        raise ValueError(f"unbacked RVA {rva:08X}")
    return read


def attached(baseline):
    """Whole installer chain on the stock PE: both windows are retargeted, the
    rest of each window is NOP padding, and the export names are imported."""
    from installers.abi.attach_ps5_arena import attach
    stock = baseline.read_bytes()
    stock_read = pe_reader(stock)
    for elf, raw in m.WINDOWS:
        assert stock_read(elf + PE, len(raw) // 2) == bytes.fromhex(raw), f"stock PE {elf:08X}"
    staged = bytes(attach(bytearray(stock)))
    read = pe_reader(staged)
    for elf, raw in m.WINDOWS + tuple(w[:2] for w in m.SKIPS):
        got = read(elf + PE, len(raw) // 2)
        assert got[0] == 0xE9 and got[5:] == b"\x90" * (len(raw) // 2 - 5), f"attached {elf:08X}: {got.hex()}"
    assert m.tail_hook(stock_read)[0] == 0x0A3E9D68 + PE
    # Prologue: the stage audit wants stock ELF bytes at every retarget; 08BD1FE9 is stock in the
    # stock PE (08BD1FD1 holds the converter TLS shim jmp) and retargeted in the staged PE.
    site = m.PROLOGUE[0] + PE
    assert stock_read(site, 7) == bytes.fromhex(m.PROLOGUE[1])
    assert stock_read(m.PROLOGUE[0] - 0x18 + PE, 1) == b"\xe9", "08BD1FD1 converter shim jmp (untouched)"
    got = read(site, 7)
    assert got[0] == 0xE9 and got[5:] == b"\x90" * 2, got.hex()
    assert read(m.PROLOGUE[0] - 0x18 + PE, 9) == stock_read(m.PROLOGUE[0] - 0x18 + PE, 9)
    assert m.prologue_hook(stock_read)[0] == 0x0A3E9D68 + PE
    for name in m.EXPORTS:
        assert name + b"\0" in staged, name
    print("attached PE: all five consumer windows retargeted; exports imported")


def main(path, baseline=None):
    rd = elf_reader(Path(path).read_bytes())

    # 1. Windows match the stock ELF, are disjoint, and the static receipts hold.
    m.check_static()
    read = lambda rva, n: rd(rva - PE, n)
    m.check_mainview_queue_entry(read)
    # A missing or misbound queue entry must be rejected, not silently dispatched as stock.
    for symbol in ("StoreMainViewRenderJobQueueEntry", "MainViewRenderJobQueueEntry"):
        wrong = sym(symbol) + PE
        try:
            m.check_mainview_queue_entry(lambda rva, n: b"\x00" * n if rva == wrong else read(rva, n))
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted invalid {symbol}")
    spans = sorted((e, e + len(w) // 2) for e, w in m.WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlap"
    for e, w in m.WINDOWS:
        assert rd(e, len(w) // 2) == bytes.fromhex(w), hex(e)

    # 2. The dispatch window is the only rec.fn call of the inline path: r12 is
    #    the record popped at 08BD1B77 (mov r12,[rcx+rax*8+50h]) and the type
    #    test reads [r12+1Ch] with the table at [queue+530h].
    pop = sym("RenderJobConsumerPop")
    assert rd(pop, 6) == bytes.fromhex("ff8958040000")          # dec [rcx+458h]  (count)
    assert rd(pop + 6, 6) == bytes.fromhex("8b8154040000")      # mov eax,[rcx+454h] (read)
    assert rd(0x08BD1B77, 5) == bytes.fromhex("4c8b64c150")      # mov r12,[rcx+rax*8+50h] (ring)
    assert rd(0x08BD1BC7, 5) == bytes.fromhex("418b44241c")      # mov eax,[r12+1Ch] (type)
    assert rd(0x08BD1BCC, 7) == bytes.fromhex("488b8930050000")  # mov rcx,[rcx+530h] (type table)
    assert m.FANOUT[0] == 0x08BD1BD3 and m.DISPATCH[0] == 0x08BD23B0
    # 2b. Per-job context prologue (r403): cut at 08BD1FE9 after the converter TLS shim; context
    #     load, null test and the first context store the native path must skip.
    assert m.PROLOGUE[0] == 0x08BD1FE9 and sym("RenderJobWorkerContextPrologue") == 0x08BD1FD1
    assert rd(0x08BD1FD1, 9) == bytes.fromhex("64488b042500000000")      # mov rax,fs:[0] (shim in PE)
    assert rd(0x08BD1FDA, 8) == bytes.fromhex(m.PROLOGUE_HOOK_CMP[1])    # cmp [0A3E9D68],0
    assert m.PROLOGUE_HOOK_CMP[0] == 0x08BD1FDA and 0x08BD1FE2 + 0x01817D86 == 0x0A3E9D68
    assert rd(0x08BD1FE2, 7) == bytes.fromhex("488d1df7fb7f05")         # lea rbx,[0E3D1BE0] (flags kept)
    assert 0x08BD1FE9 + struct.unpack("<i", bytes.fromhex("f7fb7f05"))[0] == m.SLOT_TABLE
    assert rd(m.PROLOGUE[0], 7) == bytes.fromhex(m.PROLOGUE[1])         # mov r14,[rax-28h]
    assert rd(0x08BD1FF0, 7) == bytes.fromhex("7409e809e042f7")         # je 1FFB; call <weak>
    assert m.PROLOGUE_HOOK_CALL[0] == 0x08BD1FF0
    assert rd(0x08BD200B, 3) == bytes.fromhex("4d85f6")                 # test r14,r14
    assert rd(0x08BD2177, 7) == bytes.fromhex("4588be67900400")         # mov [r14+49067h],r15b (r396b fault)
    assert rd(0x08BD2370, 9) == bytes.fromhex("64488b042500000000")     # TLS -0x410/-0x40C/-0x408
    assert rd(0x08BD2379, 10) == bytes.fromhex("c780f0fbffff00000000")
    assert rd(0x08BD23A5, 11) == bytes.fromhex("48c780e0ffffff00000000")  # TLS -0x20 = 0
    cell, weak = m.prologue_hook(lambda rva, n: rd(rva - PE, n))
    assert cell == 0x0A3E9D68 + PE and weak == 0x08BD1FF7 + 0xF742E009 - (1 << 32) + PE

    # 2c. Context-only spans skipped when armed (r403 follow-up); pin every call they contain.
    def call_at(va):
        b = rd(va, 5)
        assert b[0] == 0xE8, hex(va)
        return va + 5 + struct.unpack_from("<i", b, 1)[0]
    # (A) completion tail 08BD23BF..08BD24E2
    assert rd(0x08BD23BF, 10) == bytes.fromhex("48833da1798101007405")   # cmp [0A3E9D68],0; je
    assert 0x08BD23C7 + 0x018179A1 == 0x0A3E9D68
    assert rd(0x08BD23D7, 3) == bytes.fromhex("48833d") and rd(0x08BD23F0, 3) == bytes.fromhex("48833d")
    assert call_at(0x08BD23EB) == 0x06548E70 and call_at(0x08BD23FD) == 0x06548E70  # renderer callbacks
    assert rd(0x08BD2402, 4) == bytes.fromhex("418a5e0c")                # mov bl,[r14+0Ch]
    assert call_at(0x08BD2412) == 0x085230F0                             # ClearRetailRendererContextCacheLines
    assert call_at(0x08BD241F) == 0x002546E0                             # FinalizeRendererContextPendingWork
    assert call_at(0x08BD24D2) == 0x000B44E0                             # SubmitRendererCommandSpan
    assert rd(0x08BD24D7, 3) == bytes.fromhex("4d89ef")                  # mov r15,r13 (replayed)
    assert rd(0x08BD2554, 3) == bytes.fromhex("4d89fd")                  # mov r13,r15 (consumer of r15)
    assert m.TAIL_R15[0] == 0x08BD24D7 and m.TAIL_RESUME[0] == 0x08BD24E9
    # (B) / (C) context restart through [rbp-58h]
    for site, join, calls in ((0x08BD1F48, 0x08BD1F89, (0x08BD1F74, 0x08BD1F80)),
                              (0x08BD270F, 0x08BD274C, (0x08BD273B, 0x08BD2747))):
        assert rd(site + 6, 4) == bytes.fromhex("488b45a8")              # mov rax,[rbp-58h]
        assert call_at(calls[0]) == 0x0219AC80 and call_at(calls[1]) == 0x0256D650
        assert calls[1] + 5 == join or rd(calls[1] + 5, 4) == bytes.fromhex("c5c576ff")  # ymm7 reset only
    assert [w[0] for w in m.SKIPS] == [0x08BD1F48, 0x08BD270F]
    # Completion tail after the call: span-active byte, worker flags, freelist return.
    assert rd(0x08BD2402, 4) == bytes.fromhex("418a5e0c")         # mov bl,[r14+0Ch]
    assert rd(0x08BD24DA, 8) == bytes.fromhex("41c6866590040001")  # mov byte [r14+49065h],1
    # Buffer-index flip after the drain (worker+5Ch = 1 - worker+5Ch), unchanged.
    assert rd(0x08BD1756, 10) == bytes.fromhex("412b44245c4189442" "45c")

    # 3. Producer layout the Rust model mirrors (EnqueueRenderJob 08BBCEA0).
    enq = sym("EnqueueRenderJobHelper")
    assert rd(enq, 8) == bytes.fromhex("4883bf8004000000")        # cmp qword [rdi+480h],0 (free)
    assert rd(enq + 10, 2) == bytes.fromhex("cd41")
    assert rd(enq + 12, 8) == bytes.fromhex("4883bf880400002f")    # cmp qword [rdi+488h],2Fh (pool)
    assert rd(enq + 0x16, 7) == bytes.fromhex("488b8790040000")    # mov rax,[rdi+490h] (freelist)
    assert rd(enq + 0x40, 3) == bytes.fromhex("8b4f10")            # mov ecx,[rdi+10h] (serial)
    assert rd(enq + 0x49, 3) == bytes.fromhex("894820")            # mov [rax+20h],ecx
    assert rd(enq + 0x77, 5) == bytes.fromhex("488944d750")       # mov [rdi+rdx*8+50h],rax
    assert sym("RenderJobQueue") == 0x0E6B70A0

    # 4. Install against a reader that serves the ELF at PE RVAs.
    scene, patches, iats = bytearray(), {}, {}

    def read_pe(rva, n):
        return rd(rva - PE, n)

    def patch(site, original, base, opcode):
        assert opcode == b"\xe9" and site not in patches
        assert read_pe(site, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[site] = base

    n = m.install_frame_graph_jobs(
        scene, SCENE, lambda name: iats.setdefault(name, IAT + 8 * len(iats)), patch, read_pe)
    assert n == 5 and set(patches) == {m.DISPATCH[0] + PE, m.FANOUT[0] + PE, m.PROLOGUE[0] + PE,
                                        m.RESTART[0] + PE, m.DRAIN[0] + PE}
    assert set(iats) == set(m.EXPORTS) | set(m.SCOPE_EXPORTS)

    def span(site):
        start = patches[site]
        later = [b for b in patches.values() if b > start]
        return bytes(scene[start - SCENE:min(later) - SCENE if later else None])

    # Dispatch thunk: stock replay + handled resume both land on 08BD23BF; the
    # stock replay carries the original three instructions verbatim.
    site = m.DISPATCH[0] + PE
    code = span(site)
    assert bytes.fromhex(m.DISPATCH[1]) in code
    assert m.DISPATCH_RESUME + PE in rel_targets(code, patches[site])
    assert code.count(bytes.fromhex("0f0b")) >= 1, "named stop"
    assert bytes.fromhex("4c89e6") in code, "record in rsi"
    # Armed status 1: weak profiler hook as 08BD23BF, mov r15,r13, resume 08BD24E9.
    targets = rel_targets(code, patches[site])
    assert m.TAIL_RESUME[0] + PE in targets, "tail resumes after the context span close"
    cell, weak = m.tail_hook(read_pe)
    assert cell == 0x0A3E9D68 + PE and weak in targets
    cmp = code.index(bytes.fromhex("48833d"))
    assert patches[site] + cmp + 8 + struct.unpack_from("<i", code, cmp + 3)[0] == cell
    assert code[cmp + 7:cmp + 10] == bytes.fromhex("007405") and code[cmp + 10] == 0xE8
    assert code[cmp + 15:cmp + 18] == bytes.fromhex("4d89ef"), "mov r15,r13 after the hook"
    # t_44dcb2dd: the armed stock body (status 0) is bracketed by the recording-scope exports;
    # the disarmed stock replay (the original three instructions + resume) is not.
    def iat_calls(name):
        out = []
        for i in range(len(code) - 6):
            if code[i:i + 2] == b"\xff\x15" and patches[site] + i + 6 + struct.unpack_from("<i", code, i + 2)[0] == iats[name]:
                out.append(i)
        return out
    enter, leave = iat_calls(b"skylinevice_stock_job_scope_enter"), iat_calls(b"skylinevice_stock_job_scope_exit")
    assert len(enter) == 1 and len(leave) == 1, (enter, leave)
    body = code.index(bytes.fromhex(m.DISPATCH[1]), enter[0])
    assert enter[0] < body < leave[0], "enter, stock body call, exit"
    # t_9035cb1c token protocol: _enter's rax is kept as the token and pushed (twice, alignment)
    # right before the body; after it the token is reloaded from that slot and _exit is called
    # only when it is nonzero; the slot is dropped before the tail.
    keep = code.index(bytes.fromhex("4c8b9c240002000049894340"), enter[0])
    assert enter[0] < keep < body, "token kept in the saved rax"
    assert code[body - 2:body] == bytes.fromhex("5050"), "token slot pushed right before the body"
    reload = code.index(bytes.fromhex(m.SCOPE_TOKEN_RELOAD + "4885ff0f84"), body)
    assert body < reload < leave[0], "token reloaded and tested before the exit call"
    je = reload + len(m.SCOPE_TOKEN_RELOAD) // 2 + 3
    skip = je + 6 + struct.unpack_from("<i", code, je + 2)[0]
    assert skip == leave[0] + 6, "a zero token skips exactly the exit call"
    assert code.index(bytes.fromhex(m.SCOPE_DROP_SLOT), leave[0]) > leave[0], "slot dropped after the exit"
    assert m.SCOPE_DROP_SLOT == "488d642410" and m.SCOPE_TOKEN_RELOAD.endswith("498bbbd0000000")
    assert code.count(bytes.fromhex(m.DISPATCH[1])) == 2, "bracketed stock body + unbracketed disarmed replay"
    replay = code.rindex(bytes.fromhex(m.DISPATCH[1]))
    assert replay > leave[0] and code[replay + 15] == 0xE9, "disarmed replay resumes at 08BD23BF unbracketed"
    # Fan-out thunk: armed resumes inline, disarmed replays cmp + jno fan-out.
    site = m.FANOUT[0] + PE
    start = patches[site] - SCENE
    end = patches[m.DISPATCH[0] + PE] - SCENE if patches[m.DISPATCH[0] + PE] > patches[site] else len(scene)
    code = bytes(scene[start:end])
    targets = rel_targets(code, patches[site])
    assert m.FANOUT_INLINE + PE in targets and m.FANOUT_TARGET + PE in targets
    assert bytes.fromhex("3b1481") in code
    # Context-restart thunks: armed -> join; stock -> test + je join + resume site+6.
    for window in m.SKIPS:
        site = window[0] + PE
        code = span(site)
        targets = rel_targets(code, patches[site])
        assert targets >= {window[2] + PE, site + 6}, hex(site)
        assert bytes.fromhex("f60001") in code and bytes.fromhex("f645a0010f84") in code
    # Prologue thunk (08BD1FE9): bit-0 gate; native arm replicates the 08BD1FDA/1FF2 weak hook,
    # then enters the dispatch cut with r14/rbx/rax as stock; stock arm replays mov r14,[rax-28h]
    # and resumes at the je 08BD1FF0 (flags of the weak-hook compare restored by _RESTORE).
    site = m.PROLOGUE[0] + PE
    code = span(site)
    targets = rel_targets(code, patches[site])
    assert m.DISPATCH[0] + PE in targets and m.PROLOGUE_STOCK_RESUME + PE in targets
    assert m.PROLOGUE_STOCK_RESUME == 0x08BD1FF0
    assert m.FANOUT_INLINE + PE not in targets and m.DISPATCH_RESUME + PE not in targets
    assert bytes.fromhex("f60001") in code, "armed test is bit 0 only (observe runs stock)"
    stock = code.rindex(bytes.fromhex(m.PROLOGUE[1]) + b"\xe9")
    assert patches[site] + stock + 12 + struct.unpack_from("<i", code, stock + 8)[0] == m.PROLOGUE_STOCK_RESUME + PE
    assert code.count(bytes.fromhex("4c8bb0d8ffffff")) == 2, "native r14 load + stock replay"
    assert bytes.fromhex("65488b042558000000") in code, "guest fs base recomputed after the hook call"
    lea = code.index(bytes.fromhex("488d1d"))
    assert patches[site] + lea + 7 + struct.unpack_from("<i", code, lea + 3)[0] == m.SLOT_TABLE + PE
    assert code.count(bytes.fromhex("0f0b")) >= 1, "named stop"
    cell, weak = m.prologue_hook(read_pe)
    assert cell == 0x0A3E9D68 + PE and weak in targets
    cmp = code.index(bytes.fromhex("48833d"))
    assert patches[site] + cmp + 8 + struct.unpack_from("<i", code, cmp + 3)[0] == cell
    assert code[cmp + 7:cmp + 10] == bytes.fromhex("007405") and code[cmp + 10] == 0xE8
    assert cmp < code.index(bytes.fromhex("65488b042558000000")) < lea, "hook, then fs base, r14, rbx"
    # All IAT slots are referenced RIP-relative from the thunks.
    for name, slot in iats.items():
        found = False
        for i in range(len(scene) - 6):
            for prefix in (b"\x48\x8b\x05", b"\xff\x15"):
                if scene[i:i + len(prefix)] == prefix:
                    at = i + len(prefix)
                    if SCENE + at + 4 + struct.unpack_from("<i", scene, at)[0] == slot:
                        found = True
        assert found, name
    print("ok: 5 windows match ELF; queue layout and producer receipts hold; thunks resolve;",
          len(scene), "thunk bytes")
    if baseline is not None and Path(baseline).is_file():
        attached(Path(baseline))
    else:
        print("skip: no stock baseline PE")


if __name__ == "__main__":
    import os
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.environ.get("SKYLINEVICE_BASELINE_PE"))
