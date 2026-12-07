# Present mode and frame pacing

Authoritative (spec, WSI chapter, cached under docs/.../VK_KHR_surface/wsi.md, checked 2026-12-07):
- FIFO: the presentation engine waits for the next vertical blank; requests queue and one is
  taken per vblank. Only mode that is required to be supported. No tearing.
- FIFO_RELAXED: as FIFO, but if a vblank has already passed since the last update the image is
  shown immediately (may tear). Meant for applications that are mostly on time and sometimes late.
- MAILBOX: waits for vblank, single-entry queue, a newer request replaces the pending one.
- IMMEDIATE: no wait, may tear.

Observed in SkylineVice (not spec): every swapchain is created with FIFO
(crates/skylinevice-arena-host/src/abi/renderer_output.rs:974, abi/startup_window_present.rs:357,
startup_frame_output.rs:1189). The title's menu loop sleeps a fixed 33 ms per pass and then works.
User observation 2026-12-07: our build shows about 28 FPS at the menu, the title targets 30.

Inference (to verify with svtrace timestamps, not yet measured): FIFO quantises each present to a
display refresh boundary. 33 ms sleep plus frame work that ends just after a boundary slips to the
next one; on a 144 Hz display that is 5 refresh periods = 34.7 ms = 28.8 FPS. The console paces the
other way round: the flip is scheduled against the display (30 Hz flip rate) and the title waits on
the flip event, so the sleep does not add to the period.

Guidance for the native presenter: keep FIFO as the default (tear-free, always supported); do not
switch to IMMEDIATE/MAILBOX to hide a pacing error. Pace from the title's own flip contract: the
flip rate it sets through VideoOut and the flip/vblank event it waits for must be produced from
real presentation timing. Query supported modes with vkGetPhysicalDeviceSurfacePresentModesKHR
before selecting anything other than FIFO.
