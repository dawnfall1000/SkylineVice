"""Byte audit for the stock row 180 settings dispatch; no runtime detours."""

from installers.symbols import sym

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


def install_row180_p1_settings(scene_code, scene_rva, retarget, read_bytes, *, enable=False):
    """Keep the caller's byte audit, but leave the dispatch and its failures stock."""
    if not enable:
        return
    for va, hex_original in (ANCHORS | CUTS).items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(va+PE_BIAS, len(expected)) != expected:
            raise ValueError(f'Unexpected row 180 settings bytes at ELF {va:#010x}')

    # 064D6966 is an app-settings virtual lookup. 064D92C7 moves its
    # result into the stock size calculation. Neither detour served native
    # state or guarded a console dereference. Leave both windows untouched.
