//! Range 70, after tiled lighting. Keep processing and async ownership independent.
use super::cascade_record::ImageInput;
use super::title::{Addr, TitleRead, scene_flags_va};
use crate::{
    startup_prim_keyedtarget as keyed,
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};

fn groups(width: u32, mode: u32) -> [u32; 3] {
    [
        width >> 5,
        ((4 - u32::from(mode == 3)) * ((width >> 2) & !1)) >> 3,
        1,
    ]
}

fn child(t: &dyn TitleRead, wrapper: u64) -> Result<u64> {
    ensure!(wrapper != 0, "missing cascade wrapper");
    let backing = t.u64(Addr::Ptr(
        wrapper.checked_add(8).context("cascade wrapper")?,
    ))?;
    ensure!(backing != 0, "cascade wrapper {wrapper:#x} has no backing");
    Ok(backing)
}

fn depth(t: &dyn TitleRead, image: usize, base: u32) -> Result<(NativeBinding, [u32; 3])> {
    let wrapper = t.u64(Addr::Global(base + 0x61b8))?;
    let backing = child(t, wrapper)?;
    let record = t.u64(Addr::Ptr(
        backing.checked_add(0x28).context("depth record")?,
    ))?;
    let (binding, info) =
        keyed::sampled_depth_root(image, backing as usize, wrapper as usize, record as usize)?
            .with_context(|| {
                format!(
                    "cascade sampled wrapper={wrapper:#x} backing={backing:#x} record={record:#x}"
                )
            })?;
    let mip = (t.u8(Addr::Ptr(wrapper + 0x12))? >> 1) & 15;
    let width = t.u32(Addr::Ptr(backing + 0x38))? & 0xffff;
    ensure!(
        info.key == 0x0082_0036 && mip == 0 && info.extent.width == width,
        "cascade depth key={:#x} width={width} mip={mip} extent={:?}",
        info.key,
        info.extent
    );
    Ok((binding, groups(width, t.u32(Addr::Global(base + 0x6140))?)))
}

fn minmax(t: &dyn TitleRead, image: usize, base: u32) -> Result<()> {
    let source = depth(t, image, base);
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("cascade renderer")?
        .device
        .clone();
    let last = t
        .u8(Addr::Global(0x0be8777c))
        .map(|alt| if alt != 0 { 0x61d0 } else { 0x6220 });
    let mut resolved = Vec::new();
    let mut missing = Vec::new();
    let mut outputs = Vec::new();
    for (semantic, offset) in [0x0be85b8a, 0x0be85b8c, 0x0be85b8e, 0x0be85b86]
        .into_iter()
        .zip([Ok(0x6278), Ok(0x6280), Ok(0x6288), last])
    {
        let acquire = || -> Result<(u16, ImageInput)> {
            let offset = offset?;
            let wrapper = t.u64(Addr::Global(base + offset))?;
            let backing = child(t, wrapper)?;
            let mut slot = [0; 2];
            t.bytes(Addr::Global(semantic), &mut slot)?;
            let id = u16::from_le_bytes(slot);
            let output =
                super::cascade_storage::acquire(image, wrapper as usize, backing as usize, &device)
                    .with_context(|| format!("row+{offset:x} id={id:#x}"))?;
            ensure!(id != 0, "inactive storage semantic");
            Ok((id, output))
        };
        match acquire() {
            Ok((id, o)) => {
                resolved.push(format!(
                    "{semantic:x} id={id:x} backing={:x} {:?} {:?} mip={}",
                    o.engine_backing, o.format, o.backing_extent, o.range.base_mip_level
                ));
                outputs.push(o);
            }
            Err(e) => missing.push(format!("{semantic:x} {e:#}")),
        }
    }
    let selector = t.u8(Addr::Global(0x0be85b80))?;
    if let Ok((
        NativeBinding::Image {
            image: handle,
            extent,
            ..
        },
        dispatch,
    )) = &source
    {
        let state = chokes::tracked_whole_access(image, *handle)?;
        resolved.push(format!(
            "depth {extent:?} groups={dispatch:?} previous={state:?}"
        ));
    } else {
        missing.push(format!("depth {source:?}"));
    }
    super::log_once("cascade-minmax-inputs", || {
        format!("MV-08 minmax selector={selector} resolved={resolved:?} missing={missing:?}")
    });
    ensure!(missing.is_empty(), "cascade minmax inputs {missing:?}");
    bail!(
        "CS131 needs cascade depth writer receipt before {} storage writes",
        outputs.len()
    )
}

use sv_frame::frame_graph::JobCtx;

pub(super) fn record(
    _ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    parity: u32,
    flags: u32,
    owner: u64,
    asynchronous: u8,
) -> Result<u32> {
    let selection = super::cascade_processing::select(t, parity, flags, owner, asynchronous)?;
    let base = scene_flags_va(parity) - 0x61b0;
    super::log_once("cascade-tiles", || {
        format!(
            "MV-08 cascade tiles {selection:?} owner={owner:#x} async={asynchronous} flags={flags:#x}"
        )
    });
    if selection.processing {
        minmax(t, image, base)?;
    }
    if selection.early || selection.late {
        let inputs =
            [0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40].map(|off| t.u64(Addr::Ptr(owner + off)));
        bail!("0643AC90 requires classifier arguments and quad outputs {inputs:x?}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_three_uses_three_vertical_bands() {
        assert_eq!(groups(2048, 4), [64, 256, 1]);
        assert_eq!(groups(2048, 3), [64, 192, 1]);
        assert_eq!(groups(1031, 3), [32, 96, 1]);
    }
}
