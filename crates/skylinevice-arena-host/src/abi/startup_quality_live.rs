//! Engine-thread rendezvous for overlay and plugin quality edits.
use crate::startup_output_state::AppOutputFacts;
use std::{
    sync::Mutex,
    thread::{self, ThreadId},
};
use sv_quality::{live::Request, overlay::Overlay};

static APP_HOLDER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RendererPostOwnerDispatchSource") + 0x10000);
static APP_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QualityLiveVtable"));
static ENGINE_TICK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UpdateRetailAppAndDrainPendingSettings") + 0x10000);
static COPY_SETTINGS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QualityLiveCopySettings") + 0x10000);
static TRINITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_hasTrinityMode") + 0x10000);
#[path = "plugin_clock.rs"]
mod plugin_clock;
const CURRENT: usize = 0x808;
const STAGED: usize = 0xea8;
const COLLECTION: usize = 0x410;
const PENDING: usize = 0x22f0;
const RESTORE: usize = 0x22f1;
const DEFERRED: usize = 0x22f3;

#[derive(Default)]
struct Queue {
    pending: Option<Request>,
    in_flight: Option<Request>,
    status: &'static str,
}

impl Queue {
    fn enqueue(&mut self, request: Request) -> bool {
        if request.values.is_empty() {
            return false;
        }
        if request.validated().is_none() {
            self.status = "Invalid live edit";
            return false;
        }
        let mut values = self
            .pending
            .take()
            .filter(|prior| prior.requires_pro == request.requires_pro)
            .map_or_else(std::collections::BTreeMap::new, |prior| {
                prior.values.into_iter().collect()
            });
        values.extend(request.values);
        self.pending = Some(Request {
            requires_pro: request.requires_pro,
            values: values.into_iter().collect(),
        });
        self.status = "Queued on the engine thread";
        true
    }

    fn enqueue_host(&mut self, request: Request) -> Result<(), HostEnqueueError> {
        // Overlay profile changes can carry a Pro requirement; never downgrade
        // one or overwrite a pending value on behalf of a plugin.
        if self.pending.as_ref().is_some_and(|prior| {
            prior.requires_pro != request.requires_pro
                || prior.values.iter().any(|(key, value)| {
                    request
                        .values
                        .iter()
                        .any(|(new_key, new_value)| new_key == key && new_value != value)
                })
        }) {
            return Err(HostEnqueueError::NotReady);
        }
        self.enqueue(request)
            .then_some(())
            .ok_or(HostEnqueueError::BadValue)
    }

    fn take_ready(&mut self, free: bool, pro: bool) -> Option<Request> {
        if !free || self.in_flight.is_some() {
            return None;
        }
        if self.pending.as_ref()?.requires_pro && !pro {
            self.status = "PC Max requires a Pro-tier startup; no settings changed";
            return None;
        }
        let request = self.pending.take()?;
        self.in_flight = Some(request.clone());
        Some(request)
    }

    fn finish(&mut self, status: &'static str) {
        if self.in_flight.take().is_some() && self.pending.is_none() {
            self.status = status;
        }
    }
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    pending: None,
    in_flight: None,
    status: "No live overrides",
});

#[derive(Clone, Copy)]
struct Owner {
    image: usize,
    app: usize,
    facts: AppOutputFacts,
    engine_thread: Option<ThreadId>,
}
static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HostEnqueueError {
    BadValue,
    NotReady,
}

/// Submit a live edit without accessing the guest. The recurring engine tick
/// remains responsible for rechecking the owner and applying the request.
pub(crate) fn enqueue_host(request: Request) -> Result<(), HostEnqueueError> {
    let owner = *OWNER.lock().map_err(|_| HostEnqueueError::NotReady)?;
    if !owner.is_some_and(|owner| owner.engine_thread.is_some()) {
        return Err(HostEnqueueError::NotReady);
    }
    QUEUE
        .lock()
        .map_err(|_| HostEnqueueError::NotReady)?
        .enqueue_host(request)
}

pub(crate) fn mount_ui(overlay: &mut Overlay) {
    overlay.enable_retail_quality();
}

