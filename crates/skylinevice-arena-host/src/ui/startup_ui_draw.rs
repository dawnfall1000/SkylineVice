//! Ordinary prepared UI draws. The caller follows the title's original pass
//! ordering and resolves the original resource identities before recording.

use std::{any::Any, collections::HashMap, num::NonZeroUsize, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame, SubmittedFrame};
use crate::startup_prim_texfamily::{Role, resolve_backing, resolve_token};
use crate::startup_ui_ingress::{UiBatchKey, UiBoundTexture, UiGuestRead, UiPreparedBatch};
use crate::startup_ui_material::UiTransformRows;
use crate::startup_ui_material::{
    UiMaterial, UiMaterialBindings, UiMaterialInput, UiMaterialPipeline, lower_ui_program,
    resolve_ui_material,
};
use crate::startup_ui_mesh::{
    UiCacheTicket, UiIndexedDraw, UiMeshCacheEntry, UiMeshFrame, UiVertexLayout, guest_word,
};

/// Inputs from the original ordinary prepared-primitive dispatch and its
/// selected material/draw producers. Do not populate from defaults or packet
/// decoding. `key.renderer` is the enclosing ring receiver; `hal` is the
/// RDI from [ring+0xFD0] at 00513FA8, checked separately.
pub(crate) struct UiDirectDispatch {
    pub key: UiBatchKey,
    pub image: usize,
    pub hal: NonZeroUsize,
    pub primitive: NonZeroUsize,
    pub first_batch: NonZeroUsize,
    pub end_batch: usize,
    /// Target of the +0x18 method comparison at 00513F2A.
    pub record_method: usize,
    /// ESI chosen at 01A2043B, after selector computation.
    pub selector: u32,
    /// RDI passed to 01A22D20 at 01A204F2, for the single-texture branch.
    pub sampled_wrapper: Option<NonZeroUsize>,
}

/// Binding surface for the selected active frame. The actual context must
/// validate frame/target identity and retain leases through the fence/reset.
pub(crate) struct UiSelectedDraw<'a, G> {
    pub guest: &'a G,
    pub key: UiBatchKey,
    pub prepared: &'a UiPreparedBatch,
    pub state: UiDrawState<'a>,
    pub selector: u32,
    pub position: UiTransformRows,
    pub texture: Option<UiBoundTexture>,
    pub sampled_record: Option<NonZeroUsize>,
    pub indices: UiIndexedDraw,
}

impl<G: UiGuestRead> UiSelectedDraw<'_, G> {
    /// `ctx` and `slot` come from the reader owner for this draw. Use the
    /// retained slot table only; do not infer a table from a null legacy
    /// context or populate the guest context to force admission.
    pub(crate) fn reader_slot_record(&self, ctx: NonZeroUsize, slot: u16) -> Result<NonZeroUsize> {
        let expected = self.sampled_record.context("UI draw has no sampled slot")?;
        let offset = 0x40 + usize::from(slot) * size_of::<usize>();
        let actual = usize::from_le_bytes(guest_word(self.guest, ctx.get(), offset)?);
        ensure!(
            actual == expected.get(),
            "selected UI slot disagrees with the retained plane"
        );
        Ok(expected)
    }
}

// Expand at the reader owner once its module is integrated. It retains the
// returned NativeBinding while inside the generic begin_rendering scope.
macro_rules! resolve_ordered_ui_slot {
    ($chokes:path, $draw:expr, $image:expr, $ctx:expr, $slot:expr) => {{
        use $chokes as chokes;
        let draw = $draw;
        draw.reader_slot_record($ctx, $slot).and_then(|record| {
            let binding = chokes::resolve_binding($image, record.get())?
                .ok_or_else(|| anyhow::anyhow!("ordered UI slot is not native"))?;
            if let (
                Some(texture),
                chokes::NativeBinding::Image {
                    role: chokes::ImageRole::Sampled,
                    image,
                    view,
                    ..
                },
            ) = (&draw.texture, &binding)
            {
                if *image == texture.view.image && *view == texture.view.view {
                    return Ok(binding);
                }
            }
            Err(anyhow::anyhow!(
                "ordered UI slot resolved to another native resource"
            ))
        })
    }};
}
#[allow(unused_imports)]
pub(crate) use resolve_ordered_ui_slot;

// Existing context-recorder binding. It opens its own attachment scope, so
// never expand this inside reader_chokes::begin_rendering. Once the generic
// reader owns the scope, pass UiSelectedDraw to its scope-free record path.
macro_rules! record_ordered_ui_batch {
    ($context:path, $dispatch:expr, $guest:expr, $ticket:expr, $state:expr, $position:expr,
     $plane:expr, $child_rbp:expr, $device:expr, $instance:expr, $physical:expr, $readiness:expr) => {{
        use $context as ui_context;
        let dispatch = $dispatch;
        dispatch
            .select($guest, $ticket, $state, $position, $plane)
            .and_then(|draw| {
                // Caller supplies the recorder's device/command-buffer/lifetime contract.
                ui_context::record_prepared_ordered_draw(
                    dispatch.image,
                    $child_rbp,
                    $device,
                    $instance,
                    $physical,
                    $readiness,
                    ui_context::OrderedPreparedDraw {
                        guest: draw.guest,
                        key: draw.key,
                        prepared: draw.prepared,
                        state: draw.state,
                        selector: draw.selector,
                        position: draw.position,
                        texture: draw.texture,
                        indices: draw.indices,
                    },
                )
            })
    }};
}
#[allow(unused_imports)]
pub(crate) use record_ordered_ui_batch;

