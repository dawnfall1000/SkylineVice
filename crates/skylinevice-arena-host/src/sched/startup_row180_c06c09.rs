//! C06-C09 callers of the texfamily creator `01BC6540` (ELF VAs; PE RVA = VA + 0x10000).
//!
//! `startup_prim_texfamily` serves a `01BC6540` caller natively unless its return word is in
//! `EXISTING_ARM_RETURNS` (deny list). For the 58 stock callers inside the four row-180 indirect
//! lighting / volume builders (C06 `04248F00` 14 sites, C07 `062FEDB0` 23, C08 `063263F0` 15, C09
//! `041EA650` 6) this module records, per call site, what the engine passes and whether every
//! reader of the published root/backing cells is lowered or replay-safe for a native root
//! (`+24` data VA = 0, `+18` registry id = 0, console descriptor words absent, inline view token
//! at `backing+0x28 -> +0x18`). Verdicts come from the ELF (static, no boot); see
//! `target/handoff-row180-c06c09.md` for the evidence and the open reader list.
//!
//! * `Keyed`   engine key `edi != 0`: texfamily replays stock (transient arm `040D4180` + queue
//!   `0E3D1F18`, no native owner anywhere). Not admitted.
//! * `Format`  engine format not served by texfamily (title lane route is not identity, `0x57`):
//!   texfamily would replay stock whatever is admitted here. Not admitted.
//! * `Readers` at least one reader function of the published cells dereferences console words
//!   that a native root leaves empty (`open` lists them). Not admitted.
//! * `Admit`   every reader is the family creator, its teardown, a bookkeeping reader guarded by
//!   the engine's own `id-1 < [0E7BBC50]` test (native `+18 == 0` skips it) or a bind-slot
//!   pointer copy. A dynamic key stays gated at run time by texfamily itself (non-zero => stock).
//!
//! Policy hook for the owner: `admits(ret)`. It is `true` for every return word that is not one
//! of the 58 sites. For a site it is `true` unless strict mode is on and the verdict is not
//! `Admit`. Strict mode is off by default (current behaviour: all 58 reach texfamily).

use crate::startup_prim_texfamily::formats::engine_format_to_vk;
use ash::vk;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    C06,
    C07,
    C08,
    C09,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Zero,
    Const(u32),
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Admit,
    Keyed,
    Format,
    Readers,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Site {
    /// ELF return word of the `call 01BC6540` (call site + 5).
    pub ret: u32,
    pub family: Family,
    pub key: Key,
    /// Engine description byte `+6`: 0 = 1D, 1 = 2D, 2 = cube, 3 = 3D.
    pub kind: u8,
    /// Engine format code (`+7`), recovered from the `0xFFkkff`-style dword store before the call.
    pub fmt: u8,
    pub verdict: Verdict,
    /// Reader functions of the published root/view cells (IDA xrefs of the cells), ELF VAs.
    pub readers: &'static [u32],
    /// Readers that still dereference console state for a native root.
    pub open: &'static [u32],
}

