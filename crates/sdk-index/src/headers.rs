use anyhow::{Context, Result, ensure};
use regex::Regex;
use rusqlite::{Transaction, params};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Layout {
    parent: Option<String>,
    members: Vec<(String, usize)>,
    line: usize,
}

fn inherited<'a>(
    key: &'a str,
    layouts: &'a BTreeMap<String, Layout>,
    seen: &mut BTreeSet<&'a str>,
    result: &mut Vec<(&'a str, &'a str, usize)>,
) -> Result<()> {
    ensure!(seen.insert(key), "cyclic SDK layout at {key}");
    let table = layouts
        .get(key)
        .with_context(|| format!("missing SDK layout {key}"))?;
    if let Some(parent) = &table.parent {
        inherited(parent, layouts, seen, result)?;
    }
    result.extend(
        table
            .members
            .iter()
            .map(|(name, line)| (key, name.as_str(), *line)),
    );
    Ok(())
}

// These expressions describe the supplied Scarlett headers. Reject unknown table fields
// and conditional slots so a later SDK change cannot silently shift every following slot.
pub fn insert(tx: &Transaction, filename: &str, source: &str) -> Result<()> {
    let mut layouts = BTreeMap::new();
    let start = Regex::new(r"^struct (\w+)_Function_Table$")?;
    let embedded = Regex::new(r"^(\w+)_Function_Table\s+\w+;$")?;
    let method = Regex::new(r"\(\s*D3DAPI\s*\*\s*(\w+)\s*\)\s*\(")?;
    let storage = Regex::new(r#"^DECLARE_INTERFACE_IID_\((\w+),\s*(\w+),"#)?;
    let virtual_fn = Regex::new(r"^virtual\s+[^();]*?\b(\w+)\s*\(")?;
    let mut current: Option<String> = None;
    let mut in_signature = false;
    for (n, line) in source.lines().enumerate() {
        let line = line.trim();
        let lineno = n + 1;
        if current.is_none() {
            let new = match filename {
                "d3d12_xs.h" => start.captures(line).map(|c| (c[1].to_owned(), None)),
                "dstorage_xs.h" => storage
                    .captures(line)
                    .map(|c| (c[1].to_owned(), Some(c[2].to_owned()))),
                "xg_xs.h" if line == "class XGTextureAddressComputer" => {
                    Some(("XGTextureAddressComputer".into(), None))
                }
                _ => None,
            };
            if let Some((name, parent)) = new {
                let old = layouts.insert(
                    name.clone(),
                    Layout {
                        line: lineno,
                        parent,
                        ..Layout::default()
                    },
                );
                ensure!(old.is_none(), "duplicate SDK layout {filename}:{lineno}");
                current = Some(name);
                in_signature = false;
            }
            continue;
        }
        let key = current.as_ref().unwrap();
        let table = layouts.get_mut(key).unwrap();
        if line == "};" {
            current = None;
            continue;
        }
        if line.starts_with("//") || line.is_empty() || line == "{" || line == "public:" {
            continue;
        }
        ensure!(
            !line.starts_with("#if") && !line.starts_with("#else"),
            "conditional SDK layout at {filename}:{lineno}"
        );
        if filename == "d3d12_xs.h" {
            if in_signature {
                in_signature = !line.ends_with(';');
            } else if let Some(c) = embedded.captures(line) {
                ensure!(
                    table.members.is_empty() && table.parent.is_none(),
                    "unexpected base at {filename}:{lineno}"
                );
                table.parent = Some(c[1].into());
            } else if let Some(c) = method.captures(line) {
                table.members.push((c[1].into(), lineno));
                in_signature = !line.ends_with(';');
            } else {
                anyhow::bail!("unexpected SDK table field at {filename}:{lineno}: {line}");
            }
        } else if let Some(c) = virtual_fn.captures(line) {
            table.members.push((c[1].into(), lineno));
        } else {
            ensure!(
                !line.starts_with("virtual "),
                "unparsed virtual at {filename}:{lineno}"
            );
        }
    }
    ensure!(
        current.is_none() && !layouts.is_empty(),
        "incomplete SDK parse for {filename}"
    );
    // IDStorage inherits the standard three IUnknown slots. Spell out the ABI base
    // separately so their origin is distinguishable from declarations in this header.
    if filename == "dstorage_xs.h" {
        layouts.insert(
            "IUnknown".into(),
            Layout {
                members: ["QueryInterface", "AddRef", "Release"]
                    .map(|s| (s.into(), 0))
                    .to_vec(),
                ..Layout::default()
            },
        );
    }
    for (name, table) in &layouts {
        tx.execute(
            "INSERT INTO interfaces VALUES (?,?,?,?)",
            params![name, table.parent, filename, table.line],
        )?;
        let mut slots = Vec::new();
        inherited(name, &layouts, &mut BTreeSet::new(), &mut slots)?;
        for (i, (owner, method, line)) in slots.into_iter().enumerate() {
            tx.execute(
                "INSERT INTO methods VALUES (?,?,?,?,?,?,?)",
                params![name, i, 8 * i, owner, method, filename, line],
            )?;
        }
    }
    Ok(())
}
