"""Verify the camera cache branches and their shared conditional K owner."""
import hashlib
from typing import NamedTuple

if __package__:
    from .terrain_indirection import BASE, SHIFT, STAGE
else:
    from terrain_indirection import BASE, SHIFT, STAGE


class CameraCut(NamedTuple):
    entry: int
    end: int
    stock: str
    staged: str
    site: int
    jump: bytes
    thunk: int
    size: int
    digest: str


# Body addresses are ELF VAs. Thunks are PE RVAs. Pin the entire body so
# a new branch into a cold rollover loop invalidates the corresponding cut.
CUTS = (
    CameraCut(
        0x002EB080, 0x002EBAF8,
        "bc4077ce6baba66eccb1f881e2fa3aaf180aeb7206cfafe177ab2576d25972a4",
        "2d7a5a28bb015bc7a550e527f958213beaa8579e928e1deb22ddfeb28a26da95",
        0x002EB38C, bytes.fromhex("e97049d40f9090"), 0x1003FD01, 585,
        "8000eeb3f8069bfca4f7bc0511c090e4912ce4ed16f7d9c0d7ae0f633cee229b",
    ),
    CameraCut(
        0x036640F0, 0x03664809,
        "68f1801b25d84b59e2da5d84c5b0e34f33f74faa9d8024112644b72f64031a3a",
        "bb60aa0e1ab9c88450ead89ccd148c1556a00b0c933f5ab80fc262f7378936ee",
        0x0366444C, bytes.fromhex("e9f9ba9c0c9090909090909090"), 0x1003FF4A, 785,
        "ec1576bf6f61636d1843a23f0232e419294731644c76f1b2bc0c962257e63306",
    ),
    CameraCut(
        0x0198C9D0, 0x0198D33D,
        "6606cb4ad0616868a3fda7066afe63ef9c0e1206533cb40d5995530886d03b1b",
        "bb0d9696d7bb1b896bdb1fdafad1cb643d182e8b5ba426fd34d7238f690c36e6",
        0x0198CBE8, bytes.fromhex("e96e366a0e9090"), 0x1004025B, 588,
        "6189a2902af3254819879f0842c28ee28714bdf761d5672a1e49d46453c5cbcf",
    ),
)
K_ENTRY = 0x0196D630
K_JUMP = bytes.fromhex("e9dddb6b0e90")
K_THUNK = 0x1003B212
K_CODE = bytes.fromhex("488d35e74dfcefff251988ecff")


def _matches(read, start, size, digest):
    data = read(start, size)
    return len(data) == size and hashlib.sha256(data).hexdigest() == digest


def reviewed_entries(base_hash, stage_hash, rb, rs, section_at, k_installed):
    """Credit only callers of a verified split, never a partial K owner."""
    def mapped(start, size):
        return section_at(start) == section_at(start + size - 1) == b".svtext"

    # The cache emitters call IAT RVA 0FF03B30. K loads the image base in
    # RSI and tail-jumps through IAT RVA 0FF03A38.
    if (base_hash != BASE or stage_hash != STAGE or not k_installed
            or not mapped(K_THUNK, len(K_CODE))
            or rs(K_ENTRY + SHIFT, len(K_JUMP)) != K_JUMP
            or rs(K_THUNK, len(K_CODE)) != K_CODE):
        return set()
    return {
        c.entry for c in CUTS
        if mapped(c.thunk, c.size)
        and rs(c.site + SHIFT, len(c.jump)) == c.jump
        and _matches(rb, c.entry + SHIFT, c.end - c.entry, c.stock)
        and _matches(rs, c.entry + SHIFT, c.end - c.entry, c.staged)
        and _matches(rs, c.thunk, c.size, c.digest)
    }
