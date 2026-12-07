"""Read-only C28 record preflight. There is intentionally no install function.

Replacing just the factory / encoder loses bank and command-reader semantics.
Keep this independent of installer order: validate candidate bytes, report
incumbent guards, and refuse unknown producer/encoder versions.
"""

from enum import Enum
from installers.symbols import sym
import struct

PE_SHIFT = 0x10000

# ELF instruction windows, not authorized write ranges. 173 and 17C are
# distinct entries; the branch at 061AD144 skips 173.
WINDOWS = {
    sym("Row180C28recWindowsSite1"): 'e8a31efd02',
    sym("Row180C28recWindowsSite2"): 'e87e18cb02',
    sym("Row180C28recWindowsSite3"): 'e8bbf7fefa',
    sym("Row180C28recWindowsSite4"): '48898528afffff',
    sym("Row180C28recWindowsSite5"): '48895c08104889740818',
    sym("DefaultReadersChecksAnchor9"): '8b0d39e0d7054885c90f8436030000',
    sym("Row180C28recWindowsSite7"): '488d05553fd705',
    sym("Row180C28recWindowsSite8"): '498b743018',
    sym("Row180C28recWindowsSite9"): '490fbf7b2e4c8d0cbf',
    sym("Row180C28recWindowsSite10"): '488b7e288b7608488b7f18482bbd78ffffffc1e61448c1ef0409fe837d8000428974880c',
    sym("Row180C28recWindowsSite11"): '4883c2084289748810483b55c0',
    sym("Row180C28recWindowsSite12"): '4c8d35faafd20a',
    sym("Row180C28recWindowsSite13"): '4c89720848c7421000500000',
}
INCUMBENTS = {
    sym("DefaultReadersNonemptyAnchor6"): '488b3586025d08',  # default-texture nonempty guard
    sym("Row180C28recIncumbentsSite15"): '488b3d4f235507',  # Tail A fallback lease frontier
    sym("Row180C28recIncumbentsSite16"): '488b3d8f09d606',  # Tail A retirement
}


class IncumbentState(Enum):
    STOCK = 'stock bytes'
    DETOURED = 'relative jump (admission not established)'
    UNKNOWN = 'unrecognized bytes'


def preflight(read_rva):
    """Return incumbent states after checking every in-scope stock window."""
    for va, encoded in WINDOWS.items():
        expected = bytes.fromhex(encoded)
        if read_rva(va + PE_SHIFT, len(expected)) != expected:
            raise ValueError(f'C28 record byte mismatch at ELF {va:08X}')
    states = {}
    for va, encoded in INCUMBENTS.items():
        expected = bytes.fromhex(encoded)
        actual = read_rva(va + PE_SHIFT, len(expected))
        if actual == expected:
            states[va] = IncumbentState.STOCK
        elif len(actual) == len(expected) and actual[0] == 0xE9:
            states[va] = IncumbentState.DETOURED
        else:
            states[va] = IncumbentState.UNKNOWN
    return states


def relative_target(va, original):
    """Decode only evidence windows whose displacement ends the instruction."""
    return va + len(original) + struct.unpack('<i', original[-4:])[0]
