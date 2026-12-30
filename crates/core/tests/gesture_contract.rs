use ContactPhase::{Down, Move, Up};
use noctyl_core::{
    Binding, ContactPhase, Corner, Edge, EngineEvent, GestureEngine, Profile, TouchContact,
    TouchFrame, Trigger,
};

fn frame(t: u64, phase: ContactPhase, x: f32, y: f32) -> TouchFrame {
    let mut f = TouchFrame::new(t);
    f.contacts.push(TouchContact {
        id: 7,
        x,
        y,
        phase,
        tip: phase != Up,
        confidence: true,
        width: None,
        height: None,
    });
    f
}

fn binding(trigger: Trigger) -> Binding {
    Binding {
        id: "test".into(),
        enabled: true,
        trigger,
        action_id: "media.next".into(),
        sensitivity: 1.0,
    }
}

fn engine(trigger: Trigger) -> GestureEngine {
    let mut profile = Profile::global_default();
    profile.bindings.push(binding(trigger));
    let mut engine = GestureEngine::new(profile, vec![]);
    engine.set_armed(true);
    engine
}

fn zone(index: u8, zones: u8) -> Trigger {
    Trigger::TopZoneTap {
        zone_index: index,
        zones,
    }
}

fn tap(engine: &mut GestureEngine, x: f32, y: f32, duration: u64) -> Vec<EngineEvent> {
    assert!(engine.process_frame(&frame(0, Down, x, y)).is_empty());
    engine.process_frame(&frame(duration, Up, x, y))
}

fn assert_tap(events: &[EngineEvent], expected: Trigger) {
    assert!(
        matches!(events, [EngineEvent::Tap { trigger, action_id, .. }]
        if *trigger == expected && action_id == "media.next"),
        "{events:?}"
    );
}

#[test]
fn top_left_corner_routes_to_bound_action() {
    let trigger = Trigger::CornerTap {
        corner: Corner::TopLeft,
    };
    assert_tap(&tap(&mut engine(trigger.clone()), 0.04, 0.04, 40), trigger);
}

#[test]
fn top_right_corner_routes_to_bound_action() {
    let trigger = Trigger::CornerTap {
        corner: Corner::TopRight,
    };
    assert_tap(&tap(&mut engine(trigger.clone()), 0.96, 0.04, 40), trigger);
}

#[test]
fn bottom_left_corner_routes_to_bound_action() {
    let trigger = Trigger::CornerTap {
        corner: Corner::BottomLeft,
    };
    assert_tap(&tap(&mut engine(trigger.clone()), 0.04, 0.96, 40), trigger);
}

#[test]
fn bottom_right_corner_routes_to_bound_action() {
    let trigger = Trigger::CornerTap {
        corner: Corner::BottomRight,
    };
    assert_tap(&tap(&mut engine(trigger.clone()), 0.96, 0.96, 40), trigger);
}

#[test]
fn exact_zone_boundary_selects_zone_on_right() {
    assert_tap(&tap(&mut engine(zone(2, 4)), 0.5, 0.13, 40), zone(2, 4));
}

#[test]
fn eight_zone_layout_selects_sixth_zone() {
    assert_tap(&tap(&mut engine(zone(5, 8)), 0.68, 0.13, 40), zone(5, 8));
}

#[test]
fn tap_at_time_limit_is_accepted() {
    assert_tap(&tap(&mut engine(zone(1, 4)), 0.4, 0.14, 450), zone(1, 4));
}

#[test]
fn tap_one_ms_over_limit_is_ignored() {
    assert!(tap(&mut engine(zone(1, 4)), 0.4, 0.14, 451).is_empty());
}

#[test]
fn unbound_zone_is_silent() {
    assert!(tap(&mut engine(zone(1, 4)), 0.7, 0.14, 40).is_empty());
}

#[test]
fn drag_out_of_zone_does_not_fire_tap() {
    let mut e = engine(zone(1, 4));
    e.process_frame(&frame(0, Down, 0.4, 0.14));
    e.process_frame(&frame(20, Move, 0.4, 0.5));
    assert!(e.process_frame(&frame(40, Up, 0.4, 0.5)).is_empty());
}

#[test]
fn top_edge_slide_routes_to_edge_binding() {
    let mut e = engine(Trigger::EdgeSlide { edge: Edge::Top });
    e.process_frame(&frame(0, Down, 0.4, 0.02));
    let events = e.process_frame(&frame(20, Move, 0.6, 0.02));
    assert!(
        matches!(events.as_slice(), [EngineEvent::EdgeSlide { edge: Edge::Top, delta, .. }] if *delta > 0.0),
        "{events:?}"
    );
}

