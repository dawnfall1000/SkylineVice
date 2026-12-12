//! Four stock S1 entry cuts. The installer replaces legacy RDI with image
//! base; the other arguments retain their SysV register positions.

use anyhow::{Result, ensure};
use sv_frame::resource_access as ra;
use sv_prim::startup_resource_access as access;

/// Both ingress routes record into the active primary. The caller handles
/// the declaration gate and decides whether absence of a recording is legal.
pub(crate) fn try_record(image: usize, mut work: impl FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
    if let Ok(env) = crate::native_mainview::services::job_env() {
        ensure!(env.image == image, "resource access crossed native job images");
        crate::native_mainview::services::try_job_resource_access_recording(&mut work)
    } else {
        crate::startup_output::try_resource_access_recording(image, &mut work)
    }
}

fn record(image: usize, entry: u64, work: impl FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> u32 {
    if !ra::declare_enabled() {
        return 0;
    }
    let run = || try_record(image, work);
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(true)) => 0,
        Ok(Ok(false)) => {
            sv_core::startup_guard_log::observe_once("resource access without native recording", entry, || {
                format!("resource-access entry {entry:08X} has no active native recording")
            });
            0
        }
        Ok(Err(error)) => {
            eprintln!("SkylineVice resource-access entry {entry:08X}: {error:#}");
            2
        }
        Err(_) => {
            eprintln!("SkylineVice resource-access entry {entry:08X} panicked");
            2
        }
    }
}

/// # Safety
/// Backing is null or a readable stock resource record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_declare_resource_access(image: usize, pipe: u8, backing: usize, packed: u64, raw: u32) -> u32 {
    record(image, 0x0023_F890, |rec| {
        unsafe { access::declare_engine(image, access::Sink::Record(rec), pipe, pipe, backing, packed, raw) }?;
        Ok(())
    })
}

/// # Safety
/// Backing is null or a readable stock resource record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_project_resource_access(image: usize, pipe: u8, backing: usize, packed: u64, raw: u16) -> u32 {
    record(image, 0x0024_0C50, |rec| {
        let op = ra::decode_projection(raw, pipe)?;
        unsafe { access::project_engine(image, rec, backing, packed, op) }?;
        Ok(())
    })
}

/// # Safety
/// Backing is null or a readable stock resource record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_project_resource_visitor(image: usize, backing: usize, packed: u64, code: u16, flag: u8) -> u32 {
    record(image, 0x001F_DB60, |rec| {
        let op = ra::decode_projection_visitor(code, flag)?;
        unsafe { access::project_engine(image, rec, backing, packed, op) }?;
        Ok(())
    })
}

/// # Safety
/// Backing is null or a readable stock resource record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_declare_resource_visitor(image: usize, backing: usize, packed: u64, code: u16, flag: u8) -> u32 {
    record(image, 0x0022_0730, |rec| {
        unsafe { access::declare_visitor_engine(image, rec, backing, packed, code, flag) }?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_access_without_recording_does_not_run_decode() {
        let check = || record(0x1000, 0x0024_0C50, |_| panic!("called without active recording"));
        assert_eq!(check(), 0);
        let env = crate::native_mainview::services::JobEnv { image: 0x1000, tls: 0 };
        assert_eq!(crate::native_mainview::services::with_job_env(env, check), 0);
    }
}
