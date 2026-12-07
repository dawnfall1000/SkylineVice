"""ACB stream call sites and the scheduled-dispatch encoder entry (round 23, p3).

Extends the `skylinevice_sync_site` installer (attach_ps5_sync_primitives) with
the rest of the async-compute stream. Every site is a 5-byte `call rel32` into an
AGC import stub, byte-checked against the retail image; the export is unchanged.
All of them replay stock until the native ACB stream is switched on
(`sv_frame::startup_sync_contexts::acb_native`, see handoff-r23-p3.md).

Not installed on purpose:
  * 0851DCC9 / 0851DCE3: InitializeAgcDeviceState (startup, before any frame).
  * 0634EF6D: the AcbDispatchIndirect inside the encoder 0634E710; the encoder
    itself is hooked at its entry (`ENCODER_ENTRY`), so the inner call is never
    reached natively and stays stock when the entry replays stock.
"""

from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

K_ACB_EVENT, K_ACB_ACQUIRE, K_ACB_WAIT_REG_MEM = 10, 11, 12
K_ACB_DISPATCH_ENTRY, K_ACB_DISPATCH_RAW, K_ACB_WRITE_DATA = 13, 14, 15
K_ACB_JUMP, K_ACB_SUBMIT, K_ACB_COND_EXEC = 16, 17, 18

# 0634E710 ACB dispatch encoder, 8-byte prologue (push rbp; mov rbp,rsp; push r15; push r14).
ENCODER_ENTRY = sym("AcbDispatchScheduledComputeBatch")
ENCODER_PROLOGUE = "554889e541574156"

# (ELF VA, stock bytes, kind, ELF VA of the import stub it calls)
ACB_SITES = (
    (sym("AcbSitesAcbSitesAnchor10"), "e8d41fec08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor12"), "e8ab05ec08", K_ACB_SUBMIT, sym("AcbSitesAcbImportsSite8")),
    (sym("AcbSitesAcbSitesAnchor14"), "e89755eb08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor16"), "e8dc1ae808", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor18"), "e8fe19e808", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor20"), "e8d6fec608", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor22"), "e8f7b1b708", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor24"), "e8d9b1b708", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor26"), "e841667408", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor28"), "e8105b7408", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor30"), "e8ca5a3f08", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor32"), "e8ef543f08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor34"), "e800453f08", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor36"), "e82a203f08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor38"), "e8111f3f08", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor40"), "e8808d3e08", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor42"), "e816883e08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor44"), "e8b0803e08", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor46"), "e87c713e08", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor48"), "e86d6e3e08", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor50"), "e8440e3908", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor52"), "e874003908", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor54"), "e85e1cc507", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor56"), "e80497c007", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor58"), "e8cf95c007", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor60"), "e8a83cbf07", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor62"), "e8c93bbf07", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor64"), "e83ae6ac06", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor66"), "e8119a6f06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor68"), "e8b3996f06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor70"), "e86c996f06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor72"), "e876976f06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor74"), "e856936f06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor76"), "e80f936f06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor78"), "e85f8e6f06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor80"), "e8248c6f06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor82"), "e8dd8b6f06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor84"), "e8f6896f06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor86"), "e8df896f06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor88"), "e898896f06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor90"), "e865883d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor92"), "e81e883d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor94"), "e882863d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor96"), "e86c863d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor98"), "e825863d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor100"), "e865843d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor102"), "e81e843d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor104"), "e885823d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor106"), "e86f823d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor108"), "e828823d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor110"), "e88c803d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor112"), "e876803d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor114"), "e82f803d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor116"), "e8ee7b3d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor118"), "e8a77b3d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor120"), "e80b7a3d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor122"), "e8f5793d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor124"), "e8ae793d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor126"), "e812783d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor128"), "e8fc773d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor130"), "e8b5773d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor132"), "e819763d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor134"), "e84d743d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor136"), "e837743d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor138"), "e8f0733d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor140"), "e857723d06", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor142"), "e841723d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor144"), "e8fa713d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor146"), "e83d703d06", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor148"), "e8f66f3d06", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor150"), "e80f65e705", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor152"), "e83864e705", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor154"), "e8762ee705", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor156"), "e8316ee005", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor158"), "e81315de05", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor160"), "e846a28a05", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor162"), "e8fc50ba03", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor164"), "e84210a502", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("AcbSitesAcbSitesAnchor166"), "e85549a400", K_ACB_COND_EXEC, sym("AcbSitesAcbImportsSite9")),
    (sym("AcbSitesAcbSitesAnchor168"), "e87948a400", K_ACB_JUMP, sym("AcbSitesAcbImportsSite7")),
    (sym("AcbSitesAcbSitesAnchor170"), "e8203fa400", K_ACB_SUBMIT, sym("AcbSitesAcbImportsSite8")),
    (sym("AcbSitesAcbSitesAnchor172"), "e899e8a200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor174"), "e852e8a200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor176"), "e846e8a200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor178"), "e8ffe7a200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor180"), "e8b5e6a200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor182"), "e86ee6a200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor184"), "e83ce6a200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor186"), "e8f5e5a200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor188"), "e8d1e5a200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor190"), "e88ae5a200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor192"), "e8f08aa100", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor194"), "e8a47d3a00", K_ACB_SUBMIT, sym("AcbSitesAcbImportsSite8")),
    (sym("AcbSitesAcbSitesAnchor196"), "e8473e0400", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor198"), "e874810300", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor200"), "e8d4800300", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor202"), "e8b77b0300", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor204"), "e8297b0300", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor206"), "e8607a0300", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor208"), "e8067a0300", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor210"), "e896df0200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor212"), "e86bdf0200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor214"), "e843df0200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor216"), "e881d40200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor218"), "e8e9d20200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor220"), "e88ad20200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor222"), "e826d20200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor224"), "e893cf0200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor226"), "e88acd0200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor228"), "e824c50200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor230"), "e8fdc40200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor232"), "e8fcb80200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor234"), "e8afb80200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor236"), "e852b80200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor238"), "e8d7b50200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor240"), "e8d4b30200", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor242"), "e84eaf0200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor244"), "e807af0200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor246"), "e814ad0200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor248"), "e8cdac0200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor250"), "e80eac0200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor252"), "e8c7ab0200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor254"), "e8f1a90200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor256"), "e8aaa90200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor258"), "e84fa90200", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor260"), "e808a90200", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor262"), "e850720100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor264"), "e818720100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor266"), "e83c710100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor268"), "e8e5630100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor270"), "e8ae600100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor272"), "e87a600100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor274"), "e8fa5f0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor276"), "e8335f0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor278"), "e8e85b0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor280"), "e8865b0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor282"), "e8375b0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor284"), "e8d0560100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor286"), "e8a0560100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor288"), "e878560100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor290"), "e816560100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor292"), "e8dd550100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor294"), "e8fc440100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor296"), "e8b5440100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor298"), "e8cc440100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor300"), "e885440100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor302"), "e8a3440100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor304"), "e85c440100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor306"), "e84c440100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor308"), "e8fb430100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor310"), "e8fa430100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor312"), "e8b3430100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor314"), "e825320100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor316"), "e8de310100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor318"), "e822310100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor320"), "e8db300100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor322"), "e8a52d0100", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor324"), "e83a2d0100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor326"), "e8f32c0100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor328"), "e89d2c0100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor330"), "e8562c0100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor332"), "e8361e0100", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor334"), "e89c1d0100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor336"), "e8551d0100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor338"), "e83b1d0100", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor340"), "e8f41c0100", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor342"), "e807110100", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor344"), "e8690b0100", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor346"), "e8e2f20000", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor348"), "e89bf20000", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor350"), "e866f10000", K_ACB_DISPATCH_RAW, sym("AcbSitesAcbImportsSite5")),
    (sym("AcbSitesAcbSitesAnchor352"), "e84af10000", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("AcbSitesAcbSitesAnchor354"), "e803f10000", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    (sym("AcbSitesAcbSitesAnchor356"), "e85acf0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor358"), "e80acf0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor360"), "e8d3ce0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor362"), "e81fc20000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor364"), "e8e9c10000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor366"), "e849bf0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor368"), "e815bf0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor370"), "e82bbd0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor372"), "e8c9bc0000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor374"), "e851b80000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor376"), "e826b80000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor378"), "e804b80000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor380"), "e8d2b70000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
    (sym("AcbSitesAcbSitesAnchor382"), "e86cb60000", K_ACB_WRITE_DATA, sym("AcbSitesAcbImportsSite6")),
)

