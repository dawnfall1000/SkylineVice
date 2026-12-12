use anyhow::ensure;
use ash::vk;
use sv_core::startup_guard_log::{effect_bridge_result, observe_once};
use sv_frame::resource_access::{self, AccessState};

#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_frame_record_buffer::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_frame_records(
    image: *const u8,
    shell: *mut u8,
    mode: u32,
    rows: u32,
    stride: u32,
    source: *const u8,
) -> u32 {
    unsafe { sv_frame::startup_frame_record_buffer::prepare_startup_frame_records(image, shell, mode, rows, stride, source) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_write_startup_frame_records(
    image: *const u8,
    shell: *const u8,
    slot: u32,
    source: *const u8,
    bytes: usize,
) -> u32 {
    unsafe { sv_frame::startup_frame_record_buffer::write_startup_frame_records(image, shell, slot, source, bytes) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_frame_records_native(shell: usize) -> u32 {
    sv_frame::startup_frame_record_buffer::startup_frame_records_native(shell)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_frame_records(image: usize, shell: usize) -> u32 {
    sv_frame::startup_frame_record_buffer::retire_startup_frame_records(image, shell)
}

fn frame_record_barrier(buffer: vk::Buffer) -> vk::BufferMemoryBarrier2<'static> {
    let state = AccessState::order_only(vk::ImageLayout::UNDEFINED);
    vk::BufferMemoryBarrier2::default()
        .src_stage_mask(state.stage)
        .src_access_mask(state.access)
        .dst_stage_mask(state.stage)
        .dst_access_mask(state.access)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(buffer)
        .offset(0)
        .size(vk::WHOLE_SIZE)
}

/// Job 62, ELF 06F69FED. The stock graphics 0x81 declaration orders prior
/// accesses to the selected buffer. It neither consumes nor initializes bytes.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_declare_startup_frame_records(image: usize, shell: usize, slot: u32) -> u32 {
    effect_bridge_result("job 62 frame record declaration", || {
        let buffer = match startup_frame_record_order(image, shell, slot as usize)? {
            FrameRecordOrder::Foreign => return Ok(0),
            FrameRecordOrder::Unpopulated => {
                observe_once("frame record order before first write", u64::from(slot), || {
                    format!("06F69FED shell {shell:#x} slot {slot} populated=false recorded=false")
                });
                return Ok(1);
            }
            FrameRecordOrder::Populated(buffer) => buffer,
        };
        if !resource_access::declare_enabled() {
            observe_once("frame record order disabled", u64::from(slot), || {
                format!("06F69FED shell {shell:#x} slot {slot} populated=true recorded=false declarations disabled")
            });
            return Ok(1);
        }
        let recorded = crate::startup_resource_access_bridge::try_record(image, |rec| {
            let barriers = [frame_record_barrier(buffer.handle())];
            let dependency = vk::DependencyInfo::default().buffer_memory_barriers(&barriers);
            (rec.retain)(buffer.clone())?;
            // SAFETY: the active primary and its retained native slot share the title device.
            unsafe { rec.device.cmd_pipeline_barrier2(rec.command, &dependency) };
            observe_once("frame record order recorded", u64::from(slot), || {
                format!("06F69FED shell {shell:#x} slot {slot} populated=true recorded=true command {:?} frame {:?}", rec.command, rec.key)
            });
            Ok(())
        })?;
        ensure!(recorded, "06F69FED shell {shell:#x} slot {slot} populated=true without active native recording");
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn frame_record_barrier_orders_the_whole_selected_buffer_without_queue_transfer() {
        let buffer = vk::Buffer::from_raw(0x1234);
        let b = frame_record_barrier(buffer);
        let order = AccessState::order_only(vk::ImageLayout::UNDEFINED);
        assert_eq!((b.buffer, b.offset, b.size), (buffer, 0, vk::WHOLE_SIZE));
        assert_eq!((b.src_stage_mask, b.src_access_mask), (order.stage, order.access));
        assert_eq!((b.dst_stage_mask, b.dst_access_mask), (order.stage, order.access));
        assert_eq!(b.src_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
        assert_eq!(b.dst_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
    }
}
