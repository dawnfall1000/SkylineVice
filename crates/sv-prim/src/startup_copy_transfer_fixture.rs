use super::*;
use crate::test_device;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use sv_frame::startup_frame_commands::FrameCommands;
use sv_vkcore::vk_buffers::OwnedBuffer;

#[test]
#[ignore = "requires a Vulkan 1.3 device"]
fn skin_flush_cpu_source_copy_readback() -> Result<()> {
    let gpu = test_device::dev();
    let device = &gpu.device;
    let warnings = test_device::MESSAGES.load(Ordering::SeqCst);
    unsafe {
        let memory = gpu
            .instance
            .get_physical_device_memory_properties(gpu.physical);
        let alloc = |size, usage| {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )
        };
        let mut dest = alloc(128, vk::BufferUsageFlags::TRANSFER_DST)?;
        dest.write_full(&[0x5c; 128])?;
        let mapped = dest.map_coherent()?;
        let dest = Arc::new(dest);
        let root = RootBacking {
            buffer: dest.handle(),
            base: 16,
            size: 96,
            generation: 1,
            lease: dest.clone(),
        };
        let mut cmds = FrameCommands::new(device, device.get_device_queue(0, 0), 0)?;
        let active = cmds.begin(0)?.context("fixture frame not active")?;
        let key = active.key();
        let command = active.command_buffer();
        let mut source: [u8; 0x44] = std::array::from_fn(|i| (3 * i + 7) as u8);
        let expected = source;
        {
            let mut retain = |lease| cmds.retain(key, lease);
            let mut rec = chokes::Recording {
                device,
                command,
                frame: key.generation(),
                key: Some(key),
                dynamic_rendering: false,
                retain: &mut retain,
            };
            record_cpu_buffer_copy_with(&root, 4, &source, &mut rec, |bytes| {
                let mut staging = alloc(bytes.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC)?;
                staging.write_full(bytes)?;
                Ok(super::super::BufferSlice {
                    buffer: staging.handle(),
                    offset: 0,
                    range: bytes.len() as u64,
                    lease: Arc::new(staging),
                })
            })?;
        }
        // The guest may recycle its CPU bytes before the command buffer is submitted.
        source.fill(0xee);
        std::hint::black_box(source);
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
        );
        let done = cmds.submit(key, vk::SubmitInfo::default())?;
        ensure!(
            cmds.wait_complete(done, u64::MAX)?,
            "copy fence did not retire"
        );
        let data = std::slice::from_raw_parts(mapped, 128);
        assert_eq!(&data[20..20 + 0x44], &expected);
        assert_eq!(&data[..20], &[0x5c; 20]);
        assert_eq!(&data[20 + 0x44..], &[0x5c; 40]);
    }
    assert_eq!(test_device::MESSAGES.load(Ordering::SeqCst), warnings);
    Ok(())
}
