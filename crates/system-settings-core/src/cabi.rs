//! C ABI for other languages / dendritic `dlopen`.
//! Wallpaper symbols match macos-wallpaper-daemon-rse `wallpaperkit.h`.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::ptr;

use crate::appearance::{self, Theme};
use crate::catalog;
use crate::sip;
use crate::wallpaper;

const CATALOG_OK: c_int = 0;
const CATALOG_BUFFER_TOO_SMALL: c_int = 1;
const CATALOG_INVALID_ARGUMENT: c_int = 2;
const CATALOG_INDEX_OUT_OF_RANGE: c_int = 3;
const ENUM_OK: c_int = 0;
const ENUM_BUFFER_TOO_SMALL: c_int = 1;
const ENUM_INVALID_ARGUMENT: c_int = 2;
const ENUM_INDEX_OUT_OF_RANGE: c_int = 3;
const ENUM_UNSUPPORTED_FIELD: c_int = 4;

const ERROR_NONE: u32 = 0;
const ERROR_INVALID_ARGUMENT: u32 = 1;
const ERROR_UNSUPPORTED: u32 = 2;
const ERROR_READ_ONLY: u32 = 3;
const ERROR_OPERATION_FAILED: u32 = 4;
const ERROR_BUFFER_TOO_SMALL: u32 = 5;
const APPEARANCE_ENUM_THEME: u32 = 0;
const APPEARANCE_ENUM_ACCENT: u32 = 1;

/// Caller-buffer option descriptor for stable v1 Appearance enum metadata.
#[repr(C)]
pub struct Ss2AppearanceEnumOptionV1 {
    struct_size: usize,
    field: u32,
    value: u32,
    token_required: usize,
    token: *mut c_char,
    token_capacity: usize,
}

/// Caller-buffer layout for the stable v1 catalog enumerator.
#[repr(C)]
pub struct Ss2CatalogDescriptorV1 {
    struct_size: usize,
    access: u32,
    flags: u32,
    section_required: usize,
    subsection_required: usize,
    key_required: usize,
    label_required: usize,
    section: *mut c_char,
    section_capacity: usize,
    subsection: *mut c_char,
    subsection_capacity: usize,
    key: *mut c_char,
    key_capacity: usize,
    label: *mut c_char,
    label_capacity: usize,
}

#[no_mangle]
pub extern "C" fn ss2_catalog_count_v1() -> usize {
    catalog::sidebar_item_count()
}

/// Copies one descriptor from the same cached registry used by `ss2 catalog`.
#[no_mangle]
pub extern "C" fn ss2_catalog_item_v1(
    index: usize,
    output: *mut Ss2CatalogDescriptorV1,
) -> c_int {
    if output.is_null() {
        return CATALOG_INVALID_ARGUMENT;
    }
    let output = unsafe { &mut *output };
    if output.struct_size < std::mem::size_of::<Ss2CatalogDescriptorV1>() {
        return CATALOG_INVALID_ARGUMENT;
    }
    let Some(item) = catalog::sidebar_item_at(index) else {
        return CATALOG_INDEX_OUT_OF_RANGE;
    };

    output.access = match item.access {
        catalog::Access::Get => 0,
        catalog::Access::Set => 1,
    };
    output.flags = if item.sensitive { 1 } else { 0 };
    output.section_required = item.section.len() + 1;
    output.subsection_required = item.subsection.len() + 1;
    output.key_required = item.key.len() + 1;
    output.label_required = item.label.len() + 1;

    let buffers = [
        (item.section.as_bytes(), output.section, output.section_capacity),
        (
            item.subsection.as_bytes(),
            output.subsection,
            output.subsection_capacity,
        ),
        (item.key.as_bytes(), output.key, output.key_capacity),
        (item.label.as_bytes(), output.label, output.label_capacity),
    ];
    if buffers.iter().any(|(_, buffer, capacity)| {
        (*buffer).is_null() && *capacity != 0
    }) {
        return CATALOG_INVALID_ARGUMENT;
    }
    if buffers
        .iter()
        .any(|(text, _, capacity)| text.len() + 1 > *capacity)
    {
        return CATALOG_BUFFER_TOO_SMALL;
    }
    for (text, buffer, _) in buffers {
        unsafe {
            ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), text.len());
            *buffer.add(text.len()) = 0;
        }
    }
    CATALOG_OK
}

