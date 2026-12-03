//! Bounded physical reads for one mounted header scope.

use super::{HEADER_BYTES, HeaderRead};
use crate::engine_streaming::open_registered_apr_file;
use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadOutcome, RequestId};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

const WINDOW: usize = 64;
const WIDTH: usize = HEADER_BYTES as usize;

enum Row {
    Provider,
    Pending,
    Ready([u8; WIDTH]),
    Failed(String),
}

#[derive(Default)]
pub(super) struct BatchReport {
    pub published: usize,
    pub native: usize,
    pub error: Option<String>,
    pub unreaped: bool,
}

pub(super) fn read(rows: &[HeaderRead], trace_rows: bool) -> BatchReport {
    // Keep the existing provider for small calls and when the native port
    // cannot be initialized before any request is admitted.
    let reader = if rows.len() > 16 {
        match IocpReader::new(Limits {
            max_requests: WINDOW,
            max_bytes: WINDOW * WIDTH,
        }) {
            Ok(reader) => Some(reader),
            Err(error) => {
                eprintln!("SkylineVice startup header IOCP unavailable: {error}");
                None
            }
        }
    } else {
        None
    };
    read_with(rows, trace_rows, reader, |reader, id, bytes| {
        let file = open_registered_apr_file(id, bytes).ok()?;
        // The resolver transfers a new dedicated overlapped handle.
        unsafe { reader.register_overlapped(file) }.ok()
    })
}

fn read_with(
    rows: &[HeaderRead],
    trace_rows: bool,
    mut reader: Option<IocpReader<Vec<u8>>>,
    mut resolve: impl FnMut(&IocpReader<Vec<u8>>, u32, u64) -> Option<Archive>,
) -> BatchReport {
    let mut report = BatchReport::default();
    let mut archives = HashMap::new();
    let mut staging = Vec::new();
    let mut plans = Vec::new();
    let mut pending = Vec::<(RequestId, usize)>::new();
    for window in rows.chunks(WINDOW) {
        plans.clear();
        for (index, row) in window.iter().enumerate() {
            let Some(reader) = reader.as_mut() else {
                plans.push(Row::Provider);
                continue;
            };
            let backing = archives
                .entry((row.file_id, row.backing_bytes))
                .or_insert_with(|| resolve(reader, row.file_id, row.backing_bytes));
            let Some(backing) = backing else {
                plans.push(Row::Provider);
                continue;
            };
            let buffer = staging.pop().unwrap_or_else(|| vec![0; WIDTH]);
            match reader.read_into(backing, row.offset, WIDTH, buffer) {
                Ok(id) => {
                    pending.push((id, index));
                    plans.push(Row::Pending);
                }
                Err(error) => {
                    staging.push(error.destination);
                    plans.push(Row::Failed(format!("IOCP submission: {}", error.error)));
                    break;
                }
            }
        }

        if let Some(reader) = reader.as_mut() {
            while !pending.is_empty() {
                let completion = match reader.wait_completion() {
                    Ok(Some(completion)) => completion,
                    Ok(None) => {
                        report.error = Some("IOCP stopped before all completions".into());
                        break;
                    }
                    Err(error) => {
                        report.error = Some(format!("IOCP completion: {error}"));
                        break;
                    }
                };
                let Some(position) = pending.iter().position(|&(id, _)| id == completion.id) else {
                    report.error = Some("unexpected IOCP request ID".into());
                    break;
                };
                let (_, index) = pending.swap_remove(position);
                plans[index] = if matches!(completion.outcome, ReadOutcome::Complete)
                    && completion.offset == window[index].offset
                    && completion.requested as usize == WIDTH
                    && completion.transferred as usize == WIDTH
                    && completion.destination.len() == WIDTH
                {
                    let mut data = [0; WIDTH];
                    data.copy_from_slice(&completion.destination);
                    Row::Ready(data)
                } else {
                    Row::Failed(format!(
                        "IOCP {:?}, {}/{} bytes",
                        completion.outcome, completion.transferred, WIDTH
                    ))
                };
                staging.push(completion.destination);
            }
            if !pending.is_empty() {
                for &(id, _) in &pending {
                    reader.cancel(id);
                }
                // The IOCP worker keeps the cancelled requests and their owned
                // buffers alive until it reaps them. Keep the FIFO unretired.
                report.unreaped = true;
            }
        }

        for (row, plan) in window.iter().zip(&plans) {
            let native = match plan {
                Row::Provider => {
                    let success = catch_unwind(AssertUnwindSafe(|| unsafe {
                        (row.read)(row.file_id, row.destination, row.offset, HEADER_BYTES)
                    }))
                    .unwrap_or(false);
                    if !success {
                        report.error = Some("mounted provider read failed".into());
                        break;
                    }
                    false
                }
                Row::Ready(data) => {
                    unsafe {
                        std::ptr::copy_nonoverlapping(data.as_ptr(), row.destination, WIDTH);
                    }
                    true
                }
                Row::Pending => break,
                Row::Failed(error) => {
                    report.error = Some(error.clone());
                    break;
                }
            };
            report.published += 1;
            report.native += usize::from(native);
            if trace_rows {
                eprintln!(
                    "SkylineVice read startup mounted header APR file {} at {:#x} into {:p} (IOCP={native})",
                    row.file_id, row.offset, row.destination
                );
            }
        }
        if report.error.is_some() {
            break;
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    unsafe extern "sysv64-unwind" fn provider(
        _: u32,
        destination: *mut u8,
        _: u64,
        _: u64,
    ) -> bool {
        // The second row can only succeed after the native first row was
        // published. The provider arguments designate slots in one array.
        if unsafe { destination.sub(WIDTH).read() } != 3 {
            return false;
        }
        unsafe { destination.write_bytes(5, WIDTH) };
        true
    }

    #[test]
    fn publishes_only_the_title_order_prefix_before_short_read() -> anyhow::Result<()> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path =
            std::env::temp_dir().join(format!("skylinevice-header-{}-{stamp}", std::process::id()));
        fs::write(&path, [3; WIDTH + 1])?;
        let result = (|| -> anyhow::Result<()> {
            let mut destinations = [[0xff; WIDTH]; 5];
            let offsets = [(1, 0), (2, 0), (1, WIDTH as u64), (1, 0), (2, 0)];
            let rows: Vec<_> = offsets
                .into_iter()
                .zip(&mut destinations)
                .map(|((file_id, offset), destination)| HeaderRead {
                    read: provider,
                    file_id,
                    backing_bytes: 64,
                    offset,
                    destination: destination.as_mut_ptr(),
                })
                .collect();
            let reader = IocpReader::new(Limits {
                max_requests: WINDOW,
                max_bytes: WIDTH * WINDOW,
            })?;
            let mut resolutions = Vec::new();
            let report = read_with(&rows, false, Some(reader), |reader, id, _| {
                resolutions.push(id);
                (id == 1).then(|| reader.open(&path).unwrap())
            });
            assert_eq!(resolutions, [1, 2]);
            assert_eq!(report.published, 2);
            assert_eq!(report.native, 1);
            assert!(!report.unreaped);
            assert!(report.error.unwrap().contains("ShortRead"));
            assert_eq!(
                destinations,
                [
                    [3; WIDTH],
                    [5; WIDTH],
                    [0xff; WIDTH],
                    [0xff; WIDTH],
                    [0xff; WIDTH]
                ]
            );
            Ok(())
        })();
        fs::remove_file(path)?;
        result
    }
}
