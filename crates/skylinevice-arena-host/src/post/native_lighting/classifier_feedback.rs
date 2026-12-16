//! Row 88 (0643AA30, called at 036A51C6). Selection, retained resources and
//! store decisions for classifier feedback. The caller owns locking and publication.
use super::title::{Addr, TitleRead};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{fmt, sync::Arc};
use sv_prim::startup_prim_rawview::{self, NativeRawView, RootBacking};

/// 0643AA66..AA92 and 0643ABFA..AC33. Only a change of the 27-bit serial
/// on an initialized slot advances its lane. Keep the low nibble otherwise.
pub(super) fn select_lane(old: u32, serial: u32, flags: u8) -> (u32, usize) {
    let epoch = serial << 4;
    let lane = if old & 0x8000_0000 != 0 && (old ^ epoch) & 0x7fff_fff0 != 0 {
        let count = if flags & 8 != 0 { 1 } else { 3 };
        (old.wrapping_add(1) & 15) % count
    } else {
        old & 15
    };
    (epoch | lane | 0x8000_0000, lane as usize)
}

/// Proposed ring changes only. A successful cursor selection is not evidence
/// of GPU completion. Keep a selected null root distinguishable from no lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FeedbackPlan {
    pub(super) shell: u64,
    pub(super) flags: u32,
    pub(super) rotated: u32,
    pub(super) write_lane: usize,
    pub(super) stamp: u32,
    pub(super) cursor: u32,
    pub(super) locked: bool,
    pub(super) read_root: Option<u64>,
    pub(super) write_view: u64,
}

fn field(base: u64, offset: u64, size: u64) -> Result<Addr> {
    ensure!(base != 0, "null classifier feedback base");
    let at = base.checked_add(offset).context("classifier feedback address overflow")?;
    at.checked_add(size - 1).context("classifier feedback span overflow")?;
    Ok(Addr::Ptr(at))
}

pub(super) fn plan(
    t: &dyn TitleRead,
    owner: u64,
    epoch: u32,
    serial: u32,
    secondary: bool,
) -> Result<FeedbackPlan> {
    let shell = t.u64(field(owner, 0xb0, 8)?)?;
    ensure!(shell != 0, "missing classifier feedback ring");
    let word = |offset| t.u32(field(shell, offset, 4)?);
    let flags = word(0x54)?;
    ensure!(flags & 8 == 0, "single-slot classifier feedback requires a GPU wait");
    let mut stamps = [word(0x40)?, word(0x44)?, word(0x48)?];
    let cursor = word(0x4c)?;
    let (rotated, write_lane) = select_lane(word(0x50)?, epoch, flags as u8);
    ensure!(write_lane < stamps.len(), "invalid classifier feedback write lane {write_lane}");

    // 0643AA30 stamps the destination before 0133CA50 selects the CPU
    // cursor. Never let a previous stamp make this frame's write look old.
    let stamp = serial.wrapping_mul(2) | 1;
    stamps[write_lane] = stamp;
    let (cursor, locked) = crate::native_terrain_vt::lock_cursor(stamps, cursor, flags, serial, secondary)?;
    let read_root = if locked {
        Some(t.u64(field(shell, 8 * u64::from(cursor % 3), 8)?)?)
    } else {
        None
    };
    // 0643BEE0 indexes the separate write views by the rotated lane.
    let write_view = t.u64(field(shell, 0x58 + 8 * write_lane as u64, 8)?)?;
    Ok(FeedbackPlan { shell, flags, rotated, write_lane, stamp, cursor, locked, read_root, write_view })
}

/// Retaining these leases proves neither completion nor visibility to the CPU.
pub(super) struct FeedbackBindings {
    pub(super) plan: FeedbackPlan,
    pub(super) read: Option<RootBacking>,
    pub(super) write: RootBacking,
    pub(super) write_root: u64,
    pub(super) write_view: Arc<NativeRawView>,
}

