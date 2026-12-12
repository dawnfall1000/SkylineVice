//! CPU-only world-list FXDB selection. The effect owner supplies readiness and admits
//! profile keys at the proved load boundary. Neither selection nor scope transitions
//! consult live profile globals, legacy renderer TLS, or native pass handles.
#![allow(dead_code)] // service awaiting wiring by the world-list owner

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use anyhow::{Context, ensure};

use super::title_mem::TitleMemory;
use super::world_material::MaterialPlan;
use super::world_raster::Technique;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry};
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;

pub(crate) const PROFILE_COLUMNS: usize = 20;
pub(crate) const MAX_PROFILES: usize = 155;
const MISS: u8 = 0xff;
const STARTUP_PROFILE: ProfileId = ProfileId(2);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ProfileId(pub u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TechniqueProfiles {
    pub current: ProfileId,
    pub fallback: Option<ProfileId>,
}

impl TechniqueProfiles {
    pub(crate) const fn current_only(current: ProfileId) -> Self {
        Self {
            current,
            fallback: None,
        }
    }

    /// Numeric initializer, not an assumption about the name registered at row 2.
    pub(crate) const fn startup() -> Self {
        Self::current_only(STARTUP_PROFILE)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum SelectorError {
    TooManyProfiles(usize),
    MissingProfile(ProfileId),
    ProfileNotAdmitted { id: ProfileId, admitted: usize },
    InvalidKind(u8),
    MissingReadiness,
    PublicationMismatch,
    InvalidTechniqueName(usize),
    UnrepresentableOrdinal(usize),
    InvalidSelector(u32),
    InvalidPassRange(usize),
    InvalidVariation { selector: u8, variation: u32 },
}

impl fmt::Display for SelectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::TooManyProfiles(n) => write!(f, "{n} FXDB profiles exceeds {MAX_PROFILES}"),
            Self::MissingProfile(id) => write!(f, "FXDB profile {} is out of range", id.0),
            Self::ProfileNotAdmitted { id, admitted } => {
                write!(
                    f,
                    "FXDB profile {} is outside the {admitted} admitted rows",
                    id.0
                )
            }
            Self::InvalidKind(kind) => write!(f, "invalid FXDB profile column {kind}"),
            Self::MissingReadiness => f.write_str("effect has no owned FXDB readiness"),
            Self::PublicationMismatch => {
                f.write_str("FXDB selection belongs to another effect publication")
            }
            Self::InvalidTechniqueName(i) => write!(f, "FXDB technique {i} has no readable name"),
            Self::UnrepresentableOrdinal(i) => {
                write!(f, "FXDB technique {i} cannot be a selector byte")
            }
            Self::InvalidSelector(selector) => write!(f, "invalid FXDB selector {selector:#04x}"),
            Self::InvalidPassRange(i) => write!(f, "invalid FXDB pass range for technique {i}"),
            Self::InvalidVariation {
                selector,
                variation,
            } => {
                write!(
                    f,
                    "FXDB variation {variation} is outside selector {selector:#04x}"
                )
            }
        }
    }
}

impl std::error::Error for SelectorError {}

type SelectionResult<T> = Result<T, SelectorError>;
type ProfileRow = [u32; PROFILE_COLUMNS];

/// The counted prefix of the 155 x 20 hash-key registry, copied by value.
/// No absent row is synthesized as either a hash-zero row or a selector miss.
pub(crate) struct ProfileKeys {
    rows: Box<[ProfileRow]>,
}

impl ProfileKeys {
    pub(crate) fn new(rows: &[ProfileRow]) -> SelectionResult<Self> {
        if rows.len() > MAX_PROFILES {
            return Err(SelectorError::TooManyProfiles(rows.len()));
        }
        Ok(Self { rows: rows.into() })
    }

    pub(crate) fn row(&self, profile: ProfileId) -> SelectionResult<&ProfileRow> {
        let index = usize::from(profile.0);
        if index >= MAX_PROFILES {
            return Err(SelectorError::MissingProfile(profile));
        }
        self.rows
            .get(index)
            .ok_or(SelectorError::ProfileNotAdmitted {
                id: profile,
                admitted: self.rows.len(),
            })
    }

