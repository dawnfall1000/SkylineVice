use super::*;
use crate::native_geometry::world_select::{ProfileId, SelectedTechnique, TechniqueProfiles};

pub(super) struct Columns<T> {
    requested: u8,
    selected: T,
    profile: u8,
}

impl<T> Columns<T> {
    // 011EEE70 binds column nine before installing the list profile.
    fn start(profile: u8, lookup: impl FnOnce(u8, u8) -> Result<Option<T>>) -> Result<Self> {
        let selected = lookup(0, 9)?.context("missing initial carried profile=0 column=9")?;
        Ok(Self {
            requested: 9,
            selected,
            profile,
        })
    }

    // 002D7A50 changes the requested column even on FF. Only a hit rebinds.
    fn change(&mut self, next: u8, lookup: impl FnOnce(u8, u8) -> Result<Option<T>>) -> Result<()> {
        if self.requested != next {
            if let Some(selected) = lookup(self.profile, next)? {
                self.selected = selected;
            }
            self.requested = next;
        }
        Ok(())
    }
}

pub(super) fn capture_model(
    m: &dyn TitleMemory,
    image: usize,
    tls: Option<usize>,
    profile: u8,
    columns: &mut Option<Columns<SelectedTechnique>>,
    list: &mut depth_techniques::List,
    items: &[depth_item::Item],
) -> Result<()> {
    let Some(first) = items.first() else {
        return Ok(());
    };
    let effect = m.u64_at(first.material)? as usize;
    let keys = owned_world_profiles(image, effect)?;
    let lookup = |profile, column| -> Result<Option<SelectedTechnique>> {
        let selected = keys
            .select(
                keys.effect(),
                TechniqueProfiles::current_only(ProfileId(profile)),
                column,
            )
            .with_context(|| format!("carried profile={profile} column={column}"))?;
        if let Some(technique) = &selected {
            ensure!(
                technique.pass_count() == 1,
                "unsupported carried profile={profile} column={column} passes={}",
                technique.pass_count()
            );
        } else {
            // select also returns None for zero passes. Only FF retains the old binding.
            let table = keys.selector_bytes()?;
            let row = table.get(usize::from(profile)).context("carried profile")?;
            ensure!(
                row[usize::from(column)] == 0xff,
                "empty carried technique profile={profile} column={column}"
            );
        }
        Ok(selected)
    };
    let state = match columns {
        Some(state) => state,
        None => columns.insert(Columns::start(profile, lookup)?),
    };
    ensure!(
        state.selected.effect().same_publication(keys.effect()),
        "carried effect changed"
    );
    // A failed restore can leave column ten bound. Do not assume a new base.
    ensure!(
        state.selected.kind() == 9,
        "unsupported carried base column={}",
        state.selected.kind()
    );
    for &item in items {
        // 002DD29A..AF: the gated 002C7580(index) pre-call, then 002DD2B5 selects
        // `[model+8][index]` as for every other model.
        depth_mesh::model_precall(m, image, item.model, item.output_index, tls)?;
        state.change(kind(m, item.source_geometry)?, lookup)?;
        list.capture_selected(m, item, &state.selected);
    }
    // 002D7A50 restores the base through the current profile on model exit.
    state.change(9, lookup)
}

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    base.checked_add(offset)
        .filter(|address| address.checked_add(width).is_some())
        .ok_or_else(|| anyhow::anyhow!("carried pass field overflow at {base:#x}+{offset:#x}"))
}

/// 011EF8F8 selects profile zero for lists 3..5. 002D8D39..72 adds the wrapper bit.
pub(super) fn kind(m: &dyn TitleMemory, geometry: usize) -> Result<u8> {
    let wrapper = m.u64_at(field(geometry, 0x40, 8)?)? as usize;
    if wrapper == 0 {
        return Ok(9);
    }
    let flags = m.u64_at(field(wrapper, 8, 8)?)?;
    Ok(9 + ((flags >> 39) & 1) as u8)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn carried_switch_and_restore_use_current_profile() -> Result<()> {
        let lookup = |profile, column| Ok(Some((profile, column)));
        let mut state = Columns::start(4, lookup)?;
        state.change(9, |_, _| unreachable!())?;
        assert_eq!(state.selected, (0, 9));
        state.change(10, lookup)?;
        assert_eq!(state.selected, (4, 10));
        state.change(9, lookup)?;
        assert_eq!(state.selected, (4, 9));
        Ok(())
    }

    #[test]
    fn carried_ff_keeps_binding_until_next_request() -> Result<()> {
        let mut state = Columns::start(7, |_, _| Ok(Some(12)))?;
        state.change(10, |_, _| Ok(None))?;
        state.change(10, |_, _| unreachable!())?;
        assert_eq!(state.selected, 12);
        state.change(9, |_, _| Ok(Some(13)))?;
        assert_eq!(state.selected, 13);
        assert!(
            state
                .change(10, |_, _| anyhow::bail!("unavailable"))
                .is_err()
        );
        assert!(Columns::<u8>::start(7, |_, _| Ok(None)).is_err());
        Ok(())
    }

    #[test]
    fn carried_kind_uses_only_wrapper_bit_39() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(8, 1 << 39)?;
        assert_eq!(kind(&m, 0x10000)?, 9);
        m.put_u64(0x10040, 0x20000)?;
        m.put_u64(0x20008, !(1 << 39))?;
        assert_eq!(kind(&m, 0x10000)?, 9);
        m.put_u64(0x20008, 1 << 39)?;
        assert_eq!(kind(&m, 0x10000)?, 10);
        m.put_u64(0x10040, u64::MAX - 9)?;
        assert!(kind(&m, 0x10000).is_err());
        assert!(kind(&m, usize::MAX).is_err());
        Ok(())
    }

    #[test]
    fn carried_precall_gate_requires_both_model_flag_and_global() -> Result<()> {
        use depth_mesh::{ALTERNATE_DRAW, model_precall, needs_model_precall};
        let mut m = FakeMemory::default();
        m.put_u8(0x10031, 0x80)?;
        assert!(!needs_model_precall(&m, 0x10000)?);
        m.put_u64(m.g(ALTERNATE_DRAW), 1 << 40)?;
        assert!(needs_model_precall(&m, 0x10000)?);
        // The gated carried draw is not refused for the gate; only missing TLS refuses it.
        assert!(model_precall(&m, 0, 0x10000, 3, None).unwrap_err().to_string().contains("002C7580"));
        m.put_u8(0x10031, 0x7F)?;
        assert!(!needs_model_precall(&m, 0x10000)?);
        assert!(!model_precall(&m, 0, 0x10000, 3, None)?);
        assert!(needs_model_precall(&m, usize::MAX).is_err());
        Ok(())
    }
}