impl fmt::Debug for FeedbackBindings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let span = |b: &RootBacking| (b.buffer, b.base, b.generation);
        let view = &self.write_view;
        f.debug_struct("FeedbackBindings")
            .field("read", &self.read.as_ref().map(span))
            .field("write", &span(&self.write))
            .field("root", &format_args!("{:#x}", self.write_root))
            .field("view", &(view.offset, view.shader_offset, view.generation))
            .finish()
    }
}

/// 02996A1B seeds 1.0, 02996A45 selects owner+B0 and 02996A72 calls
/// 025D3360 for one four-byte element. The upper stride nibble is flags.
fn check_shape(t: &dyn TitleRead, root: u64) -> Result<()> {
    ensure!(root != 0, "null feedback root");
    let count = t.u32(field(root, 8, 4)?)?;
    let mut raw = [0; 2];
    t.bytes(field(root, 0xc, 2)?, &mut raw)?;
    let stride = u16::from_le_bytes(raw) & 0x0fff;
    ensure!(count == 1 && stride == 4, "feedback root {root:#x} count={count} stride={stride}");
    Ok(())
}

fn backing(t: &dyn TitleRead, image: usize, root: u64) -> Result<RootBacking> {
    check_shape(t, root)?;
    let b = crate::startup_prim_grid_roots::resolve_root(image, root as usize)
        .with_context(|| format!("no grid backing for feedback root {root:#x}"))?;
    ensure!(
        b.buffer != vk::Buffer::null() && b.size == 4 && b.base.checked_add(4).is_some(),
        "invalid feedback root {root:#x} buffer={:?} base={} size={}", b.buffer, b.base, b.size
    );
    Ok(b)
}

fn disjoint(read: &RootBacking, write: &RootBacking) -> Result<()> {
    ensure!(
        read.buffer != write.buffer || read.base.abs_diff(write.base) >= 4,
        "overlapping feedback read/write at {:?} offsets {} and {}",
        read.buffer, read.base, write.base
    );
    Ok(())
}

fn check_span(base: u64, offset: u64, shader_offset: u32, range: u64) -> Result<()> {
    let delta = u64::from(shader_offset);
    ensure!(
        offset.checked_add(delta) == Some(base) && range.checked_sub(delta) == Some(4),
        "feedback view offset {offset}+{delta} range {range} does not cover exactly {base}+4"
    );
    Ok(())
}

pub(super) fn acquire(t: &dyn TitleRead, image: usize, p: &FeedbackPlan) -> Result<FeedbackBindings> {
    let mut missing = Vec::new();
    let read = if p.locked {
        if p.cursor as usize % 3 == p.write_lane {
            missing.push(format!("feedback read and write select lane {}", p.write_lane));
        }
        p.read_root.context("missing locked root")
            .and_then(|root| backing(t, image, root))
            .map_err(|e| missing.push(format!("read: {e:#}")))
            .ok()
    } else {
        None
    };
    let write = (|| -> Result<_> {
        ensure!(p.write_lane < 3, "invalid feedback lane {}", p.write_lane);
        let root = t.u64(field(p.shell, 8 * p.write_lane as u64, 8)?)?;
        Ok((root, backing(t, image, root)?))
    })()
    .map_err(|e| missing.push(format!("write: {e:#}")))
    .ok();
    let view = (|| -> Result<_> {
        ensure!(p.write_view != 0, "null feedback view");
        startup_prim_rawview::acquire(image, p.write_view as usize)?
            .with_context(|| format!("unavailable raw view {:#x}", p.write_view))
    })()
    .map_err(|e| missing.push(format!("write view: {e:#}")))
    .ok();
    if let Some((root, b)) = &write {
        if let Some(read) = &read
            && let Err(e) = disjoint(read, b)
        {
            missing.push(e.to_string());
        }
        if let Some(v) = &view {
            if v.root != *root as usize || v.backing_generation != b.generation || v.buffer != b.buffer {
                missing.push(format!(
                    "write view {:#x} root={:#x} generation={} buffer={:?}, expected {root:#x} {} {:?}",
                    p.write_view, v.root, v.backing_generation, v.buffer, b.generation, b.buffer
                ));
            }
            if let Err(e) = check_span(b.base, v.offset, v.shader_offset, v.range) {
                missing.push(e.to_string());
            }
        }
    }
    ensure!(missing.is_empty(), "classifier feedback: {}", missing.join(", "));
    let (write_root, write) = write.context("missing feedback writer")?;
    Ok(FeedbackBindings { plan: *p, read, write, write_root, write_view: view.context("missing feedback view")? })
}