/// The selected `startup_ui_texture` owner supplies this receipt for the
/// sole sampled plane, after making its upload visible on the active frame.
/// The view metadata and sampler are from that owner, never a default.
pub(crate) struct UiPlaneReceipt {
    pub wrapper: NonZeroUsize,
    pub backing: NonZeroUsize,
    pub view_record: NonZeroUsize,
    pub token: NonZeroUsize,
    pub generation: u64,
    pub fill_control: u16,
    pub uv: UiTransformRows,
    pub sampled: UiSampledView,
}

impl UiPlaneReceipt {
    fn resolve(self, title_image: usize) -> Result<UiBoundTexture> {
        let (image, record, backing, role, view, native, range) =
            resolve_token(self.token.get())
                .context("selected UI sampled token is no longer live")?;
        let owner = resolve_backing(image, backing).context("selected UI backing is retired")?;
        ensure!(
            image == title_image
                && record == self.view_record.get()
                && backing == self.backing.get()
                && role == Role::Sampled
                && owner.generation == self.generation
                && Arc::ptr_eq(&owner.image, &native)
                && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.layer_count == 1
                && self.sampled.title_texture == self.wrapper
                && self.sampled.image == native.image
                && self.sampled.view == view,
            "UI sampled plane identity changed or resolves to an attachment alias"
        );
        let mut sampled = self.sampled;
        sampled.keep_alive = Arc::new((sampled.keep_alive, native));
        Ok(UiBoundTexture {
            fill_control: self.fill_control,
            view: Arc::new(sampled),
            uv: self.uv,
        })
    }
}

/// The stock successor at 01A2127B chooses a CPU tail or a legacy
/// poll/rollover. Do not fabricate its command word when no ring exists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiCommandContinuation {
    CpuCacheTail,
    LegacyRollover,
    LegacyPoll,
}

impl UiCommandContinuation {
    pub(crate) fn inspect(
        guest: &impl UiGuestRead,
        image: usize,
        ctx: NonZeroUsize,
    ) -> Result<Self> {
        let dword = |base, offset| guest_word(guest, base, offset).map(u32::from_le_bytes);
        let ctx = ctx.get();
        let header = usize::from_le_bytes(guest_word(guest, ctx, 0x12118)?);
        ensure!(header != 0, "UI legacy command continuation has no header");
        let flags = dword(header, 0)?;
        if flags & 0x0c00_0000 != 0 {
            return Ok(Self::CpuCacheTail);
        }
        let limit = dword(image, 0x0abb_4028)? >> 1;
        if (flags >> 8) & 0xff <= limit {
            let capacity = dword(ctx, 0x12138)?;
            let tail = dword(ctx, 0x1213c)?;
            let head = dword(ctx, 0x12140)?;
            let used = head
                .wrapping_sub(tail)
                .wrapping_add(if head < tail { capacity } else { 0 });
            if used <= capacity >> 1 {
                return Ok(Self::CpuCacheTail);
            }
        }
        Ok(if flags & 0x0e00_0000 == 0x0200_0000 {
            Self::LegacyRollover
        } else {
            Self::LegacyPoll
        })
    }
}