    /// Optional capture for a caller that owns the stable registration boundary.
    /// Both absolute addresses must already be resolved and validated for its title version.
    pub(crate) fn capture(
        mem: &dyn TitleMemory,
        count_address: usize,
        rows_address: usize,
    ) -> anyhow::Result<Self> {
        ensure!(
            count_address.checked_add(4).is_some(),
            "FXDB profile count address overflow"
        );
        let count = mem
            .u32_at(count_address)
            .context("FXDB profile registry count")? as usize;
        if count > MAX_PROFILES {
            return Err(SelectorError::TooManyProfiles(count).into());
        }
        const ROW_BYTES: usize = PROFILE_COLUMNS * 4;
        ensure!(
            rows_address.checked_add(count * ROW_BYTES).is_some(),
            "FXDB profile rows address overflow"
        );
        let mut rows = Vec::with_capacity(count);
        for profile in 0..count {
            let mut bytes = [0; ROW_BYTES];
            mem.read(rows_address + profile * ROW_BYTES, &mut bytes)
                .with_context(|| format!("FXDB profile registry row {profile}"))?;
            rows.push(std::array::from_fn(|i| {
                let j = 4 * i;
                u32::from_le_bytes([bytes[j], bytes[j + 1], bytes[j + 2], bytes[j + 3]])
            }));
        }
        Ok(Self {
            rows: rows.into_boxed_slice(),
        })
    }
}

/// A publication identity from row 180, not just an effect address. The Arc
/// stays alive when an admitted snapshot or a selected pass escapes the caller.
#[derive(Clone)]
pub(crate) struct OwnedEffect {
    image: usize,
    address: usize,
    readiness: Arc<EffectReadiness>,
    entry_index: usize,
}

impl OwnedEffect {
    pub(crate) fn acquire(image: usize, address: usize) -> SelectionResult<Self> {
        let (name, readiness) =
            owned_effect_readiness(image, address).ok_or(SelectorError::MissingReadiness)?;
        Self::from_readiness(image, address, name, readiness)
    }

    /// For an owner admitting a snapshot at publication rather than acquiring it afterwards.
    pub(crate) fn from_readiness(
        image: usize,
        address: usize,
        name: &str,
        readiness: Arc<EffectReadiness>,
    ) -> SelectionResult<Self> {
        let entry = readiness
            .effect(name)
            .ok_or(SelectorError::MissingReadiness)?;
        let entry_index = readiness
            .effects()
            .iter()
            .position(|row| std::ptr::eq(row, entry))
            .ok_or(SelectorError::MissingReadiness)?;
        Ok(Self {
            image,
            address,
            readiness,
            entry_index,
        })
    }

    fn entry(&self) -> &EffectReadinessEntry {
        &self.readiness.effects()[self.entry_index]
    }

    pub(crate) fn image(&self) -> usize {
        self.image
    }

    pub(crate) fn address(&self) -> usize {
        self.address
    }

    pub(crate) fn readiness(&self) -> &Arc<EffectReadiness> {
        &self.readiness
    }

    pub(crate) fn effect_ordinal(&self) -> usize {
        self.entry().ordinal
    }

    /// Join both exact source address and mounted readiness. Two addresses with
    /// the same name/catalogue do not establish the same binding publication.
    pub(crate) fn validate_material_plan(
        &self,
        plan: &MaterialPlan<Arc<EffectReadiness>>,
    ) -> SelectionResult<()> {
        if self.image != plan.image
            || self.address != plan.effect
            || !Arc::ptr_eq(self.readiness(), &plan.readiness)
            || self.effect_ordinal() != plan.effect_ordinal
            || !self
                .readiness
                .effect(plan.name)
                .is_some_and(|entry| std::ptr::eq(entry, self.entry()))
        {
            return Err(SelectorError::PublicationMismatch);
        }
        Ok(())
    }

    pub(crate) fn same_publication(&self, other: &Self) -> bool {
        self.image == other.image
            && self.address == other.address
            && self.entry_index == other.entry_index
            && Arc::ptr_eq(&self.readiness, &other.readiness)
    }

    /// `011DE090`: the caller already chose its selector. No profile lookup or
    /// fallback, and no check of GPU/link readiness at this CPU-only seam.
    pub(crate) fn select_explicit_pass(
        &self,
        selector: u32,
        variation: u32,
    ) -> SelectionResult<OwnedPassSelection> {
        if selector >= u32::from(MISS) {
            return Err(SelectorError::InvalidSelector(selector));
        }
        let selector = selector as u8;
        let technique = checked_technique(self.entry(), selector)?;
        let (relative, absolute) = technique.variation(variation)?;
        Ok(OwnedPassSelection {
            effect: self.clone(),
            selector,
            relative,
            absolute,
        })
    }
}

