//! PO-25 row 170. 062B343F decrements the mode before comparing with two.
//! Modes one and two share the private half-resolution pair and 64-byte
//! accumulation record. The original tuple survives a private resolve.
use super::frame_contract::{PostFrame, PostTuple};
use super::live_env::{self, TargetOwner};
use super::rec_blur::{
    self, BankShape, BlurCamera, BlurDrawRequest, BlurFixedState, BlurOutcome, BlurParams, BlurRaw,
    BlurSourceFacts, CfgRoot, RawCall,
};
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::JobCtx;

const RAW: [u32; 5] = [0x062B3912, 0x062B3B67, 0x062B3BFC, 0x062B3C95, 0x062B3D27];
const SEED: [u32; 5] = [0x062B3627, 0x062B3B23, 0x062B3BB8, 0x062B3C51, 0x062B3CE6];
const RESOLVE: [u32; 5] = [0x062B3542, 0x062B3992, 0x062B3A01, 0x062B3A70, 0x062B3ADF];

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Seed(usize),
    Layer(usize, bool),
    Resolve(usize),
}

fn schedule(layers: &[BlurParams; 5]) -> Vec<Step> {
    let mut pending = false;
    let mut steps = Vec::new();
    for (i, p) in layers.iter().enumerate() {
        if !(p.strength() > 0.0) {
            continue;
        }
        // 062B35CA compares with one. 062B3644/3685/36C6/3707 compare with zero.
        let private = if i == 0 {
            p.first() == 1
        } else {
            p.first() != 0
        };
        if pending != private {
            steps.push(if private {
                Step::Seed(i)
            } else {
                Step::Resolve(i)
            });
            pending = private;
        }
        steps.push(Step::Layer(i, private));
    }
    if pending {
        steps.push(Step::Resolve(0));
    }
    steps
}

fn private_pair(image: usize, frame: &PostFrame) -> Result<PostTuple> {
    let read = |cell| -> Result<_> {
        let owner = TargetOwner::Keyed {
            cell,
            name: "private blur pair",
            creator: "03FCFED0",
        };
        // SAFETY: this is the live job image, with the two factory cells from 062B344A.
        let views =
            unsafe { live_env::attest_target(image, frame.frame.device_epoch, owner, frame) }?;
        let target = views.attachment("private blur")?.clone();
        let sampled = views.sampled("private blur")?.clone();
        // SAFETY: backing comes from the same locked factory snapshot. The
        // engine selects range 173 for this call before moving to 174 at row 172.
        let lease = unsafe {
            crate::startup_output::startup_transient_transition::acquire_transient_texture(
                image as *const u8,
                target.backing_identity,
                173,
            )
        }?;
        ensure!(
            lease.image == target.facts.fact().image,
            "private blur backing changed at {cell:08X}"
        );
        Ok((target, sampled))
    };
    let a = read(0x0B3D1240);
    let d = read(0x0B3D1248);
    let ((a, c), (d, f)) = match (a, d) {
        (Ok(a), Ok(d)) => (a, d),
        (a, d) => anyhow::bail!(
            "PO-25 private blur targets 0B3D1240 / 0B3D1248: {:?}, {:?}",
            a.err(),
            d.err()
        ),
    };
    ensure!(
        a.facts.fact().image != d.facts.fact().image,
        "private blur pair aliases one image"
    );
    // C/F carry explicit native sampled views of A/D. Both travel with
    // their respective targets when the raw pass swaps the tuple.
    Ok(PostTuple {
        a: Some(a),
        c: Some(c),
        d: Some(d),
        f: Some(f),
        ..Default::default()
    })
}

fn hdr_record(width: u32, height: u32, camera: BlurCamera, weights: [f32; 2]) -> [u8; 160] {
    let mut record = [0; 160];
    let mut put = |at: usize, x: f32| record[at..at + 4].copy_from_slice(&x.to_le_bytes());
    put(0, 1.0 / width.max(1) as f32);
    put(4, 1.0 / height.max(1) as f32);
    for (i, lane) in camera.depth_transform().into_iter().enumerate() {
        put(0x60 + 4 * i, lane);
    }
    put(0x98, weights[0]);
    put(0x9c, weights[1]);
    record
}

fn copy(
    ctx: &mut JobCtx<'_>,
    frame: &mut PostFrame,
    site: u32,
    src: &PostTuple,
    dst: &PostTuple,
    hdr: Option<(BlurCamera, [f32; 2])>,
) -> Result<()> {
    let source = src.source()?;
    let destination = dst.source()?;
    let alias = if src.g.is_none() {
        src.c.as_ref()
    } else {
        None
    };
    let sampled = alias.unwrap_or(source);
    ensure!(
        sampled.facts.fact().image != destination.facts.fact().image,
        "blur feedback loop at {site:08X}"
    );
    let (id, family, fixed, constants) = match hdr {
        None => (48, 1, BlurFixedState::Copy, [0; 160]),
        Some((camera, weights)) => {
            ensure!(
                !(weights[1] > 0.0),
                "SelectedShaderUnavailable: BlurFilters config 50 needs vignette ramp EA2C7FD4 at {site:08X}"
            );
            let f = BlurSourceFacts::of(source, alias.is_some());
            (
                49,
                0,
                BlurFixedState::HdrCopy,
                hdr_record(f.width, f.height, camera, weights),
            )
        }
    };
    let config = rec_blur::blur_config(id).context("missing blur copy configuration")?;
    let inputs = crate::startup_output::startup_blur_effect::blur_recipe_inputs()?;
    let program = rec_blur::join_program(&inputs.readiness, config)?;
    let raster = rec_blur::blur_ops()
        .raster()
        .context("missing BlurFilters raster")?;
    raster.draw(
        ctx,
        frame,
        &BlurDrawRequest {
            site,
            config,
            program,
            family,
            fixed,
            source,
            destination,
            depth_flag: false,
            depth_wrapper_absent: true,
            sampled_alias: alias,
            constants: &constants,
            level: None,
            taps: None,
        },
    )
}

