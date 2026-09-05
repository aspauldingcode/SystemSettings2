//! Screen Time — Tahoe 26.5 live pane + STManagementState writes.
//!
//! Reads stay on ScreenTimeAgent's `RMAdminStore-Local.sqlite`.
//! Writes use the same `STManagementState` XPC Settings uses
//! (`setScreenTimeEnabled:error:`, `setScreenTimeSyncingEnabled:`).
//! The helper is ad-hoc signed with `com.apple.private.screen-time`
//! (SIP off on this host). Direct SQLite mutation is not the commit path.

use std::ffi::{CStr, CString, OsStr};
use std::os::raw::{c_char, c_int, c_uchar, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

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
type ColumnText = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_uchar;
type Finalize = unsafe extern "C" fn(*mut c_void) -> c_int;
type CloseV2 = unsafe extern "C" fn(*mut c_void) -> c_int;
type Errmsg = unsafe extern "C" fn(*mut c_void) -> *const c_char;

struct Api {
    open_v2: OpenV2,
    prepare_v2: PrepareV2,
    step: Step,
    column_type: ColumnType,
    column_int64: ColumnInt64,
    column_text: ColumnText,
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
    pub screen_distance: bool,
    pub communication_policy: i64,
    pub communication_while_limited_policy: i64,
    pub communication_safety_sending: bool,
    pub communication_safety_receiving: bool,
    pub communication_safety_notification: bool,
    pub app_limit_count: i64,
    pub downtime_count: i64,
    pub always_allowed_count: i64,
    pub restriction_count: i64,
    pub app_limits: Vec<String>,
    pub always_allowed: Vec<String>,
    pub restrictions: Vec<String>,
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
    let app_limits = database.query_labels(
        c"SELECT COALESCE(ZIDENTIFIER, ''), COALESCE(ZTYPE, '')
          FROM ZBLUEPRINT WHERE ZUSAGELIMIT IS NOT NULL
          ORDER BY Z_PK",
    )?;
    let always_allowed = database.query_labels(
        c"SELECT COALESCE(ZBUNDLEIDENTIFIER, ''), COALESCE(ZUNIQUEIDENTIFIER, '')
          FROM ZAPPEXCEPTION ORDER BY Z_PK",
    )?;
    let restrictions = database.query_labels(
        c"SELECT COALESCE(ZIDENTIFIER, ''), COALESCE(ZTYPE, '')
          FROM ZBLUEPRINT WHERE ZUSAGELIMIT IS NULL
          ORDER BY Z_PK",
    )?;
    Ok(status_from_columns(
        columns,
        nested,
        app_limits,
        always_allowed,
        restrictions,
    ))
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "enabled" | "app-website-activity" => set_app_website_activity(next == "on"),
        "share-across-devices" => set_share_across_devices(next == "on"),
        "lock-settings" => match next {
            "off" => clear_lock_passcode(),
            "on" => Err(Error::Database(
                "lock-settings on requires lock-passcode=<4-digit code>".into(),
            )),
            code if is_passcode(code) => set_lock_passcode(code),
            _ => Err(Error::Unsupported("lock-settings off or a 4-digit passcode")),
        },
        "lock-passcode" => {
            if next.is_empty() || next == "off" {
                clear_lock_passcode()
            } else if is_passcode(next) {
                set_lock_passcode(next)
            } else {
                Err(Error::Unsupported("lock-passcode must be 4 digits"))
            }
        }
        "screen-distance" | "management" | "app-limits" | "downtime" | "always-allowed"
        | "content-privacy" | "communication-limits" | "communication-safety" => {
            Err(Error::Unsupported(
                "that Screen Time nested editor is not writable yet",
            ))
        }
        _ => Err(Error::Unsupported("screen-time field")),
    }
}

pub fn set_app_website_activity(on: bool) -> Result<()> {
    run_helper(&["enable", if on { "on" } else { "off" }])?;
    wait_for(|status| status.screen_time_enabled == on)
}

pub fn set_share_across_devices(on: bool) -> Result<()> {
    run_helper(&["sync", if on { "on" } else { "off" }])?;
    wait_for(|status| status.share_across_devices == on)
}

