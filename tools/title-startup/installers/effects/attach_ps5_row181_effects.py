"""Byte-checked row 181 effect declarations and guarded legacy consumers."""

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


from installers.symbols import pe_sym, sym
import struct

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_SILHOUETTE = b"skylinevice_prepare_startup_silhouettelayer"
_SILHOUETTE_WARMUP = b"skylinevice_publish_startup_silhouettelayer"
_SILHOUETTE_NATIVE = b"skylinevice_startup_silhouettelayer_native"
_SILHOUETTE_RETIRE = b"skylinevice_retire_startup_silhouettelayer"
_SKINNING = b"skylinevice_prepare_startup_ped_skinning"
_SKINNING_NATIVE = b"skylinevice_startup_ped_skinning_native"
_SKINNING_RETIRE = b"skylinevice_retire_startup_ped_skinning"
_PROCESSING = b"skylinevice_prepare_startup_ped_skin_processing"
_PROCESSING_NATIVE = b"skylinevice_startup_ped_skin_processing_native"
EXPORTS = (
    _SILHOUETTE, _SILHOUETTE_WARMUP, _SILHOUETTE_NATIVE, _SILHOUETTE_RETIRE,
    _SKINNING, _SKINNING_NATIVE, _SKINNING_RETIRE,
    _PROCESSING, _PROCESSING_NATIVE,
)

# Addresses below are PE RVAs (retail ELF virtual address + 0x10000).
_LOOKUPS = (
    (pe_sym("LookupRow181SilhouetteLayerEffect"), "e81dc4fafc", _SILHOUETTE, sym("Row181EffectsLookupsSite4")),
    (pe_sym("LookupPedSkinningComputeEffect"), "e81b00dbfd", _SKINNING, sym("Row181EffectsLookupsSite6")),
    (pe_sym("Row181EffectsLookupsAnchor7"), "e8aa6bfb00", _PROCESSING, sym("Row181EffectsLookupsSite8")),
)
_WARMUP = (pe_sym("PrepareSilhouetteAlternateConfigurations"), "0fb705dfc4dc07")
_SILHOUETTE_READ = (pe_sym("Row181EffectsSilhouetteReadAnchor2"), "488b1db223cc05")
_SKINNING_READS = (
    (pe_sym("Row181EffectsSkinningReadsAnchor9"), "4c8b0d8fc80b0b"),
    (pe_sym("Row181EffectsSkinningReadsAnchor10"), "488b0d1d720b0b"),
    (pe_sym("Row181EffectsSkinningReadsAnchor11"), "4c8b3523722d08"),
    (pe_sym("Row181EffectsSkinningReadsAnchor12"), "4c8b3589712d08"),
    (pe_sym("Row181EffectsSkinningReadsAnchor13"), "4c8b355b67fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor14"), "4c8b35e865fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor15"), "4c8b35ba66fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor16"), "488b3d1265fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor17"), "488b3de864fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor18"), "488b3dbe64fe0a"),
    (pe_sym("Row181EffectsSkinningReadsAnchor19"), "488b3d28d4db09"),
)
_PROCESSING_READS = (
    (pe_sym("Row181EffectsProcessingReadsAnchor20"), "488b05b15c1f09"),
    (pe_sym("Row181EffectsProcessingReadsAnchor21"), "488b05f35b1f09"),
)
_RETIREMENTS = (
    # Silhouette is retired only by the quiescent globals reset.
    (pe_sym("Row181EffectsRetirementsAnchor22"), "488905bd1ace05", _SILHOUETTE_RETIRE, 0, "0f87"),
    # Skinning retires after stock child cleanup at the last descriptor clear.
    (pe_sym("Row181EffectsRetirementsAnchor23"), "48c705c909570500000000", _SKINNING_RETIRE, 4, "0f85"),
)


class _Thunk:
    def __init__(self, base):
        self.base = base
        self.code = bytearray()
        self.labels = {}
        self.branches = []

    def emit(self, encoded):
        self.code.extend(bytes.fromhex(encoded))

    def relative(self, opcode, target, immediate=b""):
        self.emit(opcode)
        at = len(self.code)
        self.code.extend(b"\0" * 4 + immediate)
        self.branches.append((at, len(self.code), target))

    def label(self, name):
        self.labels[name] = self.base + len(self.code)

    def finish(self):
        for at, end, target in self.branches:
            address = self.labels[target] if isinstance(target, str) else target
            struct.pack_into("<i", self.code, at, address - self.base - end)
        return self.code

    def replay(self, site, original, immediate_size=0):
        data = bytes.fromhex(original)
        disp_index = len(data) - immediate_size - 4
        displacement, = struct.unpack_from("<i", data, disp_index)
        self.relative(
            data[:disp_index].hex(), site + len(data) + displacement, data[disp_index + 4:]
        )


