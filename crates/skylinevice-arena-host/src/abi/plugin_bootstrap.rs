//! Opt-in bootstrap for a trusted, in-process Windows plugin.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, ensure};

use crate::startup_core_win32::GetProcAddress;

const ENV: &str = "SKYLINEVICE_PLUGIN_DLL";
const LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR: u32 = 0x0000_0100;
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetModuleHandleExW(flags: u32, name_or_address: *const u16, module: *mut *mut c_void)
    -> i32;
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
}

static ATTEMPTED: AtomicBool = AtomicBool::new(false);

type PluginInit = unsafe extern "C" fn(arena_module: *mut c_void) -> i32;

/// The owning UI callback calls this outside loader callbacks and before
/// acquiring any lock the plugin API may need. Reentrant calls return immediately.
pub(crate) fn initialize_once() {
    // This flag only claims the attempt; it publishes no data and nobody waits on it.
    if ATTEMPTED.load(Ordering::Relaxed)
        || ATTEMPTED
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return;
    }
    let Some(configured) = std::env::var_os(ENV) else {
        return;
    };
    match load_and_initialize(Path::new(&configured)) {
        Ok(0) => eprintln!("SkylineVice plugin loaded: sv_plugin_init_v1 returned 0"),
        Ok(code) => {
            eprintln!("SkylineVice plugin loaded and retained: sv_plugin_init_v1 returned {code}")
        }
        Err(error) => eprintln!("SkylineVice plugin refused: {error:#}"),
    }
}

fn load_and_initialize(configured: &Path) -> Result<i32> {
    let dll = validate_path(configured)?;
    let dll_wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    let mut arena = null_mut();
    // SAFETY: FROM_ADDRESS interprets the second argument as an address in this
    // DLL, not a string; `arena` is writable and the UI caller owns no new ref.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            initialize_once as *const () as *const u16,
            &mut arena,
        )
    };
    if found == 0 {
        return Err(std::io::Error::last_os_error()).context("locating the arena module");
    }
    // SAFETY: The validated path is absolute and NUL-terminated. Loading it
    // executes trusted plugin code; there is no fallback to another path.
    let plugin = unsafe {
        LoadLibraryExW(
            dll_wide.as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if plugin.is_null() {
        return Err(std::io::Error::last_os_error()).context("loading the selected plugin DLL");
    }
    // Keep the LoadLibraryExW reference for process lifetime. In particular,
    // an init error can come after the plugin registered live callbacks.
    // SAFETY: `plugin` is a live module and the symbol is NUL-terminated.
    let entry = unsafe { GetProcAddress(plugin, c"sv_plugin_init_v1".as_ptr()) };
    ensure!(
        !entry.is_null(),
        "loaded DLL does not export sv_plugin_init_v1"
    );
    // SAFETY: The explicitly trusted plugin must export the versioned C ABI.
    // The borrowed arena module handle is valid while we execute in the arena.
    Ok(unsafe { std::mem::transmute::<*const c_void, PluginInit>(entry)(arena) })
}

fn dll_drive(path: &Path) -> Result<u8> {
    // Windows absolute paths can still be UNC or device paths. Only allow
    // drive-letter paths, including the verbatim form canonicalize returns.
    let mut components = path.components();
    let drive = match (components.next(), components.next()) {
        (Some(Component::Prefix(prefix)), Some(Component::RootDir)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter),
            _ => None,
        },
        _ => None,
    }
    .context("expected an absolute drive-letter DLL path (no UNC or device namespace)")?;
    ensure!(
        !path.as_os_str().encode_wide().any(|unit| unit == 0)
            && !components.any(|component| {
                matches!(component, Component::Normal(name) if name.encode_wide().any(|unit| unit == u16::from(b':')))
            }),
        "DLL path contains a NUL or an alternate data stream"
    );
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dll")),
        "plugin path must have a .dll extension"
    );
    Ok(drive)
}

fn require_local_drive(drive: u8) -> Result<()> {
    let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: `root` is a NUL-terminated Windows drive root, including the slash.
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    ensure!(
        matches!(
            kind,
            DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_CDROM | DRIVE_RAMDISK
        ),
        "plugin path must be on a local drive (drive type {kind})"
    );
    Ok(())
}

fn validate_path(path: &Path) -> Result<PathBuf> {
    require_local_drive(dll_drive(path)?)?;
    let canonical = path
        .canonicalize()
        .context("canonicalizing the selected DLL path")?;
    // Reject links that resolve to a network path or to a non-DLL target.
    require_local_drive(dll_drive(&canonical)?)?;
    ensure!(
        canonical
            .metadata()
            .context("checking the selected DLL file")?
            .is_file(),
        "plugin path must identify a regular file"
    );
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_absolute_dos_and_verbatim_dll_paths() {
        for path in [r"C:\plugins\extension.DLL", r"\\?\C:\plugins\extension.dll"] {
            assert_eq!(dll_drive(Path::new(path)).unwrap(), b'C', "{path:?}");
        }
    }

    #[test]
    fn rejects_relative_unc_device_and_non_dll_paths() {
        for path in [
            "",
            "extension.dll",
            r"C:extension.dll",
            r"\\?\C:extension.dll",
            r"\plugins\extension.dll",
            r"\\server\share\extension.dll",
            r"\\?\UNC\server\share\extension.dll",
            r"\\.\C:\plugins\extension.dll",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\extension.dll",
            r"C:\plugins\extension.exe",
            r"C:\plugins\extension.dll:stream.dll",
            "C:\\plugins\\extension\0.dll",
        ] {
            assert!(dll_drive(Path::new(path)).is_err(), "{path:?}");
        }
    }

    #[test]
    fn requires_an_existing_regular_file_and_returns_canonical_path() -> Result<()> {
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sv-plugin-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root)?;
        let fixture = Fixture(root);
        let file = fixture.0.join("probe.DLL");
        let directory = fixture.0.join("not-a-file.dll");
        // Validation checks the path, not PE contents. Nothing is loaded by this test.
        std::fs::write(&file, [])?;
        std::fs::create_dir(&directory)?;
        assert_eq!(validate_path(&file)?, file.canonicalize()?);
        assert!(validate_path(&directory).is_err());
        assert!(validate_path(&fixture.0.join("missing.dll")).is_err());
        Ok(())
    }
}