pub(crate) static SITES: std::sync::LazyLock<Vec<Site>> = std::sync::LazyLock::new(|| {
    // Reader/open lists are leaked once so `Site` keeps its `&'static` fields.
    fn l(v: Vec<u32>) -> &'static [u32] {
        Box::leak(v.into_boxed_slice())
    }
    vec![
    Site { ret: 0x041EA7EC, family: Family::C09, key: Key::Zero, kind: 1, fmt: 0x1C, verdict: Verdict::Admit,
           readers: l(vec![0x0023B280, 0x00936A50, 0x041EA650, 0x0633A1F0, sv_core::sym!("DispatchRetailWeatheringCompute_Candidate") as u32]),
           open: l(vec![]) },
    Site { ret: 0x041EA8AD, family: Family::C09, key: Key::Zero, kind: 1, fmt: 0x1C, verdict: Verdict::Admit,
           readers: l(vec![0x0023B280, 0x00936A50, 0x041EA650, 0x0633A1F0, sv_core::sym!("DispatchRetailWeatheringCompute_Candidate") as u32]),
           open: l(vec![]) },
    Site { ret: 0x041EABAA, family: Family::C09, key: Key::Const(0x44000C), kind: 1, fmt: 0x36, verdict: Verdict::Keyed,
           readers: l(vec![0x0093C190, 0x0134ECF0, sv_core::sym!("WitnessR51S3WitnessU4FrameJobEntry1") as u32, 0x041EA650, 0x0633A1F0]),
           open: l(vec![]) },
    Site { ret: 0x041EAC4A, family: Family::C09, key: Key::Const(0x300028), kind: 0, fmt: 0x00, verdict: Verdict::Keyed,
           readers: l(vec![0x0134ECF0, 0x041EA650, 0x0633A1F0]),
           open: l(vec![]) },
    Site { ret: 0x041EACEA, family: Family::C09, key: Key::Const(0x6E0028), kind: 0, fmt: 0x00, verdict: Verdict::Keyed,
           readers: l(vec![sv_core::sym!("WitnessR51S3WitnessU4FrameJobEntry1") as u32, 0x0164DB80, 0x01652EC0, 0x041EA650, 0x0633A1F0, 0x06427070, 0x06428460]),
           open: l(vec![0x0164DB80, 0x01652EC0, 0x06427070, 0x06428460]) },
    Site { ret: 0x041EB0C2, family: Family::C09, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0315CB80, 0x041EA650, 0x062FDBB0, 0x062FDC60, 0x0633A1F0, sv_core::sym!("WitnessR25WitnessGenWeatheringCommonBodyEntry31") as u32]),
           open: l(vec![0x062FDBB0]) },
    Site { ret: 0x04249131, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x36, verdict: Verdict::Readers,
           readers: l(vec![0x00935220, 0x0369E590, 0x04248F00, 0x0630E970, 0x063129F0, 0x06313790, 0x0631E720, 0x064729A0]),
           open: l(vec![0x0369E590, 0x0631E720]) },
    Site { ret: 0x042492A5, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x02557720, 0x0369E590, 0x04248F00, 0x0630E970, 0x0631E720]),
           open: l(vec![0x02557720, 0x0369E590, 0x0631E720]) },
    Site { ret: 0x042493F4, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x00935220, 0x02557720, 0x0369E590, 0x04248F00, 0x0630E970, 0x0631E720]),
           open: l(vec![0x02557720, 0x0369E590, 0x0631E720]) },
    Site { ret: 0x04249559, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x00935220, 0x02557720, 0x0369E590, 0x04248F00, 0x0630E970, 0x0631E720]),
           open: l(vec![0x02557720, 0x0369E590, 0x0631E720]) },
    Site { ret: 0x042496C3, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x00935220, 0x02557720, 0x04248F00, 0x0630E970, 0x0631E720]),
           open: l(vec![0x02557720, 0x0631E720]) },
    Site { ret: 0x04249A98, family: Family::C06, key: Key::Zero, kind: 3, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0315CB80, 0x04248F00, 0x0630E970, 0x0631E720]),
           open: l(vec![0x0631E720]) },
    Site { ret: 0x04249B96, family: Family::C06, key: Key::Zero, kind: 3, fmt: 0x3E, verdict: Verdict::Readers,
           readers: l(vec![0x04248F00, 0x0630E970, 0x0631E720, 0x06321EC0]),
           open: l(vec![0x0631E720]) },
    Site { ret: 0x04249ED1, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x36, verdict: Verdict::Readers,
           readers: l(vec![0x00227D50, 0x002282F0, 0x00228780, 0x00928D20, 0x0092D0E0, 0x00935220, 0x02557720, 0x0369E590, 0x04248F00, 0x0630E970, 0x06318840, 0x06319F50, 0x0631A4D0, 0x0631E720, 0x063C4670, 0x064729A0]),
           open: l(vec![0x02557720, 0x0369E590, 0x06319F50, 0x0631A4D0, 0x0631E720]) },
    Site { ret: 0x04249FCD, family: Family::C06, key: Key::Zero, kind: 1, fmt: 0x1A, verdict: Verdict::Readers,
           readers: l(vec![0x00228780, 0x00935220, 0x0369E590, 0x04248F00, 0x0630E970, 0x06319F50, 0x0631A4D0, 0x0631E720]),
           open: l(vec![0x0369E590, 0x06319F50, 0x0631A4D0, 0x0631E720]) },
    Site { ret: 0x0424A23E, family: Family::C06, key: Key::Zero, kind: 3, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0315CB80, 0x0369E590, 0x04248F00, 0x0630E970, 0x0631A4D0]),
           open: l(vec![0x0369E590, 0x0631A4D0]) },
    Site { ret: 0x0424A33C, family: Family::C06, key: Key::Zero, kind: 3, fmt: 0x3E, verdict: Verdict::Readers,
           readers: l(vec![0x0369E590, 0x04248F00, 0x0630E970, 0x063144E0, 0x0631A4D0]),
           open: l(vec![0x0369E590, 0x0631A4D0]) },
    Site { ret: 0x0424A82C, family: Family::C06, key: Key::Dynamic, kind: 3, fmt: 0x1A, verdict: Verdict::Readers,
           readers: l(vec![0x00207390, 0x0021F2D0, 0x002273D0, 0x00227A90, 0x00928D20, 0x0092D0E0, 0x0369E590, 0x04248F00, 0x0630E970]),
           open: l(vec![0x00207390, 0x0021F2D0, 0x0369E590]) },
    Site { ret: 0x0424A930, family: Family::C06, key: Key::Dynamic, kind: 3, fmt: 0x1C, verdict: Verdict::Readers,
           readers: l(vec![0x0021F2D0, 0x002273D0, 0x00227A90, 0x00928D20, 0x0092D0E0, 0x0369E590, 0x04248F00, 0x0630E970]),
           open: l(vec![0x0021F2D0, 0x0369E590]) },
    Site { ret: 0x0424AB32, family: Family::C06, key: Key::Const(0x490047), kind: 3, fmt: 0x36, verdict: Verdict::Keyed,
           readers: l(vec![0x002273D0, 0x0369E590, 0x04248F00, 0x0630E970, 0x0631D1A0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x062FF19D, family: Family::C07, key: Key::Const(0x510046), kind: 1, fmt: 0x18, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x0092D0E0, 0x00937290, 0x01648150, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x06304050, 0x0630C720]),
           open: l(vec![0x01648150, 0x0369E590]) },
    Site { ret: 0x062FF29E, family: Family::C07, key: Key::Const(0x510046), kind: 1, fmt: 0x22, verdict: Verdict::Keyed,
           readers: l(vec![0x0369E590, 0x062FEDB0, 0x06301DE0, 0x06304050, 0x0630D1D0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x062FF36C, family: Family::C07, key: Key::Const(0x4B004A), kind: 1, fmt: 0x22, verdict: Verdict::Keyed,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x0630D1D0]),
           open: l(vec![]) },
    Site { ret: 0x062FF930, family: Family::C07, key: Key::Const(0x490046), kind: 1, fmt: 0x2A, verdict: Verdict::Keyed,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x06308CA0]),
           open: l(vec![0x06308CA0]) },
    Site { ret: 0x062FFA3D, family: Family::C07, key: Key::Const(0x490046), kind: 1, fmt: 0x36, verdict: Verdict::Keyed,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x06308CA0]),
           open: l(vec![0x06308CA0]) },
    Site { ret: 0x062FFCDA, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0369E590, 0x062FEDB0, 0x06301DE0, 0x063051F0, 0x06308CA0]),
           open: l(vec![0x0369E590, 0x063051F0, 0x06308CA0]) },
    Site { ret: 0x062FFFAC, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x36, verdict: Verdict::Readers,
           readers: l(vec![0x00256170, 0x0092D0E0, 0x00937290, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x063051F0, 0x06308CA0]),
           open: l(vec![0x0369E590, 0x063051F0, 0x06308CA0]) },
    Site { ret: 0x063001F5, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0092D0E0, 0x00937290, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x0630D1D0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x0630032D, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x0091B310, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0092D0E0, 0x00937290, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x063051F0, 0x0630D1D0, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0369E590, 0x063051F0]) },
    Site { ret: 0x06300465, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x36, verdict: Verdict::Readers,
           readers: l(vec![0x0091B310, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0092D0E0, 0x00937290, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x06304050, 0x063051F0, 0x0630D1D0, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0369E590, 0x063051F0]) },
    Site { ret: 0x06300562, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x31, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x06304050, 0x06308CA0, 0x0630D1D0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![0x0369E590, 0x06308CA0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x06300652, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x3E, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x00256170, 0x0092D0E0, 0x00937290, 0x01648150, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x06304050, 0x06308CA0, 0x0630C720, 0x0630D1D0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![0x01648150, 0x0369E590, 0x06308CA0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x06300966, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x39, verdict: Verdict::Readers,
           readers: l(vec![0x0369E590, 0x062FEDB0, 0x06301DE0, 0x0630D1D0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x06300AD6, family: Family::C07, key: Key::Const(0x4A0049), kind: 1, fmt: 0x2A, verdict: Verdict::Keyed,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x06308CA0]),
           open: l(vec![0x06308CA0]) },
    Site { ret: 0x06300C54, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x063051F0]),
           open: l(vec![0x063051F0]) },
    Site { ret: 0x06300D2D, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x29, verdict: Verdict::Readers,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x063051F0]),
           open: l(vec![0x063051F0]) },
    Site { ret: 0x06300E02, family: Family::C07, key: Key::Zero, kind: 1, fmt: 0x29, verdict: Verdict::Readers,
           readers: l(vec![0x062FEDB0, 0x06301DE0, 0x063051F0]),
           open: l(vec![0x063051F0]) },
    Site { ret: 0x06300FA1, family: Family::C07, key: Key::Const(0x4A004A), kind: 1, fmt: 0x39, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x0630C720, 0x0630D1D0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x063012AB, family: Family::C07, key: Key::Const(0x4A0046), kind: 1, fmt: 0x1C, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x063051F0, 0x0630C720]),
           open: l(vec![0x0369E590, 0x063051F0]) },
    Site { ret: 0x063018AD, family: Family::C07, key: Key::Const(0x4A004A), kind: 1, fmt: 0x2A, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x0092D0E0, 0x00937290, 0x0369E590, 0x062FEDB0, 0x06301DE0, 0x0630C720, 0x0630D1D0]),
           open: l(vec![0x0369E590]) },
    Site { ret: 0x063019BD, family: Family::C07, key: Key::Const(0x4A004A), kind: 1, fmt: 0x1A, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x062FEDB0, 0x06301DE0, 0x0630C720, 0x0630D1D0]),
           open: l(vec![]) },
    Site { ret: 0x06301A86, family: Family::C07, key: Key::Const(0x4A004A), kind: 1, fmt: 0x1A, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x062FEDB0, 0x06301DE0, 0x0630C720, 0x0630D1D0]),
           open: l(vec![]) },
    Site { ret: 0x06301B4F, family: Family::C07, key: Key::Const(0x4A004A), kind: 1, fmt: 0x3E, verdict: Verdict::Keyed,
           readers: l(vec![0x00256170, 0x062FEDB0, 0x06301DE0, 0x0630C720, 0x0630D1D0]),
           open: l(vec![]) },
    Site { ret: 0x0632702D, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x22, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite2") as u32, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, sv_core::sym!("RtTraceRecorderWindowsSite4") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, 0x06336160, sv_core::sym!("RtTraceRecorderWindowsSite6") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, sv_core::sym!("RtTraceRecorderWindowsSite4") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x0632714A, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x06327252, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x29, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x002299C0, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite2") as u32, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, sv_core::sym!("RtTraceRecorderWindowsSite5") as u32, 0x06336160, sv_core::sym!("RtTraceRecorderWindowsSite6") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, sv_core::sym!("RtTraceRecorderWindowsSite5") as u32]) },
    Site { ret: 0x0632749F, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x002299C0, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x03256CB0, 0x062CA910, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite1") as u32, sv_core::sym!("RtTraceRecorderWindowsSite2") as u32, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, sv_core::sym!("RtTraceRecorderWindowsSite4") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, sv_core::sym!("RtTraceRecorderWindowsSite5") as u32, 0x06336160, sv_core::sym!("RtTraceRecorderWindowsSite6") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x062CA910, sv_core::sym!("RtTraceRecorderWindowsSite4") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, sv_core::sym!("RtTraceRecorderWindowsSite5") as u32]) },
    Site { ret: 0x06327623, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x39, verdict: Verdict::Admit,
           readers: l(vec![0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, 0x06336160]),
           open: l(vec![]) },
    Site { ret: 0x06327FF1, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x57, verdict: Verdict::Format,
           readers: l(vec![0x002292D0, 0x00256170, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0369E590, 0x0630C720, 0x0630D1D0, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x0369E590, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x063280C6, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x57, verdict: Verdict::Format,
           readers: l(vec![0x063263F0, 0x063296C0]),
           open: l(vec![]) },
    Site { ret: 0x06328210, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x0A, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x06328523, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x02349720, 0x062C93B0, 0x062CCE30, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite1") as u32, 0x065153B0]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x062C93B0]) },
    Site { ret: 0x0632882F, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x2A, verdict: Verdict::Readers,
           readers: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x02349720, 0x062C93B0, 0x062CCE30, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite1") as u32, 0x065153B0]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x062C93B0]) },
    Site { ret: 0x06328952, family: Family::C08, key: Key::Const(0x8B006F), kind: 1, fmt: 0x29, verdict: Verdict::Keyed,
           readers: l(vec![0x03256CB0, 0x063263F0, 0x063296C0, 0x06335040]),
           open: l(vec![]) },
    Site { ret: 0x06328ECF, family: Family::C08, key: Key::Dynamic, kind: 1, fmt: 0x2A, verdict: Verdict::Admit,
           readers: l(vec![0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite1") as u32]),
           open: l(vec![]) },
    Site { ret: 0x0632901B, family: Family::C08, key: Key::Const(0x4C004B), kind: 1, fmt: 0x31, verdict: Verdict::Keyed,
           readers: l(vec![0x002292D0, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x063290F9, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x39, verdict: Verdict::Readers,
           readers: l(vec![0x002292D0, sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, 0x063263F0, 0x063296C0, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]),
           open: l(vec![sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, sv_core::sym!("RtTraceRecorderWindowsSite8") as u32]) },
    Site { ret: 0x063291CD, family: Family::C08, key: Key::Zero, kind: 1, fmt: 0x39, verdict: Verdict::Admit,
           readers: l(vec![0x063263F0, 0x063296C0]),
           open: l(vec![]) },
    ]
});

static STRICT: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_strict(on: bool) {
    STRICT.store(on, Ordering::SeqCst);
}

pub(crate) fn strict() -> bool {
    STRICT.load(Ordering::SeqCst)
}

pub(crate) fn site(ret: u32) -> Option<&'static Site> {
    SITES.binary_search_by_key(&ret, |s| s.ret).ok().map(|i| &SITES[i])
}

/// Caller admission consulted by `startup_prim_texfamily::caller_admitted`.
pub(crate) fn admits(ret: u32) -> bool {
    match site(ret) {
        None => true,
        Some(s) => !strict() || s.verdict == Verdict::Admit,
    }
}

/// Vulkan format the title description maps to through the one shared table, restricted to what
/// texfamily actually creates (identity lane route only).
pub(crate) fn vulkan_format(s: &Site) -> Option<vk::Format> {
    engine_format_to_vk(s.fmt, 0).map(|m| m.format)
}

pub(crate) fn image_type(s: &Site) -> Option<vk::ImageType> {
    match s.kind {
        0 => Some(vk::ImageType::TYPE_1D),
        1 | 2 => Some(vk::ImageType::TYPE_2D),
        3 => Some(vk::ImageType::TYPE_3D),
        _ => None,
    }
}

/// Table-internal consistency (also used by the fixture): verdict follows the rules above.
pub(crate) fn verdict_consistent(s: &Site) -> bool {
    let want = if matches!(s.key, Key::Const(_)) {
        Verdict::Keyed
    } else if vulkan_format(s).is_none() {
        Verdict::Format
    } else if !s.open.is_empty() {
        Verdict::Readers
    } else {
        Verdict::Admit
    };
    s.verdict == want && s.open.iter().all(|o| s.readers.contains(o))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_shape() {
        assert_eq!(SITES.len(), 58);
        assert!(SITES.windows(2).all(|w| w[0].ret < w[1].ret));
        let n = |f| SITES.iter().filter(|s| s.family == f).count();
        assert_eq!((n(Family::C06), n(Family::C07), n(Family::C08), n(Family::C09)), (14, 23, 15, 6));
        assert!(SITES.iter().all(verdict_consistent));
        let admitted: Vec<u32> = SITES.iter().filter(|s| s.verdict == Verdict::Admit).map(|s| s.ret).collect();
        assert_eq!(admitted, [0x041E_A7EC, 0x041E_A8AD, 0x0632_7623, 0x0632_8ECF, 0x0632_91CD]);
    }

    #[test]
    fn admission_policy() {
        set_strict(false);
        assert!(SITES.iter().all(|s| admits(s.ret)));
        assert!(admits(0x0123_4567)); // not one of the 58
        set_strict(true);
        assert!(admits(0x0123_4567));
        assert_eq!(SITES.iter().filter(|s| admits(s.ret)).count(), 5);
        set_strict(false);
    }

    #[test]
    fn formats_map_through_the_shared_table() {
        let f = |ret| vulkan_format(site(ret).unwrap());
        assert_eq!(f(0x041E_A7EC), Some(vk::Format::R8G8B8A8_UNORM));
        assert_eq!(f(0x0632_91CD), Some(vk::Format::R16_UINT));
        assert_eq!(f(0x0632_8ECF), Some(vk::Format::R32_UINT));
        assert_eq!(f(0x0632_80C6), None); // 0x57: swizzled lane route, texfamily refuses
        assert_eq!(image_type(site(0x0424_9A98).unwrap()), Some(vk::ImageType::TYPE_3D));
    }
}
