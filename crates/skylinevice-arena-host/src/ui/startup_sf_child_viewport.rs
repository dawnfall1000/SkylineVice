//! Ordered child viewport ingress. The child rectangle, device rows and
//! incoming viewport matrix are different producers; never use root bounds
//! as a stand-in for the last writer of matrix rows +0x120/+0x130.
use anyhow::{Context, Result, ensure};

use super::{
    OrderedUiTarget, WORKER_CONTEXT, effect_bridge_result, ordered_ui_target,
};

type Rows = [[f32; 4]; 2];
const PE: usize = 0x10000;
static CHILD_RETURN: std::sync::LazyLock<usize> =
    std::sync::LazyLock::new(|| (sv_core::sym!("UiContextBuildChildViewportSite122") as usize) + PE);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Child {
    object: usize,
    dimensions: [i32; 2],
    rect: [i32; 4],
    flags: u32,
    /// `00514B69..00514E98`: a colour dword at `+0x10` of at least
    /// `0x01000000` and `[+0x3D] & 2 == 0` enter the solid surface fill
    /// `08D05150` (`startup_sf_surface_fill.rs`) after the viewport.
    fill: bool,
}

/// The stock integer viewport and its device transform, before composition
/// with the still-independent incoming viewport rows. No title pointer owns
/// this receipt and neither HAL context slot may be populated by it.
#[derive(Clone, Copy)]
#[allow(
    dead_code,
    reason = "the null-command draw still needs its reaching viewport and material state"
)]
struct Publication {
    target: OrderedUiTarget,
    child: Child,
    viewport: [f32; 6],
    device: Option<Rows>,
    /// Matrix `+160/+170`: written by the replaced mode-zero window at
    /// `00514898..005148E2` as `[[1,0,0,0],[0,1,0,0]]`.
    adjust: Rows,
    /// Matrix `+120/+130`, the last-reaching viewport rows; `None` unless a
    /// native owner proves their last writer (see [`last_view_rows`]).
    view: Option<Rows>,
    /// Matrix `+1E0/+1F0` as `00515048..0051516D` would compose them.
    clip: Option<Rows>,
}

const ADJUST_MODE_ZERO: Rows = [[1., 0., 0., 0.], [0., 1., 0., 0.]];
/// `0E7C1A30`: the runtime-initialized identity rows passed to `034668A0`
/// by the temporary-target begin `0050CB31..95`.
const IDENTITY_ROWS_RVA: usize = 0x0e7c_1a30 + PE;

/// `00515048..0051516D`: `out = device * (view * adjust)` for 2x4 affine
/// rows (column 2 unused, written zero at `+1E8/+1F8`). The FMA/rounding
/// order follows the stock instruction sequence.
pub(crate) fn compose(device: Rows, view: Rows, adjust: Rows) -> Rows {
    let [[v00, v01, _, v03], [v10, v11, _, v13]] = view;
    let [[a00, a01, _, a03], [a10, a11, _, a13]] = adjust;
    let [[d00, d01, _, d03], [d10, d11, _, d13]] = device;
    let c00 = a10.mul_add(v01, a00 * v00);
    let c11 = a11.mul_add(v11, a01 * v10);
    let c10 = a10.mul_add(v11, a00 * v10);
    let c01 = a11.mul_add(v01, a01 * v00);
    let t0 = a13.mul_add(v01, a03.mul_add(v00, v03));
    let t1 = v11.mul_add(a13, v10.mul_add(a03, v13));
    [
        [
            d00.mul_add(c00, d01 * c10),
            d01.mul_add(c11, d00 * c01),
            0.,
            d00.mul_add(t0, t1.mul_add(d01, d03)),
        ],
        [
            d10.mul_add(c00, d11 * c10),
            d11.mul_add(c11, d10 * c01),
            0.,
            d11.mul_add(t1, d10.mul_add(t0, d13)),
        ],
    ]
}

