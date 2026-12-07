//! Scaleform CPU ImageData fallback, before the stock update builds a console copy.
use std::ptr;

use anyhow::{Context, Result, ensure};
use ash::vk;

use super::{
    NativeBacking, OK, Pending, STOCK, VT_TEXTURE, engine_row_bytes, g, guarded, rd, reserve,
    resolve_backing, submit_items, target, with_uploads,
};
use crate::vk_formats::engine_format_to_vk;

const UPDATE: usize = 0x08CF9840;
const PLAIN_CONVERTER: usize = 0x01A1D5F0;

// Format descriptor ordinals at ELF 09EF8BD0, 09EF8BE8, 09EF8C30:
// software byte layout (+8) and native backing engine format (+C).
fn engine_backing_format(format: u32) -> Option<u8> {
    match format {
        1 => Some(0x1c),
        2 => Some(0x57),
        9 => Some(0x41),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Plane {
    width: u32,
    height: u32,
    pitch: usize,
    size: usize,
    data: usize,
}

impl Plane {
    unsafe fn read(at: usize) -> Self {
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

    fn checked_rows(self, row: usize, height: u32) -> Result<()> {
        let span = self
            .pitch
            .checked_mul(height.saturating_sub(1) as usize)
            .and_then(|last| last.checked_add(row))
            .context("RawImage source row overflow")?;
        ensure!(
            self.data != 0
                && self.pitch >= row
                && span <= self.size
                && self.data.checked_add(span).is_some(),
            "RawImage source pitch or byte span is invalid"
        );
        Ok(())
    }
}

/// The stock getter 08EDB5A0 reads explicit records if ordinal < +0A;
/// for one packed plane, 08EDB5F0 offsets by the tight sizes of earlier mips.
unsafe fn stage(
    image: usize,
    backing: usize,
    native: &std::sync::Arc<NativeBacking>,
    data: usize,
    format: u32,
    levels: u32,
) -> Result<Vec<Pending>> {
    let (count, records) = unsafe { (rd::<u16>(data + 0xa) as u32, rd::<usize>(data + 0x10)) };
    ensure!(
        records != 0
            && (count == levels || count == 1)
            && records.checked_add(32 * count as usize).is_some(),
        "unverified RawImage plane table"
    );
    let arena = with_uploads(|q| Ok(q.arena()))?;
    let packed = count == 1 && levels > 1;
    let base = unsafe { Plane::read(records) };
    let mut offset = 0usize;
    let mut items = Vec::with_capacity(levels as usize);
    for mip in 0..levels {
        let width = (native.image.extent.width >> mip).max(1);
        let height = (native.image.extent.height >> mip).max(1);
        let row = engine_row_bytes(format, width).context("unknown RawImage row layout")? as usize;
        let (bytes, align) = target(native, mip, 0, false).staging_layout()?;
        ensure!(
            row.checked_mul(height as usize) == Some(bytes),
            "RawImage row/Vulkan layout mismatch"
        );
        let plane = if packed {
            ensure!(
                base.width == native.image.extent.width
                    && base.height == native.image.extent.height
                    && (mip != 0 || base.pitch == row)
                    && base.data != 0,
                "RawImage packed mip base does not match the tight plane"
            );
            Plane {
                width,
                height,
                pitch: row,
                size: base
                    .size
                    .checked_sub(offset)
                    .context("RawImage packed mip offset exceeds source")?,
                data: base
                    .data
                    .checked_add(offset)
                    .context("RawImage packed mip address overflow")?,
            }
        } else {
            unsafe { Plane::read(records + 32 * mip as usize) }
        };
        ensure!(
            plane.width == width && plane.height == height,
            "RawImage mip {mip} extent differs from {width}x{height}"
        );
        plane.checked_rows(row, height)?;
        let mut lease = reserve(&arena, bytes, align)?;
        for y in 0..height as usize {
            // Caller owns the decoded planes until 01A1BE0C; the staging
            // lease is independent of CPU object cleanup and GPU retirement.
            unsafe {
                ptr::copy_nonoverlapping(
                    (plane.data + y * plane.pitch) as *const u8,
                    lease.as_mut_ptr().add(y * row),
                    row,
                )
            };
        }
        items.push(Pending {
            image,
            backing,
            native: native.clone(),
            mip,
            layer: 0,
            lease,
        });
        offset = offset
            .checked_add(bytes)
            .context("RawImage tight mip offset overflow")?;
    }
    Ok(items)
}

unsafe fn update(image: usize, shell: usize, data: usize, vtable: usize) -> Result<u32> {
    if shell == 0 || vtable != g(image, VT_TEXTURE) {
        return Ok(STOCK);
    }
    let planes = unsafe { rd::<u8>(shell + 0x45) } as usize;
    let roots = unsafe { rd::<usize>(shell + 0x60) };
    if planes == 0 || roots == 0 {
        return Ok(STOCK);
    }
    // Do not partially claim a mix of native and borrowed/console planes.
    let mut found = None;
    for i in 0..planes {
        let backing = unsafe { rd::<usize>(roots + 0x30 * i) };
        if let Some(native) = resolve_backing(image, backing) {
            found = Some((backing, native));
            break;
        }
    }
    let Some((backing, native)) = found else {
        return Ok(STOCK);
    };
    ensure!(
        planes == 1
            && data != 0
            && unsafe {
                rd::<usize>(shell) == vtable
                    && rd::<usize>(vtable + 0xb8) == g(image, UPDATE)
                    && rd::<u8>(shell + 0x48) & 4 == 0
            },
        "unverified RawImage shell/plane owner"
    );
    let levels = unsafe { rd::<u8>(shell + 0x44) } as u32;
    let desc = unsafe { rd::<usize>(shell + 0x58) };
    let source_format = unsafe { rd::<u32>(data) };
    let format = source_format & 0xfff;
    let code = engine_backing_format(format).context("unsupported RawImage software format")?;
    let mapped = engine_format_to_vk(code, 0).context("unsupported RawImage backing format")?;
    ensure!(
        desc != 0
            && source_format & !0x0010_0fff == 0
            && unsafe {
                rd::<u32>(desc + 8) == format
                    && rd::<u8>(desc + 0xc) == code
                    && rd::<usize>(desc + 0x10) == g(image, PLAIN_CONVERTER)
                    && rd::<u8>(data + 9) as u32 == levels
                    && rd::<u16>(backing + 0x12) == 0
            },
        "unverified RawImage converter or source format/mip count"
    );
    ensure!(
        (1..=32).contains(&levels)
            && levels == native.image.mips
            && native.desc.fmt == code
            && native.image.format == mapped.format
            && native.image.extent.depth == 1
            && native.image.layers == 1
            && native
                .image
                .usage
                .contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED),
        "RawImage destination does not match full byte-linear 2D image"
    );
    let items = unsafe { stage(image, backing, &native, data, format, levels)? };
    submit_items(items, true)?;
    Ok(OK)
}

/// # Safety
/// Live RDI/RSI/RAX from 01A1BE06. The CPU ImageData object and its plane
/// pointers must remain readable through the original 01A1B81B cleanup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_raw_update(
    image: usize,
    shell: usize,
    data: usize,
    vtable: usize,
) -> u32 {
    guarded("RawImage update 01A1BE06", || unsafe {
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
}
