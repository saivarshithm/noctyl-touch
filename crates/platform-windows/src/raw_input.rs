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
    use noctyl_core::{EngineEvent, EngineMode, GestureEngine, Profile};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceList, RAWINPUT, RAWINPUTDEVICE,
        RAWINPUTDEVICELIST, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK,
        RIM_TYPEHID, RegisterRawInputDevices,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
        HC_ACTION, HHOOK, HWND_MESSAGE, KBDLLHOOKSTRUCT, MSG, PostQuitMessage,
        PostThreadMessageW, RegisterClassW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_MOUSEMOVE, WM_INPUT, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    use crate::actions::execute_core_action;
    use crate::ptp_device::{Report, Touchpad};
    use crate::{DeviceStatus, RuntimeOptions};

    const HID_USAGE_PAGE_DIGITIZER: u16 = 0x000D;
    const HID_USAGE_TOUCH_PAD: u16 = 0x0005;
    const WM_NOCTYL_COMMAND: u32 = 0x0400 + 1;

    #[derive(Debug, Clone)]
    pub enum RuntimeCommand {
        SetEnabled(bool),
        SetProfile(Profile),
        SetContext { selected: Profile, profiles: Vec<Profile>, preview: bool, generation: u64 },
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
            if info.flags.contains(windows::Win32::UI::WindowsAndMessaging::LLKHF_INJECTED) {
                return unsafe { CallNextHookEx(None, ncode, wparam, lparam) };
            }
            let matches = HOOK_STATE.with(|cell| {
                cell.borrow().as_ref().map(|s| {
                    s.enabled.load(Ordering::Relaxed)
                        && info.vkCode == s.activation_vk.load(Ordering::Relaxed) as u32
                }).unwrap_or(false)
            });
            if matches {
                set_armed(!info.flags.contains(windows::Win32::UI::WindowsAndMessaging::LLKHF_UP));
            }
        }
        unsafe { CallNextHookEx(None, ncode, wparam, lparam) }
    }

    // Windows promotes touchpad movement to mouse movement. Limit suppression
    // to a fresh, armed single-contact report; a missing lift must expire.
    thread_local! {
        static LAST_TIP: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    }

    fn suppress_move(message: u32, elapsed: Option<std::time::Duration>) -> bool {
        message == WM_MOUSEMOVE && elapsed.is_some_and(|age| age < std::time::Duration::from_millis(80))
    }

    unsafe extern "system" fn pointer_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
        if code as u32 == HC_ACTION && suppress_move(message.0 as u32, LAST_TIP.get().map(|t| t.elapsed())) {
            return LRESULT(1);
        }
        unsafe { CallNextHookEx(None, code, message, data) }
    }

    #[test]
    fn motion_filter_expires_and_never_swallows_clicks() {
        use std::time::Duration;
        assert!(!suppress_move(WM_MOUSEMOVE,None));
        assert!(suppress_move(WM_MOUSEMOVE,Some(Duration::from_millis(79))));
        assert!(!suppress_move(WM_MOUSEMOVE,Some(Duration::from_millis(80))));
        assert!(!suppress_move(windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP,Some(Duration::ZERO)));
    }

    fn set_armed(armed: bool) {
        if !armed { LAST_TIP.set(None); }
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
                read_raw_input(lparam);
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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
                            rt.selected = profile.clone();
                            rt.foreground = None;
                            rt.engine.set_profile(profile);
                        }
                    });
                }
                RuntimeCommand::SetContext { selected, profiles, preview, generation } => {
                    RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.selected = selected.clone();
                            rt.profiles = profiles;
                            rt.preview = preview;
                            rt.generation = generation;
                            emit(rt, EngineEvent::ProfileChanged { profile_id: selected.id.clone() });
                            rt.foreground = None;
                            rt.engine.set_profile(selected);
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

    fn read_raw_input(lparam: LPARAM) {
        let hraw = windows::Win32::UI::Input::HRAWINPUT(lparam.0 as *mut std::ffi::c_void);
        let mut size = 0u32;
        let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        let res = unsafe { GetRawInputData(hraw, RID_INPUT, None, &mut size, header_size) };
        if res != 0 || size == 0 || size > 64 * 1024 {
            return;
        }
        let mut buf = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let written = unsafe {
            GetRawInputData(
                hraw,
                RID_INPUT,
                Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                &mut size,
                header_size,
            )
        };
        if written == u32::MAX || written != size || (size as usize) < std::mem::size_of::<RAWINPUT>() {
            return;
        }
        let raw = unsafe { &*(buf.as_ptr() as *const RAWINPUT) };
        if raw.header.dwType != RIM_TYPEHID.0 {
            return;
        }
        let hid = unsafe { &raw.data.hid };
        let Some(byte_len) = (hid.dwSizeHid as usize).checked_mul(hid.dwCount as usize) else { return; };
        let base = buf.as_ptr() as usize;
        let hid_start = unsafe {
            std::ptr::addr_of!((*buf.as_ptr().cast::<RAWINPUT>()).data.hid.bRawData) as usize - base
        };
        if byte_len == 0 || byte_len > (written as usize).saturating_sub(hid_start) {
            return;
        }
        let handle = raw.header.hDevice;
        let stride = hid.dwSizeHid as usize;
        let reports = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>().add(hid_start), byte_len) };
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let t = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64;
        DESCRIPTOR.with(|slot| {
            let mut cache = slot.borrow_mut();
            if cache.as_ref().is_none_or(|(id,_)| *id != handle) {
                *cache = Touchpad::load(handle).map(|device| (handle, device));
            }
            let Some((_, device)) = cache.as_ref() else { return; };
            for report in reports.chunks_exact_mut(stride) {
                match device.decode(report, t) {
                    Some(Report::Frame(frame)) => on_touch_frame(frame),
                    Some(Report::Cancel) => RUNTIME.with(|r| {
                        LAST_TIP.set(None);
                        if let Some(rt) = r.borrow_mut().as_mut() { rt.engine.cancel_contact(); }
                    }),
                    None => {}
                }
            }
        });
    }

    thread_local! {
        static DESCRIPTOR: RefCell<Option<(windows::Win32::Foundation::HANDLE, Touchpad)>> = const { RefCell::new(None) };
    }

    fn on_touch_frame(frame: TouchFrame) {
        RUNTIME.with(|cell| {
            let mut state = cell.borrow_mut();
            let Some(rt) = state.as_mut() else { return; };
            if rt.engine.mode() != EngineMode::Armed { return; }
            LAST_TIP.set((frame.active_count() == 1).then(std::time::Instant::now));
            if !rt.preview && rt.profiles.iter().any(|p| p.enabled && !p.app_matchers.is_empty()) {
                let foreground = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
                if rt.foreground != Some(foreground) {
                    rt.foreground = Some(foreground);
                    let name = foreground_process(foreground).unwrap_or_default();
                    let profile = Profile::for_application(&rt.profiles, &rt.selected, &name);
                    emit(rt, EngineEvent::ProfileChanged { profile_id: profile.id.clone() });
                    rt.engine.set_profile(profile);
                }
            }
            for event in rt.engine.process_frame(&frame) {
                emit(rt, event.clone());
                if !rt.preview {
                    let _ = rt.actions.try_send((rt.generation, event));
                }
            }
        });
    }

    fn foreground_process(hwnd: HWND) -> Option<String> {
        use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW,
            PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
        unsafe {
            let mut pid = 0;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut path = vec![0u16; 32768];
            let mut size = path.len() as u32;
            let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32,
                windows::core::PWSTR(path.as_mut_ptr()), &mut size);
            let _ = windows::Win32::Foundation::CloseHandle(process);
            result.ok()?;
            std::path::Path::new(&String::from_utf16_lossy(&path[..size as usize]))
                .file_name().map(|s| s.to_string_lossy().into_owned())
        }
    }

    struct RuntimeState {
        selected: Profile,
        profiles: Vec<Profile>,
        foreground: Option<HWND>,
        preview: bool,
        actions: mpsc::SyncSender<(u64, EngineEvent)>,
        generation: u64,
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
        generation: Arc<Mutex<u64>>,
        thread_id: u32,
        commands: Arc<Mutex<VecDeque<RuntimeCommand>>>,
        events: mpsc::Receiver<EngineEvent>,
    }

    impl RuntimeHandle {
        pub fn set_context(&self, selected: Profile, profiles: Vec<Profile>, preview: bool) -> bool {
            let Ok(mut generation) = self.generation.lock() else { return false; };
            *generation += 1;
            self.post(RuntimeCommand::SetContext {selected, profiles, preview, generation: *generation})
        }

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
                    if Touchpad::load(dev.hDevice).is_some() {
                        found.push("Windows Precision Touchpad".to_string());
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
        let initial_enabled = enabled.load(Ordering::Relaxed);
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
        let profiles = options.config.map(|config| config.profiles).unwrap_or_default();
        let events = event_tx.unwrap_or(event_tx_local);
        let completed = events.clone();
        let (actions, pending) = mpsc::sync_channel::<(u64, EngineEvent)>(8);
        let generation = Arc::new(Mutex::new(0u64));
        let generation_check = generation.clone();
        std::thread::Builder::new().name("noctyl-actions".into()).spawn(move || {
            for (queued, event) in pending {
                let Ok(current) = generation_check.lock() else { break; };
                if *current != queued { continue; }
                let ok = match &event {
                    EngineEvent::EdgeSlide { action_id, delta, .. } => execute_core_action(action_id, Some(*delta)),
                    EngineEvent::Tap { action_id, .. } | EngineEvent::DrawRecognized { action_id, .. }
                        => execute_core_action(action_id, None),
                    _ => false,
                };
                if ok {
                    let _ = completed.send(EngineEvent::ActionFired { gesture: Box::new(event) });
                }
            }
        })?;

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

                let pointer = SetWindowsHookExW(WH_MOUSE_LL, Some(pointer_hook), Some(hinst), 0);
                let Ok(pointer) = pointer else {
                    let _ = UnhookWindowsHookEx(hook);
                    let _ = ready_tx.send(Err(std::io::Error::other("Mouse movement filter unavailable")));
                    return;
                };

                // Any commands sent before the loop started are drained first.
                RUNTIME.with(|cell| {
                    let mut engine = GestureEngine::new(profile.clone(), Profile::sample_actions());
                    engine.set_enabled(initial_enabled);
                    *cell.borrow_mut() = Some(RuntimeState {
                        selected: profile.clone(), profiles, foreground: None, preview: false,
                        generation: 0, actions,
                        engine,
                        event_tx: Some(events),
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
                    if msg.message == WM_NOCTYL_COMMAND {
                        drain_commands();
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = UnhookWindowsHookEx(pointer);
                let _ = UnhookWindowsHookEx(hook);
                RUNTIME.with(|cell| *cell.borrow_mut() = None);
                HOOK_STATE.with(|cell| *cell.borrow_mut() = None);
            })?;

        let thread_id = ready_rx.recv().map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::Other, "input thread exited before ready")
        })??;

        Ok(RuntimeHandle {
            generation,
            thread_id,
            commands,
            events: event_rx,
        })
    }
}
