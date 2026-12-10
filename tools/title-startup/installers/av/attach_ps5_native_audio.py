"""Route all 61 audited retail audio and media imports to native arena exports.

Each PLT entry's `jmp [GOT]` becomes `jmp .svtext` -> `jmp [IAT]`, preserving
the original SysV arguments, including for tail callers. See
docs/engine/audio-native/title-audio-callsites.tsv for the 122 direct sites.
Install the full set together so creation, use and teardown of audited handles
stay with one owner. The 37 AJM, ACM, AvPlayer and Voice imports are appended
after the 24 AudioOut/AudioOut2 imports to preserve their IAT indices.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct

from installers.symbols import sym

PE_SHIFT = 0x10000

# (PLT symbol, NID, arena export, GOT slot ELF VA)
PLT = (
    ("Plt_sceAudioOutOpen", "ekNvsT22rsY", b"skylinevice_native_audio_out_open", 0x0a3ea508),
    ("Plt_sceAudioOutOutput", "QOQtbeDqsT4", b"skylinevice_native_audio_out_output", 0x0a3ea510),
    ("Plt_sceAudioOutClose", "s1--uE9mBFw", b"skylinevice_native_audio_out_close", 0x0a3ea518),
    ("Plt_sceAudioOutSetVolume", "b+uAV89IlxE", b"skylinevice_native_audio_out_set_volume", 0x0a3ea520),
    ("Plt_sceAudioOutSetMixLevelPadSpk", "wVwPU50pS1c", b"skylinevice_native_audio_out_set_mix_level_pad_speaker", 0x0a3ea528),
    ("Plt_sceAudioOut2PortCreate", "JK2wamZPzwM", b"skylinevice_native_audio_out2_port_create", 0x0a3ea530),
    ("Plt_sceAudioOut2PortGetState", "gatEUKG+Ea4", b"skylinevice_native_audio_out2_port_get_state", 0x0a3ea538),
    ("Plt_sceAudioOut2PortSetAttributes", "8XTArSPyWHk", b"skylinevice_native_audio_out2_port_set_attributes", 0x0a3ea540),
    ("Plt_sceAudioOut2Initialize", "g2tViFIohHE", b"skylinevice_native_audio_out2_initialize", 0x0a3ea548),
    ("Plt_sceAudioOut2ContextResetParam", "t5YrizufpQc", b"skylinevice_native_audio_out2_context_reset_param", 0x0a3ea550),
    ("Plt_sceAudioOut2ContextQueryMemory", "pDmme7Bgm6E", b"skylinevice_native_audio_out2_context_query_memory", 0x0a3ea558),
    ("Plt_sceAudioOut2ContextCreate", "0x6o1VVAYSY", b"skylinevice_native_audio_out2_context_create", 0x0a3ea560),
    ("Plt_sceAudioOut2ContextSetAttributes", "4dq2rblWlg0", b"skylinevice_native_audio_out2_context_set_attributes", 0x0a3ea568),
    ("Plt_sceAudioOut2UserCreate", "xywYcRB7nbQ", b"skylinevice_native_audio_out2_user_create", 0x0a3ea570),
    ("Plt_sceAudioOut2Set3DLatency", "TViD1EZXkNI", b"skylinevice_native_audio_out2_set_3d_latency", 0x0a3ea578),
    ("Plt_sceAudioOut2GetSpeakerArrayMemorySize", "G1YOKDJYX2Y", b"skylinevice_native_audio_out2_get_speaker_array_memory_size", 0x0a3ea580),
    ("Plt_sceAudioOut2SpeakerArrayCreate", "+k91hoTuoA8", b"skylinevice_native_audio_out2_speaker_array_create", 0x0a3ea588),
    ("Plt_sceAudioOut2UserDestroy", "IaZXJ9M79uo", b"skylinevice_native_audio_out2_user_destroy", 0x0a3ea590),
    ("Plt_sceAudioOut2ContextDestroy", "on6ZH7Abo10", b"skylinevice_native_audio_out2_context_destroy", 0x0a3ea598),
    ("Plt_sceAudioOut2SpeakerArrayDestroy", "erCWQR5eKiQ", b"skylinevice_native_audio_out2_speaker_array_destroy", 0x0a3ea5a0),
    ("Plt_sceAudioOut2ContextAdvance", "PE2zHMqLSHs", b"skylinevice_native_audio_out2_context_advance", 0x0a3ea5a8),
    ("Plt_sceAudioOut2ContextPush", "aII9h5nli9U", b"skylinevice_native_audio_out2_context_push", 0x0a3ea5b0),
    ("Plt_sceAudioOut2GetSpeakerInfo", "DImz2Ft9E2g", b"skylinevice_native_audio_out2_get_speaker_info", 0x0a3ea5b8),
    ("Plt_sceAudioOut2PortDestroy", "cd+Rtw+D1x8", b"skylinevice_native_audio_out2_port_destroy", 0x0a3ea5d0),
    # Service imports, grouped by owner; do not reorder the device prefix above.
    ("Plt_sceAjmModuleRegister", "Q3dyFuwGn64", b"skylinevice_native_ajm_module_register", 0x0a3ea480),
    ("Plt_sceAjmModuleUnregister", "Wi7DtlLV+KI", b"skylinevice_native_ajm_module_unregister", 0x0a3ea488),
    ("Plt_sceAjmInstanceCreate", "AxoDrINp4J8", b"skylinevice_native_ajm_instance_create", 0x0a3ea490),
    ("Plt_sceAjmInstanceDestroy", "RbLbuKv8zho", b"skylinevice_native_ajm_instance_destroy", 0x0a3ea498),
    ("Plt_sceAjmBatchJobDecode", "39WxhR-ePew", b"skylinevice_native_ajm_batch_job_decode", 0x0a3ea4a0),
    ("Plt_sceAjmBatchJobInitialize", "ezM2OhNxzck", b"skylinevice_native_ajm_batch_job_initialize", 0x0a3ea4a8),
    ("Plt_sceAjmBatchJobClearContext", "uJ3m8INuikg", b"skylinevice_native_ajm_batch_job_clear_context", 0x0a3ea4b0),
    ("Plt_sceAjmBatchJobDecodeSplit", "SJ3i0DXP8vg", b"skylinevice_native_ajm_batch_job_decode_split", 0x0a3ea4b8),
    ("Plt_sceAjmBatchInitialize", "MmpF1XsQiHw", b"skylinevice_native_ajm_batch_initialize", 0x0a3ea4e0),
    ("Plt_sceAjmBatchStart", "5tOfnaClcqM", b"skylinevice_native_ajm_batch_start", 0x0a3ea4e8),
    ("Plt_sceAjmBatchWait", "-qLsfDAywIY", b"skylinevice_native_ajm_batch_wait", 0x0a3ea4f0),
    ("Plt_sceAjmInitialize", "dl+4eHSzUu4", b"skylinevice_native_ajm_initialize", 0x0a3ea4f8),
    ("Plt_sceAjmFinalize", "MHur6qCsUus", b"skylinevice_native_ajm_finalize", 0x0a3ea500),
    ("Plt_sceAcm_FFT", "KovqaFbmtsM", b"skylinevice_native_acm_fft", 0x0a3ea4c0),
    ("Plt_sceAcmContextCreate", "ZIXln2K3XMk", b"skylinevice_native_acm_context_create", 0x0a3ea4c8),
    ("Plt_sceAcmContextDestroy", "jBgBjAj02R8", b"skylinevice_native_acm_context_destroy", 0x0a3ea4d0),
    ("Plt_sceAcmBatchWait", "RLN3gRlXJLE", b"skylinevice_native_acm_batch_wait", 0x0a3ea4d8),
    ("Plt_sceAcmBatchStartBuffers", "8fe55ktlNVo", b"skylinevice_native_acm_batch_start_buffers", 0x0a3ea5c0),
    ("Plt_sceAcm_ConvReverb_SharedInput", "u70oWo92SYQ", b"skylinevice_native_acm_conv_reverb_shared_input", 0x0a3ea5c8),
    ("Plt_sceAvPlayerInitEx", "o9eWRkSL+M4", b"skylinevice_native_avplayer_init_ex", 0x0a3eb0d8),
    ("Plt_sceAvPlayerPostInit", "HD1YKVU26-M", b"skylinevice_native_avplayer_post_init", 0x0a3eb0e0),
    ("Plt_sceAvPlayerStreamCount", "hdTyRzCXQeQ", b"skylinevice_native_avplayer_stream_count", 0x0a3eb0f8),
    ("Plt_sceAvPlayerGetStreamInfo", "d8FcbzfAdQw", b"skylinevice_native_avplayer_get_stream_info", 0x0a3eb100),
    ("Plt_sceAvPlayerEnableStream", "ODJK2sn9w4A", b"skylinevice_native_avplayer_enable_stream", 0x0a3eb108),
    ("Plt_sceAvPlayerStart", "ET4Gr-Uu07s", b"skylinevice_native_avplayer_start", 0x0a3eb110),
    ("Plt_sceAvPlayerStop", "ZC17w3vB5Lo", b"skylinevice_native_avplayer_stop", 0x0a3eb118),
    ("Plt_sceAvPlayerClose", "NkJwDzKmIlw", b"skylinevice_native_avplayer_close", 0x0a3eb120),
    ("Plt_sceAvPlayerGetAudioData", "Wnp1OVcrZgk", b"skylinevice_native_avplayer_get_audio_data", 0x0a3eb128),
    ("Plt_sceAvPlayerAddSource", "KMcEa+rHsIo", b"skylinevice_native_avplayer_add_source", 0x0a3eb130),
    ("Plt_sceAvPlayerIsActive", "UbQoYawOsfY", b"skylinevice_native_avplayer_is_active", 0x0a3eb138),
    ("Plt_sceAvPlayerJumpToTime", "XC9wM+xULz8", b"skylinevice_native_avplayer_jump_to_time", 0x0a3eb140),
    ("Plt_sceAvPlayerGetVideoDataEx", "JdksQu8pNdQ", b"skylinevice_native_avplayer_get_video_data_ex", 0x0a3eb148),
    ("Plt_sceAvPlayerPause", "9y5v+fGN4Wk", b"skylinevice_native_avplayer_pause", 0x0a3eb150),
    ("Plt_sceAvPlayerResume", "w5moABNwnRY", b"skylinevice_native_avplayer_resume", 0x0a3eb158),
    ("Plt_sceVoiceDeletePort", "b7kJI+nx2hg", b"skylinevice_native_voice_delete_port", 0x0a3ea128),
    ("Plt_sceVoiceStart", "54phPH2LZls", b"skylinevice_native_voice_start", 0x0a3ea168),
    ("Plt_sceVoiceGetBitRate", "cJLufzou6bc", b"skylinevice_native_voice_get_bit_rate", 0x0a3ea300),
)
EXPORTS = tuple(export for _, _, export, _ in PLT)


def install_native_audio(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Retarget each PLT entry (checked `ff 25 <GOT>`) to a `.svtext` `jmp [iat]` thunk."""
    # Preflight the complete boundary before patching any of its PLTs.
    patches = []
    for name, nid, export, got in PLT:
        va = sym(name)
        stock = read_bytes(va + PE_SHIFT, 16)
        if len(stock) != 16 or stock[:2] != b"\xff\x25" or va + 6 + struct.unpack_from("<i", stock, 2)[0] != got \
                or stock[6] != 0x68 or stock[11] != 0xE9:
            raise ValueError(f"Unexpected PLT entry for {nid} at ELF {va:#x}: {stock.hex()}")
        thunk = scene_code_rva + len(scene_code) + 6 * len(patches)
        code = b"\xff\x25" + struct.pack("<i", export_iat_rva(export) - (thunk + 6))
        patches.append((va + PE_SHIFT, stock[:6].hex(), thunk, code))

    for rva, stock, thunk, code in patches:
        scene_code.extend(code)
        app_retarget(rva, stock, thunk, b"\xe9")
