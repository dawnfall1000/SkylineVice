//! MV-13 row 212. Two 8x8 dispatches generate VS6348's third input.
//! The BE85DDC check at 036B3F12 skips only optional BF1A400 bookkeeping.
//! Both arms reach the same dispatches at 036B4234 and 036B4578.
use super::{
    services, tile_aux_program, tile_aux_views, tile_dispatch, tile_formats, tile_indirect,
    tile_mask_receipt, tile_packet,
};
use crate::{
    native_geometry::{
        depth_lists,
        title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    },
    startup_effect_readiness::EffectReadiness,
    startup_native_pass_slots as slots,
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::{self as draws, Table},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::{Arc, Weak};
use sv_frame::FrameGeneration;
use sv_shader::ResourcePath;

pub(super) fn upload(image: usize, bytes: &[u8]) -> Result<NativeBinding> {
    let b = draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
    ensure!(b.range == bytes.len() as u64, "MV-13 short upload");
    Ok(NativeBinding::Buffer {
        owner: "MV-13 auxiliary constants",
        buffer: b.buffer,
        offset: b.offset,
        range: b.range,
        shader_offset: 0,
        element_stride: None,
        format: None,
        lease: b.lease,
    })
}

// The register table order varies by program. Match each shader load to
// its exact semantic before handing a placement or constant to Vulkan.
fn check_link(
    db: &EffectReadiness,
    selector: usize,
    reduced: bool,
    mut semantic: impl FnMut(u8, u32) -> u16,
) -> Result<()> {
    let (_, id) = tile_aux_program::select(db, selector, reduced)?;
    let effect = db
        .effect("tiled_lighting")
        .context("missing auxiliary effect")?;
    let link = slots::link_compute_stage(db, effect, "tiled_lighting", id, &mut semantic)?;
    let keys = link.keys();
    let check = |u, at, table, hash| {
        let k = super::tile_inherited::select(&link, &keys, (u, at, table))?;
        let id = semantic(slots::semantic_class(table), hash);
        ensure!(
            id != 0 && id >> 2 == k.slot,
            "CS{} U{u}+{at:x} expected {hash:08x}, got {k:?}",
            link.ordinal
        );
        Ok::<_, anyhow::Error>(())
    };
    let mut check = check;
    check(0, 0x1288, Table::F, 0xbc56_297b)?;
    if reduced {
        check(2, 0, Table::B, 0x0ff6_9305)?;
        check(2, 0x20, Table::D, 0xb760_65ce)?;
    } else {
        check(2, 0, Table::A, 0x314b_8c17)?;
        check(0, 0xca0, Table::B, 0x0cde_1598)?;
        check(0, 0x900, Table::B, 0x7549_43fc)?;
        check(2, 0x10, Table::D, 0xb760_65ce)?;
    }
    Ok(())
}

struct Batch {
    full: tile_packet::Packet,
    reduce: tile_packet::Packet,
    written: Arc<NativeBinding>,
}
fn prepare(
    image: usize,
    tls: usize,
    key: FrameGeneration,
    m: &dyn TitleMemory,
    args: &tile_indirect::Arguments,
) -> Result<Batch> {
    let db = crate::startup_post_services::effect_readiness("tiled_lighting")?;
    let selector = usize::from(m.u8_at(m.global(0x0b9a_aaf2))?);
    let (_, enabled) = crate::vk_device::try_shader_device().context("missing MV-13 device")?;
    for reduced in [false, true] {
        check_link(&db, selector, reduced, |class, hash| {
            slots::engine_semantic_id(image, class, hash)
        })?;
    }
    let views = tile_aux_views::acquire(image, m);
    let samples = m.u32_at(m.global(0x0bed_0a50)).and_then(|parity| {
        crate::native_lighting::cascade_reveal_live::tile_aux_samples(image, key, parity)
    });
    let projection = depth_lists::projection_row(m, tls);
    let constants = args.constants.as_ref().as_ref();
    let (views, [scene, shadow], row, data) = match (views, samples, projection, constants) {
        (Ok(v), Ok(s), Ok(r), Ok(c)) => (v, s, r, c),
        (v, s, r, c) => bail!(
            "MV-13 inputs: views={v:?} samples={s:?} projection_error={:?} F11_error={:?}",
            r.err(),
            c.err()
        ),
    };
    // 0054 in CS2708 clamps every invocation to the stored logical size.
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    ensure!(
        views.full_groups == [word(0x18), word(0x1c), 1]
            && views.reduced_groups == [word(0x10), word(0x14), 1],
        "MV-13 shape differs from F11"
    );
    let full = tile_aux_program::program(&db, selector, false, enabled)?;
    let reduce = tile_aux_program::program(&db, selector, true, enabled)?;
    let common = ResourcePath {
        chain: vec![(0x1288, false)],
        ..ResourcePath::user(0, 0)
    };
    let constants = upload(image, &data[..0x40])?;
    let left = tile_packet::Inputs::from([
        (common.clone(), constants.clone()),
        (ResourcePath::user(2, 0), upload(image, &row)?),
        (ResourcePath::user(0, 0xca0), scene),
        (ResourcePath::user(0, 0x900), shadow),
        (ResourcePath::user(2, 0x10), views.full_write),
    ]);
    let written = Arc::new(views.reduced_write);
    let right = tile_packet::Inputs::from([
        (common, constants),
        (ResourcePath::user(2, 0), views.full_read),
        (ResourcePath::user(2, 0x20), (*written).clone()),
    ]);
    let left = tile_packet::prepare(
        image,
        &full,
        &tile_formats::pipeline(&full, enabled)?,
        left,
        views.full_groups,
        None,
    );
    let right = tile_packet::prepare(
        image,
        &reduce,
        &tile_formats::pipeline(&reduce, enabled)?,
        right,
        views.reduced_groups,
        None,
    );
    match (left, right) {
        (Ok(full), Ok(reduce)) => Ok(Batch {
            full,
            reduce,
            written,
        }),
        (a, b) => bail!("MV-13 CS2707 {:?}, CS2708 {:?}", a.err(), b.err()),
    }
}

pub(super) fn record(image: usize, tls: usize, key: FrameGeneration) -> Result<bool> {
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "MV-13 title changed");
    let batch = (|| -> Result<_> {
        let args = tile_indirect::acquire(image, key)?;
        tile_mask_receipt::auxiliary(image, key, &args.constants, Some(Weak::new()))?;
        let batch = prepare(image, tls, key, &m, &args)?;
        Ok((args, batch))
    })();
    let (args, batch) = match batch {
        Ok(pair) => pair,
        Err(e) => {
            super::job::log_once("aux-mask-inputs", || {
                format!("MV-13 row 212 omitted before dispatch {key:?}: {e:#}")
            });
            return Ok(false);
        }
    };
    services::with_job_recording(&mut |rec| {
        args.retain(rec)?;
        batch.full.validate(rec)?;
        batch.reduce.validate(rec)?;
        batch.full.ready(rec, image)?;
        (rec.retain)(batch.written.clone())?;
        tile_dispatch::dependency(rec, false);
        // SAFETY: recorded outside rendering on the validated primary. The
        // packet tracker synchronizes CS2707 storage to CS2708 sampled access.
        unsafe {
            batch.full.encode(rec, image)?;
            batch.reduce.encode(rec, image)?;
        }
        tile_dispatch::dependency(rec, true);
        tile_mask_receipt::auxiliary(
            image,
            key,
            &args.constants,
            Some(Arc::downgrade(&batch.written)),
        )?;
        Ok(())
    })?;
    super::job::log_once("aux-mask-recorded", || {
        format!("MV-13 CS2707/2708 recorded {key:?} {:?}", batch.written)
    });
    Ok(true)
}

#[test]
#[ignore = "reads mounted PS5 auxiliary table records"]
fn mounted_auxiliary_semantics() -> Result<()> {
    let db = tile_formats::retail::mounted_effect()?;
    let mut ids = std::collections::BTreeMap::new();
    for reduced in [false, true] {
        check_link(&db, 1, reduced, |class, hash| {
            let next = 4 * (ids.len() + 1) as u16;
            *ids.entry((class, hash)).or_insert(next)
        })?;
    }
    Ok(())
}
