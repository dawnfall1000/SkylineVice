//! 003324B0 -> 00316860 / 00309B60 alternate child ranges for range 54.
//! The walk owns no matrix (A3): the caller's pair supplies both the draw
//! transforms and the classifier planes. Materials, pipelines and storage
//! share the ordinary caster owners and the same depth target.
use super::*;
use crate::{
    native_geometry::world_material::FixedState,
    native_mainview::{job, services},
    startup_reader_chokes::NativeBinding,
};
use anyhow::Context;

/// Plain local-plane classifier. The alternate chain never writes TLS-12C8h.
const PLAIN_BOUNDS: u32 = 0x002e_1f30;
/// 06347B00 ClassifyCascadeProxyBounds reads the TLS-11E0h world rows,
/// which only an ordinary proxy body installs.
const CASCADE_BOUNDS: u32 = 0x0634_7b00;

/// One 003324B0 invocation after its caller selected the pair.
#[derive(Debug)]
pub(crate) struct Draw {
    /// Component that owns the call. Packets carry it as their proxy identity.
    pub(crate) item: usize,
    pub(crate) drawable: usize,
    pub(crate) view: u32,
    /// Camera-relative current and previous 0469 records.
    pub(crate) pair: [u8; 128],
    /// local_planes(camera, decode(current)).
    pub(crate) planes: [[f32; 4]; 4],
    /// 00316860 calls in order, including repeated packed indices.
    pub(crate) spans: Vec<AlternateSpan>,
}

pub(crate) enum Outcome {
    Empty,
    Recorded(usize),
    Partial { draws: usize, reason: String },
}

#[derive(Debug, PartialEq, Eq)]
enum Bounds {
    /// Null TLS-12C8h: 00316860 draws without a test.
    Untested,
    Plain,
    Unsupported(usize),
}

fn bounds(m: &dyn TitleMemory, tls: usize) -> Result<Bounds> {
    let callback = m.u64_at(tls - 0x12c8)? as usize;
    Ok(if callback == 0 {
        Bounds::Untested
    } else if callback == m.global(PLAIN_BOUNDS) {
        Bounds::Plain
    } else {
        Bounds::Unsupported(callback)
    })
}

/// Only mode 0 spans reach 0009B250 directly. Mode 4 tails need the
/// 00312A10 capture that this path does not run.
fn split_modes(spans: &[AlternateSpan]) -> (Vec<AlternateSpan>, usize) {
    let prefix: Vec<_> = spans.iter().filter(|s| s.mode == 0).cloned().collect();
    let tails = spans.len() - prefix.len();
    (prefix, tails)
}

