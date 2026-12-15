//! Native recording scope: the one handoff that tells a null-context producer which native
//! recording and bind owner it records into (t_44dcb2dd; contract
//! `docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md` section 1).
//!
//! The recorder supplies identity, the producer supplies domain. A scope is pushed on the calling
//! thread at an actual execution boundary and popped on every exit (unwind included):
//!
//! | boundary | setter |
//! |---|---|
//! | native queued job | the render-job facade around `JobDispatcher::dispatch` and the deferred drain |
//! | native pass inside a job | [`crate::frame_graph::run_passes`] and the MainView step loop ([`with_child`]) |
//! | armed stock-replayed queued job | the `stock_body` bracket of the 08BD23B0 thunk ([`enter`] / [`exit`]) |
//! | compute-item runner | the item entry cuts (a child of the job scope, or a self-contained scope on the thread's active recording) |
//!
//! A scope carries no raw recorder and no guest pointer: `{image, owner thread, owner
//! generation, producer invocation, frame generation, domain, bind owner, producer}`. The frame
//! generation is bound once the recording key actually exists ([`bind_frame`]); every later use
//! revalidates it, so a rotated or foreign recording refuses. Child scopes narrow the domain and
//! keep recorder, owner and owner generation. Closing the scope that opened an owner generation
//! runs the registered close hooks (compute-item state and its bind tables are reset there, at
//! the actual closure, not on a later epoch observation).

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail, ensure};

use crate::FrameGeneration;
use crate::renderer_context::thread_context_id;

/// What the producer inside the scope records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Domain {
    Graphics,
    Compute,
    /// Deliberately unspecified: a mixed outer body (a whole job). Producers inside it must
    /// declare their own narrower domain.
    Unspecified,
}

impl Domain {
    /// Whether a child scope of `self` may declare `child`.
    pub fn admits(self, child: Domain) -> bool {
        self == Domain::Unspecified || self == child
    }
}

/// Where publications and binds of the scope go.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindOwner {
    /// The native job's `JobServices` tables of this job context key (live while the job runs).
    JobServices { context_key: u32 },
    /// The thread's active native frame recording (stock-replayed job, frame callback, direct
    /// producer region).
    ActiveFrame,
}

/// The execution boundary that opened the scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Producer {
    /// A native-owned queued job (`fn_va`, the title record serial).
    Job { fn_va: u32, serial: u32 },
    /// An armed stock-replayed queued job (`call [r12+8]` at 08BD23BA).
    StockJob { fn_va: u32, serial: u32 },
    /// A native pass inside a job (`MV-xx` / `PO-xx`).
    Pass(&'static str),
    /// A bracketed producer region (ELF VA of the region or entry).
    Region(u32),
}

/// Compute-state shadow of the console context a null-context producer selects into
/// (t_4d7717fa, director decision 2 A): stock keeps these in `[ctx+0x12198]` (selected technique
/// pass record, written 06F6E933), `[ctx+0x10]` (bound compute stage object, read 06F6E949,
/// written 06F6EA64 / 06F6EB64) and `[ctx+0x20]` (dirty bits OR'ed at 06F6EA68 / 06F6EB68).
///
/// Lifetime = the owner scope: zero when an owner scope opens (a fresh native recording has no
/// bound compute pipeline, so the first selection in a scope takes the rebind path, like a freshly
/// begun stock context), shared by every scope of the same owner generation (children see and
/// update it), dropped when the owner closes. Values are title addresses (the stage object is
/// title-owned), never Rust pointers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StageShadow {
    pub selected_pass_record: usize,
    pub bound_stage: usize,
    pub dirty: u64,
}

/// Which arm the stock stage compare `06F6E94D..06F6E968` takes for a new `stage` against the
/// shadow's bound stage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StagePath {
    /// `cmp rcx,rax; je 06F6EB6C`: same stage, no rebind (table gate).
    Equal,
    /// One of the two is null: `06F6EB64/68` rebind, then the table gate.
    OneNull,
    /// Both nonnull and different: stage diff, `06F6EA64/68` rebind, `06F6EA6C`.
    Differs,
}

