"""Read-only attach preflight for the row-180 streaming drain.

The drain still owns real CPU streaming work. No drain detour, bridge import,
console registration emulation, or replacement Vulkan operation is installed.
All addresses below are ELF VAs; the callback receives PE RVAs.
"""
from installers.symbols import sym

PE_SHIFT = 0x10000
WINDOWS = {
    sym("Row180DrainWindowsSite1"): 'bf02000000c7056eba6f040100000066c70569ba6f040200',
    sym("Row180DrainWindowsSite2"): 'e8cce2cffb',                 # drain(2), stock return 064D31D4
    sym("Row180DrainWindowsSite3"): '833d59ba6f0401750a',
    sym("ResolveRetailModeTwoGeometryClassZeroBacking"): 'e866e174fc',                 # resolve the original class-zero token
    sym("Row180DrainWindowsSite5"): '554889e54157',
    sym("Row180DrainWindowsSite6"): '833d2fd79f08010f8558010000', # filtered vs aggregate drain
    sym("Row180DrainWindowsSite7"): 'e871701901',                 # category match: propagate dependencies
    sym("Row180DrainWindowsSite8"): 'e8c37caafe',                 # pump/status maintenance
    sym("Row180DrainWindowsSite9"): 'e84039fffe',                 # process queued completions
    sym("Row180DrainWindowsSite10"): '6601c10f84c0000000',         # sum selected category counters
    sym("Row180DrainWindowsSite11"): '80be89690100000f8445810000', # owner mode, not a PC platform gate
    sym("Row180DrainWindowsSite12"): '49879c2448680100',           # detach pending completion list
    sym("Row180DrainWindowsSite13"): 'e83383ffff',
    sym("Row180DrainWindowsSite14"): 'e9166be000',                 # tail into data-selected file/asset work
    sym("Row180DrainWindowsSite15"): 'e82bcf1afe',
    sym("Row180DrainWindowsSite16"): 'e8762d0d04',
    sym("Row180DrainWindowsSite17"): 'e8c14d33fd',
    sym("Row180DrainWindowsSite18"): 'e835818704',
    sym("Row180DrainWindowsSite19"): 'e826120000',
    sym("Row180DrainWindowsSite20"): 'e8c766b6fb',
    sym("MenuWitnessRow238CameraCell"): '488b35b54c360c4885f60f8430050000', # copied engine state must exist
    sym("Row180DrainWindowsSite22"): 'e824eaffff',
    sym("MenuWitnessRow238Camera714"): '80bf14070000010f859c080000', # copied state +714 must equal 1
    sym("Row180DrainWindowsSite24"): 'e838880000',                 # camera constant binding (separately guarded)
    sym("call_RolloverRendererCommandContext_CameraUpdate"): 'e8a52289ff',                 # renderer rollover
    sym("rollover_process_deferred_operations"): 'e886b5e2fe',                 # process deferred renderer operations
    sym("ReaderDeferredAnchorsAnchor9"): '4585db0f8474eb0000',         # zero normalized count skips decoder
    sym("LazyToolkitBankInitFromDeferredOps"): 'e8c6d8fdff',                 # console toolkit program bank
    sym("AgcToolkitProgramBankInitializedFastPath"): '803d410b7c0e007404',         # initialized-bank fast path
    sym("AgcToolkitDebugOwnerAvailabilityTest"): 'e8156ff60885c00f85e1f3ffff', # unavailable debug owner skips registrations
    sym("Row180DrainWindowsSite29"): '3d0100f0ff7215',             # DCB submit span-size check
    sym("Row180DrainWindowsSite30"): '3d0100f0ff7231',             # ACB submit span-size check
    sym("PostgroupSitesSitesBySinkSite34"): 'e8c8693000',                 # existing structured-buffer family
    sym("CreateRetailBackingOverStreamingPages"): 'e83b63bcfe',                 # existing texture backing family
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
