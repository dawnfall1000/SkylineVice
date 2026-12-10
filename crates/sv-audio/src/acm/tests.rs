use super::*;

#[repr(align(128))]
struct Aligned<T>(T);

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.0002, "{actual} != {expected}");
}

#[test]
fn fft_builder_defers_output_and_submission_publishes_receipt() {
    let mut commands = [0u8; 256];
    let mut info = AcmBatchInfo {
        buffer: commands.as_mut_ptr().cast(),
        offset: 0,
        buffer_size: commands.len(),
    };
    let mut input = Aligned([0.0f32; 128]);
    input.0[1] = 1.0;
    let mut output = Aligned([3.0f32; 256]);
    let mut receipt = 0;
    let mut error = AcmBatchError { reserved: [1; 8] };
    let mut service = Service::default();
    let context = service.create();
    let other = service.create();
    unsafe {
        // Temporary arrays do not live until submission.
        let sources = [input.0.as_ptr().cast()];
        let destinations = [output.0.as_mut_ptr().cast()];
        assert_eq!(
            skylinevice_native_acm_fft(
                &mut info,
                256,
                1,
                0,
                sources.as_ptr(),
                0,
                destinations.as_ptr(),
                1
            ),
            0
        );
    }
    assert_eq!(info.offset, 72);
    assert_eq!(output.0, [3.0; 256]);
    assert_eq!(
        unsafe {
            service.submit(
                context,
                1,
                [&raw const info].as_ptr(),
                &mut error,
                &mut receipt,
            )
        },
        Ok(())
    );
    assert_ne!(receipt, 0);
    assert_eq!(error.reserved, [0; 8]);
    near(output.0[0], 1.0);
    near(output.0[1], -1.0);
    near(output.0[128], 0.0);
    near(output.0[129], -1.0);
    assert_eq!(service.wait(other, receipt), BAD_POINTER);
    assert_eq!(service.wait(context, receipt), 0);
    assert_eq!(service.wait(context, receipt), BAD_POINTER);
    assert_eq!(service.destroy(context), 0);
    assert_eq!(service.wait(context, receipt), BAD_CONTEXT);
}

#[test]
fn invalid_later_buffer_does_not_execute_earlier_fft() {
    let mut commands = [0u8; 72];
    let mut garbage = [0u8; 8];
    let mut info = AcmBatchInfo {
        buffer: commands.as_mut_ptr().cast(),
        offset: 0,
        buffer_size: 71,
    };
    let invalid = AcmBatchInfo {
        buffer: garbage.as_mut_ptr().cast(),
        offset: 8,
        buffer_size: 8,
    };
    let input = Aligned([1.0f32; 128]);
    let mut output = Aligned([3.0f32; 256]);
    let sources = [input.0.as_ptr().cast()];
    let destinations = [output.0.as_mut_ptr().cast()];
    let build = |info| unsafe {
        skylinevice_native_acm_fft(
            info,
            256,
            1,
            0,
            sources.as_ptr(),
            0,
            destinations.as_ptr(),
            1,
        )
    };
    assert_eq!(build(&mut info), BATCH_FULL);
    assert_eq!(info.offset, 0);
    info.buffer_size = commands.len();
    assert_eq!(build(&mut info), 0);
    let mut service = Service::default();
    let context = service.create();
    let mut receipt = 123;
    assert_eq!(
        unsafe {
            service.submit(
                context,
                2,
                [&raw const info, &raw const invalid].as_ptr(),
                std::ptr::null_mut(),
                &mut receipt,
            )
        },
        Err(BAD_POINTER)
    );
    assert_eq!(receipt, 123);
    assert_eq!(output.0, [3.0; 256]);
}

