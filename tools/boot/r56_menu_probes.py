"""Minimal normal-boot lifecycle and menu reads (all sites are ELF VAs)."""
from dataclasses import replace

from r25_witness_gen import G, W, d, q

# Reuse the cold1 scheduler specs, not its unrelated census or its ID allocation.
COLD1 = {
    'startup_group_main_enter', 'startup_group_wait_return', 'startup_group_outer_join',
    'startup_group_main_return', 'startup_row_retire', 'startup_group_pending_zero',
    'row238_callback_entry', 'stage_03C5E130_key_lookup',
    'c2_y5_ordered_ui_draw_ingress',
}


def probes(cold_specs):
    cold = [w for w in cold_specs if w.tag in COLD1]
    if {w.tag for w in cold} != COLD1 or len(cold) != len(COLD1):
        raise ValueError('cold1 scheduler/lifecycle source changed; reconcile COLD1 explicitly')
    # 253 scheduler jobs; keep the existing row receipt and budget the full counter.
    for w in cold:
        if w.tag == 'startup_row_retire':
            w = replace(w, budget=255)
        elif w.tag == 'c2_y5_ordered_ui_draw_ingress':
            w = replace(w, budget=32, cond='dwo(@rsi+0x40) > 0',
                        fields=w.fields + scope_fields(),
                        note='Nonempty ingress inside the sampled ordered dispatch on this TID')
        yield w

    session = f'poi({G(0x0DCECDE8)})'
    session_fields = [q('session', session), d('mode74', f'dwo({session}+0x74)'),
                      d('state7c', f'dwo({session}+0x7c)'), d('entered1b0', f'by({session}+0x1b0)'),
                      d('handshake1b3', f'by({session}+0x1b3)')]
    phase = f'by({G(0x0AFAD5F4)})'
    gate = [d('request', phase), d('hold', f'by({G(0x0AFAD5F5)})')]
    save = f'dwo({G(0x0C0430B0)})'
    count = f'dwo({G(0x0C31F5E8)})'
    mailbox = [d('receipt', f'by({G(0x0E06197C)})'), d('error', f'by({G(0x0E061958)})')]

    def life(site, tag, expect, fields, budget=1, cond=None, note='r54 p1/p2/p3 or r55 n4 handoff'):
        return W('a7', site, tag, expect=expect, fields=fields, budget=budget, cond=cond, note=note)

    yield life(0x01848C99, 'first_stage3_tick', 'cmp byte ptr [rip + 0x9764954], 1',
               [d('stage', 'wo(@rdi+0x12)')] + gate + session_fields, 2)
    yield life(0x01848D73, 'stage3_normal_arm', 'mov rdi, qword ptr [rip', gate, 2,
               note='Either gate mismatch selects normal tick, not menu rejection')
    yield life(0x01848CD7, 'stage3_wait', 'call 0x8f677b0', [d('handle', '@edi'), d('mode', '@edx')])
    yield life(0x01848CDC, 'stage3_wait_return', 'mov al, byte ptr [rip', [d('status', '@eax')])
    yield life(0x01848D4E, 'lifecycle_stage4_store', 'mov word ptr [rax + 0x12], 4',
               [q('app', '@rax'), d('prior_stage', 'wo(@rax+0x12)')])
    yield life(0x044988DF, 'stage4_restart_to_2', 'mov word ptr [rbx + 0x12], 2',
               [q('app', '@rbx'), d('prior_stage', 'wo(@rbx+0x12)')])
    yield life(0x03DAEE38, 'save_count_selector', 'cmp dword ptr [rip + 0x85707a9], 0',
               [d('count', count), q('session', '@rbx')], 3)
    yield life(0x03DAEEDC, 'first_boot_session_request', 'call 0x555d4d0',
               [d('selector', '@esi'), d('count', count)] + session_fields, 3)
    yield life(0x0555DA5C, 'session_state_write_zero', 'mov dword ptr [rbx + 0x7c], 0',
               [q('session', '@rbx'), d('prior7c', 'dwo(@rbx+0x7c)')], 4)
    yield life(0x0555E520, 'session_tick', 'mov rbx, qword ptr [rip + 0x878e8c1]',
               session_fields, 12, f'{session} != 0')
    yield life(0x0555ECBE, 'session_initial_modes', 'call 0x449bf50',
               [d('arg0', '@edi'), d('arg1', '@esi')] + session_fields, 2)
    yield life(0x0449AA20, 'save_state_aa20', 'mov eax, dword ptr [rip + 0x7ba868a]',
               [d('state', save)], 4)
    yield life(0x0449AF32, 'state13_save_wait_entry', 'cmp dword ptr [rip + 0x7ba8177], 3',
               [d('state', save)] + mailbox)
    yield life(0x0449B1BE, 'state13_save_wait_exit', 'mov edi, 3', [d('state', save)] + mailbox)
    yield life(0x065903CC, 'save_worker_state_publication', 'mov dword ptr [rip + 0x5ab2cde], eax',
               [d('previous', save), d('next', '@eax'), d('count', count)] + mailbox, 4)
    yield life(0x08405A27, 'save_dir_search_return', 'test eax, eax', [d('status', '@eax'),
               d('hit', 'dwo(@rbx+0x1a0)'), d('set', 'dwo(@rbx+0x1a4)')], 4)
    yield life(0x0656E4DD, 'save_count_publication', 'mov dword ptr [rip + 0x5db1104], r9d',
               [d('new_count', '@r9d')] + mailbox, 4)
    yield life(0x050DF3C0, 'tail_ring_handler', 'push rbp', [q('record', '@rdi'),
               d('record30', 'dwo(@rdi+0x30)'), d('gate30', 'by(poi(poi(@rdi+0x20)+0x48)+0x30)')], 4)
    yield life(0x050DFB80, 'tail_rollover_owner', 'push rbp', [q('arg', '@rdi')], 4)