impl StageShadow {
    /// The stock compare of `06F6E94D..06F6E968` (`rcx` = bound stage, `rax` = new stage).
    pub fn path(&self, stage: usize) -> StagePath {
        if self.bound_stage == stage {
            StagePath::Equal
        } else if stage == 0 || self.bound_stage == 0 {
            StagePath::OneNull
        } else {
            StagePath::Differs
        }
    }
}

/// One live scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordingScope {
    pub image: usize,
    /// `thread_context_id()` of the thread that pushed it: the recording worker.
    pub owner: u32,
    /// Generation of the owner (the outermost scope of this logical invocation); state tagged with
    /// it is reset when that scope closes.
    pub owner_generation: u64,
    /// Unique invocation of this scope (job pop, pass call, bracketed region).
    pub producer_invocation: u64,
    /// The recording the scope records into, once its key exists.
    pub frame: Option<FrameGeneration>,
    pub domain: Domain,
    pub bind_owner: BindOwner,
    pub producer: Producer,
    /// Compute-state shadow of the owner generation ([`StageShadow`]).
    pub stage: StageShadow,
}

/// What an opener asks for; identity fields are filled by the push.
#[derive(Clone, Copy, Debug)]
pub struct ScopeRequest {
    pub image: usize,
    pub frame: Option<FrameGeneration>,
    pub domain: Domain,
    pub bind_owner: BindOwner,
    pub producer: Producer,
}

/// Proof of a push by [`enter`]; [`exit`] consumes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScopeToken {
    depth: usize,
    producer_invocation: u64,
}

static NEXT_INVOCATION: AtomicU64 = AtomicU64::new(1);

fn next_invocation() -> u64 {
    NEXT_INVOCATION.fetch_add(1, Ordering::Relaxed)
}

thread_local! {
    static STACK: RefCell<Vec<RecordingScope>> = const { RefCell::new(Vec::new()) };
}

type CloseHook = fn(&RecordingScope);
static CLOSE_HOOKS: Mutex<Vec<CloseHook>> = Mutex::new(Vec::new());

/// Register a hook run when an owner scope (the one that opened an owner generation) closes, on
/// the closing thread, after the scope left the stack. Idempotent per function.
pub fn register_close_hook(hook: CloseHook) {
    let mut hooks = CLOSE_HOOKS.lock().unwrap_or_else(|e| e.into_inner());
    if !hooks.iter().any(|h| std::ptr::fn_addr_eq(*h, hook)) {
        hooks.push(hook);
    }
}

fn run_close_hooks(scope: &RecordingScope) {
    let hooks: Vec<CloseHook> = CLOSE_HOOKS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for hook in hooks {
        hook(scope);
    }
    crate::renderer_context::close_compute_item(scope.owner_generation);
}

/// The innermost scope of the calling thread, if any.
pub fn current_native_recording() -> Option<RecordingScope> {
    STACK.with_borrow(|stack| stack.last().copied())
}

/// Number of live scopes on this thread.
pub fn depth() -> usize {
    STACK.with_borrow(Vec::len)
}

fn push(scope: RecordingScope) -> ScopeToken {
    let token = STACK.with_borrow_mut(|stack| {
        stack.push(scope);
        ScopeToken { depth: stack.len(), producer_invocation: scope.producer_invocation }
    });
    breadcrumb(&scope, sv_vkcore::vk_diag::Phase::Enter);
    token
}

/// GPU breadcrumb (`SKYLINEVICE_GPU_BREADCRUMBS=1`) at scope enter/exit on the thread's open
/// frame recording. Scopes bound to another frame, or with no open recording, mark nothing.
fn breadcrumb(scope: &RecordingScope, phase: sv_vkcore::vk_diag::Phase) {
    if !sv_vkcore::vk_diag::active() {
        return;
    }
    let Some(open) = crate::startup_frame_commands::current_recording() else { return };
    if scope.frame.is_some_and(|bound| bound != open) {
        return;
    }
    let Some(command) = crate::startup_frame_commands::breadcrumb_command(open) else { return };
    let (label, va) = match scope.producer {
        Producer::Job { fn_va, .. } => ("job", fn_va),
        Producer::StockJob { fn_va, .. } => ("stock job", fn_va),
        Producer::Pass(name) => (name, 0),
        Producer::Region(va) => ("region", va),
    };
    // SAFETY: `command` is the open recording of this thread's frame (the recording owner
    // serializes recorders); the family is graphics+compute.
    unsafe {
        sv_vkcore::vk_diag::mark(
            command,
            sv_vkcore::vk_diag::Crumb {
                label,
                va,
                invocation: scope.producer_invocation,
                frame_generation: open.generation(),
                phase,
            },
        );
    }
}

