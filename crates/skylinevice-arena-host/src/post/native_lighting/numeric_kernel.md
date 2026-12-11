# Production numerical kernel

`numeric_kernel.S` is the approved contracts/cpu-numeric/numeric_recipe.S native
CPU arithmetic, not a relocated original guest function. The evidence recipe
has all512 initialized output bytes and no console inputs, guestTLS or calls.

`cpu_kernel_audit.py` deterministically constructs/checks the production delta:
- symbol renamed sv_lighting_numeric_n1; labels private .Lsv_light_*;
- Rust global_asm uses default Intel syntax, so redundant .intel_syntax omitted;
- COFF .seh_proc, six .seh_pushreg entries, .seh_stackalloc0x1B8 and endprologue;
- native environment remains [rbp-1D0]; scratch push/pop r10/rax are replaced with
  MOV save/restore at [rbp-1D8], inside the allocated [rbp-1E0,rbp) frame. This
  keeps RSP fixed for valid Windows unwind outside prologue/epilogue. Scratch
  pairs never nest. No source scalar/flag instruction is changed;
- .seh_endproc covers cold blocks after the single canonical return; final .text
  restores the section after immutable constants.

All copied constants and numerical instructions remain source-ordered. Audit
checks all branch labels, stack operations and exact generated text. `numeric_abi.rs`
copies the reviewed semantic ABI but removes the diagnosis-only undefined extern.
Production declares only its own native symbol via explicit extern"sysv64";
Windows/MS-x64 cannot substitute for that ABI. The compiler bridges the ABI and
preserves caller-required registers; native metadata describes this fixed frame.

Before entry, production verifies Windowsx64 AVX2/FMA/F16C/BMI1/BMI2, supported
light kind and the only indexed source-half bounds. Numeric snapshots are fixed
sized and owned; output is decoded by LE words into NumericLightN1, without an
alignment-dependent transmute. MXCSR controls are unchanged. Approximate reciprocal
instructions use the executing host hardware: no vendor-independent PS5 capture
bit-equality is assumed. The reference/production equivalence is the same-host
instruction program and inputs, not an invented division/sqrt substitution.

Actual checks: source audit, COFF assembly, unwind metadata inspection, rlib/DLL
and test-executable linking. Parent-run fixtures cover field-level expectations,
planes/slots, MXCSR and linked .pdata. No kernel/test execution on this worker.
