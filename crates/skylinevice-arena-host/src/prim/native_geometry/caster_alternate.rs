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
    /// Camera-relative current and previous 0469 records, the planes
    /// local_planes(camera, decode(current)) and the raw received pair.
    pub(crate) pair: depth_transform::AlternatePair,
    /// 00316860 calls in order, including repeated packed indices.
    pub(crate) spans: Vec<AlternateSpan>,
    /// 0032B052 special route: the 003324B0 instance count and the item's
    /// 128-byte records. None for child and ordinary member calls.
    pub(crate) special: Option<Special>,
}

/// The instanced form of 003324B0 (item+5Dh bit 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Special {
    /// `a19`: item+90h (037B0A20) or entry+12 (037B1660), passed to every
    /// DrawModelGeometryRanges as the instance count.
    pub(crate) count: u32,
    /// `(word_E383E9E, item+88h, item+90h)` as 00330780 bound them, for the
    /// instanced material whose storage owner consumes the rows directly.
    pub(crate) records: Option<(u16, usize, u32)>,
}

impl Special {
    /// Verbatim `count << 7` bytes from title memory (no layout decode).
    fn rows(&self, m: &dyn TitleMemory) -> Result<Option<(u16, Vec<[u8; 128]>)>> {
        let Some((semantic, address, count)) = self.records else {
            return Ok(None);
        };
        let mut rows = vec![[0u8; 128]; count as usize];
        m.read_gpu_input(address, rows.as_flattened_mut())?;
        Ok(Some((semantic, rows)))
    }
}

/// The ordinary storage owner binds the instance rows itself only for the
/// instanced dynamic-tint pass; other programs read the bind-table slot.
fn instanced(packet: &depth_techniques::Packet) -> bool {
    packet.plan.name == "standard_inst_dynamictint" && packet.plan.pass_ordinal == 19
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

/// 00316860 instance array: count `[TLS-A28h]` (00316C86 / 00318044),
/// current rows `[TLS-A38h]` (00316CA5 / 00318068) and previous rows
/// `[TLS-A30h]` (00316DE8 / 003180F5), 30h bytes (three vec4) per index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Instances {
    count: u32,
    current: usize,
    previous: usize,
}

impl Instances {
    fn read(m: &dyn TitleMemory, tls: usize) -> Result<Self> {
        Ok(Self {
            count: m.u32_at(tls - 0xa28)?,
            current: m.u64_at(tls - 0xa38)? as usize,
            previous: m.u64_at(tls - 0xa30)? as usize,
        })
    }

    /// 00316CC9: `+33h` is the index; flagged models (`+14h != 0` or
    /// `+35h & 1`) and an index at or above the count keep the received pair.
    fn rows(&self, m: &dyn TitleMemory, model: usize) -> Result<Option<(usize, usize)>> {
        let index = m.u8_at(model + 0x33)?;
        if m.u16_at(model + 0x14)? != 0
            || m.u8_at(model + 0x35)? & 1 != 0
            || u32::from(index) >= self.count
        {
            return Ok(None);
        }
        // Stock dereferences both bases unconditionally once the index is in range.
        if self.current == 0 || self.previous == 0 {
            return Err(cascade_draw::MissingDraw(format!(
                "alternate instance rows current={:x} previous={:x} count={} model={model:x}",
                self.current, self.previous, self.count
            ))
            .into());
        }
        let offset = usize::from(index) * 0x30;
        let at = |base: usize| {
            base.checked_add(offset)
                .ok_or_else(|| anyhow::anyhow!("alternate instance row overflow"))
        };
        Ok(Some((at(self.current)?, at(self.previous)?)))
    }
}

type ModelPairs = (
    std::collections::HashMap<usize, [u8; 128]>,
    std::collections::HashMap<usize, [[f32; 4]; 4]>,
);

