use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;

const IMAGE: ImageIdentity = ImageIdentity {
    base: 0x900000000,
    generation: 1,
};
fn source(ordinal: u32) -> EffectSource {
    EffectSource {
        image: IMAGE,
        catalogue: 7,
        member: 11,
        source_ordinal: ordinal,
    }
}

/// Test-only table model. It does NOT prove the original body's 20-column
/// computation; production invokes the real gateway. Column0 follows the proved
/// seed key, other columns are arbitrary fixture values for immutable-copy tests.
struct Memory {
    rows: Vec<ProfileRow>,
    calls: Arc<AtomicUsize>,
    block: Option<(SyncSender<()>, Receiver<()>)>,
}
// SAFETY: private fixture owns its only mutable table under ProfileRegistry lock.
unsafe impl RegistryMemory for Memory {
    fn count(&self) -> u32 {
        self.rows.len() as u32
    }
    fn row(&self, index: usize) -> ProfileRow {
        self.rows[index]
    }
    fn invoke(&mut self, seed: u32) -> u32 {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some((entered, release)) = self.block.take() {
            entered.send(()).expect("test receiver");
            release.recv().expect("test release");
        }
        let key = registration_key(seed);
        if let Some(index) = self.rows.iter().position(|row| row[0] == key) {
            return index as u32;
        }
        let index = self.rows.len();
        self.rows.push(std::array::from_fn(|column| {
            key.wrapping_add(column as u32)
        }));
        index as u32
    }
}
fn registry() -> (Arc<ProfileRegistry<Memory>>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let service = Arc::new(ProfileRegistry {
        state: Mutex::new(State {
            active: None,
            last_generation: 0,
        }),
    });
    service
        .install_memory(
            IMAGE,
            Memory {
                rows: Vec::new(),
                calls: calls.clone(),
                block: None,
            },
        )
        .unwrap();
    service.bootstrap(IMAGE).unwrap();
    (service, calls)
}

#[test]
fn bootstrap_ids_draw_repeat_duplicate_hit() {
    let (registry, calls) = registry();
    assert_eq!(
        registry.bootstrap(IMAGE).unwrap(),
        [ProfileId(0), ProfileId(1), ProfileId(2), ProfileId(3)]
    );
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    assert_eq!(
        registry.intern(IMAGE, BOOTSTRAP_SEEDS[2]).unwrap(),
        ProfileId(2)
    );
    assert_eq!(
        registry.intern(IMAGE, BOOTSTRAP_SEEDS[2]).unwrap(),
        ProfileId(2)
    );
    assert_eq!(
        registry
            .admit_effect(source(0))
            .require(source(0))
            .unwrap()
            .rows()
            .len(),
        4
    );
    assert_eq!(calls.load(Ordering::SeqCst), 6); // hits execute original CPU body too
}

#[test]
fn hit_at_capacity_calls_gateway_but_overflow_miss_does_not() {
    let (registry, calls) = registry();
    // Find misses using the actual key, independent of hypothetical hash collision.
    let mut seed = 0;
    while registry
        .admit_effect(source(0))
        .require(source(0))
        .unwrap()
        .rows()
        .len()
        < MAX_PROFILES
    {
        registry.intern(IMAGE, seed).unwrap();
        seed += 1;
    }
    let before = calls.load(Ordering::SeqCst);
    assert_eq!(
        registry.intern(IMAGE, BOOTSTRAP_SEEDS[0]).unwrap(),
        ProfileId(0)
    );
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
    while registry
        .admit_effect(source(0))
        .require(source(0))
        .unwrap()
        .rows()
        .iter()
        .any(|row| row[0] == registration_key(seed))
    {
        seed += 1;
    }
    assert_eq!(
        registry.intern(IMAGE, seed),
        Err(ProfileError::CapacityMiss { seed })
    );
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
}

#[test]
fn between_effect_registration_preserves_ff_tail_and_lazy_transfer() {
    let (registry, _) = registry();
    let first = registry.admit_effect(source(0));
    let new_id = registry.intern(IMAGE, 0x12345678).unwrap();
    assert_eq!(new_id, ProfileId(4));
    let second = registry.admit_effect(source(1));
    let lazy_first = first.clone(); // readiness transfer, never another sample
    let hashes = [registration_key(0x12345678)];
    assert_eq!(
        lazy_first
            .require(source(0))
            .unwrap()
            .selector(new_id, 0, &hashes)
            .unwrap(),
        0xff
    );
    assert_eq!(
        second
            .require(source(1))
            .unwrap()
            .selector(new_id, 0, &hashes)
            .unwrap(),
        0
    );
    assert!(Arc::ptr_eq(
        &first.require(source(0)).unwrap().rows,
        &lazy_first.require(source(0)).unwrap().rows
    ));
    assert_eq!(
        second
            .require(source(1))
            .unwrap()
            .selector(ProfileId(154), 19, &hashes)
            .unwrap(),
        0xff
    );
    assert_eq!(
        second
            .require(source(1))
            .unwrap()
            .selector(ProfileId(155), 0, &hashes),
        Err(ProfileError::InvalidProfile(155))
    );
}