/// Last writer of matrix `+120/+130` before `00514B52`, statically:
///
/// * `0050CB95 -> 034668A0(matrix, 0E7C1A30)` in the temporary-target begin
///   (flag 8 of `0050C0F0`) sets the identity rows; its native owner is the
///   12c temp begin, so an active temporary target implies these rows.
/// * `00510D00` pops (`00510F24..00510FA2`, callers `00513609`, `0051373D`,
///   `01A1E30D`, `08CF7B4D`) restore rows saved by a later `0050C0F0` push,
///   i.e. identity again while the enclosing temporary scope is active.
/// * `00514F10` (`00515006..5028` / `00515359`) re-sets the rows to themselves.
///
/// Outside a temporary target the base rows come from the matrix object's
/// constructor or a HAL `+278 -> 034668A0` call that no static edge reaches;
/// nothing native owns them, so they stay unresolved. Indirect `+278`/`+50`
/// writers are not excluded statically (inference).
unsafe fn last_view_rows(image: usize, temp_active: bool) -> Result<Option<Rows>> {
    if !temp_active {
        return Ok(None);
    }
    let rows: Rows = unsafe { read(image + IDENTITY_ROWS_RVA) };
    ensure!(
        rows.iter().flatten().all(|v| v.is_finite()),
        "identity rows at 0E7C1A30 are not initialized"
    );
    Ok(Some(rows))
}

pub(super) struct State {
    target: OrderedUiTarget,
    producer: usize,
    child: Child,
    published: Option<Publication>,
    pending_tail: Option<[f32; 6]>,
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

impl Child {
    unsafe fn inspect(object: usize, hal: usize) -> Result<Self> {
        ensure!(object != 0, "missing ordered child viewport record");
        let flags: u32 = unsafe { read(object + 0x3c) };
        let dimensions: [i32; 2] = unsafe { read(object + 0x14) };
        let rect: [i32; 4] = unsafe { read(object + 0x1c) };
        let [x, y, w, h] = rect;
        // 0051486D and 00514A3E: orientation-zero and no secondary clip.
        // In that arm 005149E6..00514A68 performs an identity transform
        // followed by ceil. Require exact float conversion of both ends and
        // their positive difference; do not broaden to rounding/overflow.
        let exact = |n: i32| (-0x0100_0000..=0x0100_0000).contains(&n);
        ensure!(
            flags & 0x34 == 0
                && dimensions.iter().all(|&n| n > 0 && exact(n))
                && rect.into_iter().all(exact)
                && w > 0
                && h > 0
                && exact(x + w)
                && exact(y + h),
            "unserved ordered child orientation, scissor or coordinate domain"
        );
        // Do not change the active temporary-target or extra callback path.
        ensure!(
            unsafe { read::<u8>(object + 0x40) } != 1
                || unsafe { read::<u8>(hal + 0x5a) } & 0x40 != 0,
            "ordered child changes the active target at 00514DDD"
        );
        // 00514B69: colours below 0x01000000 return at 00514B76. Otherwise
        // 00514E98 skips the fill only for bit 1 of `[+0x3D]`; the call that
        // remains is served by the surface fill owner, never by stock.
        let fill = unsafe { read::<u32>(object + 0x10) } >= 0x0100_0000
            && unsafe { read::<u8>(object + 0x3d) } & 2 == 0;
        Ok(Self {
            object,
            dimensions,
            rect,
            flags,
            fill,
        })
    }

    /// Stack operands consumed by 00514A74..AA4 in the original writer.
    unsafe fn prepare(self, rbp: usize) {
        unsafe {
            ((rbp - 0x60) as *mut [i32; 2]).write_unaligned(self.dimensions);
            ((rbp - 0x58) as *mut [i32; 4]).write_unaligned(self.rect);
            ((rbp - 0x48) as *mut [i32; 4]).write_unaligned([0; 4]);
            ((rbp - 0x38) as *mut u32).write_unaligned(self.flags);
        }
    }