impl UiDirectDispatch {
    /// Validate the alternate, exact 01A21276 reader route. This is not the
    /// earlier ordered recorder's `HAL+5C & 0x28 == 8` branch.
    pub(crate) fn select_reader<'a, G: UiGuestRead>(
        &self,
        guest: &'a G,
        ticket: &'a UiCacheTicket,
        state: UiDrawState<'a>,
        position: UiTransformRows,
        plane: Option<UiPlaneReceipt>,
        ctx: NonZeroUsize,
        count: u32,
        first: u32,
        base_vertex: i32,
    ) -> Result<UiSelectedDraw<'a, G>> {
        self.check_dispatch(guest, 0x28)?;
        let word = |base, offset| guest_word(guest, base, offset).map(usize::from_le_bytes);
        let dword = |base, offset| guest_word(guest, base, offset).map(u32::from_le_bytes);
        ensure!(
            word(self.hal.get(), 0x9ba0)? == ctx.get()
                && dword(self.key.batch.get(), 0x48)? == 1
                && dword(ctx.get(), 0x49068)? & 0xe000_0000 != 0
                && base_vertex == 0,
            "UI reader does not match the live one-mesh indexed call"
        );
        ticket.check_linked_publication(guest, self.key)?;
        ensure!(
            UiCommandContinuation::inspect(guest, self.image, ctx)?
                == UiCommandContinuation::CpuCacheTail,
            "UI indexed continuation needs legacy poll/rollover"
        );
        let selected = self.select_material(guest, ticket, state, position, plane)?;
        ensure!(
            selected.indices.index_count == count
                && selected.indices.first_index_in_storage == u64::from(first),
            "UI indexed arguments disagree with the published cache range"
        );
        ensure!(
            selected
                .prepared
                .geometry()
                .indexed_lease(&selected.indices)?
                .is_some(),
            "UI prepared cache has no native mesh lease"
        );
        Ok(selected)
    }
    pub(crate) fn select<'a, G: UiGuestRead>(
        &self,
        guest: &'a G,
        ticket: &'a UiCacheTicket,
        state: UiDrawState<'a>,
        position: UiTransformRows,
        plane: Option<UiPlaneReceipt>,
    ) -> Result<UiSelectedDraw<'a, G>> {
        self.check_selected(guest)?;
        self.select_material(guest, ticket, state, position, plane)
    }

    fn select_material<'a, G: UiGuestRead>(
        &self,
        guest: &'a G,
        ticket: &'a UiCacheTicket,
        state: UiDrawState<'a>,
        position: UiTransformRows,
        plane: Option<UiPlaneReceipt>,
    ) -> Result<UiSelectedDraw<'a, G>> {
        ticket.check_publication(guest, self.key)?;
        let sampled_record = plane.as_ref().map(|plane| plane.view_record);
        let texture = plane.map(|plane| plane.resolve(self.image)).transpose()?;
        let fill = usize::from_le_bytes(guest_word(guest, self.primitive.get(), 0x18)?);
        ensure!(fill != 0, "missing prepared UI fill");
        let fill_kind = u32::from_le_bytes(guest_word(guest, fill, 0x10)?);
        match (
            fill_kind,
            self.selector,
            self.sampled_wrapper,
            texture.as_ref(),
        ) {
            (2, 0x800000, None, None) if state.title_texture.is_none() => {}
            (5, 1, Some(wrapper), Some(binding)) => {
                ensure!(
                    usize::from_le_bytes(guest_word(guest, fill, 0x20)?) == wrapper.get()
                        && binding.view.title_texture == wrapper
                        && state.title_texture == Some(wrapper)
                        && u16::from_le_bytes(guest_word(guest, fill, 0x18)?)
                            == binding.fill_control,
                    "selected UI wrapper, sampler control or retained view changed"
                );
            }
            _ => bail!("unresolved ordinary prepared UI material at 01A2043B/01A204F2"),
        }
        let indices = ticket.direct_indices(guest)?;
        Ok(UiSelectedDraw {
            guest,
            key: self.key,
            prepared: &ticket.prepared,
            state,
            selector: self.selector,
            position,
            texture,
            sampled_record,
            indices,
        })
    }

    fn check_selected(&self, guest: &impl UiGuestRead) -> Result<()> {
        self.check_dispatch(guest, 8)
    }

    fn check_dispatch(&self, guest: &impl UiGuestRead, hal_flags: u32) -> Result<()> {
        let word = |base, offset| guest_word(guest, base, offset).map(usize::from_le_bytes);
        let dword = |base, offset| guest_word(guest, base, offset).map(u32::from_le_bytes);
        let ring = self.key.renderer.get();
        let hal = self.hal.get();
        let batch = self.key.batch.get();
        let method = |rva| {
            self.image
                .checked_add(rva)
                .context("UI method address overflow")
        };
        // Exact single-node range only, so success cannot drop a sibling.
        ensure!(
            self.image != 0
                && self.record_method == method(0x08ee_7980)?
                && dword(ring, 0x1000)? == 0
                && word(ring, 0xfd0)? == hal
                && self.first_batch.get() == batch
                && self.end_batch != batch
                && word(batch, 8)? == self.end_batch
                && word(batch, 0x40)? == self.primitive.get(),
            "not the selected single-batch ordinary UI dispatch at 00513FC3"
        );
        let vtable = word(hal, 0)?;
        ensure!(
            vtable != 0
                && word(vtable, 0x118)? == method(0x01a2_e6e0)?
                && word(vtable, 0x380)? == method(0x08d0_8080)?
                && dword(hal, 0x5c)? & 0x28 == hal_flags
                && dword(self.primitive.get(), 0x40)? != 0
                && dword(batch, 0x28)? != 2,
            "not the nonempty ordinary direct UI draw branch at 01A21276"
        );
        Ok(())
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn command_header_and_wrapped_watermarks_select_stock_successor() -> Result<()> {
        #[derive(Default)]
        struct Fields(HashMap<usize, Vec<u8>>);
        impl UiGuestRead for Fields {
            fn copy(&self, address: usize, target: &mut [u8]) -> Result<()> {
                let bytes = self.0.get(&address).context("unmapped test field")?;
                ensure!(target.len() == bytes.len());
                target.copy_from_slice(bytes);
                Ok(())
            }
        }
        use UiCommandContinuation::*;
        let ctx = NonZeroUsize::new(0x10_0000).unwrap();
        let image = 0x2000_0000;
        let header = 0x3_0000usize;
        let mut fields = Fields::default();
        assert!(UiCommandContinuation::inspect(&fields, image, ctx).is_err());
        fields
            .0
            .insert(ctx.get() + 0x12118, header.to_le_bytes().to_vec());
        for (flags, tail, head, expected) in [
            (0x0400_ff00u32, 0, 50, CpuCacheTail),
            (0x0200_0a00, 60, 28, CpuCacheTail),
            (0x0200_0a00, 60, 29, LegacyRollover),
            (0x0200_0b00, 0, 0, LegacyRollover),
            (0x0000_0b00, 0, 0, LegacyPoll),
        ] {
            for (addr, value) in [
                (header, flags),
                (image + 0x0abb_4028, 20),
                (ctx.get() + 0x12138, 64),
                (ctx.get() + 0x1213c, tail),
                (ctx.get() + 0x12140, head),
            ] {
                fields.0.insert(addr, value.to_le_bytes().to_vec());
            }
            assert_eq!(
                UiCommandContinuation::inspect(&fields, image, ctx)?,
                expected
            );
        }
        Ok(())
    }

    #[test]
    fn direct_batch_requires_selected_hal_and_single_nonempty_range() -> Result<()> {
        #[derive(Default)]
        struct Fields(HashMap<usize, Vec<u8>>);
        impl UiGuestRead for Fields {
            fn copy(&self, address: usize, target: &mut [u8]) -> Result<()> {
                let bytes = self.0.get(&address).context("unmapped test field")?;
                ensure!(target.len() == bytes.len());
                target.copy_from_slice(bytes);
                Ok(())
            }
        }
        let nz = |value| NonZeroUsize::new(value).unwrap();
        let mut d = UiDirectDispatch {
            key: UiBatchKey {
                renderer: nz(0x10000),
                capture: nz(0x20000),
                batch: nz(0x30000),
                cache_generation: nz(1),
            },
            image: 0x1000000,
            hal: nz(0x40000),
            primitive: nz(0x50000),
            first_batch: nz(0x30000),
            end_batch: 0x70000,
            record_method: 0x1000000 + 0x08ee_7980,
            selector: 0x800000,
            sampled_wrapper: None,
        };
        let mut fields = Fields::default();
        for (addr, value) in [
            (0x10fd0, 0x40000),
            (0x30008, 0x70000),
            (0x30040, 0x50000),
            (0x40000, 0x60000),
            (0x60118, d.image + 0x01a2_e6e0),
            (0x60380, d.image + 0x08d0_8080),
        ] {
            fields.0.insert(addr, value.to_le_bytes().to_vec());
        }
        for (addr, value) in [(0x11000, 0u32), (0x4005c, 8), (0x50040, 1), (0x30028, 1)] {
            fields.0.insert(addr, value.to_le_bytes().to_vec());
        }
        d.check_selected(&fields)?;
        d.end_batch = 0x80000;
        assert!(d.check_selected(&fields).is_err());
        d.end_batch = 0x70000;
        for (addr, value) in [(0x11000, 1u32), (0x4005c, 0x28), (0x50040, 0), (0x30028, 2)] {
            let before = fields.0.insert(addr, value.to_le_bytes().to_vec()).unwrap();
            assert!(
                d.check_selected(&fields).is_err(),
                "accepted site field {addr:#x}"
            );
            fields.0.insert(addr, before);
        }
        fields.0.remove(&0x60380);
        assert!(d.check_selected(&fields).is_err());
        Ok(())
    }
}

