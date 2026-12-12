//! Scheduler reader admission ahead of generic primitive owners.

use crate::{
    startup_packed_scene_reader, startup_reader_chokes, startup_row180_c26, startup_row181_terrain_consumers,
};

pub(crate) fn register() {
    startup_reader_chokes::register_early_resolver(|image, record, field| {
        // Resolve even retired identities before any probe interprets a CPU record.
        if let Some(binding) = crate::startup_row180_synthesized_buffers::resolve_view_record(image, record)? {
            return Ok(Some(binding));
        }
        // Packed scene objects resolve by identity before generic field probes.
        if let Some(binding) = startup_packed_scene_reader::resolve(record, field)? {
            return Ok(Some(binding));
        }
        if let Some(binding) = crate::sched::startup_row180_ph_g4::c17_graphics_binding(image, record)? {
            return Ok(Some(binding));
        }
        if let Some(binding) = startup_row180_c26::resolve_reader_token(image, record)? {
            return Ok(Some(binding));
        }
        if field == startup_reader_chokes::Field::Descriptor {
            if let Some(binding) = crate::startup_seeded_uniform::resolve(image, record)? {
                return Ok(Some(binding));
            }
            return unsafe { startup_row181_terrain_consumers::binding(image, record) };
        }
        Ok(None)
    });
}
