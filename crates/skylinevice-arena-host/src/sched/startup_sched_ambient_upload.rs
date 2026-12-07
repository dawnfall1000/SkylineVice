//! Scheduler-owned bindings for the live ambient uniform.

use crate::startup_ambient_compute::capture_ambient_upload;
#[cfg(not(test))]
use crate::startup_ambient_compute::{
    ArmPrograms, ClassifyCameraOrigin, ClassifyTableWords, ComputePipe, classify_pipe,
};
#[cfg(not(test))]
use crate::startup_row189_rest::acquire;
#[cfg(not(test))]
use anyhow::{Context, Result, ensure};
#[cfg(not(test))]
use ash::{Device, vk};
#[cfg(not(test))]
use std::sync::Arc;

#[cfg(not(test))]
static AMBIENT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal2"));

/// Detour at ELF `03184B3A`. 0 = stock (arm off or A8 is stock), 1 = payload
/// captured, access bookkeeping and the upload call skipped (resume at
/// `03184C03`), 2 = focused stop.
///
/// # Safety
/// Called only from the installed thunk with the live image, the guest RBP of
/// `03180380` and guest TLS (title TLS block + 0x1340).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_live_upload(
    image: usize,
    frame: usize,
    tls: usize,
) -> u32 {
    #[cfg(not(test))]
    let has_owner = |image| acquire(image, (*AMBIENT_CELL)).is_some();
    #[cfg(test)]
    let has_owner = |_| true;
    unsafe { capture_ambient_upload(image, frame, tls, has_owner) }
}

/// Bind the existing live A8 owner, rather than allocate a second Vulkan
/// uniform for `D0B54A8`. The upload integration must provide the generation
/// it just published from the CPU record at 03184BFE, not the cold factory ID.
/// # Safety
/// Same contract as `classify_pipe`. The inputs must describe the same frame.
#[cfg(not(test))]
pub(crate) unsafe fn classify_pipe_from_row189(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    programs: &ArmPrograms<'_>,
    pass: u8,
    args: vk::DescriptorBufferInfo,
    list: vk::DescriptorBufferInfo,
    image: usize,
    upload_generation: u64,
    ambient_width: u32,
    camera: ClassifyCameraOrigin,
    table: ClassifyTableWords,
) -> Result<Arc<ComputePipe>> {
    let ambient = acquire(image, (*AMBIENT_CELL)).context("no ambient uniform D0B54A8 owner")?;
    ensure!(
        ambient.generation == upload_generation && ambient.binding().range == 0x120,
        "Classify ambient uniform is not the expected upload generation"
    );
    unsafe {
        classify_pipe(
            device,
            memory,
            programs,
            pass,
            args,
            list,
            ambient.backing,
            ambient_width,
            camera,
            table,
        )
    }
}
