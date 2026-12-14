"""Kanban model router: applies the advanced-delegation model-routing ladder to a Kanban board.

* Routing: every todo/ready/triage/blocked card without a model override gets one, chosen by
  route_ledger.py `suggest` from (class, difficulty, risk). The card body may state them:
      route-class: code-feature      difficulty: 4      risk: high      (or)   route: Senior-Claude
  otherwise they are inferred from the title keywords (difficulty 3, risk high).
  provider/model per route come from routes.json (`route_ledger.py sync-routes` first).
  A comment records the route and reasons. Manual set-model pins are respected.
* Logging: board events -> route ledger, one row per attempt:
      completed / review_requested -> pass (evidence = worker summary; director verification pending)
      blocked needs_input           -> fail, cause spec   (no escalation: fix the brief)
      crashed                       -> fail, cause env    (same route, dispatcher retries)
      gave_up / timed_out           -> fail, cause model  -> re-pin to the escalation route
Usage: py -3.12 -I kanban_router.py [--board <slug>] [--interval 20] [--once]
Run as a persistent background process; restart after reboot.
"""
import argparse, json, os, re, subprocess, sys, threading, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
HOME = Path(os.environ.get("HERMES_HOME", Path.home() / "AppData/Local/hermes"))
LEDGER = HOME / "plugins/advanced-delegation/skills/model-routing/scripts/route_ledger.py"
ROUTES = HOME / "plugin-data/advanced-delegation/routes.json"
STATE = HOME / "plugin-data/advanced-delegation/kanban-router-state.json"
PY = sys.executable

KEYWORDS = [  # (regex on title, class, difficulty); first match wins
    (r"\breview\b", "review", 4),
    (r"\b(audit|map|census|inventory|recover|prove|research|spec)\b", "research", 3),
    (r"\b(test|fixture)s?\b", "code-tests", 2),
    (r"\b(doc|docs|readme|changelog)\b", "docs-edit", 1),
    (r"\b(fix|correct|repair|regression)\b", "code-bugfix", 3),
    (r"\b(refactor|cleanup|clean up|rename|delete)\b", "code-refactor", 2),
    (r"\b(integrate|merge|branch)\b", "config-ops", 3),
    (r"\b(implement|native|owner|cut|install|wire|port|lower|add)\b", "code-feature", 3),
]


def run(args):
    return subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace").stdout


def kanban(board, *args):
    return run(["hermes", "kanban", "--board", board, *args])


def routes():
    data = json.loads(ROUTES.read_text(encoding="utf-8"))
    # routes.json rows: name, where (= provider), model, reasoning_effort, fingerprint
    return {r["name"]: (r.get("where") or r.get("provider"), r.get("model")) for r in data.get("routes", [])}


def load_state():
    try:
        return json.loads(STATE.read_text(encoding="utf-8"))
    except Exception:
        return {"tasks": {}}


def save_state(s):
    STATE.parent.mkdir(parents=True, exist_ok=True)
    STATE.write_text(json.dumps(s, indent=1), encoding="utf-8")


def classify(task):
    body, title = task.get("body") or "", task.get("title") or ""
    explicit = re.search(r"(?im)^\s*route:\s*([A-Za-z-]+)\s*$", body)
    cls = re.search(r"(?im)route-class:\s*([a-z-]+)", body)
    dif = re.search(r"(?im)difficulty:\s*([1-5])", body)
    risk = re.search(r"(?im)risk:\s*(low|high)", body)
    c, d = "code-feature", 3
    for pat, kc, kd in KEYWORDS:
        if re.search(pat, title, re.I):
            c, d = kc, kd
            break
    return (explicit.group(1) if explicit else None, cls.group(1) if cls else c,
            int(dif.group(1)) if dif else d, risk.group(1) if risk else "high")


def ledger(*args):
    return run([PY, "-I", str(LEDGER), *args])


def route_of(task, rt):
    # Ambiguous when several routes share a model: prefer the route recorded in the state file.
    for name, pm in rt.items():
        if pm == (task.get("provider_override"), task.get("model_override")):
            return name
    return None


def pin(board, tid, route, rt, why):
    prov, model = rt[route]
    kanban(board, "set-model", tid, model, "--provider", prov)
    kanban(board, "comment", "--author", "router", tid, f"Auto-route: {route} ({prov}:{model}). {why}")