pub(crate) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    m: &dyn TitleMemory,
    tls: usize,
    p: DrawParams,
    draw: &Draw,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
) -> Result<Outcome> {
    let image = services::job_env()?.image;
    let state = sv_frame::thread_render_state::current().context("missing alternate state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let selector = m.u32_at(tls - 0x12d0)?;
    let pass = m.u64_at(tls - 0xe8)?;
    // A3: a populated TLS-A28h/A38h instance array composes the current
    // matrix per geometry, for both the planes and the draw transform.
    let instances = m.u32_at(tls - 0xa28)?;
    let camera = m.u64_at(tls - 32)? as usize;
    let route = bounds(m, tls)?;
    let overrides = [m.u32_at(tls - 4820)?, m.u32_at(tls - 4824)?];
    let hooks = [
        m.u64_at(tls - 2760)?,
        m.u64_at(tls - 2640)?,
        m.u64_at(tls - 2744)?,
        m.u64_at(tls - 2736)?,
    ];
    let controls = (
        m.u8_at(tls - 3399)?,
        m.u32_at(tls - 3444)?,
        m.u8_at(tls - 4286)?,
        m.u64_at(state + 0x121e0)?,
    );
    let (spans, tails) = split_modes(&draw.spans);
    let mut detail = format!(
        "alternate item={:x} drawable={:x} view={:x} input={} kind={} selector={selector} profile={profile} pass={pass:x} instances={instances} bounds={route:x?} spans={}/{} ",
        draw.item,
        draw.drawable,
        draw.view,
        p.input,
        p.kind,
        spans.len(),
        draw.spans.len()
    );
    let supported = p.input == 1
        && matches!(p.kind, 0 | 3)
        && (23..=26).contains(&p.job)
        && pass == 0
        && instances == 0
        && camera != 0
        && !matches!(route, Bounds::Unsupported(_))
        && matches!(selector, 1 | 3)
        && overrides == [u32::MAX; 2]
        && hooks == [0; 4]
        && controls.0 == 0
        && controls.1 != 5
        && controls.2 != 1
        && controls.3 == 0;
    if !supported {
        let callback = match route {
            Bounds::Unsupported(c) if c == m.global(CASCADE_BOUNDS) => {
                " callback=06347B00 needs TLS-11E0h world rows"
            }
            _ => "",
        };
        return Err(cascade_draw::MissingDraw(format!(
            "unsupported alternate selection controls={controls:x?} overrides={overrides:x?} hooks={hooks:x?}{callback} {detail}"
        ))
        .into());
    }
    let mut list = depth_techniques::List::cascade(image, profile);
    let mut materials = depth_materials::Summary::default();
    materials.set_planes(draw.planes);
    materials.capture_with(
        m,
        draw.item,
        draw.drawable,
        draw.view,
        &spans,
        list.setup_profile(),
        |item| list.capture(m, item),
    );
    list.describe(&mut detail);
    if !materials.complete_caster() {
        materials.describe(&mut detail);
    }
    let complete = materials.complete_caster() && list.complete_caster();
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if !complete {
        // Keep the inherited fixed state that the omitted passes would set.
        for packet in &packets {
            depth_fixed::advance(fixed, &packet.plan.fixed);
        }
        return Err(cascade_draw::MissingDraw(format!("incomplete alternate selection {detail}")).into());
    }
    let tail = (tails != 0).then(|| format!("{tails} mode4 tail spans need 00312A10 capture"));
    if packets.is_empty() {
        return Ok(match tail {
            Some(reason) => Outcome::Partial { draws: 0, reason: format!("{reason} {detail}") },
            None => Outcome::Empty,
        });
    }
    let batch = depth_transforms::Batch::fixed(draw.pair, &packets);
    packets = depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
    let transforms = batch.upload(&mut packets, |bytes| job::upload_depth_transforms(ctx, bytes));
    detail.push_str(&transforms.describe());
    detail.push_str(&depth_programs::prepare(&mut packets).describe());
    detail.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    for packet in &mut packets {
        match depth_storage::ordinary_storage::prepare(
            ctx,
            m,
            projection.context("missing projection")?,
            packet,
            None,
            false,
        ) {
            Ok(storage) => packet.storage = Some(storage),
            Err(e) => detail.push_str(&format!(
                " {} pass={} {e:#}",
                packet.plan.name, packet.plan.pass_ordinal
            )),
        }
    }
    let draws =
        caster_ordinary::record_prepared(ctx, image, raw, fixed, target, &mut packets, 1, &detail)?;
    if draws != packets.len() {
        return Ok(Outcome::Partial {
            draws,
            reason: format!("recorded {draws}/{} alternate draws {detail}", packets.len()),
        });
    }
    if let Some(reason) = tail {
        return Ok(Outcome::Partial { draws, reason: format!("{reason} {detail}") });
    }
    Ok(Outcome::Recorded(draws))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x90000;

    #[test]
    fn bounds_follow_the_installed_callback() -> Result<()> {
        let mut m = FakeMemory::default();
        assert_eq!(bounds(&m, TLS)?, Bounds::Untested);
        m.put_u64(TLS - 0x12c8, m.g(PLAIN_BOUNDS) as u64)?;
        assert_eq!(bounds(&m, TLS)?, Bounds::Plain);
        let cascade = m.g(CASCADE_BOUNDS);
        m.put_u64(TLS - 0x12c8, cascade as u64)?;
        assert_eq!(bounds(&m, TLS)?, Bounds::Unsupported(cascade));
        Ok(())
    }

    #[test]
    fn only_mode_zero_spans_are_recorded_in_call_order() {
        let span = |model, mode| AlternateSpan { model, start: 0, end: 1, mode };
        let (prefix, tails) = split_modes(&[span(3, 0), span(1, 4), span(3, 0)]);
        assert_eq!(prefix, [span(3, 0), span(3, 0)]);
        assert_eq!(tails, 1);
    }
}
