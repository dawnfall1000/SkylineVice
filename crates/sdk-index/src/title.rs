use anyhow::{Context, Result, ensure};
use csv::ReaderBuilder;
use goblin::pe::PE;
use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};
use regex::Regex;
use rusqlite::{Transaction, params};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub fn hex(s: &str) -> Option<i64> {
    let s = s.trim();
    i64::from_str_radix(
        s.strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s),
        16,
    )
    .ok()
}

fn code_at<'a>(pe: &PE, bytes: &'a [u8], rva: i64) -> Option<&'a [u8]> {
    pe.sections.iter().find_map(|s| {
        if s.characteristics & 0x20000000 == 0 {
            return None;
        }
        let off = usize::try_from(rva.checked_sub(s.virtual_address as i64)?).ok()?;
        if off >= s.size_of_raw_data as usize {
            return None;
        }
        let raw = s.pointer_to_raw_data as usize;
        bytes.get(raw + off..raw + s.size_of_raw_data as usize)
    })
}

fn receiver(text: &str) -> &str {
    let first = text.split_whitespace().next().unwrap_or("");
    if first.starts_with("ID3D") || first.starts_with("IDXGI") {
        &first[1..]
    } else {
        first
    }
}

pub fn insert(tx: &Transaction, bytes: &[u8], inventory: &Path) -> Result<()> {
    let pe = PE::parse(bytes)?;
    ensure!(
        pe.is_64 && pe.image_base == 0x140000000,
        "unexpected PE image base/architecture"
    );
    for i in &pe.imports {
        tx.execute(
            "INSERT INTO imports VALUES(?,?,?)",
            params![i.dll, i.name.as_ref(), i.offset as i64],
        )?;
    }
    let mut sdk_hashes: HashMap<usize, HashSet<[u8; 32]>> = HashMap::new();
    let mut lookup = tx.prepare("SELECT size,sha256 FROM sdk_function_hashes")?;
    for row in lookup.query_map([], |r| Ok((r.get::<_, usize>(0)?, r.get::<_, String>(1)?)))? {
        let (size, digest) = row?;
        let mut bytes = [0; 32];
        for (i, pair) in digest.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            bytes[i] = u8::from_str_radix(std::str::from_utf8(pair)?, 16)?;
        }
        sdk_hashes.entry(size).or_default().insert(bytes);
    }
    if let Some(unwind) = &pe.exception_data {
        for proc in unwind.functions() {
            let proc = proc?;
            let Some(size) = proc
                .end_address
                .checked_sub(proc.begin_address)
                .map(|s| s as usize)
            else {
                continue;
            };
            let Some(digests) = sdk_hashes.get(&size) else {
                continue;
            };
            let Some(body) =
                code_at(&pe, bytes, proc.begin_address as i64).and_then(|b| b.get(..size))
            else {
                continue;
            };
            let hash = Sha256::digest(body);
            if digests.contains(hash.as_slice()) {
                tx.execute(
                    "INSERT OR IGNORE INTO byte_identical_functions VALUES(?,?,?)",
                    params![proc.begin_address, size, format!("{hash:x}")],
                )?;
            }
        }
    }

    let mut methods: HashMap<String, HashSet<String>> = HashMap::new();
    let mut stmt = tx.prepare("SELECT interface, method FROM methods")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (interface, method) = row?;
        methods.entry(interface).or_default().insert(method);
    }
    let mut signatures = 0;
    let mut linked = 0;
    let guard =
        Regex::new(r"(?i)(?:PE sig@-(\d+)=|Fixed-build unique site bytes:\s*)([0-9a-f]{8,})")?;
    let mut input = ReaderBuilder::new().delimiter(b'\t').from_path(inventory)?;
    for row in input.deserialize::<HashMap<String, String>>() {
        let row = row?;
        let get = |key: &str| {
            row.get(key)
                .map(|s| s.as_str())
                .with_context(|| format!("missing observation field {key}"))
        };
        let site = hex(get("callsite_rva")?);
        let evidence = get("evidence")?;
        let archive_receiver = get("sdk_interface")?;
        let reported_method = get("sdk_method_or_slot")?;
        let interface = receiver(archive_receiver);
        let mut disp = None;
        let mut instruction_bytes = None;
        let mut byte_guard = "absent";
        if let Some((rva, code)) = site.and_then(|r| code_at(&pe, bytes, r).map(|c| (r, c))) {
            if let Some(unwind) = &pe.exception_data
                && let Some(proc) = unwind.find_function(rva as u32)?
            {
                tx.execute(
                    "INSERT OR IGNORE INTO site_procedures VALUES(?,?,?)",
                    params![rva, proc.begin_address, proc.end_address],
                )?;
            }
            let mut decoder =
                Decoder::with_ip(64, code, pe.image_base + rva as u64, DecoderOptions::NONE);
            let i = decoder.decode();
            if !i.is_invalid() {
                instruction_bytes = Some(
                    code[..i.len()]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>(),
                );
                if matches!(i.mnemonic(), Mnemonic::Call | Mnemonic::Jmp)
                    && i.op0_kind() == OpKind::Memory
                    && i.memory_index() == Register::None
                    && i.memory_base().is_gpr64()
                {
                    disp = i64::try_from(i.memory_displacement64()).ok();
                }
            }
            if let Some(cap) = guard.captures(evidence) {
                // The archived signature's signed byte displacement is decimal.
                let back = cap
                    .get(1)
                    .map(|x| x.as_str().parse::<i64>())
                    .transpose()?
                    .unwrap_or(0);
                let sig = &cap[2];
                ensure!(sig.len() % 2 == 0, "odd byte signature for RVA {rva:#x}");
                let raw: Vec<u8> = (0..sig.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&sig[i..i + 2], 16))
                    .collect::<Result<_, _>>()?;
                byte_guard = if code_at(&pe, bytes, rva - back).is_some_and(|c| c.starts_with(&raw))
                {
                    "matches PE"
                } else {
                    "differs from PE"
                };
                signatures += usize::from(byte_guard == "matches PE");
            }
        }
        tx.execute("INSERT INTO observations(lane,map_row,subsystem,operation,producer_rva,producer_name,reported_interface,reported_method,site_text,site_rva,site_va,confidence,evidence,gap,encoded_displacement,instruction_bytes,byte_guard,consumer,inputs,owner,direction,retirement)
                    VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![get("map_lane")?,get("map_row")?.parse::<u32>()?,get("subsystem")?,get("operation")?,
            hex(get("producer_rva")?),get("producer_name")?,archive_receiver,reported_method,get("callsite_rva")?,site,
            site.map(|v|v+pe.image_base as i64),get("confidence")?,evidence,get("gap")?,disp,instruction_bytes,byte_guard,
            get("consumer_rva")?,get("inputs_and_layout")?,get("output_and_owner")?,get("memory_direction")?,get("completion_and_retirement")?])?;
        let id = tx.last_insert_rowid();
        if byte_guard != "differs from PE"
            && let (Some(displacement), Some(names)) = (disp, methods.get(interface))
        {
            for name in reported_method
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|s| names.contains(*s))
            {
                linked += tx.execute("INSERT OR IGNORE INTO bindings SELECT ?,interface,method,byte_offset FROM methods WHERE interface=? AND method=? AND byte_offset=?",
                    params![id,interface,name,displacement])?;
            }
        }
    }
    println!(
        "{linked} reported receiver/method matches with a matching decoded instruction displacement; {signatures} archived byte windows match."
    );
    Ok(())
}

