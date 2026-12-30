//! Decode the single-finger input layer using each touchpad's HID descriptor.
use noctyl_core::{ContactPhase, TouchContact, TouchFrame};
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::Input::{GetRawInputDeviceInfoW, RIDI_PREPARSEDDATA};

pub enum Report {
    Frame(TouchFrame),
    Cancel,
}

pub struct Touchpad {
    descriptor: Vec<usize>,
    caps: Vec<HIDP_VALUE_CAPS>,
    button_slots: usize,
}

fn contains_usage(cap: &HIDP_VALUE_CAPS, page: u16, usage: u16) -> bool {
    cap.UsagePage == page
        && unsafe {
            if cap.IsRange {
                (cap.Anonymous.Range.UsageMin..=cap.Anonymous.Range.UsageMax).contains(&usage)
            } else {
                cap.Anonymous.NotRange.Usage == usage
            }
        }
}

impl Touchpad {
    pub fn load(handle: HANDLE) -> Option<Self> {
        unsafe {
            let mut size = 0;
            if GetRawInputDeviceInfoW(Some(handle), RIDI_PREPARSEDDATA, None, &mut size) != 0
                || size == 0
                || size > 1024 * 1024
            {
                return None;
            }
            let mut descriptor = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
            let copied = GetRawInputDeviceInfoW(
                Some(handle),
                RIDI_PREPARSEDDATA,
                Some(descriptor.as_mut_ptr().cast()),
                &mut size,
            );
            if copied == u32::MAX || copied != size {
                return None;
            }
            let data = PHIDP_PREPARSED_DATA(descriptor.as_ptr() as isize);
            let mut info = HIDP_CAPS::default();
            if HidP_GetCaps(data, &mut info).is_err() || info.UsagePage != 0x0d || info.Usage != 5 {
                return None;
            }
            let mut n = info.NumberInputValueCaps;
            let mut caps = vec![HIDP_VALUE_CAPS::default(); n as usize];
            if n == 0 || HidP_GetValueCaps(HidP_Input, caps.as_mut_ptr(), &mut n, data).is_err() {
                return None;
            }
            caps.truncate(n as usize);
            let button_slots = HidP_MaxUsageListLength(HidP_Input, Some(0x0d), data) as usize;
            Some(Self {
                descriptor,
                caps,
                button_slots,
            })
        }
    }

    pub fn decode(&self, report: &mut [u8], time: u64) -> Option<Report> {
        let data = PHIDP_PREPARSED_DATA(self.descriptor.as_ptr() as isize);
        let value = |page, link, usage| {
            let mut v = 0;
            unsafe { HidP_GetUsageValue(HidP_Input, page, link, usage, &mut v, data, report) }
                .is_ok()
                .then_some(v)
        };
        let count = value(0x0d, None, 0x54)?;
        let mut frame = TouchFrame::new(time);
        frame.scan_time = value(0x0d, None, 0x56);
        if count == 0 {
            return Some(Report::Frame(frame));
        }
        // Cancel immediately, including the first report of a hybrid multi-contact frame.
        if count > 1 {
            return Some(Report::Cancel);
        }
        let axis = |usage, link: Option<u16>| {
            self.caps.iter().find(|c| {
                (c.ReportID == 0 || report.first() == Some(&c.ReportID))
                    && link.is_none_or(|n| n == c.LinkCollection)
                    && contains_usage(c, 1, usage)
            })
        };
        let x_cap = axis(0x30, None)?;
        let link = Some(x_cap.LinkCollection);
        let normalize = |usage, cap: &HIDP_VALUE_CAPS| {
            let v = value(1, link, usage)?;
            let range = f64::from(cap.LogicalMax) - f64::from(cap.LogicalMin);
            (range > 0.0)
                .then(|| ((f64::from(v) - f64::from(cap.LogicalMin)) / range).clamp(0., 1.) as f32)
        };
        let x = normalize(0x30, x_cap)?;
        let y = normalize(0x31, axis(0x31, link)?)?;
        let id = value(0x0d, link, 0x51)?;
        let mut buttons = vec![0u16; self.button_slots];
        let mut n = buttons.len() as u32;
        if unsafe {
            HidP_GetUsages(
                HidP_Input,
                0x0d,
                link,
                buttons.as_mut_ptr(),
                &mut n,
                data,
                report,
            )
        }
        .is_err()
        {
            return None;
        }
        buttons.truncate(n as usize);
        if !buttons.contains(&0x47) {
            return Some(Report::Cancel);
        }
        let tip = buttons.contains(&0x42);
        frame.contacts.push(TouchContact {
            id,
            x,
            y,
            tip,
            confidence: true,
            width: None,
            height: None,
            phase: if tip {
                ContactPhase::Down
            } else {
                ContactPhase::Up
            },
        });
        Some(Report::Frame(frame))
    }
}
