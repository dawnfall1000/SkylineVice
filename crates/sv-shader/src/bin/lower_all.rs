//! Batch driver: lower every inventory program of the local dump and write a pass/fail TSV.
//!
//! Inputs come from `tools/shader/extract_inventory.py`, which reads the local `shaders.rpf` and writes
//! `target/shader-cache/in/manifest.tsv` plus one `*.sga` blob per unique program (all under the gitignored
//! `target/`; payloads are never committed).
//!
//! ```text
//! lower_all [--manifest <tsv>] [--out <dir>] [--report <tsv>] [--jobs N] [--filter <substr>] [--limit N]
//!           [--interp] [--spirv-val <path>] [--target-env vulkan1.3] [--fragment-quad-control]
//!           [--retail-terrain-r16] [--mesh]
//! ```
//! `--mesh` adds a `mesh_lower` column (before `archive_offset`): family-0 fast-launch NGG stages
//! (`VGT_SHADER_STAGES_EN 0x82030`) go through `ngg::lower_mesh_stage` (MeshEXT, workgroup 128) and the result
//! is reported there (`pass ...` / `FAIL ...`; `-` for every other stage). The `lower` column keeps the vertex
//! path verdict, which refuses these stages on purpose. Mesh modules are written as `<stem>-mesh.spv`.
//! Per program: decode (strict RDNA2 decoder + reachability), static opcode gaps against the interpreter tables,
//! lowering through `harness::adapter::lower`, built-in SPIR-V structural check, external `spirv-val` (when
//! present), optional interpreter smoke run. Writes `<out>/spv/*.spv`, `<report>` and `<out>/gaps.tsv`.
//! Exit code 0 even when programs fail (the TSV is the result); non-zero only on driver/IO errors.
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use sv_shader::StageKey;
use sv_shader::decode::decode_program_general;
use sv_shader::harness::adapter::{LowerInput, lower_pair, lower_with_reflection};
use sv_shader::reflect::{ReflectOptions, StorageImageFormat};
use sv_shader::harness::refinterp::{self, Env, Outcome, SparseMem};
use sv_shader::harness::sga::{Sga, Stage};
use sv_shader::harness::spvcheck::{self, ExtResult};

struct Args {
    manifest: PathBuf,
    out: PathBuf,
    report: PathBuf,
    jobs: usize,
    filter: Option<String>,
    limit: usize,
    interp: bool,
    spirv_val: Option<PathBuf>,
    target_env: String,
    single_sample_adjust: bool,
    fragment_quad_control: bool,
    retail_terrain_r16: bool,
    mesh: bool,
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        manifest: "target/shader-cache/in/manifest.tsv".into(),
        out: "target/shader-cache".into(),
        report: "target/shader-cache/lower-report.tsv".into(),
        jobs: std::thread::available_parallelism().map_or(2, |n| n.get().min(8)),
        filter: None,
        limit: usize::MAX,
        interp: false,
        spirv_val: spvcheck::find_spirv_val(),
        target_env: "vulkan1.3".into(),
        single_sample_adjust: false,
        fragment_quad_control: false,
        retail_terrain_r16: false,
        mesh: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || it.next().with_context(|| format!("{k} needs a value"));
        match k.as_str() {
            "--manifest" => a.manifest = val()?.into(),
            "--out" => a.out = val()?.into(),
            "--report" => a.report = val()?.into(),
            "--jobs" => a.jobs = val()?.parse()?,
            "--filter" => a.filter = Some(val()?),
            "--limit" => a.limit = val()?.parse()?,
            "--interp" => a.interp = true,
            "--single-sample-adjust" => a.single_sample_adjust = true,
            "--retail-terrain-r16" => a.retail_terrain_r16 = true,
            "--mesh" => a.mesh = true,
            "--fragment-quad-control" | "--quad-control" => a.fragment_quad_control = true,
            "--spirv-val" => a.spirv_val = Some(val()?.into()),
            "--target-env" => a.target_env = val()?,
            other => bail!("unknown argument {other}"),
        }
    }
    if let Some(tool) = &a.spirv_val {
        anyhow::ensure!(tool.is_file(), "SPIR-V validator not found at {} (check --spirv-val or SPIRV_VAL)", tool.display());
        a.spirv_val = Some(tool.canonicalize().with_context(|| format!("resolve validator {}", tool.display()))?);
    }
    Ok(a)
}

