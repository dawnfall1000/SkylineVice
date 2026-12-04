//! sv-awc-probe: offline AWC multichannel Opus validator.
//!
//!   sv-awc-probe scan <archive> [--min-channels N]
//!   sv-awc-probe decode <archive> <hex offset> [--max-blocks N] [--wav-dir DIR]
//!
//! `scan` lists multichannel AWC containers (engine header rules) with their
//! stream format. `decode` walks every block/page/packet with the engine's
//! framing, decodes each stem natively and checks the voice/AJM contract.
//! Exit status 0 = all stems pass, 1 = contract or decode failure, 2 = usage/IO.

use std::process::ExitCode;

use sv_awc::awc::Multichannel;
use sv_awc::scan::{read_container, scan};
use sv_awc::stems::decode_all;
use sv_awc::wav::WavSet;

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("scan") if args.len() >= 3 => cmd_scan(&args),
        Some("decode") if args.len() >= 4 => cmd_decode(&args),
        _ => {
            eprintln!("usage: sv-awc-probe scan <archive> [--min-channels N]\n       sv-awc-probe decode <archive> <hex offset> [--max-blocks N] [--wav-dir DIR]");
            ExitCode::from(2)
        }
    }
}

fn cmd_scan(args: &[String]) -> ExitCode {
    let min = arg_value(args, "--min-channels").and_then(|v| v.parse().ok()).unwrap_or(2usize);
    let found = match scan(&args[2], 0, None) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("scan failed: {e}");
            return ExitCode::from(2);
        }
    };
    let multi = found.iter().filter(|f| f.header.is_multichannel()).count();
    println!("awc_headers={} multichannel={}", found.len(), multi);
    for f in found.iter().filter(|f| f.header.is_multichannel()) {
        let bytes = match read_container(&args[2], f.offset) {
            Ok(b) => b,
            Err(e) => {
                println!("{:#x}\terror={e}", f.offset);
                continue;
            }
        };
        match Multichannel::parse(&bytes) {
            Ok(mc) if mc.format.channels.len() >= min => {
                let c0 = &mc.format.channels[0];
                let codecs: Vec<u8> = mc.format.channels.iter().map(|c| c.codec).collect();
                println!(
                    "{:#x}\tflags={:#06x}\tstems={}\tstem_ch={}\trate={}\tcodecs={:?}\tblocks={}\tblock_size={:#x}\tsamples={}\tseconds={:.2}\tids={}",
                    f.offset,
                    mc.header.flags,
                    mc.format.channels.len(),
                    c0.stem_channels,
                    c0.rate,
                    codecs,
                    mc.format.block_count,
                    mc.format.block_size,
                    c0.samples,
                    c0.samples as f64 / c0.stem_channels.max(1) as f64 / 48_000.0,
                    mc.format.channels.iter().map(|c| format!("{:08X}", c.id)).collect::<Vec<_>>().join(","),
                );
            }
            Ok(_) => {}
            Err(e) => println!("{:#x}\terror={e}", f.offset),
        }
    }
    ExitCode::SUCCESS
}

fn cmd_decode(args: &[String]) -> ExitCode {
    let Ok(offset) = u64::from_str_radix(args[3].trim_start_matches("0x"), 16) else {
        eprintln!("bad offset {}", args[3]);
        return ExitCode::from(2);
    };
    let max_blocks = arg_value(args, "--max-blocks").and_then(|v| v.parse().ok());
    let bytes = match read_container(&args[2], offset) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("read failed: {e}");
            return ExitCode::from(2);
        }
    };
    let mc = match Multichannel::parse(&bytes) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("parse failed: {e}");
            return ExitCode::from(1);
        }
    };
    println!(
        "awc {:#x}: flags {:#06x} prefix {} header_end {:#x} stems {} blocks {} block_size {:#x} data {:#x}+{:#x} seek {:?}",
        offset,
        mc.header.flags,
        mc.header.prefix_bytes,
        mc.header.header_end,
        mc.format.channels.len(),
        mc.format.block_count,
        mc.format.block_size,
        mc.data.offset,
        mc.data.size,
        mc.seek
    );
    let mut wav = match arg_value(args, "--wav-dir") {
        Some(dir) => {
            let ch: Vec<u16> = mc.format.channels.iter().map(|c| c.stem_channels.clamp(1, 2) as u16).collect();
            match WavSet::create(&dir, &format!("awc-{offset:x}"), &ch) {
                Ok(w) => Some(w),
                Err(e) => {
                    eprintln!("wav create failed: {e}");
                    return ExitCode::from(2);
                }
            }
        }
        None => None,
    };
    let reports = match wav.as_mut() {
        Some(w) => decode_all(&bytes, &mc, max_blocks, w),
        None => decode_all(&bytes, &mc, max_blocks, &mut ()),
    };
    if let Some(w) = wav
        && let Err(e) = w.finish()
    {
        eprintln!("wav write failed: {e}");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for (i, r) in reports.iter().enumerate() {
        let c = &mc.format.channels[i];
        println!(
            "stem {i} id {:08X} ch {} headroom {} packets {} groups {} max_packet {}B packet_samples {} decoded {} header_samples {} peak {} rms {:.1} dBFS nonzero {} decode_errors {} block_mismatch {:?} play_samples {} end_trim {:?} tail_padding {} seek_mismatch {:?} {}",
            r.id,
            r.stem_channels,
            c.headroom,
            r.packets,
            r.groups,
            r.max_packet_bytes,
            r.packet_samples,
            r.decoded_samples,
            r.header_samples,
            r.peak,
            r.rms_dbfs(),
            r.nonzero_samples,
            r.decode_errors,
            r.block_sample_mismatch,
            r.play_samples,
            r.end_trim(),
            r.tail_padding,
            r.seek_mismatch,
            if r.ok() { "PASS" } else { "FAIL" }
        );
        for m in &r.contract {
            println!("  contract: {m}");
        }
        ok &= r.ok();
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