/// Recipe at batch +0x30. Read stride at +0 and the terminated offset/code
/// array through +8, as 0x0222a6f0 does. `fetch_format` is the matched live
/// position declaration, whose numeric conversion must agree with the bytes.
pub(crate) struct UiRetailVertex<'a> {
    pub stride: u32,
    pub rows: &'a [[u32; 2]],
    pub fetch_format: vk::Format,
}

impl UiRetailVertex<'_> {
    fn position(&self) -> Result<(vk::Format, u32)> {
        ensure!(
            self.rows.last().is_some_and(|row| row[1] == 0)
                && self.rows[..self.rows.len() - 1]
                    .iter()
                    .all(|row| row[1] != 0),
            "invalid UI vertex recipe terminator"
        );
        let mut positions = self.rows.iter().filter(|row| row[1] & 0xff00 == 0x100);
        let &[offset, code] = positions.next().context("UI recipe lacks position")?;
        ensure!(positions.next().is_none(), "ambiguous UI position field");
        // 0x0222a970 sign-extends 0x132 to two float32 values for 0x162.
        // Keep the declaration check on both arms because a signed fetch
        // must pass unnormalized values to the float2 shader input.
        let (format, size, alignment) = match code {
            0x162 => (vk::Format::R32G32_SFLOAT, 8, 4),
            0x132 => (vk::Format::R16G16_SSCALED, 4, 2),
            _ => bail!("unsupported UI position code {code:#x}"),
        };
        ensure!(
            self.fetch_format == format
                && offset % alignment == 0
                && self.stride % alignment == 0
                && offset
                    .checked_add(size)
                    .is_some_and(|end| end <= self.stride),
            "UI position fetch does not match packed bytes"
        );
        Ok((format, offset))
    }
}

/// Slot-zero logical recipe from 0x0135d470 (+4..+0xb), after selection by
/// the render owner and linked pass. `context_mask` is the target-zero nibble
/// of the independent write enable at context +0x12210.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct UiRetailBlend {
    pub slot: [u8; 8],
    pub context_mask: u8,
}

