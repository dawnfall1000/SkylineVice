"""CPU FXDB table promotion, shared intern entries and typed reader gates."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

P = b"skylinevice_row180_passtables_"
# Native owner of BindRenderConfigurationToContext 0197A7F0 (startup_config_bind.rs):
# (image, saved-register block) -> 0 stock replay, 1 native (ret), else focused UD2.
BIND_EXPORT = b"skylinevice_render_config_bind"
EXPORTS = (*(P + x for x in (b"declare", b"load", b"intern", b"is_effect", b"is_config")), BIND_EXPORT)

# Preserve the existing SR declaration, load and callsite guards. The first
# two IAT slots take an adapter that first calls the existing Rust owner and
# upgrades exclusively its validated result; the old guard still catches the
# old object if upgrading failed.
def passtables_recipe_iat(export_iat_rva):
    p = b"skylinevice_row180_recipe_effect_"
    aliases = {p + b"declare": EXPORTS[0], p + b"load": EXPORTS[1]}
    return lambda name: export_iat_rva(aliases.get(name, name))


COLOR_ADMIT = b'skylinevice_color_picker_admit'
INTERN = (0x025263C0, 0x0252DC90)
BIND = 0x0197A7F0
APPEND = 0x08541150
COLOR = 0x02F31FDF
SR_BIND_INPUT = 0x06334519
SR_EFFECT_CELL = 0x0B3F4650
# Exact data xrefs outside the startup function. Save the original load result
# into the guest register once (not classify one pointer and replay with another).
SR_EFFECT_READS = {
    0x00921A79: ('488b05d02bad0a', '40'),
    0x00922659: ('488b05f01fad0a', '40'),
    0x009229CE: ('488b157b1cad0a', '30'),
    0x00923261: ('488b05e813ad0a', '40'),
    0x0092355F: ('488b05ea10ad0a', '40'),
    0x06333CF4: ('488b0555090c05', '40'),
    0x063342F5: ('488b0d54030c05', '38'),
    0x063344F9: ('488b0550010c05', '40'),
    0x06334A73: ('488b05d6fb0b05', '40'),
    0x06334CB8: ('488b0591f90b05', '40'),
}
WINDOWS = {
    **{site: bytes.fromhex('554889e54157') for site in INTERN},
    BIND: bytes.fromhex('554157415653'),
    APPEND: bytes.fromhex('554889e54157'),
    COLOR: bytes.fromhex('488b90700c0000'),  # rax is still the effect owner.
    SR_BIND_INPUT: bytes.fromhex('488bb8680c0000'),  # RCX is the already selected config.
    **{site: bytes.fromhex(raw) for site, (raw, _) in SR_EFFECT_READS.items()},
}
ANCHORS = {
    0x0252DCBD: bytes.fromhex('e85e0e0000'),  # shared hash of [RDI]
    0x0252EB4F: bytes.fromhex('498b5168'),    # never read native pass as that pair
    0x0197A83B: bytes.fromhex('488b4108'),    # stock config -> stock pair
    0x08541184: bytes.fromhex('488bbe980c0000'),
}


def install_row180_passtables(scene_code, scene_code_rva, export_iat_rva,
                               app_retarget, read_instructions):
    for elf, raw in (*WINDOWS.items(), *ANCHORS.items()):
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f'Unexpected row 180 pass-table bytes at ELF {elf:#010x}')
    iats = {key: export_iat_rva(name) for key, name in
            zip(('intern', 'effect', 'config', 'bind'), EXPORTS[2:], strict=True)}
    # ColorPicker's declaration load asks the native owner whether the owned effect is the
    # verified decoded pair (0 = run the stock reader on it, else keep the focused trap).
    iats['color'] = export_iat_rva(COLOR_ADMIT)
    emitted, patches = bytearray(), []
    for site, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(emitted)
        t = _Thunk(base, _pe(site), raw.hex(), iats)
        if site in SR_EFFECT_READS:
            t.rel('488b35', _pe(SR_EFFECT_CELL))
            t.emit('4c8b9c2400020000498973' + SR_EFFECT_READS[site][1])
            t.emit('4885f6')
            t.rel('0f84', 'stock')
            t.image()
            t.call('effect')
            t.emit('85c0')
            t.rel('0f85', 'reject')
            t.at('stock')
            t.restore()
            t.resume()
            emitted.extend(t.finish())
            patches.append((_pe(site), raw.hex(), base, b'\xe9'))
            continue
        if site in INTERN:
            t.emit('4889fe')      # guest RDI (input key) -> RSI
            key = 'intern'
        elif site == BIND:
            # The shared native bind needs all six stock arguments: hand it the
            # saved-register block ([rsp+0x200] after _SAVE) instead of RCX alone.
            t.emit('488bb42400020000')  # mov rsi, [rsp+0x200]
            t.image()
            t.call('bind')
            t.emit('83f801')
            t.rel('0f84', 'native')
            t.emit('85c0')
            t.rel('0f85', 'reject')
            t.restore()
            t.replay()
            t.at('native')
            t.restore()
            t.emit('c3')          # 0197A7F0 returns nothing its callers read
            emitted.extend(t.finish())
            patches.append((_pe(site), raw.hex(), base, b'\xe9'))
            continue
        elif site == SR_BIND_INPUT:
            t.emit('4889ce')      # guest RCX (record) -> RSI
            key = 'config'
        else:
            if site == COLOR:
                t.emit('4889c6')  # guest RAX (effect) -> RSI
            key = 'color' if site == COLOR else 'effect'  # APPEND already has the effect in RSI
        t.image()
        t.call(key)
        if site in INTERN:
            t.emit('4885c0')
            t.rel('0f84', 'stock')
            t.emit('4883f801')
            t.rel('0f84', 'reject')
            t.keep_result()
            t.restore()
            t.emit('c3')
            t.at('stock')
        else:
            t.emit('85c0')
            t.rel('0f85', 'reject')
        t.restore()
        t.replay()
        emitted.extend(t.finish())
        if site == COLOR:
            # Terminal guard marker: a debugger that blindly advances past UD2
            # must not execute the adjacent SR bind thunk with ColorPicker's live-ins.
            emitted.extend(b'\xeb\xfc')  # JMP back to the just-emitted UD2
        patches.append((_pe(site), raw.hex(), base, b'\xe9'))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(emitted)