#[test]
fn transfer_requires_image_generation_member_catalogue_and_source_ordinal() {
    let (registry, _) = registry();
    let admission = registry.admit_effect(source(0));
    let mut mismatches = [source(0); 5];
    mismatches[0].image.generation += 1;
    mismatches[1].image.base += 4096;
    mismatches[2].member += 1;
    mismatches[3].catalogue += 1;
    mismatches[4].source_ordinal += 1;
    for wrong in mismatches {
        assert_eq!(
            admission.require(wrong).err(),
            Some(ProfileError::IdentityMismatch)
        );
    }
    registry.deactivate(IMAGE).unwrap();
    assert_eq!(
        admission.require(source(0)).err(),
        Some(ProfileError::Retired)
    );
    assert_eq!(registry.intern(IMAGE, 0), Err(ProfileError::Unavailable));
    let calls = Arc::new(AtomicUsize::new(0));
    let memory = || Memory {
        rows: Vec::new(),
        calls: calls.clone(),
        block: None,
    };
    assert_eq!(
        registry.install_memory(IMAGE, memory()),
        Err(ProfileError::InvalidGeneration)
    );
    let next = ImageIdentity {
        generation: 2,
        ..IMAGE
    };
    registry.install_memory(next, memory()).unwrap();
    registry.bootstrap(next).unwrap();
    assert_eq!(
        admission.require(source(0)).err(),
        Some(ProfileError::Retired)
    );
    assert_eq!(
        registry.admit_effect(source(0)).require(source(0)).err(),
        Some(ProfileError::IdentityMismatch)
    );
}

#[test]
fn source_local_unavailable_does_not_hold_lock_or_block_unrelated_publication() {
    let (registry, _) = registry();
    let wrong = EffectSource {
        image: ImageIdentity {
            generation: 2,
            ..IMAGE
        },
        ..source(0)
    };
    let missing = registry.admit_effect(wrong);
    assert_eq!(
        missing.require(wrong).err(),
        Some(ProfileError::IdentityMismatch)
    );
    // Simulate publication/lowering outside the call: no service lock is retained.
    assert!(registry.state.try_lock().is_ok());
    let good = registry.admit_effect(source(1));
    assert_eq!(good.require(source(1)).unwrap().rows().len(), 4);
    let published = [missing, good];
    assert_eq!(published.len(), 2);
    assert!(published[1].require(source(1)).is_ok());
}

#[test]
fn selectors_keep_first_equal_and_distinguish_invalid_inputs_from_ff() {
    let (registry, _) = registry();
    let admission = registry.admit_effect(source(0));
    let prefix = admission.require(source(0)).unwrap();
    let key = registration_key(BOOTSTRAP_SEEDS[0]);
    assert_eq!(prefix.selector(ProfileId(0), 0, &[key, key]).unwrap(), 0);
    assert_eq!(prefix.selector(ProfileId(0), 0, &[]).unwrap(), 0xff);
    assert_eq!(
        prefix.selector(ProfileId(0), 20, &[]),
        Err(ProfileError::InvalidColumn(20))
    );
    let mut hashes = vec![key.wrapping_add(1); 256];
    hashes[255] = key;
    assert_eq!(
        prefix.selector(ProfileId(0), 0, &hashes),
        Err(ProfileError::UnrepresentableOrdinal(255))
    );
}

