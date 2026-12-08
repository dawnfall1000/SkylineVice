//! Admission for the stock scheduler at ELF 027520B0. This module never
//! consumes the request, changes a state byte, or substitutes a release.
use anyhow::{Result, ensure};

#[derive(Debug, PartialEq, Eq)]
enum ModeWork {
    None,
    Enter,
    Resume,
    Suspend,
    EnterThenSuspend,
    Reset,
}

/// The two byte selectors for 05249A60 in 02752330 and 027520B0.
fn ready_to_prepare(playlist: u8, event_ready: u8, data_ready: u8, clock_ready: u8) -> bool {
    if playlist == 1 {
        event_ready == 1 && data_ready == 1 && clock_ready == 1
    } else {
        event_ready == 1
    }
}

fn transition(bytes: [u8; 8]) -> Result<ModeWork> {
    let [
        current,
        request,
        pending,
        selection,
        playlist,
        event_ready,
        data_ready,
        clock_ready,
    ] = bytes;
    ensure!(current <= 2 && request <= 2, "unmapped mode or request");
    ensure!(bytes[2..].iter().all(|&b| b <= 1), "non-boolean mode flag");
    if pending == 0 || current == request {
        // 031B6BA0 also consults these gates. A no-op request must not
        // admit a live, unowned Timeline draw in steady mode 1.
        ensure!(
            current != 1 || !ready_to_prepare(playlist, event_ready, data_ready, clock_ready),
            "live Timeline draw in 031B6BA0"
        );
        return Ok(ModeWork::None);
    }
    match (current, request) {
        (_, 0) => Ok(ModeWork::Reset),
        (0, 1 | 2) => {
            // 02752330 copies selection to playlist before calling 027523A0.
            // Only selection=1 and (data_ready | (selection ^ 1))=0
            // avoids both the definition lookup and the playlist preparation.
            ensure!(selection == 1 && data_ready == 0, "live entry preparation");
            ensure!(
                !ready_to_prepare(selection, event_ready, data_ready, clock_ready),
                "live playlist setup on entry"
            );
            Ok(if request == 1 {
                ModeWork::Enter
            } else {
                ModeWork::EnterThenSuspend
            })
        }
        (2, 1) => {
            ensure!(
                !ready_to_prepare(playlist, event_ready, data_ready, clock_ready),
                "live playlist setup on resume"
            );
            Ok(ModeWork::Resume)
        }
        (1, 2) => Ok(ModeWork::Suspend),
        _ => unreachable!("bounded unequal modes are exhaustive"),
    }
}

#[derive(Clone, Copy)]
enum ReleaseRoot {
    MovieController,
    AudioGraph,
    CurrentDefinitionHolder,
    NextDefinitionHolder,
}

fn validate_transition(bytes: [u8; 8], root: impl Fn(ReleaseRoot) -> usize) -> Result<ModeWork> {
    let work = transition(bytes)?;
    if matches!(
        work,
        ModeWork::Suspend | ModeWork::EnterThenSuspend | ModeWork::Reset
    ) {
        // 02752E60 branches on only the controller pointer, before it reads
        // the adjacent strong/weak holder. CPU-only entry above cannot fill it.
        ensure!(
            root(ReleaseRoot::MovieController) == 0,
            "live Scaleform controller at 02752E60"
        );
        // 02752570 -> 00E66EE0 -> 0494A0C0 uses the *separate* audio voice
        // handle. That branch stays stock even when the generation is live.
        // 01AC4420 is audio and stays on the executing base. Its only edge
        // without a pinned target is the virtual stop of a +1D8 child row
        // (01AC4508); the root reports the first such child. Boot r78d: live
        // graph with two direct +D8 sound rows and no +1D8 child.
        ensure!(
            root(ReleaseRoot::AudioGraph) == 0,
            "secondary graph has an unresolved virtual child at 01AC4508"
        );
    }
    if work == ModeWork::Reset {
        // 02752470 also drops the two definition holders, even with no movie.
        ensure!(
            root(ReleaseRoot::CurrentDefinitionHolder) == 0,
            "live current definition holder at 027524A3"
        );
        ensure!(
            root(ReleaseRoot::NextDefinitionHolder) == 0,
            "live next definition holder at 027524BF"
        );
    }
    Ok(work)
}

/// `image` is the PE-biased image base from the scheduler thunk.
pub(super) unsafe fn read_mode(image: *const u8) -> [u8; 8] {
    let addr = sv_core::sym!("OutputSkylineviceValidateFrameSchedulerImageOperand20") + 0x10000;
    std::array::from_fn(|i| unsafe { image.add(addr + i).read_volatile() })
}