ACB_IMPORTS = {
    K_ACB_EVENT: sym("AcbSitesAcbImportsSite2"), K_ACB_ACQUIRE: sym("AcbSitesAcbImportsSite3"), K_ACB_WAIT_REG_MEM: sym("AcbSitesAcbImportsSite4"),
    K_ACB_DISPATCH_RAW: sym("AcbSitesAcbImportsSite5"), K_ACB_WRITE_DATA: sym("AcbSitesAcbImportsSite6"), K_ACB_JUMP: sym("AcbSitesAcbImportsSite7"),
    K_ACB_SUBMIT: sym("AcbSitesAcbImportsSite8"), K_ACB_COND_EXEC: sym("AcbSitesAcbImportsSite9"),
}


def emit_encoder_entry(base, iat):
    """Entry hook: 1 = native (return to the caller, the encoder is void),
    0 = replay the 8-byte prologue and continue at 0634E718, else UD2."""
    t = _Thunk(base, _pe(ENCODER_ENTRY), ENCODER_PROLOGUE, {"sync": iat})
    t.emit("488bb42400020000")  # RSI = saved register frame
    t.image()                    # RDI = image
    t.emit("ba" + K_ACB_DISPATCH_ENTRY.to_bytes(4, "little").hex())
    t.emit("b9" + ENCODER_ENTRY.to_bytes(4, "little").hex())
    t.call("sync")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    t.replay()                   # stock: original prologue, resume at entry + 8
    t.at("native")
    t.restore()
    t.emit("c3")
    return t.finish()


def check_acb_sites(read_bytes):
    for elf, original, kind, stub in ACB_SITES:
        raw = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected ACB call-site bytes at ELF {elf:#x}")
        if raw[0] != 0xE8 or (elf + 5 + struct.unpack("<i", raw[1:])[0]) & 0xFFFFFFFF != stub:
            raise ValueError(f"ACB call site {elf:#x} does not call {stub:#x}")
        if ACB_IMPORTS[kind] != stub:
            raise ValueError(f"ACB kind {kind} does not match import {stub:#x} at {elf:#x}")
    raw = bytes.fromhex(ENCODER_PROLOGUE)
    if read_bytes(_pe(ENCODER_ENTRY), len(raw)) != raw:
        raise ValueError(f"Unexpected ACB dispatch encoder prologue at ELF {ENCODER_ENTRY:#x}")
