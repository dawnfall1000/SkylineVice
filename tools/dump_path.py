"""Local title-data paths. Import from scripts after adding the tools dir to sys.path.

SKYLINEVICE_DUMP names an extracted dump folder or a PS5 game package (*.pkg, read in place
through tools/pkgfs/pkgfs.py; nothing is extracted). dump_path()/shaders_rpf() return a
pathlib.Path for folders and a read-only PackageMember for packages; both support .open('rb'),
.read_bytes(), .stat().st_size, .is_file() and .exists(). Use map_readonly() instead of
mmap.mmap(f.fileno(), ...), and open_dump()/read_range() for positional reads.

CLI (for PowerShell/bash callers):
    py -3 tools/dump_path.py [--dump D] kind                 -> "dir" or "pkg"
    py -3 tools/dump_path.py [--dump D] stat REL             -> "<size> <file|dir>" (exit 1 if missing)
    py -3 tools/dump_path.py [--dump D] ls [REL]             -> one "<name>[/]" per line
    py -3 tools/dump_path.py [--dump D] cat REL [--offset N] [--length N] [--out FILE]
"""

import argparse
import contextlib
import io
import mmap
import os
import sys
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent / 'pkgfs'))


class DumpNotConfigured(ValueError):
    pass


def is_package(root):
    root = Path(root)
    return root.is_file() or root.suffix.lower() == '.pkg'


_packages = {}


def open_package(path):
    key = os.path.abspath(path)
    if key not in _packages:
        import pkgfs
        _packages[key] = pkgfs.Package(path)
    return _packages[key]


class MemberFile(io.RawIOBase):
    """Seekable read-only file over a package member; pread() is positional."""

    def __init__(self, member):
        self.member, self.pos, self.size = member, 0, member.size

    def readable(self):
        return True

    def seekable(self):
        return True

    def readinto(self, buf):
        data = self.pread(self.pos, len(buf))
        buf[:len(data)] = data
        self.pos += len(data)
        return len(data)

    def pread(self, offset, length):
        length = max(0, min(length, self.size - offset))
        return self.member.package.read(self.member.member, offset, length) if length else b''

    def seek(self, offset, whence=0):
        self.pos = (offset, self.pos + offset, self.size + offset)[whence]
        if self.pos < 0:
            raise ValueError('negative seek position')
        return self.pos

    def tell(self):
        return self.pos

    @property
    def name(self):
        return str(self.member)


class PackageMember:
    """pathlib-like read-only handle of `member` inside an opened package."""

    def __init__(self, package, member):
        self.package, self.member = package, member.replace('\\', '/').strip('/')

    def __str__(self):
        return f"{self.package.path}!/{self.member}"

    __repr__ = __str__

    def __truediv__(self, other):
        return PackageMember(self.package, f"{self.member}/{other}".strip('/'))

    @property
    def name(self):
        return self.member.rsplit('/', 1)[-1]

    def _stat(self):
        return self.package.stat(self.member)

    @property
    def size(self):
        st = self._stat()
        if st is None:
            raise FileNotFoundError(str(self))
        return st[0]

    def exists(self):
        return self._stat() is not None

    def is_file(self):
        st = self._stat()
        return st is not None and not st[1]

    def is_dir(self):
        st = self._stat()
        return st is not None and st[1]

    def stat(self):
        st = self._stat()
        if st is None:
            raise FileNotFoundError(str(self))
        return SimpleNamespace(st_size=st[0], st_mode=0o40555 if st[1] else 0o100444)

    def iterdir(self):
        for name, _ in self.package.list(self.member):
            yield self / name

    def open(self, mode='rb'):
        if mode != 'rb':
            raise ValueError(f"package members are read-only binary ({mode!r})")
        if not self.is_file():
            raise FileNotFoundError(str(self))
        return io.BufferedReader(MemberFile(self), buffer_size=1 << 20)

    def read_bytes(self):
        return self.package.read(self.member, 0, self.size)


def dump_root():
    if root := os.environ.get("SKYLINEVICE_DUMP"):
        return Path(root)
    raise DumpNotConfigured("set SKYLINEVICE_DUMP to the extracted PS5 dump root or the game .pkg")


def dump_path(relative, root=None):
    root = Path(root) if root is not None else dump_root()
    if is_package(root):
        return PackageMember(open_package(root), str(relative))
    return root / relative


def open_dump(relative, root=None):
    """Binary file object for a dump member (folder or package)."""
    return dump_path(relative, root).open('rb')


def read_range(path, offset, length):
    """Exactly `length` bytes at `offset` of a Path or PackageMember (no full-file load)."""
    if isinstance(path, PackageMember):
        data = path.package.read(path.member, offset, length)
    else:
        with open(path, 'rb') as f:
            f.seek(offset)
            data = f.read(length)
    if len(data) != length:
        raise EOFError(f"{path}: short read at {offset:#x}")
    return data


@contextlib.contextmanager
def map_readonly(path):
    """Read-only buffer of a whole file: an mmap for host files; package members are read
    into memory (packages have no host file to map)."""
    if isinstance(path, PackageMember):
        yield path.read_bytes()
        return
    with open(path, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        yield data


def shaders_rpf():
    if archive := os.environ.get("SKYLINEVICE_SHADERS_RPF"):
        return Path(archive)
    return dump_path("shaders.rpf")


def shader_argument(parser: argparse.ArgumentParser, override):
    if override is not None:
        return override
    try:
        return shaders_rpf()
    except DumpNotConfigured as exc:
        parser.error(str(exc))


def optional_shaders_rpf():
    try:
        return shaders_rpf()
    except DumpNotConfigured as exc:
        print(f"skipped retail shader fixture: {exc} (or set SKYLINEVICE_SHADERS_RPF)")
        return None


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--dump', type=Path, help='dump folder or .pkg (default: SKYLINEVICE_DUMP)')
    sub = ap.add_subparsers(dest='cmd', required=True)
    sub.add_parser('kind')
    sub.add_parser('stat').add_argument('rel')
    sub.add_parser('ls').add_argument('rel', nargs='?', default='')
    cat = sub.add_parser('cat')
    cat.add_argument('rel')
    cat.add_argument('--offset', type=lambda v: int(v, 0), default=0)
    cat.add_argument('--length', type=lambda v: int(v, 0))
    cat.add_argument('--out', type=Path)
    args = ap.parse_args(argv)
    try:
        root = args.dump or dump_root()
    except DumpNotConfigured as exc:
        ap.error(str(exc))
    if args.cmd == 'kind':
        print('pkg' if is_package(root) else 'dir')
        return 0
    path = dump_path(args.rel, root)
    if args.cmd == 'stat':
        if not path.exists():
            print(f"missing {path}", file=sys.stderr)
            return 1
        print(path.stat().st_size if path.is_file() else 0, 'file' if path.is_file() else 'dir')
    elif args.cmd == 'ls':
        for entry in sorted(path.iterdir(), key=lambda p: p.name):
            print(entry.name + ('/' if entry.is_dir() else ''))
    else:
        size = path.stat().st_size
        length = size - args.offset if args.length is None else args.length
        out = open(args.out, 'wb') if args.out else sys.stdout.buffer
        try:
            with path.open('rb') as f:
                f.seek(args.offset)
                while length > 0:
                    chunk = f.read(min(length, 1 << 24))
                    if not chunk:
                        break
                    out.write(chunk)
                    length -= len(chunk)
        finally:
            if args.out:
                out.close()
    return 0


if __name__ == '__main__':
    sys.exit(main())