/// Per-model pair and planes for a populated instance array; `None` for count 0.
fn instance_pairs(
    m: &dyn TitleMemory,
    camera: usize,
    instances: Instances,
    pair: &depth_transform::AlternatePair,
    spans: &[AlternateSpan],
) -> Result<Option<ModelPairs>> {
    if instances.count == 0 {
        return Ok(None);
    }
    let (mut pairs, mut planes) = ModelPairs::default();
    for span in spans {
        if pairs.contains_key(&span.model) {
            continue;
        }
        let composed = pair.instanced(m, camera, instances.rows(m, span.model)?)?;
        pairs.insert(span.model, composed.relative);
        planes.insert(span.model, composed.planes);
    }
    Ok(Some((pairs, planes)))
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
    // A3/A4: a populated TLS-A28h instance array composes the pair per
    // model, for both the planes and the draw transform.
    let instances = Instances::read(m, tls)?;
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
    let special = draw.special;
    let mut detail = format!(
        "alternate item={:x} drawable={:x} view={:x} input={} kind={} selector={selector} profile={profile} pass={pass:x} instances={} bounds={route:x?} spans={}/{} ",
        draw.item,
        draw.drawable,
        draw.view,
        p.input,
        p.kind,
        instances.count,
        spans.len(),
        draw.spans.len()
    );
    if let Some(special) = special {
        detail.push_str(&format!("special count={} records={:x?} ", special.count, special.records));
        // DrawModelGeometryRanges with no instances issues nothing.
        if special.count == 0 {
            return Ok(Outcome::Empty);
        }
    }
    let supported = p.input == 1
        && matches!(p.kind, 0 | 3)
        && (23..=26).contains(&p.job)
        && pass == 0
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
    // The special route keeps the incoming pair for culling and planes; the
    // TLS-A28h rows belong to 00316860 only (A4).
    let models = match special {
        Some(_) => None,
        None => instance_pairs(m, camera, instances, &draw.pair, &spans)?,
    };

    let mut list = depth_techniques::List::cascade(image, profile);
    let mut materials = depth_materials::Summary::default();
    materials.set_planes(draw.pair.planes);
    let pairs = models.map(|(pairs, planes)| {
        materials.set_model_planes(planes);
        pairs
    });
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
    // The special route draws every packet with its `a19` instance count.
    let count = special.map_or(1, |s| s.count);
    let batch = match &pairs {
        Some(pairs) => depth_transforms::Batch::per_model(pairs, &packets),
        None => depth_transforms::Batch::fixed(draw.pair.relative, &packets),
    };
    packets = depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
    let transforms = batch.upload(&mut packets, |bytes| job::upload_depth_transforms(ctx, bytes));
    detail.push_str(&transforms.describe());
    detail.push_str(&depth_programs::prepare(&mut packets).describe());
    detail.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    let mut rows = None;
    for packet in &mut packets {
        let instances = match special {
            Some(special) if instanced(packet) => {
                if rows.is_none() {
                    rows = Some(special.rows(m).map_err(|e| {
                        cascade_draw::MissingDraw(format!("special instance rows {e:#} {detail}"))
                    })?);
                }
                rows.as_ref().and_then(Option::as_ref).map(|(id, r)| (*id, r.as_slice()))
            }
            _ => None,
        };
        match depth_storage::ordinary_storage::prepare(
            ctx,
            m,
            projection.context("missing projection")?,
            packet,
            instances,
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
        caster_ordinary::record_prepared(ctx, image, raw, fixed, target, &mut packets, count, &detail)?;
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

    const CAMERA: usize = 0x20000;
    const CURRENT: usize = 0x30000;
    const PREVIOUS: usize = 0x31000;

    fn put_rows(m: &mut FakeMemory, at: usize, rows: &[[f32; 4]]) -> Result<()> {
        for (i, value) in rows.iter().flatten().enumerate() {
            m.put_f32(at + 4 * i, *value)?;
        }
        Ok(())
    }

    fn words(bytes: &[u8]) -> Vec<f32> {
        bytes.chunks_exact(4).map(|w| f32::from_le_bytes(w.try_into().unwrap())).collect()
    }

    /// Identity source planes at camera +5C0h, origin zero, instance count 2.
    fn scene() -> Result<(FakeMemory, depth_transform::AlternatePair)> {
        let mut m = FakeMemory::default();
        for i in 0..4 {
            m.put_f32(CAMERA + 0x5c0 + 20 * i, 1.)?;
        }
        m.put_u32(TLS - 0xa28, 2)?;
        m.put_u64(TLS - 0xa38, CURRENT as u64)?;
        m.put_u64(TLS - 0xa30, PREVIOUS as u64)?;
        // Index 1: current rotates +90 degrees about Z with scale 2 and
        // moves 5 along X; previous only moves -9 along X. 3x4 rows with the
        // translation in W (transposed at 00316D08..00316D1C).
        put_rows(&mut m, CURRENT + 0x30, &[[0., -2., 0., 5.], [2., 0., 0., 0.], [0., 0., 2., 0.]])?;
        put_rows(&mut m, PREVIOUS + 0x30, &[[1., 0., 0., -9.], [0., 1., 0., 0.], [0., 0., 1., 0.]])?;
        let received = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [1., 2., 3., 0.]];
        let pair = depth_transform::AlternatePair::new(&m, CAMERA, [received; 2])?;
        Ok((m, pair))
    }

    #[test]
    fn instance_rows_follow_count_index_and_model_flags() -> Result<()> {
        let (mut m, _) = scene()?;
        let instances = Instances::read(&m, TLS)?;
        assert_eq!(instances, Instances { count: 2, current: CURRENT, previous: PREVIOUS });
        let model = 0x40000;
        m.put_u8(model + 0x33, 1)?;
        assert_eq!(instances.rows(&m, model)?, Some((CURRENT + 0x30, PREVIOUS + 0x30)));
        m.put_u8(model + 0x35, 1)?;
        assert_eq!(instances.rows(&m, model)?, None, "+35h bit 0 keeps the received pair");
        m.put_u8(model + 0x35, 2)?;
        m.write(model + 0x14, &1u16.to_le_bytes())?;
        assert_eq!(instances.rows(&m, model)?, None, "+14h keeps the received pair");
        m.write(model + 0x14, &0u16.to_le_bytes())?;
        m.put_u8(model + 0x33, 2)?;
        assert_eq!(instances.rows(&m, model)?, None, "index == count keeps the received pair");
        m.put_u8(model + 0x33, 0)?;
        assert_eq!(instances.rows(&m, model)?, Some((CURRENT, PREVIOUS)));
        let missing = Instances { previous: 0, ..instances };
        assert!(missing.rows(&m, model).is_err());
        Ok(())
    }

    #[test]
    fn populated_instances_compose_pair_and_planes_per_model() -> Result<()> {
        let (mut m, pair) = scene()?;
        let (plain, flagged) = (0x40000, 0x41000);
        m.put_u8(plain + 0x33, 1)?;
        m.put_u8(flagged + 0x33, 1)?;
        m.put_u8(flagged + 0x35, 1)?;
        let span = |model| AlternateSpan { model, start: 0, end: 1, mode: 0 };
        let spans = [span(plain), span(flagged), span(plain)];
        let (pairs, planes) =
            instance_pairs(&m, CAMERA, Instances::read(&m, TLS)?, &pair, &spans)?.unwrap();
        assert_eq!((pairs.len(), planes.len()), (2, 2));
        // Current: rows are the instance columns normalised by |c0| = 2 applied
        // to the received rows, then the 002EB080 decode rescales by 2.
        // Translation 1 + 5 along X. Previous: translation 1 - 9.
        #[rustfmt::skip]
        let expected = [
            0., 2., 0., 0.,  -2., 0., 0., 0.,  0., 0., 2., 0.,  6., 2., 3., 1.,
            1., 0., 0., 0.,  0., 1., 0., 0.,  0., 0., 1., 0.,  -8., 2., 3., 1.,
        ];
        assert_eq!(words(&pairs[&plain]), expected);
        assert_eq!(
            planes[&plain],
            [[0., 2., 0., 0.], [-2., 0., 0., 0.], [0., 0., 2., 0.], [6., 2., 3., 1.]]
        );
        // Flagged model: the received pair and its planes, unchanged.
        assert_eq!(pairs[&flagged], pair.relative);
        assert_eq!(planes[&flagged], pair.planes);
        assert_eq!(pair.planes[3], [1., 2., 3., 1.]);
        Ok(())
    }

    #[test]
    fn zero_instance_count_keeps_the_received_pair_path() -> Result<()> {
        let (mut m, pair) = scene()?;
        m.put_u32(TLS - 0xa28, 0)?;
        let spans = [AlternateSpan { model: 0x40000, start: 0, end: 1, mode: 0 }];
        assert!(instance_pairs(&m, CAMERA, Instances::read(&m, TLS)?, &pair, &spans)?.is_none());
        Ok(())
    }

    #[test]
    fn special_rows_are_the_verbatim_item_records() -> Result<()> {
        let mut m = FakeMemory::default();
        let bytes: Vec<u8> = (0..=255u8).collect();
        m.write(0x50000, &bytes)?;
        let none = Special { count: 2, records: None };
        assert!(none.rows(&m)?.is_none());
        let special = Special { count: 2, records: Some((0x1234, 0x50000, 2)) };
        let (semantic, rows) = special.rows(&m)?.unwrap();
        assert_eq!(semantic, 0x1234);
        assert_eq!(rows.as_flattened(), bytes.as_slice());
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
