//! CPU-only exact VS/PS pair audit. Rows: pass ID, VS ordinal/blob, PS ordinal/blob;
//! use two empty cells for an absent stage. No shader payloads are emitted.
#[cfg(not(feature = "fxdb"))]
fn main() {
    eprintln!("menu_pass_io requires --features fxdb");
    std::process::exit(2);
}

#[cfg(feature = "fxdb")]
fn main() -> anyhow::Result<()> {
    audit::run()
}

#[cfg(feature = "fxdb")]
mod audit {
    use anyhow::{Context, Result, ensure};
    use std::{collections::BTreeMap, fs};
    use sv_shader::{Lowered, Options, StageInput, StageKey, fxdb, harness::sga::Sga, lower};

    fn stage<'a>(
        family: u8,
        ordinal: &str,
        blob: &Sga<'a>,
        vs: Option<(u32, &[u8])>,
    ) -> Result<StageInput<'a>> {
        fxdb::extracted_stage_input(
            StageKey {
                family,
                ordinal: ordinal.parse()?,
            },
            blob.header,
            blob.code,
            vs,
        )
    }

    fn emitted_link(vs: &Lowered, ps: &Lowered) -> Result<()> {
        let mut outputs = BTreeMap::new();
        for var in vs.outputs.iter().filter(|v| v.builtin.is_none()) {
            ensure!(
                outputs.insert(var.location, var.components).is_none(),
                "duplicate VS output Location {}",
                var.location
            );
        }
        let mut inputs = BTreeMap::new();
        for var in ps.inputs.iter().filter(|v| v.builtin.is_none()) {
            ensure!(
                inputs.insert(var.location, var.components).is_none(),
                "duplicate PS input Location {}",
                var.location
            );
            let components = outputs
                .get(&var.location)
                .with_context(|| format!("missing VS output Location {}", var.location))?;
            // sv-shader's generic user PARAM/VINTRP path emits float32 vectors.
            // Flat is on the fragment input and does not change location/shape.
            ensure!(
                *components == var.components,
                "Location {}: VS float{} vs PS float{}",
                var.location,
                components,
                var.components
            );
        }
        Ok(())
    }

    fn clean(s: String) -> String {
        s.replace(['\t', '\r', '\n'], " ")
    }

    fn verdict(v: &Result<Lowered>) -> String {
        match v {
            Ok(_) => "pass".into(),
            Err(e) => clean(format!("{e:#}")),
        }
    }

    pub fn run() -> Result<()> {
        let input = std::env::args_os()
            .nth(1)
            .context("usage: menu_pass_io pairs.tsv")?;
        let text = fs::read_to_string(input)?;
        let mut lines = text.lines();
        ensure!(
            lines.next() == Some("id\tvs\tvs_blob\tps\tps_blob\tvs_extension\tstride\twords"),
            "unexpected pair table schema"
        );
        println!(
            "id\tauthored_links\tauthored_unrouted\temitted_link\tvs_lower\tps_lower\tvs_inputs\tvs_outputs\tps_inputs\tfetch_contract\tresolved_attributes"
        );
        for row in lines {
            let fields: Vec<_> = row.split('\t').collect();
            let &[id, vs_ord, vs_path, ps_ord, ps_path, ext, stride, words] = fields.as_slice()
            else {
                anyhow::bail!("malformed row: {row}")
            };
            ensure!(
                vs_ord.is_empty() == vs_path.is_empty() && ps_ord.is_empty() == ps_path.is_empty(),
                "incomplete shader tuple: {row}"
            );
            if vs_ord.is_empty() {
                ensure!(ps_ord.is_empty(), "PS without VS for {id}");
                println!("{id}\t-\t-\tcompute-only\t-\t-\t-\t-\t-\t-\t-");
                continue;
            }
            let vs_bytes = fs::read(vs_path).with_context(|| format!("{id}: {vs_path}"))?;
            let vs_sga = Sga::parse(&vs_bytes)?;
            let vs_in = stage(0, vs_ord, &vs_sga, None);
            let ps_bytes = (!ps_ord.is_empty())
                .then(|| fs::read(ps_path))
                .transpose()?;
            let ps_in = if let Some(b) = ps_bytes.as_deref() {
                Some(stage(
                    1,
                    ps_ord,
                    &Sga::parse(b)?,
                    Some((vs_ord.parse()?, vs_sga.header)),
                ))
            } else {
                None
            };
            let (mut authored, mut unrouted) = (Vec::new(), Vec::new());
            if let Some(Ok(ps)) = &ps_in {
                for &(word, out) in &ps.interpolants {
                    let candidates: Vec<_> = vs_in
                        .as_ref()
                        .map(|vs| {
                            vs.outputs
                                .iter()
                                .copied()
                                .filter(|o| o & 0xff == word & 0xff)
                                .collect()
                        })
                        .unwrap_or_default();
                    match (out, candidates.as_slice()) {
                        (Some(o), &[only]) if only == o => {
                            authored.push(format!("{word:#010x}<-{o:#010x}"))
                        }
                        _ => {
                            unrouted.push(format!("{word:#010x} ({} candidates)", candidates.len()))
                        }
                    }
                }
            } else if let Some(Err(e)) = &ps_in {
                unrouted.push(clean(format!("reflection refused: {e:#}")));
            }
            let extension = (!ext.is_empty()).then(|| fs::read(ext)).transpose()?;
            let (fetches, host) = match vs_in
                .as_ref()
                .map(|vs| sv_shader::fetch::contract(vs, extension.as_deref()))
            {
                Ok(Ok(f)) => {
                    let host = if words.is_empty() {
                        ensure!(stride.is_empty(), "{id}: stride without declaration");
                        String::new()
                    } else {
                        ensure!(!f.is_empty(), "{id}: declaration without reflected fetches");
                        let words = words
                            .split(',')
                            .map(|s| u32::from_str_radix(s, 16))
                            .collect::<Result<Vec<_>, _>>()?;
                        let a = sv_shader::fetch::authored_attributes(
                            &f,
                            0,
                            &words,
                            &[stride.parse()?],
                        )
                        .with_context(|| {
                            format!("{id}: authored vertex layout incompatible with shader")
                        })?;
                        format!("{a:?}")
                    };
                    (format!("{f:?}"), host)
                }
                Ok(Err(e)) => {
                    ensure!(
                        words.is_empty(),
                        "{id}: cannot check declared layout: {e:#}"
                    );
                    (clean(format!("{e:#}")), String::new())
                }
                Err(e) => {
                    ensure!(
                        words.is_empty(),
                        "{id}: cannot reflect declared layout: {e:#}"
                    );
                    (String::new(), String::new())
                }
            };
            let opts = Options::default();
            let vs = vs_in.and_then(|s| lower(&s, &opts));
            let ps = ps_in.map(|s| s.and_then(|s| lower(&s, &opts)));
            let link = match (&vs, &ps) {
                (_, None) => "vertex-only".into(),
                (Ok(v), Some(Ok(p))) if unrouted.is_empty() => match emitted_link(v, p) {
                    Ok(()) => "pass".into(),
                    Err(e) => format!("mismatch: {e}"),
                },
                (Ok(_), Some(Ok(_))) => "authored routing unresolved".into(),
                _ => "lowering refused".into(),
            };
            let vs_inputs = vs
                .as_ref()
                .map(|v| {
                    format!(
                        "{:?}; fixed={:?}; fetch={:?}",
                        v.inputs, v.vertex_inputs, v.vertex_fetches
                    )
                })
                .unwrap_or_default();
            let vs_outputs = vs
                .as_ref()
                .map(|v| format!("{:?}", v.outputs))
                .unwrap_or_default();
            let ps_inputs = ps
                .as_ref()
                .and_then(|p| p.as_ref().ok())
                .map(|p| format!("{:?}", p.inputs))
                .unwrap_or_default();
            println!(
                "{id}\t{}\t{}\t{link}\t{}\t{}\t{vs_inputs}\t{vs_outputs}\t{ps_inputs}\t{fetches}\t{host}",
                authored.join("; "),
                unrouted.join("; "),
                verdict(&vs),
                ps.as_ref().map_or_else(|| "-".into(), verdict)
            );
        }
        Ok(())
    }
}