#[derive(Clone, Debug, Default)]
struct Entry {
    key: String,
    family: u8,
    ordinal: u32,
    program: String,
    effect: String,
    member: String,
    blob: PathBuf,
    vertex: Option<(u32, PathBuf)>,
}

fn read_manifest(p: &Path) -> Result<Vec<Entry>> {
    let text = fs::read_to_string(p).with_context(|| format!("manifest {} (run tools/shader/extract_inventory.py)", p.display()))?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().context("empty manifest")?.split('\t').collect();
    let col = |n: &str| head.iter().position(|h| *h == n).with_context(|| format!("manifest column {n}"));
    let (ck, cf, co, cp, ce, cb, cm, cv, cvb) = (
        col("key")?, col("family")?, col("ordinal")?, col("program")?, col("effect")?, col("blob")?,
        col("archive_offset")?, col("vertex_ordinal")?, col("vertex_blob")?,
    );
    let base = p.parent().unwrap_or(Path::new("."));
    let mut v = vec![];
    for (n, line) in lines.enumerate().filter(|(_, l)| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        anyhow::ensure!(f.len() == head.len(), "bad manifest row {}", n + 2);
        let (_, member) = f[cm].split_at_checked(2).context("bad archive offset")?;
        anyhow::ensure!(f[cm].starts_with("0x") && u64::from_str_radix(member, 16).is_ok(), "bad archive offset");
        anyhow::ensure!(f[ck].len() == 16 && u64::from_str_radix(f[ck], 16).is_ok(), "bad FXDB key");
        let vertex = if f[cv].is_empty() && f[cvb].is_empty() {
            None
        } else {
            anyhow::ensure!(!f[cvb].is_empty(), "missing vertex blob on row {}", n + 2);
            Some((f[cv].parse()?, base.join(f[cvb])))
        };
        v.push(Entry {
            key: f[ck].into(),
            family: f[cf].parse()?,
            ordinal: f[co].parse()?,
            program: f[cp].into(),
            effect: f[ce].into(),
            member: member.into(),
            blob: base.join(f[cb]),
            vertex,
        });
    }
    Ok(v)
}

#[derive(Default)]
struct Row {
    cols: Vec<String>,
    gaps: Vec<String>,
}

fn clean(s: impl AsRef<str>) -> String {
    s.as_ref().replace(['\t', '\n', '\r'], " ").chars().take(200).collect()
}

fn terrain_reflection(e: &Entry, code: &[u8], enabled: bool) -> Result<ReflectOptions> {
    let mut reflection = ReflectOptions::default();
    // Same retail producer and byte identities as startup_row181_terrain_indirection.
    let expected = match (e.ordinal, e.key.as_str()) {
        (2691, "88cb6e80b88995f1") => 0x253e_892c_bac9_6fee,
        (2692, "42cfd9f09c5b7c0d") => 0xaac2_8ac7_1e66_7fbe,
        (2693, "6fe756efc8206bcb") => 0xc646_a3d3_e3d9_288d,
        (2694, "d4600fadc5c7c592") => 0x17fe_f690_8247_26ff,
        _ => return Ok(reflection),
    };
    if enabled && e.family == 5 && e.member == "40000" && e.effect == "terrain_indirection_texture" {
        anyhow::ensure!(sv_shader::fnv1a64(code) == expected, "retail terrain R16 contract code hash mismatch");
        reflection.storage_formats.insert("USER[0]{0x10}+0x0[]".into(), StorageImageFormat::R16Uint);
    }
    Ok(reflection)
}

fn write_validate(module: &sv_shader::Lowered, path: &Path, a: &Args, ext: Option<&Path>) -> (usize, String, String) {
    let bytes = spvcheck::bytes_from_words(&module.spirv);
    let rep = spvcheck::check_module(&module.spirv);
    let chk = if rep.ok() { "pass".to_string() } else { format!("FAIL {}", clean(rep.errors.join("; "))) };
    let write = fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).and_then(|_| fs::write(path, &bytes));
    let val = match (write, ext) {
        (Err(x), _) => format!("FAIL write: {x}"),
        (Ok(()), None) => "skipped".into(),
        (Ok(()), Some(t)) => match spvcheck::run_external(t, path, &a.target_env) {
            ExtResult::Pass => "pass".into(),
            ExtResult::Skipped => "skipped".into(),
            ExtResult::Fail(m) => format!("FAIL {}", clean(m)),
        },
    };
    (bytes.len(), chk, val)
}

