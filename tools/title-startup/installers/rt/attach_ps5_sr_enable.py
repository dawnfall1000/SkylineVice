"""SR master-enable option (ELF VAs; PE RVA = VA + 0x10000).

`byte_B3F3DD4` is the title's only SR master enable. It is written once, by the
hard-coded `mov word [B3F3DD4], 0x0101` at ELF 063254DF inside
DeclareRetailSrDenoisingEffects (06325480). The immediate's low byte at ELF
063254E6 is the whole option: 01 keeps stock behaviour (SR on), 00 makes every
SR entry point and the resource creator sub_63263F0 skip (B3F3DD5 stays 1).

The option is published by arena-host/src/startup_sr_enable.rs
(SR_ENABLED_DEFAULT, default off for the menu milestone) and read here, with an
attach-time override from SKYLINEVICE_SR_ENABLED or the `enabled` argument.

The eight InternRenderConfigurationAlternateEntry calls (06325B62..06325CF1)
are reached whatever the byte says, so the eight SR recipe guards plus the
denoise-upscale frame gate (attach_ps5_row180_sr_tracing, or the integrated
intern_alt/passtables owners) are needed in BOTH modes; this installer only
owns the byte. Option ON = stock byte, nothing written (the guards give the
alternative path); option OFF = the one byte patched.

An optional companion turns the independent indirect-diffuse master enable
(byte_B3EFE0C, hard-coded 0x0101 at ELF 062FE613) off with the same kind of
one-byte patch. Default: leave it stock. See target/handoff-sr-enable.md.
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

import os
import re
from installers.symbols import sym
import struct
from hashlib import sha256
from pathlib import Path

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_sr_tracing import EXPORTS as SR_TRACING_EXPORTS, install_row180_sr_tracing

# No guest-visible exports of its own: the option is a build-time byte.
EXPORTS = ()
SR_TRACING_ARENA_EXPORTS = SR_TRACING_EXPORTS

RUST_SOURCE = _SV_ROOT / "crates/skylinevice-arena-host/src/vkcore/startup_sr_enable.rs"
ENV = 'SKYLINEVICE_SR_ENABLED'
ENV_INDIRECT_DIFFUSE = 'SKYLINEVICE_INDIRECT_DIFFUSE_ENABLED'


class Master:
    """One `mov word [rip+disp32], 0x0101` master-enable store."""

    def __init__(self, name, insn, cell, raw_tail):
        self.name, self.insn, self.cell = name, insn, cell
        self.imm = insn + 7                    # low byte: the enable
        self.raw = bytes.fromhex(raw_tail)     # the whole 9-byte instruction

    @property
    def span(self):
        return self.insn, self.insn + len(self.raw)


# 66 C7 05 <disp32> <imm16>; next IP is insn + 9.
SR = Master('SR (byte_B3F3DD4)', sym("SrEnableSrSite1"), sym("SrEnableSrGlobal2"), '66c705ece80c050101')
INDIRECT_DIFFUSE = Master('indirect diffuse (byte_B3EFE0C)', sym("SrEnableIndirectDiffuseSite3"), sym("SrEnableIndirectDiffuseGlobal4"), '66c705f0170f050101')
# Following instruction (byte-checked as part of the exact preflight).
CONTEXT = {
    SR.insn + 9: bytes.fromhex('c605e7e80c0501'),               # mov byte [B3F3DD6], 1
    INDIRECT_DIFFUSE.insn + 9: bytes.fromhex('c605eb170f0501'),  # mov byte [B3EFE0E], 1
    # Creator gate that makes DD4=0 a clean early return: cmp byte [B3F3DD4],1; jz +0x1f
    sym("SrEnableContextSite5"): bytes.fromhex('803db1d90c0501741f'),
}


def rust_default(source=RUST_SOURCE):
    text = Path(source).read_text(encoding='utf-8')
    found = re.findall(r'pub\(crate\) const SR_ENABLED_DEFAULT: bool = (true|false);', text)
    if len(found) != 1:
        raise ValueError(f'{source}: expected exactly one SR_ENABLED_DEFAULT')
    return found[0] == 'true'


def parse_bool(value, name):
    v = value.strip().lower()
    if v in ('1', 'true', 'on', 'yes'):
        return True
    if v in ('0', 'false', 'off', 'no'):
        return False
    raise ValueError(f'{name}: unrecognised value {value!r}')


def sr_option(environ=None, source=RUST_SOURCE):
    environ = os.environ if environ is None else environ
    value = environ.get(ENV, '').strip()
    return parse_bool(value, ENV) if value else rust_default(source)


def indirect_diffuse_option(environ=None):
    """None = leave the stock byte (default); False = patch it off."""
    environ = os.environ if environ is None else environ
    value = environ.get(ENV_INDIRECT_DIFFUSE, '').strip()
    return parse_bool(value, ENV_INDIRECT_DIFFUSE) if value else None


def immediate(enabled):
    return 0x01 if enabled else 0x00


def preflight(read):
    """Exact original-byte checks; returns {site: bytes} actually observed."""
    seen = {}
    for m in (SR, INDIRECT_DIFFUSE):
        raw = read(_pe(m.insn), len(m.raw))
        if raw != m.raw:
            raise ValueError(f'Unexpected {m.name} master-enable bytes at ELF {m.insn:#010x}: {raw.hex()}')
        disp, = struct.unpack_from('<i', raw, 3)
        if m.insn + 9 + disp != m.cell:
            raise ValueError(f'{m.name} master-enable cell moved')
        seen[m.insn] = raw
    for site, want in CONTEXT.items():
        got = read(_pe(site), len(want))
        if got != want:
            raise ValueError(f'Unexpected SR enable context at ELF {site:#010x}: {got.hex()}')
        seen[site] = got
    # The creator's gate must test the same cell.
    disp, = struct.unpack_from('<i', CONTEXT[sym("SrEnableContextSite5")], 2)
    if sym("SrEnableContextSite5") + 7 + disp != SR.cell:
        raise ValueError('SR creator gate tests another cell')
    return seen


def _patch(replace, m, enabled):
    raw = bytearray(m.raw)
    raw[7] = immediate(enabled)
    start, end = m.span
    replace(_pe(start), _pe(end), sha256(m.raw).hexdigest(), bytes(raw))


def install_sr_enable(read_instructions, replace_instructions, enabled=None, indirect_diffuse=None):
    """Byte-check, then (option OFF) patch the one SR master-enable byte.

    `replace_instructions(start, end, sha256_hex, code)` is attach's checked
    span writer (digest of the whole original 9-byte instruction). Nothing is
    written unless every window verifies. The SR recipe guards are NOT
    installed here: the eight interns (06325B62..06325CF1) are reached whatever
    the byte says, so their owner must be installed in BOTH modes by whoever
    owns the render-config interner (attach_ps5_row180_sr_tracing or the
    intern_alt/passtables set). Install this after them; no installer
    byte-checks the 063254DF span or 062FE613.
    """
    enabled = sr_option() if enabled is None else bool(enabled)
    if indirect_diffuse is None:
        indirect_diffuse = indirect_diffuse_option()
    preflight(read_instructions)
    if not enabled:
        _patch(replace_instructions, SR, False)
    if indirect_diffuse is False:
        _patch(replace_instructions, INDIRECT_DIFFUSE, False)
    return {'sr_enabled': enabled, 'indirect_diffuse': 'stock' if indirect_diffuse is None else indirect_diffuse,
            'sr_byte_pe_rva': _pe(SR.imm), 'sr_byte': immediate(enabled)}


def install_sr_enable_with_sr_guards(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions,
                                     replace_instructions, enabled=None, indirect_diffuse=None):
    """Convenience for the r5-1a layout: SR guards (both modes), then the option."""
    preflight(read_instructions)
    install_row180_sr_tracing(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    return install_sr_enable(read_instructions, replace_instructions, enabled, indirect_diffuse)
