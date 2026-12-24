use super::*;

/// Even after the ID cursor wraps, a failed physical open keeps its registration
/// reserved until the engine has room to release it.
#[test]
fn failed_open_reserves_the_id_until_its_release_fits() {
    let mut parts = kudelma_core::create_engine(
        kudelma_modules::registry(),
        kudelma_core::EngineConfig {
            command_capacity: 2,
            ..Default::default()
        },
    );
    let midi = crate::share_midi(parts.midi);
    let controller = &mut parts.controller;
    controller.set_tempo(120.0).unwrap();
    let mut ports = InputRegistry::default();
    let result = ports.open(controller, &midi, |id| {
        assert_eq!(id, MidiInputId(1));
        Err::<(), _>("busy".to_owned())
    });
    assert_eq!(result.unwrap_err(), "busy");
    assert!(ports.pending());
    parts.engine.apply_pending();
    ports.last = MAX_MIDI_INPUTS - 1;
    assert_eq!(ports.open(controller, &midi, Ok).unwrap(), MidiInputId(2));
    ports.retry(controller).unwrap();
    assert!(!ports.pending());
    parts.engine.apply_pending();
    ports.last = MAX_MIDI_INPUTS - 1;
    assert_eq!(ports.open(controller, &midi, Ok).unwrap(), MidiInputId(1));
}
