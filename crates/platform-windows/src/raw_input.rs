//! Windows Raw Input HID listener for Precision Touchpad devices.
//!
//! Runs a dedicated message-only window on its own thread. Raw Input delivers
//! HID reports directly to that window (event-driven, no polling). A low-level
//! keyboard hook implements right-Ctrl hold-to-activate.

#[cfg(windows)]
pub mod win {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::{mpsc, Arc, Mutex};
    use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};

    use noctyl_core::input::TouchFrame;
    use noctyl_core::{EngineEvent, GestureEngine, Profile};
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HidD_FreePreparsedData, HidP_GetCaps, PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, NTSTATUS, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUT, RAWINPUTDEVICE,
        RAWINPUTDEVICELIST, RAWINPUTHEADER, RIDI_PREPARSEDDATA, RID_INPUT, RIDEV_INPUTSINK,
        RIM_TYPEHID, RegisterRawInputDevices,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
        HC_ACTION, HHOOK, HWND_MESSAGE, KBDLLHOOKSTRUCT, MSG, PostQuitMessage,
        PostThreadMessageW, RegisterClassW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_INPUT, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    use crate::actions::execute_core_action;
    use crate::hid_report::{parse_ptp_report, HidGeometry};
    use crate::{DeviceStatus, RuntimeOptions};

    const HID_USAGE_PAGE_DIGITIZER: u16 = 0x000D;
    const HID_USAGE_TOUCH_PAD: u16 = 0x0005;
    const WM_NOCTYL_COMMAND: u32 = 0x0400 + 1;

    #[derive(Debug, Clone)]
    pub enum RuntimeCommand {
        SetEnabled(bool),
        SetProfile(Profile),
        SetActivationKey(String),
        Stop,
    }

    pub fn activation_vk(name: &str) -> u16 {
        match name.trim().to_ascii_lowercase().as_str() {
            "rightshift" | "rshift" | "shift" => VK_RSHIFT.0,
            "rightalt" | "ralt" | "altgr" | "alt" => VK_RMENU.0,
            "leftctrl" | "lctrl" => VK_LCONTROL.0,
            "leftshift" | "lshift" => VK_LSHIFT.0,
            "leftalt" | "lalt" => VK_LMENU.0,
            _ => VK_RCONTROL.0,
        }
    }

    struct HookState {
        enabled: Arc<AtomicBool>,
        activation_vk: Arc<AtomicU16>,
    }
    thread_local! {
        static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
    }

    /// WH_KEYBOARD_LL callbacks execute on the thread that installed the hook.
    unsafe extern "system" fn keyboard_hook(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode as u32 == HC_ACTION {
            let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let matches = HOOK_STATE.with(|cell| {
                cell.borrow().as_ref().map(|s| {
                    s.enabled.load(Ordering::Relaxed)
                        && info.vkCode == s.activation_vk.load(Ordering::Relaxed) as u32
                }).unwrap_or(false)
            });
            if matches {
                // LLKHF_UP = 0x01; holding the activation key arms gestures.
                set_armed(info.flags.0 & 0x01 == 0);
            }
        }
        unsafe { CallNextHookEx(None, ncode, wparam, lparam) }
    }

    fn set_armed(armed: bool) {
        RUNTIME.with(|cell| {
            let mut state = cell.borrow_mut();
            let Some(rt) = state.as_mut() else { return; };
            if let Some(event) = rt.engine.set_armed(armed) {
                emit(rt, event);
            }
        });
    }

    fn emit(rt: &RuntimeState, event: EngineEvent) {
        if let Some(tx) = &rt.event_tx {
            let _ = tx.send(event);
        }
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_INPUT => {
                if let Some(frame) = read_raw_input(lparam) {
                    on_touch_frame(frame);
                }
                LRESULT(0)
            }
            WM_NOCTYL_COMMAND => {
                drain_commands();
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn drain_commands() {
        let commands: Vec<RuntimeCommand> = RUNTIME.with(|cell| {
            let mut state = cell.borrow_mut();
            let Some(rt) = state.as_mut() else { return Vec::new(); };
            rt.commands.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default()
        });
        for cmd in commands {
            match cmd {
                RuntimeCommand::SetEnabled(enabled) => {
                    RUNTIME.with(|cell| {
                        let mut state = cell.borrow_mut();
                        let Some(rt) = state.as_mut() else { return; };
                        if let Some(event) = rt.engine.set_enabled(enabled) {
                            emit(rt, event);
                        }
                    });
                    HOOK_STATE.with(|cell| {
                        if let Some(hook) = cell.borrow().as_ref() {
                            hook.enabled.store(enabled, Ordering::Relaxed);
                        }
                    });
                    if !enabled {
                        set_armed(false);
                    }
                }
                RuntimeCommand::SetProfile(profile) => {
                    RUNTIME.with(|cell| {
                        let mut state = cell.borrow_mut();
                        if let Some(rt) = state.as_mut() {
                            rt.engine.set_profile(profile);
                        }
                    });
                }
                RuntimeCommand::SetActivationKey(name) => {
                    HOOK_STATE.with(|cell| {
                        if let Some(hook) = cell.borrow().as_ref() {
                            hook.activation_vk.store(activation_vk(&name), Ordering::Relaxed);
                        }
                    });
                    set_armed(false);
                }
                RuntimeCommand::Stop => unsafe { PostQuitMessage(0); },
            }
        }
    }

    fn read_raw_input(lparam: LPARAM) -> Option<TouchFrame> {
        let hraw = windows::Win32::UI::Input::HRAWINPUT(lparam.0 as *mut std::ffi::c_void);
        let mut size = 0u32;
        let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        let res = unsafe { GetRawInputData(hraw, RID_INPUT, None, &mut size, header_size) };
        if res != 0 || size == 0 || size > 64 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let written = unsafe {
            GetRawInputData(
                hraw,
                RID_INPUT,
                Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                &mut size,
                header_size,
            )
        };
        if written != size || (size as usize) < std::mem::size_of::<RAWINPUT>() {
            return None;
        }
        let raw = unsafe { &*(buf.as_ptr() as *const RAWINPUT) };
        if raw.header.dwType != RIM_TYPEHID.0 {
            return None;
        }
        let hid = unsafe { &raw.data.hid };
        let byte_len = (hid.dwSizeHid as usize) * (hid.dwCount as usize);
        let base = buf.as_ptr() as usize;
        let hid_start = unsafe {
            std::ptr::addr_of!((*buf.as_ptr().cast::<RAWINPUT>()).data.hid.bRawData) as usize - base
        };
        if byte_len == 0 || hid_start + byte_len > buf.len() {
            return None;
        }
        let report = &buf[hid_start..hid_start + byte_len];
        let t_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        parse_ptp_report(report, t_ms, HidGeometry::default()).ok()
    }

    fn on_touch_frame(frame: TouchFrame) {
        RUNTIME.with(|cell| {
            let mut state = cell.borrow_mut();
            let Some(rt) = state.as_mut() else { return; };
            let events = rt.engine.process_frame(&frame);
            for event in events {
                match &event {
                    EngineEvent::EdgeSlide {
                        action_id, delta, ..
                    } => {
                        execute_core_action(action_id, Some(*delta));
                    }
                    EngineEvent::Tap { action_id, .. }
                    | EngineEvent::DrawRecognized { action_id, .. } => {
                        execute_core_action(action_id, None);
                    }
                    _ => {}
                }
                emit(rt, event);
            }
        });
    }

    struct RuntimeState {
        engine: GestureEngine,
        event_tx: Option<mpsc::Sender<EngineEvent>>,
        commands: Arc<Mutex<VecDeque<RuntimeCommand>>>,
    }
    thread_local! {
        static RUNTIME: RefCell<Option<RuntimeState>> = const { RefCell::new(None) };
    }

    /// Handle to the background input thread. Dropping does not stop the thread;
    /// call `stop()` explicitly.
    pub struct RuntimeHandle {
        thread_id: u32,
        commands: Arc<Mutex<VecDeque<RuntimeCommand>>>,
        events: mpsc::Receiver<EngineEvent>,
    }

    impl RuntimeHandle {
        pub fn set_enabled(&self, enabled: bool) -> bool {
            self.post(RuntimeCommand::SetEnabled(enabled))
        }
        pub fn set_profile(&self, profile: Profile) -> bool {
            self.post(RuntimeCommand::SetProfile(profile))
        }
        pub fn set_activation_key(&self, key: &str) -> bool {
            self.post(RuntimeCommand::SetActivationKey(key.to_string()))
        }
        pub fn stop(&self) {
            let _ = self.post(RuntimeCommand::Stop);
        }
        pub fn events(&self) -> &mpsc::Receiver<EngineEvent> {
            &self.events
        }
        fn post(&self, cmd: RuntimeCommand) -> bool {
            let Ok(mut queue) = self.commands.lock() else { return false; };
            queue.push_back(cmd);
            drop(queue);
            unsafe {
                PostThreadMessageW(self.thread_id, WM_NOCTYL_COMMAND, WPARAM(0), LPARAM(0)).is_ok()
            }
        }
    }

    pub fn probe_device() -> DeviceStatus {
        let mut found = Vec::new();
        unsafe {
            let cb = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
            let mut count = 0u32;
            if GetRawInputDeviceList(None, &mut count, cb) == 0 && count > 0 {
                let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize];
                let read = GetRawInputDeviceList(Some(devices.as_mut_ptr()), &mut count, cb);
                for dev in devices.iter().take(read as usize) {
                    let mut size = 0u32;
                    if GetRawInputDeviceInfoW(Some(dev.hDevice), RIDI_PREPARSEDDATA, None, &mut size) != 0
                        || size == 0
                    {
                        continue;
                    }
                    let mut prep = vec![0u8; size as usize];
                    let copied = GetRawInputDeviceInfoW(
                        Some(dev.hDevice),
                        RIDI_PREPARSEDDATA,
                        Some(prep.as_mut_ptr() as *mut std::ffi::c_void),
                        &mut size,
                    );
                    if copied > 0 {
                        let pdata = PHIDP_PREPARSED_DATA(prep.as_mut_ptr() as isize);
                        let mut caps = HIDP_CAPS::default();
                        if HidP_GetCaps(pdata, &mut caps) == NTSTATUS(0)
                            && caps.UsagePage == HID_USAGE_PAGE_DIGITIZER
                            && caps.Usage == HID_USAGE_TOUCH_PAD
                        {
                            found.push(format!(
                                "Precision Touchpad (HID {:04x}:{:04x})",
                                caps.UsagePage, caps.Usage
                            ));
                        }
                        HidD_FreePreparsedData(pdata);
                    }
                }
            }
        }
        if found.is_empty() {
            DeviceStatus {
                supported: false,
                name: "No Precision Touchpad detected".into(),
                notes: "Noctyl Touch requires a Windows Precision Touchpad HID device.".into(),
            }
        } else {
            DeviceStatus {
                supported: true,
                name: found.join("; "),
                notes: "Precision Touchpad Raw Input HID detected.".into(),
            }
        }
    }

    pub fn start_runtime(
        options: RuntimeOptions,
        event_tx: Option<mpsc::Sender<EngineEvent>>,
    ) -> std::io::Result<RuntimeHandle> {
        let (event_tx_local, event_rx) = mpsc::channel::<EngineEvent>();
        let (ready_tx, ready_rx) = mpsc::channel::<std::io::Result<u32>>();
        let enabled = Arc::new(AtomicBool::new(
            options.config.as_ref().map(|c| c.engine.enabled).unwrap_or(true),
        ));
        let enabled_hook = enabled.clone();
        let activation_vk = Arc::new(AtomicU16::new(
            activation_vk(
                options
                    .config
                    .as_ref()
                    .map(|c| c.engine.activation_key.as_str())
                    .unwrap_or("RightCtrl"),
            ),
        ));
        let activation_hook = activation_vk.clone();
        let commands = Arc::new(Mutex::new(VecDeque::<RuntimeCommand>::new()));
        let commands_thread = commands.clone();
        let profile = options.profile.unwrap_or_else(Profile::global_default);

        std::thread::Builder::new()
            .name("noctyl-windows-input".into())
            .spawn(move || unsafe {
                let class_name: Vec<u16> = "NoctylTouchRawInput\0".encode_utf16().collect();
                let hmod = GetModuleHandleW(None).unwrap_or_default();
                let hinst = HINSTANCE::from(hmod);
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: hinst,
                    lpszClassName: PCWSTR::from_raw(class_name.as_ptr()),
                    ..Default::default()
                };
                if RegisterClassW(&wc) == 0 {
                    let _ = ready_tx.send(Err(std::io::Error::last_os_error()));
                    return;
                }

                let hwnd = CreateWindowExW(
                    Default::default(),
                    PCWSTR::from_raw(class_name.as_ptr()),
                    PCWSTR::null(),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hinst),
                    None,
                );
                let Ok(hwnd) = hwnd else {
                    let _ = ready_tx.send(Err(std::io::Error::last_os_error()));
                    return;
                };

                let raw_dev = RAWINPUTDEVICE {
                    usUsagePage: HID_USAGE_PAGE_DIGITIZER,
                    usUsage: HID_USAGE_TOUCH_PAD,
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: hwnd,
                };
                if let Err(e) = RegisterRawInputDevices(
                    &[raw_dev],
                    std::mem::size_of::<RAWINPUTDEVICE>() as u32,
                ) {
                    let _ = ready_tx.send(Err(std::io::Error::from_raw_os_error(e.code().0 as i32)));
                    return;
                }

                HOOK_STATE.with(|cell| {
                    *cell.borrow_mut() = Some(HookState {
                        enabled: enabled_hook,
                        activation_vk: activation_hook,
                    });
                });
                let hook: windows::core::Result<HHOOK> =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), Some(hinst), 0);
                let Ok(hook) = hook else {
                    let err = hook.unwrap_err();
                    HOOK_STATE.with(|cell| *cell.borrow_mut() = None);
                    let _ = ready_tx.send(Err(std::io::Error::from_raw_os_error(err.code().0 as i32)));
                    return;
                };

                // Any commands sent before the loop started are drained first.
                RUNTIME.with(|cell| {
                    *cell.borrow_mut() = Some(RuntimeState {
                        engine: GestureEngine::new(profile, Profile::sample_actions()),
                        event_tx: event_tx.or(Some(event_tx_local)),
                        commands: commands_thread,
                    });
                });
                let _ = ready_tx.send(Ok(GetCurrentThreadId()));
                drain_commands();

                let mut msg = MSG::default();
                loop {
                    let ret = GetMessageW(&mut msg, None, 0, 0);
                    if ret.0 <= 0 {
                        break;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = UnhookWindowsHookEx(hook);
                RUNTIME.with(|cell| *cell.borrow_mut() = None);
                HOOK_STATE.with(|cell| *cell.borrow_mut() = None);
            })?;

        let thread_id = ready_rx.recv().map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::Other, "input thread exited before ready")
        })??;

        Ok(RuntimeHandle {
            thread_id,
            commands,
            events: event_rx,
        })
    }
}
