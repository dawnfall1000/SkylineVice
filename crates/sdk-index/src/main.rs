mod headers;
mod title;

use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, Transaction, params, types::ValueRef};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const TITLE_SHA: &str = "e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993";

fn source(tx: &Transaction, path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path
        .file_name()
        .context("missing filename")?
        .to_string_lossy();
    tx.execute(
        "INSERT INTO sources VALUES (?,?,?,?)",
        params![
            name.as_ref(),
            path.to_string_lossy().as_ref(),
            format!("{:x}", Sha256::digest(bytes)),
            bytes.len()
        ],
    )?;
    Ok(())
}

fn build(dir: &Path, exe: &Path, observations: &Path, output: &Path) -> Result<()> {
    let bytes = fs::read(exe)?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == TITLE_SHA,
        "the archived RVAs require the Series 1.0.2.1 executable {TITLE_SHA}"
    );
    let parent = output
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = tempfile::NamedTempFile::new_in(parent)?.into_temp_path();
    let mut con = Connection::open(&tmp)?;
    let tx = con.transaction()?;
    tx.execute_batch(include_str!("schema.sql"))?;
    tx.execute("INSERT INTO metadata VALUES('image_base','0x140000000'),('title_sdk_build','unknown'),('title_version','1.0.2.1')",[])?;
    source(&tx, exe, &bytes)?;
    source(&tx, observations, &fs::read(observations)?)?;
    for name in ["d3d12_xs.h", "xg_xs.h", "dstorage_xs.h"] {
        let path = dir.join(name);
        let data = fs::read(&path).with_context(|| path.display().to_string())?;
        source(&tx, &path, &data)?;
        headers::insert(
            &tx,
            name,
            std::str::from_utf8(&data)?.trim_start_matches('\u{feff}'),
        )?;
    }
    title::add_sdk_exports(&tx, dir)?;
    title::insert(&tx, &bytes, observations)?;
    tx.commit()?;
    ensure!(
        con.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "SQLite integrity check failed"
    );
    drop(con);
    tmp.persist(output)?;
    println!("Built {}.", output.display());
    Ok(())
}

fn show(con: &Connection, sql: &str, value: rusqlite::types::Value) -> Result<()> {
    let mut stmt = con.prepare(sql)?;
    println!("{}", stmt.column_names().join("\t"));
    let n = stmt.column_count();
    let mut rows = stmt.query([value])?;
    while let Some(row) = rows.next()? {
        let mut fields = Vec::new();
        for i in 0..n {
            let value = match row.get_ref(i)? {
                ValueRef::Null => "-".to_owned(),
                ValueRef::Integer(i) => i.to_string(),
                ValueRef::Text(t) => String::from_utf8_lossy(t).replace(['\n', '\t', '\r'], " "),
                _ => bail!("unexpected database field"),
            };
            fields.push(value);
        }
        println!("{}", fields.join("\t"));
    }
    Ok(())
}

fn query(db: &str, kind: &str, key: &str) -> Result<()> {
    let con = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let as_hex = || title::hex(key).context("expected a hexadecimal address or byte displacement");
    match kind {
        "method" => {
            show(
                &con,
                "SELECT DISTINCT declared_in,method,printf('0x%x',byte_offset) AS displacement,header,line FROM methods WHERE method=? ORDER BY declared_in",
                key.to_owned().into(),
            )?;
            show(
                &con,
                "SELECT lane, map_row, interface, method, printf('0x%x',site_rva) AS site_rva, printf('0x%x',site_va) AS site_va, printf('0x%x',producer_rva) AS producer_rva, confidence AS archive_confidence,byte_guard FROM identified_calls WHERE method=? ORDER BY site_rva,lane",
                key.to_owned().into(),
            )
        }
        "slot" => show(
            &con,
            "SELECT DISTINCT declared_in,method,header,line FROM methods WHERE byte_offset=? ORDER BY declared_in,method",
            as_hex()?.into(),
        ),
        "site" => {
            let raw = as_hex()?;
            let rva = if raw >= 0x140000000 {
                raw - 0x140000000
            } else {
                raw
            };
            show(
                &con,
                "SELECT lane,map_row,reported_interface,reported_method,confidence AS archive_confidence,instruction_bytes,byte_guard,evidence,gap FROM observations WHERE site_rva=? ORDER BY lane,map_row",
                rva.into(),
            )?;
            show(
                &con,
                "SELECT DISTINCT m.declared_in,m.method,m.header,m.line FROM methods m JOIN observations o ON m.byte_offset=o.encoded_displacement WHERE o.site_rva=? ORDER BY m.declared_in,m.method",
                rva.into(),
            )
        }
        "function" => {
            let raw = as_hex()?;
            let rva = if raw >= 0x140000000 {
                raw - 0x140000000
            } else {
                raw
            };
            show(
                &con,
                "SELECT h.module,h.symbol,h.sdk_rva,h.size,h.sha256 FROM byte_identical_functions f JOIN sdk_function_hashes h USING(sha256,size) WHERE f.title_rva=?",
                rva.into(),
            )?;
            show(
                &con,
                "SELECT printf('0x%x',o.site_va) AS site_va,o.lane,o.map_row,o.reported_interface,o.reported_method,o.confidence AS archive_confidence,b.method AS corroborated_method,o.byte_guard FROM site_procedures p JOIN observations o USING(site_rva) LEFT JOIN bindings b ON b.observation_id=o.id WHERE p.start_rva=? ORDER BY o.site_rva,o.id",
                rva.into(),
            )
        }
        "hash" => show(
            &con,
            "SELECT h.module,h.symbol,printf('0x%x',h.sdk_rva) AS sdk_rva,h.size,CASE WHEN f.title_rva IS NOT NULL THEN printf('0x%x',f.title_rva) END AS byte_identical_title_rva FROM sdk_function_hashes h LEFT JOIN byte_identical_functions f USING(size,sha256) WHERE h.sha256=?",
            key.to_owned().into(),
        ),
        "import" => show(
            &con,
            "SELECT i.module,i.symbol,printf('0x%x',i.iat_rva) AS title_iat_rva,e.module AS sdk_export_module FROM imports i LEFT JOIN sdk_exports e ON i.symbol=e.symbol AND (lower(i.module)=lower(e.module) OR lower(i.module)||'.dll'=lower(e.module)) WHERE i.symbol=? ORDER BY i.module",
            key.to_owned().into(),
        ),
        _ => bail!("expected method, slot, site, function, hash or import"),
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, headers, exe, tsv, db] if cmd == "build" => {
            build(headers.as_ref(), exe.as_ref(), tsv.as_ref(), db.as_ref())
        }
        [cmd, db, kind, key] if cmd == "query" => query(db, kind, key),
        _ => bail!(
            "usage: scarlett-sdk-index build <Scarlett-headers-dir> <title.exe> <producer-observations.tsv> <out.sqlite>\n       scarlett-sdk-index query <db.sqlite> <method|slot|site|function|hash|import> <value>"
        ),
    }
}