pub fn add_sdk_exports(tx: &Transaction, header_dir: &Path) -> Result<()> {
    // The supplied SDK lays out GXDK/bin/Scarlett beside gameKit.
    let Some(gxdk) = header_dir.ancestors().nth(3) else {
        return Ok(());
    };
    let ini = gxdk.join("gxdk.ini");
    if ini.try_exists()? {
        let contents = fs::read(&ini)?;
        super::source(tx, &ini, &contents)?;
        for line in std::str::from_utf8(&contents)?.lines() {
            if let Some((key, value)) = line.trim().split_once('=')
                && key.starts_with("_xbld_")
            {
                tx.execute(
                    "INSERT INTO metadata VALUES(?,?)",
                    params![key, value.trim()],
                )?;
            }
        }
    }
    for name in ["d3d12_xs.dll", "xg_xs.dll", "dstorage_xs.dll"] {
        let file = gxdk.join("bin/Scarlett").join(name);
        if !file.try_exists()? {
            continue;
        }
        let bytes = fs::read(&file)?;
        super::source(tx, &file, &bytes)?;
        let pe = PE::parse(&bytes)?;
        for export in &pe.exports {
            if let Some(symbol) = export.name {
                tx.execute(
                    "INSERT INTO sdk_exports VALUES(?,?,?)",
                    params![name, symbol, export.rva as i64],
                )?;
                if export.reexport.is_none()
                    && let Some(unwind) = &pe.exception_data
                    && let Some(proc) = unwind.find_function(export.rva as u32)?
                    && proc.begin_address as usize == export.rva
                    && let Some(size) = proc
                        .end_address
                        .checked_sub(proc.begin_address)
                        .map(|s| s as usize)
                    && size >= 32
                    && let Some(body) =
                        code_at(&pe, &bytes, export.rva as i64).and_then(|b| b.get(..size))
                {
                    tx.execute(
                        "INSERT INTO sdk_function_hashes VALUES(?,?,?,?,?)",
                        params![
                            name,
                            symbol,
                            export.rva,
                            size,
                            format!("{:x}", Sha256::digest(body))
                        ],
                    )?;
                }
            }
        }
    }
    Ok(())
}
