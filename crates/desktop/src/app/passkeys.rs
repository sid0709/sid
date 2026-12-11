//! Whether this build can offer the passkeys of iCloud Keychain. Chromium does so by itself when the
//! app is signed with Apple's browser passkey entitlement (`docs/passkeys.md`); this reads the same
//! thing, only to say in Settings which passkeys a site can use.

/// Whether the app's signature carries the browser passkey entitlement (macOS).
pub(crate) fn icloud_keychain() -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::sync::OnceLock;
        static HELD: OnceLock<bool> = OnceLock::new();
        *HELD.get_or_init(macos::holds_entitlement)
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{CStr, c_char, c_void};

    type CFTypeRef = *const c_void;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecTaskCreateFromSelf(allocator: CFTypeRef) -> CFTypeRef;
        fn SecTaskCopyValueForEntitlement(
            task: CFTypeRef,
            entitlement: CFTypeRef,
            error: *mut CFTypeRef,
        ) -> CFTypeRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(
            allocator: CFTypeRef,
            text: *const c_char,
            encoding: u32,
        ) -> CFTypeRef;
        fn CFRelease(value: CFTypeRef);
    }

    /// `kCFStringEncodingUTF8`.
    const UTF8: u32 = 0x0800_0100;
    /// What Chromium looks for (`device/fido/mac/icloud_keychain_sys.mm`).
    const PASSKEY: &CStr = c"com.apple.developer.web-browser.public-key-credential";

    pub(super) fn holds_entitlement() -> bool {
        // SAFETY: Core Foundation objects made and released here; a null answer is no entitlement.
        unsafe {
            let task = SecTaskCreateFromSelf(std::ptr::null());
            if task.is_null() {
                return false;
            }
            let name = CFStringCreateWithCString(std::ptr::null(), PASSKEY.as_ptr(), UTF8);
            let value = if name.is_null() {
                std::ptr::null()
            } else {
                SecTaskCopyValueForEntitlement(task, name, std::ptr::null_mut())
            };
            let held = !value.is_null();
            for made in [value, name, task] {
                if !made.is_null() {
                    CFRelease(made);
                }
            }
            held
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn a_build_signed_without_the_entitlement_does_not_hold_it() {
            // Test programs are never signed with Apple's browser passkey entitlement.
            assert!(!super::holds_entitlement());
        }
    }
}