#[test]
fn empty_lift_report_completes_a_stationary_tap() {
    let mut e = engine(zone(1, 4));
    e.process_frame(&frame(0, Down, 0.4, 0.14));
    assert_tap(&e.process_frame(&TouchFrame::new(40)), zone(1, 4));
}

#[test]
fn profile_change_cancels_pending_tap() {
    let mut e = engine(zone(1, 4));
    e.process_frame(&frame(0, Down, 0.4, 0.14));
    let mut replacement = Profile::global_default();
    replacement.bindings.push(binding(zone(1, 4)));
    e.set_profile(replacement);
    assert!(e.process_frame(&frame(40, Up, 0.4, 0.14)).is_empty());
}

#[test]
fn release_without_down_is_ignored() {
    assert!(
        engine(zone(1, 4))
            .process_frame(&frame(40, Up, 0.4, 0.14))
            .is_empty()
    );
}

#[test]
fn disabled_binding_is_ignored() {
    let mut profile = Profile::global_default();
    let mut disabled = binding(zone(1, 4));
    disabled.enabled = false;
    profile.bindings.push(disabled);
    let mut e = GestureEngine::new(profile, vec![]);
    e.set_armed(true);
    assert!(tap(&mut e, 0.4, 0.14, 40).is_empty());
}

#[test]
fn release_after_rearming_cannot_finish_old_tap() {
    let mut e = engine(zone(1, 4));
    e.process_frame(&frame(0, Down, 0.4, 0.14));
    e.set_armed(false);
    e.set_armed(true);
    assert!(e.process_frame(&frame(40, Up, 0.4, 0.14)).is_empty());
}

#[test]
fn returning_to_start_after_drag_cannot_revive_a_tap() {
    let mut e = engine(zone(1, 4));
    e.process_frame(&frame(0, Down, 0.4, 0.14));
    e.process_frame(&frame(10, Move, 0.4, 0.6));
    assert!(e.process_frame(&frame(20, Up, 0.4, 0.14)).is_empty());
}

#[test]
fn saved_custom_stroke_recognizes_a_translated_copy() {
    let mut profile = Profile::global_default();
    let points = vec![(0.1, 0.2), (0.2, 0.2), (0.3, 0.2), (0.3, 0.3), (0.3, 0.4)];
    profile
        .draw_templates
        .insert("custom/elbow".into(), points.clone());
    profile.bindings.push(binding(Trigger::DrawStroke {
        gesture_id: "custom/elbow".into(),
    }));
    let bytes = serde_json::to_vec(&profile).unwrap();
    let mut e = GestureEngine::new(serde_json::from_slice(&bytes).unwrap(), vec![]);
    e.set_armed(true);
    for (i, (x, y)) in points.into_iter().enumerate() {
        let count = if i == 1 { 20 } else { 1 };
        for sample in 0..count {
            e.process_frame(&frame(i as u64 * 20 + sample, Down, x + 0.3, y + 0.2));
        }
    }
    assert!(matches!(e.process_frame(&TouchFrame::new(100)).as_slice(),
        [EngineEvent::DrawRecognized { gesture_id, .. }] if gesture_id == "custom/elbow"));
}

#[test]
fn trained_strokes_reject_empty_stationary_and_nonfinite_samples() {
    use noctyl_core::engine::valid_template;
    assert!(!valid_template(&[]));
    assert!(!valid_template(&[(0.2, 0.2); 4]));
    assert!(!valid_template(&[
        (0.1, 0.1),
        (0.2, 0.3),
        (0.4, 0.4),
        (f32::NAN, 0.5)
    ]));
}

#[test]
fn foreground_match_overrides_one_edge_and_inherits_the_other() {
    let global = Profile::global_default();
    let mut app = global.clone();
    app.id = "editor".into();
    app.is_global = false;
    app.app_matchers.push("Editor.EXE".into());
    app.bindings.truncate(1);
    app.bindings[0].enabled = false;
    let profiles = [global.clone(), app.clone()];
    let resolved = Profile::for_application(&profiles, &global, "editor.exe");
    assert_eq!(resolved.id, app.id);
    assert_eq!(
        resolved.bindings,
        [app.bindings[0].clone(), global.bindings[1].clone()]
    );
    assert_eq!(
        Profile::for_application(&profiles, &global, "other.exe"),
        global
    );
}

#[test]
fn disabled_app_match_preserves_selected_profile() {
    let global = Profile::global_default();
    let mut app = global.clone();
    app.is_global = false;
    app.enabled = false;
    app.app_matchers.push("Editor.exe".into());
    assert_eq!(
        Profile::for_application(&[app], &global, "Editor.exe"),
        global
    );
}

