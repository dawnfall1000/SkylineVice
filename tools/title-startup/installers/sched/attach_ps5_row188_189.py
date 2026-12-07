"""Opcode-checked producers for the two retail mode-two scheduler rows."""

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

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE, _move
from installers.sched.attach_ps5_row189_resources import PRODUCE, emit_row189_rotating_route


_PE_SHIFT = 0x10000
_SYMBOLS = {
    "decals": "prepare_startup_projected_decals",
    "decals_native": "startup_projected_decals_native",
    "decals_retire": "retire_startup_projected_decals",
    "hit_selector": "prepare_startup_decal_hit_selector",
    "hit_technique": "prepare_startup_decal_hit_technique",
    "trail_techniques": "prepare_startup_decal_trail_techniques",
    "vbuffer_technique": "prepare_startup_decal_vbuffer_technique",
    "decal_reader": "guard_startup_projected_decal_reader",
    "uniform": "prepare_startup_mode_two_uniform",
    "uniform_native": "startup_mode_two_uniforms_native",
    "uniform_retire": "retire_startup_mode_two_uniforms",
    "effects": "prepare_startup_particle_effects",
    "effects_native": "startup_particle_effects_native",
    "reflection": "startup_particle_reflection",
    "ordinals": "create_startup_particle_ordinals",
    "ordinals_retire": "retire_startup_particle_ordinals",
    "state_root": "create_startup_particle_state_root",
    "state_view": "create_startup_particle_state_view",
    "state_native": "startup_particle_state_native",
    "state_retire": "retire_startup_particle_state",
    "semantics": "publish_startup_particle_semantics",
    "collision": "startup_particle_collision_selector",
    "attach_tree": "publish_startup_particle_attach_tree",
    "emit_semantic": "publish_startup_particle_emit_semantic",
    "prerender": "prepare_startup_ptx_prerender",
    "prerender_reset": "startup_ptx_modedata_reset",
    "prerender_aux": "publish_startup_ptx_prerender_aux",
    "prerender_native": "startup_ptx_prerender_native",
    "geometry": "prepare_renderer_default_geometry",
    "geometry_native": "renderer_default_geometry_is_native",
    "geometry_retire": "retire_renderer_default_geometry",
    "bank": "prepare_startup_mode_two_particle_bank",
    "bank_native": "startup_mode_two_particle_bank_native",
    "marker": "prepare_startup_mode_two_particle_marker",
    "marker_mask": "startup_mode_two_particle_marker_mask",
    "particles_retire": "retire_startup_mode_two_particles",
    "shell": "create_startup_row189_shell",
    "shell_map": "can_map_startup_row189_shell",
    "shell_retire": "retire_startup_row189_shell",
    "subbank": "prepare_startup_mode2_structured_bank",
    "subbank_is_native": "is_startup_mode2_structured_shell",
    "subbank_retire": "retire_startup_mode2_structured_bank",
}
_SYMBOLS = {key: ("skylinevice_" + suffix).encode() for key, suffix in _SYMBOLS.items()}
EXPORTS = tuple(_SYMBOLS.values())


def _pe(elf):
    return elf + _PE_SHIFT


class _Thunk:
    def __init__(self, base, site, original, iats):
        self.base = base
        self.site = site
        self.original = bytes.fromhex(original)
        self.code = bytearray(_SAVE)
        self.iats = iats
        self.labels = {}
        self.fixups = []

    def emit(self, encoded):
        self.code.extend(bytes.fromhex(encoded) if isinstance(encoded, str) else encoded)

    def rel(self, opcode, target):
        self.emit(opcode)
        self.fixups.append((len(self.code), target))
        self.emit(b"\0" * 4)

    def at(self, label):
        self.labels[label] = self.base + len(self.code)

    def image(self):
        self.rel("488d3d", 0)

    def call(self, key):
        self.emit("c5f877")  # vzeroupper after _SAVE preserves all original YMMs.
        self.rel("ff15", self.iats[key])

    def test_mask(self, key, mask=0xff):
        self.rel("488b05", self.iats[key])
        self.emit(bytes((0xf6, 0x00, mask)))

    def restore(self):
        self.emit(_RESTORE)

    def keep_result(self, *, low_byte=False):
        # _SAVE keeps the pre-alignment spill pointer at +0x200. Saved RAX
        # is at +0x40 from that pointer.
        self.emit("4c8b9c2400020000" + ("41884340" if low_byte else "49894340"))

    def resume(self, elf=None):
        target = self.site + len(self.original) if elf is None else _pe(elf)
        self.rel("e9", target)

    def replay(self, disp_offset=None, rip_end=None):
        if disp_offset is None:
            self.emit(self.original)
        else:
            displacement = struct.unpack_from("<i", self.original, disp_offset)[0]
            trailing = rip_end - (disp_offset + 4)
            self.rel(self.original[:disp_offset], self.site + rip_end + displacement - trailing)
            self.emit(self.original[disp_offset + 4:])
        self.resume()

    def finish(self):
        self.at("reject")
        self.restore()
        self.emit("0f0b")
        for offset, target in self.fixups:
            if isinstance(target, str):
                target = self.labels[target]
            struct.pack_into("<i", self.code, offset, target - self.base - offset - 4)
        return self.code


