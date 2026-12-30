//! Notices when the keyboard is plugged in or unplugged while the window is open.
//!
//! It only asks Windows which HID interfaces are present: no device is opened and nothing is
//! sent to the keyboard.

use crate::protocol::{PID, VID};

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Arrived,
    Lost,
}

/// Turns successive lists of the keyboard's interfaces into events.
pub struct Watch {
    seen: Vec<String>,
    /// The list changed on the last look: the keyboard's interfaces appear one by one, so
    /// wait until two looks agree before trying to connect.
    settling: bool,
}

impl Watch {
    pub fn new(seen: Vec<String>) -> Self {
        Self { seen, settling: false }
    }

    pub fn present(&self) -> bool {
        !self.seen.is_empty()
    }

    pub fn update(&mut self, now: Vec<String>, connected: bool) -> Option<Event> {
        let changed = now != self.seen;
        let was_present = self.present();
        self.seen = now;
        if !self.present() {
            self.settling = false;
            return (was_present || connected).then_some(Event::Lost);
        }
        let settled = self.settling && !changed;
        self.settling = changed;
        (settled && !connected).then_some(Event::Arrived)
    }
}

/// Interface paths of the keyboards in a list as returned by Windows: zero-terminated UTF-16
/// strings, one after another.
fn keyboard_paths(list: &[u16]) -> Vec<String> {
    let id = format!("vid_{VID:04x}&pid_{PID:04x}");
    let mut paths: Vec<String> = list
        .split(|c| *c == 0)
        .map(|s| String::from_utf16_lossy(s).to_ascii_lowercase())
        .filter(|p| p.contains(&id))
        .collect();
    paths.sort();
    paths
}

/// The keyboard's HID interfaces present right now, or `None` if they cannot be listed.
#[cfg(windows)]
pub fn interfaces() -> Option<Vec<String>> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        CR_SUCCESS,
    };
    // GUID_DEVINTERFACE_HID
    let hid = windows_sys::core::GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);
    let mut len = 0;
    // SAFETY: the pointers are valid for the calls, and `len` is the size of `buf`.
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut len, &hid, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
            != CR_SUCCESS
        {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        // Fails if a device was added in between; the next look gets it.
        (CM_Get_Device_Interface_ListW(&hid, std::ptr::null(), buf.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
            == CR_SUCCESS)
            .then(|| keyboard_paths(&buf))
    }
}

#[cfg(not(windows))]
pub fn interfaces() -> Option<Vec<String>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn finds_the_keyboard_among_other_devices() {
        let text = "\\\\?\\HID#VID_258A&PID_0049&MI_01&Col06#b\0\\\\?\\HID#VID_046D&PID_C08B#x\0\
                    \\\\?\\hid#vid_258a&pid_0049&mi_01&col05#a\0\0";
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let found = keyboard_paths(&utf16);
        assert_eq!(found.len(), 2);
        assert!(found[0].contains("col05") && found[1].contains("col06"));
        assert!(keyboard_paths(&[0, 0]).is_empty());
    }

    #[test]
    fn unplugging_and_plugging_in() {
        let mut w = Watch::new(list(&["a", "b"]));
        assert_eq!(w.update(list(&["a", "b"]), true), None);
        assert_eq!(w.update(vec![], true), Some(Event::Lost));
        assert_eq!(w.update(vec![], false), None);
        // Interfaces appear one by one: one event, when the list stops changing.
        assert_eq!(w.update(list(&["a"]), false), None);
        assert_eq!(w.update(list(&["a", "b"]), false), None);
        assert_eq!(w.update(list(&["a", "b"]), false), Some(Event::Arrived));
        // If connecting failed, it is not tried again every second.
        assert_eq!(w.update(list(&["a", "b"]), false), None);
    }

    #[test]
    fn a_connection_made_by_hand_is_left_alone() {
        let mut w = Watch::new(vec![]);
        assert_eq!(w.update(list(&["a"]), false), None);
        assert_eq!(w.update(list(&["a"]), true), None);
        assert_eq!(w.update(list(&["a"]), true), None);
    }
}
