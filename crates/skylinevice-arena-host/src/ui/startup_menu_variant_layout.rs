//! Ordinary Scaleform variant colour/factor inputs, keyed by the mounted
//! stage's proven engine semantics rather than compact copy-recipe ordering.
//! Keep the existing position conversion path (0x132 / 0x162) separate.
use anyhow::{Context, Result, ensure};
use sv_shader::fetch::{Attribute, Fetch, FetchSource, authored_attributes};

// FXDB extension remaps and fetch dataflow were checked for VS 48, 54, 106.
// This is the location convention of both the audited generic lowerer and
// the existing specialized menu shaders. Dither has only semantic 24.
const COLOUR: Fetch = Fetch {
    location: 1,
    source: FetchSource::EngineSemantic(24),
    components: 4,
};
const FACTOR: Fetch = Fetch {
    location: 2,
    source: FetchSource::EngineSemantic(25),
    components: 4,
};

fn variant_attributes(
    vs_ordinal: u32,
    flags: u8,
    declaration: &[u32],
    stride: u32,
) -> Result<[Option<Attribute>; 2]> {
    let fetches: &[Fetch] = match vs_ordinal {
        48 => &[COLOUR],
        54 | 106 => &[COLOUR, FACTOR],
        _ => anyhow::bail!("VS {vs_ordinal} has no audited Scaleform variant fetch contract"),
    };
    // Stream 0 only, as required by the existing draw owner. The shared
    // resolver validates exact semantics, format routes and stride bounds.
    let attributes = authored_attributes(fetches, flags, declaration, &[stride])?;
    let mut result = [None; 2];
    for attr in attributes {
        result[(attr.location - 1) as usize] = Some(attr);
    }
    Ok(result)
}

/// Resolve the non-position native vertex attributes from the engine recipe
/// already selected by the pipeline key. No console stream word is read.
///
/// # Safety
/// `recipe` must name a live interned declaration with a readable header and
/// `count` readable u32s at the owned array pointed to by `recipe+0x118`.
/// This is the same lifetime required by the draw's `PrebuildSpec::recipe`.
pub(crate) unsafe fn variant_recipe(
    vs_ordinal: u32,
    recipe: usize,
    stride: u32,
) -> Result<[Option<Attribute>; 2]> {
    ensure!(recipe != 0, "missing Scaleform authored vertex recipe");
    // 0012B22C/0012B36F: count; 0012B277: remap flag; 0012B247: words.
    let flags = unsafe { (recipe as *const u8).add(0x55).read() };
    ensure!(flags & 0x80 == 0, "remapped Scaleform vertex recipe");
    let count = usize::from(unsafe { (recipe as *const u8).add(0x54).read() });
    ensure!(
        (1..=52).contains(&count),
        "invalid Scaleform declaration count {count}"
    );
    let base = unsafe { ((recipe as *const u8).add(0x118) as *const usize).read_unaligned() };
    ensure!(base != 0, "missing Scaleform authored declaration array");
    let words: Vec<u32> = (0..count)
        .map(|i| unsafe { (base as *const u32).add(i).read_unaligned() })
        .collect();
    variant_attributes(vs_ordinal, flags, &words, stride)
        .context("Scaleform variant authored inputs")
}
