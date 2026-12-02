//! Engine state runner, Series 1.0.2.1, RVA `0x53ebea0` (VA `0x1453ebea0`).
//!
//! The caller owns the engine object, its phase handler, and the frame step.
//! The original runner reads the step from RVA `0xabbef4c` and dispatches
//! through the object's handler slot. The native caller supplies these directly.
//! A handler may change the state fields and the rest of the owner on every call.
//!
//! ## Address map for the canonical IDA database
//!
//! Suggested names for this build use preferred image base `0x140000000`.
//! The 307-byte runner body has SHA-256
//! `581642d5c91d9552c389483a74c3c401b58627b61c70f263698114ea63f9668b`.
//! The five-byte request operation has SHA-256
//! `e4752fa05a4da500755fdc007a9edc2d9ed59ba323192e77e57b7a5c2fb60018`.
//!
//! | Suggested name or alias | RVA | Preferred VA |
//! |---|---:|---:|
//! | `EngineState_RunFrame` | 0x53ebea0 | 0x1453ebea0 |
//! | `EngineState_Request` | 0x813660 | 0x140813660 |
//! | `EngineState_InitFields` | 0xf7b3d0 | 0x140f7b3d0 |
//! | `EngineState_InitialWords` | 0x6159eb8 | 0x146159eb8 |
//! | `EngineState_Recheck` | 0x53ebed8 | 0x1453ebed8 |
//! | `EngineState_CommitRequested` | 0x53ebf76 | 0x1453ebf76 |
//! | `EngineState_NotifyLeave` | 0x53ebf8c | 0x1453ebf8c |
//! | `EngineState_NotifyAuxiliary` | 0x53ebfa8 | 0x1453ebfa8 |
//! | `EngineState_NotifyAuxiliaryFallback` | 0x53ebfc5 | 0x1453ebfc5 |
//! | `EngineState_ClearAuxiliary` | 0x53ebfc8 | 0x1453ebfc8 |
//! | `AppState_HandlePhase` | 0x53ebfe0 | 0x1453ebfe0 |
//! | `AppState_DispatchOffsets_States1To6` | 0x674c108 | 0x14674c108 |
//!
//! The last table contains six signed 32-bit offsets relative to the table
//! base. The runner's input step is the float at VA `0x14abbef4c`.

const NO_STATE: i16 = -1;
const ENTER_PENDING: u16 = 0x0002;

/// Phase argument in R9D at the original call sites.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum StatePhase {
    Enter = 0,
    Update = 1,
    Leave = 2,
    Auxiliary = 3,
}

/// State fields at offsets `+0x08..+0x17` of the original engine object.
/// A native owner may embed this payload alongside its own subsystem data.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct TitleState {
    /// +0x08. Advances once per runner invocation, reset after a Leave call.
    pub state_elapsed: f32,
    /// +0x0c. Advances by the same step and survives a state transition.
    pub elapsed: f32,
    /// +0x10. The runner commits a request here before notifying the old state.
    pub current: i16,
    /// +0x12. Written by the title's state-request operation.
    pub requested: i16,
    /// +0x14. Signed phase-3 argument. -1 means no auxiliary dispatch pending.
    pub auxiliary: i16,
    /// +0x16. Bit 1 schedules Enter. The runner preserves all other bits.
    pub flags: u16,
}

impl Default for TitleState {
    /// Initial values written by RVA `0xf7b3d0` from zero and RVA `0x6159eb8`.
    fn default() -> Self {
        Self {
            state_elapsed: 0.0,
            elapsed: 0.0,
            current: 0,
            requested: 0,
            auxiliary: NO_STATE,
            flags: ENTER_PENDING,
        }
    }
}

impl AsMut<TitleState> for TitleState {
    fn as_mut(&mut self) -> &mut TitleState {
        self
    }
}

impl TitleState {
    /// RVA `0x813660` (VA `0x140813660`). Only the requested word changes.
    pub fn request_state(&mut self, next: i16) {
        self.requested = next;
    }
}

