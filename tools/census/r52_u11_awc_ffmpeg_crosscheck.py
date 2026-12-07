"""Cross-check AWC Opus stems with FFmpeg's Opus decoder (the decoder behind
the pinned AJM provider) instead of the pure-Rust one in crates/sv-awc.

Walks one multichannel AWC from the local dump with the engine's framing
(0x800 pages, signed LE u16 packet lengths, zero terminator), wraps each stem's
packets into an Ogg Opus stream (pre-skip 0, mapping family 0) in a private
scratch dir, decodes with ffmpeg to s16, and prints per-stem peak / RMS /
sample counts. CPU-only; writes only under --scratch.

  py -3.12 -I tools/census/r52_u11_awc_ffmpeg_crosscheck.py \
      --archive $SKYLINEVICE_DUMP/audio_concat.rpf --offset 0xa904d80 \
      --scratch D:/SkylineVice/target/wk-r52-u11/ffx [--ffmpeg ffmpeg]
"""
import argparse, math, os, struct, subprocess, sys

PAGE = 0x800


def crc_table():
    t = []
    for i in range(256):
        r = i << 24
        for _ in range(8):
            r = ((r << 1) ^ 0x04C11DB7) if r & 0x80000000 else (r << 1)
        t.append(r & 0xFFFFFFFF)
    return t


CRC = crc_table()


def ogg_crc(b):
    c = 0
    for x in b:
        c = ((c << 8) & 0xFFFFFFFF) ^ CRC[((c >> 24) & 0xFF) ^ x]
    return c


def ogg_page(serial, seq, granule, flags, packets):
    segs = []
    for p in packets:
        n = len(p)
        while n >= 255:
            segs.append(255); n -= 255
        segs.append(n)
    assert len(segs) <= 255
    h = struct.pack("<4sBBqIIIB", b"OggS", 0, flags, granule, serial, seq, 0, len(segs)) + bytes(segs)
    body = b"".join(packets)
    crc = ogg_crc(h + body)
    return h[:22] + struct.pack("<I", crc) + h[26:] + body


def parse_awc(f, off):
    f.seek(off)
    magic, ver, flags, n, hend = struct.unpack("<4sHHII", f.read(16))
    assert magic == b"ADAT" and ver == 1 and flags & 4
    body = f.read(hend - 16)
    p = (4 if flags & 0x40 else 0) + (2 * n if flags & 1 else 0) + (4 + 4 * n if flags & 0x20 else 0)
    infos = struct.unpack_from(f"<{n}I", body, p); p += 4 * n
    chunks = {}
    for v in infos:
        for _ in range(v >> 29):
            c, = struct.unpack_from("<Q", body, p); p += 8
            if v & 0x1FFFFFFF == 0:
                chunks[c >> 56] = ((c >> 28) & 0xFFFFFFF, c & 0xFFFFFFF)
    size, coff = chunks[0x48]
    f.seek(off + coff); sf = f.read(size)
    bc, bs, nch = struct.unpack_from("<III", sf, 0)
    chans = [struct.unpack_from("<IIhHBBH", sf, 12 + 16 * i) for i in range(nch)]
    dsize, doff = chunks[0x55]
    return bc, bs, chans, off + doff, dsize


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--archive", required=True)
    ap.add_argument("--offset", required=True)
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--ffmpeg", default="ffmpeg")
    a = ap.parse_args()
    off = int(a.offset, 16)
    os.makedirs(a.scratch, exist_ok=True)
    f = open(a.archive, "rb")
    bc, bs, chans, data, dsize = parse_awc(f, off)
    nch = len(chans)
    stems = [[] for _ in range(nch)]
    for b in range(bc):
        f.seek(data + b * bs)
        blk = f.read(min(bs, dsize - b * bs))
        recs = [struct.unpack_from("<iIIIII", blk, 24 * c) for c in range(nch)]
        p = 24 * nch + 4 * sum(r[1] for r in recs)
        at = (p + PAGE - 1) // PAGE * PAGE
        for c, r in enumerate(recs):
            for _ in range(r[1]):
                pg = blk[at:at + PAGE]; at += PAGE
                q = 0
                while q + 2 <= PAGE:
                    n, = struct.unpack_from("<h", pg, q)
                    if n <= 0:
                        break
                    stems[c].append(pg[q + 2:q + 2 + n]); q += 2 + n
    ok = True
    for c, pk in enumerate(stems):
        ch = chans[c][5]
        path = os.path.join(a.scratch, f"awc-{off:x}-stem{c}.opus")
        with open(path, "wb") as o:
            head = struct.pack("<8sBBHIhB", b"OpusHead", 1, ch, 0, 48000, 0, 0)
            o.write(ogg_page(1, 0, 0, 2, [head]))
            o.write(ogg_page(1, 1, 0, 0, [struct.pack("<8sI", b"OpusTags", 6) + b"sv-awc" + struct.pack("<I", 0)]))
            seq, gran, i = 2, 0, 0
            while i < len(pk):
                batch = pk[i:i + 50]; i += 50
                gran += 960 * len(batch)
                o.write(ogg_page(1, seq, gran, 4 if i >= len(pk) else 0, batch)); seq += 1
        r = subprocess.run([a.ffmpeg, "-v", "error", "-i", path, "-f", "s16le", "-ac", str(ch), "-ar", "48000", "-"],
                           capture_output=True)
        pcm = r.stdout
        n = len(pcm) // 2
        vals = struct.unpack(f"<{n}h", pcm[:2 * n]) if n else ()
        peak = max((abs(v) for v in vals), default=0)
        rms = math.sqrt(sum(v * v for v in vals) / n) / 32768 if n else 0
        db = 20 * math.log10(rms) if rms > 0 else float("-inf")
        err = r.stderr.decode(errors="replace").strip().splitlines()
        print(f"stem {c} ch {ch} packets {len(pk)} ffmpeg_samples {n // max(ch, 1)} header_samples {chans[c][1]} "
              f"peak {peak} rms {db:.1f} dBFS rc {r.returncode} stderr_lines {len(err)}{' first: ' + err[0] if err else ''}")
        ok &= r.returncode == 0 and peak > 0
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