    unsafe fn publish(self, target: OrderedUiTarget, hal: usize) -> Result<Publication> {
        let [x, y, w, h] = self.rect;
        let [width, height] = self.dimensions;
        let (lo, hi) = (
            [x.max(0), y.max(0)],
            [(x + w).min(width), (y + h).min(height)],
        );
        let flags: u32 = unsafe { read(hal + 0x5c) };
        // 00514FB3 tests bit 24 of the dword at HAL+58 (not +5C).
        let flip_y = unsafe { read::<u32>(hal + 0x58) } & 0x0100_0000 != 0;
        // 00514AB2..E4 use strict rejection; touching an edge still sets bit
        // 0x20 in stock, but its zero divisor has no native affine recipe.
        let enabled = x + w >= 0 && y + h >= 0 && x <= width && y <= height;
        let bounds = if enabled {
            [lo[0], lo[1], hi[0], hi[1]]
        } else {
            [0; 4]
        };
        ensure!(
            enabled == (flags & 0x20 != 0)
                && unsafe { read::<[i32; 6]>(hal + 0x1164) } == [width, height, x, y, w, h]
                && unsafe { read::<[f32; 4]>(hal + 0x1190) }.map(f32::to_bits)
                    == bounds.map(|n| (n as f32).to_bits()),
            "stock ordered child viewport publication changed"
        );
        let device = if enabled {
            ensure!(
                hi[0] > lo[0] && hi[1] > lo[1],
                "degenerate ordered child device rectangle"
            );
            // 00514F34..00514FF0, including the inverse HAL bit-24 table index
            // (09C96688 = [2, -2], 09C95290 = [-1, 1]).
            let sy = if flip_y {
                2.0_f32
            } else {
                -2.0_f32
            };
            let dx = 2.0_f32 / (hi[0] - lo[0]) as f32;
            let dy = sy / (hi[1] - lo[1]) as f32;
            Some([
                [dx, 0., 0., (-dx).mul_add((lo[0] - x) as f32, -1.)],
                [0., dy, 0., (-dy).mul_add((lo[1] - y) as f32, -sy * 0.5)],
            ])
        } else {
            None
        };
        // 005151EB..F8 clamp the extent to at least 1 (pmaxsd with 09C7C770),
        // including the disabled 00515366 zero origin/extent: [0, 0, 1, 1].
        let [vx, vy, vw, vh] = if !enabled {
            [0, 0, 1, 1]
        } else if flags & 0x10 != 0 {
            [x, y, w.max(1), h.max(1)]
        } else {
            [lo[0], lo[1], (hi[0] - lo[0]).max(1), (hi[1] - lo[1]).max(1)]
        };
        let viewport = [vx as f32, vy as f32, vw as f32, vh as f32, 0., 1.];
        Ok(Publication {
            target,
            child: self,
            viewport,
            device,
            adjust: ADJUST_MODE_ZERO,
            view: None,
            clip: None,
        })
    }
}

/// Published child viewport inputs of one admitted fill (`08D05150`).
#[derive(Clone, Copy)]
pub(super) struct FillInputs {
    pub target: OrderedUiTarget,
    /// Origin x/y, size w/h, depth range of the stock viewport commit.
    pub viewport: [f32; 6],
    /// Matrix `+1E0/+1F0` as `00515048..0051516D` composes them.
    pub clip: Rows,
    /// The record's colour dword (`[+0x10]`, ARGB little endian).
    pub colour: u32,
    /// The record's fill extent (`[+0x24]`, `[+0x28]`): the rectangle is
    /// `[0, 0, w, h]` (`00514EB3..C1`).
    pub extent: [i32; 2],
}

impl State {
    /// The fill inputs of the child whose producer frame is `rbp`. Refuses
    /// unless the child asked for the fill and its clip rows are native.
    pub(super) fn fill_inputs(&self, rbp: usize, hal: usize) -> Result<FillInputs> {
        ensure!(
            self.producer == rbp && self.child.fill,
            "ordered child viewport has no surface fill"
        );
        let published = self
            .published
            .as_ref()
            .context("surface fill before the child viewport publication")?;
        ensure!(
            published.target == self.target && self.target.renderer().get() == hal,
            "surface fill target changed"
        );
        let clip = published
            .clip
            .context("surface fill clip rows have no native producer (temporary target inactive)")?;
        ensure!(
            published.device.is_some(),
            "surface fill in a degenerate child viewport"
        );
        let object = self.child.object;
        Ok(FillInputs {
            target: self.target,
            viewport: published.viewport,
            clip,
            colour: unsafe { read(object + 0x10) },
            extent: unsafe { read(object + 0x24) },
        })
    }