/// Pop down to and including `token`'s scope. Returns the popped owner scopes (closed in pop
/// order) and whether the top was exactly `token`.
fn pop(token: ScopeToken) -> Result<()> {
    let (popped, exact) = STACK.with_borrow_mut(|stack| {
        let at = token.depth.checked_sub(1).filter(|&i| {
            stack.get(i).is_some_and(|s| s.producer_invocation == token.producer_invocation)
        });
        let Some(at) = at else { return (Vec::new(), None) };
        let exact = stack.len() == token.depth;
        let popped: Vec<RecordingScope> = stack.drain(at..).rev().collect();
        (popped, Some(exact))
    });
    let Some(exact) = exact else {
        bail!("recording scope {} is not on this thread's stack", token.producer_invocation)
    };
    for scope in &popped {
        breadcrumb(scope, sv_vkcore::vk_diag::Phase::Exit);
    }
    for scope in &popped {
        if scope.owner_generation == scope.producer_invocation {
            run_close_hooks(scope);
        }
    }
    ensure!(exact, "recording scope {} closed with {} inner scope(s) still open", token.producer_invocation, popped.len() - 1);
    Ok(())
}

/// Open an owner scope (new owner generation) for a thunk bracket. Pair with [`exit`] on every
/// path; prefer [`with_native_recording`] in Rust.
pub fn enter(request: ScopeRequest) -> ScopeToken {
    let invocation = next_invocation();
    push(RecordingScope {
        image: request.image,
        owner: thread_context_id(),
        owner_generation: invocation,
        producer_invocation: invocation,
        frame: request.frame,
        domain: request.domain,
        bind_owner: request.bind_owner,
        producer: request.producer,
        stage: StageShadow::default(),
    })
}

/// Close the scope `token` opened, restoring the previous one. Scopes left open above it are
/// closed too (and reported as an error after closing).
pub fn exit(token: ScopeToken) -> Result<()> {
    pop(token)
}

impl ScopeToken {
    /// Nonzero wire form for a guest thunk (the scope's unique producer invocation); 0 is
    /// reserved for "not entered".
    pub fn raw(self) -> u64 {
        self.producer_invocation
    }
}

/// The live token of the scope whose wire form is `raw` on this thread, if any.
pub fn token_from_raw(raw: u64) -> Option<ScopeToken> {
    if raw == 0 {
        return None;
    }
    STACK.with_borrow(|stack| {
        stack
            .iter()
            .position(|s| s.producer_invocation == raw)
            .map(|at| ScopeToken { depth: at + 1, producer_invocation: raw })
    })
}

/// [`exit`] by wire form: pops exactly the scope `raw` names (and anything left open above it,
/// reported as an error after closing). Unknown or 0 = error, nothing popped.
pub fn exit_raw(raw: u64) -> Result<()> {
    let token = token_from_raw(raw).with_context(|| format!("recording scope {raw} is not on this thread's stack"))?;
    pop(token)
}

/// Open a new **owner** scope (fresh owner generation: its own compute-item state) for one
/// logical producer runner inside the current scope. It inherits image, frame and bind owner
/// of the current scope (or takes `orphan` when there is none) and declares `domain`, which the
/// current scope must admit. Pair with [`exit`].
pub fn enter_owner_child(domain: Domain, producer: Producer, orphan: ScopeRequest) -> Result<ScopeToken> {
    let request = match current_native_recording() {
        Some(parent) => {
            ensure!(
                parent.domain.admits(domain),
                "{producer:?} declares {domain:?} inside a {:?} scope of {:?}",
                parent.domain,
                parent.producer
            );
            ScopeRequest { image: parent.image, frame: parent.frame, domain, bind_owner: parent.bind_owner, producer }
        }
        None => ScopeRequest { domain, producer, ..orphan },
    };
    Ok(enter(request))
}

