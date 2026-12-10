//! Local title-data selection shared by runtime code, tools and fixtures.
//!
//! `SKYLINEVICE_DUMP` names either an extracted dump folder or a PS5 game package (`*.pkg`,
//! read in process through sv-pkgfs; nothing is extracted). Open title files with [`open`] /
//! [`open_shaders_rpf`]: the returned [`DumpFile`] serves positional reads from either source.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::env;

pub const ROOT_ENV: &str = "SKYLINEVICE_DUMP";
pub const SHADERS_ENV: &str = "SKYLINEVICE_SHADERS_RPF";

/// Host path of a dump member. Fails when the dump is a package (use [`open`]).
pub fn path(relative: &str) -> io::Result<PathBuf> {
    match source()? {
        Source::Dir(root) => Ok(root.join(relative)),
        Source::Pkg(pkg) => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{ROOT_ENV} is a package ({}); open {relative} with sv_core::dump::open", pkg.path.display()),
        )),
    }
}

fn root_from(value: Option<std::ffi::OsString>) -> io::Result<PathBuf> {
    value
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "set SKYLINEVICE_DUMP to the extracted PS5 dump root or the game .pkg",
            )
        })
}

/// Shader archive host path (`SKYLINEVICE_SHADERS_RPF`, else the folder dump's `shaders.rpf`).
pub fn shaders_rpf() -> io::Result<PathBuf> {
    match env::var_os(SHADERS_ENV).filter(|v| !v.is_empty()) {
        Some(value) => Ok(value.into()),
        None => path("shaders.rpf"),
    }
}

/// Open the shader archive from `SKYLINEVICE_SHADERS_RPF`, the dump folder or the dump package.
pub fn open_shaders_rpf() -> io::Result<DumpFile> {
    match env::var_os(SHADERS_ENV).filter(|v| !v.is_empty()) {
        Some(value) => DumpFile::host(PathBuf::from(value)),
        None => open("shaders.rpf"),
    }
}

