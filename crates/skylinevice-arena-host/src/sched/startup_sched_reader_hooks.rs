//! Scheduler reader admission ahead of generic primitive owners.

use crate::{startup_reader_chokes, startup_row180_c26, startup_row181_terrain_consumers};

pub(crate) fn register() {
    startup_reader_chokes::register_early_resolver(|image, record, field| {
        if let Some(binding) = startup_row180_c26::resolve_reader_token(image, record)? {
            return Ok(Some(binding));
        }
        if field == startup_reader_chokes::Field::Descriptor {
            return unsafe { startup_row181_terrain_consumers::binding(image, record) };
        }
        Ok(None)
    });
}
