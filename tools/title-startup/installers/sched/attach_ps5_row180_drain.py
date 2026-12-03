"""Read-only attach preflight for the row-180 streaming drain.

The drain still owns real CPU streaming work. No drain detour, bridge import,
console registration emulation, or replacement Vulkan operation is installed.
All addresses below are ELF VAs; the callback receives PE RVAs.
"""

PE_SHIFT = 0x10000
WINDOWS = {
    0x064D31B7: 'bf02000000c7056eba6f040100000066c70569ba6f040200',
    0x064D31CF: 'e8cce2cffb',                 # drain(2), stock return 064D31D4
    0x064D31D4: '833d59ba6f0401750a',
    0x064D31F5: 'e866e174fc',                 # resolve the original class-zero token
    0x021D14A0: '554889e54157',
    0x021D14FE: '833d2fd79f08010f8558010000', # filtered vs aggregate drain
    0x021D156A: 'e871701901',                 # category match: propagate dependencies
    0x021D15D8: 'e8c37caafe',                 # pump/status maintenance
    0x021D15EB: 'e84039fffe',                 # process queued completions
    0x021D1971: '6601c10f84c0000000',         # sum selected category counters
    0x011C4F59: '80be89690100000f8445810000', # owner mode, not a PC platform gate
    0x011C508B: '49879c2448680100',           # detach pending completion list
    0x011CBF28: 'e83383ffff',
    0x011C43F5: 'e9166be000',                 # tail into data-selected file/asset work
    0x01FCB3A0: 'e82bcf1afe',
    0x00179785: 'e8762d0d04',
    0x0424EDFA: 'e8c14d33fd',
    0x01584646: 'e835818704',
    0x05DFD925: 'e826120000',
    0x05DFEDE4: 'e8c766b6fb',
    0x019654D4: '488b35b54c360c4885f60f8430050000', # copied engine state must exist
    0x01965527: 'e824eaffff',
    0x01963F7B: '80bf14070000010f859c080000', # copied state +714 must equal 1
    0x01964DF3: 'e838880000',                 # camera constant binding (separately guarded)
    0x01964ED6: 'e8a52289ff',                 # renderer rollover
    0x011F7255: 'e886b5e2fe',                 # process deferred renderer operations
    0x00022DE7: '4585db0f8474eb0000',         # zero normalized count skips decoder
    0x00023A75: 'e8c6d8fdff',                 # console toolkit program bank
    0x0000135B: '803d410b7c0e007404',         # initialized-bank fast path
    0x00001F76: 'e8156ff60885c00f85e1f3ffff', # unavailable debug owner skips registrations
    0x000B48FA: '3d0100f0ff7215',             # DCB submit span-size check
    0x08524E48: '3d0100f0ff7231',             # ACB submit span-size check
    0x011C2FC3: 'e8c8693000',                 # existing structured-buffer family
    0x03005990: 'e83b63bcfe',                 # existing texture backing family
}


def preflight_row180_drain(read_rva):
    """Reject wrong-build or overwritten anchors without patching anything.

    Call before shared renderer/primitive installers: this checks stock
    evidence, not the admission behavior of unrelated native owners.
    """
    for va, hex_bytes in WINDOWS.items():
        expected = bytes.fromhex(hex_bytes)
        actual = read_rva(va + PE_SHIFT, len(expected))
        if actual != expected:
            raise ValueError(f'Row 180 drain anchor {va:08X}: {actual.hex()} != {hex_bytes}')
    return len(WINDOWS)