thread_local! {
    // The legacy pointer API is borrowed until the next error update on this
    // same thread. Thread-local ownership prevents unrelated callers from
    // invalidating it while preserving the original symbols and signature.
    static LAST_ERROR: RefCell<Option<CString>> = RefCell::new(None);
    static LAST_ERROR_CODE: Cell<u32> = const { Cell::new(ERROR_NONE) };
}

#[cfg(test)]
fn set_err(msg: impl std::fmt::Display) {
    set_err_code(ERROR_OPERATION_FAILED, msg);
}

fn set_err_code(code: u32, msg: impl std::fmt::Display) {
    let message = msg.to_string().replace('\0', "�");
    LAST_ERROR.with(|slot| *slot.borrow_mut() = CString::new(message).ok());
    LAST_ERROR_CODE.with(|slot| slot.set(code));
}

fn set_backend_err(error: crate::Error) {
    let code = match &error {
        crate::Error::Unsupported(_) => ERROR_UNSUPPORTED,
        _ => ERROR_OPERATION_FAILED,
    };
    set_err_code(code, error);
}

fn ok() -> c_int {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = None);
    LAST_ERROR_CODE.with(|slot| slot.set(ERROR_NONE));
    0
}

/// Stable coarse category stored with the calling thread's last error state.
#[no_mangle]
pub extern "C" fn ss2_last_error_code_v1() -> u32 {
    LAST_ERROR_CODE.with(Cell::get)
}

fn theme_wire_value(theme: Theme) -> u32 {
    theme.wire_value()
}

fn accent_wire_value(accent: appearance::AccentColor) -> u32 {
    accent.wire_value()
}

fn appearance_enum_option_count(field: u32) -> usize {
    match field {
        APPEARANCE_ENUM_THEME => Theme::options().len(),
        APPEARANCE_ENUM_ACCENT => appearance::AccentColor::options().len(),
        _ => 0,
    }
}

/// Number of stable public options for an Appearance enum field (0 if unknown).
#[no_mangle]
pub extern "C" fn ss2_appearance_enum_option_count_v1(field: u32) -> usize {
    appearance_enum_option_count(field)
}

/// Copies one public token and stable wire value from an Appearance enum.
#[no_mangle]
pub extern "C" fn ss2_appearance_enum_option_v1(
    field: u32,
    index: usize,
    output: *mut Ss2AppearanceEnumOptionV1,
) -> c_int {
    if output.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null Appearance enum option output");
        return ENUM_INVALID_ARGUMENT;
    }
    let output = unsafe { &mut *output };
    if output.struct_size < std::mem::size_of::<Ss2AppearanceEnumOptionV1>()
        || (output.token.is_null() && output.token_capacity != 0)
    {
        set_err_code(ERROR_INVALID_ARGUMENT, "invalid Appearance enum option descriptor");
        return ENUM_INVALID_ARGUMENT;
    }

    let option = match field {
        APPEARANCE_ENUM_THEME => Theme::options()
            .get(index)
            .map(|value| (value.wire_value(), value.as_str())),
        APPEARANCE_ENUM_ACCENT => appearance::AccentColor::options()
            .get(index)
            .map(|value| (value.wire_value(), value.as_str())),
        _ => {
            set_err_code(ERROR_UNSUPPORTED, "unsupported Appearance enum field");
            return ENUM_UNSUPPORTED_FIELD;
        }
    };
    let Some((value, token)) = option else {
        set_err_code(ERROR_UNSUPPORTED, "Appearance enum option index out of range");
        return ENUM_INDEX_OUT_OF_RANGE;
    };

    output.field = field;
    output.value = value;
    output.token_required = token.len() + 1;
    if output.token_capacity < output.token_required {
        set_err_code(ERROR_BUFFER_TOO_SMALL, "Appearance enum option token buffer too small");
        return ENUM_BUFFER_TOO_SMALL;
    }
    unsafe {
        ptr::copy_nonoverlapping(token.as_ptr(), output.token.cast::<u8>(), token.len());
        *output.token.add(token.len()) = 0;
    }
    ok();
    ENUM_OK
}

