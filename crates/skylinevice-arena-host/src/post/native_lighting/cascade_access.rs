//! 08212500 uses the same three stock CPU resource enumerators on both arms.
//! 08212660 is their shared callback. The async arm also consumes a producer ticket.
use super::title::{Addr, PE_BIAS, TitleRead};
use crate::native_mainview::services;
use anyhow::{Context, Result, ensure};
use sv_prim::startup_resource_access::{self as access, Declared, Sink};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    Direct,
    Ticket(u64),
}

fn select(title: &dyn TitleRead, tls: usize) -> Result<Route> {
    let byte = |va| title.u8(Addr::Global(va));
    if byte(0x0CDC_79E0)? != 1 {
        return Ok(Route::Direct);
    }
    let thread = title.u8(Addr::Ptr(
        tls.checked_sub(0xf0).context("cascade TLS")? as u64
    ))?;
    let queued = if thread & 6 != 0 {
        byte(0x0BF6_DD24)? & 4 != 0
    } else {
        byte(0x0BF6_DD20)? & 4 != 0 && byte(0x0E7B_BB11)? != 0
    };
    if !queued {
        return Ok(Route::Direct);
    }
    let owner = title.u64(Addr::Global(0x0CDC_79D0))?;
    ensure!(owner != 0, "missing cascade ticket owner");
    Ok(Route::Ticket(title.u64(Addr::Ptr(
        owner.checked_add(8).context("cascade ticket address")?,
    ))?))
}

#[derive(Debug)]
struct Input {
    key: usize,
    range: u64,
    code: u16,
    flag: u8,
}

type Visit = unsafe extern "sysv64" fn(*mut Vec<Input>, usize, u64, u16, u8);
#[repr(C)]
struct Visitor {
    data: *mut Vec<Input>,
    visit: Visit,
    copy: usize,
    destroy: usize,
}

unsafe extern "sysv64" fn collect(
    data: *mut Vec<Input>,
    key: usize,
    range: u64,
    code: u16,
    flag: u8,
) {
    // SAFETY: the title walks synchronously and never retains these stack callbacks.
    unsafe { &mut *data }.push(Input {
        key,
        range,
        code,
        flag,
    });
}

fn enumerate(image: usize) -> (Vec<Input>, Vec<Input>) {
    let mut inputs = Vec::new();
    let mut pairs = Vec::new();
    let make = |data: &mut Vec<Input>| Visitor {
        data,
        visit: collect,
        copy: 0,
        destroy: 0,
    };
    let mut visitors = [make(&mut inputs), make(&mut pairs)];
    let base = image + PE_BIAS;
    let root = base + 0x0CDC_68D0;
    // SAFETY: 08212660 calls 0021A680, 001FD130 and 001FD620 in order.
    // These consume only the data and invocation fields of borrowed visitors.
    // The title retains responsibility for TLS rotation, nested selectors and ranges.
    unsafe {
        let walk: unsafe extern "sysv64" fn(*const usize, *mut Visitor) =
            std::mem::transmute(base + 0x0821_2660);
        walk(&root, visitors.as_mut_ptr());
    }
    (inputs, pairs)
}

// 08212225..22D8 publishes the queued pair only after both final
// dispatches. Native leases track all bound inputs and outputs. Preserve
// the title enumeration for any additional paired resources.
pub(super) fn publish(title: &dyn TitleRead) -> Result<()> {
    let env = services::job_env()?;
    let owner = usize::try_from(title.u64(Addr::Global(0x0CDC_79D0))?)?;
    let (inputs, pairs) = enumerate(env.image);
    ensure!(
        pairs.is_empty(),
        "unresolved particle producer pairs {pairs:x?}"
    );
    services::with_job_recording(&mut |rec| {
        crate::startup_mode_two_particles::publish(env.image, owner, rec)?;
        super::log_once("particle-signal", || {
            format!(
                "job82 recorded particle marker {:?} inputs={}",
                rec.key,
                inputs.len()
            )
        });
        Ok(())
    })
}

