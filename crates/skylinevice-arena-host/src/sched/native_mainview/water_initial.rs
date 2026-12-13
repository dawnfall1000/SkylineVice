//! Water first-init transfer provenance. Query retirement outside the frame
//! owner borrow. The recorder still checks the current whole-image state.
use crate::startup_reader_chokes::{self as chokes, InitialTransfer};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::FrameGeneration;

fn check(
    prior: InitialTransfer,
    format: vk::Format,
    key: FrameGeneration,
    command: vk::CommandBuffer,
    retired: impl FnOnce(FrameGeneration) -> Result<bool>,
) -> Result<()> {
    ensure!(
        prior.format == format && (format != vk::Format::R32_UINT || prior.zero_uint),
        "incompatible initial clear for {format:?}: {prior:?}"
    );
    ensure!(
        prior.command != vk::CommandBuffer::null() && command != vk::CommandBuffer::null(),
        "missing command buffer for initial clear {prior:?} or reader {command:?}"
    );
    if prior.key == key {
        ensure!(
            prior.command == command,
            "initial clear {prior:?} recorded on another command buffer than {command:?}"
        );
    } else {
        ensure!(
            retired(prior.key)
                .with_context(|| format!("checking retirement of initial clear {prior:?}"))?,
            "initial clear {prior:?} has not retired before {key:?}"
        );
    }
    Ok(())
}

pub(super) fn ready(
    image: usize,
    handle: vk::Image,
    format: vk::Format,
    key: FrameGeneration,
    command: vk::CommandBuffer,
) -> Result<InitialTransfer> {
    let context = || {
        format!(
            "water initial transfer image={image:#x} handle={handle:?} format={format:?} reader={key:?} command={command:?}"
        )
    };
    let prior = chokes::initial_transfer(image, handle)
        .with_context(context)?
        .context("missing initial transfer receipt")
        .with_context(context)?;
    check(
        prior,
        format,
        key,
        command,
        crate::startup_output::frame_generation_retired,
    )
    .with_context(context)?;
    Ok(prior)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn transfer() -> InitialTransfer {
        InitialTransfer {
            key: FrameGeneration::synthetic(1, 7),
            command: vk::CommandBuffer::from_raw(2),
            format: vk::Format::R32_UINT,
            zero_uint: true,
        }
    }

    fn no_query(_: FrameGeneration) -> Result<bool> {
        panic!("unexpected retirement query")
    }

    #[test]
    fn current_generation_requires_the_same_primary() {
        let p = transfer();
        assert!(check(p, p.format, p.key, p.command, no_query).is_ok());
        assert!(check(p, p.format, p.key, vk::CommandBuffer::from_raw(3), no_query).is_err());
    }

    #[test]
    fn another_generation_requires_confirmed_retirement_of_the_producer() {
        let p = transfer();
        for key in [
            FrameGeneration::synthetic(2, 7),
            FrameGeneration::synthetic(1, 8),
        ] {
            assert!(check(p, p.format, key, p.command, |_| Ok(false)).is_err());
            assert!(check(p, p.format, key, p.command, |_| anyhow::bail!("aborted")).is_err());
            assert!(
                check(
                    p,
                    p.format,
                    key,
                    vk::CommandBuffer::from_raw(3),
                    |queried| {
                        assert_eq!(queried, p.key);
                        Ok(true)
                    }
                )
                .is_ok()
            );
        }
    }

    #[test]
    fn only_uint_requires_explicit_zero_and_format_always_matches() {
        let mut p = transfer();
        p.zero_uint = false;
        assert!(check(p, p.format, p.key, p.command, no_query).is_err());
        for format in [vk::Format::R16_SFLOAT, vk::Format::R32_SFLOAT] {
            assert!(check(p, format, p.key, p.command, no_query).is_err());
            p.format = format;
            assert!(check(p, format, p.key, p.command, no_query).is_ok());
        }
    }
}