fn check_reverb_group_bounds(service: &mut Service, context: u32, info: AcmBatchInfo) {
    let header = info.buffer.cast::<ReverbHeader>();
    let group = info
        .buffer
        .cast::<u8>()
        .wrapping_add(size_of::<ReverbHeader>() + size_of::<ReverbSource>())
        .cast::<ReverbGroup>();
    // SAFETY: the single-command fixture has one source, one group and two routes.
    unsafe {
        let valid_header = header.read_unaligned();
        let valid_group = group.read_unaligned();
        assert_eq!((valid_header.groups, valid_group.count), (1, 2));
        let mut reject = |info: AcmBatchInfo| {
            let mut receipt = 123;
            let mut error = AcmBatchError { reserved: [1; 8] };
            assert_eq!(
                service.submit(
                    context,
                    1,
                    [&raw const info].as_ptr(),
                    &mut error,
                    &mut receipt,
                ),
                Err(BAD_POINTER)
            );
            assert_eq!((receipt, error.reserved), (123, [1; 8]));
        };

        // A header claiming more groups than the used prefix can contain is malformed.
        header.write_unaligned(ReverbHeader {
            groups: 2,
            ..valid_header
        });
        reject(info);
        header.write_unaligned(valid_header);

        // The group count must be legal and agree with the available route bytes.
        for count in [0, GROUP_SIZE as u32 + 1, 3, 1] {
            group.write_unaligned(ReverbGroup {
                count,
                ..valid_group
            });
            reject(info);
        }
        group.write_unaligned(valid_group);

        // Trim one route from the command and submit a prefix-only allocation. No tail
        // exists in this allocation, even though the group still declares both routes.
        let truncated = info.offset - size_of::<ReverbRoute>();
        header.write_unaligned(ReverbHeader {
            common: Header {
                bytes: truncated as u32,
                ..valid_header.common
            },
            ..valid_header
        });
        let mut prefix = vec![0u8; truncated].into_boxed_slice();
        std::ptr::copy_nonoverlapping(info.buffer.cast::<u8>(), prefix.as_mut_ptr(), truncated);
        header.write_unaligned(valid_header);
        reject(AcmBatchInfo {
            buffer: prefix.as_mut_ptr().cast(),
            offset: truncated,
            buffer_size: truncated,
        });

        // The entire used prefix is sufficient for a valid reverb job, without any tail.
        let mut prefix = vec![0u8; info.offset].into_boxed_slice();
        std::ptr::copy_nonoverlapping(info.buffer.cast::<u8>(), prefix.as_mut_ptr(), info.offset);
        let mut jobs = Vec::new();
        assert_eq!(
            decode(
                AcmBatchInfo {
                    buffer: prefix.as_mut_ptr().cast(),
                    offset: info.offset,
                    buffer_size: info.offset,
                },
                &mut jobs,
            ),
            Ok(())
        );
        assert!(
            matches!(jobs.as_slice(), [Job::Reverb { channels, .. }] if channels[0].routes.len() == 2)
        );
    }
}

