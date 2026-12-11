/* A display list, not a HUD overlay: author with stock AS3 classes and methods. */
#include <windows.h>
#include <stddef.h>
#include <skylinevice/plugin_v1.h>

_Static_assert(sizeof(sv_ui_arg_v1) == 144, "wrong host ABI");
_Static_assert(offsetof(sv_ui_command_v1, args) == 144, "wrong command ABI");
_Static_assert(sizeof(sv_ui_command_v1) == 1296, "wrong command stride");

#define NUM(x) { .kind = SV_UI_NUMBER, .number = (x) }
#define STR(x) { .kind = SV_UI_STRING, .text = x }
#define REF(x) { .kind = SV_UI_SLOT, .slot = (x) }
static const sv_ui_command_v1 badge[] = {
    { SV_UI_CREATE, 1, 0, 0, "flash.display.Sprite", {{0}} },
    { SV_UI_SET, 0, 1, 1, "name", { STR("SkylineVicePluginBadge") } },
    { SV_UI_GET, 2, 1, 0, "graphics", {{0}} },
    { SV_UI_INVOKE, 0, 2, 2, "beginFill", { NUM(0x185BAB), NUM(1) } },
    { SV_UI_INVOKE, 0, 2, 4, "drawRect", { NUM(0), NUM(0), NUM(256), NUM(48) } },
    { SV_UI_INVOKE, 0, 2, 0, "endFill", {{0}} },
    { SV_UI_CREATE, 3, 0, 0, "flash.text.TextField", {{0}} },
    { SV_UI_SET, 0, 3, 1, "text", { STR("SkylineVice plugin UI") } },
    { SV_UI_SET, 0, 3, 1, "textColor", { NUM(0xFFFFFF) } },
    { SV_UI_SET, 0, 3, 1, "width", { NUM(244) } },
    { SV_UI_SET, 0, 3, 1, "x", { NUM(8) } },
    { SV_UI_SET, 0, 3, 1, "y", { NUM(8) } },
    { SV_UI_INVOKE, 0, 1, 1, "addChild", { REF(3) } },
    { SV_UI_SET, 0, 1, 1, "x", { NUM(32) } },
    { SV_UI_SET, 0, 1, 1, "y", { NUM(32) } },
    { SV_UI_INVOKE, 0, 0, 1, "addChild", { REF(1) } },
};
static uint64_t ticket;
typedef int32_t (*submit_fn)(const sv_ui_command_v1 *, uint32_t, uint64_t *);
__declspec(dllexport) int32_t sv_plugin_init_v1(void *arena_module) {
    submit_fn submit = (submit_fn)(void *)GetProcAddress((HMODULE)arena_module, "sv_plugin_v1_ui_submit");
    if (!submit) return SV_PLUGIN_UNSUPPORTED;
    return submit(badge, (uint32_t)(sizeof badge / sizeof *badge), &ticket);
}