/// Reads one typed Appearance enum from the shared Rust Appearance snapshot.
#[no_mangle]
pub extern "C" fn ss2_appearance_get_enum_v1(field: u32, out_value: *mut u32) -> c_int {
    if out_value.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null appearance enum output");
        return 1;
    }
    if field != APPEARANCE_ENUM_THEME && field != APPEARANCE_ENUM_ACCENT {
        set_err_code(ERROR_UNSUPPORTED, "unsupported Appearance enum field");
        return 1;
    }
    match appearance::get() {
        Ok(value) => {
            let encoded = if field == APPEARANCE_ENUM_THEME {
                theme_wire_value(value.theme)
            } else {
                accent_wire_value(value.accent)
            };
            unsafe { *out_value = encoded };
            ok()
        }
        Err(error) => {
            set_backend_err(error);
            1
        }
    }
}

/// Compatibility wrapper for the typed theme field in `ss2_appearance_get_enum_v1`.
#[no_mangle]
pub extern "C" fn ss2_appearance_get_theme_v1(out_theme: *mut u32) -> c_int {
    ss2_appearance_get_enum_v1(APPEARANCE_ENUM_THEME, out_theme)
}

/// Compatibility wrapper for the typed accent field in `ss2_appearance_get_enum_v1`.
#[no_mangle]
pub extern "C" fn ss2_appearance_get_accent_v1(out_accent: *mut u32) -> c_int {
    ss2_appearance_get_enum_v1(APPEARANCE_ENUM_ACCENT, out_accent)
}

#[no_mangle]
pub extern "C" fn ss2_last_error() -> *const c_char {
    LAST_ERROR.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|message| message.as_ptr())
            .unwrap_or(ptr::null())
    })
}

/// Copies the calling thread's last error into caller-owned memory.
///
/// `required` is mandatory and receives the required byte count including NUL.
/// Returns 0 after copying, 1 when the buffer is too small (including a null,
/// zero-capacity size query), or 2 for an invalid `required` pointer or a null
/// output pointer with nonzero capacity. A too-small buffer is left untouched.
#[no_mangle]
pub extern "C" fn ss2_last_error_copy_v1(
    out: *mut c_char,
    out_len: usize,
    required: *mut usize,
) -> c_int {
    if required.is_null() || (out.is_null() && out_len != 0) {
        return 2;
    }
    LAST_ERROR.with(|slot| {
        let stored = slot.borrow();
        let bytes: &[u8] = stored
            .as_ref()
            .map(|message| message.as_bytes_with_nul())
            .unwrap_or(b"\0");
        unsafe { *required = bytes.len() };
        if out_len < bytes.len() {
            return 1;
        }
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast::<u8>(), bytes.len()) };
        0
    })
}

#[no_mangle]
pub extern "C" fn wallpaperkit_last_error() -> *const c_char {
    ss2_last_error()
}

#[no_mangle]
pub extern "C" fn ss2_sip_is_disabled() -> c_int {
    i32::from(sip::sip_status().disabled)
}

#[no_mangle]
pub extern "C" fn ss2_appearance_set_theme(theme: *const c_char) -> c_int {
    if theme.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null theme");
        return 1;
    }
    let s = unsafe { CStr::from_ptr(theme) }.to_string_lossy();
    let t = match s.as_ref() {
        "dark" => Theme::Dark,
        "auto" => Theme::Auto,
        "light" => Theme::Light,
        _ => {
            set_err_code(ERROR_INVALID_ARGUMENT, "theme must be light|dark|auto");
            return 1;
        }
    };
    match appearance::set_theme(t) {
        Ok(()) => ok(),
        Err(e) => {
            set_backend_err(e);
            1
        }
    }
}