/// Opt-in local retail fixtures should not fail when no dump is configured.
pub fn open_shaders_rpf_for_test() -> Option<DumpFile> {
    match open_shaders_rpf() {
        Ok(file) => Some(file),
        Err(err) => {
            eprintln!("skipped retail shader fixture: {err} (or set {SHADERS_ENV})");
            None
        }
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

pub const UI_FIXTURE_FXDB_ENV: &str = "SKYLINEVICE_UI_FIXTURE_FXDB";
const UI_FIXTURE_FXDB_DEFAULT: &str = "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin";

/// Mounted `sga_ps5_final_init.fxdb` capture read by the local UI fixtures:
/// `SKYLINEVICE_UI_FIXTURE_FXDB`, else the default capture location (not checked for existence).
pub fn ui_fixture_fxdb_path() -> PathBuf {
    env::var_os(UI_FIXTURE_FXDB_ENV).map_or_else(|| PathBuf::from(UI_FIXTURE_FXDB_DEFAULT), PathBuf::from)
}

/// Opt-in form of [`ui_fixture_fxdb_path`]: the variable when set, else the default capture only when it exists.
pub fn ui_fixture_fxdb_for_test() -> Option<PathBuf> {
    env::var_os(UI_FIXTURE_FXDB_ENV).map(PathBuf::from).or_else(|| {
        let default = PathBuf::from(UI_FIXTURE_FXDB_DEFAULT);
        default.exists().then_some(default)
    })
}

/// Where `SKYLINEVICE_DUMP` points.
#[derive(Clone)]
pub enum Source {
    Dir(PathBuf),
    Pkg(Arc<Package>),
}

/// True when `path` names a package file rather than a dump folder.
pub fn is_package(path: &Path) -> bool {
    path.is_file()
}

/// The configured dump. Packages are opened once per process and shared.
pub fn source() -> io::Result<Source> {
    source_at(&root_from(env::var_os(ROOT_ENV))?)
}

pub fn source_at(root: &Path) -> io::Result<Source> {
    if !is_package(root) {
        return Ok(Source::Dir(root.to_path_buf()));
    }
    static OPEN: Mutex<Option<Arc<Package>>> = Mutex::new(None);
    let mut open = OPEN.lock().unwrap();
    if let Some(pkg) = open.as_ref().filter(|p| p.path == root) {
        return Ok(Source::Pkg(pkg.clone()));
    }
    let pkg = Arc::new(Package::open(root)?);
    *open = Some(pkg.clone());
    Ok(Source::Pkg(pkg))
}

/// Open a dump member (`relative` is app0-relative, e.g. `sce_module/libc.prx`).
pub fn open(relative: &str) -> io::Result<DumpFile> {
    match source()? {
        Source::Dir(root) => DumpFile::host(root.join(relative)),
        Source::Pkg(pkg) => DumpFile::member(pkg, relative),
    }
}

/// `(size, is_dir)` of a dump member.
pub fn stat(relative: &str) -> io::Result<(u64, bool)> {
    match source()? {
        Source::Dir(root) => {
            let meta = std::fs::metadata(root.join(relative))?;
            Ok((if meta.is_dir() { 0 } else { meta.len() }, meta.is_dir()))
        }
        Source::Pkg(pkg) => pkg.stat(relative),
    }
}

/// Direct children `(name, is_dir)` of a dump directory, sorted by name.
pub fn list(relative: &str) -> io::Result<Vec<(String, bool)>> {
    let mut entries = match source()? {
        Source::Dir(root) => std::fs::read_dir(root.join(relative))?
            .map(|e| {
                let e = e?;
                Ok((e.file_name().to_string_lossy().into_owned(), std::fs::metadata(e.path())?.is_dir()))
            })
            .collect::<io::Result<Vec<_>>>()?,
        Source::Pkg(pkg) => pkg.list(relative)?,
    };
    entries.sort();
    Ok(entries)
}

/// An opened PS5 package (sv-pkgfs, read in place; thread-safe, positional reads).
pub struct Package {
    path: PathBuf,
    inner: sv_pkgfs::Package,
}

/// Optional explicit sv-pkgfs `.svidx` sidecar (never next to the package; see sv_pkgfs.h).
pub const INDEX_ENV: &str = "SKYLINEVICE_PKGFS_INDEX";

/// sv-pkgfs member paths are exact, root-relative and `/`-separated.
fn member_path(relative: &str) -> String {
    relative.replace('\\', "/").trim_start_matches('/').trim_end_matches('/').to_owned()
}

fn pkg_error(pkg: &Path, relative: &str, e: sv_pkgfs::Error) -> io::Error {
    let kind = match &e {
        sv_pkgfs::Error::NotFound(_) => io::ErrorKind::NotFound,
        sv_pkgfs::Error::Unsupported(_) => io::ErrorKind::Unsupported,
        sv_pkgfs::Error::Format(_) => io::ErrorKind::InvalidData,
        _ => io::ErrorKind::Other,
    };
    io::Error::new(kind, format!("{}!/{relative}: {e}", pkg.display()))
}

impl Package {
    /// Opens read-only; uses the `SKYLINEVICE_PKGFS_INDEX` sidecar when set.
    pub fn open(path: &Path) -> io::Result<Self> {
        let index = env::var_os(INDEX_ENV).filter(|v| !v.is_empty()).map(PathBuf::from);
        let inner = sv_pkgfs::Package::open_cached(path, index.as_deref())
            .map_err(|e| pkg_error(path, "", e))?;
        Ok(Self { path: path.to_path_buf(), inner })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The sv-pkgfs reader (extents, package ranges, raw stats).
    pub fn reader(&self) -> &sv_pkgfs::Package {
        &self.inner
    }

    pub fn stat(&self, relative: &str) -> io::Result<(u64, bool)> {
        let st = self.inner.stat(&member_path(relative)).map_err(|e| pkg_error(&self.path, relative, e))?;
        let is_dir = st.attributes & sv_pkgfs::DIRECTORY != 0;
        Ok((if is_dir { 0 } else { st.size }, is_dir))
    }

    /// `member` is an sv-pkgfs member path (see [`DumpFile::member`]).
    pub fn read_at(&self, member: &str, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(member, offset, buf).map_err(|e| pkg_error(&self.path, member, e))
    }

    /// `(package_offset, length)` when the member is stored raw and contiguous in the `.pkg`.
    pub fn package_range(&self, relative: &str) -> io::Result<Option<(u64, u64)>> {
        self.inner.package_range(&member_path(relative)).map_err(|e| pkg_error(&self.path, relative, e))
    }

    pub fn list(&self, relative: &str) -> io::Result<Vec<(String, bool)>> {
        let dir = member_path(relative);
        let entries = self.inner.list_dir(&dir).map_err(|e| pkg_error(&self.path, relative, e))?;
        Ok(entries
            .map(|(path, st)| {
                let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                (name, st.attributes & sv_pkgfs::DIRECTORY != 0)
            })
            .collect())
    }
}

enum Backing {
    Host(File),
    Member { pkg: Arc<Package>, member: String },
}

/// A dump file opened from a folder or a package. `Read + Seek` keep a private cursor;
/// [`DumpFile::read_at`] / [`DumpFile::read_range`] are positional and need no `&mut`.
pub struct DumpFile {
    backing: Backing,
    name: String,
    len: u64,
    pos: u64,
}

#[cfg(windows)]
fn host_read_at(f: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(f, buf, offset)
}
#[cfg(unix)]
fn host_read_at(f: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, buf, offset)
}

impl DumpFile {
    pub fn host(path: PathBuf) -> io::Result<Self> {
        let file = File::open(&path).map_err(|e| io::Error::new(e.kind(), format!("open {}: {e}", path.display())))?;
        let len = file.metadata()?.len();
        Ok(Self { backing: Backing::Host(file), name: path.display().to_string(), len, pos: 0 })
    }

    pub fn member(pkg: Arc<Package>, relative: &str) -> io::Result<Self> {
        let (len, is_dir) = pkg.stat(relative)?;
        if is_dir {
            return Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}!/{relative}", pkg.path.display())));
        }
        let name = format!("{}!/{relative}", pkg.path.display());
        Ok(Self { backing: Backing::Member { member: member_path(relative), pkg }, name, len, pos: 0 })
    }

    /// `host/path` or `package.pkg!/member`, for messages.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Read at `offset` without touching the cursor; short only at EOF.
    pub fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        let mut done = 0;
        while done < buf.len() {
            let n = match &self.backing {
                Backing::Host(f) => host_read_at(f, &mut buf[done..], offset + done as u64),
                Backing::Member { pkg, member } => pkg.read_at(member, offset + done as u64, &mut buf[done..]),
            };
            match n {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(done)
    }

    /// Exactly `len` bytes at `offset`.
    pub fn read_range(&self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; len];
        if self.read_at(offset, &mut bytes)? != len {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("{}: short read at {offset:#x}", self.name)));
        }
        Ok(bytes)
    }
}

