//! Title-owned resources: output buffers from the title's allocator and its event callback.

use core::ffi::c_void;

use super::abi::{EventReplacement, MemAllocator};

/// The title's allocator. All four callbacks are present (checked at InitEx).
#[derive(Clone, Copy)]
pub struct Allocator(MemAllocator);

// SAFETY: the allocator is a set of title function pointers plus the title's object pointer;
// the title expects them to be called from AvPlayer threads.
unsafe impl Send for Allocator {}
unsafe impl Sync for Allocator {}

impl Allocator {
    pub fn new(m: MemAllocator) -> Option<Self> {
        (m.allocate.is_some()
            && m.deallocate.is_some()
            && m.allocate_texture.is_some()
            && m.deallocate_texture.is_some())
        .then_some(Self(m))
    }

    /// Allocate one output buffer. `texture` buffers hold video planes.
    pub fn allocate(&self, align: u32, size: u32, texture: bool) -> Option<GuestBuffer> {
        let f = if texture {
            self.0.allocate_texture
        } else {
            self.0.allocate
        };
        let f = f?;
        // SAFETY: title callback with the title's object pointer.
        let data = unsafe { f(self.0.object, align, size) }.cast::<u8>();
        // Lazy: an eagerly built buffer would be dropped on failure and hand NULL to the
        // title's deallocator.
        (!data.is_null()).then(|| GuestBuffer {
            alloc: *self,
            data,
            size,
            texture,
        })
    }
}

/// A buffer from the title's allocator, returned to it on drop. Buffers are dropped on the
/// title thread that stops, restarts or closes the player: workers hand them back to the
/// pool instead of dropping them.
pub struct GuestBuffer {
    alloc: Allocator,
    data: *mut u8,
    size: u32,
    texture: bool,
}

// SAFETY: the buffer is plain title memory owned exclusively by this value.
unsafe impl Send for GuestBuffer {}

impl GuestBuffer {
    pub fn ptr(&self) -> *mut u8 {
        self.data
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /// The buffer as a byte slice.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: the title allocated `size` bytes at `data` for this buffer.
        unsafe { core::slice::from_raw_parts_mut(self.data, self.size as usize) }
    }
}

impl Drop for GuestBuffer {
    fn drop(&mut self) {
        let f = if self.texture {
            self.alloc.0.deallocate_texture
        } else {
            self.alloc.0.deallocate
        };
        if let Some(f) = f {
            // SAFETY: returns the title's own allocation to the title.
            unsafe { f(self.alloc.0.object, self.data.cast::<c_void>()) };
        }
    }
}

/// The title's event sink. Called without any player lock held: the title's handler
/// (`sub_8D54860`) reenters StreamCount, GetStreamInfo, EnableStream and Start from the
/// READY event.
#[derive(Clone, Copy)]
pub struct Events(EventReplacement);

// SAFETY: as for `Allocator`.
unsafe impl Send for Events {}
unsafe impl Sync for Events {}

impl Events {
    pub fn new(e: EventReplacement) -> Self {
        Self(e)
    }

    pub fn has_callback(&self) -> bool {
        self.0.callback.is_some()
    }

    /// A state event (no payload).
    pub fn emit(&self, id: i32) {
        self.raw(id, core::ptr::null_mut());
    }

    /// EVENT_WARNING_ID with the warning code as payload.
    pub fn emit_warning(&self, code: i32) {
        let mut code = code;
        self.raw(super::abi::EVENT_WARNING_ID, (&raw mut code).cast());
    }

    fn raw(&self, id: i32, data: *mut c_void) {
        if let Some(cb) = self.0.callback {
            // SAFETY: title callback with the title's object pointer; `data` is null or
            // points to a local that outlives the call.
            unsafe { cb(self.0.object, id, 0, data) };
        }
    }
}