// 0133D270..293: two packed root classes enter special lock paths.
// Only the ordinary HOST_COHERENT record path returns root+18h directly.
fn direct_mapping(flags: u16, published: usize, host: usize, coherent: bool) -> Result<()> {
    ensure!(!matches!(flags & 0x1f80, 0x980 | 0x1600),
        "classifier feedback requires a special lock {flags:#x}");
    ensure!(host != 0 && published == host && coherent,
        "classifier feedback is not the published coherent mapping {published:#x}/{host:#x}");
    Ok(())
}

impl FeedbackBindings {
    // The title samples the serial again in 0133CA50. Keep every possible
    // CPU selection alive and visible until stock consumes the scalar.
    pub(super) fn visible_ring(&self, t: &dyn TitleRead, image: usize) -> Result<Vec<RootBacking>> {
        let p = self.plan;
        let mut roots = Vec::with_capacity(3);
        for lane in 0..3 {
            let root = t.u64(field(p.shell, 8 * lane as u64, 8)?)?;
            let b = backing(t, image, root)?;
            let m = crate::startup_prim_grid_roots::g5_record_mapping(image, root as usize)
                .with_context(|| format!("no classifier feedback mapping for {root:#x}"))?;
            ensure!(m.buffer == b.buffer && m.generation == b.generation && m.base == b.base && m.size == 4,
                "changed classifier feedback mapping at {root:#x}");
            let mut flags = [0; 2];
            t.bytes(field(root, 0x10, 2)?, &mut flags)?;
            direct_mapping(u16::from_le_bytes(flags), t.u64(field(root, 0x18, 8)?)? as usize, m.host, m.coherent)?;
            for other in &roots {
                disjoint(other, &b)?;
            }
            if lane == p.write_lane {
                ensure!(root == self.write_root && b.generation == self.write.generation && b.buffer == self.write.buffer
                    && b.base == self.write.base, "classifier feedback writer changed");
            }
            let retired = super::classifier_receipts::require_visible(image, p.shell, lane, root, b.generation)?;
            // Only untouched records can use the constructor publication.
            // Inspect the actual mapped word, never provide a synthetic value.
            if !retired {
                let bits = t.u32(field(m.host as u64, 0, 4)?)?;
                ensure!(bits == 1.0f32.to_bits(),
                    "unverified classifier feedback lane {lane} without writer, word {bits:#x}");
            }
            roots.push(b);
        }
        Ok(roots)
    }

    pub(super) fn writer(&self, t: &dyn TitleRead, owner: u64) -> Result<crate::startup_reader_draws::BufferSlice> {
        let p = self.plan;
        let v = &self.write_view;
        ensure!(t.u64(field(owner, 0xb0, 8)?)? == p.shell
            && t.u32(field(p.shell, 0x50, 4)?)? == p.rotated
            && t.u32(field(p.shell, 0x40 + p.write_lane as u64 * 4, 4)?)? == p.stamp
            && t.u64(field(p.shell, p.write_lane as u64 * 8, 8)?)? == self.write_root
            && t.u64(field(p.shell, 0x58 + p.write_lane as u64 * 8, 8)?)? == p.write_view,
            "CS130 writer changed after row 88");
        ensure!(v.shader_offset == 0 && v.offset == self.write.base && v.range == 4,
            "CS130 needs an aligned scalar storage descriptor");
        Ok(crate::startup_reader_draws::BufferSlice {
            buffer: v.buffer, offset: v.offset, range: v.range, lease: v.clone(),
        })
    }
}