pub(super) fn record(
    image: usize,
    ctx: &mut JobCtx<'_>,
    frame: &mut PostFrame,
    layers: &[BlurParams; 5],
    bank: BankShape,
) -> Result<BlurOutcome> {
    let steps = schedule(layers);
    if steps.is_empty() {
        return Ok(BlurOutcome::NoWork);
    }
    let camera = super::blur_camera::live()?;
    let mut scene = frame
        .state
        .staging
        .clone()
        .context("MissingPublication: PO-25 row 170 needs staging S at 03852F38")?;
    let mut private = if steps.iter().any(|s| matches!(s, Step::Seed(_))) {
        private_pair(image, frame)?
    } else {
        PostTuple::default()
    };
    let mut weights = [0.0; 2];
    let mut draws = 0;
    let mut published = 0;
    for step in steps {
        match step {
            Step::Seed(i) => {
                copy(ctx, frame, SEED[i], &scene, &private, None)?;
                weights = [0.0; 2];
                draws += 1;
            }
            Step::Layer(i, half) => {
                let p = &layers[i];
                let tuple = if half { &mut private } else { &mut scene };
                if half && i == 0 {
                    let facts = BlurSourceFacts::of(tuple.source()?, tuple.c.is_some());
                    let (regular, vignette) = rec_blur::general_accumulation(p, facts)?;
                    weights[0] += regular;
                    weights[1] += vignette;
                }
                let call = RawCall {
                    site: RAW[i],
                    raw: BlurRaw::from_raw(i as u32).context("blur layer")?,
                    tuple,
                    bank: Some(bank),
                    params: p,
                    cfg: CfgRoot::B3D14D8,
                    camera: Some(camera),
                };
                if let BlurOutcome::Drew {
                    draws: n,
                    published: swaps,
                } = rec_blur::blur_ops()
                    .raw_pass(ctx, frame, call)
                    .with_context(|| {
                        format!(
                            "PO-25 layer {i} kernel {} first {} strength {}",
                            p.kernel(),
                            p.first(),
                            p.strength()
                        )
                    })?
                {
                    draws += n;
                    if !half {
                        published += swaps;
                    }
                }
            }
            Step::Resolve(i) => {
                copy(
                    ctx,
                    frame,
                    RESOLVE[i],
                    &private,
                    &scene,
                    Some((camera, weights)),
                )?;
                draws += 1;
            }
        }
    }
    frame.state.staging = Some(scene);
    Ok(if draws == 0 {
        BlurOutcome::NoWork
    } else {
        BlurOutcome::Drew { draws, published }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Step::*;

    #[test]
    fn city162_layer_zero_uses_one_private_interval() {
        let mut p = [BlurParams::zeroed(); 5];
        p[0].set_strength(0.125);
        p[0].set_u8(2, 1);
        p[1].set_strength(f32::NAN);
        p[3].set_strength(-1.0);
        assert_eq!(schedule(&p), [Seed(0), Layer(0, true), Resolve(0)]);
        p[0].set_u8(2, 2);
        assert_eq!(schedule(&p), [Layer(0, false)]);
    }

    #[test]
    fn private_layers_share_pair_until_a_live_direct_layer() {
        let mut p = [BlurParams::zeroed(); 5];
        for (i, selector) in [(0, 1), (2, 2), (3, 0), (4, 1)] {
            p[i].set_strength(0.125);
            p[i].set_u8(2, selector);
        }
        assert_eq!(
            schedule(&p),
            [
                Seed(0),
                Layer(0, true),
                Layer(2, true),
                Resolve(3),
                Layer(3, false),
                Seed(4),
                Layer(4, true),
                Resolve(0)
            ]
        );
    }

    #[test]
    fn hdr_constants_keep_the_two_sums_and_camera_depth_lanes() {
        let camera = BlurCamera {
            near: 1.0,
            far: 2.0,
            perspective: true,
            data_6f0: [0.5, 0.25],
            vector_550: [0.0; 4],
        };
        let record = hdr_record(8, 4, camera, [1.5, 0.0]);
        let lane = |i: usize| f32::from_le_bytes(record[i..i + 4].try_into().unwrap());
        assert_eq!([lane(0), lane(4)], [0.125, 0.25]);
        assert_eq!(
            [lane(0x60), lane(0x64), lane(0x68), lane(0x6c)],
            [0.5, 0.25, -2.0, -2.0]
        );
        assert_eq!([lane(0x98), lane(0x9c)], [1.5, 0.0]);
    }
}
