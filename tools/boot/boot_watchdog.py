"""Boot watchdog: notice hangs and stops without anyone watching the window.

Runs beside a witness boot. Every `--interval` seconds it checks:
  * the title process is alive (exit -> STOP report from the survey log),
  * the witness log and the stderr log grow,
  * the startup worker threads still emit lines (per-tid last-seen time).

A hang is declared when no startup-worker (non-frame) line was written for
`--stall` seconds while the process is alive. On a hang it attaches a second,
noninvasive cdb (-pv; the boot's own cdb stays attached), dumps every thread's
stack plus registers of the stalled worker tids, writes a report and, with
--kill, ends the title so the boot driver finishes.

Usage (parent only, beside r25-witness-boot.ps1):
  py -3.12 -B tools/boot/boot_watchdog.py --batch r52-witness-b [--stall 60] [--kill]
Exit 0: process ended (report written). Exit 2: hang (report written).
"""
from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys
import time

TARGET = pathlib.Path("D:/SkylineVice/target")
CDB_CANDIDATES = (
    r"C:\Program Files\WindowsApps\Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe\amd64\cdb.exe",
    r"C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe",
)
TID = re.compile(rb"tid=([0-9a-f]+)")
FRAME_MARK = (b"FrameGeneration", b"presented image", b"began Vulkan frame")


def pid_of(name: str = "retail.exe") -> int | None:
    # tasklist prints in the console code page (German locale here); never decode strictly.
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}", "/FO", "CSV", "/NH"],
                         capture_output=True, text=True, encoding="oem", errors="replace").stdout or ""
    for line in out.splitlines():
        parts = [p.strip('"') for p in line.split('","')]
        if len(parts) > 1 and parts[0].lower() == name:
            return int(parts[1])
    return None


def cdb_path() -> str | None:
    for c in CDB_CANDIDATES:
        if pathlib.Path(c).exists():
            return c
    # The boot's own cdb tells us where the WinDbg package lives.
    out = subprocess.run(["powershell", "-NoProfile", "-c",
                          "(Get-Process cdb -ErrorAction SilentlyContinue | Select-Object -First 1).Path"],
                         capture_output=True, text=True).stdout.strip()
    return out or None


def survey_summary(log: pathlib.Path) -> list[str]:
    rows = []
    if not log.exists():
        return rows
    for line in log.read_bytes().splitlines():
        if not line.startswith(b"SURVEY {"):
            continue
        try:
            d = json.loads(line[7:])
        except ValueError:
            continue
        raw = str(d.get("site", ""))
        elf = raw if raw.startswith("va:") or not raw else f"ELF {int(raw, 16) - 0x10000:#010x}"
        rets = [f"{int(r, 16) - 0x400000:#010x}" for r in (d.get("returns") or [])[:6] if isinstance(r, str) and int(r, 16) > 0x400000]
        rows.append(f"seq {d.get('seq')} {d.get('kind')} at {elf} row {d.get('row')} "
                    f"bytes {d.get('instructionBytes')} regs {d.get('registers')} returns(ELF) {rets}")
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--batch", required=True)
    ap.add_argument("--interval", type=float, default=10)
    ap.add_argument("--stall", type=float, default=60)
    ap.add_argument("--kill", action="store_true")
    ap.add_argument("--start-timeout", type=float, default=240)
    a = ap.parse_args()
    log = TARGET / f"ps5-menu-{a.batch}.log"
    err = TARGET / f"ps5-menu-{a.batch}.log.err"
    report = TARGET / f"{a.batch}-watchdog.txt"
    t0 = time.time()
    pid = None
    while pid is None and time.time() - t0 < a.start_timeout:
        pid = pid_of()
        time.sleep(2)
    if pid is None:
        report.write_text("no retail.exe appeared\n")
        print(f"WATCHDOG {a.batch}: title never started")
        return 1
    offsets = {log: 0, err: 0}
    last_tid: dict[str, float] = {}
    frame_tids: set[str] = set()
    last_any = time.time()
    while True:
        time.sleep(a.interval)
        now = time.time()
        current = pid_of()
        if current is not None and current != pid:
            # The runner starts short-lived retail.exe processes (loader gate, preflight) before the
            # real boot; follow the newest one instead of reporting the first one's exit.
            pid = current
        alive = current == pid
        for f in (log, err):
            if not f.exists():
                continue
            size = f.stat().st_size
            if size <= offsets[f]:
                continue
            with f.open("rb") as h:
                h.seek(offsets[f])
                chunk = h.read(size - offsets[f])
            offsets[f] = size
            last_any = now
            for line in chunk.splitlines():
                m = TID.search(line)
                if not m:
                    continue
                tid = m.group(1).decode()
                if any(k in line for k in FRAME_MARK):
                    frame_tids.add(tid)
                last_tid[tid] = now
        if not alive:
            time.sleep(5)
            if pid_of() is not None:
                pid = pid_of()
                continue
            rows = survey_summary(log)
            text = [f"WATCHDOG {a.batch}: title exited at {time.strftime('%H:%M:%S')}"] + rows[:10]
            report.write_text("\n".join(text) + "\n")
            print("\n".join(text))
            return 0
        workers = {t: s for t, s in last_tid.items() if t not in frame_tids}
        newest = max(workers.values(), default=last_any)
        if now - newest < a.stall:
            continue
        stalled = sorted(workers, key=workers.get, reverse=True)[:4]
        text = [f"WATCHDOG {a.batch}: HANG at {time.strftime('%H:%M:%S')}: no startup-worker line for "
                f"{now - newest:.0f}s; logs last grew {now - last_any:.0f}s ago; last worker tids {stalled}"]
        cdb = cdb_path()
        if cdb:
            cmds = "".join(f"~~[{t}]s; r; k 30; " for t in stalled) + ".echo ===ALL; ~* k 12; q"
            out = subprocess.run([cdb, "-pv", "-p", str(pid), "-c", cmds], capture_output=True,
                                 text=True, errors="replace", timeout=240).stdout
            dump = TARGET / f"{a.batch}-hang-stacks.txt"
            dump.write_text(out)
            text.append(f"stacks: {dump}")
            text += [l for l in out.splitlines() if "skylinevice_arena" in l][:20]
        report.write_text("\n".join(text) + "\n")
        print("\n".join(text))
        if a.kill:
            subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        return 2


if __name__ == "__main__":
    sys.exit(main())