impl UiRetailBlend {
    pub(crate) fn attachment(self) -> Result<vk::PipelineColorBlendAttachmentState> {
        let [enable, src, dst, op, src_a, dst_a, op_a, mask] = self.slot;
        ensure!(
            enable <= 1 && (self.context_mask | mask) <= 15,
            "invalid UI blend enable or write mask"
        );
        let state = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(
                mask & self.context_mask,
            )))
            .blend_enable(enable == 1);
        if enable == 0 {
            return Ok(state);
        }
        let factor = |raw| -> Result<_> {
            use vk::BlendFactor as F;
            Ok(match raw {
                1 | 12 | 13 => F::ZERO,
                2 => F::ONE,
                3 => F::SRC_COLOR,
                4 => F::ONE_MINUS_SRC_COLOR,
                5 => F::SRC_ALPHA,
                6 => F::ONE_MINUS_SRC_ALPHA,
                7 => F::DST_ALPHA,
                8 => F::ONE_MINUS_DST_ALPHA,
                9 => F::DST_COLOR,
                10 => F::ONE_MINUS_DST_COLOR,
                11 => F::SRC_ALPHA_SATURATE,
                14 => F::CONSTANT_COLOR,
                15 => F::ONE_MINUS_CONSTANT_COLOR,
                _ => bail!("unsupported UI blend factor {raw}"),
            })
        };
        let operation = |raw| -> Result<_> {
            use vk::BlendOp as O;
            Ok(match raw {
                1 => O::ADD,
                2 => O::SUBTRACT,
                3 => O::REVERSE_SUBTRACT,
                4 => O::MIN,
                5 => O::MAX,
                _ => bail!("unsupported UI blend op {raw}"),
            })
        };
        Ok(state
            .src_color_blend_factor(factor(src)?)
            .dst_color_blend_factor(factor(dst)?)
            .color_blend_op(operation(op)?)
            .src_alpha_blend_factor(factor(src_a)?)
            .dst_alpha_blend_factor(factor(dst_a)?)
            .alpha_blend_op(operation(op_a)?))
    }
}

/// Key passed to 0x02f34470 plus the independently published test reference
/// from context +0x12218. The key stays scoped to the real selected target.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct UiRetailDepthStencil(pub [u8; 24]);

impl UiRetailDepthStencil {
    fn state(
        self,
        depth: vk::Format,
        stencil: vk::Format,
    ) -> Result<vk::PipelineDepthStencilStateCreateInfo<'static>> {
        let k = self.0;
        ensure!(
            k[..2].iter().all(|&b| b <= 1)
                && k[3] <= 1
                && k[14] == 0
                && k[15] == 0
                && k[16..22] == [0; 6],
            "unsupported UI depth/stencil key"
        );
        ensure!(
            depth != vk::Format::UNDEFINED || k[..2] == [0, 0],
            "UI depth operation lacks a depth view"
        );
        ensure!(
            stencil != vk::Format::UNDEFINED || k[3] == 0,
            "UI stencil test lacks a stencil view"
        );
        let compare = |value: u8| -> Result<_> {
            ensure!(
                (1..=8).contains(&value),
                "unsupported UI compare code {value}"
            );
            Ok(vk::CompareOp::from_raw(i32::from(value) - 1))
        };
        let mut state = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(k[0] != 0)
            .depth_write_enable(k[1] != 0)
            .stencil_test_enable(k[3] != 0);
        if k[0] != 0 {
            state = state.depth_compare_op(compare(k[2])?);
        }
        if k[3] != 0 {
            let op = |code| -> Result<_> {
                Ok(match code {
                    1 => vk::StencilOp::KEEP,
                    3 => vk::StencilOp::REPLACE,
                    _ => bail!("unsupported UI stencil opcode {code}"),
                })
            };
            let face = vk::StencilOpState::default()
                .compare_mask(u32::from(k[4]))
                .write_mask(u32::from(k[5]))
                .fail_op(op(k[6])?)
                .depth_fail_op(op(k[7])?)
                .pass_op(op(k[8])?)
                .compare_op(compare(k[9])?);
            state = state.front(face).back(face);
        }
        Ok(state)
    }
}

/// Selected logical raster key passed to 0x02f35760. Accept the two verified
/// filled presets with unclamped depth, zero bias and first provoking vertex.
pub(crate) struct UiRetailRaster(pub [u8; 16]);

impl UiRetailRaster {
    pub(crate) fn cull(&self) -> Result<vk::CullModeFlags> {
        match self.0 {
            [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::NONE),
            [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::BACK),
            _ => bail!("unsupported UI raster key"),
        }
    }
}

/// Pass scope and lifetime already selected by the render graph. The view and
/// format are the exact active attachments, including any depth/stencil view.
pub(crate) struct UiPassTargets {
    pub title_color: NonZeroUsize,
    pub title_depth_stencil: Option<NonZeroUsize>,
    pub color_image: vk::Image,
    pub color: vk::ImageView,
    pub color_format: vk::Format,
    pub depth: vk::ImageView,
    pub depth_format: vk::Format,
    pub stencil: vk::ImageView,
    pub stencil_format: vk::Format,
    pub depth_stencil_image: vk::Image,
    pub extent: vk::Extent2D,
    pub samples: vk::SampleCountFlags,
    pub render_area: vk::Rect2D,
    pub keep_alive: Arc<dyn Any>,
}

/// Resolve fill +0x20 and the effective sampler selected using fill +0x24.
/// The native image view must preserve the format/routing and sample semantics.
pub(crate) struct UiSampledView {
    pub title_texture: NonZeroUsize,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub sampler: vk::Sampler,
    pub layout: vk::ImageLayout,
    pub view_type: vk::ImageViewType,
    pub aspect: vk::ImageAspectFlags,
    pub samples: vk::SampleCountFlags,
    /// Validate from the same native image/sampler creation records.
    pub float_sampled: bool,
    pub unnormalized_coordinates: bool,
    pub compare_sampler: bool,
    pub keep_alive: Arc<dyn Send + Sync>,
}

