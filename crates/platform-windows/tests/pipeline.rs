//! End-to-end Agent A -> Agent B pipeline test:
//! raw PTP HID reports -> normalized TouchFrame -> GestureEngine events.

use noctyl_core::{EngineEvent, EngineMode, GestureEngine, Profile};
use noctyl_platform_windows::hid_report::{parse_ptp_report, HidGeometry};

fn ptp_report(contact_count: u8, scan_time: u16, contacts: &[[u8; 8]]) -> Vec<u8> {
    let mut data = vec![0x01, contact_count];
    data.extend_from_slice(&scan_time.to_le_bytes());
    for c in contacts {
        data.extend_from_slice(c);
    }
    data
}

fn contact(flags: u8, id: u8, x: u16, y: u16) -> [u8; 8] {
    let [xl, xh] = x.to_le_bytes();
    let [yl, yh] = y.to_le_bytes();
    [flags, id, xl, xh, yl, yh, 10, 10]
}

#[test]
fn hid_stream_to_engine_triggers_right_edge_volume() {
    let mut engine = GestureEngine::new(Profile::global_default(), Vec::new());
    engine.set_enabled(true);
    engine.set_armed(true);
    assert_eq!(engine.mode(), EngineMode::Armed);

    let geo = HidGeometry {
        logical_max_x: 1000,
        logical_max_y: 1000,
    };
    let steps = [
        (10u16, ptp_report(1, 1, &[contact(0x03, 1, 980, 800)])),
        (20u16, ptp_report(1, 2, &[contact(0x03, 1, 980, 700)])),
        (30u16, ptp_report(1, 3, &[contact(0x03, 1, 980, 600)])),
        (40u16, ptp_report(1, 4, &[contact(0x03, 1, 980, 500)])),
    ];

    let mut events = Vec::new();
    for (t_ms, raw) in &steps {
        let frame = parse_ptp_report(raw, *t_ms as u64, geo).expect("valid PTP report");
        events.extend(engine.process_frame(&frame));
    }

    let slides: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, EngineEvent::EdgeSlide { .. }))
        .collect();
    assert!(!slides.is_empty(), "expected right-edge volume slide events");
    assert!(slides.iter().all(|e| matches!(
        e,
        EngineEvent::EdgeSlide {
            action_id,
            delta,
            ..
        } if action_id == "media.volume" && *delta > 0.0
    )));

    // Lift: empty contact-count frame must release cleanly with no tap.
    let lift = parse_ptp_report(&ptp_report(0, 5, &[]), 50, geo).unwrap();
    assert!(engine.process_frame(&lift).is_empty());
}
