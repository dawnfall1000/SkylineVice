//! Scoped native inputs for geometry submission, installed by a Rust producer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
#[cfg(test)]
use ash::vk;
use sv_prim::native_raster::{
    DrawCall, DrawSpec, RasterPipeline,
    record::{Scope, record},
};

use super::draw_ops::{GeomOp, IndexSource};
use super::prim_table::Expansion;
use crate::startup_reader_chokes;

pub(crate) struct SubmissionState {
    /// Namespace shared with the existing recording and image tracker.
    pub(crate) image_key: usize,
    pub(crate) pipeline: Arc<RasterPipeline>,
    /// The geometry op replaces `call`; all other fields come from the native owner.
    pub(crate) template: DrawSpec,
    pub(crate) scope: Scope,
    /// Exact source admitted by this native producer; never substitute quad/bound indices.
    pub(crate) index_source: Option<IndexSource>,
    pub(crate) expansion: Expansion,
}

struct Active {
    state: SubmissionState,
    recorded: Cell<bool>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<Active>>> = const { RefCell::new(None) };
}

struct Restore(Option<Rc<Active>>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.with(|slot| drop(slot.replace(self.0.take())));
    }
}

/// Install typed state for calls made by `work` on this thread. Nesting and
/// unwinding restore the previous state. No producer is installed implicitly.
/// Each successful call opens its own scope. Explicit clears apply only to the
/// first successful draw; subsequent draws load and preserve those attachments.
///
/// # Safety
/// The producer must uphold the native recorder's safety contract for every
/// call made by `work`, including the actual pipeline formats, an active
/// recording outside any render scope, and the indexed vertex fetch range.
/// For a quad expansion the template must hold the native quad index slice;
/// for a rectangle expansion the pipeline and inputs must implement that
/// expansion. No shader, index source or attachment is inferred here.
pub(crate) unsafe fn with_submission<T>(state: SubmissionState, work: impl FnOnce() -> T) -> T {
    let active = Rc::new(Active {
        state,
        recorded: Cell::new(false),
    });
    let _restore = Restore(CURRENT.with(|slot| slot.replace(Some(active))));
    work()
}

fn draw_call(
    op: &GeomOp,
    index_source: Option<IndexSource>,
    expansion: Expansion,
) -> Result<DrawCall> {
    match *op {
        GeomOp::Draw {
            expansion: actual, ..
        } => {
            ensure!(
                actual != Expansion::QuadList,
                "QuadList must use its native indexed expansion"
            );
            ensure!(
                actual == expansion,
                "draw expansion {actual:?} does not match native pipeline {expansion:?}"
            );
        }
        GeomOp::DrawIndexed { index, .. } => {
            ensure!(
                index_source == Some(index),
                "index source {index:?} does not match installed native source {index_source:?}"
            );
        }
        _ => {}
    }
    Ok(match *op {
        GeomOp::Draw {
            vertex_count,
            instance_count,
            first_vertex,
            ..
        } => DrawCall::Auto {
            vertex_count,
            first_vertex,
            instances: instance_count,
        },
        GeomOp::DrawIndexed {
            index_count,
            instance_count,
            first_index,
            vertex_offset,
            ..
        } => DrawCall::Indexed {
            index_count,
            first_index,
            vertex_offset,
            instances: instance_count,
        },
        GeomOp::DirectIndexAuto { .. } => bail!("DirectIndexAuto requires a native mesh recorder"),
        GeomOp::DrawIndirect { .. } => {
            bail!("DrawIndirect is not supported by native raster submission")
        }
        GeomOp::DrawIndexedIndirect { .. } => {
            bail!("DrawIndexedIndirect is not supported by native raster submission")
        }
        GeomOp::Dispatch { .. } => bail!("Dispatch requires a native compute recorder"),
        GeomOp::DispatchIndirect { .. } => {
            bail!("DispatchIndirect requires a native compute recorder")
        }
    })
}

/// `Ok(false)` means no typed owner installed state. Unsupported operations and
/// recording failures under an installed owner are errors, never successes.
pub(crate) fn try_submit(op: &GeomOp) -> Result<bool> {
    let Some(active) = CURRENT.with(|slot| slot.borrow().clone()) else {
        return Ok(false);
    };
    let state = &active.state;
    let call = draw_call(op, state.index_source, state.expansion)?;
    let mut spec = state.template.clone();
    spec.call = call;
    let draw = state
        .pipeline
        .prepare(spec)
        .context("prepare native raster draw")?;
    let scope = scope_for_draw(&state.scope, active.recorded.get());
    let mut recorded = false;
    startup_reader_chokes::with_recording(state.image_key, &mut |rec| {
        // SAFETY: the owner that installed the typed state guarantees scope,
        // pipeline formats, valid resource leases and the draw's vertex range.
        unsafe {
            record(
                rec,
                state.image_key,
                &draw,
                &scope,
                state.pipeline.color_formats(),
                state.pipeline.depth_format(),
            )
        }
        .context("record native raster draw")?;
        recorded = true;
        Ok(())
    })?;
    ensure!(recorded, "native recorder did not record the draw");
    active.recorded.set(true);
    Ok(true)
}

