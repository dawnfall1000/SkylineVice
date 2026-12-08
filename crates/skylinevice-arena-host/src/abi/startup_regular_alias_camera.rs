//! Native admission of the regular frame's alternate post-clear camera
//! activation at ELF `0113CCEE` (r54-q1). ELF VAs; PE RVA = VA + 0x10000.
//!
//! Stock (original ELF, `RenderRetailRegularCallback`):
//! ```text
//! 0113CCD9  mov  rdi, [0DCCA198]        ; camera-list alias (PublishRetailStartupCameraListAliases)
//! 0113CCE0  test rdi, rdi
//! 0113CCE3  je   0113CCF3
//! 0113CCE5  add  rdi, 10h               ; embedded CPU camera
//! 0113CCE9  mov  esi, 1
//! 0113CCEE  call 00136AE0               ; ActivateCameraForRendererWorker(camera, 1)
//! 0113CCF3  test r13b, r13b
//! ```
//! The native selected-attachment clear (cut `0113CB41`) rejoins at `0113CCD9`,
//! so this arm runs on every regular frame once `0196055C` publishes a list
//! entry whose vptr is `0A2EA158` into `0DCCA198` (r53w1-cold1:
//! `rdi=101bb788b0 rsi=1` on the frame thread). The same stock helper is
//! already called unpatched for the selected camera at `0113D1EE` on every
//! regular frame, later in this function.
//!
//! The helper's work on the admitted branch is CPU-only: it publishes TLS
//! `-0x20` (camera) and `-0xA40` (axis byte `+0x6CC`), and with the published
//! parameter callback `0655C590` at `0E3D03E0` computes the projection rows
//! (`0C036140`) and phase masks (`0C0369F0`). The legacy-context arm
//! (`TLS[-0x28] != 0`, `00136B91 -> 0013741A`) and the weak override at
//! `0A3E9CC8` (`00136B6A -> 001380C8`) are refused here. The selected camera
//! is re-activated at `0113D1EE` before the native composition
//! (`skylinevice_compose_regular_ui` / `skylinevice_record_regular_direct_primary`)
//! captures the parameters, so the alias activation never reaches a native
//! binding; its CPU effects stay on the stock objects.
//!
//! Inference (recorded, not yet witnessed): nothing between `0113CCF3` and
//! `0113D1EE` reads the native camera bindings. The next boot's
//! `SkylineVice regular alias camera` line plus the existing composition
//! check (`stock composition selected an unprepared camera`) confirm it.

use crate::{startup_frame_projection::RegularProjectionActivation, startup_guard_log::effect_bridge,
    startup_title_memory::regular_frame_admitted};
use anyhow::ensure;
use std::sync::atomic::{AtomicU64, Ordering};

const SHIFT: usize = 0x10000;
/// `0DCCA198`: camera-list alias published at `0196055C`.
static ALIAS_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RegularAliasCameraAliasElf"));
/// `0A2EA158`: vptr the publisher matches (`01960542 lea r8,[0A2EA158]`).
static ALIAS_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RegularAliasCameraAliasVtableElf"));
/// `0A3E9CC8`: weak override tested at `00136B5F`.
static WEAK_OVERRIDE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ArenaAttachGlobal1411"));

static ADMITTED: AtomicU64 = AtomicU64::new(0);

/// Preflight for the stock `call 00136AE0` at `0113CCEE`. True: the thunk
/// replays the original call and rejoins `0113CCF3`. False: focused UD2.
///
/// # Safety
/// `image` is the PE base, `tls` the title TLS block of the calling regular
/// frame thread (`gs:[58h][idx] + 0x1340`), `camera`/`mode` the stock RDI/ESI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_admit_regular_alias_camera(
    image: *const u8,
    tls: *const u8,
    camera: usize,
    mode: u32,
) -> bool {
    effect_bridge("regular alias camera", || {
        ensure!(!image.is_null() && !tls.is_null(), "missing image or TLS");
        let qword = |elf: usize| unsafe { image.add(SHIFT + elf).cast::<usize>().read_unaligned() };
        ensure!(mode == 1, "alias camera activation mode {mode} is not the stock 1");
        ensure!(unsafe { regular_frame_admitted(image) }, "alias camera outside an admitted regular frame");
        let alias = qword((*ALIAS_ELF));
        ensure!(alias != 0 && camera == alias + 0x10, "camera {camera:#x} is not the published list alias {alias:#x}+0x10");
        let vptr = unsafe { (alias as *const usize).read_unaligned() };
        // r125: the alias class is described, not required.
        if vptr != image as usize + SHIFT + (*ALIAS_VTABLE_ELF) {
            sv_core::startup_guard_log::observe_once("camera-list alias class", vptr as u64, || {
                format!("camera-list alias {alias:#x} vptr {vptr:#x} is not the mapped class; continues")
            });
        }
        ensure!(qword((*WEAK_OVERRIDE_ELF)) == 0, "camera activation weak override 0A3E9CC8 is published");
        ensure!(
            unsafe {
                tls.sub(0x28).cast::<usize>().read_unaligned() == 0
                    && tls.sub(0x144).read() == 0
                    && tls.sub(0x3f8).read() == 0
            },
            "alias camera activation has a legacy context or a nonzero camera selector"
        );
        // Same weak-override and parameter-publication gate as the selected
        // camera's retained activation; `None` means no parameter callback.
        let _ = unsafe { RegularProjectionActivation::prepare(image, tls) }?;
        if ADMITTED.fetch_add(1, Ordering::Relaxed) == 0 {
            let previous = unsafe { tls.sub(0x20).cast::<usize>().read_unaligned() };
            eprintln!(
                "SkylineVice regular alias camera {camera:#x} (list entry {alias:#x}, previous {previous:#x}): stock CPU activation admitted"
            );
        }
        Ok(())
    })
}
