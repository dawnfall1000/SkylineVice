use super::*;

#[test]
fn lifecycle_retains_ports_across_stop_and_resets_on_end() {
    let mut voice = Voice::default();
    assert_eq!(voice.start(true), NOT_INITIALIZED);
    assert_eq!(voice.delete(0), NOT_INITIALIZED);
    assert_eq!(voice.bit_rate(0, true), Err(NOT_INITIALIZED));
    assert_eq!(voice.stop(), 0);
    assert_eq!(voice.init(false), ARGUMENT_INVALID);
    assert_eq!(voice.init(true), 0);
    assert_eq!(voice.init(false), ALREADY_INITIALIZED);
    assert_eq!(voice.start(false), ARGUMENT_INVALID);
    let port = voice.create(2, 24_000).unwrap();
    let non_voice = voice.create(1, 24_000).unwrap();
    assert_eq!(voice.start(true), 0);
    assert_eq!(voice.phase, Phase::Started);
    assert_eq!(voice.bit_rate(port, true), Ok(24_000));
    assert_eq!(voice.bit_rate(non_voice, true), Ok(48_000));
    assert_eq!(voice.stop(), 0);
    assert_eq!(voice.phase, Phase::Initialized);
    assert_eq!(voice.delete(port), 0);
    assert_eq!(voice.bit_rate(port, true), Err(TOPOLOGY));
    assert_eq!(voice.delete(port), TOPOLOGY);
    assert_eq!(voice.bit_rate(non_voice, false), Err(ARGUMENT_INVALID));
    assert_eq!(voice.bit_rate(PORT_MAX as u32, false), Err(PORT_INVALID));
    assert_eq!(voice.end(), 0);
    assert_eq!(voice.bit_rate(non_voice, true), Err(NOT_INITIALIZED));
    assert_eq!(voice.init(true), 0);
    assert_eq!(voice.create(2, -1), Ok(0));
    assert_eq!(voice.bit_rate(0, true), Ok(48_000));
}

#[test]
fn exhausts_and_reuses_port_slots() {
    let mut voice = Voice::default();
    assert_eq!(voice.init(true), 0);
    for id in 0..PORT_MAX as u32 {
        assert_eq!(voice.create(2, 0), Ok(id));
    }
    assert_eq!(voice.create(2, 0), Err(RESOURCE_INSUFFICIENT));
    assert_eq!(voice.delete(23), 0);
    assert_eq!(voice.create(2, 8_000), Ok(23));
    assert_eq!(voice.bit_rate(23, true), Ok(8_000));
}