fn draw(id: &str, points: &[(f32, f32)]) -> Vec<EngineEvent> {
    let mut e = engine(Trigger::DrawStroke {
        gesture_id: id.into(),
    });
    for (i, &(x, y)) in points.iter().enumerate() {
        e.process_frame(&frame(i as u64, Down, x, y));
    }
    e.process_frame(&TouchFrame::new(200))
}

#[test]
fn ordinary_v_without_retracing() {
    let points = [
        (0.25, 0.25),
        (0.375, 0.5),
        (0.5, 0.75),
        (0.625, 0.5),
        (0.75, 0.25),
    ];
    assert!(matches!(
        draw("v", &points).as_slice(),
        [EngineEvent::DrawRecognized { .. }]
    ));
}

#[test]
fn ordinary_z_with_sparse_samples() {
    let points = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    assert!(matches!(
        draw("z", &points).as_slice(),
        [EngineEvent::DrawRecognized { .. }]
    ));
}

#[test]
fn single_circle_in_either_direction() {
    for direction in [-1.0, 1.0] {
        let points: Vec<_> = (0..=32)
            .map(|i| {
                let angle = direction * std::f32::consts::TAU * i as f32 / 32.0 + 1.4;
                (0.5 + 0.25 * angle.cos(), 0.5 + 0.25 * angle.sin())
            })
            .collect();
        assert!(matches!(
            draw("circle", &points).as_slice(),
            [EngineEvent::DrawRecognized { .. }]
        ));
    }
}

#[test]
fn perpendicular_drag_is_not_a_slide() {
    let mut e = engine(Trigger::EdgeSlide { edge: Edge::Bottom });
    e.process_frame(&frame(0, Down, 0.5, 0.98));
    assert!(e.process_frame(&frame(10, Move, 0.5, 0.6)).is_empty());
}

#[test]
fn all_zone_counts_and_positions() {
    for count in 1..=8 {
        for index in 0..count {
            let x = (index as f32 + 0.5) / count as f32;
            assert_tap(
                &tap(&mut engine(zone(index, count)), x, 0.14, 50),
                zone(index, count),
            );
        }
    }
}

#[test]
fn single_shortcut_per_slide() {
    let mut e = engine(Trigger::EdgeSlide { edge: Edge::Bottom });
    e.process_frame(&frame(0, Down, 0.3, 0.98));
    assert_eq!(e.process_frame(&frame(10, Move, 0.5, 0.98)).len(), 1);
    assert!(e.process_frame(&frame(20, Move, 0.7, 0.98)).is_empty());
}

#[test]
fn slow_volume_motion_accumulates_after_lock() {
    let mut e = engine(zone(0, 4));
    e.process_frame(&frame(0, Down, 0.98, 0.8));
    e.process_frame(&frame(10, Move, 0.98, 0.7));
    let mut events = Vec::new();
    for i in 1..=6 {
        events.extend(e.process_frame(&frame(10 + i * 5, Move, 0.98, 0.7 - i as f32 * 0.002)));
    }
    assert!(matches!(events.as_slice(),[EngineEvent::EdgeSlide{delta,..}] if *delta >= 0.01));
}

#[test]
fn tiny_v_shaped_jitter_is_ignored() {
    assert!(
        draw(
            "v",
            &[(0.49, 0.49), (0.495, 0.5), (0.5, 0.51), (0.51, 0.49)]
        )
        .is_empty()
    );
}

#[test]
fn high_rate_reports_obey_each_slider_budget_and_preserve_distance() {
    for (x, interval) in [(0.98, 24u64), (0.02, 75u64)] {
        let mut e = engine(zone(1, 4));
        e.process_frame(&frame(0, Down, x, 0.8));
        let mut times = vec![];
        let mut travel = 0.0;
        for t in 0..=interval * 3 {
            let events = e.process_frame(&frame(t + 1, Move, x, 0.75 - t as f32 * 0.002));
            for event in events {
                let EngineEvent::EdgeSlide { delta, .. } = event else {
                    panic!("unexpected action")
                };
                times.push(t);
                travel += delta;
            }
        }
        assert_eq!(times, [0, interval, interval * 2, interval * 3]);
        assert!((travel - (0.05 + interval as f32 * 0.006)).abs() < 0.001);
        assert!(e.process_frame(&TouchFrame::new(300)).is_empty());
    }
}

#[test]
fn edge_tap_and_stationary_jitter_cannot_adjust_volume() {
    let mut e = engine(zone(1, 4));
    for i in 0..100 {
        assert!(
            e.process_frame(&frame(i, Down, 0.98, 0.5 + (i % 3) as f32 * 0.003))
                .is_empty()
        );
    }
    assert!(e.process_frame(&frame(101, Up, 0.98, 0.50)).is_empty());
}