/// Same store System Settings commits. `page`/`key` match `ss2 set` / catalog.
#[no_mangle]
pub extern "C" fn ss2_apply(
    page: *const c_char,
    key: *const c_char,
    value: *const c_char,
) -> c_int {
    if page.is_null() || key.is_null() || value.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null ss2_apply arg");
        return 1;
    }
    let page = unsafe { CStr::from_ptr(page) }.to_string_lossy();
    let key = unsafe { CStr::from_ptr(key) }.to_string_lossy();
    let value = unsafe { CStr::from_ptr(value) }.to_string_lossy();
    if let Some(item) = catalog::find(&page, &key) {
        if item.access == catalog::Access::Get {
            set_err_code(ERROR_READ_ONLY, format!("{page}/{key} is GET"));
            return 1;
        }
    } else if !catalog::known_section(&page) {
        set_err_code(ERROR_UNSUPPORTED, "unknown ss2_apply page");
        return 1;
    }
    match catalog::apply(&page, &key, &value) {
        Ok(()) => ok(),
        Err(e) => {
            set_backend_err(e);
            1
        }
    }
}

fn write_cstring(out: *mut c_char, out_len: usize, body: &str) -> c_int {
    if out.is_null() || out_len == 0 {
        set_err_code(ERROR_INVALID_ARGUMENT, "null ss2_get buffer");
        return 1;
    }
    let cstr = match CString::new(body) {
        Ok(value) => value,
        Err(_) => {
            set_err_code(ERROR_OPERATION_FAILED, "get value has NUL");
            return 1;
        }
    };
    let bytes = cstr.as_bytes_with_nul();
    if bytes.len() > out_len {
        set_err_code(ERROR_BUFFER_TOO_SMALL, "ss2_get buffer too small");
        return 1;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast::<u8>(), bytes.len());
    }
    ok()
}

/// Same tokens as `ss2 get <page> [key]`. `key` may be null for every pair.
#[no_mangle]
pub extern "C" fn ss2_get(
    page: *const c_char,
    key: *const c_char,
    out: *mut c_char,
    out_len: usize,
) -> c_int {
    if page.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null ss2_get page");
        return 1;
    }
    let page = unsafe { CStr::from_ptr(page) }.to_string_lossy();
    let key = if key.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(key) }.to_string_lossy().into_owned())
    };
    let body = if let Some(key) = key.as_deref() {
        match catalog::get_field(&page, key) {
            Ok(value) => format!("{key}={value}"),
            Err(e) => {
                set_backend_err(e);
                return 1;
            }
        }
    } else {
        match catalog::get_pairs(&page) {
            Ok(pairs) => pairs
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
            Err(e) => {
                set_backend_err(e);
                return 1;
            }
        }
    };
    write_cstring(out, out_len, &body)
}

/// `scale`: fill|crop|fit|stretch|center. `also_idle` non-zero copies into Idle.
#[no_mangle]
pub extern "C" fn wallpaperkit_apply_all_spaces(
    path: *const c_char,
    scale: *const c_char,
    also_idle: c_int,
) -> c_int {
    if path.is_null() {
        set_err_code(ERROR_INVALID_ARGUMENT, "null path");
        return 1;
    }
    let path = unsafe { CStr::from_ptr(path) }
        .to_string_lossy()
        .into_owned();
    let scale = if scale.is_null() {
        "crop".to_string()
    } else {
        unsafe { CStr::from_ptr(scale) }
            .to_string_lossy()
            .into_owned()
    };
    match wallpaper::apply_all_spaces(Path::new(&path), &scale, also_idle != 0) {
        Ok(()) => ok(),
        Err(e) => {
            set_backend_err(e);
            1
        }
    }
}

