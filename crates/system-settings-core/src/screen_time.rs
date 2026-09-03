//! Screen Time pane — verified read-only state from ScreenTimeAgent's store.
//!
//! Screen Time writes are mediated by `com.apple.ScreenTimeAgent.settings`.
//! Direct database writes are intentionally not exposed.

use std::ffi::{CStr, CString, OsStr};
use std::os::raw::{c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::OnceLock;

use crate::{Error, Result};

const SQLITE_PATH: &CStr = c"/usr/lib/libsqlite3.dylib";
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_NOMUTEX: c_int = 0x0000_8000;
const SQLITE_ROW: c_int = 100;
const SQLITE_NULL: c_int = 5;

type OpenV2 = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type PrepareV2 = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    c_int,
    *mut *mut c_void,
    *mut *const c_char,
) -> c_int;
type Step = unsafe extern "C" fn(*mut c_void) -> c_int;
type ColumnType = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColumnInt64 = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type Finalize = unsafe extern "C" fn(*mut c_void) -> c_int;
type CloseV2 = unsafe extern "C" fn(*mut c_void) -> c_int;
type Errmsg = unsafe extern "C" fn(*mut c_void) -> *const c_char;

struct Api {
    open_v2: OpenV2,
    prepare_v2: PrepareV2,
    step: Step,
    column_type: ColumnType,
    column_int64: ColumnInt64,
    finalize: Finalize,
    close_v2: CloseV2,
    errmsg: Errmsg,
}

unsafe impl Send for Api {}
unsafe impl Sync for Api {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenTimeStatus {
    pub screen_time_enabled: bool,
    pub share_across_devices: bool,
    pub settings_locked: bool,
    pub management_enabled: bool,
    pub app_limit_count: i64,
    pub downtime_count: i64,
    pub always_allowed_count: i64,
    pub restriction_count: i64,
}

pub fn database_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("SS2_SCREEN_TIME_DB") {
        return Ok(PathBuf::from(path));
    }
    Ok(darwin_user_dir()?.join("com.apple.ScreenTimeAgent/Store/RMAdminStore-Local.sqlite"))
}

pub fn get() -> Result<ScreenTimeStatus> {
    let api = api()?;
    let path = CString::new(database_path()?.as_os_str().as_bytes())
        .map_err(|_| Error::Database("Screen Time database path contains NUL".into()))?;
    let mut database = ptr::null_mut();
    let result = unsafe {
        (api.open_v2)(
            path.as_ptr(),
            &mut database,
            SQLITE_OPEN_READONLY | SQLITE_OPEN_NOMUTEX,
            ptr::null(),
        )
    };
    if result != 0 {
        let message = sqlite_error(api, database, result);
        if !database.is_null() {
            unsafe { (api.close_v2)(database) };
        }
        return Err(Error::Database(message));
    }
    let database = Database { raw: database, api };
    let columns = database.query_status()?;
    let nested = database.query_nested_counts()?;
    Ok(status_from_columns(columns, nested))
}

fn status_from_columns(columns: [i64; 4], nested: [i64; 4]) -> ScreenTimeStatus {
    ScreenTimeStatus {
        screen_time_enabled: columns[0] != 0,
        share_across_devices: columns[1] != 0,
        settings_locked: columns[2] != 0,
        management_enabled: columns[3] != 0,
        app_limit_count: nested[0],
        downtime_count: nested[1],
        always_allowed_count: nested[2],
        restriction_count: nested[3],
    }
}

struct Database {
    raw: *mut c_void,
    api: &'static Api,
}

