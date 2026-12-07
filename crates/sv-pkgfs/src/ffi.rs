use crate::{Error, Package, Stat};
use std::{
    ffi::{CStr, c_char, c_void},
    path::Path,
    ptr, slice,
};

fn call(f: impl FnOnce() -> crate::Result<i32>) -> i32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(value)) => value,
        Ok(Err(Error::NotFound(_))) => -2,
        Ok(Err(Error::Format(_))) => -3,
        Ok(Err(Error::Unsupported(_))) => -4,
        Ok(Err(Error::Io(..))) => -5,
        Ok(Err(Error::Run(_))) => -1,
        Err(_) => -6,
    }
}

/// The pointer must be null or a valid NUL-terminated UTF-8 string for the call.
unsafe fn text<'a>(p: *const c_char) -> crate::Result<&'a str> {
    if p.is_null() {
        return Err(Error::run("null path"));
    }
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .map_err(|_| Error::run("non-UTF-8 path"))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_open(
    pkg: *const c_char,
    cache: *const c_char,
    out: *mut *mut Package,
) -> i32 {
    call(|| {
        if out.is_null() {
            return Err(Error::run("null out"));
        }
        // SAFETY: C ABI requires valid output and live C strings.
        unsafe {
            out.write(ptr::null_mut());
        }
        let pkg = unsafe { text(pkg)? };
        let cache = if cache.is_null() {
            None
        } else {
            Some(Path::new(unsafe { text(cache)? }))
        };
        let handle = Box::into_raw(Box::new(Package::open_cached(pkg, cache)?));
        unsafe {
            out.write(handle);
        }
        Ok(0)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_close(pkg: *mut Package) {
    // SAFETY: ABI transfers sole ownership back once, with no operations in flight.
    if !pkg.is_null() {
        drop(unsafe { Box::from_raw(pkg) });
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_stat(pkg: *const Package, path: *const c_char, out: *mut Stat) -> i32 {
    call(|| {
        if out.is_null() {
            return Err(Error::run("null out"));
        }
        // SAFETY: ABI requires live handle, path and writable output.
        let pkg = unsafe { pkg.as_ref() }.ok_or_else(|| Error::run("null handle"))?;
        let value = pkg.stat(unsafe { text(path)? })?;
        unsafe {
            out.write(value);
        }
        Ok(0)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_read(
    pkg: *const Package,
    path: *const c_char,
    offset: u64,
    buf: *mut u8,
    len: usize,
    out: *mut usize,
) -> i32 {
    call(|| {
        if out.is_null() || (len != 0 && buf.is_null()) || len > isize::MAX as usize {
            return Err(Error::run("invalid read buffer"));
        }
        // SAFETY: ABI requires live handle/path and separately writable out and buffer.
        unsafe {
            out.write(0);
        }
        let pkg = unsafe { pkg.as_ref() }.ok_or_else(|| Error::run("null handle"))?;
        let buf = if len == 0 {
            &mut []
        } else {
            unsafe { slice::from_raw_parts_mut(buf, len) }
        };
        let n = pkg.read(unsafe { text(path)? }, offset, buf)?;
        unsafe {
            out.write(n);
        }
        Ok(0)
    })
}

/// Writes up to `cap` extents and the total count; returns 0 even when `cap` was too small.
#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_extents(
    pkg: *const Package,
    path: *const c_char,
    out: *mut crate::Extent,
    cap: usize,
    total: *mut usize,
) -> i32 {
    call(|| {
        if total.is_null() || (cap != 0 && out.is_null()) {
            return Err(Error::run("invalid extent buffer"));
        }
        // SAFETY: ABI requires live handle/path, `cap` writable extents and a writable total.
        unsafe {
            total.write(0);
        }
        let pkg = unsafe { pkg.as_ref() }.ok_or_else(|| Error::run("null handle"))?;
        let extents = pkg.extents(unsafe { text(path)? })?;
        for (i, x) in extents.iter().take(cap).enumerate() {
            unsafe {
                out.add(i).write(*x);
            }
        }
        unsafe {
            total.write(extents.len());
        }
        Ok(0)
    })
}

/// 0 with the absolute package range when the member is stored raw and contiguous; -4 when
/// it is not (compressed, sparse, fragmented, empty or encrypted).
#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_package_range(
    pkg: *const Package,
    path: *const c_char,
    offset: *mut u64,
    length: *mut u64,
) -> i32 {
    call(|| {
        if offset.is_null() || length.is_null() {
            return Err(Error::run("null out"));
        }
        // SAFETY: ABI requires live handle/path and writable outputs.
        unsafe {
            offset.write(0);
            length.write(0);
        }
        let pkg = unsafe { pkg.as_ref() }.ok_or_else(|| Error::run("null handle"))?;
        let (at, n) = pkg
            .package_range(unsafe { text(path)? })?
            .ok_or_else(|| Error::unsupported("member is not stored raw and contiguous"))?;
        unsafe {
            offset.write(at);
            length.write(n);
        }
        Ok(0)
    })
}

type Visitor = unsafe extern "C" fn(*mut c_void, *const c_char, *const Stat) -> i32;

#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_decode_kraken(
    src: *const u8,
    src_len: usize,
    flags: u32,
    split: u32,
    dst: *mut u8,
    dst_len: usize,
) -> i32 {
    call(|| {
        if src.is_null()
            || dst.is_null()
            || !(1..=0x40000).contains(&src_len)
            || !(1..=0x40000).contains(&dst_len)
        {
            return Err(Error::run("invalid codec buffer"));
        }
        // SAFETY: ABI requires separate, live byte arrays of the supplied lengths.
        let input = unsafe { slice::from_raw_parts(src, src_len) };
        let output = unsafe { slice::from_raw_parts_mut(dst, dst_len) };
        crate::decode_kraken(input, flags, split, output)?;
        Ok(0)
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn svpkg_list(
    pkg: *const Package,
    path: *const c_char,
    visit: Option<Visitor>,
    user: *mut c_void,
) -> i32 {
    call(|| {
        // SAFETY: ABI requires live handle/path and a callable visitor during list.
        let pkg = unsafe { pkg.as_ref() }.ok_or_else(|| Error::run("null handle"))?;
        let visit = visit.ok_or_else(|| Error::run("null visitor"))?;
        for (path, stat) in pkg.list_dir(unsafe { text(path)? })? {
            let path =
                std::ffi::CString::new(path).map_err(|_| Error::format("NUL in entry name"))?;
            if unsafe { visit(user, path.as_ptr(), &stat) } != 0 {
                return Ok(1);
            }
        }
        Ok(0)
    })
}