fn process(e: &Entry, a: &Args, ext: Option<&Path>) -> Row {
    let stage = Stage::from_family(e.family);
    let mut r = Row::default();
    let mut c = vec![e.key.clone(), stage.tag(), e.ordinal.to_string(), clean(&e.program), clean(&e.effect)];
    let blob = match fs::read(&e.blob) {
        Ok(b) => b,
        Err(x) => {
            c.extend(["-".into(), "-".into(), format!("FAIL blob: {x}")]);
            c.extend(std::iter::repeat_n("-".to_string(), 9 + usize::from(a.mesh)));
            r.cols = c;
            return r;
        }
    };
    let sga = match Sga::parse(&blob) {
        Ok(s) => s,
        Err(x) => {
            c.extend(["-".into(), "-".into(), format!("FAIL sga: {x}")]);
            c.extend(std::iter::repeat_n("-".to_string(), 9 + usize::from(a.mesh)));
            r.cols = c;
            return r;
        }
    };
    // decode
    let prog = decode_program_general(sga.code).and_then(|p| sv_shader::cfg::build(&p).map(|cfg| (p, cfg)));
    let (n_ins, decode) = match &prog {
        Ok((_, cfg)) => (cfg.blocks.iter().map(|b| b.last - b.first + 1).sum::<usize>().to_string(), "pass".to_string()),
        Err(x) => ("-".into(), format!("FAIL {}", clean(x.to_string()))),
    };
    c.push(sga.code.len().to_string());
    c.push(n_ins);
    c.push(decode);
    // static gaps against the interpreter's tables
    let mut first_gap = String::from("-");
    if let Ok((p, cfg)) = &prog {
        let mut seen = std::collections::BTreeSet::new();
        for b in &cfg.blocks {
            for i in &p.ins[b.first..=b.last] {
                if let Some(g) = refinterp::unsupported_reason(i) {
                    seen.insert(g);
                }
            }
        }
        if let Some(g) = seen.iter().next() {
            first_gap = g.clone();
        }
        r.gaps = seen.into_iter().collect();
    }
    // lower
    let lowered = (|| {
        let vertex = e.vertex.as_ref().map(|(_, p)| fs::read(p)
            .with_context(|| format!("paired VS {}", p.display()))).transpose()?;
        let vertex = vertex.as_deref().map(Sga::parse).transpose()?;
        let input = LowerInput {
            key: StageKey { family: e.family, ordinal: e.ordinal },
            program_name: &e.program,
            header: sga.header,
            code: sga.code,
            vertex_header: e.vertex.as_ref().zip(vertex.as_ref()).map(|((ord, _), v)| (*ord, v.header)),
        };
        let opts = sv_shader::Options {
            single_sample_adjust_ballot: a.single_sample_adjust,
            fragment_quad_control: a.fragment_quad_control,
            ..Default::default()
        };
        let reflection = terrain_reflection(e, sga.code, a.retail_terrain_r16)?;
        match lower_with_reflection(&input, opts.clone(), &reflection) {
            Ok(l) => Ok((l, None)),
            Err(err) => match (err.downcast_ref::<sv_shader::Unsupported>(), vertex) {
                (Some(cause), Some(vs)) if cause.reason == sv_shader::MIXED_VARYING_REFUSAL => {
                    let (vs, ps) = lower_pair(&input, vs.code, opts)?;
                    Ok((ps, Some(vs)))
                }
                _ => Err(err),
            },
        }
    })();
    let (lower_s, spv_bytes, chk, val, reflection, workgroup);
    match lowered {
        Ok((l, paired_vs)) => {
            lower_s = "pass".to_string();
            let descs: Vec<_> = l.descriptors.iter().map(|d| {
                let mut text = format!("{}:{}:{:?}:{}", d.set, d.binding, d.kind, d.source.key());
                if d.detail != sv_shader::BindingDetail::Single {
                    use std::fmt::Write as _;
                    let _ = write!(text, ":{:?}", d.detail);
                }
                text
            }).collect();
            let mut requires = String::new();
            if l.requires_fragment_quad_control {
                requires.push_str("; requires=shaderQuadControl+shaderMaximalReconvergence");
            }
            if l.requires_compute_derivative_group_linear() {
                requires.push_str("; requires=computeDerivativeGroupLinear");
            }
            if l.requires_fragment_pixel_interlock() {
                requires.push_str("; requires=fragmentShaderPixelInterlock");
            }
            if l.requires_explicit_gather_lod() {
                requires.push_str("; requires=VK_AMD_texture_gather_bias_lod+boundImageFormat");
            }
            let spv_dir = a.out.join("spv");
            let stem = format!("{}-{}-{}-{}", e.member, stage.tag(), e.ordinal, e.key);
            let pair_name = paired_vs.as_ref().map(|vs| format!("{stem}-paired-vs-{}.spv", vs.key.ordinal));
            let pair_note = pair_name.as_ref().map_or_else(String::new, |name| format!("; paired_vs={name}"));
            reflection = format!("push={}d; in={}; out={}; descriptors=[{}]{requires}{pair_note}",
                l.push.dwords, l.inputs.len(), l.outputs.len(), descs.join(","));
            workgroup = l.workgroup.map_or_else(|| "-".into(), |[x, y, z]| format!("{x}x{y}x{z}"));
            let (len, mut check, mut validate) = write_validate(&l, &spv_dir.join(format!("{stem}.spv")), a, ext);
            if let Some((vs, name)) = paired_vs.as_ref().zip(pair_name) {
                let (_, vs_check, vs_val) = write_validate(vs, &spv_dir.join(name), a, ext);
                if vs_check != "pass" && check == "pass" { check = vs_check; }
                if vs_val.starts_with("FAIL") && !validate.starts_with("FAIL") { validate = vs_val; }
                else if vs_val == "skipped" && validate == "pass" { validate = vs_val; }
            }
            (spv_bytes, chk, val) = (len.to_string(), check, validate);
        }
        Err(x) => {
            lower_s = format!("FAIL {}", clean(format!("{x:#}")));
            reflection = "-".into();
            workgroup = "-".into();
            spv_bytes = "-".into();
            chk = "-".into();
            val = "-".into();
        }
    }
    c.extend([lower_s, spv_bytes, chk, val]);
    // interpreter smoke
    let (mut interp, mut retired) = ("-".to_string(), "-".to_string());
    if a.interp {
        if let Ok((p, _)) = &prog {
            let wg = sga.workgroup().filter(|w| w.iter().all(|x| *x > 0)).unwrap_or([64, 1, 1]);
            let meta = refinterp::smoke_meta(wg, 8192, 0);
            let mut env = Env { mem: SparseMem::new(u64::from_str_radix(&e.key, 16).unwrap_or(1)), ..Default::default() };
            interp = match refinterp::run(p, &meta, &mut env) {
                Ok(Outcome::Ended) => "pass".into(),
                Ok(Outcome::Budget) => "budget".into(),
                Err(x) => format!("FAIL {}", clean(x.to_string())),
            };
            retired = env.retired.to_string();
        }
    }
    c.extend([interp, retired, first_gap, workgroup, reflection]);
    if a.mesh {
        c.push(mesh_column(e, &sga, a, ext));
    }
    r.cols = c;
    r
}