pub(crate) struct UiDrawState<'a> {
    pub vertex: UiRetailVertex<'a>,
    pub blend: UiRetailBlend,
    pub blend_constants: [f32; 4],
    pub depth_stencil: UiRetailDepthStencil,
    pub stencil_reference: u32,
    pub raster: UiRetailRaster,
    pub topology: vk::PrimitiveTopology,
    pub primitive_restart: bool,
    pub sample_mask: u32,
    pub alpha_to_coverage: bool,
    pub alpha_to_one: bool,
    pub sample_shading: bool,
    /// Pending origin, size, min/max depth at context +0x121e8.
    pub viewport: [f32; 6],
    /// Pending x/y/width/height at context +0x12200.
    pub scissor: [i32; 4],
    pub title_color: NonZeroUsize,
    pub title_depth_stencil: Option<NonZeroUsize>,
    pub title_texture: Option<NonZeroUsize>,
}

impl UiDrawState<'_> {
    fn rectangles(&self, targets: &UiPassTargets) -> Result<(vk::Viewport, vk::Rect2D)> {
        ui_rectangles(
            self.viewport,
            self.scissor,
            targets.extent,
            targets.render_area,
        )
    }
}

pub(crate) fn ui_rectangles(
    pending_viewport: [f32; 6],
    pending_scissor: [i32; 4],
    extent: vk::Extent2D,
    area: vk::Rect2D,
) -> Result<(vk::Viewport, vk::Rect2D)> {
    let [x, y, width, height, min_depth, max_depth] = pending_viewport;
    ensure!(
        pending_viewport.iter().all(|x| x.is_finite())
            && x >= 0.0
            && y >= 0.0
            && (0.0..=1.0).contains(&min_depth)
            && (0.0..=1.0).contains(&max_depth),
        "unsupported UI viewport"
    );
    // 0x0012a87e rounds the nonnegative origin and extent independently.
    let [x, y, width, height] = [x, y, width, height].map(|v| (v + 0.5).trunc());
    ensure!(
        width > 0.0
            && height > 0.0
            && x + width <= extent.width as f32
            && y + height <= extent.height as f32,
        "UI viewport exceeds target extent"
    );
    let viewport = vk::Viewport {
        x,
        y: y + height,
        width,
        height: -height,
        min_depth,
        max_depth,
    };
    let [sx, sy, sw, sh] = pending_scissor;
    let left = i64::from(area.offset.x);
    let top = i64::from(area.offset.y);
    let right = left + i64::from(area.extent.width);
    let bottom = top + i64::from(area.extent.height);
    ensure!(
        left >= 0
            && top >= 0
            && right <= i64::from(extent.width)
            && bottom <= i64::from(extent.height)
            && sw >= 0
            && sh >= 0,
        "invalid UI scissor or render area"
    );
    let x = i64::from(sx).clamp(left, right);
    let y = i64::from(sy).clamp(top, bottom);
    let right = (i64::from(sx) + i64::from(sw)).clamp(x, right);
    let bottom = (i64::from(sy) + i64::from(sh)).clamp(y, bottom);
    Ok((
        viewport,
        vk::Rect2D {
            offset: vk::Offset2D {
                x: x as i32,
                y: y as i32,
            },
            extent: vk::Extent2D {
                width: (right - x) as u32,
                height: (bottom - y) as u32,
            },
        },
    ))
}

#[derive(Eq, Hash, PartialEq)]
struct PipelineKey {
    textured: bool,
    stride: u32,
    position: (vk::Format, u32),
    blend: UiRetailBlend,
    depth_stencil: UiRetailDepthStencil,
    cull: vk::CullModeFlags,
    topology: vk::PrimitiveTopology,
    formats: [vk::Format; 3],
    samples: vk::SampleCountFlags,
    sample_mask: u32,
}

struct Pipeline {
    device: Device,
    pipeline: Option<UiMaterialPipeline>,
    layout: vk::PipelineLayout,
    sampler_layout: vk::DescriptorSetLayout,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.pipeline.take();
        unsafe {
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.sampler_layout, None);
        }
    }
}

pub(crate) struct UiDrawPipelines {
    device: Device,
    entries: HashMap<PipelineKey, Arc<Pipeline>>,
}

impl UiDrawPipelines {
    pub(crate) fn new(device: &Device) -> Self {
        Self {
            device: device.clone(),
            entries: HashMap::new(),
        }
    }