fn scope_for_draw(initial: &Scope, recorded: bool) -> Scope {
    let mut scope = initial.clone();
    if recorded {
        for color in scope.colors.iter_mut().flatten() {
            color.load = sv_prim::native_raster::record::Load::Load;
        }
        if let Some(depth) = &mut scope.depth {
            depth.load = sv_prim::native_raster::record::Load::Load;
        }
    }
    scope
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::draw_ops::{ArgsRef, IndexSource};
    use crate::native_geometry::prim_table::Expansion;

    #[test]
    fn maps_direct_draw_arguments_without_rewriting_offsets_or_counts() {
        let op = GeomOp::Draw {
            vertex_count: 7,
            instance_count: 2,
            first_vertex: 4,
            expansion: Expansion::None,
        };
        assert!(matches!(
            draw_call(&op, Some(IndexSource::Bound), Expansion::None).unwrap(),
            DrawCall::Auto {
                vertex_count: 7,
                first_vertex: 4,
                instances: 2
            }
        ));
        assert!(!try_submit(&op).unwrap());
        let op = GeomOp::DrawIndexed {
            index_count: 9,
            instance_count: 3,
            first_index: 5,
            vertex_offset: -2,
            index: IndexSource::Bound,
        };
        assert!(matches!(
            draw_call(&op, Some(IndexSource::Bound), Expansion::None).unwrap(),
            DrawCall::Indexed {
                index_count: 9,
                first_index: 5,
                vertex_offset: -2,
                instances: 3
            }
        ));
    }

    #[test]
    fn refuses_mesh_indirect_and_compute_ops_by_name() {
        for (op, name) in [
            (GeomOp::DirectIndexAuto { count: 1 }, "DirectIndexAuto"),
            (
                GeomOp::DrawIndirect {
                    args: ArgsRef::Object(1),
                    offset: 0,
                },
                "DrawIndirect",
            ),
            (
                GeomOp::DrawIndexedIndirect {
                    args: ArgsRef::Object(1),
                    offset: 0,
                },
                "DrawIndexedIndirect",
            ),
            (GeomOp::Dispatch { groups: [1, 1, 1] }, "Dispatch"),
            (
                GeomOp::DispatchIndirect {
                    args: ArgsRef::RawVa(1),
                    offset: 0,
                },
                "DispatchIndirect",
            ),
        ] {
            assert!(
                draw_call(&op, Some(IndexSource::Bound), Expansion::None)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains(name)
            );
        }
    }

    #[test]
    fn refuses_wrong_index_source_and_expansion() {
        let quad = GeomOp::DrawIndexed {
            index_count: 6,
            instance_count: 1,
            first_index: 0,
            vertex_offset: 0,
            index: IndexSource::QuadList,
        };
        assert!(draw_call(&quad, Some(IndexSource::Bound), Expansion::None).is_err());
        assert!(draw_call(&quad, Some(IndexSource::QuadList), Expansion::None).is_ok());
        let rect = GeomOp::Draw {
            vertex_count: 6,
            instance_count: 1,
            first_vertex: 0,
            expansion: Expansion::RectList,
        };
        assert!(draw_call(&rect, None, Expansion::None).is_err());
        assert!(draw_call(&rect, None, Expansion::RectList).is_ok());
        let bad_quad = GeomOp::Draw {
            vertex_count: 6,
            instance_count: 1,
            first_vertex: 0,
            expansion: Expansion::QuadList,
        };
        assert!(draw_call(&bad_quad, None, Expansion::QuadList).is_err());
    }

    #[test]
    fn clears_only_first_successful_draw() {
        use sv_prim::native_raster::{
            NativeBinding,
            record::{ColorTarget, DepthTarget, Load},
        };
        let binding = NativeBinding::Image {
            owner: "test",
            role: sv_prim::startup_reader_chokes::ImageRole::Color,
            image: vk::Image::null(),
            view: vk::ImageView::null(),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width: 1,
                height: 1,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT,
            range: vk::ImageSubresourceRange::default(),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        };
        let initial = Scope {
            colors: vec![Some(ColorTarget {
                binding: binding.clone(),
                load: Load::Clear(vk::ClearColorValue { float32: [0.; 4] }),
            })],
            depth: Some(DepthTarget {
                binding,
                load: Load::Clear(vk::ClearDepthStencilValue {
                    depth: 0.,
                    stencil: 0,
                }),
            }),
            extent: vk::Extent2D {
                width: 1,
                height: 1,
            },
        };
        assert!(matches!(
            scope_for_draw(&initial, false).colors[0]
                .as_ref()
                .unwrap()
                .load,
            Load::Clear(_)
        ));
        assert!(matches!(
            scope_for_draw(&initial, true).colors[0]
                .as_ref()
                .unwrap()
                .load,
            Load::Load
        ));
        assert!(matches!(
            scope_for_draw(&initial, true).depth.unwrap().load,
            Load::Load
        ));
    }
}
