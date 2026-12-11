//! SysV facade for native codec, DSP and media service owners.
mod ajm {
    use std::ffi::c_void;
    use sv_audio::ajm::*;
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_initialize(
        reserved: i64,
        context: *mut u32,
    ) -> i32 {
        unsafe { sv_audio::ajm::skylinevice_native_ajm_initialize(reserved, context) }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_ajm_finalize(context: u32) -> i32 {
        sv_audio::ajm::skylinevice_native_ajm_finalize(context)
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_ajm_module_register(
        context: u32,
        codec: u32,
        reserved: i64,
    ) -> i32 {
        sv_audio::ajm::skylinevice_native_ajm_module_register(context, codec, reserved)
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_ajm_module_unregister(
        context: u32,
        codec: u32,
    ) -> i32 {
        sv_audio::ajm::skylinevice_native_ajm_module_unregister(context, codec)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_instance_create(
        context: u32,
        codec: u32,
        flags: u64,
        instance: *mut u32,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_instance_create(context, codec, flags, instance)
        }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_ajm_instance_destroy(
        context: u32,
        instance: u32,
    ) -> i32 {
        sv_audio::ajm::skylinevice_native_ajm_instance_destroy(context, instance)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_initialize(
        buffer: *mut c_void,
        size: usize,
        info: *mut AjmBatchInfo,
    ) -> i32 {
        unsafe { sv_audio::ajm::skylinevice_native_ajm_batch_initialize(buffer, size, info) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_initialize(
        info: *mut AjmBatchInfo,
        instance: u32,
        params: *const c_void,
        params_size: usize,
        result: *mut c_void,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_batch_job_initialize(
                info,
                instance,
                params,
                params_size,
                result,
            )
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_clear_context(
        info: *mut AjmBatchInfo,
        instance: u32,
        result: *mut c_void,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_batch_job_clear_context(info, instance, result)
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_decode(
        info: *mut AjmBatchInfo,
        instance: u32,
        input: *const c_void,
        input_size: usize,
        output: *mut c_void,
        output_size: usize,
        result: *mut c_void,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_batch_job_decode(
                info,
                instance,
                input,
                input_size,
                output,
                output_size,
                result,
            )
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_decode_split(
        info: *mut AjmBatchInfo,
        instance: u32,
        inputs: *const AjmBuffer,
        input_count: usize,
        outputs: *const AjmBuffer,
        output_count: usize,
        result: *mut c_void,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_batch_job_decode_split(
                info,
                instance,
                inputs,
                input_count,
                outputs,
                output_count,
                result,
            )
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_start(
        context: u32,
        info: *const AjmBatchInfo,
        priority: i32,
        error: *mut AjmBatchError,
        batch: *mut u32,
    ) -> i32 {
        unsafe {
            sv_audio::ajm::skylinevice_native_ajm_batch_start(context, info, priority, error, batch)
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_wait(
        context: u32,
        batch: u32,
        timeout: u32,
        error: *mut AjmBatchError,
    ) -> i32 {
        unsafe { sv_audio::ajm::skylinevice_native_ajm_batch_wait(context, batch, timeout, error) }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_ajm_batch_cancel(context: u32, batch: u32) -> i32 {
        sv_audio::ajm::skylinevice_native_ajm_batch_cancel(context, batch)
    }
}
mod acm {
    use std::ffi::c_void;
    use sv_audio::acm::*;
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_acm_context_create(context: *mut u32) -> i32 {
        unsafe { sv_audio::acm::skylinevice_native_acm_context_create(context) }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_acm_context_destroy(context: u32) -> i32 {
        sv_audio::acm::skylinevice_native_acm_context_destroy(context)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_acm_batch_start_buffers(
        context: u32,
        count: u32,
        infos: *const *const AcmBatchInfo,
        error: *mut AcmBatchError,
        receipt: *mut u32,
    ) -> i32 {
        unsafe {
            sv_audio::acm::skylinevice_native_acm_batch_start_buffers(
                context, count, infos, error, receipt,
            )
        }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_acm_batch_wait(
        context: u32,
        receipt: u32,
        _timeout: u32,
    ) -> i32 {
        sv_audio::acm::skylinevice_native_acm_batch_wait(context, receipt, _timeout)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_acm_fft(
        batch: *mut AcmBatchInfo,
        size: i32,
        count: i32,
        input_format: i32,
        inputs: *const *const c_void,
        output_format: i32,
        outputs: *const *mut c_void,
        flags: u32,
    ) -> i32 {
        unsafe {
            sv_audio::acm::skylinevice_native_acm_fft(
                batch,
                size,
                count,
                input_format,
                inputs,
                output_format,
                outputs,
                flags,
            )
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_acm_conv_reverb_shared_input(
        batch: *mut AcmBatchInfo,
        mode: u32,
        input: *mut AcmReverbInput,
        count: u32,
        filters: *const *const AcmReverbFilter,
        gains: *const f32,
        outputs: *const *const AcmReverbOutput,
    ) -> i32 {
        unsafe {
            sv_audio::acm::skylinevice_native_acm_conv_reverb_shared_input(
                batch, mode, input, count, filters, gains, outputs,
            )
        }
    }
}
mod voice {
    use sv_audio::voice::*;
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_voice_init(
        param: *mut VoiceInitParam,
        _version: i32,
    ) -> i32 {
        sv_audio::voice::skylinevice_native_voice_init(param, _version)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_voice_start(
        param: *const VoiceStartParam,
    ) -> i32 {
        unsafe { sv_audio::voice::skylinevice_native_voice_start(param) }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_voice_stop() -> i32 {
        sv_audio::voice::skylinevice_native_voice_stop()
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_voice_end() -> i32 {
        sv_audio::voice::skylinevice_native_voice_end()
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_voice_create_port(
        port: *mut u32,
        param: *const VoicePortParam,
    ) -> i32 {
        unsafe { sv_audio::voice::skylinevice_native_voice_create_port(port, param) }
    }
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn skylinevice_native_voice_delete_port(port: u32) -> i32 {
        sv_audio::voice::skylinevice_native_voice_delete_port(port)
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_voice_get_bit_rate(
        port: u32,
        bit_rate: *mut u32,
    ) -> i32 {
        unsafe { sv_audio::voice::skylinevice_native_voice_get_bit_rate(port, bit_rate) }
    }
}
mod avplayer {
    use std::ffi::{c_char, c_void};
    use sv_audio::avplayer::abi::*;
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_init_ex(
        init: *const InitDataEx,
        handle: *mut *mut c_void,
    ) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_init_ex(init, handle) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_post_init(
        h: *mut c_void,
        data: *const PostInitData,
    ) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_post_init(h, data) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_add_source(
        h: *mut c_void,
        filename: *const c_char,
    ) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_add_source(h, filename) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_stream_count(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_stream_count(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_stream_info(
        h: *mut c_void,
        stream_id: u32,
        info: *mut StreamInfo,
    ) -> i32 {
        unsafe {
            sv_audio::avplayer::skylinevice_native_avplayer_get_stream_info(h, stream_id, info)
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_enable_stream(
        h: *mut c_void,
        stream_id: u32,
    ) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_enable_stream(h, stream_id) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_start(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_start(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_stop(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_stop(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_pause(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_pause(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_resume(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_resume(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_video_data_ex(
        h: *mut c_void,
        info: *mut FrameInfoEx,
    ) -> Bool {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_get_video_data_ex(h, info) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_audio_data(
        h: *mut c_void,
        info: *mut FrameInfo,
    ) -> Bool {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_get_audio_data(h, info) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_is_active(h: *mut c_void) -> Bool {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_is_active(h) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_jump_to_time(
        h: *mut c_void,
        time_ms: u64,
    ) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_jump_to_time(h, time_ms) }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_native_avplayer_close(h: *mut c_void) -> i32 {
        unsafe { sv_audio::avplayer::skylinevice_native_avplayer_close(h) }
    }
}
