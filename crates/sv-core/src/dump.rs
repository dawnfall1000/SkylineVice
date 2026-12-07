//! Local title-data selection shared by runtime code, tools and fixtures.

use std::{env, io, path::PathBuf};

pub const ROOT_ENV: &str = "SKYLINEVICE_DUMP";
pub const SHADERS_ENV: &str = "SKYLINEVICE_SHADERS_RPF";

pub fn path(relative: &str) -> io::Result<PathBuf> {
    root_from(env::var_os(ROOT_ENV)).map(|root| root.join(relative))
}

fn root_from(value: Option<std::ffi::OsString>) -> io::Result<PathBuf> {
    value
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "set SKYLINEVICE_DUMP to the extracted PS5 dump root",
            )
        })
}

pub fn shaders_rpf() -> io::Result<PathBuf> {
    match env::var_os(SHADERS_ENV).filter(|v| !v.is_empty()) {
        Some(value) => Ok(value.into()),
        None => path("shaders.rpf"),
    }
}

/// Opt-in local retail fixtures should not fail when no dump is configured.
pub fn shaders_rpf_for_test() -> Option<PathBuf> {
    match shaders_rpf() {
        Ok(path) => Some(path),
        Err(err) => {
            eprintln!("skipped retail shader fixture: {err} (or set {SHADERS_ENV})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_requires_setting() {
        assert!(root_from(None).unwrap_err().to_string().contains(ROOT_ENV));
        assert!(root_from(Some("".into())).is_err());
        assert_eq!(
            root_from(Some("local-dump".into())).unwrap(),
            PathBuf::from("local-dump")
        );
    }
}
