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


ROOT_INDEX = re.compile(rb"\broot (0x[0-9a-f]+) cell (0x[0-9a-f]+) index (\d+)")
TID = re.compile(rb"\btid=([0-9a-f]+)")
GROUP_DRAIN_FIELDS = {b"pkg=w1", b"site=0449C70B", b"tag=startup_group_main_return"}
ZERO_PENDING = re.compile(rb"(?:^|\s)pending_b0=(?:0[xX])?0+(?:\s|$)")


class WorkerState:
    """Per-tid attribution. A TID is only ever taken from the line itself, never inherited."""

    def __init__(self) -> None:
        self.last: dict[str, float] = {}      # tid -> time of last real progress
        self.index: dict[str, int] = {}       # tid -> highest owner index seen
        self.keys: dict[tuple, int] = {}      # (tid, root, cell) -> highest index (bounded)
        self.prev_line: dict[str, bytes] = {}  # tid -> last line (duplicates are not progress)
        self.frame: set[str] = set()          # tids whose first line was a frame line
        self.retired: set[str] = set()
        self.group_drained = False

    def feed(self, line: bytes, now: float) -> None:
        if self.group_drained:
            return
        if (b"tag=startup_group_main_return" in line and GROUP_DRAIN_FIELDS.issubset(line.split())
                and ZERO_PENDING.search(line)):
            self.retired.update(self.last)
            self.group_drained = True
            return
        m = TID.search(line)
        if not m:
            return
        tid = m.group(1).decode()
        is_frame = any(k in line for k in FRAME_MARK)
        if tid in self.frame or tid in self.retired:
            return
        if is_frame:
            if tid not in self.last:
                self.frame.add(tid)
            return  # frame traffic never refreshes a worker

        if self.prev_line.get(tid) == line:
            return
        self.prev_line[tid] = line
        r = ROOT_INDEX.search(line)
        if r:
            key = (tid, r.group(1), r.group(2))
            idx = int(r.group(3))
            if idx <= self.keys.get(key, -1):
                return
            if len(self.keys) > 4096:
                self.keys.clear()
            self.keys[key] = idx
            self.index[tid] = max(idx, self.index.get(tid, -1))
        self.last[tid] = now

    def live(self) -> dict[str, float]:
        return {t: s for t, s in self.last.items() if t not in self.retired}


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
    t0 = time.monotonic()
    pid = None
    while pid is None and time.monotonic() - t0 < a.start_timeout:
        pid = pid_of()
        if pid is None:
            time.sleep(2)
    if pid is None:
        report.write_text("no retail.exe appeared\n")
        print(f"WATCHDOG {a.batch}: title never started")
        return 1
    offsets = {log: 0, err: 0}
    partial = {log: b"", err: b""}
    state = WorkerState()
    last_any = time.monotonic()
    active = False        # lines were produced while the current pid was current
    dead_since = None     # set when the current pid vanished without any attributed output
    while True:
        time.sleep(a.interval)
        now = time.monotonic()
        current = pid_of()
        if current is not None and current != pid:
            # Short-lived retail.exe processes (loader gate, preflight) precede the real boot;
            # follow the newest one and restart its attribution.
            pid, active, dead_since = current, False, None
            state = WorkerState()
            last_any = now
        alive = current == pid
        for f in (log, err):
            if not f.exists():
                continue
            size = f.stat().st_size
            if size < offsets[f]:
                offsets[f], partial[f] = 0, b""
            if size == offsets[f]:
                continue
            with f.open("rb") as h:
                h.seek(offsets[f])
                chunk = h.read(size - offsets[f])
            offsets[f] = size
            last_any = now
            if dead_since is None:
                active = True
            # retain an unterminated trailing line until its newline arrives
            lines = (partial[f] + chunk).split(b"\n")
            partial[f] = lines.pop()
            for line in lines:
                state.feed(line.rstrip(b"\r"), now)
        if not alive:
            if dead_since is None:
                dead_since = now
            if not active:
                # Never produced output: a preflight/loader process, not the real title.
                if now - dead_since < a.start_timeout:
                    continue
                report.write_text("no real retail.exe title appeared after the preflight exit\n")
                print(f"WATCHDOG {a.batch}: no real title after preflight exit")
                return 1
            time.sleep(5)
            again = pid_of()
            if again is not None:
                pid, active, dead_since = again, False, None
                state = WorkerState()
                last_any = time.monotonic()
                continue
            rows = survey_summary(log)
            text = [f"WATCHDOG {a.batch}: title exited at {time.strftime('%H:%M:%S')}"] + rows[:10]
            report.write_text("\n".join(text) + "\n")
            print("\n".join(text))
            return 0
        dead_since = None
        workers = state.live()
        newest = max(workers.values(), default=last_any)
        if not workers:
            newest = last_any  # interactive/retired phase: only total log silence is a hang
        if now - newest < a.stall:
            continue
        stalled = sorted(workers, key=workers.get, reverse=True)[:4]
        text = [f"WATCHDOG {a.batch}: HANG at {time.strftime('%H:%M:%S')}: no startup-worker progress for "
                f"{now - newest:.0f}s; logs last grew {now - last_any:.0f}s ago; last worker tids {stalled}"]
        for t in sorted(workers, key=workers.get, reverse=True):
            idx = state.index.get(t)
            text.append(f"worker tid={t} idle={now - workers[t]:.0f}s index={'none' if idx is None else idx}")
        if state.retired:
            text.append(f"retired tids {sorted(state.retired)}")
        cdb = cdb_path()
        if cdb:
            cmds = "".join(f"~~[{t}]s; r; k 30; " for t in stalled) + ".echo ===ALL; ~* k 12; q"
            try:
                out = subprocess.run([cdb, "-pv", "-p", str(pid), "-c", cmds], capture_output=True,
                                     text=True, errors="replace", timeout=240).stdout or ""
                dump = TARGET / f"{a.batch}-hang-stacks.txt"
                dump.write_text(out)
                text.append(f"stacks: {dump}")
                text += [l for l in out.splitlines() if "skylinevice_arena" in l][:20]
            except (subprocess.TimeoutExpired, OSError) as e:
                text.append(f"stack capture failed: {e!r}")
        report.write_text("\n".join(text) + "\n")
        print("\n".join(text))
        if a.kill:
            subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        return 2


if __name__ == "__main__":
    sys.exit(main())