impl Read for DumpFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.read_at(self.pos, buf)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for DumpFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(d) => self.len.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        self.pos = pos.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before start"))?;
        Ok(self.pos)
    }
}

impl std::fmt::Debug for DumpFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DumpFile({}, {} bytes)", self.name, self.len)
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

    #[test]
    fn member_paths_are_exact() {
        assert_eq!(member_path("/sce_module\\libc.prx"), "sce_module/libc.prx");
        assert_eq!(member_path(""), "");
        assert_eq!(member_path("sce_sys/"), "sce_sys");
    }

    #[test]
    fn folder_dump_reads_positionally() {
        let dir = std::env::temp_dir().join(format!("sv-dump-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sce_module")).unwrap();
        std::fs::write(dir.join("shaders.rpf"), (0u8..=255).collect::<Vec<_>>()).unwrap();
        let Source::Dir(root) = source_at(&dir).unwrap() else { panic!("folder is a Dir") };
        let mut host = DumpFile::host(root.join("shaders.rpf")).unwrap();
        host.seek(SeekFrom::Start(0x40)).unwrap();
        let mut a = [0u8; 16];
        host.read_exact(&mut a).unwrap();
        assert_eq!(a, core::array::from_fn(|i| 0x40 + i as u8));
        assert_eq!(host.read_range(0xf8, 8).unwrap(), (0xf8u8..=0xff).collect::<Vec<_>>());
        assert!(host.read_range(0xf8, 9).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    /// Real package: set SKYLINEVICE_TEST_PKG (and optionally SKYLINEVICE_PKGFS_INDEX).
    #[test]
    fn real_package_reads_members_in_place() {
        let Some(pkg) = env::var_os("SKYLINEVICE_TEST_PKG").filter(|v| !v.is_empty()) else {
            eprintln!("skipped: set SKYLINEVICE_TEST_PKG to a plaintext PS5 game .pkg");
            return;
        };
        let pkg = Arc::new(Package::open(Path::new(&pkg)).unwrap());
        let mut libc = DumpFile::member(pkg.clone(), "/sce_module/libc.prx").unwrap();
        assert!(libc.len() > 0x1000);
        let mut head = [0u8; 4];
        libc.read_exact(&mut head).unwrap();
        // Stored raw and contiguous: the in-place range must hold the same bytes.
        let (at, len) = pkg.package_range("sce_module/libc.prx").unwrap().expect("libc.prx is raw");
        assert_eq!(len, libc.len());
        let raw = File::open(pkg.path()).unwrap();
        let mut direct = [0u8; 4];
        host_read_at(&raw, &mut direct, at).unwrap();
        assert_eq!(head, direct);
        assert!(pkg.list("sce_module").unwrap().iter().any(|(n, d)| n == "libc.prx" && !d));
        assert!(pkg.stat("sce_module").unwrap().1);
        assert_eq!(pkg.stat("missing").unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
