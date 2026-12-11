"""Native audio owner: point the title's AudioOut / AudioOut2 PLT entries at the arena.

The title's device-layer audio goes through 24 PLT entries (5 libSceAudioOut, 19
libSceAudioOut2; call sites in docs/engine/audio-native/title-audio-callsites.tsv). Each
entry's `jmp [GOT]` (the executing base's binding) becomes `jmp .svtext` -> `jmp [IAT]` of
the arena export, so every caller (audio thread 041579C0, mixer frame 083870B0, init
08385720, re-route 08386110, vibration and pad-speaker ports, teardown 08386660, movie
player 08D55EB0 / 08D570C0, speaker array 04055E80, port state reader 044DAE50) reaches
`sv_audio::guest` with its original SysV arguments.

Not wired into attach_ps5_arena.py: the executing base still plays the title's audio. To
switch, add `+ NATIVE_AUDIO` to the arena export name list (append only) and call
`install_native_audio(scene_code, scene_code_rva, export_iat_rva, app_retarget,
read_instructions)` next to `install_native_ampr`. All 24 entries move together: the two
libraries share handles and device state, so a partial switch would split them between two
owners.

AJM, ACM, AvPlayer and Voice imports are not touched: they never open a device.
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
)
EXPORTS = tuple(export for _, _, export, _ in PLT)


def install_native_audio(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Retarget each PLT entry (checked `ff 25 <GOT>`) to a `.svtext` `jmp [iat]` thunk."""
    for name, nid, export, got in PLT:
        va = sym(name)
        stock = read_bytes(va + PE_SHIFT, 16)
        if stock[:2] != b"\xff\x25" or va + 6 + struct.unpack_from("<i", stock, 2)[0] != got \
                or stock[6] != 0x68 or stock[11] != 0xE9:
            raise ValueError(f"Unexpected PLT entry for {nid} at ELF {va:#x}: {stock.hex()}")
        thunk = scene_code_rva + len(scene_code)
        scene_code.extend(b"\xff\x25" + struct.pack("<i", export_iat_rva(export) - (thunk + 6)))
        app_retarget(va + PE_SHIFT, stock[:6].hex(), thunk, b"\xe9")