#[test]
fn writer_and_sample_share_mutex_and_lifecycle_waits_for_current_operation() {
    let (registry, _) = registry();
    let (entered_tx, entered_rx) = mpsc::sync_channel(0);
    let (release_tx, release_rx) = mpsc::sync_channel(0);
    registry
        .state
        .lock()
        .unwrap()
        .active
        .as_mut()
        .unwrap()
        .memory
        .block = Some((entered_tx, release_rx));
    let writer_owner = registry.clone();
    let writer = thread::spawn(move || writer_owner.intern(IMAGE, 0x12345678));
    entered_rx.recv().unwrap(); // gateway is executing while holding service lock
    assert!(matches!(
        registry.state.try_lock(),
        Err(std::sync::TryLockError::WouldBlock)
    ));
    let reader_owner = registry.clone();
    let reader = thread::spawn(move || reader_owner.admit_effect(source(0)));
    release_tx.send(()).unwrap();
    assert_eq!(writer.join().unwrap().unwrap(), ProfileId(4));
    let admitted = reader.join().unwrap();
    assert_eq!(admitted.require(source(0)).unwrap().rows().len(), 5);

    let (entered_tx, entered_rx) = mpsc::sync_channel(0);
    let (release_tx, release_rx) = mpsc::sync_channel(0);
    registry
        .state
        .lock()
        .unwrap()
        .active
        .as_mut()
        .unwrap()
        .memory
        .block = Some((entered_tx, release_rx));
    let writer_owner = registry.clone();
    let writer = thread::spawn(move || writer_owner.intern(IMAGE, 0xabcdef));
    entered_rx.recv().unwrap();
    let reset_owner = registry.clone();
    let (reset_started_tx, reset_started_rx) = mpsc::sync_channel(0);
    let reset = thread::spawn(move || {
        reset_started_tx.send(()).unwrap();
        reset_owner.deactivate(IMAGE)
    });
    reset_started_rx.recv().unwrap();
    assert!(registry.state.try_lock().is_err());
    release_tx.send(()).unwrap();
    assert!(writer.join().unwrap().is_ok());
    reset.join().unwrap().unwrap();
    assert_eq!(
        admitted.require(source(0)).err(),
        Some(ProfileError::Retired)
    );
}

#[test]
fn first_match_wins_even_if_foreign_table_contains_duplicate_keys() {
    let (registry, calls) = registry();
    {
        let mut guard = registry.state.lock().unwrap();
        let memory = &mut guard.active.as_mut().unwrap().memory;
        let duplicate = memory.rows[2];
        memory.rows.resize(MAX_PROFILES, duplicate);
    }
    let before = calls.load(Ordering::SeqCst);
    assert_eq!(
        registry.intern(IMAGE, BOOTSTRAP_SEEDS[2]).unwrap(),
        ProfileId(2)
    );
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
}

