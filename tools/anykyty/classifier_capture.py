"""Emit bounded CDB observations for the local AnyKyTy classifier calls."""
import argparse
import hashlib
from pathlib import Path

APP_SHA256 = "7ffbab61e26bdffb61ca3be9b6f0c7f71e06fdf1c313dc91791d6536142d57a6"
SITES = {"tile123": 0x643BDD9, "tile124": 0x643C53D}


def commands(base):
    script = Path(__file__).with_suffix(".js").resolve()
    yield f'.scriptload "{script}"'
    yield "sxi av"
    yield "sxi gp"
    yield "sxi sse"
    yield "sxd -h sse"
    yield "r @$t0=0"
    yield "r @$t1=0"
    for i, (name, va) in enumerate(SITES.items()):
        yield (f'bp{i} 0x{base + 0x10000 + va:x} "r @$t{i}=@$t{i}+1; '
               f'dx @$svClassifier(0n{name[4:]}); '
               f'.if (@$t{i} >= 4) {{bc {i}}}; '
               '.if ((@$t0 >= 4) & (@$t1 >= 4)) {qd} .else {gc}"')
    yield "bl"
    yield "g"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("base", type=lambda x: int(x, 0))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.app.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != APP_SHA256:
            parser.error("unreviewed relinked image")
    args.output.write_text("\n".join(commands(args.base)) + "\n", encoding="ascii")


if __name__ == "__main__":
    main()
