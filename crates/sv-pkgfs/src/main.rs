use std::{
    io::{self, Write},
    path::Path,
    time::Instant,
};
use sv_pkgfs::{Package, Stat};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).peekable();
    let cache = if args.peek().is_some_and(|x| x == "--index") {
        args.next();
        Some(args.next().ok_or("missing index path")?)
    } else {
        None
    };
    let action = args.next().ok_or(
        "usage: pkgfs [--index FILE] {tree|ls|stat|read|extents|range|layout|verify|bench} PKG [PATH [OFFSET [LENGTH]]]",
    )?;
    let file = args.next().ok_or("missing package path")?;
    let path = args.next().unwrap_or_default();
    let start = Instant::now();
    let pkg = Package::open_cached(file, cache.as_deref().map(Path::new))?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let stat = |out: &mut dyn Write, p: &str, s: Stat| {
        writeln!(out, "{}\t{:x}\t{:x}\t{}", s.size, s.attributes, s.mode, p)
    };
    match action.as_str() {
        "tree" => {
            for (p, s) in pkg.entries() {
                stat(&mut out, p, s)?;
            }
        }
        "ls" => {
            for (p, s) in pkg.list_dir(&path)? {
                stat(&mut out, p, s)?;
            }
        }
        "stat" => stat(&mut out, &path, pkg.stat(&path)?)?,
        "read" => {
            let mut off = args
                .next()
                .map(|x| x.parse::<u64>())
                .transpose()?
                .unwrap_or(0);
            let mut left = args
                .next()
                .map(|x| x.parse::<u64>())
                .transpose()?
                .unwrap_or(u64::MAX);
            let mut buf = vec![0; 1 << 20];
            while left != 0 {
                let size = left.min(buf.len() as u64) as usize;
                let n = pkg.read(&path, off, &mut buf[..size])?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                off += n as u64;
                left -= n as u64;
            }
        }
        "extents" => {
            let kinds = ["raw", "kraken", "sparse"];
            for x in pkg.extents(&path)? {
                writeln!(
                    out,
                    "{:#x}\t{:#x}\t{:#x}\t{:#x}\t{}\t{:#x}\t{:#x}\t{:#x}",
                    x.member_offset,
                    x.length,
                    x.package_offset,
                    x.stored_length,
                    kinds.get(x.kind as usize).unwrap_or(&"?"),
                    x.codec_flags,
                    x.block_skip,
                    x.split
                )?;
            }
        }
        "range" => match pkg.package_range(&path)? {
            Some((at, n)) => writeln!(out, "{at:#x}\t{n:#x}\t{path}")?,
            None => return Err(format!("{path}: not stored raw and contiguous").into()),
        },
        "layout" => {
            writeln!(out, "size\traw\tkraken\tsparse\tkraken_bytes\tcontiguous_raw\tpath")?;
            for m in pkg.layout() {
                let contiguous = pkg.package_range(m.path).ok().flatten().is_some();
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    m.size,
                    m.raw_blocks,
                    m.kraken_blocks,
                    m.sparse_blocks,
                    m.kraken_bytes,
                    u8::from(contiguous),
                    m.path
                )?;
            }
        }
        "verify" => {
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
            let bad = pkg.verify_compressed(threads, &|done, total| {
                eprintln!("verify: {done}/{total} blocks ({:.1}s)", start.elapsed().as_secs_f64());
            });
            for (i, member, err) in &bad {
                writeln!(out, "{i}\t{member}\t{err}")?;
            }
            writeln!(
                out,
                "verify: {} failing Kraken blocks; {:.1}s",
                bad.len(),
                start.elapsed().as_secs_f64()
            )?;
        }
        "bench" => {
            let n = args
                .next()
                .map(|x| x.parse::<u64>())
                .transpose()?
                .unwrap_or(1000);
            let len = args
                .next()
                .map(|x| x.parse::<usize>())
                .transpose()?
                .unwrap_or(65536);
            if n == 0 || len == 0 || len > 16 << 20 {
                return Err("invalid count or read length".into());
            }
            let size = pkg.stat(&path)?.size;
            if size < len as u64 {
                return Err("member smaller than read length".into());
            }
            let mut buf = vec![0; len];
            let open = start.elapsed();
            let t = Instant::now();
            let mut rng = 0x5df309ca13ac3427u64;
            for _ in 0..n {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let off = rng % (size - len as u64 + 1);
                if pkg.read(&path, off, &mut buf)? != len {
                    return Err("short benchmark read".into());
                }
                std::hint::black_box(&buf);
            }
            let elapsed = t.elapsed().as_secs_f64();
            writeln!(
                out,
                "open={:.3}s; {n} x {len} unaligned bytes in {elapsed:.3}s = {:.2} MiB/s, {:.1} IOPS (single-thread; OS cache uncontrolled)",
                open.as_secs_f64(),
                n as f64 * len as f64 / (1048576.0 * elapsed),
                n as f64 / elapsed
            )?;
        }
        _ => return Err("unknown action".into()),
    }
    if args.next().is_some() {
        return Err("extra arguments".into());
    }
    out.flush()?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("pkgfs: {e}");
        std::process::exit(1);
    }
}