def install_row181_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append effect thunks and install each byte-checked PE jump."""
    for rva, original in (
        *((site, expected) for site, expected, _, _ in _LOOKUPS),
        _WARMUP, _SILHOUETTE_READ, *_SKINNING_READS, *_PROCESSING_READS,
        *((site, expected) for site, expected, _, _, _ in _RETIREMENTS),
        (pe_sym("Row181EffectsRow181EffectsAnchor25"), "488d1dc25d9f07"),  # selector DL is live here
        (pe_sym("Row181EffectsRow181EffectsAnchor26"), "e83f0a00fc"),  # suffix with the original canary address in RBX
        (pe_sym("Row181EffectsRow181EffectsAnchor27"), "48833d990af40300"),  # live flags at the silhouette read
        (pe_sym("Row181EffectsRow181EffectsAnchor28"), "e8d969e0fc"),  # stock CPU helper before the lookup
        (pe_sym("Row181EffectsRow181EffectsAnchor29"), "48b80300000034000000"),  # first independent buffer inputs
        (pe_sym("ped_skin_processing_lookup_resume_stores_ax"), "bf5cec20bc668905f0859e09"),  # key, then final semantic AX store
    ):
        expected = bytes.fromhex(original)
        if read_bytes(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected row 181 effect instructions at {rva:#x}")

    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def begin():
        return _Thunk(scene_code_rva + len(scene_code))

    def commit(site, original, thunk):
        code = thunk.finish()
        app_retarget(site, original, thunk.base, b"\xe9")
        scene_code.extend(code)

    def call_with_image(thunk, export):
        thunk.code.extend(_SAVE)
        thunk.relative("488d3d", 0)
        thunk.emit("c5f877")  # vzeroupper after saving AVX halves
        thunk.relative("ff15", iat[export])

    def conditional_call(site, original, export, rejoin=None, live_out=None):
        thunk = begin()
        call_with_image(thunk, export)
        thunk.emit("85c0")
        thunk.relative("0f84", "stock")
        if rejoin is not None:
            thunk.emit("83f801")
            thunk.relative("0f85", "invalid")
            thunk.code.extend(_RESTORE)
            if live_out is not None:
                opcode, address = live_out
                thunk.relative(opcode, address)
            thunk.relative("e9", rejoin)
            thunk.label("invalid")
        thunk.code.extend(_RESTORE)
        thunk.emit("0f0b")
        thunk.label("stock")
        thunk.code.extend(_RESTORE)
        thunk.replay(site, original)
        thunk.relative("e9", site + len(bytes.fromhex(original)))
        commit(site, original, thunk)

    for site, original, export, rejoin in _LOOKUPS:
        live_out = None
        if export == _SILHOUETTE:
            # The original instruction at 0699CC77 publishes selector DL.
            live_out = ("8a15", sym("Row181EffectsLiveOutGlobal32"))
        elif export == _PROCESSING:
            # 02992519 still stores AX, the result of the skipped final
            # class-1 semantic lookup. Reload it from the owner's PE cell.
            live_out = ("668b05", sym("Row181EffectsLiveOutGlobal33"))
        conditional_call(site, original, export, rejoin, live_out)
    conditional_call(*_WARMUP, _SILHOUETTE_WARMUP, sym("Row181EffectsRow181EffectsSite24"), ("488b1d", sym("Row179SweepCanary")))
    conditional_call(*_SILHOUETTE_READ, _SILHOUETTE_NATIVE)

    for sites, flag in ((_SKINNING_READS, _SKINNING_NATIVE),
                        (_PROCESSING_READS, _PROCESSING_NATIVE)):
        for site, original in sites:
            thunk = begin()
            # Leave the red zone intact and preserve flags and the scratch GPR.
            thunk.emit("488d6424809c4153")
            thunk.relative("4c8b1d", iat[flag])
            thunk.emit("41803b00")
            thunk.relative("0f84", "stock")
            thunk.emit("415b9d488da424800000000f0b")
            thunk.label("stock")
            thunk.emit("415b9d488da42480000000")
            thunk.replay(site, original)
            thunk.relative("e9", site + 7)
            commit(site, original, thunk)

    for site, original, export, immediate_size, reject in _RETIREMENTS:
        thunk = begin()
        call_with_image(thunk, export)
        thunk.emit("83f801")
        thunk.relative(reject, "invalid")
        thunk.code.extend(_RESTORE)
        thunk.replay(site, original, immediate_size)
        thunk.relative("e9", site + len(bytes.fromhex(original)))
        thunk.label("invalid")
        thunk.code.extend(_RESTORE)
        thunk.emit("0f0b")
        commit(site, original, thunk)