#[test]
fn prebootstrap_operations_are_explicitly_unavailable() {
    let registry = ProfileRegistry {
        state: Mutex::new(State {
            active: None,
            last_generation: 0,
        }),
    };
    let calls = Arc::new(AtomicUsize::new(0));
    registry
        .install_memory(
            IMAGE,
            Memory {
                rows: Vec::new(),
                calls: calls.clone(),
                block: None,
            },
        )
        .unwrap();
    assert_eq!(registry.intern(IMAGE, 0), Err(ProfileError::BootstrapOrder));
    assert_eq!(
        registry.admit_effect(source(0)).require(source(0)).err(),
        Some(ProfileError::BootstrapOrder)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn foreign_backend_invokes_sysv_gateway_and_uses_only_original_cells() {
    struct Cells {
        count: u32,
        rows: [ProfileRow; MAX_PROFILES],
    }
    thread_local! {
        static CELLS: std::cell::Cell<*mut Cells> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    }
    unsafe extern "sysv64" fn gateway(seed: u32) -> u32 {
        CELLS.with(|slot| {
            // SAFETY: this test installs a boxed sole table for this thread and
            // removes its pointer only after service deactivation below.
            let cells = unsafe { &mut *slot.get() };
            let key = registration_key(seed);
            let count = cells.count as usize;
            if let Some(i) = (0..count).find(|&i| cells.rows[i][0] == key) {
                return i as u32;
            }
            cells.rows[count] = [key; PROFILE_COLUMNS];
            cells.count += 1;
            count as u32
        })
    }
    let mut cells = Box::new(Cells {
        count: 0,
        rows: [[0; PROFILE_COLUMNS]; MAX_PROFILES],
    });
    let raw = std::ptr::addr_of_mut!(*cells);
    CELLS.with(|slot| slot.set(raw));
    let service = ProfileRegistry::new();
    // SAFETY: sole cells/gateway stay alive; this test has no bypassing foreign
    // threads, and touches no cell directly until deactivation has returned.
    let memory = unsafe {
        ForeignRegistry::new(
            NonNull::new(std::ptr::addr_of_mut!((*raw).count)).unwrap(),
            NonNull::new(std::ptr::addr_of_mut!((*raw).rows).cast::<ProfileRow>()).unwrap(),
            gateway,
        )
    };
    unsafe { service.install(IMAGE, memory) }.unwrap();
    assert_eq!(service.bootstrap(IMAGE).unwrap()[2], ProfileId(2));
    assert_eq!(
        service.intern(IMAGE, BOOTSTRAP_SEEDS[2]).unwrap(),
        ProfileId(2)
    );
    let admission = service.admit_effect(source(0));
    assert_eq!(
        admission.require(source(0)).unwrap().rows()[2][19],
        registration_key(BOOTSTRAP_SEEDS[2])
    );
    service.deactivate(IMAGE).unwrap();
    CELLS.with(|slot| slot.set(std::ptr::null_mut()));
    assert_eq!(cells.count, 4);
    assert_eq!(cells.rows[4], [0; PROFILE_COLUMNS]);
}

#[test]
fn bad_gateway_publication_faults_new_events_but_not_earlier_immutable_data() {
    struct Bad {
        memory: Memory,
        corrupt: bool,
    }
    // SAFETY: deliberately models a faulty gateway for post-call validation;
    // it never uses raw pointers or exceeds its owned Vec bounds.
    unsafe impl RegistryMemory for Bad {
        fn count(&self) -> u32 {
            self.memory.count()
        }
        fn row(&self, index: usize) -> ProfileRow {
            self.memory.row(index)
        }
        fn invoke(&mut self, seed: u32) -> u32 {
            let result = self.memory.invoke(seed);
            if self.corrupt {
                self.memory.rows.resize(156, [0; 20]);
            }
            result
        }
    }
    let registry = ProfileRegistry {
        state: Mutex::new(State {
            active: None,
            last_generation: 0,
        }),
    };
    registry
        .install_memory(
            IMAGE,
            Bad {
                memory: Memory {
                    rows: Vec::new(),
                    calls: Arc::new(AtomicUsize::new(0)),
                    block: None,
                },
                corrupt: false,
            },
        )
        .unwrap();
    registry.bootstrap(IMAGE).unwrap();
    let earlier = registry.admit_effect(source(0));
    registry
        .state
        .lock()
        .unwrap()
        .active
        .as_mut()
        .unwrap()
        .memory
        .corrupt = true;
    assert_eq!(
        registry.intern(IMAGE, BOOTSTRAP_SEEDS[0]),
        Err(ProfileError::GatewayPublication)
    );
    assert_eq!(earlier.rows(source(0)).unwrap().len(), 4);
    assert_eq!(
        registry.admit_effect(source(1)).rows(source(1)).err(),
        Some(ProfileError::GatewayPublication)
    );
    assert_eq!(
        earlier.selector(source(1), ProfileId(0), 0, &[]),
        Err(ProfileError::IdentityMismatch)
    );
    registry.deactivate(IMAGE).unwrap();
    assert_eq!(earlier.rows(source(0)).err(), Some(ProfileError::Retired));
}

#[test]
fn teardown_recovers_poison_and_invalidates_transfers_before_reinstall() {
    let (registry, _) = registry();
    let earlier = registry.admit_effect(source(0));
    let owner = registry.clone();
    assert!(thread::spawn(move || {
        let _guard = owner.state.lock().unwrap();
        panic!("fixture poison");
    })
    .join()
    .is_err());
    assert_eq!(
        registry.admit_effect(source(1)).rows(source(1)).err(),
        Some(ProfileError::Poisoned)
    );
    registry.deactivate(IMAGE).unwrap();
    assert_eq!(earlier.rows(source(0)).err(), Some(ProfileError::Retired));
    let next = ImageIdentity {
        generation: 2,
        ..IMAGE
    };
    registry
        .install_memory(
            next,
            Memory {
                rows: Vec::new(),
                calls: Arc::new(AtomicUsize::new(0)),
                block: None,
            },
        )
        .unwrap();
    registry.bootstrap(next).unwrap();
}

#[test]
fn invalid_count_is_neither_clamped_nor_sampled() {
    let (registry, _) = registry();
    registry
        .state
        .lock()
        .unwrap()
        .active
        .as_mut()
        .unwrap()
        .memory
        .rows
        .resize(156, [0; 20]);
    assert_eq!(
        registry.admit_effect(source(0)).require(source(0)).err(),
        Some(ProfileError::InvalidCount(156))
    );
    assert_eq!(
        registry.intern(IMAGE, 0),
        Err(ProfileError::InvalidCount(156))
    );
}
