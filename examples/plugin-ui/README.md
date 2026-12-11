# Scaleform badge plugin

`scaleform_badge.c` builds a display list using the game's own AS3 `Sprite`, `Graphics` and `TextField`. It does not submit pixels, patch a game file, or draw a desktop overlay.

From the repository root with Windows x64 Clang:

```
clang -std=c11 -O2 -Wall -Wextra -Werror -Iinclude -shared examples/plugin-ui/scaleform_badge.c -o target/scaleform_badge.dll
```

The host integration is selected by `SKYLINEVICE_PLUGIN_DLL` (an absolute path to a **trusted** local DLL); the launch must use an arena and attach plan built with the plugin UI callback. The host passes its actual module handle to `sv_plugin_init_v1`, so the sample does not depend on a particular staged DLL filename. The plugin resolves `sv_plugin_v1_ui_submit` and supplies one ordered batch; the `0` returned from submit acknowledges copying the batch, **not** visibility on screen.

The sample creates the sprite, draws the blue backing, sets text, and attaches the assembled subtree to the borrowed parent **last**. Display-list references keep attached objects alive after the command slots are released. The parent is the active stock attachment parent, not necessarily the stage or a visible persistent menu. Do not retain slot indices across batches. Native `GetProcAddress` and DLL startup use the Windows ABI; GFx uses the guest ABI internally. The plugin never receives a GFx address.
