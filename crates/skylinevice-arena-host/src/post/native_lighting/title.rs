//! Title-memory snapshot the lighting passes select from (wave 2-B3, S6b T2).
//!
//! `NativePass::gate` only sees the `EngineGlobals` gate cells. The lighting
//! passes also branch on pointer-chased engine state (settings objects, the
//! cascade view, the cascade scene state ring, the classifier owner, the RT
//! laser manager). Those reads are taken once per pass from title memory
//! through [`TitleRead`], never written back, and every address below is an
//! ELF VA verified against the retail ELF (`_decomp/ps5-retail/eboot.elf`,
//! llvm-objdump, r374). [R] = read from the disassembly at the cited site.

use anyhow::{Context, Result, ensure};

/// ELF VA -> PE RVA under the executing base (`PE RVA = VA + 0x10000`).
pub const PE_BIAS: usize = sv_frame::frame_graph::gates::PE_BIAS;

/// [R 019850C7] `mov r15,[0D7000F0]`: legacy deferred lighting settings.
pub const LEGACY_SETTINGS_CELL: u32 = 0x0D70_00F0;
/// [R 019850CE..D8] `vucomiss [r15+60h], 0; jbe 01986D53` (body skipped).
pub const LEGACY_INTENSITY: u64 = 0x60;
/// [R 019850A0:325] child body executes only when settings+120 == 1.
pub const LEGACY_BODY_ENABLE: u64 = 0x78;

/// [R 0369F971] `mov rdi,[0BED0AC8]; call RenderCascadeShadowPrepass`.
pub const CASCADE_VIEW_CELL: u32 = 0x0BED_0AC8;
/// [R 0644F760 pseudo-C] `if (*(u8*)(a1+18936) || *(u8*)(a1+18935) == 1)`.
pub const CASCADE_ENABLE: u64 = 0x49F8;
pub const CASCADE_ENABLE_ALT: u64 = 0x49F7;
/// [R] cascade loop count `min(dword a1+18908, dword a1+18904)`, clamped to 3.
pub const CASCADE_COUNT_A: u64 = 0x49D8;
pub const CASCADE_COUNT_B: u64 = 0x49DC;

/// `CascadeShadowSceneState` (stride 0x3360, parity `dword 0BED0A50 ^ 1`).
pub const SCENE_STATE: u32 = 0x0BE8_5980;
pub const SCENE_STATE_STRIDE: u64 = 0x3360;
pub const SCENE_PARITY_CELL: u32 = 0x0BED_0A50;
/// [R 036A5155] `test byte [state + 61B0h], 1` (classification),
/// [R 0644F760] `& 2` (prepass `sub_8212500`), [R 036BA9AB] `& 4` (reveal).
pub const SCENE_FLAGS: u64 = 0x61B0;

/// `CascadeShadowAuxResourceRecordRoot`: [R 0369F5F1..F609, 0369F816] the
/// MV-local flag `[rsp+10h] = ([C167830]+248h != 0) & (dword [C167830]+8 != 0)`.
pub const AUX_ROOT_CELL: u32 = 0x0C16_7830;
pub const AUX_ROOT_RECORD: u64 = 0x248;
pub const AUX_ROOT_COUNT: u64 = 0x8;

/// `CascadeShadowClassifierOwner`: [R 036ABBF0..C03] null or `+108h != 1`
/// calls `RenderCascadeShadowComposite`, else the async/reveal arm 036BA937.
pub const CLASSIFIER_OWNER_CELL: u32 = 0x0BE8_46A8;
pub const CLASSIFIER_ASYNC: u64 = 0x108;

/// `g_laserLightManager_candidate`: [R 062F8B8C..BBC, 062FB88A..B89D].
pub const LASER_MANAGER_CELL: u32 = 0x0BED_1BF8;

/// Range 81 diversion count (not a pass-table gate cell): [R 036B7B54].
pub const CONTEXT_DIVERSION_COUNT: u32 = 0x0B42_3420;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Addr {
    /// A title global at its ELF VA.
    Global(u32),
    /// An absolute guest pointer loaded from title memory.
    Ptr(u64),
}