pub(crate) fn poll_ui(overlay: &mut Overlay) {
    let request = overlay.retail_quality_request();
    let Ok(mut queue) = QUEUE.lock() else { return };
    queue.enqueue(request);
    overlay.set_retail_quality_status(queue.status);
}

// Called after the real B8 mode validation, whose renderer TLS supplies facts.
pub(crate) fn publish_owner(image: *const u8, app: *const u8, facts: AppOutputFacts) {
    if !unsafe { owner_matches(image, app) } {
        return;
    }
    if let Ok(mut owner) = OWNER.lock()
        && owner.is_none()
    {
        *owner = Some(Owner {
            image: image as usize,
            app: app as usize,
            facts,
            engine_thread: None,
        });
    }
}

pub(crate) fn recurring_facts(image: *const u8) -> Option<AppOutputFacts> {
    let owner = (*OWNER.lock().ok()?)?;
    (owner.image == image as usize && owner.engine_thread == Some(thread::current().id()))
        .then_some(owner.facts)
}

unsafe fn owner_matches(image: *const u8, app: *const u8) -> bool {
    if image.is_null() || app.is_null() {
        return false;
    }
    let holder = unsafe { image.add(*APP_HOLDER).cast::<*const u8>().read_unaligned() };
    if holder.is_null() || unsafe { holder.add(8).cast::<*const u8>().read_unaligned() } != app {
        return false;
    }
    let vtable = image.wrapping_add(*APP_VTABLE);
    unsafe {
        app.cast::<*const u8>().read_unaligned() == vtable
            && vtable.add(0x20).cast::<*const u8>().read_unaligned() == image.add(*ENGINE_TICK)
    }
}

fn qualify(
    expected: (usize, usize),
    current: (usize, usize),
    engine: &mut Option<ThreadId>,
    thread: ThreadId,
) -> bool {
    expected == current && *engine.get_or_insert(thread) == thread
}

