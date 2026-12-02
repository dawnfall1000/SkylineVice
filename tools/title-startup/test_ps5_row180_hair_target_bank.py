"""Run the detached hair target bank tests with the real Vulkan allocators.

Pass the pinned full-feature ash and anyhow rlibs from the same arena build.
Only the fixture's temporary crate is generated; no arena wiring is changed.
"""

import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ash", type=Path, required=True)
    parser.add_argument("--anyhow", type=Path, required=True)
    parser.add_argument("--vulkan", action="store_true", help="also run the real-device test")
    args = parser.parse_args()
    arena = Path(__file__).resolve().parent / "arena-host" / "src"
    parent = (arena / "startup_targets.rs").read_text(encoding="utf-8")
    # Omit only the unrelated child declarations at the end of startup_targets.
    # Keep all actual implementation code, including private allocation types.
    body, sep, children = parent.partition('#[path = "startup_regular_targets.rs"]')
    declaration = r'(?:#\[allow\(dead_code\)\][^\n]*\n)?#\[path = "[^"]+"\]\n(?:pub\(crate\) )?mod \w+;\s*'
    if not sep or not re.fullmatch(f'(?:{declaration})+', sep + children):
        raise RuntimeError("startup_targets no longer has a declarations-only suffix")
    path = lambda name: json.dumps((arena / name).as_posix())
    root = f'''#![allow(dead_code)]
#[path = {path('startup_font_atlas.rs')}]
mod startup_font_atlas;
mod startup_targets {{
{body}
    #[path = {path('startup_row180_hair_target_bank.rs')}]
    mod hair_target_bank;
}}
'''
    with tempfile.TemporaryDirectory(prefix="row180-hair-bank-") as temp:
        source = Path(temp) / "fixture.rs"
        binary = Path(temp) / "fixture.exe"
        source.write_text(root, encoding="utf-8")
        args_by_crate = {"ash": args.ash.resolve(), "anyhow": args.anyhow.resolve()}
        command = ["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)]
        for crate, rlib in args_by_crate.items():
            command += ["-L", f"dependency={rlib.parent}", "--extern", f"{crate}={rlib}"]
        subprocess.run(command, check=True)
        runner = [str(binary), "--nocapture", "startup_targets::hair_target_bank::"]
        if args.vulkan:
            runner.append("--include-ignored")
        subprocess.run(runner, check=True, timeout=30)


if __name__ == "__main__":
    main()