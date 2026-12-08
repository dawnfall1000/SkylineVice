//! Scaleform CPU ImageData fallback, before the stock update builds a console copy.
use std::{ptr, sync::Arc};

use anyhow::{ensure, Context, Result};
use ash::vk;

use super::{
    g, guarded, rd, reserve, resolve_backing, sf_descriptor, submit_items, target, with_uploads,
    NativeBacking, Pending, PlaneLayout, OK, STOCK, VT_TEXTURE,
};
use crate::vk_formats::{engine_bgra_attachment_to_vk, engine_format_to_vk};

const UPDATE: usize = 0x08CF9840;
const CALL: usize = 0x01A1BE06;

#[derive(Clone, Copy)]
pub(super) struct Plane {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pitch: usize,
    pub(super) size: usize,
    pub(super) data: usize,
}

impl Plane {
    pub(super) unsafe fn read(at: usize) -> Self {
        unsafe {
            Self {
                width: rd(at),
                height: rd(at + 4),
                pitch: rd(at + 8),
                size: rd(at + 0x10),
                data: rd(at + 0x18),
            }
        }
    }

    fn checked_rows(self, row: usize, rows: usize) -> Result<()> {
        let span = self
            .pitch
            .checked_mul(rows.saturating_sub(1))
            .and_then(|last| last.checked_add(row))
            .context("source row span overflow")?;
        ensure!(
            row != 0
                && rows != 0
                && self.data != 0
                && self.pitch >= row
                && span <= self.size
                && self.data.checked_add(span).is_some(),
            "invalid source pitch or byte span"
        );
        Ok(())
    }
}

/// The producer supplies the actual pitch. Copy the used bytes of each row
/// (each *block* row for BC), including no end-of-row padding in Vulkan staging.
pub(super) unsafe fn copy_rows(plane: Plane, layout: PlaneLayout, dst: *mut u8) -> Result<()> {
    plane.checked_rows(layout.row, layout.rows)?;
    for y in 0..layout.rows {
        unsafe {
            ptr::copy_nonoverlapping(
                (plane.data + y * plane.pitch) as *const u8,
                dst.add(y * layout.row),
                layout.row,
            )
        };
    }
    Ok(())
}

/// 08EDB5A0: explicit mip-major/plane-minor records, or one packed chain per plane.
/// 08EDB5F0: packed offsets come from software layout, not console pitch.
fn packed_plane(
    base: Plane,
    offset: usize,
    layout: PlaneLayout,
    width: u32,
    height: u32,
) -> Result<Plane> {
    ensure!(
        offset != 0 || base.pitch == layout.row,
        "packed base pitch disagrees with derived mip offsets"
    );
    ensure!(base.data != 0, "null packed plane");
    Ok(Plane {
        width,
        height,
        pitch: layout.row,
        size: base
            .size
            .checked_sub(offset)
            .context("packed source offset exceeds plane")?,
        data: base
            .data
            .checked_add(offset)
            .context("packed source address overflow")?,
    })
}

unsafe fn stage(
    image: usize,
    backing: usize,
    native: &Arc<NativeBacking>,
    format: u32,
    levels: u32,
    records: usize,
    count: u32,
    planes: u32,
    plane_index: u32,
) -> Result<Vec<Pending>> {
    let arena = with_uploads(|q| Ok(q.arena()))?;
    let packed = count == planes && levels > 1;
    let base = unsafe { Plane::read(records + 32 * plane_index as usize) };
    let mut offset = 0usize;
    let mut items = Vec::with_capacity(levels as usize);
    for mip in 0..levels {
        let width = (native.image.extent.width >> mip).max(1);
        let height = (native.image.extent.height >> mip).max(1);
        let code = native.desc.fmt;
        // A separate stock plane already carries bytes in this backing's
        // order. The CPU conversion callback is not run twice here.
        let layout = PlaneLayout::new(code, width, height)?;
        let (bytes, align) = target(native, mip, 0, false).staging_layout()?;
        let plane = if packed {
            // Stock packed mip expansion uses 08EDB780 for pitch. Format 10
            // is supplied by the mapped decoder, not a packed RawImage.
            ensure!((format & 0xfff) != 10, "no stock packed FP32 mip pitch");
            ensure!(
                (base.width, base.height)
                    == (native.image.extent.width, native.image.extent.height),
                "packed base extent differs from image"
            );
            packed_plane(base, offset, layout, width, height)?
        } else {
            unsafe { Plane::read(records + 32 * (mip * planes + plane_index) as usize) }
        };
        let transfer = (|| -> Result<WriteLease> {
            ensure!(
                (plane.width, plane.height) == (width, height)
                    && layout.bytes()? == bytes
                    && layout.align == align,
                "source extent or native block layout mismatch"
            );
            let mut lease = reserve(&arena, bytes, align)?;
            unsafe { copy_rows(plane, layout, lease.as_mut_ptr())? };
            Ok(lease)
        })();
        let lease = transfer.with_context(|| format!("ELF {CALL:08X} sf_fmt={format:#x} engine_fmt={code:#x} extent={width}x{height} pitch={} plane={plane_index} mip={mip}", plane.pitch))?;
        items.push(Pending {
            image,
            backing,
            native: native.clone(),
            mip,
            layer: 0,
            lease,
            site: CALL,
            format,
            source_pitch: plane.pitch,
            mapped_ptr: 0,
            rect: None,
            glyph_updates: Vec::new(),
            glyph_only: false,
        });
        offset = offset
            .checked_add(bytes)
            .context("packed mip offset overflow")?;
    }
    Ok(items)
}

