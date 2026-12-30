//! Windows action execution (SendInput / media keys / shell launch).

#[cfg(windows)]
mod win {
    use noctyl_core::actions::{Action, ActionType};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_F5, VK_LMENU, VK_LSHIFT,
        VK_LEFT, VK_LWIN, VK_NEXT, VK_PRIOR, VK_RCONTROL, VK_RIGHT,
        VK_SPACE, VK_TAB, VK_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
        VIRTUAL_KEY,
    };
    use windows::core::PCWSTR;

    pub fn vk_from_name(name: &str) -> Option<VIRTUAL_KEY> {
        match name.to_ascii_uppercase().as_str() {
            "WIN" | "SUPER" | "META" | "LWIN" => Some(VK_LWIN),
            "CTRL" | "CONTROL" | "LCONTROL" => Some(VK_CONTROL),
            "RCTRL" | "RCONTROL" => Some(VK_RCONTROL),
            "SHIFT" | "LSHIFT" => Some(VK_LSHIFT),
            "ALT" | "MENU" | "LALT" => Some(VK_LMENU),
            "TAB" => Some(VK_TAB),
            "ESC" | "ESCAPE" => Some(VK_ESCAPE),
            "SPACE" => Some(VK_SPACE),
            "UP" => Some(VK_UP),
            "DOWN" => Some(VK_DOWN),
            "LEFT" => Some(VK_LEFT),
            "RIGHT" => Some(VK_RIGHT),
            "HOME" => Some(windows::Win32::UI::Input::KeyboardAndMouse::VK_HOME),
            "END" => Some(VK_END),
            "PGUP" | "PAGEUP" => Some(VK_PRIOR),
            "PGDN" | "PAGEDOWN" => Some(VK_NEXT),
            "F5" | "REFRESH" => Some(VK_F5),
            "VOLUME_UP" | "VOLUP" => Some(VK_VOLUME_UP),
            "VOLUME_DOWN" | "VOLDOWN" => Some(VK_VOLUME_DOWN),
            "MUTE" | "VOLUME_MUTE" => Some(VK_VOLUME_MUTE),
            "MEDIA_PLAY_PAUSE" | "PLAY_PAUSE" => Some(VIRTUAL_KEY(0xB3)),
            "MEDIA_NEXT" | "NEXT_TRACK" => Some(VIRTUAL_KEY(0xB0)),
            "MEDIA_PREV" | "PREV_TRACK" => Some(VIRTUAL_KEY(0xB1)),
            _ => {
                // Single ASCII letter/digit: A-Z, 0-9
                let mut chars = name.chars();
                if let (Some(c), None) = (chars.next(), chars.next()) {
                    if c.is_ascii_alphanumeric() {
                        return Some(VIRTUAL_KEY(c.to_ascii_uppercase() as u16));
                    }
                }
                None
            }
        }
    }

    fn tap(vk: VIRTUAL_KEY) -> bool {
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe { SendInput(&[down, up], std::mem::size_of::<INPUT>() as i32) == 2 }
    }

    /// Send a '+' separated key combo (e.g. `WIN+SHIFT+S`).
    pub fn send_combo(combo: &str) -> bool {
        let Some(keys) = combo
            .split('+')
            .map(str::trim)
            .map(vk_from_name)
            .collect::<Option<Vec<_>>>() else { return false; };
        if keys.is_empty() {
            return false;
        }

        let mut inputs = Vec::with_capacity(keys.len() * 2);
        for &vk in &keys {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        for &vk in keys.iter().rev() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
        unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) as usize == inputs.len() }
    }

    pub fn adjust_volume(steps: i32) -> bool {
        let vk = if steps >= 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN };
        (0..steps.abs().clamp(1, 4)).all(|_| tap(vk))
    }

    pub fn execute_action(action: &Action, _slide_delta: Option<f32>) -> bool {
        let target = action.payload.trim();
        if target.is_empty() {
            return false;
        }
        match action.action_type {
            ActionType::KeyCombo | ActionType::Media | ActionType::System | ActionType::Window | ActionType::Browser => {
                if target.contains('+') {
                    return send_combo(target);
                }
                if let Some(vk) = vk_from_name(target) {
                    return tap(vk);
                }
                false
            }
            ActionType::Url => {
                let url: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    ShellExecuteW(None, PCWSTR::null(), PCWSTR::from_raw(url.as_ptr()), None, None, SHOW_WINDOW_CMD(1));
                }
                true
            }
            ActionType::AppLaunch | ActionType::Command => {
                let cmd: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    ShellExecuteW(None, PCWSTR::null(), PCWSTR::from_raw(cmd.as_ptr()), None, None, SHOW_WINDOW_CMD(0));
                }
                true
            }
            ActionType::Text => false,
        }
    }

    fn adjust_brightness(delta: f32) -> bool {
        use windows::Win32::Devices::Display::*;
        use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY};
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut count = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_err() || count == 0 {
                return false;
            }
            let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(monitor, &mut monitors).is_err() { return false; }
            let mut changed = false;
            for item in &monitors {
                let handle = item.hPhysicalMonitor;
                let (mut low, mut current, mut high) = (0, 0, 0);
                if GetMonitorBrightness(handle, &mut low, &mut current, &mut high) != 0 && high > low {
                    let next = (current as f64 + f64::from(delta) * f64::from(high-low))
                        .round().clamp(low as f64, high as f64) as u32;
                    changed |= next != current && SetMonitorBrightness(handle, next) != 0;
                }
            }
            let _ = DestroyPhysicalMonitors(&monitors);
            changed
        }
    }

    /// Map core action IDs to OS execution (MVP special cases).
    pub fn execute_core_action(action_id: &str, slide_delta: Option<f32>) -> bool {
        match action_id {
            "media.volume" => {
                if let Some(delta) = slide_delta {
                    // `delta` is incremental per HID frame; scale to smooth volume steps.
                    let steps = (delta.abs() * 60.0).round() as i32;
                    if steps > 0 {
                        return adjust_volume(if delta >= 0.0 { steps } else { -steps });
                    }
                    return false;
                }
                false
            }
            "system.brightness" => {
                slide_delta.is_some_and(|delta| crate::panel::adjust(delta).unwrap_or_else(|| adjust_brightness(delta)))
            }
            _ => {
                let combo = match action_id {
                    "media.play_pause" => "MEDIA_PLAY_PAUSE",
                    "media.next" => "MEDIA_NEXT",
                    "media.prev" => "MEDIA_PREV",
                    "window.task_view" => "WIN+TAB",
                    "window.show_desktop" => "WIN+D",
                    "screen.snip" => "WIN+SHIFT+S",
                    "system.lock" => "WIN+L",
                    _ => return false,
                };
                send_combo(combo)
            }
        }
    }
}

#[cfg(windows)]
pub use win::{execute_action, execute_core_action, send_combo};

#[cfg(not(windows))]
pub fn execute_action(_action: &noctyl_core::Action, _slide_delta: Option<f32>) -> bool { false }
#[cfg(not(windows))]
pub fn execute_core_action(_action_id: &str, _slide_delta: Option<f32>) -> bool { false }
#[cfg(not(windows))]
pub fn send_combo(_combo: &str) -> bool { false }
