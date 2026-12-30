use noctyl_core::ContactPhase;
use noctyl_platform_windows::hid_report::{parse_ptp_report, HidGeometry};

const GEOMETRY: HidGeometry = HidGeometry {
    logical_max_x: 1000,
    logical_max_y: 2000,
};

#[test]
fn compact_layout_decodes_packed_id_and_independent_axis_ranges() {
    let report = [1, 1, 42, 0, 0x93, 250, 0, 0xe8, 3, 0];
    let f = parse_ptp_report(&report, 120, GEOMETRY).unwrap();
    let [c] = f.contacts.as_slice() else {
        panic!("expected one contact")
    };
    assert_eq!(
        (c.id, c.x, c.y, c.width, c.height),
        (9, 0.25, 0.5, None, None)
    );
    assert_eq!((f.t_ms, f.scan_time), (120, Some(42)));
}

#[test]
fn out_of_range_coordinates_saturate_at_pad_boundary() {
    let report = [1, 1, 0, 0, 3, 1, 255, 255, 255, 255, 0, 0];
    let f = parse_ptp_report(&report, 0, GEOMETRY).unwrap();
    assert_eq!((f.contacts[0].x, f.contacts[0].y), (1.0, 1.0));
}

#[test]
fn release_record_is_delivered_with_correct_id_and_inactive_tip() {
    let report = [1, 1, 0, 0, 6, 7, 0, 0, 0, 0, 0, 0];
    let f = parse_ptp_report(&report, 0, GEOMETRY).unwrap();
    assert_eq!(f.active_count(), 0);
    let c = f.primary().unwrap();
    assert_eq!((c.id, c.phase), (7, ContactPhase::Up));
}

#[test]
fn confidence_filter_keeps_valid_sibling_in_extended_layout() {
    let report = [
        1, 2, 0, 0, 1, 9, 0, 0, 0, 0, 0, 0, 99, 88, 3, 5, 250, 0, 0, 0, 10, 20, 99, 88,
    ];
    let f = parse_ptp_report(&report, 0, GEOMETRY).unwrap();
    let [c] = f.contacts.as_slice() else {
        panic!("expected only the confident contact")
    };
    assert_eq!(
        (c.id, c.x, c.width, c.height),
        (5, 0.25, Some(0.01), Some(0.01))
    );
}

#[test]
fn declared_pair_requires_two_complete_compact_contacts() {
    let report = [1, 2, 0, 0, 3, 1, 0, 0, 0, 0, 3, 2, 0, 0, 0];
    assert!(parse_ptp_report(&report, 0, GEOMETRY).is_err());
}