#[test]
fn reverb_uses_old_partitions_and_overlap_for_each_output() {
    const B: usize = 128;
    let mut commands = [0u8; 1024];
    let mut input_pcm = Aligned([0.0f32; B]);
    let mut history_pcm = Aligned([0.0f32; B * 4]);
    let mut ir_a = Aligned([0.0f32; B * 4]);
    let mut ir_b = Aligned([0.0f32; B * 2]);
    // A: delay 1 at gain 1, plus delay B at gain 2. B: zero delay at gain 3.
    let mut tap = [0.0f32; B];
    tap[1] = 1.0;
    dsp::pack(&dsp::forward_real(&tap, B * 2), &mut ir_a.0[..B * 2]);
    tap[1] = 0.0;
    tap[0] = 2.0;
    dsp::pack(&dsp::forward_real(&tap, B * 2), &mut ir_a.0[B * 2..]);
    tap[0] = 3.0;
    dsp::pack(&dsp::forward_real(&tap, B * 2), &mut ir_b.0);
    let mut overlap_a = Aligned([0.0f32; B]);
    let mut overlap_b = Aligned([0.0f32; B]);
    let mut pcm_a = Aligned([0.0f32; B]);
    let mut pcm_b = Aligned([0.0f32; B]);
    let history = AcmReverbBuffer {
        samples: history_pcm.0.as_mut_ptr().cast(),
        block_metadata: std::ptr::null(),
    };
    let filter_a = AcmReverbBuffer {
        samples: ir_a.0.as_mut_ptr().cast(),
        block_metadata: std::ptr::null(),
    };
    let filter_b = AcmReverbBuffer {
        samples: ir_b.0.as_mut_ptr().cast(),
        block_metadata: std::ptr::null(),
    };
    let history = [&raw const history];
    let filter_a = [&raw const filter_a];
    let filter_b = [&raw const filter_b];

    let a_samples = [pcm_a.0.as_mut_ptr().cast()];
    let b_samples = [pcm_b.0.as_mut_ptr().cast()];
    let a_workspace = [overlap_a.0.as_mut_ptr().cast()];
    let b_workspace = [overlap_b.0.as_mut_ptr().cast()];
    let mut source = AcmReverbInput {
        block_size: B as u32,
        block_count: 2,
        channel_count: 1,
        sample_format: 0,
        current_block: 0,
        available_blocks: 0,
        history: history.as_ptr(),
        input_channels: std::ptr::null(),
        pending_blocks: 0,
    };
    let filter_a = AcmReverbFilter {
        block_size: B as u32,
        block_count: 2,
        channel_count: 1,
        sample_format: 0,
        block_metadata: std::ptr::null(),
        channels: filter_a.as_ptr(),
    };
    let filter_b = AcmReverbFilter {
        block_count: 1,
        channels: filter_b.as_ptr(),
        ..filter_a
    };
    let output_a = AcmReverbOutput {
        block_size: B as u32,
        channel_count: 1,
        samples: a_samples.as_ptr(),
        workspace: a_workspace.as_ptr(),
        gain: 1.0,
        previous_gain: 1.0,
        previous_samples: std::ptr::null(),
    };
    let output_b = AcmReverbOutput {
        samples: b_samples.as_ptr(),
        workspace: b_workspace.as_ptr(),
        ..output_a
    };
    let gains = [0.5f32, 1.0];
    let mut service = Service::default();
    let context = service.create();
    for frame in 0u32..3 {
        input_pcm.0 = [0.0; B];
        if frame == 0 {
            input_pcm.0[B - 1] = 1.0;
        }
        let channels = [input_pcm.0.as_ptr().cast()];
        source.input_channels = channels.as_ptr();
        let mut info = AcmBatchInfo {
            buffer: commands.as_mut_ptr().cast(),
            offset: 0,
            buffer_size: commands.len(),
        };
        if frame == 0 {
            let unsupported_filter = AcmReverbFilter {
                block_metadata: std::ptr::dangling::<u32>().cast(),
                ..filter_a
            };
            let code = unsafe {
                skylinevice_native_acm_conv_reverb_shared_input(
                    &mut info,
                    1,
                    &mut source,
                    1,
                    [&raw const unsupported_filter].as_ptr(),
                    gains.as_ptr(),
                    [&raw const output_a].as_ptr(),
                )
            };
            assert_eq!(code, BAD_POINTER);
            assert_eq!(
                (source.current_block, source.available_blocks, info.offset),
                (0, 0, 0)
            );
        }
        let code = unsafe {
            skylinevice_native_acm_conv_reverb_shared_input(
                &mut info,
                1,
                &mut source,
                2,
                [&raw const filter_a, &raw const filter_b].as_ptr(),
                gains.as_ptr(),
                [&raw const output_a, &raw const output_b].as_ptr(),
            )
        };
        assert_eq!(code, 0);
        let inlined = 2 * size_of::<ReverbRoute>();
        assert_eq!(
            (info.offset, info.buffer_size),
            (120 + inlined, 384 + inlined)
        );
        if frame == 0 {
            check_reverb_group_bounds(&mut service, context, info);
            assert_eq!(pcm_a.0, [0.0; B]);
            assert_eq!(pcm_b.0, [0.0; B]);
        }
        assert_eq!(
            (source.current_block, source.available_blocks),
            (1 - frame % 2, (frame + 1).min(2))
        );
        let mut receipt = 0;
        assert_eq!(
            unsafe {
                service.submit(
                    context,
                    1,
                    [&raw const info].as_ptr(),
                    std::ptr::null_mut(),
                    &mut receipt,
                )
            },
            Ok(())
        );
        assert_eq!(service.wait(context, receipt), 0);
        near(pcm_a.0[0], if frame == 1 { 0.5 } else { 0.0 });
        near(pcm_a.0[B - 1], if frame == 1 { 1.0 } else { 0.0 });
        near(pcm_b.0[B - 1], if frame == 0 { 3.0 } else { 0.0 });
    }
}