/// Advance the engine state machine once using its owner's phase handler.
///
/// The handler receives the owner, signed state ID (EDX), signed auxiliary ID
/// (R8D), and phase. A zero result rechecks the fields within this invocation.
/// A nonzero result is returned verbatim. The frame driver at RVA `0x661e0`
/// separately interprets result 2 as stop. A handler that continually returns
/// zero without making progress keeps the original runner in this loop.
///
/// For the app-state handler at RVA `0x53ebfe0`, the update destinations read
/// from the title's state switch at RVA `0x674c108` and its separate state-0
/// branch are shown below. These are the app handler's return values after its
/// callees return. The runner itself applies no special case for these IDs.
///
/// | State | Update callee RVA | Enter | Update | Leave | Auxiliary |
/// |---|---:|---:|---:|---:|---:|
/// | 0 | 0x810f00 | 1 | 1 | 1 | 0 |
/// | 1 | 0x81b200 | 0 | 1 | 0 | 0 |
/// | 2 | 0x81b270 | 0 | 1 | 0 | 0 |
/// | 3 | 0x812620 | 1 | 1 | 0 | 0 |
/// | 4 | 0x21b68d0 | 0 | 1 | 0 | 0 |
/// | 5 | 0x21b6910 | 0 | 1 | 0 | 0 |
/// | 6 | 0x21b6950 | 0 | 2 | 0 | 0 |
/// | negative | — | 0 | 0 | 0 | 0 |
/// | greater than 6 | — | 2 | 2 | 2 | 2 |
///
/// State 0 calls `0x8163b0` on Enter and state 3 calls `0x81afb0` on Enter.
/// Other owners may supply different handlers. Each invocation of `handle`
/// corresponds to a fresh dispatch, including the second phase-3 call.
pub fn run_state_machine<O: AsMut<TitleState>>(
    owner: &mut O,
    step: f32,
    mut handle: impl FnMut(&mut O, i32, i32, StatePhase) -> i32,
) -> i32 {
    let state = owner.as_mut();
    state.state_elapsed += step;
    state.elapsed += step;

    loop {
        let state = owner.as_mut();
        let current = i32::from(state.current);
        let result = if state.current != state.requested {
            // 0x53ebf76. The handler sees the new current field and the old ID.
            state.current = state.requested;
            let result = handle(owner, current, -1, StatePhase::Leave);
            let state = owner.as_mut();
            state.flags |= ENTER_PENDING;
            state.state_elapsed = 0.0;
            result
        } else if state.auxiliary != NO_STATE {
            // 0x53ebf9c. The first call can rewrite the argument for the second.
            let aux = i32::from(state.auxiliary);
            let mut result = handle(owner, current, aux, StatePhase::Auxiliary);
            if result == 0 {
                let aux = i32::from(owner.as_mut().auxiliary);
                result = handle(owner, -1, aux, StatePhase::Auxiliary);
            }
            owner.as_mut().auxiliary = NO_STATE;
            result
        } else {
            let phase = if state.flags & ENTER_PENDING != 0 {
                StatePhase::Enter
            } else {
                StatePhase::Update
            };
            state.flags &= !ENTER_PENDING;
            handle(owner, current, -1, phase)
        };
        if result != 0 {
            return result;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_only_replaces_the_requested_word() {
        let mut state = TitleState::default();
        let before = state;
        state.request_state(i16::MIN);
        assert_eq!(
            state,
            TitleState {
                requested: i16::MIN,
                ..before
            }
        );
    }

    #[test]
    fn boot_enter_update_leave_and_reenter_across_ticks() {
        let mut state = TitleState::default();
        let mut calls = Vec::new();
        let mut handler = |s: &mut TitleState, id, aux, phase| {
            calls.push((
                id,
                aux,
                phase,
                s.current,
                s.state_elapsed,
                s.elapsed,
                s.flags,
            ));
            match (id, phase) {
                (0, StatePhase::Enter | StatePhase::Leave) => 1,
                (0, StatePhase::Update) => {
                    s.request_state(1);
                    1
                }
                (1, StatePhase::Enter) => 0,
                (1, StatePhase::Update) => 1,
                unexpected => panic!("unexpected boot dispatch {unexpected:?}"),
            }
        };
        for _ in 0..4 {
            assert_eq!(run_state_machine(&mut state, 0.25, &mut handler), 1);
        }
        // The old state's Leave sees the new ID already committed. The
        // zero return from state 1 Enter retries without another time step.
        assert_eq!(
            calls,
            [
                (0, -1, StatePhase::Enter, 0, 0.25, 0.25, 0),
                (0, -1, StatePhase::Update, 0, 0.5, 0.5, 0),
                (0, -1, StatePhase::Leave, 1, 0.75, 0.75, 0),
                (1, -1, StatePhase::Enter, 1, 0.25, 1.0, 0),
                (1, -1, StatePhase::Update, 1, 0.25, 1.0, 0),
            ]
        );
    }

    #[test]
    fn transition_precedes_auxiliary_and_applies_writes_after_handler_returns() {
        let mut state = TitleState {
            state_elapsed: 3.25,
            elapsed: 9.0,
            current: -2,
            requested: 6,
            auxiliary: -7,
            flags: 0x8002,
        };
        let result = run_state_machine(&mut state, 0.25, |s, id, aux, phase| {
            assert_eq!((id, aux, phase), (-2, -1, StatePhase::Leave));
            assert_eq!((s.current, s.requested, s.auxiliary), (6, 6, -7));
            assert_eq!((s.state_elapsed, s.elapsed, s.flags), (3.5, 9.25, 0x8002));
            s.flags = 0x4101;
            s.state_elapsed = 80.0;
            s.elapsed = 91.0;
            s.request_state(4);
            -37
        });
        assert_eq!(result, -37);
        assert_eq!(
            state,
            TitleState {
                state_elapsed: 0.0,
                elapsed: 91.0,
                current: 6,
                requested: 4,
                auxiliary: -7,
                flags: 0x4103,
            }
        );
    }

    #[test]
    fn auxiliary_reloads_the_argument_even_if_callback_has_requested_a_transition() {
        let mut state = TitleState {
            current: 3,
            requested: 3,
            auxiliary: 4,
            flags: 0xf002,
            ..TitleState::default()
        };
        let mut calls = Vec::new();
        let result = run_state_machine(&mut state, 1.0, |s, id, aux, phase| {
            assert_eq!(phase, StatePhase::Auxiliary);
            calls.push((id, aux, s.requested, s.flags));
            if id == 3 {
                s.auxiliary = i16::MIN;
                s.request_state(6);
                0
            } else {
                s.auxiliary = 123; // overwritten after the second dispatch
                2
            }
        });
        assert_eq!(calls, [(3, 4, 3, 0xf002), (-1, -32768, 6, 0xf002)]);
        assert_eq!(result, 2);
        assert_eq!(
            (state.current, state.requested, state.auxiliary, state.flags),
            (3, 6, -1, 0xf002)
        );
    }

    #[test]
    fn nonzero_auxiliary_skips_fallback_and_preserves_enter_bit() {
        let mut state = TitleState {
            current: 4,
            requested: 4,
            auxiliary: -8,
            ..TitleState::default()
        };
        let result = run_state_machine(&mut state, 0.5, |s, id, aux, phase| {
            assert_eq!((id, aux, phase), (4, -8, StatePhase::Auxiliary));
            s.auxiliary = 5;
            7
        });
        assert_eq!(result, 7);
        assert_eq!((state.auxiliary, state.flags), (-1, ENTER_PENDING));
    }

    #[test]
    fn zero_results_retry_from_the_highest_priority_branch_without_advancing_time() {
        struct Owner {
            state: TitleState,
            calls: Vec<(i32, i32, StatePhase)>,
        }
        impl AsMut<TitleState> for Owner {
            fn as_mut(&mut self) -> &mut TitleState {
                &mut self.state
            }
        }
        let mut owner = Owner {
            state: TitleState {
                current: 5,
                requested: 5,
                auxiliary: 9,
                flags: 0x8000,
                ..TitleState::default()
            },
            calls: Vec::new(),
        };
        let result = run_state_machine(&mut owner, 0.125, |o, id, aux, phase| {
            o.calls.push((id, aux, phase));
            assert_eq!(o.state.elapsed, 0.125);
            match (id, phase) {
                (5, StatePhase::Auxiliary) => 0,
                (-1, StatePhase::Auxiliary) => {
                    o.state.request_state(6);
                    0
                }
                (5, StatePhase::Leave) => 0,
                (6, StatePhase::Enter) => {
                    assert_eq!((o.state.state_elapsed, o.state.flags), (0.0, 0x8000));
                    0
                }
                (6, StatePhase::Update) => 2,
                unexpected => panic!("unexpected dispatch {unexpected:?}"),
            }
        });
        assert_eq!(result, 2);
        assert_eq!(
            owner.calls,
            [
                (5, 9, StatePhase::Auxiliary),
                (-1, 9, StatePhase::Auxiliary),
                (5, -1, StatePhase::Leave),
                (6, -1, StatePhase::Enter),
                (6, -1, StatePhase::Update),
            ]
        );
    }
}