/// Checked reads of title memory. An unreadable span is an error, never 0.
pub trait TitleRead {
    fn bytes(&self, addr: Addr, out: &mut [u8]) -> Result<()>;

    fn u8(&self, addr: Addr) -> Result<u8> {
        let mut b = [0u8; 1];
        self.bytes(addr, &mut b)?;
        Ok(b[0])
    }
    fn u32(&self, addr: Addr) -> Result<u32> {
        let mut b = [0u8; 4];
        self.bytes(addr, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    fn u64(&self, addr: Addr) -> Result<u64> {
        let mut b = [0u8; 8];
        self.bytes(addr, &mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    fn f32(&self, addr: Addr) -> Result<f32> {
        Ok(f32::from_bits(self.u32(addr)?))
    }
}

/// The mapped title image of the running process.
#[derive(Clone, Copy, Debug)]
pub struct LiveTitle {
    pub image: usize,
}

impl TitleRead for LiveTitle {
    fn bytes(&self, addr: Addr, out: &mut [u8]) -> Result<()> {
        let at = match addr {
            Addr::Global(va) => {
                ensure!(self.image != 0, "native lighting has no title image bound");
                self.image + PE_BIAS + va as usize
            }
            Addr::Ptr(pointer) => {
                ensure!(pointer != 0, "null title pointer");
                pointer as usize
            }
        };
        sv_core::startup_title_memory::read_title_memory(at as *const u8, out)
            .with_context(|| format!("title read {addr:x?}"))
    }
}

/// RT laser manager state for the deferred_tiled laser variant choice.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LaserManager {
    /// `[0BED1BF8] != 0`.
    pub present: bool,
    /// `[[mgr+8]] != 0` (main RT scene has content).
    pub scene: bool,
    /// `dword mgr+0xAC | dword mgr+0x9C`.
    pub rt_bits: u32,
    /// `[mgr+0xD8] != 0 && dword [mgr+0xD8]+0x114 != 0`.
    pub secondary: bool,
}

/// One read of everything the T2 passes branch on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightingSnapshot {
    /// `[[0D7000F0]+0x60]`; `None` when the settings object is null.
    pub legacy_intensity: Option<f32>,
    /// Independent child-body gate, sampled with the same settings owner.
    pub legacy_body_enable: u8,
    /// `[0BED0AC8]` (the prepass argument).
    pub cascade_view: u64,
    pub cascade_enable: u8,
    pub cascade_enable_alt: u8,
    pub cascade_counts: [u32; 2],
    /// `dword 0BED0A50`.
    pub scene_parity: u32,
    /// Flags dword of the selected `CascadeShadowSceneState` slot.
    pub scene_flags: u32,
    /// MV-local `[rsp+10h]` flag from the aux record root.
    pub aux_record_ready: bool,
    /// `[0BE846A8]` and its `+0x108` byte.
    pub classifier_owner: u64,
    pub classifier_async: u8,
    pub laser: LaserManager,
    /// `dword 0B423420`.
    pub context_diversion_count: u32,
}

impl LightingSnapshot {
    /// Reads the snapshot. Null pointers are values (they select stock arms);
    /// unreadable non-null spans are errors.
    pub fn capture(title: &dyn TitleRead) -> Result<Self> {
        let mut s = Self::default();
        let settings = title.u64(Addr::Global(LEGACY_SETTINGS_CELL))?;
        if settings != 0 {
            s.legacy_intensity = Some(title.f32(Addr::Ptr(settings + LEGACY_INTENSITY))?);
            s.legacy_body_enable = title.u8(Addr::Ptr(settings + LEGACY_BODY_ENABLE))?;
        }
        s.cascade_view = title.u64(Addr::Global(CASCADE_VIEW_CELL))?;
        if s.cascade_view != 0 {
            let v = s.cascade_view;
            s.cascade_enable = title.u8(Addr::Ptr(v + CASCADE_ENABLE))?;
            s.cascade_enable_alt = title.u8(Addr::Ptr(v + CASCADE_ENABLE_ALT))?;
            s.cascade_counts = [
                title.u32(Addr::Ptr(v + CASCADE_COUNT_A))?,
                title.u32(Addr::Ptr(v + CASCADE_COUNT_B))?,
            ];
        }
        s.scene_parity = title.u32(Addr::Global(SCENE_PARITY_CELL))?;
        s.scene_flags = title.u32(Addr::Global(scene_flags_va(s.scene_parity)))?;
        let aux = title.u64(Addr::Global(AUX_ROOT_CELL))?;
        if aux != 0 {
            s.aux_record_ready = title.u64(Addr::Ptr(aux + AUX_ROOT_RECORD))? != 0
                && title.u32(Addr::Ptr(aux + AUX_ROOT_COUNT))? != 0;
        }
        s.classifier_owner = title.u64(Addr::Global(CLASSIFIER_OWNER_CELL))?;
        if s.classifier_owner != 0 {
            s.classifier_async = title.u8(Addr::Ptr(s.classifier_owner + CLASSIFIER_ASYNC))?;
        }
        let mgr = title.u64(Addr::Global(LASER_MANAGER_CELL))?;
        if mgr != 0 {
            s.laser.present = true;
            let scene = title.u64(Addr::Ptr(mgr + 0x8))?;
            s.laser.scene = scene != 0 && title.u64(Addr::Ptr(scene))? != 0;
            s.laser.rt_bits = title.u32(Addr::Ptr(mgr + 0xAC))? | title.u32(Addr::Ptr(mgr + 0x9C))?;
            let secondary = title.u64(Addr::Ptr(mgr + 0xD8))?;
            s.laser.secondary = secondary != 0 && title.u32(Addr::Ptr(secondary + 0x114))? != 0;
        }
        s.context_diversion_count = title.u32(Addr::Global(CONTEXT_DIVERSION_COUNT))?;
        Ok(s)
    }
}

/// ELF VA of the flags dword of slot `parity ^ 1`, computed exactly as stock
/// (`movslq; xor 1; imul 3360h`, no range check: the read itself is checked).
pub fn scene_flags_va(parity: u32) -> u32 {
    let slot = i64::from(parity as i32) ^ 1;
    (i64::from(SCENE_STATE) + slot * SCENE_STATE_STRIDE as i64 + SCENE_FLAGS as i64) as u32
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::collections::HashMap;

    /// Sparse title: globals read 0 when unset, unset pointer bytes fault.
    #[derive(Default)]
    pub(crate) struct FakeTitle {
        bytes: HashMap<Addr, u8>,
    }

    impl FakeTitle {
        pub(crate) fn put(&mut self, addr: Addr, value: &[u8]) {
            for (i, b) in value.iter().enumerate() {
                let at = match addr {
                    Addr::Global(va) => Addr::Global(va + i as u32),
                    Addr::Ptr(p) => Addr::Ptr(p + i as u64),
                };
                self.bytes.insert(at, *b);
            }
        }
        pub(crate) fn put_u8(&mut self, addr: Addr, v: u8) {
            self.put(addr, &[v]);
        }
        pub(crate) fn put_u32(&mut self, addr: Addr, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }
        pub(crate) fn put_u64(&mut self, addr: Addr, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }
        pub(crate) fn put_f32(&mut self, addr: Addr, v: f32) {
            self.put(addr, &v.to_bits().to_le_bytes());
        }
    }

    impl TitleRead for FakeTitle {
        fn bytes(&self, addr: Addr, out: &mut [u8]) -> Result<()> {
            for (i, slot) in out.iter_mut().enumerate() {
                let at = match addr {
                    Addr::Global(va) => Addr::Global(va + i as u32),
                    Addr::Ptr(p) => Addr::Ptr(p + i as u64),
                };
                *slot = match (self.bytes.get(&at), at) {
                    (Some(b), _) => *b,
                    (None, Addr::Global(_)) => 0,
                    (None, Addr::Ptr(p)) => anyhow::bail!("unmapped fake pointer byte {p:#x}"),
                };
            }
            Ok(())
        }
    }
}
