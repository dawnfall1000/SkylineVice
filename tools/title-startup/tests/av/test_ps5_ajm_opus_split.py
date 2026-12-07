"""Build and exercise an x64 AJM provider without launching retail."""
import argparse
from pathlib import Path
import struct
import subprocess


def first_audio_packets(ogg: bytes) -> list[bytes]:
    start = 0
    continued = bytearray()
    packets = []
    while start < len(ogg) and len(packets) < 6:
        if ogg[start:start + 4] != b"OggS" or start + 27 > len(ogg):
            raise ValueError("bad Ogg page")
        n = ogg[start + 26]
        lacing = ogg[start + 27:start + 27 + n]
        start += 27 + n
        for size in lacing:
            if start + size > len(ogg):
                raise ValueError("truncated Ogg packet")
            continued.extend(ogg[start:start + size])
            start += size
            if size < 255:
                packets.append(bytes(continued))
                continued.clear()
    if len(packets) < 6 or not packets[0].startswith(b"OpusHead") or not packets[1].startswith(b"OpusTags"):
        raise ValueError("missing headers or four Opus packets")
    return packets[2:6]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--provider", type=Path, required=True)
    parser.add_argument("--dependencies", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--cxx", default="clang++")
    parser.add_argument("--ffmpeg", default="ffmpeg")
    args = parser.parse_args()
    scratch = args.scratch.resolve()
    scratch.mkdir(parents=True, exist_ok=True)
    tone, framed, fixture = (scratch / name for name in ("tone.ogg", "tone.ajm", "ajm-fixture.exe"))
    subprocess.run([args.ffmpeg, "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i",
                    "sine=frequency=997:sample_rate=48000:duration=0.1", "-c:a", "libopus", "-frame_duration",
                    "20", str(tone)], check=True)
    framed.write_bytes(b"".join(struct.pack("<H", len(p)) + p for p in first_audio_packets(tone.read_bytes())))
    source = Path(__file__).with_name("ps5-ajm-opus-fixture.cpp")
    subprocess.run([args.cxx, "-std=c++20", "-O2", str(source), "-o", str(fixture)], check=True)
    subprocess.run([str(fixture), str(args.provider.resolve()), str(args.dependencies.resolve()), str(framed)], check=True)


if __name__ == "__main__":
    main()
