//! Retained CPU-only helper adapters. No original renderer/packer invocation.
//! Exact ABIs/effects: contracts/cpu-numeric/inputs.md. The caller supplies
//! build-resolved original CPU leaves and the executing-base sincos provider.
use super::{CpuHelpers, LightBytes, PrepareError, ProxyInputs};
use std::{marker::PhantomData, ptr::NonNull, rc::Rc};

pub type EngineSlot = unsafe extern "sysv64" fn(*const u8, u8) -> i32;
pub type ProxyRadius = unsafe extern "sysv64" fn(*const u8) -> f32;
pub type BaseSinCos = unsafe extern "sysv64" fn(f32, *mut f32, *mut f32);
#[derive(Clone, Copy)]
pub struct CpuSymbols {
    pub engine_slot: EngineSlot,
    pub proxy_radius: ProxyRadius,
    pub sincos: BaseSinCos,
}
#[derive(Clone, Copy)]
pub struct ProxyRuntimeLanes {
    /// Original numerical angle conversion at9C7A850, not degrees guessed here.
    pub angle_scale: f32,
    pub viewport_default_lane1: f32,
}
/// !Send/!Sync retained helper view under the same scheduling interval as
/// ProducerBorrow. Native snapshot ownership does not confer title lifetime.
pub struct OriginalCpuHelpers<'a> {
    original_array: NonNull<u8>,
    count: usize,
    symbols: CpuSymbols,
    lanes: ProxyRuntimeLanes,
    _snapshots: PhantomData<&'a [LightBytes]>,
    _same_thread: PhantomData<Rc<()>>,
}
impl<'a> OriginalCpuHelpers<'a> {
    /// # Safety
    /// The actual title CPU light array remains valid and immutable for this
    /// lifetime, byte-equivalent to snapshots, under the SAME producer interval
    /// used by ProducerBorrow. Symbols have the documented original build ABI,
    /// CPU cache/config/root publications and ordinary CPU flags remain live,
    /// and the pinned diagnostic holes remain uninstalled. No renderer context
    /// is permitted. Routines may not unwind through these non-unwind ABIs.
    pub unsafe fn new(
        original_array: NonNull<u8>,
        snapshots: &'a [LightBytes],
        symbols: CpuSymbols,
        lanes: ProxyRuntimeLanes,
    ) -> Result<Self, PrepareError> {
        if snapshots
            .len()
            .checked_mul(976)
            .is_none_or(|n| n > isize::MAX as usize)
        {
            return Err(PrepareError::SourceRange {
                index: snapshots.len(),
                field: "CPU helper array span",
            });
        }
        Ok(Self {
            original_array,
            count: snapshots.len(),
            symbols,
            lanes,
            _snapshots: PhantomData,
            _same_thread: PhantomData,
        })
    }
    fn original(&self, index: u32) -> Result<*const u8, PrepareError> {
        if index as usize >= self.count {
            return Err(PrepareError::SourceRange {
                index: index as usize,
                field: "CPU helper original index",
            });
        }
        // SAFETY: constructor proves one live array span and bounded offset.
        Ok(unsafe { self.original_array.as_ptr().add(index as usize * 976) })
    }
}
impl CpuHelpers for OriginalCpuHelpers<'_> {
    fn engine_slot(&mut self, title_index: u32, source_bit_b: bool) -> Result<i32, PrepareError> {
        let source = self.original(title_index)?;
        // SAFETY: lifetime/build/helper invariants established at construction.
        Ok(unsafe { (self.symbols.engine_slot)(source, u8::from(source_bit_b)) })
    }
    fn proxy_inputs(
        &mut self,
        title_index: u32,
        light: &LightBytes,
    ) -> Result<ProxyInputs, PrepareError> {
        let source = self.original(title_index)?;
        // SAFETY: actual same-generation CPU source, not a padded/fake root.
        let radius = unsafe { (self.symbols.proxy_radius)(source) };
        let sincos = if light.kind() == 2 {
            let mut sine = 0.0;
            let mut cosine = 0.0;
            let angle = light.f32(0x5c) * self.lanes.angle_scale;
            // SAFETY: executing-base ABI with distinct initialized f32 outputs.
            unsafe { (self.symbols.sincos)(angle, &mut sine, &mut cosine) };
            Some([sine, cosine])
        } else {
            None
        };
        Ok(ProxyInputs {
            radius,
            sincos,
            viewport_default_lane1: self.lanes.viewport_default_lane1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    unsafe extern "sysv64" fn slot(l: *const u8, b: u8) -> i32 {
        // Witness reads only the known test array; models no title cache.
        (unsafe { i32::from(*l) }) + i32::from(b) * 100
    }
    unsafe extern "sysv64" fn radius(l: *const u8) -> f32 {
        unsafe { f32::from(*l) }
    }
    unsafe extern "sysv64" fn trig(a: f32, s: *mut f32, c: *mut f32) {
        unsafe {
            *s = a;
            *c = -a;
        }
    }
    #[test]
    fn retained_helpers_transport_sysv_source_a2_angle_and_separate_outputs() {
        let mut original = vec![0u8; 2 * 976];
        original[0] = 7;
        original[976] = 11;
        let mut snapshots = vec![LightBytes(Box::new([0; 976])); 2];
        snapshots[1].0[0x84..0x88].copy_from_slice(&2u32.to_le_bytes());
        snapshots[1].0[0x5c..0x60].copy_from_slice(&3f32.to_le_bytes());
        snapshots[0].0[0] = 7;
        snapshots[1].0[0] = 11;
        original[..976].copy_from_slice(&*snapshots[0].0);
        original[976..].copy_from_slice(&*snapshots[1].0);
        let symbols = CpuSymbols {
            engine_slot: slot,
            proxy_radius: radius,
            sincos: trig,
        };
        let mut h = unsafe {
            OriginalCpuHelpers::new(
                NonNull::new(original.as_mut_ptr()).unwrap(),
                &snapshots,
                symbols,
                ProxyRuntimeLanes {
                    angle_scale: 2.0,
                    viewport_default_lane1: 0.25,
                },
            )
            .unwrap()
        };
        assert_eq!(h.engine_slot(1, true).unwrap(), 111);
        assert_eq!(h.engine_slot(0, false).unwrap(), 7);
        let p = h.proxy_inputs(1, &snapshots[1]).unwrap();
        assert_eq!(p.radius, 11.0);
        assert_eq!(p.sincos, Some([6.0, -6.0]));
        assert_eq!(p.viewport_default_lane1, 0.25);
        assert!(h.proxy_inputs(0, &snapshots[0]).unwrap().sincos.is_none());
        assert!(matches!(
            h.engine_slot(2, false),
            Err(PrepareError::SourceRange {
                field: "CPU helper original index",
                ..
            })
        ));
    }
}