/// The raw view owns the allocation. The descriptor also needs the
/// typed Vulkan view until the last recorded CS130 dispatch retires.
struct ScalarView {
    device: ash::Device,
    view: vk::BufferView,
    _raw: crate::startup_reader_chokes::Lease,
}

impl Drop for ScalarView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

pub(super) fn scalar_view(
    device: &ash::Device,
    mut slice: crate::startup_reader_draws::BufferSlice,
) -> Result<(crate::startup_reader_draws::BufferSlice, vk::BufferView)> {
    ensure!(slice.range == 4 && slice.buffer != vk::Buffer::null(), "invalid CS130 scalar");
    // SAFETY: both dedicated grid roots and pooled HostRecord slices have
    // texel usage. The latter align the slice to minTexelBufferOffsetAlignment.
    let view = unsafe {
        sv_vkcore::vk_device::create_texel_buffer_view(
            device, slice.buffer,
            Some(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER),
            vk::Format::R32_SFLOAT, slice.offset, slice.range, vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER,
        )
    }?;
    slice.lease = Arc::new(ScalarView { device: device.clone(), view, _raw: slice.lease });
    Ok((slice, view))
}

/// Optional stores leave the prior value untouched. The byte at aux+18C
/// is always written, including when the handle gate suppresses the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FeedbackUpdate {
    pub(super) owner_12c: Option<f32>,
    pub(super) aux_180: Option<u32>,
    pub(super) aux_18c: u8,
}

