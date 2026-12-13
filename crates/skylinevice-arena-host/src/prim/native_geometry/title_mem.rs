//! Title memory and title TLS access for the native geometry tier.
//!
//! Game-core cells the ported drivers read or write stay title memory (S4 P6:
//! "TLS cell accesses stay title-memory accesses"; MD-5: "title cells written
//! 1:1"). Globals are named by ELF VA; pointers loaded from title memory are
//! absolute addresses. Tests run the same code over [`FakeMemory`].

use anyhow::{Result, bail, ensure};
use std::cell::Cell;

/// ELF VA -> PE RVA (`PE RVA = VA + 0x10000`).
pub(crate) const PE_BIAS: usize = 0x10000;

/// Byte access to the mapped title (absolute addresses) plus the image base for globals.
pub(crate) trait TitleMemory {
    /// Absolute address of the ELF global `va`.
    fn global(&self, va: u32) -> usize;
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()>;

    /// A shader-only source may be outside the mapped CPU title pages.
    fn read_gpu_input(&self, address: usize, out: &mut [u8]) -> Result<()> {
        self.read(address, out)
    }

    fn u8_at(&self, address: usize) -> Result<u8> {
        let mut b = [0; 1];
        self.read(address, &mut b)?;
        Ok(b[0])
    }
    fn u16_at(&self, address: usize) -> Result<u16> {
        let mut b = [0; 2];
        self.read(address, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }
    fn u32_at(&self, address: usize) -> Result<u32> {
        let mut b = [0; 4];
        self.read(address, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    fn u64_at(&self, address: usize) -> Result<u64> {
        let mut b = [0; 8];
        self.read(address, &mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    fn f32_at(&self, address: usize) -> Result<f32> {
        Ok(f32::from_bits(self.u32_at(address)?))
    }
    fn put_u8(&mut self, address: usize, v: u8) -> Result<()> {
        self.write(address, &[v])
    }
    fn put_u32(&mut self, address: usize, v: u32) -> Result<()> {
        self.write(address, &v.to_le_bytes())
    }
    fn put_u64(&mut self, address: usize, v: u64) -> Result<()> {
        self.write(address, &v.to_le_bytes())
    }
    fn put_f32(&mut self, address: usize, v: f32) -> Result<()> {
        self.put_u32(address, v.to_bits())
    }
    fn or_u8(&mut self, address: usize, bits: u8) -> Result<()> {
        let v = self.u8_at(address)?;
        self.put_u8(address, v | bits)
    }
    fn or_u32(&mut self, address: usize, bits: u32) -> Result<()> {
        let v = self.u32_at(address)?;
        self.put_u32(address, v | bits)
    }
    fn or_u64(&mut self, address: usize, bits: u64) -> Result<()> {
        let v = self.u64_at(address)?;
        self.put_u64(address, v | bits)
    }
    /// Pointer-sized global (`qword_*` holding a title pointer).
    fn global_ptr(&self, va: u32) -> Result<usize> {
        Ok(self.u64_at(self.global(va))? as usize)
    }
}

/// The live title image (`sv_core::startup_core_win32::title_image`).
pub(crate) struct ImageMemory {
    pe_base: usize,
}

impl ImageMemory {
    pub(crate) fn live() -> Result<Self> {
        let Some((pe_base, _)) = sv_core::startup_core_win32::title_image() else {
            bail!("native geometry: title image is not attached");
        };
        Ok(Self { pe_base })
    }
}

impl TitleMemory for ImageMemory {
    fn read_gpu_input(&self, address: usize, out: &mut [u8]) -> Result<()> {
        sv_core::startup_title_memory::read_title_memory(address as *const u8, out)
    }
    fn global(&self, va: u32) -> usize {
        self.pe_base + PE_BIAS + va as usize
    }
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        ensure!(address >= 0x10000, "title read at {address:#x}");
        // SAFETY: globals lie in the mapped image; pointers were loaded from title memory
        // and are read on the title thread that owns them, exactly as the stock body did.
        unsafe { std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len()) };
        Ok(())
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        ensure!(address >= 0x10000, "title write at {address:#x}");
        // SAFETY: as `read`; the stock body performs the same store at the same program point.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
        Ok(())
    }
}

thread_local! {
    /// `fs:[0]` of the title thread running the current native job (0 = unknown).
    static GUEST_TLS: Cell<usize> = const { Cell::new(0) };
}

/// Set by the job thunk (B1 facade wiring) before a native job runs on a title worker.
#[allow(dead_code)]
pub(crate) fn set_guest_tls(tls: usize) {
    GUEST_TLS.with(|cell| cell.set(tls));
}

pub(crate) fn guest_tls() -> Option<usize> {
    GUEST_TLS.with(|cell| Some(cell.get()).filter(|tls| *tls != 0))
}

/// Title TLS cells the ported drivers read (offsets below `fs:[0]`).
pub(crate) mod tls {
    /// `fs:-0x28` renderer context (null on this build).
    pub(crate) const CTX: usize = 0x28;
    /// `fs:-0xF0` thread flags (`& 6`: secondary scheduler thread, `& 0x20`).
    pub(crate) const THREAD_FLAGS: usize = 0xF0;
    /// `fs:-0x144` (324) render lane.
    pub(crate) const LANE: usize = 0x144;
    /// `fs:-0x3F0` (1008) companion context (null on this build).
    pub(crate) const COMPANION: usize = 0x3F0;
    /// `fs:-0x3F8` (1016) view/stack index.
    pub(crate) const STACK: usize = 0x3F8;
    /// `fs:-0xA3C` (2620) main-view marker; job 74 also stores 1 here after
    /// `BindRetailRotatingFrameConstantRows` (012059F0 pseudo-C `*(v103 - 2620) = 1`).
    pub(crate) const MAIN_VIEW: usize = 0xA3C;
}

/// Lane and stack bytes of the current title thread.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LaneSlot {
    pub lane: u8,
    pub stack: u8,
}

impl LaneSlot {
    pub(crate) fn read(mem: &dyn TitleMemory, tls_base: usize) -> Result<Self> {
        Ok(Self { lane: mem.u8_at(tls_base - tls::LANE)?, stack: mem.u8_at(tls_base - tls::STACK)? })
    }
    /// `stack + lane` (the 68/128-byte cell index of the frame-constant tables).
    pub(crate) fn slot(self) -> usize {
        self.stack as usize + self.lane as usize
    }
}

#[cfg(test)]
pub(crate) use fake::FakeMemory;

#[cfg(test)]
mod fake {
    use super::*;
    use std::collections::BTreeMap;

    /// Sparse little-endian memory; globals live at `BASE + PE_BIAS + va`.
    #[derive(Default)]
    pub(crate) struct FakeMemory {
        pub bytes: BTreeMap<usize, u8>,
    }

    pub(crate) const BASE: usize = 0x1_0000_0000;

    impl FakeMemory {
        pub(crate) fn g(&self, va: u32) -> usize {
            BASE + PE_BIAS + va as usize
        }
    }

    impl TitleMemory for FakeMemory {
        fn global(&self, va: u32) -> usize {
            BASE + PE_BIAS + va as usize
        }
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.bytes.get(&(address + i)).copied().unwrap_or(0);
            }
            Ok(())
        }
        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            for (i, b) in bytes.iter().enumerate() {
                self.bytes.insert(address + i, *b);
            }
            Ok(())
        }
    }
}