/// `--mesh`: the MeshEXT verdict of a family-0 fast-launch NGG stage, `-` for any other stage.
fn mesh_column(e: &Entry, sga: &Sga<'_>, a: &Args, ext: Option<&Path>) -> String {
    if e.family != 0 {
        return "-".into();
    }
    let key = StageKey { family: e.family, ordinal: e.ordinal };
    let input = match sv_shader::fxdb::extracted_stage_input(key, sga.header, sga.code, None) {
        Ok(input) => input,
        Err(x) => return format!("FAIL input: {}", clean(format!("{x:#}"))),
    };
    if !sv_shader::ngg::is_fast_launch(&input) {
        return "-".into();
    }
    match sv_shader::ngg::lower_mesh_stage(&input, &sv_shader::Options::default()) {
        Ok(m) => {
            let l = &m.lowered;
            let stem = format!("{}-{}-{}-{}-mesh", e.member, Stage::from_family(e.family).tag(), e.ordinal, e.key);
            let (_, check, val) = write_validate(l, &a.out.join("spv").join(format!("{stem}.spv")), a, ext);
            let verdict = if check.starts_with("FAIL") || val.starts_with("FAIL") { "FAIL" } else { "pass" };
            let [x, y, z] = l.workgroup.unwrap_or_default();
            format!(
                "{verdict} stage={:?}; wg={x}x{y}x{z}; v={} p={}; push={}d {:?}; zero_bits={:x?}; descriptors={}; out={}; spv_check={check}; spirv_val={val}",
                l.stage, m.max_vertices, m.max_primitives, l.push.dwords,
                l.push.fields.iter().map(|f| (f.name.as_str(), f.at, f.dwords)).collect::<Vec<_>>(),
                m.required_zero_user_bits, l.descriptors.len(), l.outputs.len()
            )
        }
        Err(x) => format!("FAIL {}", clean(format!("{x:#}"))),
    }
}

