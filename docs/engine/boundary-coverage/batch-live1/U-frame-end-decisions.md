# Brief U: in-game frame end, presentation and job 30 (director decisions on contract S)

Contract: `S-ingame-frame-end.md` (same folder). Base `integ/live1`.

## U1 (Implementer): job records that carry a thunk address

Boot live1l: render job types 30 (`02DA4F60` -> body `02DA4F70`), 11 (`03256CA0` -> `03256CB0`) and 13 (`02E51B00` -> `02E51B10`) were logged as "unowned render job skipped ... not in the S5 job table" because the record holds the `jmp rel32` thunk VA while the job table (`crates/sv-frame/src/frame_graph/job_table.rs`) is keyed by body VA. Root fix (generic, not three rows): when the dispatcher looks up a record's `fn_va`, if the instruction at that VA is `E9 rel32` (verify the byte in title memory), resolve the target and look up the body VA; log once per aliased thunk (`thunk -> body`). Keep the record's original VA for every stock continuation/call. Tests: alias resolution with a fake title (E9 present / absent), no change for direct entries. Worktree `G:/sv-wt/U1-thunks` (`w/U1-thunks`).

## U2 (Senior): third-copy finish owners (06F705E0 tail) and world-frame primary

Implement S §3.1 and §3.2 exactly as written: two new owners (new exports) for the third copy, retarget `tools/title-startup/installers/frame/attach_ps5_third_finish.py` to them (the regular owners stay unchanged for 01A1E520). 3.1: range 192 + `frame.mode = Some(0xc0)` with only the listed requirements. 3.2: all seven checks/effects in order; acquire the primary lease for `(output generation, frame.output_slot)` at job 62's world-frame begin (`06F684EA` non-admitted begin, `begin_owned_frame_with`) so every world frame has one; the terminal write is the last native write to the selected output target. If no pass wrote the lease this frame, present the lease after a recorded clear to the title's output clear colour **and log it by name every frame as "world frame presented without a terminal write (job 30 not native)"** — this is a named, visible omission, not a success: exactly one flip per world frame. Do not present the scene colour directly. Worktree `G:/sv-wt/U2-finish` (`w/U2-finish`); add the new exports to the export list the gate checks.

## U3 (Explorer, read-only): job 30 native owner contract

Write `U3-job30-contract.md`: the body `02DA4F70` step by step (S §1.3), the post chain entry `03837D00` called at `02DA50E4` with the job-30 view id, which of PO-01..PO-28 have native recorders/implementations today in `crates/skylinevice-arena-host/src/post/native_post/*` (chain.rs RECORDERS, temporal*, exposure*, table.rs) vs missing, what each missing one dispatches/draws (effect, pass, resources, output), the ordered-UI/Scaleform composite (`DrawOrderedUiRecordBanks`, `ProcessRetailUiOrderedPrimitiveRing`, `018E4600`, existing `ui/startup_sf_*`), and the exact output target writes (PO-28/PO-25/PO-27, `02F5F0C0`) onto the selected output. End with the implementation fan-out (one worker per independent recorder).

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; read the real `cargo check --release --tests` exit codes; touch `crates/*/src/lib.rs` before checking.
