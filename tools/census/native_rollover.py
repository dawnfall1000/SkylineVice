"""Verify the native-stage command-span route at ELF 011F7180."""

if __package__:
    from .terrain_indirection import BASE, STAGE, SHIFT
else:
    from terrain_indirection import BASE, STAGE, SHIFT


def native_device(rb, rs):
    """0854399C replaces the sole direct call to 08517CA0 with the device bridge."""
    label = 0x0E3BF118 + SHIFT
    device = 0x0854399C + SHIFT
    return (rb(label, 8) == rs(label, 8) == b""
            and rb(device, 5) == bytes.fromhex("e8ff42fdff")
            and rs(device, 5) == bytes.fromhex("e86287c3fb")
            and rs(0x0417C103 + SHIFT, 17) == bytes.fromhex("488d3d66f8630a488b75d8ff25645ed70b"))


def device_context_sites(base_hash, stage_hash, rb, rs, section_at):
    """Native device setup owns the worker context on the normal startup route."""
    if (base_hash, stage_hash) != (BASE, STAGE) or not native_device(rb, rs):
        return frozenset()
    # The sole direct call into 08517CA0 is redirected. The original constructor
    # and backing configuration survive in the unused body, not as native callees.
    start = 0x0851BEBC + SHIFT
    pair = bytes.fromhex("e8cfe660fb488b1bbe010000004889dfe84fe960fb")
    if rb(start, len(pair)) != pair or rs(start, len(pair)) != pair:
        return frozenset()
    if rs(0x085439A1 + SHIFT, 6) != bytes.fromhex("84c07502cd41"):
        return frozenset()
    return frozenset((0x0851BEBC, 0x0851BECC))


def reviewed(base_hash, stage_hash, rb, rs, section_at):
    if (base_hash, stage_hash) != (BASE, STAGE):
        return False
    # g_gpuLabelBase starts in zero-fill. Its only direct store (0851A121)
    # belongs to the bypassed initializer. This proof excludes discovery
    # configurations which can separately enable stock packet replay.
    label = 0x0E3BF118 + SHIFT
    if not native_device(rb, rs) or section_at(label) != b".elf5":
        return False
    entry = 0x011F7180 + SHIFT
    # Pin the redirect, ECX site, command_span import and both status
    # branches, including the dormant replay jump back to 011F7186.
    return (rb(entry, 6) == bytes.fromhex("554889e54157")
            and rs(entry, 6) == bytes.fromhex("e904c6d50e90")
            and section_at(0x0FF63789) == b".svtext"
            and rs(0x0FF6385E, 5) == bytes.fromhex("b980711f01")
            and rs(0x0FF6386D, 26) == bytes.fromhex(
                "ff15e5fbf9ff4883f8ff0f84cd0000004883f8fe0f8484010000")
            and rs(0x0FF63949, 1) == b"\xc3"
            and rs(0x0FF63A06, 5) == bytes.fromhex("e97b372af1")
            and rs(0x0FF63AC1, 2) == b"\x0f\x0b")
