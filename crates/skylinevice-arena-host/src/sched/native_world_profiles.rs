//! Serialized access to the *original* FXDB profile table; no native shadow registry.
//! Parent installation must close every bypass before exposing this service. The
//! lock defines native operation order, not recovered retail thread interleaving.
#![allow(dead_code)] // Private service; parent owns shared module/installer wiring.

use std::fmt;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) const MAX_PROFILES: usize = 155;
pub(crate) const PROFILE_COLUMNS: usize = 20;
pub(crate) type ProfileRow = [u32; PROFILE_COLUMNS];
pub(crate) const BOOTSTRAP_SEEDS: [u32; 4] = [0xF3136C1C, 0x74CE311E, 0xFD37C39E, 0xBA24D58E];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ProfileId(pub u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ImageIdentity {
    pub base: usize,
    /// Strictly increasing for this service, including same-address reloads.
    pub generation: u64,
}

/// Stable owner-assigned identity, not an address hash. Catalogue and member IDs
/// must distinguish init/full and different archive members with equal ordinals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EffectSource {
    pub image: ImageIdentity,
    pub catalogue: u64,
    pub member: u64,
    pub source_ordinal: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ProfileError {
    Unavailable,
    Poisoned,
    IdentityMismatch,
    Retired,
    InvalidGeneration,
    InvalidCount(u32),
    CapacityMiss { seed: u32 },
    GatewayResult { expected: u32, actual: u32 },
    GatewayPublication,
    BootstrapOrder,
    InvalidProfile(u8),
    InvalidColumn(usize),
    UnrepresentableOrdinal(usize),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FXDB profile service: {self:?}")
    }
}
impl std::error::Error for ProfileError {}
type Result<T> = std::result::Result<T, ProfileError>;

/// A callable trampoline which REPLAYS the verified 10-byte prologue then jumps
/// to original entry+10. SysV EDI / EAX. Neither entry nor body+10 is callable here.
pub(crate) type OriginalGateway = unsafe extern "sysv64" fn(u32) -> u32;

/// Only an installer with the checked image mapping and quiescence proof may
/// construct this. It carries pointers, not copies of mutable registry contents.
pub(crate) struct ForeignRegistry {
    count: NonNull<u32>,
    rows: NonNull<ProfileRow>,
    gateway: OriginalGateway,
}

impl ForeignRegistry {
    /// # Safety
    /// `count` is aligned writable u32 and `rows` names 155 aligned writable
    /// 20-u32 rows in the selected image. They remain mapped until deactivate
    /// returns. `gateway` executes only the verified original call-free primitive,
    /// with its original RIP-relative references targeting these exact cells.
    /// Every writer (including direct/tail/indirect aliases) and retained reader
    /// must use THIS service's mutex or be excluded by a proved owner boundary.
    /// No outside reset/unmap may overlap an active service. Install while guest
    /// threads are quiescent; the gateway must not reenter this service or unwind.
    pub(crate) unsafe fn new(
        count: NonNull<u32>,
        rows: NonNull<ProfileRow>,
        gateway: OriginalGateway,
    ) -> Self {
        Self {
            count,
            rows,
            gateway,
        }
    }
}

// SAFETY: constructor transfers exclusive access discipline to the service;
// foreign memory is touched only while its mutex is held, never via exposed refs.
unsafe impl Send for ForeignRegistry {}

/// Private backend seam permits CPU fixtures without executable title memory.
/// # Safety
/// Calls must read/write the same sole registry; invoke must implement the exact
/// primitive and publish a complete row before count, without reentry/unwinding.
unsafe trait RegistryMemory: Send {
    fn count(&self) -> u32;
    fn row(&self, index: usize) -> ProfileRow;
    fn invoke(&mut self, seed: u32) -> u32;
}

// SAFETY: all bounds are checked by the locked owner before these operations.
unsafe impl RegistryMemory for ForeignRegistry {
    fn count(&self) -> u32 {
        // SAFETY: ForeignRegistry construction guarantees mapping/alignment;
        // callers hold the common mutex. Volatile is not the synchronization.
        unsafe { self.count.as_ptr().read_volatile() }
    }
    fn row(&self, index: usize) -> ProfileRow {
        // SAFETY: caller validated index < committed count <= 155 under mutex.
        unsafe { self.rows.as_ptr().add(index).read_volatile() }
    }
    fn invoke(&mut self, seed: u32) -> u32 {
        // SAFETY: constructor proves original-body ABI, identity and exclusion.
        unsafe { (self.gateway)(seed) }
    }
}

struct Lifetime {
    image: ImageIdentity,
    live: AtomicBool,
}
struct Active<B> {
    memory: B,
    lifetime: Arc<Lifetime>,
    bootstrapped: bool,
    faulted: bool,
}
struct State<B> {
    active: Option<Active<B>>,
    last_generation: u64,
}

/// One instance per process/installation owner. Do not construct one per mount.
pub(crate) struct ProfileRegistry<B = ForeignRegistry> {
    state: Mutex<State<B>>,
}

