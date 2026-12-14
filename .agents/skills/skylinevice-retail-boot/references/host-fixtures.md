# Host fixtures and A/V verification

Use these when testing native owners or host services outside a title boot.

## Vulkan owners

- When another worker owns crate wiring, test the actual Vulkan owner and exports on a real device with the pinned `ash`/`anyhow` artifacts. Stub only the unconnected registry accessor. Keep production frame-retention signatures, including erased `Arc` types, because a simplified fixture can hide integration errors.
- Compile the real arena crate before staging.
- Report three kinds of evidence separately: fixture success, live native publication plus the original continuation, and actual GPU consumption.
- If a standalone Windows Vulkan fixture hangs before printing the physical device and `vulkaninfo --summary` also stalls, retry with `VK_LOADER_LAYERS_DISABLE=~implicit~` scoped to that process. This separates implicit-layer startup issues from the allocator without changing the title boot or the driver configuration.

## Audio and controller

- For host-only AudioOut2 verification, run the same `audio_out2.rs` against the real WASAPI default route in a bounded subprocess.
  - Install a postmix hook on the paused logical device and observe synthetic nonzero PCM.
  - Zero the hook buffer before submission so nothing plays audibly.
  - Check that no callbacks arrive after an explicit close, and require the subprocess to exit cleanly.
  - An opened device, or a nonzero fixture mix, proves neither title PCM nor audible sound.
- For a silent title boot, sample finite PCM peaks in the title buffers immediately before the provider's Advance call, and compare them with the provider mix. Pointer bytes and rounded mix summaries cannot identify which stage is silent.
- A provider that reports every port at peak 0 while the mixer runs is passing the title's silence through. Walk the title side before touching the provider:
  - Find the only writer of the title ring the mixer drains, and witness whether it runs.
  - The ring writer belongs to the movie (Bink) updater. Retail opens the menu movie decoder only to read metadata, then closes it on purpose (a preflight flag on the movie shell), so that ring staying empty is expected.
  - Menu music is a separate stream: `sfx/Core.Streams/menu_music_om7_rev2.awc`, eight 48 kHz Opus stems decoded through AJM. Judge audio by AJM instance create/start and nonzero voice PCM after the menu cue, not by the movie path.
  - A boot that stops before the menu cannot show music; say so instead of fixing audio.
- For controller acceptance, keep the title in the foreground with scripted and virtual input disabled. Record both the physical press/release at the pinned provider and the visible before/after focus change.