/// Only an explicit load-boundary admission creates this join. Do not refresh it
/// at draw time: newly registered keys may not have been present when this effect loaded.
pub(crate) struct AdmittedProfileKeys {
    effect: OwnedEffect,
    keys: Arc<ProfileKeys>,
    first_by_hash: HashMap<u32, usize>,
}

impl AdmittedProfileKeys {
    /// The exact effect lease captured with these keys. A caller acquiring the
    /// row-180 snapshot need not perform an independent address lookup.
    pub(crate) fn effect(&self) -> &OwnedEffect {
        &self.effect
    }

    pub(crate) fn admit_at_load(
        effect: OwnedEffect,
        keys: Arc<ProfileKeys>,
    ) -> SelectionResult<Self> {
        let bytes = effect.readiness.catalog().bytes();
        let mut first_by_hash = HashMap::new();
        for (ordinal, technique) in effect.entry().techniques.iter().enumerate() {
            let name = bytes
                .get(technique.name.clone())
                .ok_or(SelectorError::InvalidTechniqueName(ordinal))?;
            first_by_hash.entry(name_hash(name)).or_insert(ordinal);
        }
        Ok(Self {
            effect,
            keys,
            first_by_hash,
        })
    }

    pub(crate) fn select(
        &self,
        effect: &OwnedEffect,
        profiles: TechniqueProfiles,
        kind: u8,
    ) -> SelectionResult<Option<SelectedTechnique>> {
        self.check_publication(effect)?;
        let selected = select_range(
            effect.entry(),
            &self.keys,
            &self.first_by_hash,
            profiles,
            kind,
        )?;
        Ok(selected.map(|range| SelectedTechnique {
            effect: effect.clone(),
            keys: Arc::clone(&self.keys),
            range,
            kind,
        }))
    }

    /// 0851FCD6 through 0851FD8D. Stock CPU readers (including 00312A90)
    /// read the same frozen profile prefix as the native technique selector.
    pub(crate) fn selector_bytes(&self) -> SelectionResult<[[u8; PROFILE_COLUMNS]; MAX_PROFILES]> {
        let mut table = [[MISS; PROFILE_COLUMNS]; MAX_PROFILES];
        for (profile, row) in table.iter_mut().take(self.keys.rows.len()).enumerate() {
            for (column, byte) in row.iter_mut().enumerate() {
                *byte = lookup(&self.keys, &self.first_by_hash, ProfileId(profile as u8), column as u8)?;
            }
        }
        Ok(table)
    }

    /// `00312A10`: probe the current row at column 16 or 17. This tests selector
    /// availability, not pass count or native materialization, and never tries fallback.
    pub(crate) fn probe_setup(
        &self,
        effect: &OwnedEffect,
        current: ProfileId,
        skinned: bool,
    ) -> SelectionResult<bool> {
        self.check_publication(effect)?;
        let selector = lookup(
            &self.keys,
            &self.first_by_hash,
            current,
            16 + u8::from(skinned),
        )?;
        if selector == MISS {
            return Ok(false);
        }
        checked_technique(effect.entry(), selector)?;
        Ok(true)
    }

    fn check_publication(&self, effect: &OwnedEffect) -> SelectionResult<()> {
        if !self.effect.same_publication(effect) {
            return Err(SelectorError::PublicationMismatch);
        }
        Ok(())
    }
}

fn lookup(
    keys: &ProfileKeys,
    first_by_hash: &HashMap<u32, usize>,
    profile: ProfileId,
    kind: u8,
) -> SelectionResult<u8> {
    if usize::from(kind) >= PROFILE_COLUMNS {
        return Err(SelectorError::InvalidKind(kind));
    }
    // 0851FD64..0851FD8D fills every unregistered load-time row through
    // 154 with FF. Later registration does not backfill this snapshot: it
    // remains a legitimate miss and may take the caller's fallback row.
    let row = match keys.row(profile) {
        Ok(row) => row,
        Err(SelectorError::ProfileNotAdmitted { .. }) => return Ok(MISS),
        Err(error) => return Err(error),
    };
    let key = row[usize::from(kind)];
    match first_by_hash.get(&key).copied() {
        None => Ok(MISS),
        Some(i) if i < usize::from(MISS) => Ok(i as u8),
        Some(i) => Err(SelectorError::UnrepresentableOrdinal(i)),
    }
}

