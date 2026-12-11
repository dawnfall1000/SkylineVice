# Independent source review and disposition

Author: Codex. Independent read-only reviewer: Reviewer-Claude.

Initial review identified independent metadata pinning, final-module type/format verification, cache lowerer identity, nested TAA2 selection, non-main A/B overconstraint, query accounting, edge receipts and source-byte checks as concrete improvements. All were implemented before final receipts:

- Six exact metadata SHA256 pins now accompany the code SHA256 catalogue; caller self-attestation cannot admit alternate register/LDS/user-data metadata. Source mismatches use existing typed `sv_shader::Unsupported`.
- Final actual variable → pointer → image numeric type/format/dimension/sampled class is checked against the selected recipe; emitted format is included in FormatProof. Unsupported/unresolved image provenance fails closed.
- Cache identity includes final emitted module SHA256 in addition to transformed ISA, descriptor/access manifest, options and readiness/device identity.
- Pack/unpack require mounted TAA2, not the receiver's optional TAA2U effect.
- Main takes Some(A208); non-main takes None and leaves real A/B/local record validation to the recorder. No false main-A equality gate is imposed on outer B.
- Queries101/102 are included; fixed branch decisions/names/targets and exact packed-black instruction bytes are validated/recorded. Unselected retained numeric instructions remain byte-identical.
- An actual opaque readiness owner Arc is retained; verify_context checks current publication, owner identity and device epoch/enabled-feature identity.

The initial review also called out input60==1 setupA versus inherited binding state. The original task already requires consumer CPU-binding publication checks. This adapter refuses a route/A disagreement; it never waives a required integer read. The existing CPU/recorder task t_58f7ef37 received exact evidence/obligation in comment292. This prerequisite does not claim all inherited input states admitted or that the CPU seam is integrated.

Final bounded opposite-family review read `src/temporal.rs` and `tests/temporal_access.rs`, executed nothing, and returned **PASS, no concrete P1/P2 defect**. It explicitly checked source/metadata pins, branch polarity and relocation, exact predicated black replacement, final module type/access scan, selected output counts, cache/readiness/device checks and test expectations. It is source-review approval only, not GPU/title/equivalence approval.

Residual observations and disposition:

1. Metadata/cache serialization uses Debug of StageInput/Options/identity structs. Inspected definitions contain deterministic scalars, arrays, enums, Options, strings and ordered Vecs, no HashMap/pointer fields. Serialization is version-pinned by TRANSFORM and independently pinned expected metadata. A struct/debug-layout change fails closed until deliberately repinned.
2. The scanner is deliberately selected-source-scoped, not a generic atomic/image-pointer/function-parameter analysis. These six final sources have no image-texel-pointer/image atomic operations or descriptor-bearing function parameters. The Wave64 helper emits internal Workgroup atomics in CS2641/2644; the independent receipt parser verifies every atomic pointer's Workgroup storage class. Descriptor atomics and unresolved image provenance are explicitly refused, not omitted from required access. This fail-closed atomic guard was added after the bounded review and exercised by the final offline lowering/receipt pass.
3. Source s_trap terminates reachability exactly as the existing shared cfg::build implementation documents; the selected source graph is independently rebuilt after compaction.
4. Seven new regressions were authored/typechecked but **not run**, per task instruction. Actual44 modules were lowered and externally validated after all source changes; receipt.json and logs are the evidence, not a reviewer's self-report.