pub(super) fn record(title: &dyn TitleRead) -> Result<()> {
    let env = services::job_env()?;
    let route = select(title, env.tls)?;
    let (inputs, pairs) = enumerate(env.image);
    let limit = title.u32(Addr::Global(0x0E7B_BC50))? as u16;
    let mut failures = Vec::new();
    let mut accepted = 0;
    let mut filtered = 0;
    let mut counts = std::collections::BTreeMap::new();
    for input in &inputs {
        let Input {
            key,
            range,
            code,
            flag,
        } = *input;
        *counts.entry((code, flag)).or_insert(0usize) += 1;
        if key == 0 {
            filtered += 1;
            continue;
        }
        let mut id = [0; 2];
        title.bytes(
            Addr::Ptr(key.checked_add(0x12).context("cascade resource id")? as u64),
            &mut id,
        )?;
        if u16::from_le_bytes(id).wrapping_sub(1) >= limit {
            filtered += 1;
            continue;
        }
        if matches!(route, Route::Ticket(_)) {
            continue;
        }
        // 00123540 sets bit seven and uses the compute lane only for kind 5.
        let lane = u8::from(code & 31 == 5);
        let result = services::with_job_recording(&mut |rec| {
            // SAFETY: the current title walk supplied a registered resource record.
            let outcome = unsafe {
                access::declare_engine(
                    env.image,
                    Sink::Record(rec),
                    lane,
                    lane,
                    key,
                    range,
                    u32::from(code | 0x80),
                )
            }?;
            ensure!(
                !matches!(outcome, Declared::Ignored(_)),
                "unresolved {outcome:?}"
            );
            Ok(())
        });
        match result {
            Ok(()) => accepted += 1,
            Err(e) => failures.push(format!("{input:x?} {e:#}")),
        }
    }
    let status = || {
        format!(
            "08212500 {route:#x?} inputs={counts:?} accepted={accepted} filtered={filtered} pairs={pairs:x?} failures={failures:?}"
        )
    };
    if let Route::Ticket(ticket) = route {
        ensure!(
            ticket == 0 && pairs.is_empty(),
            "unresolved particle dependencies {}",
            status()
        );
        let owner = usize::try_from(title.u64(Addr::Global(0x0CDC_79D0))?)?;
        services::with_job_recording(&mut |rec| {
            crate::startup_mode_two_particles::require(env.image, owner, rec)?;
            use ash::vk;
            // FrameSegments records both jobs on one primary. The marker
            // proves ordering, this barrier makes their writes visible.
            let barrier = [vk::MemoryBarrier2::default()
                .src_stage_mask(
                    vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::TRANSFER,
                )
                .src_access_mask(
                    vk::AccessFlags2::SHADER_STORAGE_WRITE | vk::AccessFlags2::TRANSFER_WRITE,
                )
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
            // SAFETY: require matched this active primary before rendering.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(&barrier),
                )
            };
            Ok(())
        })?;
    }
    ensure!(
        pairs.is_empty() && failures.is_empty(),
        "{} requires remaining cascade dependencies",
        status()
    );
    super::log_once("cascade-declarations", status);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    #[test]
    fn thread_selects_ticket_bank() -> Result<()> {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Global(0x0CDC_79E0), 1);
        t.put_u64(Addr::Global(0x0CDC_79D0), 0x2000);
        t.put_u64(Addr::Ptr(0x2008), 0x3300);
        t.put_u8(Addr::Ptr(0xf10), 2);
        t.put_u8(Addr::Global(0x0BF6_DD24), 4);
        assert_eq!(select(&t, 0x1000)?, Route::Ticket(0x3300));
        t.put_u8(Addr::Ptr(0xf10), 0);
        t.put_u8(Addr::Global(0x0BF6_DD20), 4);
        t.put_u8(Addr::Global(0x0E7B_BB11), 0);
        assert_eq!(select(&t, 0x1000)?, Route::Direct);
        t.put_u8(Addr::Global(0x0E7B_BB11), 1);
        assert_eq!(select(&t, 0x1000)?, Route::Ticket(0x3300));
        Ok(())
    }

    #[test]
    fn disabled_never_reads_tls_or_ticket() -> Result<()> {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Global(0x0CDC_79E0), 0);
        assert_eq!(select(&t, 0)?, Route::Direct);
        Ok(())
    }
}
