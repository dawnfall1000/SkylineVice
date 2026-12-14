//! 0009B2A4..0009B2C2 and 003013CE share the active profile. Cache each
//! mounted effect and normalized technique column independently per list.

#[path = "depth_passes.rs"]
mod depth_passes;
pub(crate) use depth_passes::{Packet, upload, validated_plan};

use super::{TitleMemory, depth_item::Item};
use crate::native_geometry::world_select::{
    ProfileId, SelectedTechnique, TechniqueProfiles, kind_0009b250,
};
use crate::startup_output::startup_row180_passtables::owned_world_profiles;
use anyhow::{Context, Result};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::ops::Range;

pub(super) struct List {
    image: usize,
    profile: Result<u8>,
    cache: HashMap<(usize, u8), Result<Option<SelectedTechnique>>>,
    counts: Counts,
    plans: depth_passes::Plans,
}

#[derive(Default)]
struct Counts {
    kinds: BTreeSet<u8>,
    selected: usize,
    passes: usize,
    misses: usize,
    errors: usize,
    first: Option<(usize, u8, Range<usize>)>,
    first_miss: Option<usize>,
    first_error: Option<String>,
}

impl Counts {
    fn hit(&mut self, effect: usize, selector: u8, range: Range<usize>) {
        self.selected += 1;
        self.passes += range.len();
        self.first.get_or_insert((effect, selector, range));
    }

    fn error(&mut self, address: usize, what: &str, error: &anyhow::Error) {
        self.errors += 1;
        self.first_error
            .get_or_insert_with(|| format!("{what}={address:#x} {error:#}"));
    }
}

impl List {
    pub(super) fn new(image: usize, profile: Result<u8>) -> Self {
        Self {
            image,
            profile,
            cache: HashMap::new(),
            counts: Counts::default(),
            plans: depth_passes::Plans::default(),
        }
    }

    pub(super) fn cascade(image: usize, profile: u8) -> Self {
        let mut list = Self::new(image, Ok(profile));
        list.plans.cascade = true;
        list
    }

    pub(super) fn setup_profile(&self) -> Option<(usize, u8)> {
        self.profile
            .as_ref()
            .ok()
            .map(|&profile| (self.image, profile))
    }

    pub(super) fn capture(&mut self, mem: &dyn TitleMemory, item: Item) {
        self.capture_kind(mem, item, kind_0009b250(0));
    }

    /// The caller has already applied the mode and geometry bias at 00301389.
    pub(super) fn capture_kind(&mut self, mem: &dyn TitleMemory, item: Item, kind: u8) {
        self.counts.kinds.insert(kind);
        let material = item.material;
        let effect = match mem.u64_at(material) {
            Ok(value) => value as usize,
            Err(error) => return self.counts.error(material, "material", &error),
        };
        let profile = match &self.profile {
            Ok(value) => *value,
            Err(error) => return self.counts.error(effect, "effect", error),
        };
        let image = self.image;
        let result = self.cache.entry((effect, kind)).or_insert_with(|| {
            let keys = owned_world_profiles(image, effect).context("depth effect profiles")?;
            Ok(keys.select(
                keys.effect(),
                TechniqueProfiles::current_only(ProfileId(profile)),
                kind,
            )?)
        });
        match result {
            Ok(Some(selected)) => {
                self.counts
                    .hit(effect, selected.selector(), selected.absolute_passes());
                self.plans.capture(mem, item, selected);
            }
            Ok(None) => {
                self.counts.misses += 1;
                self.counts.first_miss.get_or_insert(effect);
            }
            Err(error) => self.counts.error(effect, "effect", error),
        }
    }

    // Carried overrides can revisit the same column under another profile.
    pub(super) fn capture_selected(&mut self, mem: &dyn TitleMemory, item: Item, selected: &SelectedTechnique) {
        self.counts.kinds.insert(selected.kind());
        self.counts.hit(selected.effect().address(), selected.selector(), selected.absolute_passes());
        self.plans.capture(mem, item, selected);
    }

    pub(super) fn complete_cascade(&self) -> bool {
        self.complete_caster() && self.counts.misses == 0
    }

    /// 011EFEEF clears +125D1. With fallback disabled, 001AD845 calls
    /// 001AE852 and 001AD8B6 skips a caster material on selector 0xff.
    pub(super) fn complete_caster(&self) -> bool {
        self.plans.cascade && self.counts.errors == 0
            && self.counts.passes == self.plans.packets.len()
    }

    pub(super) fn packets(&mut self) -> &mut [Packet] {
        &mut self.plans.packets
    }

    pub(super) fn append_packets(&mut self, packets: &mut Vec<Packet>) {
        packets.append(&mut self.plans.packets);
    }

