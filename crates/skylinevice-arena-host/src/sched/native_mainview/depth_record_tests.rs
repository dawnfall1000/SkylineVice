use super::write_depth_records;
use anyhow::Result;
use ash::vk;
use std::ptr::NonNull;
use std::sync::Arc;
use sv_prim::bind_tables::ring::{FrameRing, RingLimits, RingMemory, RingPage};

struct Heap;

impl RingMemory for Heap {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let mut bytes = vec![0u128; size.div_ceil(16) as usize].into_boxed_slice();
        let mapped = NonNull::new(bytes.as_mut_ptr().cast()).unwrap();
        Ok(RingPage {
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: false,
            lease: Arc::new(bytes),
        })
    }
}

#[test]
fn depth_records_are_distinct_aligned_ranges_pinned_after_retirement() -> Result<()> {
    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 256,
        min_uniform_buffer_offset_alignment: 16,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 64,
    };
    let mut ring = FrameRing::new(Box::new(Heap), limits, 512);
    assert!(write_depth_records::<80>(&mut ring, &[])?.is_empty());
    assert!(ring.flush_ranges().is_empty());
    let records = [[0x42; 80], [0xa5; 80]];
    let slices = write_depth_records(&mut ring, &records)?;
    assert_eq!(slices.len(), 2);
    assert_eq!((slices[0].offset, slices[1].offset), (0, 256));
    assert_ne!(slices[0].generation, slices[1].generation);
    assert!(!ring.flush_ranges().is_empty());
    ring.end_frame(1);
    ring.retire(1);
    let next = write_depth_records(&mut ring, &[[0x88; 80]])?;
    assert!(!Arc::ptr_eq(&slices[0].lease, &next[0].lease));
    for (slice, expected) in slices.iter().zip(&records) {
        assert_eq!(slice.range, 80);
        // SAFETY: the retained lease owns this initialized range of the heap page.
        let actual = unsafe { std::slice::from_raw_parts(slice.cpu_ptr(), 80) };
        assert_eq!(actual, expected);
    }
    Ok(())
}

#[test]
fn depth_transforms_share_the_frame_without_replacing_record_ranges() -> Result<()> {
    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 256,
        min_uniform_buffer_offset_alignment: 16,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 64,
    };
    let mut ring = FrameRing::new(Box::new(Heap), limits, 1024);
    assert!(write_depth_records::<128>(&mut ring, &[])?.is_empty());
    let record = write_depth_records(&mut ring, &[[0x55; 80]])?;
    let t: [u8; 128] = std::array::from_fn(|i| i as u8);
    // Identical transforms still receive a slice for each proxy.
    let transforms = write_depth_records(&mut ring, &[t, t])?;
    assert_eq!(transforms.len(), 2);
    assert_eq!((record[0].offset, transforms[0].offset, transforms[1].offset), (0, 256, 512));
    assert_ne!(record[0].generation, transforms[0].generation);
    assert_ne!(transforms[0].generation, transforms[1].generation);
    assert_eq!(ring.flush_ranges().len(), 1);
    ring.end_frame(1);
    ring.retire(1);
    let next = write_depth_records(&mut ring, &[[0; 128]])?;
    for slice in &transforms {
        assert_eq!(slice.range, 128);
        assert!(!Arc::ptr_eq(&slice.lease, &next[0].lease));
        // SAFETY: the retained heap lease keeps this written range live.
        assert_eq!(unsafe { std::slice::from_raw_parts(slice.cpu_ptr(), 128) }, t);
    }
    // SAFETY: the earlier record retains its own written range on the same page.
    assert_eq!(unsafe { std::slice::from_raw_parts(record[0].cpu_ptr(), 80) }, [0x55; 80]);
    Ok(())
}

#[test]
fn depth_transform_partial_failure_keeps_first_write_flushable() {
    struct SinglePage(bool);
    impl RingMemory for SinglePage {
        fn allocate(&mut self, size: u64) -> Result<RingPage> {
            anyhow::ensure!(!self.0, "injected second page failure");
            self.0 = true;
            Heap.allocate(size)
        }
    }
    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 256,
        min_uniform_buffer_offset_alignment: 16,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 64,
    };
    let mut ring = FrameRing::new(Box::new(SinglePage(false)), limits, 256);
    assert!(write_depth_records(&mut ring, &[[0x41; 128]; 2]).is_err());
    assert_eq!(ring.flush_ranges().len(), 1);
}

#[test]
fn depth_projection_clones_current_lease_and_rejects_rebinding() -> Result<()> {
    use super::camera::{CameraIds, CameraPublisher, P_BYTES, T_BYTES};
    use sv_prim::bind_tables::{BindTables, Route, publish_transient};

    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 256,
        min_uniform_buffer_offset_alignment: 16,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 64,
    };
    let mut ring = FrameRing::new(Box::new(Heap), limits, 2048);
    let mut tables = BindTables::new(false);
    let mut camera = CameraPublisher::default();
    let ids = CameraIds { t: 0x20, p: 0x45, k: 0x49 };
    let frame = 17;
    camera.begin_frame(frame);
    assert!(camera.depth_projection(&tables, ids.p, frame).is_err());
    let t = [0x12; T_BYTES];
    let p = [0xa5; P_BYTES];
    camera.publish_tp(&mut tables, &mut ring, ids, &t, &p)?;
    let first = camera.depth_projection(&tables, ids.p, frame)?;
    assert_eq!(first.range, 480);
    let again = camera.depth_projection(&tables, ids.p, frame)?;
    assert_eq!((first.generation, first.offset), (again.generation, again.offset));
    assert!(Arc::ptr_eq(&first.lease, &again.lease));
    assert!(camera.depth_projection(&tables, ids.p, frame + 1).is_err());
    assert!(camera.depth_projection(&tables, ids.k, frame).is_err());

    // Even an identical payload with a new generation is a different publication.
    publish_transient(&mut tables, Route::GraphicsOnly, &mut ring, ids.p, &p)?;
    assert!(camera.depth_projection(&tables, ids.p, frame).is_err());
    camera.publish_tp(&mut tables, &mut ring, ids, &t, &p)?;
    let next = camera.depth_projection(&tables, ids.p, frame)?;
    assert_ne!(next.generation, first.generation);
    camera.begin_frame(frame + 1);
    assert!(camera.depth_projection(&tables, ids.p, frame + 1).is_err());
    // SAFETY: the snapshot pins the original heap page independently of the table.
    assert_eq!(unsafe { std::slice::from_raw_parts(first.cpu_ptr(), P_BYTES) }, p);
    Ok(())
}