    pub(super) fn child_object(&self) -> usize {
        self.child.object
    }
}

/// r78: the native child viewport publication `[x, y, w, h, min, max]` of the
/// admitted ordered parent (the viewport the stock `00514F10` stores at
/// `ctx+121E8`, bit-checked at `00515217`).
pub(crate) fn published_viewport(image: usize, parent: usize) -> Result<[f32; 6]> {
    let target = ordered_ui_target(image, parent)?;
    WORKER_CONTEXT.with_borrow(|context| {
        let ui = context
            .first_frame
            .as_ref()
            .and_then(|frame| frame.regular_ui.as_ref())
            .context("missing ordered UI state")?;
        ui.ordered_content.require_scope(image, parent)?;
        if let Some((owner, stock)) = ui.ordered_content.bound_viewport {
            if owner == target {
                return Ok(stock);
            }
        }
        let state = ui.ordered_content.child_viewport.as_ref().filter(|s| s.target == target)
            .context("ordered draw without a viewport for its bound target")?;
        Ok(state.published.as_ref().context("ordered draw before the child viewport publication")?.viewport)
    })
}

fn publish_tail<T>(
    slot: &mut Option<(T, [f32; 6])>,
    target: T,
    stock: [f32; 6],
    expected: Option<[f32; 6]>,
    observe: impl FnOnce([f32; 6], [f32; 6]),
) {
    if let Some(expected) = expected {
        if stock.map(f32::to_bits) != expected.map(f32::to_bits) {
            observe(stock, expected);
        }
    }
    *slot = Some((target, stock));
}

fn viewport_tail(image: usize, hal: usize, caller_frame: usize, tail: usize) -> Result<u32> {
    ensure!(tail != 0, "missing 00514F10 frame");
    let scope = WORKER_CONTEXT.with_borrow(|cx| {
        cx.first_frame.as_ref().and_then(|frame| frame.regular_ui.as_ref())
            .and_then(|ui| ui.ordered_content.scope_for_restore())
            .filter(|s| s.image == image && s.receiver.get() == hal)
    }).context("00515217: no open native Scaleform target scope for HAL")?;
    let target = ordered_ui_target(image, scope.child_rbp)?;
    let rect: [f32; 4] = unsafe { read(tail - 0x30) };
    let depth: [f32; 2] = unsafe { read(tail - 0x20) };
    let stock = [rect[0], rect[1], rect[2], rect[3], depth[0], depth[1]];
    WORKER_CONTEXT.with_borrow_mut(|cx| -> Result<()> {
        let content = &mut cx.first_frame.as_mut().and_then(|frame| frame.regular_ui.as_mut())
            .context("00515217: native Scaleform recording ended")?.ordered_content;
        let expected = content.child_viewport.as_mut()
            .filter(|s| s.producer == caller_frame && s.target == target)
            .and_then(|s| s.pending_tail.take());
        publish_tail(&mut content.bound_viewport, target, stock, expected, |stock, expected| {
            sv_core::startup_guard_log::observe_once("ordered Scaleform viewport differs from child publication", 0x0051_5217, || {
                format!("HAL {hal:#x}: stock {stock:?}, child {expected:?}; using stock viewport")
            });
        });
        Ok(())
    })?;
    Ok(1)
}

/// Op 2 owns the shared console viewport tail. Ops 0/1 are called only at the two checked windows in 00514670, after stock begin
/// succeeded. Stock failure at 00514755/00514C80 and all other callers are
/// outside this bridge. Op 0 supplies local integer inputs to the stock
/// writer; op 1 publishes only after that writer has run.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_sf_child_viewport(
    image: usize,
    hal: usize,
    child: usize,
    rbp: usize,
    op: u32,
    tail: usize,
) -> u32 {
    effect_bridge_result("ordered Scaleform viewport", || {
        if op == 2 {
            return viewport_tail(image, hal, rbp, tail);
        }
        ensure!(
            image != 0 && hal != 0 && rbp != 0,
            "missing ordered child identity"
        );
        let parent: usize = unsafe { read(rbp) };
        ensure!(
            parent != 0
                && unsafe { read::<usize>(rbp + 8) } == image + *CHILD_RETURN
                && super::is_ordered_parent(image, parent)
                && unsafe { read::<usize>(rbp - 0x70) } == child
                && unsafe { read::<usize>(hal + 0x9ba0) } == 0,
            "ordered child viewport has another parent, owner or context"
        );
        // r125: HAL class identity is described, not required.
        let vt: usize = unsafe { read(hal) };
        if vt == 0
            || unsafe { read::<usize>(vt + 0x118) } != image + PE + (sv_core::sym!("UiContextAdmitNoWorkDrawSite124") as usize)
            || unsafe { read::<usize>(vt + 0x270) } != image + PE + 0x08ee_9590
            || unsafe { read::<usize>(vt + 0x278) } != image + PE + 0x08cf_7bb0
        {
            sv_core::startup_guard_log::observe_once("ordered child viewport HAL methods", vt as u64, || {
                format!("HAL {hal:#x} vtable {vt:#x}: +118/+270/+278 differ from the mapped methods; continues")
            });
        }
        let target = ordered_ui_target(image, parent)?;
        ensure!(
            target.renderer().get() == hal,
            "foreign ordered child renderer"
        );
        let source = unsafe { Child::inspect(child, hal)? };
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context
                .first_frame
                .as_mut()
                .context("missing ordered child frame")?;
            let ui = frame
                .regular_ui
                .as_mut()
                .context("missing ordered child UI")?;
            ensure!(
                frame
                    .commands
                    .active()
                    .is_some_and(|active| active.key() == target.frame()),
                "ordered child frame changed"
            );
            let content = &mut ui.ordered_content;
            content.require_scope(image, parent)?;
            match op {
                0 => {
                    unsafe { source.prepare(rbp) };
                    content.bound_viewport = None;
                    content.child_viewport = Some(State {
                        target,
                        producer: rbp,
                        child: source,
                        published: None,
                        pending_tail: None,
                    });
                }
                1 => {
                    let mut state = content
                        .child_viewport
                        .take()
                        .context("missing child viewport inputs")?;
                    ensure!(
                        state.target == target
                            && state.producer == rbp
                            && state.child == source
                            && state.published.is_none(),
                        "ordered child changed before publication"
                    );
                    let mut published = unsafe { source.publish(target, hal)? };
                    published.view = unsafe { last_view_rows(image, content.temps.is_active())? };
                    published.clip = published
                        .device
                        .zip(published.view)
                        .map(|(device, view)| compose(device, view, published.adjust));
                    state.pending_tail = Some(published.viewport);
                    state.published = Some(published);
                    content.child_viewport = Some(state);
                }

                _ => anyhow::bail!("unknown ordered child viewport operation {op}"),
            }
            Ok(1)
        })
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_viewport_tail_publishes_without_child() {
        let stock = [3., 6., 800., 480., 0.125, 0.875];
        let mut slot = None;
        publish_tail(&mut slot, 13, stock, None, |_, _| panic!("no child to compare"));
        assert_eq!(slot, Some((13, stock)));
    }

    #[test]
    fn shared_viewport_tail_child_mismatch_does_not_refuse() {
        let stock = [13., 7., 192., 106., 0., 1.];
        let child = [0., 0., 192., 106., 0., 1.];
        let mut slot = Some((11, child));
        let mut diagnostic = None;
        publish_tail(&mut slot, 13, stock, Some(child), |a, b| diagnostic = Some((a, b)));
        assert_eq!(diagnostic, Some((stock, child)));
        assert_eq!(slot, Some((13, stock)));
    }

    #[test]
    fn compose_identity_view_keeps_device_rows() {
        let device = [[0.25, 0., 0., -1.5], [0., -0.125, 0., 1.25]];
        let identity = [[1., 0., 0., 0.], [0., 1., 0., 0.]];
        let out = compose(device, identity, ADJUST_MODE_ZERO);
        assert_eq!(out.map(|r| r.map(f32::to_bits)), device.map(|r| r.map(f32::to_bits)));
    }

    #[test]
    fn compose_is_device_after_view_after_adjust() {
        let device = [[0.5, 0.25, 0., -1.], [0.125, -0.75, 0., 1.]];
        let view = [[2., 0.5, 0., 10.], [-0.25, 3., 0., -4.]];
        let adjust = [[1.5, -0.5, 0., 2.], [0.25, 0.75, 0., -3.]];
        let mul = |l: Rows, r: Rows| -> Rows {
            std::array::from_fn(|i| {
                [
                    l[i][0] * r[0][0] + l[i][1] * r[1][0],
                    l[i][0] * r[0][1] + l[i][1] * r[1][1],
                    0.,
                    l[i][0] * r[0][3] + l[i][1] * r[1][3] + l[i][3],
                ]
            })
        };
        let want = mul(device, mul(view, adjust));
        let got = compose(device, view, adjust);
        for (w, g) in want.iter().flatten().zip(got.iter().flatten()) {
            assert!((w - g).abs() <= 1e-5 * w.abs().max(1.), "{want:?} vs {got:?}");
        }
    }
}