    unsafe fn prepare(
        &mut self,
        key: PipelineKey,
        material: &UiMaterial<'_, Arc<UiSampledView>>,
        vertex: &UiVertexLayout<'_>,
        blend: vk::PipelineColorBlendAttachmentState,
        depth: &vk::PipelineDepthStencilStateCreateInfo<'_>,
    ) -> Result<Arc<Pipeline>> {
        if let Some(entry) = self.entries.get(&key) {
            return Ok(Arc::clone(entry));
        }
        let device = &self.device;
        let mut result = Pipeline {
            device: device.clone(),
            pipeline: None,
            layout: vk::PipelineLayout::null(),
            sampler_layout: vk::DescriptorSetLayout::null(),
        };
        let sampler = vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT);
        if key.textured {
            result.sampler_layout = unsafe {
                device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[sampler]),
                    None,
                )
            }?;
        }
        let sets = key.textured.then_some(result.sampler_layout);
        let push: Vec<_> = material.push_constant_ranges().collect();
        result.layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(sets.as_slice())
                    .push_constant_ranges(&push),
                None,
            )
        }?;

        let vertex_state = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&vertex.binding))
            .vertex_attribute_descriptions(vertex.attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(key.topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(key.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let sample_mask = [key.sample_mask];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(key.samples)
            .sample_mask(&sample_mask);
        let blend = [blend];
        let color = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[
            vk::DynamicState::VIEWPORT,
            vk::DynamicState::SCISSOR,
            vk::DynamicState::BLEND_CONSTANTS,
            vk::DynamicState::STENCIL_REFERENCE,
        ]);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&key.formats[..1])
            .depth_attachment_format(key.formats[1])
            .stencil_attachment_format(key.formats[2]);
        let state = vk::GraphicsPipelineCreateInfo::default()
            .layout(result.layout)
            .vertex_input_state(&vertex_state)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(depth)
            .color_blend_state(&color)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        result.pipeline = Some(unsafe {
            UiMaterialPipeline::create(
                device,
                vk::PipelineCache::null(),
                state,
                &material.program,
                lower_ui_program,
            )
        }?);
        let result = Arc::new(result);
        self.entries.insert(key, Arc::clone(&result));
        Ok(result)
    }
}

struct SampledSet {
    device: Device,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    _view: Arc<UiSampledView>,
}

impl SampledSet {
    unsafe fn create(pipeline: &Pipeline, view: Arc<UiSampledView>) -> Result<Self> {
        let size = vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1);
        let device = &pipeline.device;
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&[size]),
                None,
            )
        }?;
        let mut result = Self {
            device: device.clone(),
            pool,
            set: vk::DescriptorSet::null(),
            _view: view,
        };
        result.set = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[pipeline.sampler_layout]),
            )
        }?[0];
        let image = vk::DescriptorImageInfo::default()
            .image_view(result._view.view)
            .sampler(result._view.sampler)
            .image_layout(result._view.layout);
        unsafe {
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(result.set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&[image])],
                &[],
            )
        };
        Ok(result)
    }
}

impl Drop for SampledSet {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

type SampledKey = (
    vk::DescriptorSetLayout,
    vk::ImageView,
    vk::Sampler,
    vk::ImageLayout,
);

/// One active recording's owned UI pipeline, descriptors, attachments and mesh leases.
pub(crate) struct UiDrawFrame {
    meshes: UiMeshFrame,
    descriptors: HashMap<SampledKey, SampledSet>,
    resources: Vec<(
        Arc<Pipeline>,
        Arc<UiPassTargets>,
        Option<Arc<UiSampledView>>,
    )>,
}

impl UiDrawFrame {
    pub(crate) fn new(frame: RecordingFrame) -> Self {
        Self {
            meshes: UiMeshFrame::new(frame),
            descriptors: HashMap::new(),
            resources: Vec::new(),
        }
    }