#[no_mangle]
pub extern "C" fn ss2_wallpaper_apply_all_spaces(
    path: *const c_char,
    scale: *const c_char,
    also_idle: c_int,
) -> c_int {
    wallpaperkit_apply_all_spaces(path, scale, also_idle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn cstr(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    #[test]
    fn last_error_code_v1_is_typed_and_clears_on_success() {
        assert_eq!(ss2_last_error_code_v1(), ERROR_NONE);
        set_err_code(ERROR_INVALID_ARGUMENT, "mock invalid argument");
        assert_eq!(ss2_last_error_code_v1(), ERROR_INVALID_ARGUMENT);
        set_backend_err(crate::Error::Unsupported("mock feature"));
        assert_eq!(ss2_last_error_code_v1(), ERROR_UNSUPPORTED);
        set_err_code(ERROR_READ_ONLY, "mock read-only field");
        assert_eq!(ss2_last_error_code_v1(), ERROR_READ_ONLY);
        set_err_code(ERROR_BUFFER_TOO_SMALL, "mock small buffer");
        assert_eq!(ss2_last_error_code_v1(), ERROR_BUFFER_TOO_SMALL);
        ok();
        assert_eq!(ss2_last_error_code_v1(), ERROR_NONE);
    }

    #[test]
    fn appearance_theme_v1_uses_stable_enum_values() {
        assert_eq!(theme_wire_value(Theme::Light), 0);
        assert_eq!(theme_wire_value(Theme::Dark), 1);
        assert_eq!(theme_wire_value(Theme::Auto), 2);
    }

    #[test]
    fn appearance_accent_v1_uses_stable_enum_values() {
        use appearance::AccentColor::*;
        let values = [
            (Multicolor, 0),
            (Blue, 1),
            (Purple, 2),
            (Pink, 3),
            (Red, 4),
            (Orange, 5),
            (Yellow, 6),
            (Green, 7),
            (Graphite, 8),
        ];
        for (accent, expected) in values {
            assert_eq!(accent_wire_value(accent), expected);
        }
    }

    #[test]
    fn appearance_enum_v1_field_ids_are_stable_and_reject_unknown_fields() {
        assert_eq!(APPEARANCE_ENUM_THEME, 0);
        assert_eq!(APPEARANCE_ENUM_ACCENT, 1);
        let mut value = 42;
        assert_eq!(ss2_appearance_get_enum_v1(99, &mut value), 1);
        assert_eq!(ss2_last_error_code_v1(), ERROR_UNSUPPORTED);
        assert_eq!(value, 42);
    }

    #[test]
    fn appearance_enum_options_v1_match_public_tokens_and_fail_closed() {
        let expected = [
            (APPEARANCE_ENUM_THEME, vec!["light", "dark", "auto"]),
            (
                APPEARANCE_ENUM_ACCENT,
                vec![
                    "multicolor", "blue", "purple", "pink", "red", "orange", "yellow",
                    "green", "graphite",
                ],
            ),
        ];
        for (field, tokens) in expected {
            assert_eq!(ss2_appearance_enum_option_count_v1(field), tokens.len());
            for (index, expected_token) in tokens.iter().enumerate() {
                let mut token = [b'!' as c_char; 16];
                let mut option = Ss2AppearanceEnumOptionV1 {
                    struct_size: std::mem::size_of::<Ss2AppearanceEnumOptionV1>(),
                    field: u32::MAX,
                    value: u32::MAX,
                    token_required: 0,
                    token: token.as_mut_ptr(),
                    token_capacity: token.len(),
                };
                assert_eq!(ss2_appearance_enum_option_v1(field, index, &mut option), ENUM_OK);
                assert_eq!(option.field, field);
                assert_eq!(option.value, index as u32);
                assert_eq!(option.token_required, expected_token.len() + 1);
                assert_eq!(unsafe { CStr::from_ptr(token.as_ptr()) }.to_str().unwrap(), *expected_token);
            }
        }

        let mut short = [b'!' as c_char; 1];
        let mut option = Ss2AppearanceEnumOptionV1 {
            struct_size: std::mem::size_of::<Ss2AppearanceEnumOptionV1>(),
            field: 99,
            value: 99,
            token_required: 0,
            token: short.as_mut_ptr(),
            token_capacity: short.len(),
        };
        assert_eq!(
            ss2_appearance_enum_option_v1(APPEARANCE_ENUM_THEME, 0, &mut option),
            ENUM_BUFFER_TOO_SMALL
        );
        assert_eq!(short, [b'!' as c_char; 1]);
        assert_eq!(option.token_required, "light".len() + 1);
        assert_eq!(
            ss2_appearance_enum_option_v1(APPEARANCE_ENUM_THEME, 3, &mut option),
            ENUM_INDEX_OUT_OF_RANGE
        );
        assert_eq!(
            ss2_appearance_enum_option_v1(99, 0, &mut option),
            ENUM_UNSUPPORTED_FIELD
        );
        assert_eq!(ss2_appearance_enum_option_count_v1(99), 0);
    }

    #[test]
    fn last_error_copy_v1_reports_size_and_copies_without_partial_output() {
        set_err("mock failure");
        assert_eq!(ss2_last_error_code_v1(), ERROR_OPERATION_FAILED);
        let mut required = 0;
        assert_eq!(ss2_last_error_copy_v1(ptr::null_mut(), 0, &mut required), 1);
        assert_eq!(required, "mock failure".len() + 1);

        let mut short = [b'!' as c_char; 4];
        assert_eq!(
            ss2_last_error_copy_v1(short.as_mut_ptr(), short.len(), &mut required),
            1
        );
        assert_eq!(short, [b'!' as c_char; 4]);

        let mut full = [0 as c_char; 32];
        assert_eq!(
            ss2_last_error_copy_v1(full.as_mut_ptr(), full.len(), &mut required),
            0
        );
        assert_eq!(
            unsafe { CStr::from_ptr(full.as_ptr()) }.to_bytes(),
            b"mock failure"
        );
    }

    #[test]
    fn last_error_isolated_between_concurrent_callers() {
        use std::sync::{Arc, Barrier};

        let callers = 8;
        let barrier = Arc::new(Barrier::new(callers));
        let threads: Vec<_> = (0..callers)
            .map(|index| {
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let message = format!("mock error {index}");
                    let code = if index % 2 == 0 {
                        ERROR_INVALID_ARGUMENT
                    } else {
                        ERROR_UNSUPPORTED
                    };
                    set_err_code(code, &message);
                    barrier.wait();
                    assert_eq!(ss2_last_error_code_v1(), code);
                    let mut buffer = [0 as c_char; 64];
                    let mut required = 0;
                    assert_eq!(
                        ss2_last_error_copy_v1(buffer.as_mut_ptr(), buffer.len(), &mut required),
                        0
                    );
                    assert_eq!(
                        unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_bytes(),
                        message.as_bytes()
                    );
                    assert_eq!(required, message.len() + 1);
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }

    #[test]
    fn legacy_error_pointer_is_not_invalidated_by_another_thread() {
        set_err("caller-owned error");
        let pointer = ss2_last_error();
        std::thread::spawn(|| set_err("other caller error"))
            .join()
            .unwrap();
        assert_eq!(
            unsafe { CStr::from_ptr(pointer) }.to_bytes(),
            b"caller-owned error"
        );
    }

    #[test]
    fn catalog_descriptor_v1_uses_typed_flags_and_all_or_nothing_buffers() {
        let items = catalog::all_in_sidebar_order();
        let index = items
            .iter()
            .position(|item| item.section == "general" && item.key == "serial")
            .expect("General serial catalog item");
        let mut descriptor = Ss2CatalogDescriptorV1 {
            struct_size: std::mem::size_of::<Ss2CatalogDescriptorV1>(),
            access: u32::MAX,
            flags: 0,
            section_required: 0,
            subsection_required: 0,
            key_required: 0,
            label_required: 0,
            section: ptr::null_mut(),
            section_capacity: 0,
            subsection: ptr::null_mut(),
            subsection_capacity: 0,
            key: ptr::null_mut(),
            key_capacity: 0,
            label: ptr::null_mut(),
            label_capacity: 0,
        };
        assert_eq!(ss2_catalog_item_v1(index, &mut descriptor), CATALOG_BUFFER_TOO_SMALL);
        assert_eq!(descriptor.access, 0);
        assert_eq!(descriptor.flags, 1);
        assert_eq!(descriptor.section_required, "general".len() + 1);
        assert_eq!(descriptor.subsection_required, "about".len() + 1);
        assert_eq!(descriptor.key_required, "serial".len() + 1);

        let mut section = [b'!' as c_char; 32];
        let mut subsection = [b'!' as c_char; 32];
        let mut key = [b'!' as c_char; 32];
        let mut label = [b'!' as c_char; 32];
        descriptor.section = section.as_mut_ptr();
        descriptor.section_capacity = 1;
        descriptor.subsection = subsection.as_mut_ptr();
        descriptor.subsection_capacity = subsection.len();
        descriptor.key = key.as_mut_ptr();
        descriptor.key_capacity = key.len();
        descriptor.label = label.as_mut_ptr();
        descriptor.label_capacity = label.len();
        assert_eq!(ss2_catalog_item_v1(index, &mut descriptor), CATALOG_BUFFER_TOO_SMALL);
        assert_eq!(section[0], b'!' as c_char);
        assert_eq!(subsection[0], b'!' as c_char);
        assert_eq!(key[0], b'!' as c_char);
        assert_eq!(label[0], b'!' as c_char);

        descriptor.section_capacity = section.len();
        assert_eq!(ss2_catalog_item_v1(index, &mut descriptor), CATALOG_OK);
        assert_eq!(unsafe { CStr::from_ptr(section.as_ptr()) }.to_bytes(), b"general");
        assert_eq!(unsafe { CStr::from_ptr(subsection.as_ptr()) }.to_bytes(), b"about");
        assert_eq!(unsafe { CStr::from_ptr(key.as_ptr()) }.to_bytes(), b"serial");
        assert_eq!(
            unsafe { CStr::from_ptr(label.as_ptr()) }.to_bytes(),
            b"Serial number"
        );
        assert_eq!(descriptor.flags & 1, 1);
        assert_eq!(ss2_catalog_item_v1(items.len(), &mut descriptor), CATALOG_INDEX_OUT_OF_RANGE);
    }

    #[test]
    fn apply_unknown_page_errors() {
        let page = cstr("not-a-pane");
        let key = cstr("x");
        let value = cstr("y");
        assert_ne!(
            ss2_apply(page.as_ptr(), key.as_ptr(), value.as_ptr()),
            0
        );
    }

    #[test]
    fn apply_get_only_discoverable_errors() {
        let page = cstr("airdrop-handoff");
        let key = cstr("discoverable");
        let value = cstr("everyone");
        assert_ne!(
            ss2_apply(page.as_ptr(), key.as_ptr(), value.as_ptr()),
            0
        );
    }

    #[test]
    fn apply_and_get_menu_bar_clock_date() {
        let page = cstr("menu-bar");
        let key = cstr("clock-show-date");
        let on = cstr("on");
        let off = cstr("off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), on.as_ptr()), 0);
        let mut buf = [0i8; 64];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(got, "clock-show-date=on");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), off.as_ptr()), 0);
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let restored = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(restored, "clock-show-date=off");
    }

    #[test]
    fn apply_and_get_handoff_restores_on() {
        let page = cstr("airdrop-handoff");
        let key = cstr("handoff");
        let on = cstr("on");
        let off = cstr("off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), off.as_ptr()), 0);
        let mut buf = [0i8; 32];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(got, "handoff=off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), on.as_ptr()), 0);
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let restored = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(restored, "handoff=on");
    }

    #[test]
    fn get_siri_and_sound_tokens() {
        let page = cstr("siri");
        let key = cstr("dictation-enabled");
        let mut buf = [0i8; 64];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            got == "dictation-enabled=on" || got == "dictation-enabled=off",
            "{got}"
        );
        let page = cstr("sound");
        let key = cstr("output-muted");
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let muted = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            muted == "output-muted=on" || muted == "output-muted=off",
            "{muted}"
        );
        let page = cstr("keyboard");
        let key = cstr("fn-state");
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let fn_state = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            fn_state == "fn-state=on" || fn_state == "fn-state=off",
            "{fn_state}"
        );
    }
}
