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
        "usage: pkgfs [--index FILE] {tree|ls|stat|read|bench} PKG [PATH [OFFSET [LENGTH]]]",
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
