//! CS624 alias capture. The mounted semantics identify these inputs even
//! when the legacy context IDs are zero. No rotation or GPU work is issued.
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use sv_prim::{startup_prim_misc as misc, startup_prim_rawview as raw};

const OUTPUT: u32 = 0x0BF2_AF40;
const COUNT: u32 = 0x0BF2_AF84;
const RING: u32 = 0x0C02_F0F8;

fn output_lane(mem: &dyn TitleMemory, shell: usize) -> Result<usize> {
    ensure!(shell != 0, "missing write shell");
    shell.checked_add(0x70).context("write shell overflow")?;
    let state = mem.u32_at(shell + 0x50)?;
    let flags = mem.u8_at(shell + 0x54)?;
    // 024A26F1..024A2723 updates a stale negative stamp by CAS. Observing
    // the old low nibble would select a lane the stock writer can replace.
    if (state as i32) < 0 {
        let stamp = mem.u32_at(mem.global(0x0E7B_B964))?.wrapping_shl(4);
        ensure!(
            (state ^ stamp) & 0x7fff_fff0 == 0,
            "shell={shell:#x} state={state:#x} stamp={stamp:#x} requires stock CAS"
        );
    }
    Ok((state as usize & 15) % if flags & 8 != 0 { 1 } else { 3 })
}

fn capacity(count: u32) -> Result<u32> {
    Ok(count
        .checked_add(1)
        .context("billboard capacity overflow")?
        & !1)
}

fn validate(shape: raw::ViewShape, stride: u32, records: u32) -> Result<()> {
    ensure!(
        shape.class.element_stride() == stride
            && shape.records == records
            && shape.range == u64::from(records) * u64::from(stride),
        "expected {records} x {stride} bytes, got {shape:?}"
    );
    Ok(())
}

fn retain_raw(
    rec: &mut Recording<'_>,
    view: std::sync::Arc<raw::NativeRawView>,
    stride: u32,
    records: u32,
) -> Result<String> {
    validate(view.shape, stride, records)?;
    let info = view.descriptor();
    ensure!(
        info.range == view.shape.range + u64::from(view.shader_offset)
            && info.offset.checked_add(info.range).is_some(),
        "invalid raw descriptor {info:?} for {:?}",
        view.shape
    );
    let summary = format!(
        "root={:#x} alias={:#x} generation={} backing_generation={} buffer={:?} offset={} shader_offset={} range={} stride={stride} records={records}",
        view.root,
        view.view_record,
        view.generation,
        view.backing_generation,
        info.buffer,
        info.offset,
        view.shader_offset,
        info.range
    );
    (rec.retain)(view)?;
    Ok(summary)
}

fn output(mem: &dyn TitleMemory, image: usize, rec: &mut Recording<'_>) -> Result<String> {
    let shell = mem.global_ptr(OUTPUT)?;
    let lane = output_lane(mem, shell)?;
    let alias = mem.u64_at(shell + 0x58 + 8 * lane)? as usize;
    let count = mem.u32_at(mem.global(COUNT))?;
    let records = capacity(count)?;
    let context = || {
        format!("shell={shell:#x} lane={lane} alias={alias:#x} count={count} capacity={records}")
    };
    ensure!(alias != 0, "missing write view {}", context());
    let view = raw::acquire(image, alias)
        .with_context(context)?
        .with_context(context)?;
    let details = retain_raw(rec, view, 8, records).with_context(context)?;
    Ok(format!(
        "shell={shell:#x} lane={lane} count={count} {details}"
    ))
}

// 0092C890 uses the same unsigned rotation as the depth parameter shell,
// but 038E7200 embeds the wrapper itself at C02F0F8.
fn read_lane(mem: &dyn TitleMemory, tls_base: usize) -> Result<(usize, usize, usize)> {
    let thread = mem.u8_at(
        tls_base
            .checked_sub(tls::THREAD_FLAGS)
            .context("missing thread flags")?,
    )?;
    let cell = if thread & 6 != 0 {
        mem.global_ptr(0x0E7C_53C8)?
    } else {
        mem.global(0x0E7C_53BC)
    };
    ensure!(cell != 0, "missing billboard serial cell");
    let serial = mem.u32_at(cell)?;
    let base = mem.global(RING);
    let flags = mem.u8_at(base + 0x18)?;
    let lanes = if flags & 2 != 0 { 3 } else { 2 };
    let selected = if flags & 1 != 0 {
        let stamp = mem.u64_at(base + 0x20)?;
        (stamp as u32).wrapping_add(if (stamp >> 32) as u32 > serial {
            lanes - 1
        } else {
            0
        })
    } else {
        serial
    };
    let lane = (selected % lanes) as usize;
    let root = mem.u64_at(base + 8 * lane)? as usize;
    ensure!(
        root != 0,
        "missing read lane {lane} serial={serial} flags={flags:#x}"
    );
    let alias = mem.u64_at(root.checked_add(0x28).context("billboard root overflow")?)? as usize;
    ensure!(
        alias != 0,
        "missing read alias for lane {lane} root={root:#x}"
    );
    Ok((lane, root, alias))
}