/// The byte-checked recurring tick passes its real RBX app. The engine's
/// own call site remains the only caller of the retail updater for this queue.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retail_quality_tick(
    image: *const u8,
    app: *mut u8,
    completed: u32,
) {
    let _ = std::panic::catch_unwind(|| {
        if !unsafe { owner_matches(image, app) } {
            return;
        }
        let authorized = OWNER.lock().ok().and_then(|mut slot| {
            slot.as_mut().map(|owner| {
                qualify(
                    (owner.image, owner.app),
                    (image as usize, app as usize),
                    &mut owner.engine_thread,
                    thread::current().id(),
                )
            })
        }) == Some(true);
        if !authorized {
            return;
        }
        if completed != 0 {
            if let Ok(mut queue) = QUEUE.lock()
                && let Some(request) = queue.in_flight.as_ref()
            {
                let matches = request.validated().is_some_and(|fields| {
                    fields.into_iter().all(|(field, value)| {
                        let ptr = unsafe { app.add(CURRENT + COLLECTION + field.offset) };
                        let actual = unsafe {
                            if field.bytes == 1 {
                                u32::from(ptr.read())
                            } else {
                                ptr.cast::<u32>().read_unaligned()
                            }
                        };
                        value == actual
                    })
                });
                queue.finish(if matches {
                    "Applied by the retail engine"
                } else {
                    "Engine did not retain the requested value"
                });
            }
            return;
        }
        plugin_clock::service(image);
        let load = |offset| unsafe { app.add(offset).read_volatile() };
        let free = load(PENDING) == 0 && load(DEFERRED) == 0 && load(RESTORE) == 0;
        let pro = unsafe { image.add(*TRINITY).read_volatile() } == 1;
        let Some(request) = QUEUE
            .lock()
            .ok()
            .and_then(|mut queue| queue.take_ready(free, pro))
        else {
            return;
        };
        let Some(edits) = request.validated() else {
            return;
        };
        let current = unsafe { app.add(CURRENT) };
        // Preflight the same listener/mode/color contracts that the r19 guards
        // check at apply time, before publishing a candidate. All admitted edits
        // are in the collection; none touches display or listener resource keys.
        let safe = unsafe {
            crate::startup_output::skylinevice_validate_app_listeners(
                image,
                app.add(0x22b8).cast(),
                current,
                current,
            ) && crate::startup_output::skylinevice_app_retain_mode(image, app)
                && crate::startup_output::skylinevice_app_sdr_policy(
                    image,
                    app.add(CURRENT + COLLECTION),
                )
        };
        if !safe {
            if let Ok(mut queue) = QUEUE.lock() {
                queue.finish("Engine owner changed; live edit refused");
            }
            return;
        }
        let staged = unsafe { app.add(STAGED) };
        // Stock typed copy, not a byte copy of the object or its CPU-owned fields.
        let copy: unsafe extern "sysv64" fn(*mut u8, *const u8) =
            unsafe { std::mem::transmute(image.add(*COPY_SETTINGS)) };
        unsafe {
            copy(staged, current);
        }
        for (field, value) in edits {
            let dst = unsafe { staged.add(COLLECTION + field.offset) };
            unsafe {
                match field.bytes {
                    1 => dst.write(value as u8),
                    4 => dst.cast::<u32>().write_unaligned(value),
                    _ => unreachable!("whitelisted storage size"),
                }
            }
        }
        // The fallthrough replays the original checks, sees this byte, and
        // invokes 03F73560 from 01751A26 with the original continuation.
        unsafe { app.add(PENDING).write_volatile(1) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_queue_coalesces_defers_and_requires_pro() {
        let mut q = Queue::default();
        q.enqueue(Request {
            values: vec![("advancedGraphics.treeQuality", 2)],
            ..Default::default()
        });
        assert!(q.take_ready(false, false).is_none());
        q.enqueue(Request {
            values: vec![("advancedGraphics.treeQuality", 3)],
            ..Default::default()
        });
        q.enqueue(Request {
            values: vec![("advancedGraphics.imposterQuality", 2)],
            ..Default::default()
        });
        q.enqueue(Request {
            values: vec![("advancedGraphics.sharpenEnabled", 0), ("graphics.hdr", 1)],
            ..Default::default()
        });
        assert_eq!(
            q.take_ready(true, false).unwrap().values,
            vec![
                ("advancedGraphics.imposterQuality", 2),
                ("advancedGraphics.treeQuality", 3),
            ]
        );
        q.enqueue(Request {
            requires_pro: true,
            values: vec![("advancedGraphics.treeQuality", 1)],
        });
        assert!(q.take_ready(true, true).is_none());
        q.finish("applied");
        assert!(q.take_ready(true, false).is_none());
        assert!(q.take_ready(true, true).is_some());
    }

    #[test]
    fn host_edit_preserves_pending_overlay_values_and_pro_requirement() {
        let tree = "advancedGraphics.treeQuality";
        let sharpen = "advancedGraphics.sharpenEnabled";
        let request = |key, value, requires_pro| Request {
            values: vec![(key, value)],
            requires_pro,
        };
        let mut q = Queue::default();
        q.enqueue(request(tree, 1, true));
        assert_eq!(
            q.enqueue_host(request(sharpen, 0, false)),
            Err(HostEnqueueError::NotReady)
        );
        assert_eq!(q.take_ready(true, true), Some(request(tree, 1, true)));
        q.finish("applied");

        q.enqueue(request(tree, 2, false));
        assert_eq!(
            q.enqueue_host(request(tree, 3, false)),
            Err(HostEnqueueError::NotReady)
        );
        assert_eq!(
            q.enqueue_host(request(sharpen, 2, false)),
            Err(HostEnqueueError::BadValue)
        );
        assert_eq!(q.enqueue_host(request(sharpen, 0, false)), Ok(()));
        assert_eq!(
            q.take_ready(true, false).unwrap().values,
            vec![(sharpen, 0), (tree, 2)]
        );
    }

    #[test]
    fn admission_rejects_mismatched_images_owners_and_threads() {
        let (image, app) = (0x1234, 0x4321);
        let mut bound = None;
        let engine = thread::current().id();
        let other = thread::spawn(|| thread::current().id()).join().unwrap();
        assert!(!qualify((image, app), (image + 1, app), &mut bound, other));
        assert!(!qualify((image, app), (image, app + 1), &mut bound, other));
        assert!(qualify((image, app), (image, app), &mut bound, engine));
        assert!(!qualify((image, app), (image, app), &mut bound, other));
    }
}
