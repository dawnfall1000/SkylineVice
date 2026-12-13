//! Ordered scene inputs shared by 06405EC5 and 064056B6.
//! The caller owns access codes and the post-wait registration check.
use super::water_inputs::rotation_index;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::startup_resource_access::{Resolved, resolve};

const SCENE_COUNT: u32 = 0x0BDB_4714;
const SCENES: u32 = 0x0BDB_4720;
const STRIDE: usize = 0x460;
const CAPACITY: u32 = 0x0E7B_BC50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Input {
    pub(crate) key: usize,
    pub(crate) range: u64,
    pub(crate) scene: u32,
    pub(crate) index: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Snapshot {
    pub(crate) counts: Vec<u32>,
    pub(crate) pairs: Vec<[Input; 2]>,
}

fn address(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null base for +{offset:#x}");
    let start = base.checked_add(offset).context("RT address overflow")?;
    start.checked_add(width - 1).context("RT read overflow")?;
    Ok(start)
}

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(mem.u64_at(address(base, offset, 8)?)? as usize)
}

// Evaluate both sides before propagating an error. A broken A publication
// should not hide a second missing resource in B.
fn both<T>(a: Result<T>, b: Result<T>) -> Result<[T; 2]> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok([a, b]),
        (Err(a), Err(b)) => anyhow::bail!("A {a:#}, B {b:#}"),
        (Err(e), _) => Err(e.context("A")),
        (_, Err(e)) => Err(e.context("B")),
    }
}

fn input(
    mem: &dyn TitleMemory,
    tls: usize,
    shell: usize,
    indirect: bool,
    scene: u32,
    index: u32,
) -> Result<Input> {
    // rotation_index reads flags at +18h and possibly a qword at +20h.
    address(shell, 0x20, 8)?;
    let offset = rotation_index(mem, tls, shell, false)? * 8;
    let view = if indirect {
        let owner = pointer(mem, shell, offset)?;
        pointer(mem, owner, 0x28)?
    } else {
        pointer(mem, shell, 0x40 + offset)?
    };
    let key = pointer(mem, view, 8)?;
    let low = mem.u32_at(address(view, 0x12, 4)?)?;
    let high = mem.u16_at(address(view, 0x16, 2)?)?;
    Ok(Input {
        key,
        range: u64::from(low) | (u64::from(high) << 32),
        scene,
        index,
    })
}

fn read_scene(
    mem: &dyn TitleMemory,
    tls: usize,
    scene: u32,
    out: &mut Snapshot,
    failures: &mut Vec<String>,
) -> Result<()> {
    let offset = (scene as usize)
        .checked_mul(STRIDE)
        .context("scene offset overflow")?;
    let record = address(mem.global(SCENES), offset, STRIDE)?;
    let count = mem.u32_at(record + 0x10c)?;
    out.counts.push(count);
    if count == 0 {
        return Ok(());
    }
    let array = |field| {
        let base = pointer(mem, record, field)?;
        ensure!(base != 0, "null shell array at +{field:#x}");
        Ok(base)
    };
    let [first, second] = both(array(0x68), array(0x78))?;
    let pair = |index: u32| -> Result<Option<[Input; 2]>> {
        let slot = (index as usize).checked_mul(8).context("slot overflow")?;
        let [a, b] = both(pointer(mem, first, slot), pointer(mem, second, slot))?;
        if a == 0 || b == 0 {
            return Ok(None);
        }
        both(
            input(mem, tls, a, false, scene, index),
            input(mem, tls, b, true, scene, index),
        )
        .map(Some)
    };
    for index in 0..count {
        match pair(index) {
            Ok(Some(inputs)) => out.pairs.push(inputs),
            Ok(None) => (),
            Err(e) => failures.push(format!("scene {scene} pair {index} {e:#}")),
        }
    }
    Ok(())
}

pub(crate) fn snapshot(mem: &dyn TitleMemory, tls: usize) -> Result<Snapshot> {
    let count = mem.u32_at(mem.global(SCENE_COUNT))?;
    let mut out = Snapshot::default();
    let mut failures = Vec::new();
    for scene in 0..count {
        if let Err(e) = read_scene(mem, tls, scene, &mut out, &mut failures) {
            failures.push(format!("scene {scene} {e:#}"));
        }
    }
    ensure!(
        failures.is_empty(),
        "RT scene pairs {}",
        failures.join(", ")
    );
    Ok(out)
}

pub(crate) struct Bound {
    pub(crate) input: Input,
    pub(crate) resource: Option<Resolved>,
}

pub(crate) struct Acquired {
    pub(crate) counts: Vec<u32>,
    pub(crate) pairs: Vec<[Bound; 2]>,
}

pub(crate) fn acquire(mem: &dyn TitleMemory, tls: usize, image: usize) -> Result<Acquired> {
    bind(mem, snapshot(mem, tls)?, |key| resolve(image, key))
}