fn read(mem: &dyn TitleMemory, image: usize, rec: &mut Recording<'_>) -> Result<String> {
    let (lane, root, alias) = read_lane(mem, guest_tls().context("missing billboard worker TLS")?)?;
    let context = || format!("lane={lane} root={root:#x} alias={alias:#x}");
    if let Some(view) = raw::acquire(image, alias).with_context(context)? {
        ensure!(
            view.root == root,
            "{} resolved different raw root {:#x}",
            context(),
            view.root
        );
        return Ok(format!(
            "lane={lane} {}",
            retain_raw(rec, view, 44, 1).with_context(context)?
        ));
    }
    let (buffer, generation) = misc::with_owner(image, |owner| {
        let desc = owner.descriptor(alias)?;
        let lease = owner
            .structured_lane(root, alias, desc.generation, 44, 44)
            .with_context(|| {
                format!(
                    "expected 1 x 44 bytes, offset={} range={} generation={}",
                    desc.offset, desc.range, desc.generation
                )
            })?;
        Ok((lease, desc.generation))
    })
    .with_context(context)?
    .with_context(context)?;
    let handle = buffer.handle();
    (rec.retain)(buffer)?;
    Ok(format!(
        "{} generation={generation} buffer={handle:?} offset=0 shader_offset=0 range=44 stride=44 records=1",
        context()
    ))
}

pub(super) fn capture(image: usize, rec: &mut Recording<'_>) -> String {
    let describe =
        |result: Result<String>| result.unwrap_or_else(|error| format!("unavailable {error:#}"));
    let b13 = describe(ImageMemory::live().and_then(|mem| output(&mem, image, rec)));
    let b8 = describe(ImageMemory::live().and_then(|mem| read(&mem, image, rec)));
    format!("CS624 b13 72BE9840 [{b13}] b8 9FC191E6 [{b8}]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn billboard_stale_state_needs_stock_update() -> Result<()> {
        let mut mem = FakeMemory::default();
        let shell = 0x10000;
        mem.put_u32(shell + 0x50, 0x8000_005e)?;
        assert!(output_lane(&mem, shell).is_err());
        mem.put_u32(mem.g(0x0E7B_B964), 5)?;
        assert_eq!(output_lane(&mem, shell)?, 2);
        mem.put_u8(shell + 0x54, 8)?;
        assert_eq!(output_lane(&mem, shell)?, 0);
        mem.put_u32(shell + 0x50, 0x10)?;
        mem.put_u8(shell + 0x54, 0)?;
        assert_eq!(output_lane(&mem, shell)?, 0);
        Ok(())
    }

    #[test]
    fn billboard_ring_is_embedded_and_selects_stamped_alias() -> Result<()> {
        let mut m = FakeMemory::default();
        let base = m.g(RING);
        let thread = 0x30000;
        m.put_u32(m.g(0x0E7C_53BC), 3)?;
        m.put_u64(base + 8, 0x50000)?;
        m.put_u64(0x50028, 0x52000)?;
        assert_eq!(read_lane(&m, thread)?, (1, 0x50000, 0x52000));
        m.put_u8(thread - tls::THREAD_FLAGS, 4)?;
        assert!(read_lane(&m, thread).is_err());
        m.put_u64(m.g(0x0E7C_53C8), 0x31000)?;
        m.put_u32(0x31000, 5)?;
        m.put_u8(base + 0x18, 3)?;
        m.put_u64(base + 0x20, 6 << 32)?;
        m.put_u64(base + 16, 0x60000)?;
        m.put_u64(0x60028, 0x62000)?;
        assert_eq!(read_lane(&m, thread)?, (2, 0x60000, 0x62000));
        Ok(())
    }

    #[test]
    fn billboard_view_checks_stride_and_even_capacity() -> Result<()> {
        assert_eq!(capacity(801)?, 802);
        assert_eq!(capacity(802)?, 802);
        assert!(capacity(u32::MAX).is_err());
        let shape = raw::ViewShape {
            offset: 0,
            range: 802 * 8,
            records: 802,
            class: raw::ViewClass::Structured { stride: 8 },
        };
        validate(shape, 8, 802)?;
        assert!(validate(shape, 8, 801).is_err());
        assert!(validate(shape, 44, 1).is_err());
        Ok(())
    }
}
