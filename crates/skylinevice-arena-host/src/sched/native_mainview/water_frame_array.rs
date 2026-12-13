//! 02349DB4 calls 00929050, then 0092A310 for the companion texture.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};
use sv_frame::frame_graph::ResourceDeclare;
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const ARRAY: u32 = 0x0C03_6BD0;
const ARRAY_ID: u32 = 0x0C03_6ACC;
const SECOND: u32 = 0x0C03_6B30;
const SECOND_ID: u32 = 0x0C03_6AD0;
const CAPACITY: u32 = 0x0E7B_BC50;
const WHOLE: u64 = 0xFFFF_FFFF_FFFF;

fn record(mem: &dyn TitleMemory, source: u32) -> Result<usize> {
    let texture = mem.global_ptr(source)?;
    if texture == 0 {
        return Ok(0);
    }
    ensure!(texture.checked_add(0x30).is_some(), "water frame texture overflow");
    Ok(mem.u64_at(texture + 0x28)? as usize)
}

pub(super) fn publish(
    mem: &dyn TitleMemory,
    tables: &mut BindTables,
    declare: &mut dyn ResourceDeclare,
) -> Result<()> {
    let mut view = record(mem, ARRAY)?;
    if view != 0 {
        ensure!(view.checked_add(0x18).is_some(), "water frame array view overflow");
        let resource = mem.u64_at(view + 8)? as usize;
        ensure!(resource.checked_add(0x14).is_some(), "water frame resource overflow");
        if resource != 0
            && mem.u16_at(resource + 0x12)?.wrapping_sub(1) < mem.u16_at(mem.global(CAPACITY))?
        {
            let range = if mem.u16_at(resource + 0x10)? & 0x1F80 == 0x980 {
                u64::from(mem.u32_at(view + 0x12)?) | (u64::from(mem.u16_at(view + 0x16)?) << 32)
            } else {
                WHOLE
            };
            declare.declare_title(0, resource as u64, range, 0x83)?;
            // The declaration may replace the array texture or its sampled view.
            view = record(mem, ARRAY)?;
        }
    }
    let id = mem.u16_at(mem.global(ARRAY_ID))?;
    tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(view))?;
    let second = mem.u16_at(mem.global(SECOND_ID))?;
    tables.bind(Route::Graphics, SlotClass::C0, second, Bound::record(record(mem, SECOND)?))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default, Clone)]
    struct Memory(Rc<RefCell<FakeMemory>>);

    impl TitleMemory for Memory {
        fn global(&self, va: u32) -> usize {
            self.0.borrow().g(va)
        }
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            self.0.borrow().read(address, out)
        }
        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            self.0.borrow_mut().write(address, bytes)
        }
    }

    #[derive(Default)]
    struct Declare {
        calls: Vec<(u32, u64, u64, u32)>,
        replace: Option<Memory>,
        fail: bool,
    }

    impl ResourceDeclare for Declare {
        fn declare_title(&mut self, lane: u32, key: u64, range: u64, access: u32) -> Result<()> {
            self.calls.push((lane, key, range, access));
            ensure!(!self.fail, "declaration failed");
            if let Some(mem) = &mut self.replace {
                mem.put_u64(mem.global(ARRAY), 0x60000)?;
                mem.put_u64(0x60028, 0x70000)?;
            }
            Ok(())
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    fn fixture() -> Result<Memory> {
        let mut mem = Memory::default();
        mem.put_u32(mem.global(ARRAY_ID), 4)?;
        mem.put_u32(mem.global(SECOND_ID), 8)?;
        mem.put_u64(mem.global(ARRAY), 0x10000)?;
        mem.put_u64(0x10028, 0x20000)?;
        mem.put_u64(0x20008, 0x30000)?;
        mem.put_u64(0x20012, 0xFFFF_BA98_7654_3210)?;
        mem.put_u32(0x30010, 0x0002_A987)?;
        mem.put_u32(mem.global(CAPACITY), 2)?;
        mem.put_u64(mem.global(SECOND), 0x40000)?;
        mem.put_u64(0x40028, 0x50000)?;
        Ok(mem)
    }

    fn check(tables: &BindTables, first: usize, second: usize) {
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            for (slot, expected) in [(1, first), (2, second)] {
                let actual = match domain.get(SlotClass::C0, slot) {
                    Some(Bound::Record(p)) => p.get(),
                    Some(Bound::Null) => 0,
                    other => panic!("unexpected frame array binding {other:?}"),
                };
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn declares_selected_range_and_reloads_both_links_before_binding() -> Result<()> {
        let mem = fixture()?;
        let mut tables = BindTables::new(true);
        let mut declare = Declare { replace: Some(mem.clone()), ..Default::default() };
        publish(&mem, &mut tables, &mut declare)?;
        assert_eq!(declare.calls, [(0, 0x30000, 0xBA98_7654_3210, 0x83)]);
        check(&tables, 0x70000, 0x50000);
        Ok(())
    }

    #[test]
    fn whole_range_and_registration_bounds_do_not_change_binding_order() -> Result<()> {
        let mut mem = fixture()?;
        let mut tables = BindTables::new(true);
        let mut declare = Declare::default();
        mem.put_u32(0x30010, 1 << 16)?;
        publish(&mem, &mut tables, &mut declare)?;
        check(&tables, 0x20000, 0x50000);
        mem.put_u64(mem.global(SECOND), 0)?;
        for index in [0, 3] {
            mem.put_u32(0x30010, index << 16)?;
            publish(&mem, &mut tables, &mut declare)?;
            check(&tables, 0x20000, 0);
        }
        assert_eq!(declare.calls, [(0, 0x30000, WHOLE, 0x83)]);
        Ok(())
    }

    #[test]
    fn declaration_failure_precedes_both_binds() -> Result<()> {
        let mem = fixture()?;
        let mut tables = BindTables::new(true);
        let mut declare = Declare { fail: true, ..Default::default() };
        assert!(publish(&mem, &mut tables, &mut declare).is_err());
        check(&tables, 0, 0);
        Ok(())
    }
}