use super::WriteLease;

unsafe fn update(image: usize, shell: usize, data: usize, vtable: usize) -> Result<u32> {
    if shell == 0 || vtable != g(image, VT_TEXTURE) {
        return Ok(STOCK);
    }
    let planes = unsafe { rd::<u8>(shell + 0x45) } as u32;
    let roots = unsafe { rd::<usize>(shell + 0x60) };
    if !(1..=4).contains(&planes) || roots == 0 {
        return Ok(STOCK);
    }
    let owned: Vec<_> = (0..planes)
        .filter_map(|i| {
            let backing = unsafe { rd::<usize>(roots + 0x30 * i as usize) };
            resolve_backing(image, backing).map(|native| (i, backing, native))
        })
        .collect();
    let Some((_, _, first)) = owned.first() else {
        return Ok(STOCK);
    };
    let (source, count, records) = if data != 0 {
        unsafe {
            (
                rd::<u32>(data),
                u32::from(rd::<u16>(data + 0xa)),
                rd::<usize>(data + 0x10),
            )
        }
    } else {
        (0, 0, 0)
    };
    let pitch = (count != 0 && records != 0).then(|| unsafe { rd::<usize>(records + 8) });
    let base = first.image.extent;
    let code = first.desc.fmt;
    let update = (|| -> Result<()> {
        ensure!(
            owned.len() == planes as usize
                && data != 0
                && unsafe {
                    rd::<usize>(shell) == vtable
                        && rd::<usize>(vtable + 0xb8) == g(image, UPDATE)
                        && rd::<u8>(shell + 0x48) & 4 == 0
                },
            "unverified or mixed native and stock plane owners"
        );
        let levels = unsafe { rd::<u8>(shell + 0x44) } as u32;
        let desc = unsafe { rd::<usize>(shell + 0x58) };
        ensure!(desc != 0, "missing HAL format descriptor");
        let format = unsafe { rd::<u32>(desc + 8) };
        let selector = unsafe { rd::<u8>(desc + 0xc) };
        let convert = unsafe { rd::<usize>(desc + 0x10) }.checked_sub(g(image, 0));
        let linear = source & !0x0010_0fff == 0;
        let actual = source & 0xfff;
        let shape = match format {
            200 => 3,
            201 => 4,
            _ => 1,
        };
        ensure!(
            linear
                && shape == planes
                && convert.is_some_and(|c| sf_descriptor(format, selector, c)),
            "unverified HAL descriptor or non-linear data"
        );
        // 01A1BB24/01A1BF07 allocate the fallback in the normalized
        // format selected by 08CF9790 (1 for 28/87). The stock
        // conversion/resize callback runs before reaching this cut.
        let preconverted = matches!(format, 3 | 4 | 21 | 101);
        ensure!(
            (preconverted && actual == 1)
                || (!preconverted && actual == format)
                || (format == 2 && actual == 1),
            "source plane is not in the stock backing byte layout"
        );
        ensure!(
            (1..=32).contains(&levels)
                && (count >= levels * planes
                    || (count == planes && unsafe { u32::from(rd::<u8>(data + 9)) } >= levels))
                && records != 0
                && records.checked_add(32 * count as usize).is_some(),
            "unverified source mip/plane table"
        );
        let mapped = engine_format_to_vk(selector, 0).context("unsupported backing format")?;
        let bgra = engine_bgra_attachment_to_vk(selector);
        let mut items = Vec::new();
        for (i, backing, nb) in owned {
            ensure!(
                nb.image.mips == levels
                    && nb.desc.fmt == selector
                    && (nb.image.format == mapped.format
                        || bgra.is_some_and(|f| f.format == nb.image.format))
                    && nb.desc.samples == 0
                    && !nb.image.depth
                    && nb.image.extent.depth == 1
                    && nb.image.layers == 1
                    && nb
                        .image
                        .usage
                        .contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED),
                "destination does not match the sampled 2D plane"
            );
            items.extend(unsafe {
                stage(
                    image, backing, &nb, source, levels, records, count, planes, i,
                )?
            });
        }
        submit_items(items, true)?;
        Ok(())
    })();
    update.with_context(|| {
        format!(
            "sf_fmt={source:#x} engine_fmt={code:#x} extent={}x{} pitch={pitch:?}",
            base.width, base.height
        )
    })?;
    Ok(OK)
}

