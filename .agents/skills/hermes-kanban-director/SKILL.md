---
name: hermes-kanban-director
description: Use when directing a Hermes Kanban board as orchestrator.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [kanban, orchestration, delegation, model-routing]
    related_skills: [advanced-delegation:model-routing, skylinevice-static-decomp-map, hermes-agent]
---

# Directing a Hermes Kanban board

The user can hand a Kanban board to this session as director: workers report back here, the
director closes diagnoses, reviews handoffs, integrates and verifies. Board work is judged by
merged, verified results (for SkylineVice: a captured frame from one batch boot), never by the
volume of evidence documents or receipt counts.

## When to Use

- The user makes this session director/orchestrator of a Kanban board, asks it to make the board
  get its act together, have workers report back here, or apply model routing to board cards.
- Reviewing what a board achieved: compare merged code against evidence volume, check the last
  verification run, and check mandatory tracking (e.g. canonical IDA export committed).

Scripts: `scripts/kanban_next.py` (event feed), `scripts/kanban_router.py` (model routing +
ledger). Copy both to the Hermes scripts dir and run them with `py -3.12 -I`; both reconfigure
stdout to UTF-8 because event payloads carry characters the console codepage cannot encode.
Before manual pins exist, seed the router state file with them so their outcomes log under the
right route (several routes share one model, so the model alone does not identify the route).

## Setup (once per board)

1. `hermes kanban boards list`; work with `hermes kanban --board <slug> ...` (the CLI default
   board is `default`). Confirm `hermes config get kanban` shows `orchestrator_profile` = this
   profile.
2. `hermes config set kanban.review_dispatch false` so `request_review` handoffs wait for the
   director instead of an automatic review worker.
3. `hermes config set kanban.auto_decompose false`: the auto-decomposer splits cards (including
   ones that were unblocked) into sub-cards that ignore the card's contract and fight over shared
   files. The director plans splits.
4. `hermes tools enable kanban` (takes effect in new chats; meanwhile the CLI does everything).
5. Event feed: run `scripts/kanban_next.py` (copy to the Hermes scripts dir) as a background
   terminal process with notify_on_complete; it exits with the next batch of board events and must
   be restarted after each wake. Do not use `watch` with notify patterns: those are capped at a
   few deliveries per process.
6. Model routing: run `scripts/kanban_router.py --board <slug>` as a persistent background
   process (restart after reboot). It pins every unrouted todo/ready/triage/blocked card through the
   advanced-delegation `route_ledger.py suggest` (cards may state `route: <Name>` or
   `route-class:` / `difficulty:` / `risk:` in the body), respects manual `set-model` pins, and logs
   board events to the route ledger (completed/review -> pass, needs_input block -> spec, crash ->
   env, gave_up/timed_out -> model + auto-escalation). Kanban stores only model+provider, so a
   route's reasoning effort is not carried; post the route name as a card comment when pinning by
   hand (`hermes kanban set-model <id> <model> --provider <p>`).
7. Post a director notice on every open card: hand-off protocol (request_review for code,
   complete for read-only deliverables, block with the exact missing fact), summary format
   (branch + commit, files, what it changes, checks, test commands, contradictions), no new
   proof-only cards without the director.

## Working loop

1. **Prune before adding.** Archive proof-only chains no implementation card depends on (comment
   why first; archived bodies stay readable). Unlink archived cards from their children.
2. **Cards are finished diagnoses.** Each card body points at a shared rules file in the repo and
   at the exact evidence rows it implements; one card per entry-point family, disjoint files,
   parent links only where one card consumes another's exports. A director-owned integration card
   (`--initial-status blocked`) depends on the batch and gates the goal card.
3. **Expect blocks and close them fast; they preempt your own diagnosis work.** Workers that follow
   a stop-on-incomplete-diagnosis rule block within minutes when the source rows carry open
   questions. A `needs_input` block is the director's queued work, ahead of any boot or stall
   investigation you are running: the user judges the board by whether its cards move, and found
   a whole batch blocked for hours while the director chased one boot stop. On every feed wake, every boot/build
   completion notice, before LAUNCHING every boot or probe boot, after every context compaction,
   and before ending any turn, run `hermes kanban --board <slug> list | grep -v "✓"` and read the last
   `blocked` payload of each blocked card (`show <id> --json`, events of kind `blocked`, field
   `reason`). Close each one: decide what you
   can verify yourself in one read of the code/disassembly; fan out read-only spec agents for the
   rest (one per card, the worker's block text as input, deliverable = a contract file committed
   to the base branch); then post the decision as a comment and `unblock`. A block for a missing
   diagnosis is a spec failure: keep the route.