# Debugger-only state for one sampled ordered call at a time. Never use a
# layer name, reused bank number or shared instance alone as a draw key.
SCOPE_REGS = ('t16', 't17', 't18')  # TID, call-site SP, R12 record
SCOPE_TID, SCOPE_SP, SCOPE_SLOT = (f'@${r}' for r in SCOPE_REGS)
SCOPE_ENTER = {'ordered_record_pre_hdr', 'ordered_record_post_hdr'}
SCOPE_EXIT = {'ordered_record_pre_return', 'ordered_record_post_return'}
SCOPE_DRAW = {'c2_y5_ordered_ui_draw_ingress', 'sf_batch_precut'}
BANK_READS = {'pre_composite_bank', 'ordered_bank_published'}


def scope_fields():
    return [q('ordered_record', SCOPE_SLOT), q('scope_sp', SCOPE_SP)]


def leading_predicate(tag):
    if tag in BANK_READS:
        # Must run before even computing a $vvalid address from this index.
        return 'dwo(retail+0xafba0e4) < 3'
    if tag in SCOPE_ENTER:
        return f'{SCOPE_TID} = 0'
    if tag in SCOPE_EXIT:
        return f'(@$tid = {SCOPE_TID}) and (@rsp = {SCOPE_SP}) and (@r12 = {SCOPE_SLOT})'
    if tag in SCOPE_DRAW:
        return f'(@$tid = {SCOPE_TID}) and (@rsp < {SCOPE_SP})'
    return None


def scope_command(tag):
    if tag in SCOPE_ENTER:
        return f'r {SCOPE_SP}=@rsp; r {SCOPE_SLOT}=@r12; r {SCOPE_TID}=@$tid'
    if tag in SCOPE_EXIT:
        return f'r {SCOPE_TID}=0; r {SCOPE_SP}=0; r {SCOPE_SLOT}=0'
    return None
