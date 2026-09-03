//! SIP via `csr_get_active_config` (libSystem). Inject requires disabled.

use std::os::raw::c_int;

#[link(name = "System", kind = "dylib")]
extern "C" {
    fn csr_get_active_config(config: *mut u32) -> c_int;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SipStatus {
    pub config: u32,
    pub disabled: bool,
}

impl SipStatus {
    pub fn as_label(self) -> &'static str {
        if self.disabled {
            "off"
        } else {
            "on"
        }
    }
}

pub fn sip_status() -> SipStatus {
    let mut config = 0u32;
    let rc = unsafe { csr_get_active_config(&mut config) };
    // Non-zero config bits mean SIP restrictions are relaxed.
    // csrutil status "disabled" on this host reports a non-zero mask.
    let disabled = rc == 0 && config != 0;
    SipStatus { config, disabled }
}
