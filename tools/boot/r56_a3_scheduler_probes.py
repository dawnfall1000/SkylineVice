"""r56-a3 read-only additions/replacements; a7 owns final profile placement.

Pass specs to ProfEmitter directly (or run_item in the selected menu profile),
not via cold/hot auto-placement. Remove the REPLACES entries first. Match
scheduler output by (scheduler, row pointer, hash), never by hit ordinal.
"""
from r25_witness_gen import G, W, d, q

REPLACES = {0x019654D4, 0x01963F7B, 0x01964ED6}
SCHED = f"poi({G(0x0DCDBCA0)})"


def witnesses():
    def in_group(sched):
        return f"({sched} != 0) and ({sched} = {SCHED})"

    def row_fields(row, sched):
        return [q("sched", sched), q("row", row), d("hash", f"dwo({row}+0xdc)"),
                d("state", f"dwo({row}+0xf0)"), d("phase", f"by({row}+0xe0)"),
                d("pending_b0", f"dwo({sched}+0xb0)")]

    sched = "poi(@rbp-0x1f88)"
    out = [W("a3", 0x000E81AC, "sched_inline_callback_ret", budget=255,
             cond=in_group(sched), expect="mov rdi, qword ptr [rbp - 0x1f88]",
             fields=row_fields("@r13", sched) + [d("al", "@al"),
                     q("cb_rva", "poi(@r13+0x50)-retail"), q("inner_rva", "poi(@r13+0x58)-retail"),
                     q("claim", "poi(@r13+0xd0)"), d("deps70", "wo(@r13+0x70)"),
                     d("flag_f7", "by(@r13+0xf7)")],
             note="Inline scheduler callback result before claim clear at 000E81B3; not retirement.")]
    for va, tag, row, sched in (
        (0x000E9507, "inline_primary", "poi(@rbp-0x1ef8)", "@rax"),
        (0x000E8AA3, "inline_local", "@rdx", "@rdi"),
        (0x000E94D8, "inline_credit", "@r8", "@rbx"),
        (0x000EAA41, "inline_queued", "@r8", "@rbx"),
        (0x000EB399, "inline_secondary", "@rbx", "@rdi"),
    ):
        out.append(W("a3", va, f"sched_counted_{tag}", budget=255, cond=in_group(sched),
                     expect=f"lock dec dword ptr [{sched[1:]} + 0xb0]",
                     fields=row_fields(row, sched),
                     note="Before locked pending decrement; correlate same scheduler/hash/row. Credit site still needs matching row provenance."))
    frame_ret = "poi(@rbp+8)-retail"
    # Keep wrapper caller provenance rather than an arbitrary saved stack word.
    out.extend([
        W("a3", 0x081E776B, "row189_cpu_exit", expect="ret",
          fields=[d("al", "@al"), q("caller_rva", "poi(@rsp)-retail")],
          note="Mode-2 skeleton call and scope decrement finished; callback exit is not scheduler decrement."),
        W("w1", 0x019654D4, "row238_camera_cell", budget=4, expect="mov rsi, qword ptr [rip",
          fields=[q("cell", f"poi({G(0x0DCCA190)})"), q("caller_rva", frame_ret)],
          note="Join row238 entry and inline return on TID; cell zero goes to 01965A14."),
        W("w1", 0x01963F7B, "row238_camera_714", budget=2, expect="cmp byte ptr [rdi + 0x714], 1",
          cond=f"({frame_ret} = 0x0197552c)",
          fields=[q("cam", "@rdi"), d("b714", "by(@rdi+0x714)"), q("caller_rva", frame_ret)],
          note="Only the 01965527 wrapper call; byte != 1 exits to 01964824."),
        W("a3", 0x01964807, "row238_copied_camera_tls_gate", budget=2,
          cond=f"({frame_ret} = 0x0197552c)", expect="cmp qword ptr [rax - 0x20], rbx",
          fields=[q("copy", "@rbx"), q("active", "poi(@rax-0x20)"), q("ctx", "poi(@rax-0x28)")],
          note="RAX is translated guest TLS base; renderer arm requires copy==active and nonnull ctx."),
        W("w1", 0x01964ED6, "row238_rollover_edge", budget=2, expect="call 0x11f7180",
          fields=[q("ctx", "@rdi"), d("mode", "@esi"), d("class_masked", "@eax"),
                  d("occ_12138", "dwo(@r14+0x12138)"), d("occ_1213c", "dwo(@r14+0x1213c)"),
                  d("occ_12140", "dwo(@r14+0x12140)"), q("caller_rva", frame_ret)],
          note="ESI is already 1, not the packet pointer; EAX still holds the tested class mask."),
        W("a3", 0x0196D7D6, "camera_constant_retire_rollover", budget=2, expect="call 0x11f7180",
          fields=[q("ctx", "@rdi"), d("mode", "@esi"), q("outer_return_rva", frame_ret)],
          note="Alternate shared camera updater: join caller and typed span receipt; not reached merely by the copied camera path."),
    ])
    return out