pub fn set_lock_passcode(code: &str) -> Result<()> {
    if !is_passcode(code) {
        return Err(Error::Unsupported("Screen Time passcode must be 4 digits"));
    }
    run_helper(&["passcode-set", code])?;
    wait_for(|status| status.settings_locked)
}

pub fn clear_lock_passcode() -> Result<()> {
    run_helper(&["passcode-clear"])?;
    wait_for(|status| !status.settings_locked)
}

pub fn communication_policy_label(value: i64) -> String {
    match value {
        0 => "everyone".into(),
        other => other.to_string(),
    }
}

fn is_passcode(code: &str) -> bool {
    code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit())
}

fn wait_for(ok: impl Fn(&ScreenTimeStatus) -> bool) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match get() {
            Ok(status) if ok(&status) => return Ok(()),
            Ok(_) if Instant::now() >= deadline => {
                return Err(Error::Database(
                    "Screen Time agent did not publish the new state".into(),
                ));
            }
            Err(error) if Instant::now() >= deadline => return Err(error),
            Ok(_) | Err(_) => thread::sleep(Duration::from_millis(150)),
        }
    }
}

fn run_helper(args: &[&str]) -> Result<()> {
    let helper = helper_path()?;
    let output = Command::new(&helper).args(args).output()?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(Error::Database(if stderr.is_empty() {
        format!(
            "ss2-stmgmt {} failed with {}",
            args.join(" "),
            output.status
        )
    } else {
        stderr
    }))
}

fn helper_path() -> Result<PathBuf> {
    crate::user_store::sidecar_helper(
        "SS2_STMGMT_HELPER",
        option_env!("SS2_STMGMT_HELPER"),
        "ss2-stmgmt",
    )
    .ok_or_else(|| {
        Error::Database("ss2-stmgmt helper missing (rebuild system-settings-core)".into())
    })
}

fn status_from_columns(
    columns: [i64; 10],
    nested: [i64; 4],
    app_limits: Vec<String>,
    always_allowed: Vec<String>,
    restrictions: Vec<String>,
) -> ScreenTimeStatus {
    ScreenTimeStatus {
        screen_time_enabled: columns[0] != 0,
        share_across_devices: columns[1] != 0,
        settings_locked: columns[2] != 0,
        management_enabled: columns[3] != 0,
        screen_distance: columns[4] != 0,
        communication_policy: columns[5],
        communication_while_limited_policy: columns[6],
        communication_safety_sending: columns[7] != 0,
        communication_safety_receiving: columns[8] != 0,
        communication_safety_notification: columns[9] != 0,
        app_limit_count: nested[0],
        downtime_count: nested[1],
        always_allowed_count: nested[2],
        restriction_count: nested[3],
        app_limits,
        always_allowed,
        restrictions,
    }
}

struct Database {
    raw: *mut c_void,
    api: &'static Api,
}

