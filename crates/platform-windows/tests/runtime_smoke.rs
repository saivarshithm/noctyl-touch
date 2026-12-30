//! Manual smoke check for an interactive Windows desktop. No OS actions are sent.
#![cfg(windows)]

use noctyl_core::{AppConfig, EngineEvent, EngineMode};
use noctyl_platform_windows::{probe_device, start_runtime, RuntimeOptions};
use std::time::Duration;

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn probe_and_deliver_runtime_commands() {
    let device = probe_device();
    println!("Device probe: {} ({})", device.name, device.supported);
    let mut config = AppConfig::default();
    config.engine.enabled = false;
    let handle = start_runtime(
        RuntimeOptions {
            config: Some(config),
            ..Default::default()
        },
        None,
    )
    .expect("start Raw Input window and keyboard hook");
    assert!(handle.set_enabled(true));
    assert!(handle.set_enabled(false));
    let mut disabled = false;
    while let Ok(event) = handle.events().recv_timeout(Duration::from_secs(2)) {
        if matches!(
            event,
            EngineEvent::ModeChanged {
                mode: EngineMode::Disabled
            }
        ) {
            disabled = true;
            break;
        }
    }
    handle.stop();
    assert!(
        disabled,
        "input thread must consume posted runtime commands"
    );
}