fn main() -> Result<()> {
    let a = parse_args()?;
    let mut entries = read_manifest(&a.manifest)?;
    if let Some(f) = &a.filter {
        entries.retain(|e| e.program.contains(f.as_str()) || e.effect.contains(f.as_str()) || e.key.contains(f.as_str()));
    }
    entries.truncate(a.limit);
    fs::create_dir_all(&a.out)?;
    let ext = a.spirv_val.clone();
    eprintln!(
        "lower_all: {} programs, {} jobs, spirv-val: {}, interp: {}",
        entries.len(),
        a.jobs,
        ext.as_ref().map_or("not found (external validation skipped)".to_string(), |p| p.display().to_string()),
        a.interp
    );
    let rows: Vec<Row> = {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let slots: Vec<std::sync::Mutex<Option<Row>>> = entries.iter().map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|s| {
            for _ in 0..a.jobs.max(1) {
                s.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if k >= entries.len() {
                            break;
                        }
                        // A panic in one program must not take the batch down.
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| process(&entries[k], &a, ext.as_deref())))
                            .unwrap_or_else(|_| {
                                let mut c = vec![entries[k].key.clone(), Stage::from_family(entries[k].family).tag(), entries[k].ordinal.to_string(), clean(&entries[k].program), clean(&entries[k].effect)];
                                c.extend(["-".into(), "-".into(), "FAIL panic".into()]);
                                c.extend(std::iter::repeat_n("-".to_string(), 9 + usize::from(a.mesh)));
                                Row { cols: c, gaps: vec![] }
                            });
                        *slots[k].lock().unwrap() = Some(r);
                    }
                });
            }
        });
        slots.into_iter().map(|m| m.into_inner().unwrap().unwrap_or_default()).collect()
    };
    let mut tsv = String::from(
        "key\tstage\tordinal\tprogram\teffect\tcode_len\tn_ins\tdecode\tlower\tspv_bytes\tspv_check\tspirv_val\tinterp\tinterp_retired\tfirst_gap\tworkgroup\treflection",
    );
    tsv.push_str(if a.mesh { "\tmesh_lower\tarchive_offset\n" } else { "\tarchive_offset\n" });
    let mut gap_programs: BTreeMap<String, usize> = BTreeMap::new();
    let mut tally: BTreeMap<&str, [usize; 3]> = BTreeMap::new(); // pass, fail, other per column
    for (r, entry) in rows.iter().zip(&entries) {
        tsv.push_str(&r.cols.join("\t"));
        tsv.push_str("\t0x");
        tsv.push_str(&entry.member);
        tsv.push('\n');
        for g in &r.gaps {
            *gap_programs.entry(g.clone()).or_default() += 1;
        }
        let mesh_col = [("mesh_lower", 17)];
        let columns = [("decode", 7), ("lower", 8), ("spv_check", 10), ("spirv_val", 11), ("interp", 12)];
        for (name, idx) in columns.iter().chain(if a.mesh { &mesh_col[..] } else { &[] }).copied() {
            let v = r.cols.get(idx).map_or("-", |s| s.as_str());
            let t = tally.entry(name).or_default();
            // `mesh_lower` carries its reflection after the verdict word.
            if v == "pass" || (name == "mesh_lower" && v.starts_with("pass ")) { t[0] += 1 } else if v.starts_with("FAIL") { t[1] += 1 } else { t[2] += 1 }
        }
    }
    if let Some(p) = a.report.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(&a.report, tsv)?;
    let mut gaps: Vec<_> = gap_programs.into_iter().collect();
    gaps.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    let mut g = String::from("interpreter_gap\tprograms\n");
    for (k, n) in &gaps {
        g.push_str(&format!("{k}\t{n}\n"));
    }
    fs::write(a.out.join("gaps.tsv"), g)?;
    for (k, [p, f, o]) in &tally {
        eprintln!("{k:10} pass {p:4}  fail {f:4}  skipped/not-run {o:4}");
    }
    eprintln!("report: {}  gaps: {}", a.report.display(), a.out.join("gaps.tsv").display());
    Ok(())
}
