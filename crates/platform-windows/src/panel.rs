//! Laptop displays expose the backlight through root\wmi instead of DDC/CI.
use windows::Win32::System::{Com::*, Variant::VARIANT, Wmi::*};
use windows::core::{BSTR, w};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn first(service: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    unsafe {
        let rows = service
            .ExecQuery(&"WQL".into(), &query.into(), WBEM_FLAG_FORWARD_ONLY, None)
            .ok()?;
        let mut row = [None];
        let mut count = 0;
        rows.Next(500, &mut row, &mut count).ok().ok()?;
        row[0].take()
    }
}

pub fn adjust(delta: f32) -> Option<bool> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _apartment = Apartment;
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let service = locator
            .ConnectServer(&r"ROOT\WMI".into(), &empty, &empty, &empty, 0, &empty, None)
            .ok()?;
        // WMI providers require impersonation to access the active display.
        CoSetProxyBlanket(
            &service,
            10,
            0,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        let panel = first(
            &service,
            "SELECT * FROM WmiMonitorBrightness WHERE Active=TRUE",
        )?;
        let mut value = VARIANT::default();
        panel
            .Get(w!("CurrentBrightness"), 0, &mut value, None, None)
            .ok()?;
        let current = u32::try_from(&value).ok()?;
        if delta == 0.0 {
            return Some(false);
        }
        let target = (current as f32 + delta * 100.).round().clamp(0., 100.) as i32;
        if target == current as i32 {
            return Some(false);
        }
        let methods = first(
            &service,
            "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE",
        )?;
        let mut path = VARIANT::default();
        methods
            .Get(w!("__RELPATH"), 0, &mut path, None, None)
            .ok()?;
        let mut class = None;
        service
            .GetObject(
                &"WmiMonitorBrightnessMethods".into(),
                Default::default(),
                None,
                Some(&mut class),
                None,
            )
            .ok()?;
        let mut signature = None;
        class?
            .GetMethod(
                w!("WmiSetBrightness"),
                0,
                &mut signature,
                std::ptr::null_mut(),
            )
            .ok()?;
        let args = signature?.SpawnInstance(0).ok()?;
        args.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0).ok()?;
        args.Put(w!("Brightness"), 0, &VARIANT::from(target as u8), 0)
            .ok()?;
        let mut result = None;
        service
            .ExecMethod(
                &BSTR::try_from(&path).ok()?,
                &"WmiSetBrightness".into(),
                Default::default(),
                None,
                &args,
                Some(&mut result),
                None,
            )
            .ok()?;
        // Some backlight providers implement this as a void method. A successful
        // call without output must not trigger a second adjustment through DDC.
        if let Some(output) = result {
            let mut code = VARIANT::default();
            if output
                .Get(w!("ReturnValue"), 0, &mut code, None, None)
                .is_ok()
            {
                return Some(u32::try_from(&code).is_ok_and(|value| value == 0));
            }
        }
        Some(true)
    }
}

#[test]
#[ignore = "interactive panel check with external level verification and restoration"]
fn backlight_step() {
    assert_eq!(adjust(-0.02), Some(true));
}