    /// The exact retained technique for downstream relative-pass selection.
    pub(super) fn selected(&self, effect: usize) -> Option<&SelectedTechnique> {
        self.cache
            .get(&(effect, kind_0009b250(0)))?
            .as_ref()
            .ok()?
            .as_ref()
    }

    pub(super) fn describe(&self, line: &mut String) {
        let c = &self.counts;
        if c.kinds.iter().all(|&kind| kind == kind_0009b250(0)) {
            let _ = write!(
                line,
                " mode0_techniques profile={:?} kind={}",
                self.profile,
                kind_0009b250(0),
            );
        } else {
            let _ = write!(
                line,
                " techniques profile={:?} kinds={:?}",
                self.profile, c.kinds
            );
        }
        let _ = write!(
            line,
            " selections={} passes={} misses={} errors={}",
            c.selected, c.passes, c.misses, c.errors,
        );
        if let Some((effect, selector, range)) = &c.first {
            let _ = write!(
                line,
                " first_effect={effect:#x} selector={selector} range={range:?}"
            );
        }
        if let Some(effect) = c.first_miss {
            let _ = write!(line, " first_ff_effect={effect:#x}");
        }
        if let Some(error) = &c.first_error {
            let _ = write!(line, " first_technique_error={error}");
        }
        self.plans.describe(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn item(material: usize) -> Item {
        Item {
            proxy: 1,
            drawable: 2,
            model: 3,
            material,
            source_geometry: 4,
            source_index: 5,
            output_index: 6,
        }
    }

    #[test]
    fn count_candidates_and_passes_separately_and_cache_misses_and_errors() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut list = List::new(0x10000, Ok(9));
        list.counts.hit(0x20000, 0, 2..5);
        list.counts.hit(0x20000, 0, 2..5);
        assert_eq!((list.counts.selected, list.counts.passes), (2, 6));
        list.cache.insert((0x30000, kind_0009b250(0)), Ok(None));
        list.cache.insert(
            (0x40000, kind_0009b250(0)),
            Err(anyhow::anyhow!("fixture unavailable")),
        );
        for effect in [0x30000, 0x40000, 0x30000, 0x40000] {
            mem.put_u64(0x50000, effect)?;
            list.capture(&mem, item(0x50000));
        }
        assert_eq!((list.counts.misses, list.counts.errors), (2, 2));
        assert_eq!(list.cache.len(), 2);
        assert!(list.selected(0x30000).is_none());
        let mut line = String::new();
        list.describe(&mut line);
        assert!(line.contains("mode0_techniques profile=Ok(9) kind=8"));
        assert!(line.contains("first_effect=0x20000 selector=0 range=2..5"));
        assert!(line.contains("first_ff_effect=0x30000"));
        assert!(line.contains("effect=0x40000 fixture unavailable"));
        Ok(())
    }

    #[test]
    fn caster_accepts_selector_misses_only() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x50000, 0x30000)?;
        assert!(!List::new(0x10000, Ok(2)).complete_caster());
        let mut list = List::cascade(0x10000, 2);
        list.cache.insert((0x30000, 9), Ok(None));
        list.capture_kind(&mem, item(0x50000), 9);
        assert!(list.complete_caster());
        assert!(!list.complete_cascade());
        list.cache
            .insert((0x30000, 10), Err(anyhow::anyhow!("effect unavailable")));
        list.capture_kind(&mem, item(0x50000), 10);
        assert!(!list.complete_caster());

        let mut incomplete = List::cascade(0x10000, 2);
        incomplete.counts.hit(0x30000, 1, 0..1);
        assert!(!incomplete.complete_caster());
        Ok(())
    }

    #[test]
    fn same_effect_keeps_distinct_geometry_columns() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x50000, 0x30000)?;
        let mut list = List::new(0x10000, Ok(2));
        list.cache.insert((0x30000, 9), Ok(None));
        list.cache
            .insert((0x30000, 10), Err(anyhow::anyhow!("biased column")));
        for kind in [9, 10, 9] {
            list.capture_kind(&mem, item(0x50000), kind);
        }
        assert_eq!((list.counts.misses, list.counts.errors), (2, 1));
        assert_eq!(list.cache.len(), 2);
        let mut line = String::new();
        list.describe(&mut line);
        assert!(line.contains("techniques profile=Ok(2) kinds={9, 10}"));
        assert!(line.contains("effect=0x30000 biased column"));
        assert!(!line.contains("mode0_techniques"));
        Ok(())
    }

    #[test]
    fn missing_profile_is_an_error_without_using_a_default() {
        let mut list = List::new(1, Err(anyhow::anyhow!("no profile")));
        list.capture(&FakeMemory::default(), item(0x20000));
        assert!(list.cache.is_empty());
        assert_eq!(list.counts.errors, 1);
        assert_eq!(list.counts.misses, 0);
    }
}