/// # Safety
/// Live RDI/RSI/RAX from 01A1BE06. ImageData and its planes are valid until stock cleanup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_raw_update(
    image: usize,
    shell: usize,
    data: usize,
    vtable: usize,
) -> u32 {
    guarded("RawImage update ELF 01A1BE06", || unsafe {
        update(image, shell, data, vtable)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_image_source_span_includes_interrow_padding_not_trailing_padding() {
        let mut p = Plane {
            width: 3,
            height: 2,
            pitch: 16,
            size: 28,
            data: 1,
        };
        assert!(p.checked_rows(12, 2).is_ok());
        p.size -= 1;
        assert!(p.checked_rows(12, 2).is_err());
        p.data = usize::MAX - 1;
        assert!(p.checked_rows(12, 1).is_err());
    }

    #[test]
    fn raw_image_pitch_preserves_fp32_lanes_and_odd_bc_block_rows() -> Result<()> {
        let fp = PlaneLayout::new(0x02, 1, 2)?;
        let a = [0x3f800000u32, 0x40000000, 0x40400000, 0x80000000]
            .map(u32::to_le_bytes)
            .concat();
        let b = [0x7fc00001u32, 0, 0xbf800000, 0x3f000000]
            .map(u32::to_le_bytes)
            .concat();
        let pixels = [a.as_slice(), &[0xdd; 7], b.as_slice()].concat();
        let mut out = [0u8; 32];
        let src = Plane {
            width: 1,
            height: 2,
            pitch: 23,
            size: pixels.len(),
            data: pixels.as_ptr() as usize,
        };
        unsafe { copy_rows(src, fp, out.as_mut_ptr())? };
        assert_eq!(out.as_slice(), [a, b].concat());
        let bc = PlaneLayout::new(0x47, 5, 7)?;
        let pixels = [
            0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0xff, 16, 17, 18, 19, 20, 21,
            22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ];
        let src = Plane {
            width: 5,
            height: 7,
            pitch: 17,
            size: pixels.len(),
            data: pixels.as_ptr() as usize,
        };
        unsafe { copy_rows(src, bc, out.as_mut_ptr())? };
        assert_eq!(out, std::array::from_fn(|i| i as u8));
        Ok(())
    }

    #[test]
    fn raw_image_pitch_preserves_packed_mip_offsets() -> Result<()> {
        let pixels: [u8; 22] = std::array::from_fn(|i| i as u8);
        let base = Plane {
            width: 4,
            height: 4,
            pitch: 4,
            size: pixels.len(),
            data: pixels.as_ptr() as usize,
        };
        let small = PlaneLayout::new(0x41, 2, 2)?;
        let mip = packed_plane(base, 16, small, 2, 2)?;
        let mut out = [0; 4];
        unsafe { copy_rows(mip, small, out.as_mut_ptr())? };
        assert_eq!(out, [16, 17, 18, 19]);
        let last = PlaneLayout::new(0x41, 1, 1)?;
        let mip = packed_plane(base, 20, last, 1, 1)?;
        unsafe { copy_rows(mip, last, out.as_mut_ptr())? };
        assert_eq!(out, [20, 17, 18, 19]);
        assert!(packed_plane(
            Plane { pitch: 5, ..base },
            0,
            PlaneLayout::new(0x41, 4, 4)?,
            4,
            4
        )
        .is_err());
        Ok(())
    }
}
