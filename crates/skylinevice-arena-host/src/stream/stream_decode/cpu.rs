use super::validate_lengths;
use anyhow::{Context, Result, ensure};
use gdeflate_sys as ffi;
use std::ptr::NonNull;

/// One reusable NVIDIA libdeflate context per CPU decode worker.
pub(crate) struct CpuDecoder(NonNull<ffi::libdeflate_gdeflate_decompressor>);

impl CpuDecoder {
    pub(crate) fn new() -> Result<Self> {
        NonNull::new(unsafe { ffi::libdeflate_alloc_gdeflate_decompressor() })
            .map(Self)
            .context("allocate CPU GDeflate decoder")
    }

    /// The producer supplies one raw GDeflate 1.0 tile and its exact-size
    /// destination. The destination must be discarded on failure.
    pub(crate) fn decode_tile(&mut self, compressed: &[u8], destination: &mut [u8]) -> Result<()> {
        validate_lengths(compressed.len() as u64, destination.len() as u64)?;
        let mut page = ffi::libdeflate_gdeflate_in_page {
            data: compressed.as_ptr().cast(),
            nbytes: compressed.len(),
        };
        let mut written = 0;
        let status = unsafe {
            ffi::libdeflate_gdeflate_decompress(
                self.0.as_ptr(),
                &mut page,
                1,
                destination.as_mut_ptr().cast(),
                destination.len(),
                &mut written,
            )
        };
        ensure!(
            status == ffi::libdeflate_result_LIBDEFLATE_SUCCESS,
            "CPU GDeflate decode failed ({status})"
        );
        ensure!(
            written == destination.len(),
            "CPU GDeflate decoded {written} bytes, expected {}",
            destination.len()
        );
        Ok(())
    }
}

impl Drop for CpuDecoder {
    fn drop(&mut self) {
        unsafe { ffi::libdeflate_free_gdeflate_decompressor(self.0.as_ptr()) };
    }
}