impl ProfileRegistry<ForeignRegistry> {
    pub(crate) const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                active: None,
                last_generation: 0,
            }),
        }
    }

    /// # Safety
    /// Fulfil ForeignRegistry::new's installation/quiescence contract. The previous
    /// active mapping must be deactivated before installing another lifetime.
    pub(crate) unsafe fn install(
        &self,
        image: ImageIdentity,
        memory: ForeignRegistry,
    ) -> Result<()> {
        self.install_memory(image, memory)
    }
}

// The backend trait is deliberately sealed within this module: its unchecked
// memory operations must not be callable by otherwise safe crate consumers.
#[allow(private_bounds)]
impl<B: RegistryMemory> ProfileRegistry<B> {
    fn install_memory(&self, image: ImageIdentity, memory: B) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| ProfileError::Poisoned)?;
        if state.active.is_some() || image.generation <= state.last_generation || image.base == 0 {
            return Err(ProfileError::InvalidGeneration);
        }
        state.last_generation = image.generation;
        state.active = Some(Active {
            memory,
            lifetime: Arc::new(Lifetime {
                image,
                live: AtomicBool::new(true),
            }),
            bootstrapped: false,
            faulted: false,
        });
        Ok(())
    }

    /// Waits for any current intern/sample, then invalidates transfers and drops
    /// the pointers before returning. Parent may unmap only after this succeeds
    /// AND after its independent guest/raw-reader quiescence requirement is met.
    pub(crate) fn deactivate(&self, image: ImageIdentity) -> Result<()> {
        // Cleanup may recover poison: it does not inspect/call damaged foreign
        // memory, only invalidates tokens and drops the pointer owner.
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let active = state.active.as_ref().ok_or(ProfileError::Unavailable)?;
        if active.lifetime.image != image {
            return Err(ProfileError::IdentityMismatch);
        }
        active.lifetime.live.store(false, Ordering::Release);
        state.active = None;
        self.state.clear_poison();
        Ok(())
    }

    /// Four CPU operations on the device-success path, before mode0 is allowed.
    /// Idempotent only after our own successful bootstrap; a prepopulated table on
    /// first bootstrap is rejected rather than silently accepting shifted IDs.
    pub(crate) fn bootstrap(&self, image: ImageIdentity) -> Result<[ProfileId; 4]> {
        let mut state = self.state.lock().map_err(|_| ProfileError::Poisoned)?;
        let active = state.active.as_mut().ok_or(ProfileError::Unavailable)?;
        check_image(active, image)?;
        if active.bootstrapped {
            return Ok([ProfileId(0), ProfileId(1), ProfileId(2), ProfileId(3)]);
        }
        if active.memory.count() != 0 {
            return Err(ProfileError::BootstrapOrder);
        }
        for (index, seed) in BOOTSTRAP_SEEDS.into_iter().enumerate() {
            if intern_active(active, seed)? != ProfileId(index as u8) {
                active.faulted = true;
                return Err(ProfileError::BootstrapOrder);
            }
        }
        active.bootstrapped = true;
        Ok([ProfileId(0), ProfileId(1), ProfileId(2), ProfileId(3)])
    }

    pub(crate) fn intern(&self, image: ImageIdentity, seed: u32) -> Result<ProfileId> {
        let mut state = self.state.lock().map_err(|_| ProfileError::Poisoned)?;
        let active = state.active.as_mut().ok_or(ProfileError::Unavailable)?;
        check_image(active, image)?;
        if !active.bootstrapped {
            return Err(ProfileError::BootstrapOrder);
        }
        intern_active(active, seed)
    }

    /// Call once per effect in source member order AFTER ordered source technique
    /// materialization, BEFORE advancing/publishing. The returned data owns no
    /// lock: lowering, archive I/O, publication and lazy readiness occur outside.
    /// Failure is metadata, not a reason to block unrelated effect publication.
    pub(crate) fn admit_effect(&self, source: EffectSource) -> ProfileAdmission {
        match self.capture(source) {
            Ok(prefix) => ProfileAdmission::Available(prefix),
            Err(reason) => ProfileAdmission::Unavailable { source, reason },
        }
    }

    fn capture(&self, source: EffectSource) -> Result<AdmittedPrefix> {
        let state = self.state.lock().map_err(|_| ProfileError::Poisoned)?;
        let active = state.active.as_ref().ok_or(ProfileError::Unavailable)?;
        check_image(active, source.image)?;
        if !active.bootstrapped {
            return Err(ProfileError::BootstrapOrder);
        }
        let count = bounded_count(&active.memory)?;
        let rows = (0..count).map(|i| active.memory.row(i)).collect();
        Ok(AdmittedPrefix {
            source,
            rows,
            lifetime: Arc::clone(&active.lifetime),
        })
    }
}

