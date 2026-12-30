//! Pure Rust parser for Windows Precision Touchpad (PTP) HID reports.
//!
//! PTP devices use several report layouts depending on vendor/firmware.
//! Layouts are selected by exact payload stride where possible and validated
//! against the declared contact count, so malformed or unrelated HID packets
//! are ignored safely.

use noctyl_core::input::{ContactPhase, TouchContact, TouchFrame};

#[derive(Debug, Clone, Copy)]
pub struct HidGeometry {
    pub logical_max_x: u32,
    pub logical_max_y: u32,
}

impl Default for HidGeometry {
    fn default() -> Self {
        Self {
            logical_max_x: 65_535,
            logical_max_y: 65_535,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    A,
    B,
    C,
}

impl Layout {
    fn stride(self) -> usize {
        match self {
            Layout::A => 8,
            Layout::B => 10,
            Layout::C => 6,
        }
    }
}

/// Parse a raw HID input report into a normalized `TouchFrame`.
///
/// Coordinates are normalized to `[0.0, 1.0]` using `geometry`.
pub fn parse_ptp_report(data: &[u8], t_ms: u64, geometry: HidGeometry) -> Result<TouchFrame, ParseError> {
    if data.len() < 4 {
        return Err(ParseError);
    }

    // Common PTP layout:
    // [0] report id, [1] contact count, [2..4] scan time (LE), then contacts.
    let scan_time = u16::from_le_bytes([data[2], data[3]]) as u32;
    let contact_count = (data[1] & 0x0F) as usize;
    let body = &data[4..];

    let mut frame = TouchFrame::new(t_ms);
    frame.scan_time = Some(scan_time);

    if contact_count == 0 {
        // All fingers lifted: an empty frame lets the engine finalize strokes.
        return Ok(frame);
    }

    let layout = choose_layout(body.len(), contact_count)?;
    let stride = layout.stride();
    if body.len() < contact_count * stride {
        return Err(ParseError);
    }

    let mut contacts = Vec::with_capacity(contact_count);
    for i in 0..contact_count {
        let b = &body[i * stride..(i + 1) * stride];
        contacts.push(match layout {
            Layout::A => RawContact {
                id: b[1] as u32,
                x: u16::from_le_bytes([b[2], b[3]]),
                y: u16::from_le_bytes([b[4], b[5]]),
                flags: b[0],
                width: Some(b[6] as u16),
                height: Some(b[7] as u16),
            },
            Layout::B => RawContact {
                id: b[1] as u32,
                x: u16::from_le_bytes([b[2], b[3]]),
                y: u16::from_le_bytes([b[4], b[5]]),
                flags: b[0],
                width: Some(b[6] as u16),
                height: Some(b[7] as u16),
            },
            Layout::C => RawContact {
                id: (b[0] >> 4) as u32,
                x: u16::from_le_bytes([b[1], b[2]]),
                y: u16::from_le_bytes([b[3], b[4]]),
                flags: b[0],
                width: None,
                height: None,
            },
        });
    }

    let max_x = geometry.logical_max_x.max(1) as f32;
    let max_y = geometry.logical_max_y.max(1) as f32;
    frame.contacts = contacts
        .into_iter()
        .filter(|raw| raw.confidence())
        .map(|raw| {
            let x = (raw.x as f32 / max_x).clamp(0.0, 1.0);
            let y = (raw.y as f32 / max_y).clamp(0.0, 1.0);
            // The engine treats repeated Down reports for the same contact ID
            // as continuous movement and handles implicit Down on Move.
            let phase = if raw.up() {
                ContactPhase::Up
            } else {
                ContactPhase::Down
            };
            TouchContact {
                id: raw.id,
                x,
                y,
                phase,
                tip: raw.tip(),
                confidence: true,
                width: raw.width.map(|v| v as f32 / max_x),
                height: raw.height.map(|v| v as f32 / max_y),
            }
        })
        .collect();

    Ok(frame)
}

fn choose_layout(body_len: usize, count: usize) -> Result<Layout, ParseError> {
    for layout in [Layout::A, Layout::B, Layout::C] {
        if body_len == count * layout.stride() {
            return Ok(layout);
        }
    }
    // Fallback: accept a body with trailing padding, choosing the first
    // layout whose stride fits exactly once or more.
    for layout in [Layout::A, Layout::B, Layout::C] {
        if body_len >= count * layout.stride() {
            return Ok(layout);
        }
    }
    Err(ParseError)
}

#[derive(Debug, Clone, Copy)]
struct RawContact {
    id: u32,
    x: u16,
    y: u16,
    flags: u8,
    width: Option<u16>,
    height: Option<u16>,
}

impl RawContact {
    fn tip(self) -> bool {
        self.flags & 0x01 != 0
    }
    fn confidence(self) -> bool {
        self.flags & 0x02 != 0
    }
    fn up(self) -> bool {
        self.flags & 0x04 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_layout_a_single_contact() {
        // report id 1, 1 contact, scan time 0x1234, contact id 7, x=1000, y=2000
        let mut data = vec![0x01, 0x01, 0x34, 0x12];
        data.extend_from_slice(&[0x03, 0x07, 0xE8, 0x03, 0xD0, 0x07, 0x0A, 0x0A]);
        let frame = parse_ptp_report(&data, 42, HidGeometry::default()).unwrap();
        assert_eq!(frame.scan_time, Some(0x1234));
        assert_eq!(frame.contacts.len(), 1);
        assert_eq!(frame.contacts[0].id, 7);
        assert!((frame.contacts[0].x - 1000.0 / 65535.0).abs() < 1e-6);
        assert!((frame.contacts[0].y - 2000.0 / 65535.0).abs() < 1e-6);
        assert!(frame.contacts[0].tip);
        assert!(frame.contacts[0].confidence);
        assert_eq!(frame.contacts[0].phase, ContactPhase::Down);
    }

    #[test]
    fn parses_empty_frame_on_lift() {
        let frame = parse_ptp_report(&[0x01, 0x00, 0x00, 0x00], 99, HidGeometry::default()).unwrap();
        assert!(frame.contacts.is_empty());
        assert_eq!(frame.t_ms, 99);
    }

    #[test]
    fn parses_layout_b_and_rejects_low_confidence() {
        let mut data = vec![0x02, 0x01, 0x01, 0x00];
        data.extend_from_slice(&[0x01, 0x03, 0x10, 0x27, 0x20, 0x4E, 0x08, 0x08, 0x00, 0x00]);
        let frame = parse_ptp_report(&data, 7, HidGeometry::default()).unwrap();
        assert!(frame.contacts.is_empty()); // confidence bit not set
    }

    #[test]
    fn rejects_short_report() {
        assert!(parse_ptp_report(&[0x01, 0x01], 0, HidGeometry::default()).is_err());
    }
}