/// 0643AB48..8C and 0643AB9E. `threshold` is the prior aux+1B4[aux+18F].
/// Pass `None` only for a confirmed failed lock. An unavailable readback
/// implementation must be reported separately by the caller.
pub(super) fn update(
    sample: Option<f32>,
    threshold: f32,
    handle_active: bool,
    aux_188: u32,
    aux_1c1: u8,
) -> FeedbackUpdate {
    let (mode, bit) = match sample {
        Some(value) => {
            let delta = value - threshold;
            // VMINSS(1, delta) selects the second operand on unordered inputs.
            let min = if 1.0 < delta { 1.0 } else { delta };
            let mode = if delta < 0.0 || min == 0.0 { 1 } else { 4 };
            (mode, u8::from(value < 0.25))
        }
        None => (4, 1),
    };
    let write_mode = !handle_active || aux_188 == 5;
    FeedbackUpdate {
        owner_12c: sample,
        aux_180: write_mode.then_some(mode),
        aux_18c: if write_mode { bit & aux_1c1 } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::title::fake::FakeTitle;

    const OWNER: u64 = 0x10000;
    const SHELL: u64 = 0x20000;

    #[test]
    fn stock_lock_requires_a_direct_coherent_mapping() -> Result<()> {
        direct_mapping(0, 0x1234, 0x1234, true)?;
        for flags in [0x980, 0x1600, 0xe981, 0xf600] {
            assert!(direct_mapping(flags, 1, 1, true).is_err());
        }
        assert!(direct_mapping(0, 0, 0, true).is_err());
        assert!(direct_mapping(0, 8, 16, true).is_err());
        assert!(direct_mapping(0, 8, 8, false).is_err());
        Ok(())
    }

    #[test]
    fn one_float_root_masks_only_the_stride_flags() -> Result<()> {
        let mut t = FakeTitle::default();
        let root = 0x30000;
        t.put_u32(Addr::Ptr(root + 8), 1);
        t.put(Addr::Ptr(root + 0xc), &0xf004u16.to_le_bytes());
        check_shape(&t, root)?;
        assert!(check_shape(&t, 0).is_err());
        t.put_u32(Addr::Ptr(root + 8), 2);
        assert!(check_shape(&t, root).is_err());
        t.put_u32(Addr::Ptr(root + 8), 1);
        t.put(Addr::Ptr(root + 0xc), &0xf104u16.to_le_bytes());
        assert!(check_shape(&t, root).is_err());
        Ok(())
    }

    #[test]
    fn missing_locked_root_writer_and_view_are_reported_together() {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Ptr(SHELL), 0);
        let p = FeedbackPlan {
            shell: SHELL,
            flags: 2,
            rotated: 0x8000_0000,
            write_lane: 0,
            stamp: 1,
            cursor: 2,
            locked: true,
            read_root: Some(0),
            write_view: 0,
        };
        let error = acquire(&t, 0, &p).unwrap_err().to_string();
        for expected in ["read: null feedback root", "write: null feedback root", "write view: null"] {
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn shared_slab_allows_adjacent_but_not_overlapping_floats() {
        use ash::vk::Handle;
        let root = |handle, base| RootBacking {
            buffer: vk::Buffer::from_raw(handle),
            base,
            size: 4,
            generation: 1,
            lease: Arc::new(()),
        };
        let read = root(1, 16);
        for offset in [13, 16, 19] {
            assert!(disjoint(&read, &root(1, offset)).is_err());
        }
        assert!(disjoint(&read, &root(1, 12)).is_ok());
        assert!(disjoint(&read, &root(1, 20)).is_ok());
        assert!(disjoint(&read, &root(2, 16)).is_ok());
    }

    #[test]
    fn shader_offset_leaves_exactly_one_float_at_root_base() {
        assert!(check_span(260, 256, 4, 8).is_ok());
        assert!(check_span(256, 256, 0, 4).is_ok());
        assert!(check_span(256, 256, 4, 8).is_err());
        for range in [3, 7, 9] {
            assert!(check_span(260, 256, 4, range).is_err());
        }
        assert!(check_span(0, u64::MAX, 1, 5).is_err());
    }

    fn ring(stamps: [u32; 3], cursor: u32, old: u32, flags: u32) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Ptr(OWNER + 0xb0), SHELL);
        for (i, value) in stamps.into_iter().chain([cursor, old, flags]).enumerate() {
            t.put_u32(Addr::Ptr(SHELL + 0x40 + 4 * i as u64), value);
        }
        t
    }

    #[test]
    fn fresh_stamp_guards_the_lock_without_touching_a_read_root() -> Result<()> {
        let mut t = ring([15, 0, 0], 0, 0x8000_0042, 0);
        t.put_u64(Addr::Ptr(SHELL + 0x58), 0);
        let p = plan(&t, OWNER, 5, 10, false)?;
        assert_eq!((p.rotated, p.write_lane, p.stamp), (0x8000_0050, 0, 21));
        assert_eq!((p.locked, p.cursor, p.read_root, p.write_view), (false, 0, None, 0));
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x40))?, 15);
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x50))?, 0x8000_0042);
        assert_eq!(plan(&t, OWNER, 5, 0x8000_000a, false)?.stamp, 21);
        Ok(())
    }

    #[test]
    fn worker_age_selects_prior_root_independently_of_write_view() -> Result<()> {
        let mut t = ring([15, 17, 0], 3, 0x8000_0041, 0);
        t.put_u64(Addr::Ptr(SHELL), 0);
        t.put_u64(Addr::Ptr(SHELL + 8), 0x40000);
        t.put_u64(Addr::Ptr(SHELL + 0x68), 0x50000);
        let primary = plan(&t, OWNER, 5, 10, false)?;
        assert_eq!((primary.cursor, primary.locked, primary.read_root), (3, true, Some(0)));
        let worker = plan(&t, OWNER, 5, 10, true)?;
        assert_eq!((worker.cursor, worker.locked, worker.read_root), (4, true, Some(0x40000)));
        assert_eq!((worker.write_lane, worker.write_view), (2, 0x50000));
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x4c))?, 3);
        Ok(())
    }

    #[test]
    fn rejects_bad_lanes_single_slot_and_unaddressable_ring_fields() {
        for (old, flags, reason) in [(3, 0, "write lane"), (0, 8, "GPU wait")] {
            let t = ring([0; 3], 0, old, flags);
            assert!(plan(&t, OWNER, 5, 10, false).unwrap_err().to_string().contains(reason));
        }
        let mut t = FakeTitle::default();
        for owner in [u64::MAX, u64::MAX - 0xb0] {
            assert!(plan(&t, owner, 5, 10, false).unwrap_err().to_string().contains("overflow"));
        }
        t.put_u64(Addr::Ptr(OWNER + 0xb0), u64::MAX - 0x54);
        assert!(plan(&t, OWNER, 5, 10, false).unwrap_err().to_string().contains("overflow"));
        t.put_u64(Addr::Ptr(OWNER + 0xb0), 0);
        assert!(plan(&t, OWNER, 5, 10, false).is_err());
    }

    #[test]
    fn unchanged_or_uninitialized_epoch_preserves_the_nibble() {
        assert_eq!(select_lane(0x8000_0042, 4, 8), (0x8000_0042, 2));
        assert_eq!(select_lane(0x8000_0042, 0x0800_0004, 0), (0x8000_0042, 2));
        assert_eq!(select_lane(0x0000_004e, 5, 0), (0x8000_005e, 14));
    }

    #[test]
    fn changed_epoch_wraps_the_nibble_before_lane_selection() {
        assert_eq!(select_lane(0x8000_0040, 5, 0), (0x8000_0051, 1));
        assert_eq!(select_lane(0x8000_0041, 5, 8), (0x8000_0050, 0));
        assert_eq!(select_lane(0x8000_0042, 5, 0), (0x8000_0050, 0));
        assert_eq!(select_lane(u32::MAX, 0, 0), (0x8000_0000, 0));
    }

    #[test]
    fn failed_lock_preserves_owner_sample_and_masks_the_default_bit() {
        assert_eq!(
            update(None, 0.5, false, 0, 0xff),
            FeedbackUpdate { owner_12c: None, aux_180: Some(4), aux_18c: 1 }
        );
        assert_eq!(update(None, 0.5, false, 0, 0xfe).aux_18c, 0);
    }

    #[test]
    fn active_handle_gates_aux_writes_but_preserves_the_sample() {
        assert_eq!(
            update(Some(0.125), 0.5, true, 4, 1),
            FeedbackUpdate { owner_12c: Some(0.125), aux_180: None, aux_18c: 0 }
        );
        assert_eq!(
            update(Some(0.125), 0.5, true, 5, 1),
            FeedbackUpdate { owner_12c: Some(0.125), aux_180: Some(1), aux_18c: 1 }
        );
    }

    #[test]
    fn mode_threshold_is_inclusive_and_quarter_threshold_is_strict() {
        for (sample, threshold, mode, bit) in [
            (0.25, 0.25, 1, 0),
            (0.25, 0.5, 1, 0),
            (0.125, 0.0, 4, 1),
            (-0.0, 0.0, 1, 1),
            (2.0, 0.0, 4, 0),
            (0.125, f32::NAN, 4, 1),
        ] {
            let result = update(Some(sample), threshold, false, 0, 1);
            assert_eq!((result.aux_180, result.aux_18c), (Some(mode), bit));
        }
    }

    #[test]
    fn unordered_sample_keeps_its_bits_and_fails_both_comparisons() {
        let nan = f32::from_bits(0x7fc0_1234);
        let result = update(Some(nan), 0.25, false, 0, 1);
        assert_eq!(result.owner_12c.unwrap().to_bits(), nan.to_bits());
        assert_eq!((result.aux_180, result.aux_18c), (Some(4), 0));
    }
}