pub(super) unsafe fn validate_mode(
    image: *const u8,
    snapshot: [u8; 8],
    dispatched: bool,
) -> Result<()> {
    let work = validate_transition(snapshot, |release| {
        let va = match release {
            ReleaseRoot::MovieController => {
                sv_core::sym!("RetailSchedulerTimelineMovieControllerCell")
            }
            ReleaseRoot::AudioGraph => sv_core::sym!("RetailSchedulerSecondaryAudioGraphCell"),
            ReleaseRoot::CurrentDefinitionHolder => {
                sv_core::sym!("RetailSchedulerCurrentTimelineDefinitionHolderCell")
            }
            ReleaseRoot::NextDefinitionHolder => {
                sv_core::sym!("RetailSchedulerNextTimelineDefinitionHolderCell")
            }
        };
        // These are aligned pointer cells in the pinned guest image, not
        // pointers into legacy renderer allocations.
        let cell = unsafe { image.add(va + 0x10000).cast::<usize>().read_volatile() };
        if matches!(release, ReleaseRoot::AudioGraph) && cell != 0 {
            // 01AC44DC walks 16 {child, sound} pairs at graph+0x1D8.
            return (0..16)
                .map(|row| unsafe {
                    ((cell + 0x1d8 + row * 0x10) as *const usize).read_volatile()
                })
                .find(|&child| child != 0)
                .unwrap_or(0);
        }
        cell
    });
    // The scheduler at 027520B0 is the title's CPU code; the Timeline movie it prepares
    // draws through the Scaleform HAL, which has native owners (and its own named
    // refusals where a console half is missing). A state this table predicted as
    // "untranslated" is observed once and the stock scheduler runs it.
    let work = match work {
        Ok(work) => work,
        Err(reason) => {
            let reason = reason.to_string();
            sv_core::startup_guard_log::observe_once(
                "frame scheduler mode transition",
                u64::from_le_bytes(snapshot),
                || format!("state {snapshot:02x?}: {reason}; the stock scheduler runs it"),
            );
            return Ok(());
        }
    };
    if dispatched && matches!(work, ModeWork::Suspend | ModeWork::EnterThenSuspend) {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice frame scheduler admitted stock suppression {snapshot:02x?}: empty Timeline controller, no unresolved graph child; stock audio stop retained"
        ));
    }
    Ok(())
}

/// # Safety
/// Installed only after the stock exchange at 027520BD reported a pending
/// request and on the admitted frame-helper return chain. `request` is the
/// same register value that the detour restores for 02752183; do not reload
/// the request byte for dispatch after validating it.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_validate_dispatched_scheduler_request(
    image: *const u8,
    request: u8,
) -> bool {
    sv_core::startup_guard_log::effect_bridge("frame scheduler", || {
        let mut mode = unsafe { read_mode(image) };
        mode[1] = request;
        mode[2] = 1; // stock took the nonzero edge; any new pending request stays untouched.
        unsafe { validate_mode(image, mode, true) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_scheduler_stock_mode_dispatch_table() {
        use ModeWork::*;
        let table = [
            [None, Enter, EnterThenSuspend],
            [Reset, None, Suspend],
            [Reset, Resume, None],
        ];
        for (current, row) in table.into_iter().enumerate() {
            for (request, work) in row.into_iter().enumerate() {
                let mut bytes = [current as u8, request as u8, 1, 1, 1, 0, 0, 0];
                assert_eq!(transition(bytes).unwrap(), work, "{bytes:02x?}");
                bytes[2] = 0;
                assert_eq!(transition(bytes).unwrap(), None, "{bytes:02x?}");
            }
        }
    }

    #[test]
    fn frame_scheduler_refuses_active_entry_or_resume_producers() {
        assert_eq!(
            transition([0, 0, 0, 0, 0, 0, 0, 0]).unwrap(),
            ModeWork::None
        );
        assert!(transition([0, 1, 1, 0, 0, 0, 0, 0]).is_err()); // single definition lookup
        assert!(transition([0, 2, 1, 1, 0, 0, 1, 0]).is_err()); // enter before closing
        assert!(transition([2, 1, 1, 1, 0, 1, 0, 0]).is_err()); // single movie setup
        assert!(transition([2, 1, 1, 1, 1, 1, 1, 1]).is_err()); // full playlist setup
        assert!(transition([1, 1, 0, 1, 1, 1, 1, 1]).is_err()); // live steady draw
        assert!(transition([1, 1, 1, 1, 0, 1, 0, 0]).is_err()); // live single movie draw
        assert_eq!(
            transition([1, 2, 1, 1, 1, 1, 1, 1]).unwrap(),
            ModeWork::Suspend
        );
        assert_eq!(
            transition([2, 1, 1, 1, 1, 1, 1, 0]).unwrap(),
            ModeWork::Resume
        );
        assert!(transition([1, 3, 1, 1, 1, 0, 0, 0]).is_err());
        assert!(transition([2, 2, 0, 1, 1, 0, 0, 2]).is_err());
    }

    #[test]
    fn frame_scheduler_suspends_only_when_unowned_release_edges_are_empty() {
        let r78a = [1, 2, 1, 1, 1, 0, 0, 0];
        let roots = |movie, graph, holder| {
            move |which| match which {
                ReleaseRoot::MovieController => movie,
                ReleaseRoot::AudioGraph => graph,
                ReleaseRoot::CurrentDefinitionHolder | ReleaseRoot::NextDefinitionHolder => holder,
            }
        };
        assert_eq!(
            validate_transition(r78a, roots(0, 0, 9)).unwrap(),
            ModeWork::Suspend
        );
        assert!(validate_transition(r78a, roots(4, 0, 9)).is_err());
        assert!(validate_transition(r78a, roots(0, 7, 9)).is_err());
        assert_eq!(
            validate_transition([2, 2, 0, 1, 1, 0, 0, 0], |_| panic!(
                "steady mode has no release"
            ))
            .unwrap(),
            ModeWork::None
        );
        assert_eq!(
            validate_transition([1, 0, 1, 1, 1, 0, 0, 0], roots(0, 0, 0)).unwrap(),
            ModeWork::Reset
        );
        assert!(validate_transition([1, 0, 1, 1, 1, 0, 0, 0], roots(0, 0, 9)).is_err());
    }
}
