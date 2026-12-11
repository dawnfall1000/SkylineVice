//! Native job scope (spec S5 D2.2, section 7): the title-visible TLS markers
//! `BeginRenderPhaseJob` 011F6070 / `EndRenderPhaseJob` write, held as native
//! state and mirrored into title memory through `TitleMarkers`.

/// Main-view job body (`MainViewRenderPhase_ExecuteJob`).
pub const MAIN_VIEW_JOB_FN: u32 = 0x0369E590;

/// Title-visible marker cells a job scope sets and restores.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScopeMarkers {
    /// TLS `[fs:0-0xA3C]`: 1 inside the main-view job (saved at `[rsp+0xBC]`).
    pub main_view: u32,
    /// `xmmword_E6B4650[tid]`: the 16 bytes at `phaseObj+12`.
    pub phase_block: [u64; 2],
    /// TLS `fs:-4796`: `(vtbl[-17] & 4) != 0` of the phase object.
    pub vtable_flag: u8,
    /// TLS `[fs:0-0x20]`: active camera (011F5B30 writes 0 at its end).
    pub active_camera: u64,
}

/// Reads/writes the marker cells of the current render thread.
pub trait TitleMarkers {
    fn load(&self) -> ScopeMarkers;
    fn store(&mut self, markers: &ScopeMarkers);
}

/// One open job scope. Dropping without `end` leaves the markers set (the
/// owner must call `end`; a failing owner stops the title anyway).
#[derive(Debug)]
#[must_use = "a job scope restores the title markers in end()"]
pub struct JobScope {
    pub job_type: u32,
    pub phase_object: u64,
    saved: ScopeMarkers,
}

impl JobScope {
    /// Native `BeginRenderPhaseJob(phaseObj, type, 1)` marker half. The phase
    /// object's vtable slot +0x48 (game-core virtual) is the caller's to run.
    pub fn begin(
        job_type: u32,
        phase_object: u64,
        phase_block: [u64; 2],
        vtable_flag: bool,
        markers: &mut dyn TitleMarkers,
    ) -> Self {
        let saved = markers.load();
        let mut now = saved;
        now.phase_block = phase_block;
        now.vtable_flag = u8::from(vtable_flag);
        markers.store(&now);
        Self { job_type, phase_object, saved }
    }

    /// Main-view prologue: TLS A3C = 1 until `end`.
    pub fn enter_main_view(&self, markers: &mut dyn TitleMarkers) {
        let mut now = markers.load();
        now.main_view = 1;
        markers.store(&now);
    }

    /// Restores every marker saved at `begin`.
    pub fn end(self, markers: &mut dyn TitleMarkers) {
        markers.store(&self.saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Cells(ScopeMarkers);
    impl TitleMarkers for Cells {
        fn load(&self) -> ScopeMarkers {
            self.0
        }
        fn store(&mut self, markers: &ScopeMarkers) {
            self.0 = *markers;
        }
    }

    #[test]
    fn job_scope_markers_restore() {
        let before = ScopeMarkers { main_view: 7, phase_block: [1, 2], vtable_flag: 0, active_camera: 0xCAFE };
        let mut cells = Cells(before);
        let scope = JobScope::begin(1, 0x1000, [0xAA, 0xBB], true, &mut cells);
        assert_eq!(cells.0.phase_block, [0xAA, 0xBB]);
        assert_eq!(cells.0.vtable_flag, 1);
        scope.enter_main_view(&mut cells);
        assert_eq!(cells.0.main_view, 1);
        scope.end(&mut cells);
        assert_eq!(cells.0, before);
    }

    #[test]
    fn nested_scopes_unwind_in_order() {
        let mut cells = Cells::default();
        let outer = JobScope::begin(1, 0x10, [1, 1], false, &mut cells);
        let inner = JobScope::begin(15, 0x20, [2, 2], true, &mut cells);
        inner.end(&mut cells);
        assert_eq!(cells.0.phase_block, [1, 1]);
        outer.end(&mut cells);
        assert_eq!(cells.0, ScopeMarkers::default());
    }
}