4. **Review handoffs.** Read the run metadata (`show <id> --json` -> runs[-1].metadata: deviations,
   checks, test commands). Accept with `complete --summary` when the deviations are acceptable and
   flag the risky ones for the integrated review; move work the worker correctly left out to the
   card that owns its consumer instead of creating an orphan card.
5. **Check accepted prerequisites against the condition their dependents run under** before
   releasing the dependents: an owner other cards build on must already have an entry path for
   that condition (for SkylineVice: the null renderer context in world). An owner that still reads
   the condition's missing object turns every dependent into a block; give the missing API its
   own card, link the dependents after it, and post the new base branch on each dependent.
6. **Integrate once per batch**: merge accepted branches into the integration branch (append-only
   list files such as an installer's export/install lists conflict on every merge: resolve them by
   keeping both sides, then re-parse the file and let the build gate catch duplicates;
   `scripts/union_merge.sh` does this per branch and stops on any other conflict), run the
   test commands from each handoff's metadata yourself, fix fixtures whose expectation encoded the
   pre-change behaviour (decide from the stock code, not the test), rerun the coverage census, get
   a review from the other model family, then verify (boot) once. Start the review while the
   build/tests run so it does not idle the batch.
7. **Turn the batch review into the next batch.** Commit the review file to the integration branch;
   each finding becomes one card whose diagnosis is "the cited finding in <review file> plus
   contract X" (file:line and addresses come from the review), created blocked, routed, then
   unblocked. A finding that lacks a contract (e.g. which domain each caller of a shared publisher
   feeds) gets a read-only spec agent first; post its decision on the card.
7b. **Boot review-pending work on a disposable test branch.** While other-family reviews run, merge
   the pending branches onto a throwaway `test/<round>` branch (not the integration branch) and
   boot that; only reviewed and fixed commits reach the integration branch. Every worker commit
   gets that review, including fix-card commits (re-review checks each prior finding by number).
8. **When the user asks why everything is blocked**, answer from `list --json`: separate cards
   blocked by design (director integration card, goal/epic, cards parked behind an unrelated
   parent) from work that is actually waiting, and say what the director is doing next.

## Stop and wrap-up (user asks to stop and merge everything to main)

1. Reclaim and `block` running cards with a stop note; start no new boots or workers except the
   integrator.
2. Write the docs first on a docs branch: root cause and fix table in the stall/issue doc, every
   open review finding (file:line, exact change) in one open-findings doc, status block and log
   entry in `PROGRESS.md`, and the director's verified names as a names-queue TSV for the IDA batch.
