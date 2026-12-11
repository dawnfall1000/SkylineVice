#ifndef SKYLINEVICE_PLUGIN_V1_H
#define SKYLINEVICE_PLUGIN_V1_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
/* Windows x64 host ABI, not the guest SysV ABI. Trusted in-process callers only. */
enum sv_plugin_status {
    SV_PLUGIN_OK = 0, SV_PLUGIN_BAD_ARGUMENT = -1, SV_PLUGIN_UNSUPPORTED = -2,
    SV_PLUGIN_BAD_VALUE = -3, SV_PLUGIN_NOT_READY = -4, SV_PLUGIN_BUSY = -5
};
enum sv_plugin_setting_flags { SV_PLUGIN_LIVE = 1, SV_PLUGIN_RESTART = 2 };
typedef struct sv_plugin_setting_v1 {
    char key[128];
    double min, max, step;
    uint32_t flags;
} sv_plugin_setting_v1;

uint32_t sv_plugin_v1_setting_count(void);
int32_t sv_plugin_v1_setting_info(uint32_t index, sv_plugin_setting_v1 *out);
/* OK means queued, not applied. Resolve indices by key on each load. */
int32_t sv_plugin_v1_setting_set(uint32_t index, double value);

#define SV_NATIVE_GET_CLOCK_HOURS UINT64_C(0x3D4E6E6637D30DF7)
/* One outstanding request. Keep its ticket and poll on later ticks, not in a spin loop. */
int32_t sv_plugin_v1_native_request(uint64_t hash, uint64_t *ticket);
int32_t sv_plugin_v1_native_poll(uint64_t ticket, int64_t *value);

/* Optional entry point exported by the selected plugin DLL, never called in DllMain.
 * arena_module is the HMODULE for GetProcAddress of the host API below. */
typedef int32_t (*sv_plugin_init_v1_fn)(void *arena_module);
enum sv_ui_op { SV_UI_CREATE=1, SV_UI_GET=2, SV_UI_SET=3, SV_UI_INVOKE=4 };
enum sv_ui_kind { SV_UI_BOOL=1, SV_UI_NUMBER=2, SV_UI_STRING=3, SV_UI_SLOT=4 };
typedef struct sv_ui_arg_v1 {
    uint32_t kind, slot;
    double number;
    char text[128];
} sv_ui_arg_v1;
typedef struct sv_ui_command_v1 {
    uint32_t opcode, dst, receiver, argc;
    char name[128];
    sv_ui_arg_v1 args[8];
} sv_ui_command_v1;
/* Submit copies the batch. Slot 0 is the borrowed display-list parent for this batch;
 * it is not the stage. Results use slots 1..63; invoke with dst=0 discards its result.
 * SET has one argument and dst=0. Names/strings are NUL-terminated UTF-8. Batch
 * effects are ordered, not transactional. Attach new objects last when possible. */
int32_t sv_plugin_v1_ui_submit(const sv_ui_command_v1 *commands, uint32_t count, uint64_t *ticket);
int32_t sv_plugin_v1_ui_poll(uint64_t ticket);
#ifdef __cplusplus
}
#endif
#endif