fn check_image<B>(active: &Active<B>, image: ImageIdentity) -> Result<()> {
    if active.lifetime.image != image {
        return Err(ProfileError::IdentityMismatch);
    }
    if !active.lifetime.live.load(Ordering::Acquire) {
        return Err(ProfileError::Retired);
    }
    if active.faulted {
        return Err(ProfileError::GatewayPublication);
    }
    Ok(())
}
fn bounded_count(memory: &impl RegistryMemory) -> Result<usize> {
    let count = memory.count();
    if count > MAX_PROFILES as u32 {
        return Err(ProfileError::InvalidCount(count));
    }
    Ok(count as usize)
}
fn registration_key(seed: u32) -> u32 {
    let x = seed.wrapping_mul(9);
    (x ^ (x >> 11)).wrapping_mul(32769)
}
fn intern_active<B: RegistryMemory>(active: &mut Active<B>, seed: u32) -> Result<ProfileId> {
    let result = intern_locked(&mut active.memory, seed);
    if matches!(
        result,
        Err(ProfileError::GatewayResult { .. } | ProfileError::GatewayPublication)
    ) {
        // Refuse new accesses to a damaged registry; already captured immutable
        // prefixes remain valid until actual image-lifecycle deactivation.
        active.faulted = true;
    }
    result
}

fn intern_locked(memory: &mut impl RegistryMemory, seed: u32) -> Result<ProfileId> {
    let count = bounded_count(memory)?;
    let key = registration_key(seed);
    let hit = (0..count).find(|&index| memory.row(index)[0] == key);
    let expected = match hit {
        Some(index) => index,
        None if count == MAX_PROFILES => return Err(ProfileError::CapacityMiss { seed }),
        None => count,
    };
    let actual = memory.invoke(seed);
    if actual != expected as u32 {
        return Err(ProfileError::GatewayResult {
            expected: expected as u32,
            actual,
        });
    }
    let after = bounded_count(memory).map_err(|_| ProfileError::GatewayPublication)?;
    if after != count + usize::from(hit.is_none()) || memory.row(expected)[0] != key {
        return Err(ProfileError::GatewayPublication);
    }
    Ok(ProfileId(expected as u8))
}

/// Transfer this SAME value/Arc from source effect to lazy readiness and row180.
/// Never recapture by effect name, opaque handle or reused title address.
#[derive(Clone)]
pub(crate) enum ProfileAdmission {
    Available(AdmittedPrefix),
    Unavailable {
        source: EffectSource,
        reason: ProfileError,
    },
}
#[derive(Clone)]
pub(crate) struct AdmittedPrefix {
    source: EffectSource,
    rows: Arc<[ProfileRow]>,
    lifetime: Arc<Lifetime>,
}
impl ProfileAdmission {
    pub(crate) fn rows(&self, source: EffectSource) -> Result<&[ProfileRow]> {
        Ok(self.require(source)?.rows())
    }

    pub(crate) fn selector(
        &self,
        source: EffectSource,
        profile: ProfileId,
        column: usize,
        hashes: &[u32],
    ) -> Result<u8> {
        self.require(source)?.selector(profile, column, hashes)
    }

    pub(crate) fn require(&self, source: EffectSource) -> Result<&AdmittedPrefix> {
        let (actual, prefix) = match self {
            Self::Available(prefix) => (prefix.source, Ok(prefix)),
            Self::Unavailable { source, reason } => (*source, Err(reason.clone())),
        };
        if actual != source {
            return Err(ProfileError::IdentityMismatch);
        }
        let prefix = prefix?;
        if !prefix.lifetime.live.load(Ordering::Acquire) {
            return Err(ProfileError::Retired);
        }
        Ok(prefix)
    }
}
impl AdmittedPrefix {
    pub(crate) fn source(&self) -> EffectSource {
        self.source
    }
    fn rows(&self) -> &[ProfileRow] {
        &self.rows
    }

    /// First source-ordered equal technique; rows in the unregistered legal tail
    /// are FF, NOT unavailable. Input hashes must be the materialized ordered list.
    /// This does not perform suffix rewriting or pass/readiness validation.
    fn selector(&self, profile: ProfileId, column: usize, hashes: &[u32]) -> Result<u8> {
        if !self.lifetime.live.load(Ordering::Acquire) {
            return Err(ProfileError::Retired);
        }
        if usize::from(profile.0) >= MAX_PROFILES {
            return Err(ProfileError::InvalidProfile(profile.0));
        }
        if column >= PROFILE_COLUMNS {
            return Err(ProfileError::InvalidColumn(column));
        }
        let Some(row) = self.rows.get(usize::from(profile.0)) else {
            return Ok(0xff);
        };
        match hashes.iter().position(|&hash| hash == row[column]) {
            Some(ordinal) if ordinal < 255 => Ok(ordinal as u8),
            Some(ordinal) => Err(ProfileError::UnrepresentableOrdinal(ordinal)),
            None => Ok(0xff),
        }
    }
}

#[cfg(test)]
#[path = "native_world_profiles_tests.rs"]
mod tests;