def install_row188_189(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append checked thunks without changing the original scheduler wrappers."""
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    iats["row189_resources"] = export_iat_rva(PRODUCE)
    fragment_rva = scene_code_rva + len(scene_code)
    fragment = bytearray()
    pending = []

    def check(elf, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 188/189 instructions at PE {_pe(elf):#x}")

    def install(elf, original, build):
        check(elf, original)
        base = fragment_rva + len(fragment)
        site = _pe(elf)
        thunk = _Thunk(base, site, original, iats)
        build(thunk)
        fragment.extend(thunk.finish())
        pending.append((site, original, base, b"\xe9"))

    def publish(elf, original, key, *, setup="", rejoin=None, on_success="",
                stock=None, relocate=None, required=False):
        """A 0/1/2 publishing bridge with a stock continuation on zero."""
        def build(t):
            t.emit(setup)
            t.image()
            t.call(key)
            t.emit("83f801")
            t.rel("0f87", "reject")
            t.rel("0f82", "reject" if required else "stock")
            t.restore()
            t.emit(on_success)
            t.resume(rejoin)
            if not required:
                t.at("stock")
                t.restore()
                if stock is not None:
                    stock(t)
                elif relocate is not None:
                    t.replay(*relocate)
                else:
                    t.replay()
        install(elf, original, build)

    def retire(elf, original, key, *, setup="", relocate=None, boolean=False):
        def build(t):
            t.emit(setup)
            t.image()
            t.call(key)
            t.emit("84c0" if boolean else "83f801")
            t.rel("0f84" if boolean else "0f87", "reject")
            t.restore()
            t.replay(*(relocate or ()))
        install(elf, original, build)

    def guard(elf, original, key, *, mask=0xff, relocate=None, stock=None,
              matching_slots=None, candidate=None, null_cell=None):
        def build(t):
            t.test_mask(key, mask)
            if null_cell is not None:
                # Native owner present: the stock reader only has work when the
                # legacy cell is nonnull. A null cell takes the stock early-out.
                t.rel("0f84", "stock")
                t.rel("488b05", _pe(null_cell))  # mov rax, [cell]
                t.emit("4885c0")
                t.rel("0f85", "reject")
            elif matching_slots is None:
                t.rel("0f85", "reject")
            else:
                t.rel("0f84", "stock")
                t.emit(_move("r10", candidate))
                for slot in matching_slots:
                    t.rel("488d05", _pe(slot))
                    t.emit("4939c2")
                    t.rel("0f84", "reject")
            t.at("stock")
            t.restore()
            if stock is None:
                t.replay(*(relocate or ()))
            else:
                stock(t)
        install(elf, original, build)

    # Row 188. Keep the scope entry and its original decrement at CA5.
    check(sym("Row188189Row188189Anchor1"), "e8b62f35fe")
    publish(sym("RequireRetailProjectedDecalHitDetectionEffect"), "e84cf3ffff", "decals", setup="4889fe",
            rejoin=sym("Row188189Row188189Anchor1"), relocate=(1, 5))
    retire(sym("Row188189Row188189Anchor3"), "c5fc110d2f6ec108", "decals_retire", relocate=(4, 8))
    publish(sym("Row188189Row188189Anchor4"), "488b15963a1209", "hit_selector",
            rejoin=sym("Row188189Row188189Site47"), relocate=(3, 7))
    # 03C6731B (row 189 stage 03C66630): `mov rdx, [0CD80628]`, then the stock
    # scan of [rdx+C80][0..+CF8] for HitDetection 70A0E26E -> AL (0xFF absent),
    # stored to [0CD80624] at 03C67353. With the native owner the root is null
    # by contract, so the native scan of the retained declaration supplies AL and
    # rejoins 03C6734C (RCX/RDX/RSI dead there). 0 replays the stock load.
    def hit_technique(t):
        t.image()
        t.call("hit_technique")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("3d00010000")
        t.rel("0f82", "reject")
        t.emit("3dff010000")
        t.rel("0f87", "reject")
        t.keep_result(low_byte=True)
        t.restore()
        t.resume(sym("Row188189Row188189Anchor5"))
        t.at("stock")
        t.restore()
        t.replay(3, 7)
    check(sym("Row188189Row188189Anchor5"), "bfad32412f")
    install(sym("Row188189Row188189Anchor6"), "488b1506931109", hit_technique)
    # 0318412F: `cmp qword [0D0B5170], 0; je 031844FC`. The cell is the hit-detection
    # effect object that only 03C5CB92 (skipped by the native selector arm at
    # 03C5CB8B -> 03C5CBEE) and nothing else publishes; 081CA3E6 zeroes it. With the
    # native decal owner it stays null, so the original compare takes the stock
    # no-work early-out; a nonnull cell with a native owner is an ownership conflict.
    guard(sym("DecalHitDetectionPassEntryGate"), "48833d3910f30900", "decals_native", relocate=(3, 8),
          null_cell=sym("Row188189Row188189Global49"))
    # 0299EF9E (0299EF10, reached by the stock skeleton init 03C5E790 -> row 189): loads the
    # trail root CD80630 into R14, whose only use is `mov rsi, r14; call 041C2B20`; that
    # routine stores RSI at [obj+0x28] and returns at once for a null effect
    # (041C2B24 test/je 041C2EC5 -> ret). A null cell with the native owner is therefore
    # the stock null-effect path; a nonnull cell stays an ownership conflict.
    guard(sym("LoadDecalTrailRootIntoR14"), "4c8b358b163e0a", "decals_native", relocate=(3, 7),
          null_cell=sym("Row188189Row188189Global50"))
    guard(sym("LoadDecalHitDetectionEffectForPassSelection"), "4c8b35cddcbf09", "decals_native", relocate=(3, 7))

    # Remaining readers of the three null decal roots (r63 decal-readers census,
    # target/shader-r63/registry/handoff.md). Pure +C80 technique scans get the
    # native index with the stock register contract; 0 replays the stock load
    # when the native owner is inactive, anything outside 0x100..0x1FF is UD2.
    def ranged(t):
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("3d00010000")
        t.rel("0f82", "reject")
        t.emit("3dff010000")
        t.rel("0f87", "reject")

    # 0299F016..0299F0CA (Row189StageBufferViewProducer 0299EF10, reached from
    # 03C66630 at 03C67643): four trail scans. Native writes 0CDA4038/39/3A and
    # returns the Render index for DL; RAX/RCX/RSI are dead at 0299F0CA.
    def trail_techniques(t):
        t.image()
        t.call("trail_techniques")
        ranged(t)
        t.emit("4c8b9c2400020000" + "41884330")  # saved RDX low byte = DL
        t.restore()
        t.resume(sym("Row188189Row188189Anchor10"))
        t.at("stock")
        t.restore()
        t.replay(3, 7)
    check(sym("Row188189Row188189Anchor10"), "bf93d2a9a7")
    install(sym("Row188189Row188189Anchor11"), "488b0d13163e0a", trail_techniques)

    # 02F921C0 vbuffer scans. Each thunk reproduces the stock register effects
    # at its rejoin; RAX/RCX/RDX and flags are dead at all three rejoins.
    def vbuffer_scan(site, epilogue, rejoin):
        def build(t):
            t.image()
            t.emit(b"\xbe" + struct.pack("<I", site))
            t.call("vbuffer_technique")
            ranged(t)
            t.keep_result(low_byte=True)
            t.restore()
            epilogue(t, rejoin)
            t.at("stock")
            t.restore()
            t.replay(3, 7)
        return build

    def selector_r12(t, rejoin):
        # Stock: absent -> r12b = FF (upper r12 kept); found -> r12d = index.
        t.emit("3cff7508")   # cmp al, FF; jne found
        t.emit("4188c4")     # mov r12b, al
        t.resume(rejoin)
        t.emit("440fb6e0")   # found: movzx r12d, al
        t.resume(rejoin)

    def classify_r12(t, rejoin):
        # Stock 02F9237F: [rbp-0x91] = r12b; r12d = index or FF (zero-extended).
        t.emit("4488a56fffffff")
        t.emit("440fb6e0")
        t.resume(rejoin)

    def selector_al(t, rejoin):
        t.resume(rejoin)     # AL only; stock 02F92BD2 movzx ebx, al

    for site, original, rejoin, rejoin_bytes, epilogue in (
        (sym("DecalVbufferTechniqueSelectorLookup"), "488b0de2e3de09", sym("Row188189Row188189Site53"), "c7458800000000", selector_r12),
        (sym("Row188189Row188189Anchor54"), "488b0db9e2de09", sym("Row188189Row188189Site55"), "48833dc977450700", classify_r12),
        (sym("Row188189Row188189Anchor56"), "488b159adade09", sym("Row188189Row188189Site57"), "48833dee70450700", selector_al),
    ):
        check(rejoin, rejoin_bytes)
        install(site, original, vbuffer_scan(site, epilogue, rejoin))

    # Deep readers (+C68/+C70 pass selection, +C60 stage bind, or 011DE090
    # technique bind). Each is `mov REG, [rip+root]` of a null legacy root.
    # `decal_reader(image, site)` answers in RAX: 0 = owner inactive, replay the
    # stock load; 1 = refusal (a program that does not lower, a graphics bind or
    # unserved bindings: named log line, UD2); otherwise the address of the
    # native effect object (+C60 stage shells, +C68, +C70, +C80, +CF8), which is
    # loaded into REG so stock runs unmodified up to the shared compute dispatch
    # 00920B80, where startup_projected_decal_dispatch records the native pass.
    # The legacy cell stays null. Registers outside _SAVE (rbx, r12..r15) are set
    # directly; saved ones (rax, rdx, rdi) through their spill slot (+0x40/+0x30/+0x20).
    def root_register(original):
        raw = bytes.fromhex(original)
        assert raw[1] == 0x8b and raw[2] & 0xc7 == 0x05, original
        return ((raw[0] >> 2) & 1) << 3 | ((raw[2] >> 3) & 7)

    _SPILL = {0: 0x40, 2: 0x30, 7: 0x20}

    def decal_reader(site, original):
        reg = root_register(original)
        def build(t):
            t.image()
            t.emit(b"\xbe" + struct.pack("<I", site))
            t.call("decal_reader")
            t.emit("4885c0")      # test rax, rax
            t.rel("0f84", "stock")
            t.emit("4883f801")    # cmp rax, 1
            t.rel("0f84", "reject")
            if reg in _SPILL:
                t.emit("4c8b9c2400020000" + "498943" + "%02x" % _SPILL[reg])
            else:
                assert reg in (3, 12, 13, 14, 15), reg
                t.emit(bytes((0x48 | (reg >> 3), 0x89, 0xc0 | (reg & 7))))
            t.restore()
            t.resume()
            t.at("stock")
            t.restore()
            t.replay(3, 7)
        return build

    for site, original in (
        # hit root [0CD80628] in 03180380 (data-gated on [0CD7DB10] lists)
        (sym("Row188189Row188189Anchor58"), "488b0547d1bf09"),
        (sym("Row188189Row188189Anchor59"), "488b0520cebf09"),
        (sym("Row188189Row188189Anchor60"), "488b05c8cabf09"),
        (sym("Row188189Row188189Anchor61"), "488b0598c7bf09"),
        # trail root [0CD80630]: 03180380 (item count [0CDA4394]) and 081571D0
        # (called at 031840D0; entry gate [0CDA406C] and trail buffers)
        (sym("Row188189Row188189Anchor62"), "4c8b3d36d6bf09"),
        (sym("Row188189Row188189Anchor63"), "488b1d378bc204"),
        (sym("Row188189Row188189Anchor64"), "488b1dfd87c204"),
        (sym("Row188189Row188189Anchor65"), "4c8b2d8382c204"),
        (sym("Row188189Row188189Anchor66"), "4c8b25bc7fc204"),
        (sym("Row188189Row188189Anchor67"), "4c8b25ab7fc204"),
        (sym("Row188189Row188189Anchor68"), "4c8b259b7fc204"),
        (sym("Row188189Row188189Anchor69"), "488b1d5c7bc204"),
        (sym("Row188189Row188189Anchor70"), "488b1df476c204"),
        (sym("Row188189Row188189Anchor71"), "488b1d3474c204"),
        (sym("Row188189Row188189Anchor72"), "4c8b35d06ec204"),
        (sym("Row188189Row188189Anchor73"), "4c8b35336bc204"),
        (sym("Row188189Row188189Anchor74"), "4c8b35fa66c204"),
        (sym("Row188189Row188189Anchor75"), "4c8b357d64c204"),
        # vbuffer root [0CD80638] in 02F921C0 (behind 02F921E7 / 02F9266D / 02F93028)
        (sym("Row188189Row188189Anchor76"), "4c8b353bdade09"),
        (sym("Row188189Row188189Anchor77"), "488b3d02dade09"),
        (sym("Row188189Row188189Anchor78"), "4c8b35dad1de09"),
        (sym("Row188189Row188189Anchor79"), "4c8b35e2cede09"),
        (sym("Row188189Row188189Anchor80"), "4c8b35a4cbde09"),
        (sym("Row188189Row188189Anchor81"), "4c8b357bc9de09"),
        (sym("Row188189Row188189Anchor82"), "4c8b354bc9de09"),
        (sym("Row188189Row188189Anchor83"), "4c8b35e1c0de09"),
        (sym("Row188189Row188189Anchor84"), "4c8b359cbede09"),
        (sym("Row188189Row188189Anchor85"), "4c8b356cbede09"),
    ):
        install(site, original, decal_reader(site, original))

    # Row 189, conditional preset loop. Both native AL outcomes stay in the
    # original shell append path. No upload is performed when the loop is empty.
    def uniform(t):
        t.emit("4889fe4c89c24c89f9")  # RSI=shell, RDX=source, RCX=ordinal
        t.image()
        t.call("uniform")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.keep_result(low_byte=True)
        t.restore()
        t.resume()
    install(sym("Row188189Row188189Anchor12"), "e8c4e8ffff", uniform)
    retire(sym("Row188189Row188189Anchor13"), "0fb705accaed04", "uniform_retire", relocate=(3, 7))
    for elf, original in (
        (sym("Row188189Row188189Anchor86"), "488b156bf2520c"),
        (sym("Row188189Row188189Anchor87"), "488b0d77304e0c"),
        (sym("Row188189Row188189Anchor88"), "4c8b05071d4e0c"),
    ):
        guard(elf, original, "uniform_native", relocate=(3, 7))

    # Particle declarations, stock reflection and dependent CPU publications.
    publish(sym("Row188189Row188189Anchor14"), "e80db1a000", "effects", setup="4c89f6",
            rejoin=sym("Row188189Row188189Site89"), on_success="41bf1e000000", relocate=(1, 5))
    publish(sym("Row188189Row188189Anchor15"), "e80df3a5ff", "semantics", relocate=(1, 5))
    publish(sym("Row188189Row188189Anchor16"), "488b152f10390b", "attach_tree",
            rejoin=sym("Row188189Row188189Site90"), relocate=(3, 7))
    publish(sym("Row188189Row188189Anchor17"), "48833d3844e20a00", "emit_semantic",
            rejoin=sym("Row188189Row188189Site91"), relocate=(3, 8))

    def reflection(t):
        t.image()
        t.call("reflection")
        t.emit("4883f801")
        t.rel("0f84", "stock")
        t.emit("4883f802")
        t.rel("0f84", "reject")
        t.keep_result()
        t.restore()
        t.resume(sym("Row188189ReflectionSite92"))
        t.at("stock")
        t.restore()
        t.replay(3, 7)
    install(sym("Row188189Row188189Anchor18"), "488b052bfdb40b", reflection)

    def collision(t):
        t.image()
        t.call("collision")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("3d00010000")
        t.rel("0f82", "reject")
        t.emit("3dff010000")
        t.rel("0f87", "reject")
        t.keep_result(low_byte=True)
        t.restore()
        t.resume(sym("Row188189CollisionSite93"))
        t.at("stock")
        t.restore()
        t.replay()
    install(sym("Row188189Row188189Anchor19"), "0fb78af80c0000", collision)

    publish(sym("Row188189Row188189Anchor20"), "e8e368fa00", "prerender", rejoin=sym("Row188189Row188189Site94"),
            on_success="4531ff", relocate=(1, 5))
    publish(sym("Row188189Row188189Anchor21"), "488d35783c420a", "prerender_aux",
            rejoin=sym("Row188189Row188189Site95"), relocate=(3, 7))
    # LightModeData_Reset: after the original setup, before access preparation;
    # R12 is the live wrapper. Native consumes the whole reset and two trailing
    # transitions. Stock replays the displaced RIP-relative root load exactly.
    publish(sym("Row188189Row188189Anchor22"), "488b353c5fbb04", "prerender_reset", setup="4c89e6",
            rejoin=sym("Row188189Row188189Site96"), relocate=(3, 7))
    # The next independent selected pass (CS1124) is not a reset. Refuse at
    # its first guest-only stage load on the mounted path; never dispatch it
    # with stale stock bindings. This is a deferral, not native CS1124 support.
    guard(sym("Row188189Row188189Anchor23"), "488b05895bbb04", "prerender_native", relocate=(3, 7))
    guard(sym("Row188189Row188189Anchor24"), "488b052be5b609", "prerender_native", relocate=(3, 7))
    publish(sym("Row188189Row188189Anchor25"), "e87160ceff", "geometry", required=True)
    retire(sym("Row188189Row188189Anchor26"), "488b3d278e5906", "geometry_retire", relocate=(3, 7))
    for elf, original, register in (
        (sym("Row188189Row188189Anchor97"), "488b11488b0f", "rcx"),
        (sym("Row188189Row188189Anchor98"), "488b11498b4d00", "rcx"),
        (sym("Row188189Row188189Anchor99"), "488b124d8b06", "rdx"),
    ):
        guard(elf, original, "geometry_native", candidate=register,
              matching_slots=(sym("Row188189Row188189Global148"), sym("Row188189Row188189Global149"), sym("Row188189Row188189Global150")))
    guard(sym("Row188189Row188189Anchor27"), "4c8b3083bf7003000001", "geometry_native", candidate="rax",
          matching_slots=(sym("Row188189Row188189Global137"), sym("Row188189Row188189Global138"), sym("Row188189Row188189Global139")))

    def grid_stock(t):
        t.emit("4c8b2cce")
        t.rel("0f84", _pe(sym("Row188189GridStockSite140")))
        t.resume()
    guard(sym("Row188189Row188189Anchor28"), "4c8b2cce7415", "geometry_native", stock=grid_stock)

    # The two null-source factories share the original internal callback.
    # Check *both* return addresses before modifying argument registers.
    check(sym("DispatchRetailRootFactoryWithOptionAndSelector"), "e8affb5eff4883c42084c0752a")
    check(sym("Row188189Row188189Anchor30"), "e8c174a100")
    check(sym("Row188189Row188189Anchor31"), "e8b2feffff")

    def shared_factory(t):
        t.rel("488d05", _pe(sym("Row181FrameRecordRow181FrameRecordsAnchor5")))
        t.emit("48394508")
        t.rel("0f85", "stock")
        t.emit("4c8b5d00")  # outer wrapper RBP
        emit_row189_rotating_route(t)
        t.rel("488d05", _pe(sym("Row188189SharedFactorySite142")))
        t.emit("49394308")
        t.rel("0f84", "bank")
        t.rel("488d05", _pe(sym("Row188189SharedFactorySite143")))
        t.emit("49394308")
        t.rel("0f85", "stock")
        t.emit("4883ec10")  # native arg 7/8, not the original factory's stack
        t.rel("488d05", 0)
        t.emit("48890424488b45b84889442408"
               "4189f0488b75d88b55e08b4dcc448b4dc8")
        # RDI=shell, RSI=parent, EDX=row, ECX=count, R8D=mode, R9D=stride.
        # Save mode from the original ESI before replacing RSI with parent.
        t.call("subbank")
        t.emit("4883c410")
        t.rel("e9", "result")
        t.at("bank")
        t.emit("89f24889fe8b4dcc448b45c84c8b4db8")
        t.image()
        t.call("bank")
        t.at("result")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.replay(1, 5)
    install(sym("ConstructRetailRootChildPairThroughFactory"), "e802226005", shared_factory)

    # Separate 0x58 child created by 03950010, before the variable-bank loop.
    def create_shell(t):
        t.rel("488d05", _pe(sym("Row188189CreateShellSite144")))
        t.emit("48394508")
        t.rel("0f85", "stock")
        t.emit("4889fe")
        t.image()
        t.call("shell")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "failed")
        t.restore()
        t.emit("4883c420")
        t.resume(sym("Row188189CreateShellSite100"))
        t.at("failed")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.replay(1, 5)
    install(sym("Row188189Row188189Anchor33"), "e88cf75eff", create_shell)

    def map_shell(t):
        t.emit("4889fe")  # RSI = original RDI shell.
        t.image()
        t.call("shell_map")
        t.emit("84c0")
        t.rel("0f84", "reject")
        t.restore()
        t.emit("50")
        t.rel("488d05", _pe(sym("Row188189MapShellSite145")))
        t.emit("48870424")
        t.rel("e9", _pe(sym("ArenaAttachSite995")))

    install(sym("Row188189Row188189Anchor34"), "e8aab113fb", map_shell)
    retire(sym("Row188189Row188189Anchor35"), "e8c96f81ff", "shell_retire", setup="4889fe",
           relocate=(1, 5), boolean=True)

    def retire_subbank(t):
        t.emit("4889df")
        t.rel("488d35", 0)
        t.call("subbank_retire")
        t.emit("84c0")
        t.rel("0f84", "reject")
        t.restore()
        t.replay()
    install(sym("Row188189Row188189Anchor36"), "8a833c950200", retire_subbank)

    def guard_subbank(elf, original, select_shell, relocation=None):
        def build(t):
            t.emit(select_shell)
            t.rel("488d35", 0)
            t.call("subbank_is_native")
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(*(relocation or ()))
        install(elf, original, build)

    guard_subbank(sym("Row188189Row188189Anchor37"), "e859b113fb", "", (1, 5))
    for elf, original, select in (
        (sym("Row188189Row188189Anchor101"), "498b8658950200", "488b38"),
        (sym("Row188189Row188189Anchor102"), "498b8658950200", "488b3cd8"),
        (sym("Row188189Row188189Anchor103"), "488b8358950200", "4a8b3cf0"),
        (sym("Row188189Row188189Anchor104"), "498b842458950200", "4a8b3cf8"),
        (sym("Row188189Row188189Anchor105"), "498b8658950200", "488b3cc8"),
        (sym("Row188189Row188189Anchor106"), "498b842458950200", "4a8b3ce8"),
        (sym("Row188189Row188189Anchor107"), "498b842458950200", "4a8b3ce8"),
    ):
        guard_subbank(elf, original, original + select)

    for elf, original in (
        (sym("Row188189Row188189Anchor108"), "e858020000"),
        (sym("Row188189Row188189Anchor109"), "e83d020000"),
        (sym("Row188189Row188189Anchor110"), "e81f020000"),
        (sym("Row188189Row188189Anchor111"), "e804020000"),
    ):
        publish(elf, original, "marker", setup="4189c889d189f24889fe", required=True)
    retire(sym("Row188189Row188189Anchor38"), "488b1d6620c004", "particles_retire", relocate=(3, 7))

    for elf, original, relocation in (
        (sym("Row188189Row188189Anchor112"), "e8d3113dfa", (1, 5)),
        (sym("Row188189Row188189Anchor113"), "4c8b3dd039210c", (3, 7)),
        (sym("Row188189Row188189Anchor114"), "4c8b254125210c", (3, 7)),
        (sym("Row188189Row188189Anchor115"), "e812dc00f8", (1, 5)),
        (sym("Row188189Row188189Anchor116"), "e8c9db00f8", (1, 5)),
    ):
        guard(elf, original, "bank_native", relocate=relocation)

    def bank_bind_stock(t):
        t.emit("458b6618")
        t.rel("0f85", _pe(sym("Row188189BankBindStockSite147")))
        t.resume()
    guard(sym("Row188189Row188189Anchor39"), "458b66180f85a7220000", "bank_native", stock=bank_bind_stock)

    for elf, original, mask, relocation in (
        (sym("Row188189Row188189Anchor117"), "498b3e4c8dbc2488020000", 1, None),
        (sym("Row188189Row188189Anchor118"), "488b5808488d842458030000", 2, None),
        (sym("Row188189Row188189Anchor119"), "498b7f08488d0dbb000000", 2, (7, 11)),
        (sym("Row188189Row188189Anchor120"), "488b1d458d7009", 12, (3, 7)),
        (sym("Row188189Row188189Anchor121"), "498b7f08488d0dfb000000", 8, (7, 11)),
    ):
        guard(elf, original, "marker_mask", mask=mask, relocate=relocation)

    publish(sym("Row188189Row188189Anchor40"), "e8c0aaffff", "ordinals",
            setup="89d189f24889fe", on_success="b001", relocate=(1, 5))
    retire(sym("Row188189Row188189Anchor41"), "488b1daff45806", "ordinals_retire", relocate=(3, 7))

    # Keep the original constructor and its bookkeeping stores. The native
    # root/view identity lives in Rust and no guest handle is published.
    def particle_state(elf, original, key):
        def build(t):
            # The SysV bridge validates the enclosing return and obtains the
            # pre-call arguments and outgoing stack from the _SAVE spill.
            t.emit("488b7508ba")
            t.emit(struct.pack("<I", elf))
            t.emit("488b8c2400020000")
            t.image()
            t.call(key)
            t.emit("85c0")
            t.rel("0f84", "stock")
            if key == "state_view":
                t.emit("83f804")
                t.rel("0f84", "null_root")
            t.emit("83f801")
            t.rel("0f84", "publish_null")
            t.emit("83f803")
            t.rel("0f85", "reject")
            t.at("publish_null")
            t.emit("31c0")
            t.keep_result()
            t.restore()
            t.resume()
            t.at("stock")
            t.restore()
            t.replay(1, 5)
            if key == "state_view":
                t.at("null_root")
                t.restore()
                # The original factory diagnoses a null root at 0135E038.
                # A view allocation failure, status 3, does not take this arm.
                t.emit("bf00000000")
                t.replay(1, 5)
        install(elf, original, build)

    check(sym("Row188189Row188189Anchor42"), "e8326869ff")
    check(sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff")
    for elf, original, key, successor in (
        (sym("Row188189StateRoot"), "e8dc100000", "state_root", "4883c420"),
        (sym("Row188189StateView"), "e81793d8fe", "state_view", "c5f857c0"),
        (sym("Row188189StateRoot2"), "e863100000", "state_root", "4883c420"),
        (sym("Row188189StateView2"), "e8af92d8fe", "state_view", "c5f857c0"),
    ):
        check(elf + 5, successor)
        particle_state(elf, original, key)

    def retire_particle_state(elf, original):
        def build(t):
            t.emit("be")
            t.emit(struct.pack("<I", elf))
            t.image()
            t.call("state_retire")
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(3, 7)
        install(elf, original, build)
    retire_particle_state(sym("Row188189Row188189Anchor44"), "488b3df0035906")
    retire_particle_state(sym("Row188189Row188189Anchor45"), "488b3dec025906")

    for elf, original in (
        (sym("Row188189Row188189Anchor126"), "498b04c60fb75016"),
        (sym("Row188189Row188189Anchor127"), "498b04c60fb75016"),
        (sym("Row188189Row188189Anchor128"), "488b14c1498b0b"),
        (sym("Row188189Row188189Anchor129"), "488b14c1498b02"),
        (sym("Row188189Row188189Anchor130"), "488b14c1498b08"),
        (sym("Row188189Row188189Anchor131"), "488b34c1498b03"),
        (sym("Row188189Row188189Anchor132"), "488b14c1498b00"),
        (sym("Row188189Row188189Anchor133"), "488b34c1488b03"),
        (sym("Row188189Row188189Anchor134"), "488b34c1498b03"),
        (sym("Row188189Row188189Anchor135"), "498b34c4488b81a8020000"),
        (sym("Row188189Row188189Anchor136"), "498b14c4488b81d0000000"),
    ):
        guard(elf, original, "state_native", mask=3)

    # The next 0xC800 x 0x0C root is a different resource family.

    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
