"""Guard null settings dispatch inputs in row 180 without replacing the app."""

from installers.symbols import sym
import struct

PE_BIAS = 0x10000
CHAIN = sym("Row180P1SettingsChain")
COLD_RESULT = sym("Row180P1SettingsColdResult")
CUTS = {
    CHAIN: '4c8b7008498b06488b4050',  # holder+8, receiver->vptr, vptr+0x50
    COLD_RESULT: '4989c6e9b2d6ffff',  # R14=RAX; jmp settings+0x410 join
}
ANCHORS = {
    sym("Row180P1SettingsAnchorsSite3"): '488b05bb8b2908',          # load real holder publication
    sym("Row180P1SettingsAnchorsSite4"): 'c705558da40508000000',    # must keep original CPU count publication
    sym("Row180P1SettingsAnchorsSite5"): '488d0d4a4d85fb',          # get expected inline accessor address
    sym("Row180P1SettingsAnchorsSite6"): '4839c80f85482900004981c608080000',
    sym("Row180P1SettingsAnchorsSite7"): '4981c610040000',          # shared join; retain real size calculation
    sym("Row180P1SettingsAnchorsSite8"): '4c89f7ffd0',              # preserve original alternate call and return address
    sym("GetRetailAppSettingsStorage"): '488d8708080000c3',        # getter for the inline arm
}


def _jump(at, target):
    return b'\xe9' + struct.pack('<i', target-at-5)


def install_row180_p1_settings(scene_code, scene_rva, retarget, read_bytes, *, enable=False):
    """Only these row-local missing operands trap; non-null dispatch stays stock."""
    if not enable:
        return
    for va, hex_original in (ANCHORS | CUTS).items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(va+PE_BIAS, len(expected)) != expected:
            raise ValueError(f'Unexpected row 180 settings bytes at ELF {va:#010x}')

    # Each null stage owns a distinct UD2 PC. No flag needs preserving: the
    # original compare at 6971 and ADD at 6981 both overwrite it before any use.
    # No Win64 bridge or engine call runs under this thunk; untouched guest
    # calls retain their ABI, stack, and exact original return addresses.
    test_rax = bytes.fromhex('4885c075020f0b')
    test_r14 = bytes.fromhex('4d85f675020f0b')
    chain = (test_rax + bytes.fromhex('4c8b7008') + test_r14
             + bytes.fromhex('498b06') + test_rax
             + bytes.fromhex('488b4050') + test_rax)
    cold = test_rax + bytes.fromhex('4989c6')
    code, patches = bytearray(), []
    for va, block, continuation in ((CHAIN, chain, sym("Row180P1SettingsAnchorsSite6")),
                                    (COLD_RESULT, cold, sym("Row180P1SettingsAnchorsSite7"))):
        dst = scene_rva+len(scene_code)+len(code)
        code += block + _jump(dst+len(block), continuation+PE_BIAS)
        patches.append((va+PE_BIAS, CUTS[va], dst, b'\xe9'))
    for args in patches:
        retarget(*args)
    scene_code.extend(code)
