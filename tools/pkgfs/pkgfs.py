"""Read an existing Rust-generated SVIDX001 sidecar; no extraction required.

The index, reads and cache are implemented with Python's stdlib. Compressed
blocks need a decoder callback, e.g. ``native_kraken(path_to_sv_pkgfs_dll)``.
"""
from collections import OrderedDict
from dataclasses import dataclass
import ctypes
import hashlib
import mmap
import os
import struct
import threading

DIRECTORY, CNT, ENCRYPTED = 1, 2, 4
HEADER = struct.Struct('<8sQQ32sQIII')
BLOCK = struct.Struct('<QQIIII')
ENTRY = struct.Struct('<QQIII')


@dataclass(frozen=True)
class Stat:
    size: int
    attributes: int
    mode: int


def native_kraken(library):
    """Use only the in-process block codec; Python owns package/index handles."""
    lib = ctypes.CDLL(os.path.abspath(library))
    decode = lib.svpkg_decode_kraken
    decode.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint32,
                       ctypes.c_uint32, ctypes.c_void_p, ctypes.c_size_t]
    decode.restype = ctypes.c_int32

    def decompress(data, flags, split, size):
        dst = ctypes.create_string_buffer(size)
        status = decode(data, len(data), flags, split, dst, size)
        if status != 0:
            raise ValueError(f'Kraken decode failed: {status}')
        return dst.raw

    return decompress


