#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("stream_replay requires Windows IOCP");
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows::run()
}

#[cfg(windows)]
mod windows {
    use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadOutcome};
    use std::{
        collections::HashMap,
        env,
        fs::File,
        io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
        path::{Path, PathBuf},
        thread,
        time::{Duration, Instant},
    };

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    const BUFFER_BUDGET: usize = 256 * 1024 * 1024;

    pub fn run() -> Result<()> {
        const USAGE: &str =
            "usage: stream_replay <manifest.tsv> <label> [depth] [file-first|iocp-first]";
        let mut args = env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or(USAGE)?);
        let label = args.next().ok_or(USAGE)?;
        let depth: usize = match args.next() {
            Some(depth) => depth.to_str().ok_or(USAGE)?.parse()?,
            None => 8,
        };
        let order = args.next();
        let iocp_first = match order.as_deref().and_then(|order| order.to_str()) {
            Some("iocp-first") => true,
            Some("file-first") => false,
            None if order.is_none() => false,
            _ => return Err(USAGE.into()),
        };
        if args.next().is_some() {
            return Err(USAGE.into());
        }

        let manifest = Manifest::read(&path)?;
        if depth == 0
            || manifest
                .largest
                .checked_mul(depth.saturating_add(1))
                .is_none_or(|bytes| bytes > BUFFER_BUDGET)
        {
            return Err("positive depth required and payload buffers must fit in 256 MiB".into());
        }

        println!(
            "label={:?} order={} iocp_depth={depth} max_range_bytes={} archives={}",
            label,
            if iocp_first {
                "iocp-first"
            } else {
                "file-first"
            },
            manifest.largest,
            manifest.archives.len(),
        );
        replay(&manifest, depth, iocp_first)
    }

    struct Range {
        archive: usize,
        offset: u64,
        size: usize,
        release: Duration,
        deadline: Option<Duration>,
    }

    struct Manifest {
        archives: Vec<PathBuf>,
        ranges: Vec<Range>,
        largest: usize,
        bytes: u64,
    }

    struct ReplayReader {
        reader: IocpReader<Vec<u8>>,
        archives: Vec<Archive>,
        buffers: Vec<Vec<u8>>,
    }

    fn number(field: &str) -> Result<u64> {
        if let Some(hex) = field.strip_prefix("0x") {
            Ok(u64::from_str_radix(hex, 16)?)
        } else {
            Ok(field.parse()?)
        }
    }

    impl Manifest {
        fn read(path: &Path) -> Result<Self> {
            let mut manifest = Self {
                archives: Vec::new(),
                ranges: Vec::new(),
                largest: 0,
                bytes: 0,
            };
            let mut archive_indices = HashMap::new();
            let base = path.parent().unwrap_or_else(|| Path::new("."));
            for (index, line) in BufReader::new(File::open(path)?).lines().enumerate() {
                let line = line?;
                let line = if index == 0 {
                    line.strip_prefix('\u{feff}').unwrap_or(&line)
                } else {
                    &line
                };
                if line.trim().is_empty() || line.trim_start().starts_with('#') {
                    continue;
                }
                manifest
                    .add_range(base, line, &mut archive_indices)
                    .map_err(|error| format!("{}:{}: {error}", path.display(), index + 1))?;
            }
            if manifest.ranges.is_empty() {
                return Err("manifest has no ranges".into());
            }
            Ok(manifest)
        }

        fn add_range(
            &mut self,
            base: &Path,
            line: &str,
            archive_indices: &mut HashMap<PathBuf, usize>,
        ) -> Result<()> {
            let fields: Vec<_> = line.split('\t').map(str::trim).collect();
            if !(3..=5).contains(&fields.len()) || fields[0].is_empty() {
                return Err("expected 3 to 5 tab-separated fields and an archive path".into());
            }
            let offset = number(fields[1])?;
            let size = number(fields[2])?;
            if size == 0
                || offset
                    .checked_add(size)
                    .is_none_or(|end| end > i64::MAX as u64)
            {
                return Err(
                    "range must have a positive size and an end offset supported by Windows file I/O".into(),
                );
            }
            let optional_us = |index: usize| -> Result<Option<Duration>> {
                fields
                    .get(index)
                    .filter(|field| !field.is_empty())
                    .map(|field| number(field).map(Duration::from_micros))
                    .transpose()
            };
            let release = optional_us(3)?.unwrap_or_default();
            let deadline = optional_us(4)?;
            if self
                .ranges
                .last()
                .is_some_and(|last| last.release > release)
            {
                return Err("release times must be nondecreasing".into());
            }
            if deadline.is_some_and(|deadline| deadline < release) {
                return Err("deadline precedes release".into());
            }
            let path = base.join(fields[0]);
            let archive = *archive_indices.entry(path.clone()).or_insert_with(|| {
                let index = self.archives.len();
                self.archives.push(path);
                index
            });
            self.bytes = self
                .bytes
                .checked_add(size)
                .ok_or("total byte count overflow")?;
            let size = usize::try_from(size)?;
            self.largest = self.largest.max(size);
            self.ranges.push(Range {
                archive,
                offset,
                size,
                release,
                deadline,
            });
            Ok(())
        }
    }

    fn wait_until(start: Instant, release: Duration) {
        while let Some(remaining) = release.checked_sub(start.elapsed()) {
            thread::sleep(remaining);
        }
    }

    fn read_file(files: &mut [File], range: &Range, buffer: &mut [u8]) -> io::Result<()> {
        let file = &mut files[range.archive];
        file.seek(SeekFrom::Start(range.offset))?;
        file.read_exact(&mut buffer[..range.size])
    }

    fn file_pass(
        manifest: &Manifest,
        files: &mut [File],
        buffer: &mut [u8],
    ) -> Result<Vec<Duration>> {
        let mut completed = Vec::with_capacity(manifest.ranges.len());
        let start = Instant::now();
        for (index, range) in manifest.ranges.iter().enumerate() {
            wait_until(start, range.release);
            read_file(files, range, buffer)
                .map_err(|error| format!("file range {}: {error}", index + 1))?;
            completed.push(start.elapsed());
        }
        Ok(completed)
    }

    fn open_files(manifest: &Manifest) -> Result<Vec<File>> {
        manifest
            .archives
            .iter()
            .map(|path| {
                File::open(path)
                    .map_err(|error| format!("opening {}: {error}", path.display()).into())
            })
            .collect()
    }

    fn replay(manifest: &Manifest, depth: usize, iocp_first: bool) -> Result<()> {
        let mut files = open_files(manifest)?;
        let mut buffer = vec![0; manifest.largest];
        let mut reader = ReplayReader::new(manifest, depth)?;
        let (file, iocp) = if iocp_first {
            let iocp = reader.timed_pass(manifest)?;
            (file_pass(manifest, &mut files, &mut buffer)?, iocp)
        } else {
            let file = file_pass(manifest, &mut files, &mut buffer)?;
            (file, reader.timed_pass(manifest)?)
        };

        reader.verify(manifest, &mut files, &mut buffer)?;
        report("file", manifest, &file);
        report("iocp", manifest, &iocp);
        println!(
            "verification=byte-identical samples={} bytes={}",
            manifest.ranges.len(),
            manifest.bytes
        );
        Ok(())
    }

    impl ReplayReader {
        fn new(manifest: &Manifest, depth: usize) -> Result<Self> {
            let reader = IocpReader::new(Limits {
                max_requests: depth,
                max_bytes: manifest.largest * depth,
            })?;
            let archives = manifest
                .archives
                .iter()
                .map(|path| {
                    reader
                        .open(path)
                        .map_err(|error| format!("opening {} for IOCP: {error}", path.display()))
                })
                .collect::<std::result::Result<_, _>>()?;
            let buffers = (0..depth).map(|_| vec![0; manifest.largest]).collect();
            Ok(Self {
                reader,
                archives,
                buffers,
            })
        }

        fn pass(
            &mut self,
            manifest: &Manifest,
            scheduled: bool,
            mut accept: impl FnMut(usize, Duration, &[u8]) -> Result<()>,
        ) -> Result<()> {
            let mut pending = HashMap::with_capacity(self.buffers.len());
            let mut next = 0;
            let start = Instant::now();
            while next < manifest.ranges.len() || !pending.is_empty() {
                while let Some(range) = manifest.ranges.get(next) {
                    if self.buffers.is_empty() || (scheduled && range.release > start.elapsed()) {
                        break;
                    }
                    let buffer = self.buffers.pop().expect("a buffer is available");
                    let id = self
                        .reader
                        .read_into(
                            &self.archives[range.archive],
                            range.offset,
                            range.size,
                            buffer,
                        )
                        .map_err(|rejected| {
                            format!("IOCP submit range {}: {}", next + 1, rejected.error)
                        })?;
                    pending.insert(id, next);
                    next += 1;
                }

                if pending.is_empty() {
                    if let Some(range) = manifest.ranges.get(next) {
                        wait_until(start, range.release);
                    }
                    continue;
                }

                let Some(receipt) = self.reader.poll()? else {
                    // Yield before checking the next release and the nonblocking receipt queue again.
                    thread::yield_now();
                    continue;
                };
                let elapsed = start.elapsed();
                let index = pending
                    .remove(&receipt.id)
                    .ok_or("unexpected IOCP receipt")?;
                let range = &manifest.ranges[index];
                if receipt.offset != range.offset || receipt.requested as usize != range.size {
                    return Err(
                        format!("IOCP receipt metadata mismatch for range {}", index + 1).into(),
                    );
                }
                if !matches!(receipt.outcome, ReadOutcome::Complete)
                    || receipt.transferred as usize != range.size
                {
                    return Err(format!(
                        "IOCP range {}: {:?}, {} of {} bytes",
                        index + 1,
                        receipt.outcome,
                        receipt.transferred,
                        range.size,
                    )
                    .into());
                }
                accept(index, elapsed, &receipt.destination[..range.size])?;
                self.buffers.push(receipt.destination);
            }
            Ok(())
        }

        fn timed_pass(&mut self, manifest: &Manifest) -> Result<Vec<Duration>> {
            let mut completed = vec![Duration::ZERO; manifest.ranges.len()];
            self.pass(manifest, true, |index, elapsed, _| {
                completed[index] = elapsed;
                Ok(())
            })?;
            Ok(completed)
        }

        fn verify(
            &mut self,
            manifest: &Manifest,
            files: &mut [File],
            buffer: &mut [u8],
        ) -> Result<()> {
            self.pass(manifest, false, |index, _, bytes| {
                let range = &manifest.ranges[index];
                read_file(files, range, buffer)
                    .map_err(|error| format!("verification file range {}: {error}", index + 1))?;
                if buffer[..range.size] != *bytes {
                    return Err(format!("verification mismatch for range {}", index + 1).into());
                }
                Ok(())
            })
        }
    }

    fn report(name: &str, manifest: &Manifest, completed: &[Duration]) {
        let elapsed = completed.iter().max().expect("nonempty manifest");
        let mut latencies = Vec::with_capacity(completed.len());
        let mut deadline_samples = 0;
        let mut misses = 0;
        for (range, &completion) in manifest.ranges.iter().zip(completed) {
            latencies.push(completion.saturating_sub(range.release));
            if let Some(deadline) = range.deadline {
                deadline_samples += 1;
                misses += usize::from(completion > deadline);
            }
        }
        latencies.sort_unstable();
        let percentile =
            |p: usize| latencies[(latencies.len() * p).div_ceil(100) - 1].as_secs_f64() * 1e6;
        println!(
            "{name}: samples={} bytes={} elapsed_ms={:.3} release_to_receipt_us_p95={:.3} release_to_receipt_us_p99={:.3} deadline_misses={misses}/{deadline_samples}",
            latencies.len(),
            manifest.bytes,
            elapsed.as_secs_f64() * 1e3,
            percentile(95),
            percentile(99),
        );
    }
}