impl Database {
    fn query_status(&self) -> Result<[i64; 10]> {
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
                      ORDER BY Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZISEYERELIEFENABLED
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZCOMMUNICATIONPOLICY
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZCOMMUNICATIONWHILELIMITEDPOLICY
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZISCOMMUNICATIONSAFETYSENDINGRESTRICTED
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZISCOMMUNICATIONSAFETYRECEIVINGRESTRICTED
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0),
            COALESCE((SELECT s.ZISCOMMUNICATIONSAFETYNOTIFICATIONENABLED
                      FROM ZCOREUSER u
                      JOIN ZCOREORGANIZATIONSETTINGS s ON s.Z_PK = u.ZLOCALSETTINGS
                      WHERE u.ZLOCALUSERDEVICESTATE IS NOT NULL
                      ORDER BY u.Z_PK LIMIT 1), 0)";
        self.query_ints(sql)
    }

    fn query_nested_counts(&self) -> Result<[i64; 4]> {
        self.query_ints(
            c"SELECT
            (SELECT COUNT(*) FROM ZBLUEPRINTUSAGELIMIT),
            (SELECT COUNT(*) FROM ZDOWNTIME),
            (SELECT COUNT(*) FROM ZAPPEXCEPTION),
            (SELECT COUNT(*) FROM ZBLUEPRINT)",
        )
    }

    fn query_ints<const N: usize>(&self, sql: &CStr) -> Result<[i64; N]> {
        let statement = self.prepare(sql)?;
        let result = unsafe { (self.api.step)(statement.raw) };
        if result != SQLITE_ROW {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        let mut values = [0_i64; N];
        for (column, value) in values.iter_mut().enumerate() {
            if unsafe { (self.api.column_type)(statement.raw, column as c_int) } != SQLITE_NULL {
                *value = unsafe { (self.api.column_int64)(statement.raw, column as c_int) };
            }
        }
        Ok(values)
    }

    fn query_labels(&self, sql: &CStr) -> Result<Vec<String>> {
        let statement = self.prepare(sql)?;
        let mut rows = Vec::new();
        loop {
            let result = unsafe { (self.api.step)(statement.raw) };
            if result != SQLITE_ROW {
                break;
            }
            let first = self.column_string(&statement, 0);
            let second = self.column_string(&statement, 1);
            let label = if first.is_empty() {
                second
            } else if second.is_empty() || second == first {
                first
            } else {
                format!("{first} ({second})")
            };
            if !label.is_empty() {
                rows.push(label);
            }
        }
        Ok(rows)
    }

    fn column_string(&self, statement: &Statement, column: c_int) -> String {
        let text = unsafe { (self.api.column_text)(statement.raw, column) };
        if text.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(text.cast()) }
                .to_string_lossy()
                .into_owned()
        }
    }

    fn prepare(&self, sql: &CStr) -> Result<Statement> {
        let mut statement = ptr::null_mut();
        let result = unsafe {
            (self.api.prepare_v2)(self.raw, sql.as_ptr(), -1, &mut statement, ptr::null_mut())
        };
        if result != 0 {
            return Err(Error::Database(sqlite_error(self.api, self.raw, result)));
        }
        Ok(Statement {
            raw: statement,
            api: self.api,
        })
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
        column_text: symbol!(c"sqlite3_column_text", "sqlite3_column_text", ColumnText),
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

    fn empty_status(columns: [i64; 10], nested: [i64; 4]) -> ScreenTimeStatus {
        status_from_columns(columns, nested, Vec::new(), Vec::new(), Vec::new())
    }

    #[test]
    fn maps_nonzero_sqlite_values_to_enabled_state() {
        assert_eq!(
            empty_status([1, 2, -1, 7, 1, 1, 2, 1, 1, 1], [3, 1, 4, 2]),
            ScreenTimeStatus {
                screen_time_enabled: true,
                share_across_devices: true,
                settings_locked: true,
                management_enabled: true,
                screen_distance: true,
                communication_policy: 1,
                communication_while_limited_policy: 2,
                communication_safety_sending: true,
                communication_safety_receiving: true,
                communication_safety_notification: true,
                app_limit_count: 3,
                downtime_count: 1,
                always_allowed_count: 4,
                restriction_count: 2,
                app_limits: Vec::new(),
                always_allowed: Vec::new(),
                restrictions: Vec::new(),
            }
        );
    }

    #[test]
    fn maps_null_defaults_and_zero_to_disabled_state() {
        assert_eq!(
            empty_status([0; 10], [0; 4]),
            ScreenTimeStatus {
                screen_time_enabled: false,
                share_across_devices: false,
                settings_locked: false,
                management_enabled: false,
                screen_distance: false,
                communication_policy: 0,
                communication_while_limited_policy: 0,
                communication_safety_sending: false,
                communication_safety_receiving: false,
                communication_safety_notification: false,
                app_limit_count: 0,
                downtime_count: 0,
                always_allowed_count: 0,
                restriction_count: 0,
                app_limits: Vec::new(),
                always_allowed: Vec::new(),
                restrictions: Vec::new(),
            }
        );
    }

    #[test]
    fn helper_is_signed_and_present() {
        let path = helper_path().expect("ss2-stmgmt");
        assert!(path.is_file(), "{}", path.display());
    }
}
