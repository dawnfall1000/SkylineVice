# GDeflate compute shader

The decoder and workgroup helpers come from [Khronos Vulkan-ExtensionLayer at 704ae943](https://github.com/KhronosGroup/Vulkan-ExtensionLayer/tree/704ae9437adfc8ae16d5c23b2ea34e9d0f9f3b12/layers/decompression/shaders). This copy uses the MIT license. The shader requires Vulkan buffer device addresses, 8-bit storage-buffer access and 64-bit shader integers. It uses workgroup synchronization and does not depend on subgroup width.

The entry point batches up to five raw independent tiles with one 32-invocation workgroup per tile. The host supplies exact lengths and validates the bound buffer ranges. The shader bounds the word reads and byte accesses and synchronizes output between LZ copies. As with the extension backend, the producer must admit valid GDeflate payloads before dispatch.

Regenerate the checked-in SPIR-V from this directory with glslangValidator 15.2.0. The arena build embeds the resulting bytes and needs no shader compiler.

```text
glslangValidator -V --target-env vulkan1.2 -o gdeflate.spv gdeflate.comp
```