class Package:
    def __init__(self, package, index=None, *, decode=None):
        self._file = open(package, 'rb', buffering=0)
        self._index = None
        self._lock = threading.RLock()
        self._cache = OrderedDict()
        self._decode = decode
        try:
            if index is None:
                index = os.fsdecode(package) + '.svidx'
            with open(index, 'rb') as index_file:
                if not HEADER.size <= os.fstat(index_file.fileno()).st_size <= 512 << 20:
                    raise ValueError('invalid sidecar size')
                self._index = mmap.mmap(index_file.fileno(), 0, access=mmap.ACCESS_READ)
            self._read_index()
        except BaseException:
            self.close()
            raise

    def _read_index(self):
        idx = self._map()
        stat = os.fstat(self._file.fileno())
        magic, size, mtime, sha, self._step, outer, blocks, count = HEADER.unpack_from(idx)
        header = self._file.read(0x10000)
        if (magic != b'SVIDX001' or len(header) != 0x10000 or
            (size, mtime, sha) != (stat.st_size, stat.st_mtime_ns, hashlib.sha256(header).digest())):
            raise ValueError('stale or invalid sidecar; rebuild with pkgfs --index')
        step = self._step
        if not (4096 <= step <= 1 << 20 and step & (step - 1) == 0 and outer and blocks and count <= 1000000):
            raise ValueError('invalid sidecar layout')
        pos = HEADER.size

        def text():
            nonlocal pos
            length, = struct.unpack_from('<I', idx, pos)
            pos += 4
            if length > 8192 or pos + length > len(idx):
                raise ValueError('invalid sidecar string')
            text = idx[pos:pos + length].decode('utf-8')
            pos += length
            return text

        self.content_id = text()
        self._outer_at = pos
        self._block_at = pos + outer * 8
        self._blocks = blocks
        self._outer_count = outer
        pos = self._block_at + blocks * BLOCK.size
        if pos + count * (ENTRY.size + 4) > len(idx):
            raise ValueError('truncated sidecar tables')
        last = self._block(blocks - 1)
        mount = last[0] + last[2]
        entries = self._entries = {}
        for _ in range(count):
            path = text()
            length, offset, attrs, mode, kind = ENTRY.unpack_from(idx, pos)
            pos += ENTRY.size
            if path and (any(c in path for c in '\\:\x00') or any(p in ('', '.', '..') for p in path.split('/'))):
                raise ValueError('invalid sidecar path')
            if (path in entries or kind not in (0, 1, 2) or
                (kind == 0 and (attrs != DIRECTORY or length or offset)) or
                (kind == 1 and (attrs not in (CNT, CNT | ENCRYPTED) or offset + length > size)) or
                (kind == 2 and (attrs or offset + length > mount))):
                raise ValueError('invalid sidecar entry')
            entries[path] = Stat(length, attrs, mode), offset, kind
        if pos != len(idx) or '' not in entries or entries[''][2] != 0:
            raise ValueError('invalid sidecar root or length')
        for path in entries:
            if path and (path.rpartition('/')[0] not in entries or entries[path.rpartition('/')[0]][2] != 0):
                raise ValueError('invalid parent path')
        self._size = size

    def close(self):
        with self._lock:
            if self._index is not None:
                self._index.close()
                self._index = None
            self._file.close()
            self._cache.clear()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def stat(self, path):
        return self._entries[path][0]

    def list_dir(self, path=''):
        if not self.stat(path).attributes & DIRECTORY:
            raise NotADirectoryError(path)
        prefix = path + '/' if path else ''
        return [(p, self.stat(p)) for p in sorted(self._entries)
                if p and p.startswith(prefix) and '/' not in p[len(prefix):]]

    def _at(self, off, count):
        self._file.seek(off)
        out = self._file.read(count)
        if len(out) != count:
            raise EOFError('short physical package read')
        return out

    def _map(self):
        if self._index is None:
            raise ValueError('package is closed')
        return self._index

    def _block(self, index):
        return BLOCK.unpack_from(self._map(), self._block_at + index * BLOCK.size)

    def _outer(self, off, count):
        step = self._step
        out = bytearray()
        if off + count > self._outer_count * step:
            raise ValueError('invalid outer span')
        while count:
            block, within = divmod(off, step)
            base, = struct.unpack_from('<Q', self._map(), self._outer_at + block * 8)
            n = min(count, step - within)
            if base + within + n > self._size:
                raise ValueError('invalid physical span')
            out.extend(self._at(base + within, n))
            off += n
            count -= n
        return out

    def read(self, path, offset, length):
        if offset < 0 or length < 0:
            raise ValueError('negative offset or length')
        stat, base, kind = self._entries[path]
        if kind == 0:
            raise IsADirectoryError(path)
        if stat.attributes & ENCRYPTED:
            raise PermissionError(f'encrypted CNT entry: {path}')
        length = min(length, max(0, stat.size - offset))
        if not length:
            return b''
        with self._lock:
            pos = base + offset
            if kind == 1:
                return self._at(pos, length)
            lo, hi = 0, self._blocks
            while lo < hi:
                mid = (lo + hi) // 2
                logical, _, size, *_ = self._block(mid)
                if logical + size <= pos:
                    lo = mid + 1
                else:
                    hi = mid
            out = bytearray()
            while length:
                if lo >= self._blocks:
                    raise ValueError('missing logical block')
                logical, physical, size, stored, split, flags = self._block(lo)
                if not (0 <= pos - logical < size <= 0x40000 and stored <= 0x40000):
                    raise ValueError('invalid logical block')
                within = pos - logical
                n = min(length, size - within)
                if not stored:
                    out.extend(bytes(n))
                elif size == stored:
                    out.extend(self._outer(physical + within, n))
                else:
                    data = self._cache.get(lo)
                    if data is None:
                        if self._decode is None:
                            raise NotImplementedError('compressed range needs a Kraken decoder callback')
                        data = self._decode(bytes(self._outer(physical, stored)), flags, split, size)
                        if len(data) != size:
                            raise ValueError('incorrect decoded block size')
                        self._cache[lo] = data
                        if len(self._cache) > 8:
                            self._cache.popitem(last=False)
                    else:
                        self._cache.move_to_end(lo)
                    out.extend(data[within:within + n])
                pos += n
                length -= n
                lo += 1
            return bytes(out)
