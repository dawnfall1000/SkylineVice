"""Exit with the next batch of Kanban events so a notify_on_complete background process wakes
the director. Collects events for 20 s after the first one. Restart after each wake.
  py -3.12 -I kanban_next.py [board]"""
import sys; sys.stdout.reconfigure(encoding="utf-8", errors="replace")
import subprocess, time, threading, queue

BOARD = sys.argv[1] if len(sys.argv) > 1 else "native-renderer"
KINDS = "completed,blocked,review_requested,gave_up,crashed,timed_out"
p = subprocess.Popen(["hermes", "kanban", "--board", BOARD, "watch", "--kinds", KINDS, "--interval", "15"],
                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
q = queue.Queue()
threading.Thread(target=lambda: [q.put(l) for l in p.stdout], daemon=True).start()
lines, deadline = [], None
while True:
    try:
        line = q.get(timeout=1)
        if line.strip().startswith("["):
            lines.append(line.rstrip()[:700])
            deadline = deadline or time.time() + 20
    except queue.Empty:
        pass
    if deadline and time.time() > deadline:
        break
p.kill()
print("\n".join(lines))