    /// Record one original ordinary indexed draw inside its active rendering
    /// scope. Callers keep target/mask scopes and viewport orientation ordered.
    ///
    /// # Safety
    /// The resolved views and effective sampler must refer to the current
    /// title resources and live Vulkan device. The caller supplies real format
    /// capabilities, clip/raster/sample state and ordering, including layout
    /// transitions and resource dependencies. This path requires ordinary
    /// fill raster, no depth clamp or bias, one viewport, no resolve changes,
    /// and one color attachment. Keep this owner until retire succeeds or
    /// the recording has been reset by a confirmed abort.
    pub(crate) unsafe fn record(
        &mut self,
        commands: &FrameCommands,
        pipelines: &mut UiDrawPipelines,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        readiness: &EffectReadiness,
        mesh: &UiMeshCacheEntry,
        targets: Arc<UiPassTargets>,
        state: &UiDrawState<'_>,
        input: UiMaterialInput<Arc<UiSampledView>>,
        draw: UiIndexedDraw,
    ) -> Result<()> {
        let material = resolve_ui_material(readiness, input)?;
        ensure!(
            targets.title_color == state.title_color
                && targets.title_depth_stencil == state.title_depth_stencil
                && targets.color_image != vk::Image::null()
                && targets.color != vk::ImageView::null()
                && targets.color_format != vk::Format::UNDEFINED
                && (targets.depth == vk::ImageView::null())
                    == (targets.depth_format == vk::Format::UNDEFINED)
                && (targets.stencil == vk::ImageView::null())
                    == (targets.stencil_format == vk::Format::UNDEFINED)
                && (targets.depth_stencil_image != vk::Image::null())
                    == state.title_depth_stencil.is_some()
                && (targets.depth != vk::ImageView::null()
                    || targets.stencil != vk::ImageView::null())
                    == state.title_depth_stencil.is_some()
                && (targets.depth == vk::ImageView::null()
                    || targets.stencil == vk::ImageView::null()
                    || targets.depth == targets.stencil),
            "UI target identity or attachment view changed"
        );
        ensure!(
            matches!(
                targets.samples,
                vk::SampleCountFlags::TYPE_1
                    | vk::SampleCountFlags::TYPE_2
                    | vk::SampleCountFlags::TYPE_4
                    | vk::SampleCountFlags::TYPE_8
            ) && matches!(
                state.topology,
                vk::PrimitiveTopology::TRIANGLE_LIST | vk::PrimitiveTopology::TRIANGLE_STRIP
            ) && !state.primitive_restart
                && !state.alpha_to_coverage
                && !state.alpha_to_one
                && !state.sample_shading
                && state.blend_constants.iter().all(|x| x.is_finite()),
            "unsupported UI raster state"
        );
        let sampled = match &material.bindings {
            UiMaterialBindings::Solid { .. } => {
                ensure!(
                    state.title_texture.is_none(),
                    "solid UI draw has a texture binding"
                );
                None
            }
            UiMaterialBindings::SingleTexture { sampled, .. } => {
                ensure!(
                    state.title_texture == Some(sampled.title_texture)
                        && sampled.view != vk::ImageView::null()
                        && sampled.image != vk::Image::null()
                        && sampled.sampler != vk::Sampler::null()
                        && sampled.view_type == vk::ImageViewType::TYPE_2D
                        && sampled.aspect == vk::ImageAspectFlags::COLOR
                        && sampled.samples == vk::SampleCountFlags::TYPE_1
                        && sampled.float_sampled
                        && !sampled.unnormalized_coordinates
                        && !sampled.compare_sampler
                        && matches!(
                            sampled.layout,
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                                | vk::ImageLayout::READ_ONLY_OPTIMAL
                                | vk::ImageLayout::GENERAL
                        ),
                    "unresolved UI sampled view"
                );
                ensure!(
                    sampled.image != targets.color_image
                        && sampled.image != targets.depth_stencil_image,
                    "UI attachment feedback requires its own ordering"
                );
                Some(Arc::clone(sampled))
            }
        };
        let (format, offset) = state.vertex.position()?;
        let props = unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            props
                .buffer_features
                .contains(vk::FormatFeatureFlags::VERTEX_BUFFER),
            "UI vertex format unsupported on this device"
        );
        let device = pipelines.device.clone();
        let (viewport, scissor) = state.rectangles(&targets)?;
        let blend = state.blend.attachment()?;
        let cull = state.raster.cull()?;
        let depth = state
            .depth_stencil
            .state(targets.depth_format, targets.stencil_format)?;
        let attributes = [vk::VertexInputAttributeDescription::default()
            .format(format)
            .offset(offset)];
        let vertex = UiVertexLayout {
            binding: vk::VertexInputBindingDescription::default()
                .input_rate(vk::VertexInputRate::VERTEX)
                .stride(state.vertex.stride),
            attributes: &attributes,
        };
        let key = PipelineKey {
            textured: sampled.is_some(),
            stride: state.vertex.stride,
            position: (format, offset),
            blend: state.blend,
            depth_stencil: state.depth_stencil,
            cull,
            topology: state.topology,
            formats: [
                targets.color_format,
                targets.depth_format,
                targets.stencil_format,
            ],
            samples: targets.samples,
            sample_mask: state.sample_mask,
        };
        let pipeline = unsafe { pipelines.prepare(key, &material, &vertex, blend, &depth) }?;
        let descriptor = if let Some(view) = sampled.as_ref() {
            let key = (
                pipeline.sampler_layout,
                view.view,
                view.sampler,
                view.layout,
            );
            self.descriptors
                .try_reserve(1)
                .context("retain UI sampled binding")?;
            let entry = match self.descriptors.entry(key) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(unsafe { SampledSet::create(&pipeline, Arc::clone(view)) }?)
                }
            };
            Some(entry.set)
        } else {
            None
        };
        self.resources
            .try_reserve(1)
            .context("retain UI draw resources")?;
        self.resources.push((pipeline, targets, sampled));
        let (pipeline, _, _) = self
            .resources
            .last()
            .context("missing retained UI pipeline")?;
        let result = unsafe {
            self.meshes.record_indexed_with(
                commands,
                mesh,
                &vertex,
                pipeline.pipeline.as_ref().unwrap().handle(),
                draw,
                |command| {
                    device.cmd_set_viewport(command, 0, &[viewport]);
                    device.cmd_set_scissor(command, 0, &[scissor]);
                    device.cmd_set_blend_constants(command, &state.blend_constants);
                    device.cmd_set_stencil_reference(
                        command,
                        vk::StencilFaceFlags::FRONT_AND_BACK,
                        state.stencil_reference & 0xff,
                    );
                    if let Some(descriptor) = descriptor {
                        device.cmd_bind_descriptor_sets(
                            command,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipeline.layout,
                            0,
                            &[descriptor],
                            &[],
                        );
                    }
                    material.record_push_constants(&device, command, pipeline.layout);
                },
            )
        };
        if result.is_err() {
            self.resources.pop();
        }
        result
    }

    pub(crate) fn retire(
        &mut self,
        commands: &mut FrameCommands,
        submitted: SubmittedFrame,
    ) -> Result<bool> {
        if !self.meshes.retire(commands, submitted)? {
            return Ok(false);
        }
        self.descriptors.clear();
        self.resources.clear();
        Ok(true)
    }
}
