//! MV-06 weathering inputs at 0633AA60 and 0633B210. This snapshot makes
//! no publication and cannot establish classifier selection or execution.
use super::title::{Addr, TitleRead};
use crate::startup_output::startup_row180_weathering3::weathering_compute::{
    accumulate_groups, classifier_groups,
};
use anyhow::{Context, Result, ensure};

const ENABLE: Addr = Addr::Global(0x0B3F_5548);
const SOURCE: Addr = Addr::Global(0x0B3F_4ED0);
const INHIBIT: Addr = Addr::Global(0x0B3F_55CC);
const TILES_X: Addr = Addr::Global(0x0B3F_53E4);
const TILES_Y: Addr = Addr::Global(0x0B3F_53E8);

fn field<const N: usize>(title: &dyn TitleRead, base: u64, offset: u64) -> Result<[u8; N]> {
    ensure!(base != 0, "null base");
    let start = base.checked_add(offset).context("field address overflow")?;
    start
        .checked_add(N as u64 - 1)
        .context("field end overflow")?;
    let mut bytes = [0; N];
    title.bytes(Addr::Ptr(start), &mut bytes)?;
    Ok(bytes)
}

fn observe<T>(values: &mut Vec<String>, name: &str, result: Result<T>) -> Option<T>
where
    T: std::fmt::Display,
{
    match result {
        Ok(v) => {
            values.push(format!("{name}={v}"));
            Some(v)
        }
        Err(e) => {
            values.push(format!("{name}=missing({e:#})"));
            None
        }
    }
}

pub(super) fn inspect(title: &dyn TitleRead) -> String {
    let mut values = Vec::new();
    let enabled = observe(&mut values, "enable", title.u8(ENABLE));
    let source = observe(&mut values, "source", title.u64(SOURCE));
    let inhibit = observe(&mut values, "inhibit", title.u8(INHIBIT));
    match (enabled, source, inhibit) {
        (Some(1), Some(obj), Some(stop)) if obj != 0 && stop != 1 => {
            values.push("CS3145=selected".into());
            let texture = observe(
                &mut values,
                "texture",
                field(title, obj, 8).map(u64::from_le_bytes),
            );
            let mip = observe(
                &mut values,
                "mip",
                field::<1>(title, obj, 0x12).map(|[v]| (v >> 1) & 15),
            );
            if let Some(tex) = texture {
                let width = observe(
                    &mut values,
                    "width",
                    field(title, tex, 0x38).map(u16::from_le_bytes),
                );
                let height = observe(
                    &mut values,
                    "height",
                    field(title, tex, 0x3A).map(u16::from_le_bytes),
                );
                if let (Some(w), Some(h), Some(m)) = (width, height, mip) {
                    let extent = [u32::from(w) >> m, u32::from(h) >> m];
                    let groups = accumulate_groups(w, h, m);
                    values.push(format!("mip_extent={extent:?} CS3145_groups={groups:?}"));
                }
            }
        }
        _ if enabled.is_some_and(|v| v != 1) || source == Some(0) || inhibit == Some(1) => {
            values.push("CS3145=off".into());
        }
        _ => values.push("CS3145=unknown".into()),
    }
    let x = observe(&mut values, "tiles_x", title.u32(TILES_X));
    let y = observe(&mut values, "tiles_y", title.u32(TILES_Y));
    if let (Some(x), Some(y)) = (x, y) {
        let groups = classifier_groups([x, y]);
        values.push(format!("CS3146_candidate_groups={groups:?}"));
    }
    values.join(" ")
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    fn active() -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u8(ENABLE, 1);
        t.put_u64(SOURCE, 0x1000);
        t.put_u8(INHIBIT, 2);
        t.put_u32(TILES_X, 60);
        t.put_u32(TILES_Y, 34);
        t
    }

    #[test]
    fn selected_mip_and_independent_candidate() {
        let mut t = active();
        t.put_u64(Addr::Ptr(0x1008), 0x2000);
        t.put_u8(Addr::Ptr(0x1012), 0xe3);
        t.put(Addr::Ptr(0x2038), &1920u16.to_le_bytes());
        t.put(Addr::Ptr(0x203a), &1080u16.to_le_bytes());
        let line = inspect(&t);
        assert!(line.contains("mip_extent=[960, 540] CS3145_groups=[120, 68, 1]"));
        assert!(line.contains("CS3146_candidate_groups=[60, 34, 1]"));
    }

    #[test]
    fn off_arms_do_not_dereference_source() {
        for gate in [ENABLE, SOURCE, INHIBIT] {
            let mut t = active();
            match gate {
                ENABLE => t.put_u8(ENABLE, 2),
                SOURCE => t.put_u64(SOURCE, 0),
                _ => t.put_u8(INHIBIT, 1),
            }
            let line = inspect(&t);
            assert!(line.contains("CS3145=off"));
            assert!(!line.contains("texture="));
            assert!(line.contains("tiles_y=34"));
        }
    }

    #[test]
    fn unreadable_fields_preserve_siblings() {
        let mut t = active();
        t.put_u64(Addr::Ptr(0x1008), 0x2000);
        t.put(Addr::Ptr(0x203a), &54u16.to_le_bytes());
        let line = inspect(&t);
        assert!(line.contains("mip=missing"));
        assert!(line.contains("width=missing"));
        assert!(line.contains("height=54"));
        assert!(!line.contains("CS3145_groups="));
        assert!(line.contains("CS3146_candidate_groups="));
    }

    #[test]
    fn invalid_pointer_span_is_reported_without_reading_it() {
        let mut t = active();
        t.put_u64(SOURCE, u64::MAX - 8);
        let line = inspect(&t);
        assert!(line.contains("texture=missing(field end overflow)"));
        assert!(line.contains("mip=missing(field address overflow)"));
    }
}