fn select_range(
    entry: &EffectReadinessEntry,
    keys: &ProfileKeys,
    first_by_hash: &HashMap<u32, usize>,
    profiles: TechniqueProfiles,
    kind: u8,
) -> SelectionResult<Option<TechniqueRange>> {
    let mut selector = lookup(keys, first_by_hash, profiles.current, kind)?;
    if selector == MISS
        && let Some(fallback) = profiles.fallback
    {
        selector = lookup(keys, first_by_hash, fallback, kind)?;
    }
    if selector == MISS {
        return Ok(None);
    }
    let selected = checked_technique(entry, selector)?;
    // Zero count is empty work after a hit, not a miss that permits fallback.
    Ok((selected.count != 0).then_some(selected))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TechniqueRange {
    selector: u8,
    first: u16,
    count: u8,
}

impl TechniqueRange {
    fn absolute(self) -> Range<usize> {
        let start = usize::from(self.first);
        start..start + usize::from(self.count)
    }

    fn variation(self, variation: u32) -> SelectionResult<(u8, usize)> {
        if variation >= u32::from(self.count) {
            return Err(SelectorError::InvalidVariation {
                selector: self.selector,
                variation,
            });
        }
        Ok((
            variation as u8,
            usize::from(self.first) + variation as usize,
        ))
    }
}

fn checked_technique(
    entry: &EffectReadinessEntry,
    selector: u8,
) -> SelectionResult<TechniqueRange> {
    let ordinal = usize::from(selector);
    let row = entry
        .techniques
        .get(ordinal)
        .filter(|_| selector != MISS)
        .ok_or(SelectorError::InvalidSelector(u32::from(selector)))?;
    let range = TechniqueRange {
        selector,
        first: ((row.word >> 15) & 0x1ff) as u16,
        count: (row.word >> 24) as u8,
    };
    if row.ordinal != ordinal
        || row.passes != range.absolute()
        || row.passes.end > entry.passes.len()
    {
        return Err(SelectorError::InvalidPassRange(ordinal));
    }
    Ok(range)
}

#[derive(Clone)]
pub(crate) struct SelectedTechnique {
    effect: OwnedEffect,
    keys: Arc<ProfileKeys>,
    range: TechniqueRange,
    kind: u8,
}

impl SelectedTechnique {
    pub(crate) fn selector(&self) -> u8 {
        self.range.selector
    }
    pub(crate) fn kind(&self) -> u8 {
        self.kind
    }
    pub(crate) fn pass_count(&self) -> u8 {
        self.range.count
    }
    pub(crate) fn absolute_passes(&self) -> Range<usize> {
        self.range.absolute()
    }
    pub(crate) fn effect(&self) -> &OwnedEffect {
        &self.effect
    }
    pub(crate) fn admitted_keys(&self) -> &Arc<ProfileKeys> {
        &self.keys
    }

    /// `(selector, relative_pass)` for `world_material`; absolute ordinals are
    /// not passed to its `pass_index` argument.
    pub(crate) fn material_args(&self, relative_pass: u32) -> SelectionResult<(u8, u32)> {
        self.range.variation(relative_pass)?;
        Ok((self.selector(), relative_pass))
    }

    pub(crate) fn raster_technique(&self, relative_pass: u32) -> SelectionResult<Technique> {
        let (pass, _) = self.range.variation(relative_pass)?;
        Ok(Technique {
            index: self.selector(),
            pass,
        })
    }
}

pub(crate) struct OwnedPassSelection {
    effect: OwnedEffect,
    selector: u8,
    relative: u8,
    absolute: usize,
}

impl OwnedPassSelection {
    pub(crate) fn effect(&self) -> &OwnedEffect {
        &self.effect
    }
    pub(crate) fn absolute_pass(&self) -> usize {
        self.absolute
    }
    pub(crate) fn material_args(&self) -> (u8, u32) {
        (self.selector, u32::from(self.relative))
    }
    pub(crate) fn raster_technique(&self) -> Technique {
        Technique {
            index: self.selector,
            pass: self.relative,
        }
    }
}

/// `0009B250`: compare as signed before narrowing to the low byte.
pub(crate) const fn kind_0009b250(kind: i32) -> u8 {
    (if kind <= 7 {
        kind.wrapping_add(8)
    } else {
        kind
    }) as u8
}

/// `00301320`: bit 39 of the resolved item's subobject qword; absence means zero.
pub(crate) fn kind_00301320(kind: i32, item_sub_qword: Option<u64>) -> u8 {
    let bias = item_sub_qword.map_or(0, |word| ((word >> 39) & 1) as i32);
    kind_0009b250(kind.wrapping_add(bias))
}

/// `00316600`: already normalized by its caller; take the low byte directly.
pub(crate) const fn kind_00316600(kind: i32) -> u8 {
    kind as u8
}

/// Native logical profile state. The caller supplies already resolved IDs and
/// takes the producer's gates before entering the relevant scope.
pub(crate) struct ProfileState {
    profiles: TechniqueProfiles,
    phase_saved: Option<ProfileId>,
    subpass_depth: usize,
    subpass_saved: Option<ProfileId>,
}

impl ProfileState {
    pub(crate) fn new(profiles: TechniqueProfiles) -> Self {
        Self {
            profiles,
            phase_saved: None,
            subpass_depth: 0,
            subpass_saved: None,
        }
    }

    pub(crate) fn profiles(&self) -> TechniqueProfiles {
        self.profiles
    }

    pub(crate) fn set_current_only(&mut self, current: ProfileId) {
        self.profiles = TechniqueProfiles::current_only(current);
    }

    /// `011E3040`: a begin that takes the save branch overwrites the single slot.
    pub(crate) fn begin_phase(&mut self, next: ProfileId) {
        self.phase_saved = Some(self.profiles.current);
        self.set_current_only(next);
    }

    /// `011FD3C0`: either finisher consumes the same slot and clears fallback.
    pub(crate) fn finish_phase(&mut self) {
        let saved = self.phase_saved.take().unwrap_or(STARTUP_PROFILE);
        self.set_current_only(saved);
    }

    /// `None` represents the stock begin path that does not take the profile-save branch.
    pub(crate) fn with_phase<T>(
        &mut self,
        start: Option<ProfileId>,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if let Some(profile) = start {
            self.begin_phase(profile);
        }
        self.run_scope(Exit::Phase, run)
    }

    pub(crate) fn with_override<T>(
        &mut self,
        selected: ProfileId,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let saved = self.profiles.current;
        self.profiles = TechniqueProfiles {
            current: selected,
            fallback: Some(saved),
        };
        self.run_scope(Exit::CurrentOnly(saved), run)
    }

    /// `0032AF00` / `003324B0`: run the key resolver under the `{2,None}` prelude,
    /// with the incoming current captured before the prelude.
    pub(crate) fn with_world_override<T, E>(
        &mut self,
        resolve: impl FnOnce(TechniqueProfiles) -> Result<ProfileId, E>,
        run: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let saved = self.profiles.current;
        self.profiles = TechniqueProfiles::startup();
        self.run_scope(Exit::CurrentOnly(saved), |state| {
            let selected = resolve(state.profiles)?;
            state.profiles = TechniqueProfiles {
                current: selected,
                fallback: Some(saved),
            };
            run(state)
        })
    }

    /// Proxy pre/post family whose post names a registered reset, not the incoming current.
    pub(crate) fn with_registered_reset<T>(
        &mut self,
        selected: ProfileId,
        reset: ProfileId,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.set_current_only(selected);
        self.run_scope(Exit::CurrentOnly(reset), run)
    }

    /// `02609760`: enter shared subpass depth without changing current. The
    /// caller chooses whether its path takes this enter and outermost restore.
    pub(crate) fn with_subpass<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        if self.subpass_depth == 0 {
            self.subpass_saved = Some(self.profiles.current);
        }
        self.subpass_depth += 1;
        self.run_scope(Exit::Subpass, run)
    }

    /// `02601860` / `040094A0`: `next` comes from the caller's remap table.
    /// Nested changes persist until the outermost subpass or remap exits.
    pub(crate) fn with_remap<T>(
        &mut self,
        next: Option<ProfileId>,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Some(next) = next.filter(|&next| next != self.profiles.current) else {
            return run(self);
        };
        self.with_subpass(|state| {
            state.set_current_only(next);
            run(state)
        })
    }

    fn run_scope<T>(&mut self, exit: Exit, run: impl FnOnce(&mut Self) -> T) -> T {
        let scope = ProfileExit { state: self, exit };
        run(&mut *scope.state)
    }
}

#[derive(Clone, Copy)]
enum Exit {
    Phase,
    CurrentOnly(ProfileId),
    Subpass,
}

struct ProfileExit<'a> {
    state: &'a mut ProfileState,
    exit: Exit,
}

impl Drop for ProfileExit<'_> {
    fn drop(&mut self) {
        let state = &mut *self.state;
        match self.exit {
            Exit::Phase => state.finish_phase(),
            Exit::CurrentOnly(saved) => state.set_current_only(saved),
            Exit::Subpass => {
                state.subpass_depth -= 1;
                if state.subpass_depth == 0
                    && let Some(saved) = state.subpass_saved.take()
                {
                    state.set_current_only(saved);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