3. Preserve uncommitted work in the main tree (another session's files) on a `wip/<topic>` branch
   by copying the files into a fresh worktree; never `commit -a` in the main tree.
4. Classify every local branch against the newest integration tip: `git rev-list --count tip..b`
   (0 = contained) and `git cherry tip b` (`+` lines = unique). Merge the unique ones by a script in
   date order onto `integ/final`, aborting on conflict and recording the conflicted files; branches
   sharing an unmerged base conflict as a group, so the first big ones settle most of the rest.
5. Hand the conflicted list to ONE integrator worker (Senior route): keep both sides' intent,
   append-only lists keep both entries, `cargo check --workspace --tests` and GPU-free installer
   tests every few merges, commit per merge, never delete branches or worktrees.
6. After its report: review the semantic decisions, fast-forward `main`, push, run the canonical IDA
   batch on the merged tree (all name queues), commit the export, regenerate pseudo-C and the query
   pool, then remove worktrees, delete merged branches and archive finished cards.

## Pitfalls

- The dispatcher can claim a freshly created card before the router's next poll, so it runs on the
  default model and ignores links added afterwards (`cannot link ...: child is already running`).
  Create cards with `--initial-status blocked`, add all links, wait one router poll (~25 s; the
  router also routes blocked cards), then `unblock` them.
- Completing a parent dispatches its linked dependents at once, and `set-model` only applies to the next dispatch: pin the dependents' routes when you link them, not after the parent completes, or they run on the default model.
- A worker `complete` (instead of `request_review`) also releases dependents before any review: start the other-family review immediately and boot the reviewed change before the dependents' work is integrated on top of it.
- Run exactly one `kanban_next.py` instance; restarting it while the old one still waits delivers
  every event twice.
- Feed lines for director-created cards (`blocked ... {'reason': 'initial_status'}`) look routine
  and bury the real worker blocks (`[run N] blocked {'reason': ..., 'kind': 'needs_input'}`); never
  classify a batch from the feed line alone, read the card's latest `blocked` event.
- When the director's own diagnosis runs long, parallelise the card answers instead of deferring
  them: dispatch read-only contract agents (one per gap, the worker's block text as input, a fixed
  doc path as deliverable) in the same turn, then keep diagnosing; post decisions and `unblock` as
  soon as each contract returns.
- Restarting the feed after each wake is easy to drop during a long diagnosis on another thread of
  work; blocks then sit unseen while the cards idle. Whenever a turn ends with no feed running, and
  before every integration, run `list` for the batch (`grep <batch prefix>`) and read each blocked
  card's last `blocked` payload and comment.
- When a card needs another running card's output and `link` is refused, comment the dependency
  on the waiting card ("do not resume until <id> is done; merge its branch") and keep it blocked.
- When a contract agent's evidence contradicts an earlier director decision on a card (e.g. a
  "publish to both domains when ambiguous" fallback that would clear unrelated state), say so
  explicitly in the new decision comment ("superseding my note of <time>"): workers read every
  comment and otherwise implement the stale one or block on the contradiction.
- Findings from the other-family review of an already-`done` card whose dependents are running:
  put every finding into ONE fix card (finding, file:line, the exact change, the unit test that
  proves it), branched from the reviewed commit and linked to the integration card, and comment
  the running dependents with the API shape changes they must build against. Do not merge the
  reviewed commit before the fix card lands.
- A review handoff followed by `complete` would log two passes; the router skips the `completed`
  event after a logged `review_requested`.

- A card that blocks twice hits the block-loop limit and lands in triage; `unblock`, `block` and
  `promote` all refuse triage, and `specify` rewrites the body with an LLM. Create a continuation
  card (same body + the decisions, same branch), relink it to the integration card, archive the
  stuck one.
- The dispatcher claims any ready card assigned to an existing profile, including epic/goal cards;
  block epics and director cards explicitly so no worker runs them.
- `unblock` refuses cards that are not blocked (for example already re-queued); check `show`
  status before scripting state changes.
- Running workers read new comments only when they next load their task context; a stop or
  re-scope comment does not interrupt a running run.
- Census or map rows written by read-only fan-outs are leads: two of their variants can disagree
  and IDA names can be swapped. Verify every address, stride, slot class and identity you write
  into a decision against the disassembly first (objdump the window, read the branch targets and
  live registers): a decision typed from the census or from memory comes back as a second block
  and pushes the card into the block-loop limit.
- A card that hits the block-loop limit loses its place on the board: when you supersede it, unlink
  it from its parents and from the integration card before archiving, and carry its branch name
  into the continuation body so the partial work is reused.
- `complete` is refused on a card the worker already completed; check status before accepting.
- Workers sometimes hand off code with `complete` instead of `request_review`, which skips the
  director's review. Treat a `done` code card as unreviewed: read its diff against the stock
  disassembly before merging, and boot the merged batch before relying on it.
- The user-set reminder hook prefixes investigation-shaped briefs, and read-only agents then stop
  without delivering. Phrase map work as "Static map (read-only, document deliverable)" with the
  established facts listed as "do not re-derive" and a fixed output path.
- Kanban workers can create cards themselves; with auto-decompose off this is rare, but an
  unexpected child appearing under a card means a split you did not plan: archive it and restate
  the card as one owner.
