"""Read-only, fixed PS5 retail scene samples for native and reference comparisons."""
import argparse
import csv
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import struct
import time

# ELF VAs. The live wrapper identities differ on the two paths.
SIGNATURES = {
    0x063D4AF0: bytes.fromhex("554889e54157415641554154"),
    0x08BD3A40: bytes.fromhex("c704250000000021d48b4dc3"),
}
FRAME = 0x0E7C53BC


def sample(read):
    def one(fmt, va):
        return struct.unpack("<" + fmt, read(va, struct.calcsize("<" + fmt)))[0]

    frame = one("I", FRAME)
    stamp = time.time_ns()
    ui = one("f", 0x0AF0AD7C)
    blur = one("f", 0x0BF0D460)
    x, y = struct.unpack("<ff", read(0x0D79AE88, 8))
    selector = one("B", 0x0B9AAAF2)
    variants = read(0x0B9AAAF5, 8)
    mode = one("B", 0x0B9AAEA1)
    args = one("Q", 0x0BF6DFB0)
    view = one("Q", 0x0B9AABC8)
    recipes = struct.unpack("<240Q", read(0x0B9AAED8, 1920))
    after = one("I", FRAME)
    return dict(time_ns=stamp, frame=frame, frame_after=after, crossed_frame=int(frame != after),
                ui=ui, blur=blur, x=x, y=y, selector=selector, variants=variants.hex(),
                three_vertex_mode=mode, guest_args=int(bool(args)), guest_view=int(bool(view)),
                guest_recipes=sum(bool(p) for p in recipes))


def verify(read):
    for va, expected in SIGNATURES.items():
        if read(va, len(expected)) != expected:
            raise ValueError(f"wrong build or unloaded title at {va:08X}")


def collect(read, stream, count, interval):
    verify(read)
    writer = None
    for i in range(count):
        if i:
            time.sleep(interval)
        row = sample(read)
        if writer is None:
            writer = csv.DictWriter(stream, row.keys(), delimiter="\t", lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
        stream.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runner", choices=("native", "reference"))
    parser.add_argument("pid", type=int)
    parser.add_argument("output", type=Path)
    parser.add_argument("--count", type=int, default=300)
    parser.add_argument("--interval", type=float, default=1.0)
    args = parser.parse_args()
    if args.pid <= 0 or args.count < 1 or not 0.1 <= args.interval <= 60:
        parser.error("use a positive PID and count and a 0.1 to 60 second interval")
    k = c.WinDLL("kernel32", use_last_error=True)
    k.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
    k.OpenProcess.restype = w.HANDLE
    k.QueryFullProcessImageNameW.argtypes = [w.HANDLE, w.DWORD, w.LPWSTR, c.POINTER(w.DWORD)]
    k.ReadProcessMemory.argtypes = [w.HANDLE, c.c_void_p, c.c_void_p, c.c_size_t, c.POINTER(c.c_size_t)]
    k.CloseHandle.argtypes = [w.HANDLE]
    k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
    k.K32EnumProcessModules.argtypes = [w.HANDLE, c.POINTER(w.HMODULE), w.DWORD, c.POINTER(w.DWORD)]
    proc = k.OpenProcess(0x100000 | 0x410, False, args.pid)
    if not proc:
        raise c.WinError(c.get_last_error())
    try:
        path = c.create_unicode_buffer(32768)
        size = w.DWORD(len(path))
        if not k.QueryFullProcessImageNameW(proc, 0, path, c.byref(size)):
            raise c.WinError(c.get_last_error())
        native = args.runner == "native"
        expected = "kyty_emulator.exe" if native else "app.exe"
        if Path(path.value).name.lower() != expected:
            parser.error(f"expected {expected}")
        base = 0x900000000
        if not native:
            module = w.HMODULE()
            if not k.K32EnumProcessModules(proc, c.byref(module), c.sizeof(module), c.byref(size)) or not module.value:
                raise c.WinError(c.get_last_error())
            base = module.value + 0x10000

        def read(va, length):
            buf = c.create_string_buffer(length)
            got = c.c_size_t()
            if not k.ReadProcessMemory(proc, base + va, buf, length, c.byref(got)):
                raise c.WinError(c.get_last_error())
            if got.value != length:
                raise OSError(f"partial scene sample at {va:08X}")
            return buf.raw

        verify(read)
        with args.output.open("x", encoding="utf8", newline="") as stream:
            try:
                collect(read, stream, args.count, args.interval)
            except OSError:
                if k.WaitForSingleObject(proc, 0) != 0:
                    raise
    finally:
        k.CloseHandle(proc)


if __name__ == "__main__":
    main()
