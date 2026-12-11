# bc-access — native declarations and projections

| Entry | Native operation |
|---|---|
| `0023F890` | Shared `declare_engine`; stamps accepted ranges. |
| `00220730` | Fresh compute declaration; preserves visitor flag/staged-byte decode. |
| `00240C50` | Layout-neutral dependency over eligible cells; admits raw `0x21/0x25/0x9C` separately from declarations. |
| `001FDB60` | Same projection with the visitor code/flag decode and pipe split. |

Each entry replaces `55 48 89 E5 41 57`, passes image base in place of legacy RDI, and leaves original arguments/return stack intact. Coverage begins at `FrameCommands::begin`, survives prefix submit/resume, and closes on final submit, abort, failure or owner drop. It is not the Vulkan layout tracker. Native JobCtx segments and the startup frame owner use the same primary in recording order. No title-side worker replay work is added, per the director's latest scope. The bridges do not start a recording; missing active recording logs once and does not access the backing.

Coverage is scoped to the full frame key and the backing's resolved publication (engine key, native handle, weak owner identity). Actual recording retains GPU leases. Mixed coverage emits exactly the eligible cells in slice-major / mip-minor order; a project never stamps cells or invents a first use. These are entry owners only: `08550DF0`, `08550E30`, `024A0420` and preceding visitor-holder/context reads are not covered by the entry cuts. The scheduled producer still owns joining the declared resources to actual native consuming bindings; an unowned access declaration does not establish that consumption.

Worker checks: `cargo check --release -p skylinevice-arena-host -p sv-prim -p sv-frame --tests` passed (compile-only); full armed stage audit, 2,906 rows with no ELF/PE mismatch or overlap; all four real staged thunks exercised with direct call and tail entry, success and named stop (16 CPU-only Unicorn cases). Stage SHA-256 `9ecb604da57db8177ff4fa2765788420199f44d7f427033c1dd025cbcc4c9628`.

Director: `cargo test --release -p sv-frame declaration_coverage`, `cargo test --release -p sv-prim startup_resource_access`, `cargo test --release -p skylinevice-arena-host --lib resource_access_without_recording`. Rerun `py -3.12 -B tools/title-startup/tests/sched/test_ps5_resource_access.py --staged <merged-armed.exe>`, stage audit and the batch coverage gate before the integrated boot.