/// Pops on drop, so unwinding restores the previous scope.
struct Guard(ScopeToken);

impl Drop for Guard {
    fn drop(&mut self) {
        if let Err(error) = pop(self.0) {
            eprintln!("SkylineVice recording scope: {error:#}");
        }
    }
}

/// Run `body` inside a new owner scope; the previous scope is restored on every exit.
pub fn with_native_recording<R>(request: ScopeRequest, body: impl FnOnce() -> R) -> R {
    let _guard = Guard(enter(request));
    body()
}

/// Run `body` in a child of the current scope that declares `domain` and `producer` (same
/// image, owner, owner generation, frame and bind owner). Without a current scope `body` runs
/// unscoped (`Ok`); a domain the parent does not admit is an error and `body` does not run.
pub fn with_child<R>(domain: Domain, producer: Producer, body: impl FnOnce() -> R) -> Result<R> {
    let Some(parent) = current_native_recording() else { return Ok(body()) };
    ensure!(
        parent.domain.admits(domain),
        "{producer:?} declares {domain:?} inside a {:?} scope of {:?}",
        parent.domain,
        parent.producer
    );
    let token = push(RecordingScope { producer_invocation: next_invocation(), domain, producer, ..parent });
    let _guard = Guard(token);
    Ok(body())
}

/// Bind the frame generation of the current owner (every live scope of its owner generation that
/// has none yet), or check it against the bound one. Error: no scope, a foreign worker, or a
/// different recording than the one the owner already records into (stale key).
pub fn bind_frame(frame: FrameGeneration) -> Result<RecordingScope> {
    let me = thread_context_id();
    STACK.with_borrow_mut(|stack| {
        let Some(top) = stack.last().copied() else { bail!("no native recording scope on this thread") };
        ensure!(top.owner == me, "recording scope of worker {} used on worker {me}", top.owner);
        if let Some(bound) = top.frame {
            ensure!(bound == frame, "recording scope {:?} records into {bound:?}, the thread's active recording is {frame:?}", top.producer);
            return Ok(top);
        }
        for scope in stack.iter_mut().filter(|s| s.owner_generation == top.owner_generation) {
            scope.frame.get_or_insert(frame);
        }
        Ok(RecordingScope { frame: Some(frame), ..top })
    })
}

/// The compute-state shadow of the current owner (`None` = no scope on this thread).
pub fn stage_shadow() -> Option<StageShadow> {
    current_native_recording().map(|scope| scope.stage)
}

/// Update the compute-state shadow of the current owner: every live scope of its owner
/// generation sees the result. Error: no scope, or a scope of another worker.
pub fn update_stage_shadow(update: impl FnOnce(&mut StageShadow)) -> Result<StageShadow> {
    let me = thread_context_id();
    STACK.with_borrow_mut(|stack| {
        let Some(top) = stack.last().copied() else { bail!("no native recording scope on this thread") };
        ensure!(top.owner == me, "recording scope of worker {} used on worker {me}", top.owner);
        let mut shadow = top.stage;
        update(&mut shadow);
        for scope in stack.iter_mut().filter(|s| s.owner_generation == top.owner_generation) {
            scope.stage = shadow;
        }
        Ok(shadow)
    })
}

/// Roll a lazy frame binding back if its producer did not commit. A successful older producer's
/// frame is never undone by a later refusal. This guard is confined to the scope's worker.
pub struct FrameBindGuard {
    installed: Option<(u64, FrameGeneration)>,
    _thread_local: std::marker::PhantomData<std::rc::Rc<()>>,
}

pub fn bind_frame_guard(frame: FrameGeneration) -> Result<FrameBindGuard> {
    let before = current_native_recording();
    let bound = bind_frame(frame)?;
    Ok(FrameBindGuard {
        installed: before.filter(|scope| scope.frame.is_none()).map(|_| (bound.owner_generation, frame)),
        _thread_local: std::marker::PhantomData,
    })
}

impl FrameBindGuard {
    pub fn commit(mut self) {
        self.installed = None;
    }
}