fn bind(
    mem: &dyn TitleMemory,
    snapshot: Snapshot,
    mut lookup: impl FnMut(u64) -> Option<Resolved>,
) -> Result<Acquired> {
    let mut pairs = Vec::with_capacity(snapshot.pairs.len());
    let mut failures = Vec::new();
    let mut resolved = 0usize;
    let mut bind_side = |input: Input| -> Result<Bound> {
        let key = input.key;
        // Native owners can publish by address without a guest registry id.
        let resource = if key == 0 { None } else { lookup(key as u64) };
        if resource.is_some() {
            resolved += 1;
        } else if key != 0 {
            let id = mem.u16_at(address(key, 0x12, 2)?)?;
            let capacity = mem.u16_at(mem.global(CAPACITY))?;
            ensure!(
                id.wrapping_sub(1) >= capacity,
                "missing registered key {key:#x} id {id} range {:#x}",
                input.range
            );
        }
        Ok(Bound { input, resource })
    };
    for [a, b] in snapshot.pairs {
        match both(bind_side(a), bind_side(b)) {
            Ok(pair) => pairs.push(pair),
            Err(e) => failures.push(format!("scene {} pair {} {e:#}", a.scene, a.index)),
        }
    }
    ensure!(
        failures.is_empty(),
        "RT scene counts {:?} resolved {resolved}/{} sides, {}",
        snapshot.counts,
        2 * (pairs.len() + failures.len()),
        failures.join(", ")
    );
    Ok(Acquired {
        counts: snapshot.counts,
        pairs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;

    fn inputs(keys: [[usize; 2]; 2]) -> Snapshot {
        Snapshot {
            counts: vec![2],
            pairs: keys
                .into_iter()
                .enumerate()
                .map(|(index, pair)| {
                    pair.map(|key| Input {
                        key,
                        scene: 0,
                        index: index as u32,
                        range: 42,
                    })
                })
                .collect(),
        }
    }

    #[test]
    fn keeps_native_only_leases_and_unclaimed_slots() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(CAPACITY), 4)?;
        mem.put_u32(0x30012, 5)?;
        let lease = std::sync::Arc::new(());
        let snapshot = inputs([[0x20000, 0x30000], [0, 0x20000]]);
        let acquired = bind(&mem, snapshot, |key| {
            (key == 0x20000).then(|| Resolved::Buffer {
                owner: "test",
                buffer: ash::vk::Buffer::null(),
                lease: lease.clone(),
            })
        })?;
        assert_eq!(acquired.counts, [2]);
        assert_eq!(acquired.pairs[1][1].input.index, 1);
        assert!(acquired.pairs[0][1].resource.is_none());
        assert!(acquired.pairs[1][0].resource.is_none());
        assert_eq!(std::sync::Arc::strong_count(&lease), 3);
        drop(acquired);
        assert_eq!(std::sync::Arc::strong_count(&lease), 1);
        Ok(())
    }

    #[test]
    fn reports_all_missing_registered_sides_including_capacity_id() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(CAPACITY), 4)?;
        mem.put_u32(0x20012, 1)?;
        mem.put_u32(0x30012, 4)?;
        let snapshot = inputs([[0x20000, 0x30000], [0x40000, 0x30000]]);
        let error = bind(&mem, snapshot, |key| {
            (key == 0x40000).then(|| Resolved::Buffer {
                owner: "test",
                buffer: ash::vk::Buffer::null(),
                lease: std::sync::Arc::new(()),
            })
        })
        .err()
        .expect("registered sides must resolve")
        .to_string();
        for part in [
            "resolved 1/4",
            "pair 0 A missing registered key 0x20000",
            "B missing registered key 0x30000",
            "pair 1 B",
        ] {
            assert!(error.contains(part), "{error}");
        }
        Ok(())
    }

    #[test]
    fn preserves_scene_order_holes_and_duplicate_views() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(SCENE_COUNT), 3)?;
        mem.put_u32(mem.g(0x0E7C_53BC), 5)?;
        for (scene, count) in [(0, 4), (2, 1)] {
            let record = mem.g(SCENES) + scene * STRIDE;
            mem.put_u32(record + 0x10c, count)?;
            mem.put_u64(record + 0x68, 0x20000)?;
            mem.put_u64(record + 0x78, 0x30000)?;
        }
        for index in [0, 3] {
            mem.put_u64(0x20000 + 8 * index, 0x40000)?;
            mem.put_u64(0x30000 + 8 * index, 0x50000)?;
        }
        // Either absent shell skips the entire pair, including its sibling.
        mem.put_u64(0x20008, u64::MAX)?;
        mem.put_u64(0x30010, u64::MAX)?;
        mem.put_u64(0x40048, 0x60000)?;
        mem.put_u32(0x50018, 2)?;
        mem.put_u64(0x50010, 0x70000)?;
        mem.put_u64(0x70028, 0x80000)?;
        mem.put_u64(0x60008, 0xabcdef0123456789)?;
        mem.put_u64(0x60012, 0xffff_1234_9876_5432)?;
        mem.put_u64(0x80008, 17)?;
        mem.put_u32(0x80012, 23)?;
        let out = snapshot(&mem, TLS)?;
        assert_eq!(out.counts, [4, 0, 1]);
        assert_eq!(
            out.pairs,
            [(0, 0), (0, 3), (2, 0)].map(|(scene, index)| [
                Input {
                    key: 0xabcdef0123456789,
                    range: 0x1234_9876_5432,
                    scene,
                    index
                },
                Input {
                    key: 17,
                    range: 23,
                    scene,
                    index
                },
            ])
        );
        Ok(())
    }

    #[test]
    fn reports_both_views_and_later_scene_failures() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(SCENE_COUNT), 2)?;
        let record = mem.g(SCENES);
        mem.put_u32(record + 0x10c, 2)?;
        mem.put_u64(record + 0x68, 0x20000)?;
        mem.put_u64(record + 0x78, 0x30000)?;
        mem.put_u64(0x20000, u64::MAX)?;
        mem.put_u64(0x30000, 0x40000)?;
        mem.put_u64(0x20008, 0x50000)?;
        mem.put_u64(0x30008, 0x60000)?;
        mem.put_u32(record + STRIDE + 0x10c, 1)?;
        let error = snapshot(&mem, TLS).unwrap_err().to_string();
        for part in [
            "scene 0 pair 0",
            "A RT address overflow",
            "B null base",
            "scene 0 pair 1",
            "scene 1",
            "+0x68",
            "+0x78",
        ] {
            assert!(error.contains(part), "{error}");
        }
        Ok(())
    }
}
