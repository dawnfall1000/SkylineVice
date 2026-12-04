# Vendored SPIR-V validator

- `windows-x64/spirv-val.exe`: Khronos SPIRV-Tools v2026.4 (`ef96ed76`), Windows x64, Apache-2.0; see `LICENSE` from the upstream v2026.4 tag. This development tool is not linked into the game runtime.
- Provenance: `Bin/spirv-val.exe` extracted unchanged with 7-Zip from LunarG Vulkan SDK `vulkansdk-windows-X64-1.4.363.1.exe` at `https://sdk.lunarg.com/sdk/download/1.4.363.1/windows/vulkansdk-windows-X64-1.4.363.1.exe`.
- SDK installer SHA-256: `c02932bd9a968b22d404536108adaacac908c081cd6b0113f5bfefc523dd0a6a`.
- Validator SHA-256: `d1930e9772e19d0a7393a6c17cbbfc09959afa8ad87e37300391a4631e9aab68`.
- Requires the x64 Microsoft Visual C++ runtime. `spirv-val --version` should report `SPIRV-Tools v2026.4 v2026.4-0-gef96ed76` and include Vulkan 1.3.

`lower_all` checks `--spirv-val`, then `SPIRV_VAL`, `VULKAN_SDK`, `PATH` and this vendored binary on Windows x64. Explicit bad paths are errors, not skipped validation. On other platforms install SPIRV-Tools or supply its path.
