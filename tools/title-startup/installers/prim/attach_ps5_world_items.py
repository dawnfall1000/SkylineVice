"""World item entry cuts for the native thread render state block (E4)."""

from installers.frame.attach_ps5_frame_graph_jobs import _guest_tls
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.symbols import sym

EXPORTS = (b"skylinevice_world_item", b"skylinevice_proxy_draw_mode", b"skylinevice_proxy_primary_draw",
           b"skylinevice_proxy_clear_native", b"skylinevice_proxy_cleared_draw")
CLEAR_PASS_WINDOW = (0x063EF330, "498b8568010000")
CLEARED_WINDOW = (0x001AE178, "4989fce8e0102406")
PRIMARY_WINDOW = (0x001AE14C, "8b4f50eb07")
PRIMARY_ANCHORS = (
    (0x063EF337, "4885c07423"),
    (0x063EF38E, "c4c17a7e84242ce70100"),
    (0x001AE180, "498b07f680a400000004750f"),
    (0x001AE158, "4989fc2b0d2f0c210e"),
    (0x001AE171, "e8fa0e2406"),
    (0x001AE1E2, "e83964e6ff"),
    (0x001AE23D, "48833d7bba230a00"),
    (0x001AE255, "4c8ba570ffffff"),
)
MODE_WINDOW = (0x002F4EF0, "554889e54157415641554154534883e4e04881ece0010000")
# Verified against _decomp/ps5-retail/eboot.elf and ps5-boot-current/retail.exe.
# End before the first RIP-relative load; the two stack sizes are distinct.
WINDOWS = (
    (sym("RunRetailPassDrawIndirectAndDispatch_2E2040"), "554889e54157415641554154534883e4e04881eca0020000"),
    (sym("DrawVisibilityBufferScheduledPart"), "554889e54157415641554154534883e4e04881ec00020000"),
)


def entry_thunk(base, entry, original, iat):
    t = _Thunk(base, _pe(entry), original, {"item": iat})
    _guest_tls(t)               # rax = guest fs base (clobbers rcx)
    t.emit("4989c0")          # r8 = guest fs base
    t.emit("4c8b9c2400020000")  # r11 = _SAVE GPR spill block
    t.emit("498b5320")        # rdx = original rdi (mesh group)
    t.emit("418b4b28")        # ecx = original esi (zero-extended item index)
    t.emit(b"\xbe" + entry.to_bytes(4, "little"))   # esi = ELF VA
    t.image()                  # rdi = image base
    t.call("item")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("c3")               # void entry, return to its original caller
    return t.finish()


def proxy_mode_thunk(base, iat):
    entry, original = MODE_WINDOW
    t = _Thunk(base, _pe(entry), original, {"mode": iat})
    _guest_tls(t)
    t.emit("4889c24889fe")  # rdx = guest TLS, rsi = original rdi (item)
    t.image()
    t.call("mode")
    t.emit("83f803")
    t.rel("0f87", "reject")
    t.rel("0f84", "stock")
    t.keep_result()         # modes 0..2 are the return value
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def proxy_primary_thunk(base, iat):
    entry, original = PRIMARY_WINDOW
    t = _Thunk(base, _pe(entry), original, {"draw": iat})
    t.emit("4189f1")      # r9d = esi, shift, before replacing RSI
    t.emit("4189d8")      # r8d = ebx, segment
    t.emit("488b4dc8")    # rcx = [rbp-38h], geometry
    t.emit("4c89fa")      # rdx = r15, packet
    t.emit("4889fe")      # rsi = rdi, table
    t.image()
    t.call("draw")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    t.emit(t.original[:3])  # mov ecx,[rdi+50h], then relocate the short JMP
    t.resume(0x001AE158)
    t.at("native")
    t.restore()
    t.resume(0x001AE23D)   # per-draw cleanup, including the R12 reload
    return t.finish()


def proxy_clear_native_thunk(base, iat):
    entry, original = CLEAR_PASS_WINDOW
    t = _Thunk(base, _pe(entry), original, {"native": iat})
    t.emit("4c89e7")  # rdi = r12 (ctx)
    t.call("native")
    t.emit("85c0")
    t.rel("0f85", "native")
    t.restore()
    t.replay()  # mov rax,[r13+168h]
    t.at("native")
    t.restore()
    t.resume(0x063EF38E)  # retain the common CPU tail
    return t.finish()


def proxy_cleared_thunk(base, iat):
    entry, original = CLEARED_WINDOW
    # Relocate the complete call before saving state. Its CPU effects and
    # register clobbers belong to both the stock and native continuations.
    prefix = bytes.fromhex(original)[:3] + b"\xe8"
    prefix += (_pe(0x063EF260) - (base + 8)).to_bytes(4, "little", signed=True)
    t = _Thunk(base + len(prefix), _pe(entry), original, {"draw": iat})
    t.emit("4189d8")      # r8d = ebx (segment)
    t.emit("488b4dc8")    # rcx = [rbp-38h] (geometry)
    t.emit("4c89fa")      # rdx = r15 (packet)
    t.emit("4c89e6")      # rsi = r12 (table, retained through 063EF260)
    t.image()
    t.call("draw")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    t.resume(0x001AE180)
    t.at("native")
    t.restore()
    t.resume(0x001AE23D)
    return prefix + t.finish()


def install_world_items(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in (*WINDOWS, MODE_WINDOW, PRIMARY_WINDOW, CLEAR_PASS_WINDOW, CLEARED_WINDOW, *PRIMARY_ANCHORS):
        raw = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(raw)) != raw:
            raise ValueError(f"unexpected world item entry bytes at ELF {elf:#010x}")
    code, patches = bytearray(), []
    iat = export_iat_rva(EXPORTS[0])
    for elf, original in WINDOWS:
        thunk = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(thunk, elf, original, iat))
        patches.append((_pe(elf), original, thunk, b"\xe9"))
    elf, original = MODE_WINDOW
    thunk = scene_code_rva + len(scene_code) + len(code)
    code.extend(proxy_mode_thunk(thunk, export_iat_rva(EXPORTS[1])))
    patches.append((_pe(elf), original, thunk, b"\xe9"))
    elf, original = PRIMARY_WINDOW
    thunk = scene_code_rva + len(scene_code) + len(code)
    code.extend(proxy_primary_thunk(thunk, export_iat_rva(EXPORTS[2])))
    patches.append((_pe(elf), original, thunk, b"\xe9"))
    for (elf, original), build, export in (
        (CLEAR_PASS_WINDOW, proxy_clear_native_thunk, EXPORTS[3]),
        (CLEARED_WINDOW, proxy_cleared_thunk, EXPORTS[4]),
    ):
        thunk = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(thunk, export_iat_rva(export)))
        patches.append((_pe(elf), original, thunk, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
