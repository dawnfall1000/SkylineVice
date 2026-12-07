//! ELF virtual addresses selected by the offline attachment, never Windows pointers.
use std::{
    collections::HashMap,
    fmt,
    ops::Deref,
    path::PathBuf,
    sync::{LazyLock, OnceLock},
};

/// A scalar formerly declared `const`, cached after its first runtime use.
pub struct Address(LazyLock<usize>);

impl Address {
    pub const fn new(bind: fn() -> usize) -> Self {
        Self(LazyLock::new(bind))
    }
}

impl Deref for Address {
    type Target = usize;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::UpperHex for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperHex::fmt(&**self, out)
    }
}

impl fmt::LowerHex for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&**self, out)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, out)
    }
}

const SIDECAR: &str = "skylinevice_arena.svsym";
const OVERRIDE: &str = "SKYLINEVICE_RUNTIME_SYMBOLS";

#[derive(Debug)]
struct Table(HashMap<String, usize>);

impl Table {
    fn parse(text: &str, fixture: bool) -> Result<Self, String> {
        let mut lines = text.lines();
        let first = lines.next().unwrap_or_default();
        if fixture && first.starts_with("# sv-elfmap resolved v1 ") {
            lines.next().ok_or("missing fixture columns")?;
        } else if (fixture && first != "name\tkind\tva\tsize\tstock_bytes\tevidence")
            || (!fixture && first != "SVSYM1")
        {
            return Err("unrecognized symbol table header".into());
        }
        let mut values = HashMap::new();
        for (i, line) in lines.enumerate() {
            let mut columns = line.split('\t');
            let name = columns.next().unwrap_or_default();
            let va = columns
                .nth(if fixture && first.starts_with('#') {
                    2
                } else {
                    usize::from(fixture)
                })
                .unwrap_or_default();
            let va = usize::from_str_radix(va.trim_start_matches("0x"), 16)
                .map_err(|_| format!("invalid ELF VA for {name:?} at row {}", i + 1))?;
            if name.is_empty()
                || va > (u32::MAX as usize - 0x10000)
                || (!fixture && columns.next().is_some())
                || values.insert(name.to_owned(), va).is_some()
            {
                return Err(format!("bad symbol row or duplicate name {name:?}"));
            }
        }
        if values.is_empty() {
            return Err("empty symbol table".into());
        }
        Ok(Self(values))
    }
}

static RUNTIME: OnceLock<Result<Table, String>> = OnceLock::new();
static TEST_FIXTURE: OnceLock<Result<Table, String>> = OnceLock::new();

fn symbol_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os(OVERRIDE) {
        return Ok(path.into());
    }
    let exe = std::env::current_exe().map_err(|e| format!("locating staged title: {e}"))?;
    Ok(exe.with_file_name(SIDECAR))
}

fn read_runtime() -> Result<Table, String> {
    let path = symbol_path()?;
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    Table::parse(&text, false).map_err(|e| format!("{}: {e}", path.display()))
}

/// Load the selected table before the hot frame path. Does not fall back to stock VAs.
pub fn verify_runtime() -> Result<(), &'static str> {
    RUNTIME
        .get_or_init(read_runtime)
        .as_ref()
        .map(|_| ())
        .map_err(String::as_str)
}

#[doc(hidden)]
pub fn require(name: &'static str, fixture: Option<&'static str>) -> usize {
    let table = if let Some(text) = fixture.filter(|_| std::env::var_os(OVERRIDE).is_none()) {
        TEST_FIXTURE.get_or_init(|| Table::parse(text, true))
    } else {
        RUNTIME.get_or_init(read_runtime)
    };
    match table {
        Ok(table) => *table
            .0
            .get(name)
            .unwrap_or_else(|| panic!("unresolved ELF symbol: {name}")),
        Err(err) => panic!("cannot resolve {name}: {err}"),
    }
}

/// Look up a mandatory ELF symbol once per call site. Add the carrier bias
/// explicitly only when applying the result directly to an AnyPS5 PE base.
#[macro_export]
macro_rules! sym {
    ($name:literal) => {{
        static VA: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
        #[cfg(test)]
        const FIXTURE: Option<&str> = Some(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/title-startup/installers/retail-1.0-symbols.tsv"
        )));
        #[cfg(not(test))]
        const FIXTURE: Option<&str> = None;
        *VA.get_or_init(|| $crate::startup_symbols::require($name, FIXTURE))
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_parser_refuses_duplicates_and_invalid_rows() {
        assert!(Table::parse("SVSYM1\nfoo\t01234567\nfoo\t01234568\n", false).is_err());
        assert!(Table::parse("SVSYM1\nfoo\t-\n", false).is_err());
        assert!(Table::parse("SVSYM1\n", false).is_err());
        let parsed = Table::parse("SVSYM1\nSomeFunction+2\t00001234\n", false).unwrap();
        assert_eq!(parsed.0["SomeFunction+2"], 0x1234);
    }

    #[test]
    fn fixture_binds_known_symbol() {
        assert!(sym!("SamplerDescriptorCpuTable") > 0);
    }
}