def route_pass(board, state, rt):
    for t in json.loads(kanban(board, "list", "--json") or "[]"):
        if t["status"] not in ("todo", "ready", "triage", "blocked"):
            continue
        st = state["tasks"].setdefault(t["id"], {"attempt": 0})
        explicit, cls, dif, risk = classify(t)
        st.update(cls=cls, difficulty=dif, risk=risk)
        if t.get("model_override"):
            st.setdefault("route", route_of(t, rt))
            continue
        if explicit and explicit in rt:
            route, esc, why = explicit, None, "explicit route in card body"
        else:
            sug = json.loads(ledger("suggest", "--class", cls, "--difficulty", str(dif), "--risk", risk))
            route, esc = sug["route"], sug.get("escalate_on_model_failure_to")
            why = f"class={cls} difficulty={dif} risk={risk}; " + "; ".join(sug.get("reasons", []))[:300]
        st.update(route=route, escalate=esc)
        pin(board, t["id"], route, rt, why)
        print(f"routed {t['id']} -> {route}", flush=True)


EVENT = re.compile(r"^\[(?P<ts>[^\]]+)\]\s+(?P<id>t_[0-9a-f]+)\s+(?P<kind>\w+)\s+\(@[^)]*\)\s*(?P<data>\{.*\})?")


def log_event(board, state, rt, line):
    m = EVENT.match(line.strip())
    if not m:
        return
    tid, kind, data = m["id"], m["kind"], m["data"] or ""
    st = state["tasks"].get(tid)
    if not st or not st.get("route"):
        try:
            t = json.loads(kanban(board, "show", tid, "--json"))["task"]
        except Exception:
            return
        route = route_of(t, rt)
        if not route:
            return
        _, cls, dif, risk = classify(t)
        st = state["tasks"].setdefault(tid, {"attempt": 0})
        st.update(route=route, cls=cls, difficulty=dif, risk=risk)
    outcome = cause = None
    if kind in ("completed", "review_requested"):
        outcome = "pass"
    elif kind == "blocked" and "needs_input" in data:
        outcome, cause = "fail", "spec"
    elif kind == "crashed":
        outcome, cause = "fail", "env"
    elif kind in ("gave_up", "timed_out"):
        outcome, cause = "fail", "model"
    if not outcome:
        return
    if kind == "completed" and st.get("last") == "review_requested":
        st["last"] = kind  # the review handoff was already logged as this attempt's pass
        return
    st["last"] = kind
    st["attempt"] += 1
    summ = re.search(r"'(?:summary|reason)': '([^']{0,300})", data)
    evidence = (summ.group(1) if summ else kind) + " [kanban event; director verification pending]"
    args = ["add", "--class", st["cls"], "--difficulty", str(st["difficulty"]), "--risk", st["risk"],
            "--route", st["route"], "--outcome", outcome, "--attempt", str(st["attempt"]),
            "--task", f"kanban {board} {tid}", "--evidence", evidence, "--project", board]
    if cause:
        args += ["--cause", cause]
    ledger(*args)
    print(f"ledger {tid} {st['route']} {outcome} {cause or ''}", flush=True)
    if cause == "model":
        esc = st.get("escalate") or json.loads(ledger("suggest", "--class", st["cls"], "--difficulty",
                                                      str(min(5, st["difficulty"] + 1)), "--risk", st["risk"]))["route"]
        if esc and esc in rt and esc != st["route"]:
            st["route"], st["escalate"] = esc, None
            pin(board, tid, esc, rt, f"escalated after {kind} (model-caused failure)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--board", default="native-renderer")
    ap.add_argument("--interval", type=int, default=20)
    ap.add_argument("--once", action="store_true")
    a = ap.parse_args()
    rt, state, lock = routes(), load_state(), threading.Lock()
    if not a.once:
        def events():
            p = subprocess.Popen(["hermes", "kanban", "--board", a.board, "watch", "--interval", "10",
                                  "--kinds", "completed,review_requested,blocked,crashed,gave_up,timed_out"],
                                 stdout=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
            for line in p.stdout:
                with lock:
                    try:
                        log_event(a.board, state, rt, line)
                        save_state(state)
                    except Exception as e:
                        print("event error:", e, flush=True)
        threading.Thread(target=events, daemon=True).start()
    while True:
        with lock:
            try:
                route_pass(a.board, state, rt)
                save_state(state)
            except Exception as e:
                print("route error:", e, flush=True)
        if a.once:
            return
        time.sleep(a.interval)


if __name__ == "__main__":
    main()