impl Database {
    fn query_status(&self) -> Result<[i64; 4]> {
        let sql = c"SELECT
            COALESCE((SELECT ZSCREENTIMEENABLED
                      FROM ZSCREENTIMESETTINGS ORDER BY Z_PK LIMIT 1), 0),
            COALESCE((SELECT ZCLOUDSYNCENABLED
                      FROM ZSCREENTIMESETTINGS ORDER BY Z_PK LIMIT 1), 0),
            EXISTS(SELECT 1 FROM ZCOREORGANIZATIONSETTINGS
                   WHERE COALESCE(NULLIF(ZPASSCODE, ''),
                                  NULLIF(ZPASSCODE1, ''),
                                  NULLIF(ZPASSCODE2, '')) IS NOT NULL),
            COALESCE((SELECT ZMANAGEMENTENABLED
                      FROM ZUSERDEVICESTATE
                      WHERE ZLOCALDEVICE = 1 AND ZLOCALUSER = 1
                      ORDER BY Z_PK LIMIT 1), 0)";
        let mut statement = ptr::null_mut();
        let result = unsafe {
            (self.api.prepare_v2)(self.raw, sql.as_ptr(), -1, &mut statement, ptr::null_mut())
        };
        if result != 0 {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        let statement = Statement {
            raw: statement,
            api: self.api,
        };
        let result = unsafe { (self.api.step)(statement.raw) };
        if result != SQLITE_ROW {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        let mut values = [0_i64; 4];
        for (column, value) in values.iter_mut().enumerate() {
            if unsafe { (self.api.column_type)(statement.raw, column as c_int) } != SQLITE_NULL {
                *value = unsafe { (self.api.column_int64)(statement.raw, column as c_int) };
            }
        }
        Ok(values)
    }

    fn query_nested_counts(&self) -> Result<[i64; 4]> {
        let sql = c"SELECT
            (SELECT COUNT(*) FROM ZBLUEPRINTUSAGELIMIT),
            (SELECT COUNT(*) FROM ZDOWNTIME),
            (SELECT COUNT(*) FROM ZAPPEXCEPTION),
            (SELECT COUNT(*) FROM ZBLUEPRINT)";
        let mut statement = ptr::null_mut();
        let result = unsafe {
            (self.api.prepare_v2)(self.raw, sql.as_ptr(), -1, &mut statement, ptr::null_mut())
        };
        if result != 0 {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        let statement = Statement {
            raw: statement,
            api: self.api,
        };
        let result = unsafe { (self.api.step)(statement.raw) };
        if result != SQLITE_ROW {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        let mut values = [0_i64; 4];
        for (column, value) in values.iter_mut().enumerate() {
            if unsafe { (self.api.column_type)(statement.raw, column as c_int) } != SQLITE_NULL {
                *value = unsafe { (self.api.column_int64)(statement.raw, column as c_int) };
            }
        }
        Ok(values)
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        unsafe { (self.api.close_v2)(self.raw) };
    }
}

struct Statement {
    raw: *mut c_void,
    api: &'static Api,
}

impl Drop for Statement {
    fn drop(&mut self) {
        unsafe { (self.api.finalize)(self.raw) };
    }
}

fn api() -> Result<&'static Api> {
    static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe { load_api() })
        .as_ref()
        .map_err(|message| Error::Database(message.clone()))
}

unsafe fn load_api() -> std::result::Result<Api, String> {
    let handle = libc::dlopen(SQLITE_PATH.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
    if handle.is_null() {
        return Err(format!(
            "could not load {}: {}",
            SQLITE_PATH.to_string_lossy(),
            dlerror()
        ));
    }
    macro_rules! symbol {
        ($name:expr, $label:literal, $ty:ty) => {{
            let pointer = libc::dlsym(handle, $name.as_ptr());
            if pointer.is_null() {
                return Err(format!("missing SQLite symbol {}: {}", $label, dlerror()));
            }
            std::mem::transmute::<*mut c_void, $ty>(pointer)
        }};
    }
    Ok(Api {
        open_v2: symbol!(c"sqlite3_open_v2", "sqlite3_open_v2", OpenV2),
        prepare_v2: symbol!(c"sqlite3_prepare_v2", "sqlite3_prepare_v2", PrepareV2),
        step: symbol!(c"sqlite3_step", "sqlite3_step", Step),
        column_type: symbol!(c"sqlite3_column_type", "sqlite3_column_type", ColumnType),
        column_int64: symbol!(c"sqlite3_column_int64", "sqlite3_column_int64", ColumnInt64),
        finalize: symbol!(c"sqlite3_finalize", "sqlite3_finalize", Finalize),
        close_v2: symbol!(c"sqlite3_close_v2", "sqlite3_close_v2", CloseV2),
        errmsg: symbol!(c"sqlite3_errmsg", "sqlite3_errmsg", Errmsg),
    })
}

fn sqlite_error(api: &Api, database: *mut c_void, code: c_int) -> String {
    if database.is_null() {
        return format!("Screen Time SQLite error {code}");
    }
    let message = unsafe { (api.errmsg)(database) };
    if message.is_null() {
        format!("Screen Time SQLite error {code}")
    } else {
        format!(
            "Screen Time SQLite error {code}: {}",
            unsafe { CStr::from_ptr(message) }.to_string_lossy()
        )
    }
}

fn dlerror() -> String {
    let error = unsafe { libc::dlerror() };
    if error.is_null() {
        "unknown dynamic loader error".into()
    } else {
        unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned()
    }
}

fn darwin_user_dir() -> Result<PathBuf> {
    let required = unsafe { libc::confstr(libc::_CS_DARWIN_USER_DIR, ptr::null_mut(), 0) };
    if required == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut bytes = vec![0_u8; required];
    let written = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_DIR,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if written == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let path = CStr::from_bytes_until_nul(&bytes)
        .map_err(|_| Error::Prefs("DARWIN_USER_DIR was not NUL terminated"))?;
    Ok(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_nonzero_sqlite_values_to_enabled_state() {
        assert_eq!(
            status_from_columns([1, 2, -1, 7], [0; 4]),
            ScreenTimeStatus {
                screen_time_enabled: true,
                share_across_devices: true,
                settings_locked: true,
                management_enabled: true,
                app_limit_count: 0,
                downtime_count: 0,
                always_allowed_count: 0,
                restriction_count: 0,
            }
        );
    }

    #[test]
    fn maps_null_defaults_and_zero_to_disabled_state() {
        assert_eq!(
            status_from_columns([0; 4], [0; 4]),
            ScreenTimeStatus {
                screen_time_enabled: false,
                share_across_devices: false,
                settings_locked: false,
                management_enabled: false,
                app_limit_count: 0,
                downtime_count: 0,
                always_allowed_count: 0,
                restriction_count: 0,
            }
        );
    }
}
