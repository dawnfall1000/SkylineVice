---
name: skylinevice-kyty-hle-gap
description: Use when closing SkylineVice’s Kyty HLE import gaps.
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Trace the title caller up from the import to its engine-owned inputs. Compare the call bytes against the original ELF before attributing a provider gap.

Use the boundary inventory to select exact NID, library, and module tuples; grep the pinned Kyty source before calling an item missing (callee-name heuristics can miss preexisting bindings). Check the pinned AnyPS5 provider body for validation, actual output writes, and behavior it explicitly does not implement.

Use the retail call-site ledger to batch short `llvm-objdump -d --start-address=… --stop-address=…` windows. Verify each listed branch targets the inventory PLT. Distinguish a direct static edge from execution, and document ABI details the app actually tests (such as a 64-bit signed error).

Patch a dedicated detached clone, not `_ref/KytyPS5`. If `third_party/KytyPS5` is a vendored archive, clone `_ref/KytyPS5`, detach at `PINNED`, and stage the earlier patch series as the baseline. Export a root-relative diff limited to product/tests paths. Preserve vendored hunk line endings when required (`-text` CRLF files); verify forward apply on the clean vendor with `git apply --check --whitespace=error-all` (set `-c core.whitespace=cr-at-eol` for CRLF), and reverse-check the patched clone.

For APR startup archive failures, verify resolver size out-values separately from successful status and file ID. Compare metadata and opened length on the exact staged `/app0` path: Win32 path attributes can describe a symbolic link while the read opens its target. A zero advertised size can short-circuit the engine's first read before any APR submission. Use a small stock/patched platform probe before touching title code. Recover all unresolved entries from the dry-run `.imports.tsv`; the console summary prints only the first 12 names.

For mixed title/arena TLS publication failures, follow `references/attach-plan-tls.md`.

For Windows compile evidence, prefer CMake's `compile_commands.json` under the VS developer environment with `clang-cl`. If it is absent in an existing Ninja build, `ninja -C <build> -t compdb -x` prints the commands with response files expanded without building or generating files. To compile only changed translation units in a worktree, point the commands' project source/header paths at the worktree, keep the generated and dependency includes, remove shared `/Fo`, `/Fd`, and `-clang:-M*` paths, and write private objects under the task scratch directory. `llvm-readobj --coff-directives` can confirm the exact `dllexport` names without linking. Run isolated CTest suites for touched behavior when authorized; report object compilation, CTest, and emulator linkage separately.