impl Drop for FrameBindGuard {
    fn drop(&mut self) {
        if let Some((owner, frame)) = self.installed {
            STACK.with_borrow_mut(|stack| {
                for scope in stack.iter_mut().filter(|s| s.owner_generation == owner && s.frame == Some(frame)) {
                    scope.frame = None;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(domain: Domain) -> ScopeRequest {
        ScopeRequest { image: 0x1000, frame: None, domain, bind_owner: BindOwner::ActiveFrame, producer: Producer::Region(0x0249_9A20) }
    }

    #[test]
    fn nesting_restores_and_children_inherit_identity() {
        std::thread::spawn(|| {
            assert!(current_native_recording().is_none());
            with_native_recording(request(Domain::Unspecified), || {
                let outer = current_native_recording().unwrap();
                assert_eq!(outer.owner_generation, outer.producer_invocation);
                with_child(Domain::Compute, Producer::Pass("MV-01"), || {
                    let child = current_native_recording().unwrap();
                    assert_eq!((child.owner_generation, child.domain), (outer.owner_generation, Domain::Compute));
                    assert_ne!(child.producer_invocation, outer.producer_invocation);
                    // A compute child cannot widen to graphics.
                    assert!(with_child(Domain::Graphics, Producer::Pass("x"), || ()).is_err());
                })
                .unwrap();
                assert_eq!(current_native_recording(), Some(outer));
                // A nested owner scope gets a new owner generation and restores the outer one.
                with_native_recording(request(Domain::Compute), || {
                    assert_ne!(current_native_recording().unwrap().owner_generation, outer.owner_generation);
                });
                assert_eq!(current_native_recording(), Some(outer));
            });
            assert!(current_native_recording().is_none());
            // No parent: the child body runs unscoped.
            assert_eq!(with_child(Domain::Graphics, Producer::Pass("x"), || 7).unwrap(), 7);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn unwind_restores_the_previous_scope() {
        std::thread::spawn(|| {
            let token = enter(request(Domain::Unspecified));
            let outer = current_native_recording();
            let caught = std::panic::catch_unwind(|| with_native_recording(request(Domain::Compute), || panic!("boom")));
            assert!(caught.is_err());
            assert_eq!(current_native_recording(), outer);
            exit(token).unwrap();
            assert!(current_native_recording().is_none());
            assert!(exit(token).is_err(), "double exit");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn exit_closes_scopes_left_open_and_reports_it() {
        std::thread::spawn(|| {
            let outer = enter(request(Domain::Unspecified));
            let _inner = enter(request(Domain::Compute));
            assert!(exit(outer).is_err());
            assert_eq!(depth(), 0);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn raw_tokens_pop_exactly_their_scope_and_owner_children_inherit() {
        std::thread::spawn(|| {
            assert!(exit_raw(0).is_err() && token_from_raw(0).is_none(), "0 = not entered");
            let job = ScopeRequest { bind_owner: BindOwner::JobServices { context_key: 7 }, ..request(Domain::Unspecified) };
            let outer = enter(job);
            let parent = current_native_recording().unwrap();
            let runner = enter_owner_child(Domain::Compute, Producer::Region(0x06F6_D5CF), request(Domain::Compute)).unwrap();
            let inner = current_native_recording().unwrap();
            assert_ne!(inner.owner_generation, parent.owner_generation, "a runner is its own owner");
            assert_eq!(inner.bind_owner, BindOwner::JobServices { context_key: 7 }, "bind owner inherited");
            assert_eq!(inner.domain, Domain::Compute);
            assert!(runner.raw() != 0 && token_from_raw(runner.raw()) == Some(runner));
            exit_raw(runner.raw()).unwrap();
            assert_eq!(current_native_recording(), Some(parent));
            assert!(exit_raw(runner.raw()).is_err(), "popped tokens are gone");
            // A stale inner scope is closed by its parent's raw exit (reported).
            let _stale = enter(request(Domain::Compute));
            assert!(exit_raw(outer.raw()).is_err());
            assert_eq!(depth(), 0);
            // No parent: the orphan request is used; a Graphics parent refuses a compute runner.
            let orphan = enter_owner_child(Domain::Compute, Producer::Region(1), request(Domain::Unspecified)).unwrap();
            assert_eq!(current_native_recording().unwrap().bind_owner, BindOwner::ActiveFrame);
            exit(orphan).unwrap();
            with_native_recording(request(Domain::Graphics), || {
                assert!(enter_owner_child(Domain::Compute, Producer::Region(2), request(Domain::Compute)).is_err());
            });
        })
        .join()
        .unwrap();
    }

    /// The bind the hair thunks perform on a rebind arm (`06F6EA64/68`, `06F6EB64/68`).
    fn bind(stage: usize, dirty: u64) -> StageShadow {
        update_stage_shadow(|s| {
            s.bound_stage = stage;
            s.dirty |= dirty;
        })
        .unwrap()
    }

    #[test]
    fn stage_shadow_fresh_scope_rebinds_then_same_stage_is_equal() {
        std::thread::spawn(|| {
            assert!(stage_shadow().is_none());
            assert!(update_stage_shadow(|_| ()).is_err(), "no scope: refused");
            with_native_recording(request(Domain::Unspecified), || {
                // Fresh scope: nothing bound, so the first selection takes the rebind path.
                let fresh = stage_shadow().unwrap();
                assert_eq!(fresh, StageShadow::default());
                assert_eq!(fresh.path(0x9000), StagePath::OneNull);
                update_stage_shadow(|s| s.selected_pass_record = 0x7700).unwrap();
                let after = bind(0x9000, 0x2_0000);
                assert_eq!(after, StageShadow { selected_pass_record: 0x7700, bound_stage: 0x9000, dirty: 0x2_0000 });
                // Same stage again: the equal path (no rebind), state kept across dispatches.
                assert_eq!(stage_shadow().unwrap().path(0x9000), StagePath::Equal);
                // A different nonnull stage: the stage-diff path; dirty bits accumulate.
                assert_eq!(stage_shadow().unwrap().path(0xA000), StagePath::Differs);
                assert_eq!(bind(0xA000, 0x1011).dirty, 0x2_1011);
                // A null stage against a bound one: one-null rebind.
                assert_eq!(stage_shadow().unwrap().path(0), StagePath::OneNull);
            });
            assert!(stage_shadow().is_none());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn stage_shadow_is_shared_by_the_owner_and_cleared_at_its_close() {
        std::thread::spawn(|| {
            with_native_recording(request(Domain::Unspecified), || {
                bind(0x9000, 1);
                // A child of the same owner sees and updates the owner's shadow.
                with_child(Domain::Compute, Producer::Region(0x06F6_EA64), || {
                    assert_eq!(stage_shadow().unwrap().bound_stage, 0x9000);
                    bind(0xB000, 2);
                })
                .unwrap();
                assert_eq!(stage_shadow().unwrap(), StageShadow { selected_pass_record: 0, bound_stage: 0xB000, dirty: 3 });
                // A new owner (runner) starts unbound and does not leak into the outer owner.
                let runner = enter_owner_child(Domain::Compute, Producer::Region(0x06F6_D5CF), request(Domain::Compute)).unwrap();
                assert_eq!(stage_shadow().unwrap(), StageShadow::default());
                bind(0xC000, 4);
                exit(runner).unwrap();
                assert_eq!(stage_shadow().unwrap().bound_stage, 0xB000);
            });
            // Scope close drops it: the next scope on this thread starts unbound.
            with_native_recording(request(Domain::Unspecified), || {
                assert_eq!(stage_shadow().unwrap(), StageShadow::default());
                assert_eq!(stage_shadow().unwrap().path(0xB000), StagePath::OneNull);
            });
        })
        .join()
        .unwrap();
    }

    static CLOSED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    fn record_close(scope: &RecordingScope) {
        CLOSED.lock().unwrap().push(scope.owner_generation);
    }

    #[test]
    fn close_hooks_run_for_owner_scopes_only() {
        register_close_hook(record_close);
        register_close_hook(record_close);
        std::thread::spawn(|| {
            let generation = with_native_recording(request(Domain::Unspecified), || {
                let generation = current_native_recording().unwrap().owner_generation;
                with_child(Domain::Compute, Producer::Pass("MV-02"), || ()).unwrap();
                assert!(!CLOSED.lock().unwrap().contains(&generation), "a child does not close the owner");
                generation
            });
            assert_eq!(CLOSED.lock().unwrap().iter().filter(|&&g| g == generation).count(), 1);
        })
        .join()
        .unwrap();
    }
}
