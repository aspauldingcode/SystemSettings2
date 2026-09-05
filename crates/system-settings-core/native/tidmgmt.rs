//! Entitled Touch ID helper. Same PSBiometricIdentity / LA / BK path as Settings.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::Read;
use std::sync::atomic::{AtomicPtr, Ordering};

const LA_POLICY_TOUCHID_ENROLLMENT: isize = 0x3ef;
const LA_CREDENTIAL_USER_PASSWORD: isize = -1;
const ENROLL_STATUS: &str = "/tmp/ss2-tidmgmt-enroll.status";
const ENROLL_LOCK: &str = "/tmp/ss2-tidmgmt-enroll.lock";

extern "C" {
    fn ss2_titled_window(title: *const c_char) -> Id;
    fn ss2_window_close(window: Id);
    fn ss2_eligible_watches() -> Id;
}

static SINK: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

struct EnrollState {
    percent: i32,
    done: i32,
    phase: String,
    operation: Id,
}

fn load_runtime() {
    load("/System/Library/PrivateFrameworks/BiometricKit.framework/BiometricKit");
    load("/System/Library/PrivateFrameworks/BiometricKitUI.framework/BiometricKitUI");
    load("/System/Library/PrivateFrameworks/SystemAdministration.framework/SystemAdministration");
    load("/System/Library/Frameworks/SafariServices.framework/SafariServices");
    load("/System/Cryptexes/OS/System/Library/Frameworks/SafariServices.framework/SafariServices");
    load("/System/Library/PrivateFrameworks/Sharing.framework/Sharing");
    load("/System/Library/Frameworks/LocalAuthentication.framework/LocalAuthentication");
    load("/System/Library/ExtensionKit/Extensions/Touch ID & Password.appex/Contents/MacOS/Touch ID & Password");
}

fn ps_class() -> Class {
    class("PSBiometricIdentity")
}

fn current_adm_user() -> Id {
    let adm = class("ADMUser");
    if adm.is_null() {
        return NIL;
    }
    unsafe { msg0(adm as Id, "currentUser") }
}

fn security_shared() -> Id {
    let cls = class("SecurityShared");
    if cls.is_null() {
        return NIL;
    }
    if responds(cls as Id, "sharedSecurityAccess") {
        return unsafe { msg0(cls as Id, "sharedSecurityAccess") };
    }
    alloc_init(cls)
}

fn login_name() -> String {
    let user = current_adm_user();
    if !user.is_null() {
        let name = unsafe { msg0(user, "name") };
        if is_kind(name, "NSString") && nsstring_len(name) > 0 {
            return nsstring_utf8(name);
        }
    }
    nsstring_utf8(unsafe { NSUserName() })
}

fn watch_name(device: Id) -> String {
    for key in ["name", "localizedName", "deviceName", "modelDescription"] {
        let value = value_for_key(device, key);
        if is_kind(value, "NSString") && nsstring_len(value) > 0 {
            return nsstring_utf8(value);
        }
    }
    "Apple Watch".into()
}

fn watch_id(device: Id) -> String {
    for key in ["uniqueID", "bluetoothID", "proxyBluetoothID", "identifier"] {
        let value = value_for_key(device, key);
        if is_kind(value, "NSString") && nsstring_len(value) > 0 {
            return nsstring_utf8(value);
        }
        if is_kind(value, "NSUUID") {
            return nsstring_utf8(unsafe { msg0(value, "UUIDString") });
        }
    }
    String::new()
}

fn eligible_watches() -> Id {
    let devices = unsafe { ss2_eligible_watches() };
    if devices.is_null() {
        unsafe { msg0(class("NSArray") as Id, "array") }
    } else {
        devices
    }
}

fn print_watches() {
    let devices = eligible_watches();
    println!("watch-count={}", array_count(devices));
    for i in 0..array_count(devices) {
        let device = array_at(devices, i);
        let on = responds(device, "unlockEnabled") && unsafe { msg0_bool(device, "unlockEnabled") };
        println!("watch.{i}={}", watch_name(device));
        println!("watch.{i}.id={}", watch_id(device));
        println!("watch.{i}.enabled={}", if on { 1 } else { 0 });
    }
}

fn print_status() -> i32 {
    let uid = unsafe { getuid() };
    let ps = ps_class();
    let user = current_adm_user();
    let sec = security_shared();
    let mut password_set = if user.is_null() {
        true
    } else {
        !unsafe { msg0_bool(user, "hasEmptyPassword") }
    };
    if !sec.is_null() && responds(sec, "isUserPasswordSet") {
        password_set = unsafe { msg0_bool(sec, "isUserPasswordSet") };
    }
    let unlock = !ps.is_null() && unsafe { msg1_bool(ps as Id, "isUnlockEnabledForUserID:", uid) };
    let pay = !ps.is_null() && unsafe { msg1_bool(ps as Id, "isApplePayEnabledForUserID:", uid) };
    let mut autofill = false;
    let mut fus = false;
    let mut stores = false;
    if !sec.is_null() {
        autofill = unsafe { msg0_bool(sec, "canUseTouchIDForAutofill") };
        fus = unsafe { msg0_bool(sec, "canUseTouchIDForFastUserSwitching") };
        stores = unsafe { msg0_bool(sec, "canUseTouchIDForStores") };
    }
    let remain = if ps.is_null() {
        0
    } else {
        unsafe { msg1_i(ps as Id, "remainingIdentityCountForUser:", uid) }
    };
    let ids = if ps.is_null() {
        NIL
    } else {
        unsafe { msg1(ps as Id, "identitiesForUID:", uid) }
    };
    println!("password-set={}", if password_set { 1 } else { 0 });
    println!("unlock={}", if unlock { 1 } else { 0 });
    println!("applepay={}", if pay { 1 } else { 0 });
    println!("autofill={}", if autofill { 1 } else { 0 });
    println!("fast-user-switching={}", if fus { 1 } else { 0 });
    println!("stores={}", if stores { 1 } else { 0 });
    println!("remaining={remain}");
    println!("fingerprint-count={}", array_count(ids));
    for i in 0..array_count(ids) {
        let ident = array_at(ids, i);
        let name = nsstring_utf8(value_for_key(ident, "name"));
        let uuid = nsstring_utf8(value_for_key(ident, "uuid"));
        println!(
            "fingerprint.{i}={}",
            if name.is_empty() { "Finger" } else { &name }
        );
        println!("fingerprint.{i}.uuid={uuid}");
    }
    print_watches();
    0
}

fn evaluate_touchid_enrollment(ctx: Id, out_err: &mut Id) -> bool {
    if responds(ctx, "evaluatePolicy:options:error:") {
        let mut err = NIL;
        let ok = unsafe {
            let f: unsafe extern "C" fn(Id, Sel, isize, Id, *mut Id) -> i8 =
                std::mem::transmute(objc_msgSend as *const ());
            f(
                ctx,
                sel("evaluatePolicy:options:error:"),
                LA_POLICY_TOUCHID_ENROLLMENT,
                NIL,
                &mut err,
            )
        };
        *out_err = err;
        return ok != 0;
    }
    if !responds(ctx, "evaluatePolicy:options:reply:") {
        return false;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut ok = 0i8;
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?B@\0").unwrap();
    let block = stack_block(
        invoke_bool_err as *const _,
        sig,
        BoolErr {
            ok: &mut ok,
            err: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void3(
            ctx,
            "evaluatePolicy:options:reply:",
            LA_POLICY_TOUCHID_ENROLLMENT,
            NIL,
            block_id(&block),
        );
    }
    wait_or_spin(sem, unsafe { pthread_main_np() != 0 });
    *out_err = err;
    ok != 0
}

fn la_set_user_password(ctx: Id, pw: Id) -> bool {
    if nsdata_len(pw) == 0 || !responds(ctx, "setCredential:type:") {
        return false;
    }
    let ok = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, Id, isize) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(ctx, sel("setCredential:type:"), pw, LA_CREDENTIAL_USER_PASSWORD)
    };
    if ok != 0 {
        return true;
    }
    unsafe {
        let f: unsafe extern "C" fn(Id, Sel, Id, isize) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(ctx, sel("setCredential:type:"), pw, 0) != 0
    }
}

fn la_externalized_context(ctx: Id) -> Id {
    if !responds(ctx, "externalizedContext") {
        return NIL;
    }
    let data = unsafe { msg0(ctx, "externalizedContext") };
    if is_kind(data, "NSData") && nsdata_len(data) > 0 {
        data
    } else {
        NIL
    }
}

fn credentials(password: &str) -> Id {
    let ps = ps_class();
    if ps.is_null() || password.is_empty() {
        return NIL;
    }
    let user = login_name();
    let adm = current_adm_user();
    if !adm.is_null() {
        let ok = unsafe { msg1_bool(adm, "verifyPassword:", nsstring(password)) };
        if !ok {
            errln(&format!("verifyPassword rejected for {user}"));
            return NIL;
        }
    }
    unsafe { msg0(class("NSApplication") as Id, "sharedApplication") };
    let la = class("LAContext");
    let mut ctx = class_new(la);
    let pw = nsdata_utf8(password);
    if !ctx.is_null() {
        let _ = la_set_user_password(ctx, pw);
        if responds(ctx, "setInteractionNotAllowed:") {
            unsafe { msg_void1(ctx, "setInteractionNotAllowed:", 1i8) };
        }
        let mut err = NIL;
        let mut ok = evaluate_touchid_enrollment(ctx, &mut err);
        if !ok {
            ctx = class_new(la);
            if responds(ctx, "setInteractionNotAllowed:") {
                unsafe { msg_void1(ctx, "setInteractionNotAllowed:", 1i8) };
            }
            if !ctx.is_null()
                && responds(ctx, "setCredential:forProcessedEvent:credentialType:reply:")
                && responds(ctx, "evaluatePolicy:options:reply:")
            {
                let sem = unsafe { dispatch_semaphore_create(0) };
                let mut retry_ok = 0i8;
                let mut retry_err = NIL;
                let sig = CStr::from_bytes_with_nul(b"v@?B@\0").unwrap();
                let reply = stack_block(
                    invoke_bool_err as *const _,
                    sig,
                    BoolErr {
                        ok: &mut retry_ok,
                        err: &mut retry_err,
                        sem,
                    },
                );
                let ignore = stack_block(
                    invoke_bool_err as *const _,
                    sig,
                    BoolErr {
                        ok: std::ptr::null_mut(),
                        err: std::ptr::null_mut(),
                        sem: unsafe { dispatch_semaphore_create(0) },
                    },
                );
                unsafe {
                    msg_void3(
                        ctx,
                        "evaluatePolicy:options:reply:",
                        LA_POLICY_TOUCHID_ENROLLMENT,
                        NIL,
                        block_id(&reply),
                    );
                    msg_void4(
                        ctx,
                        "setCredential:forProcessedEvent:credentialType:reply:",
                        pw,
                        2isize,
                        LA_CREDENTIAL_USER_PASSWORD,
                        block_id(&ignore),
                    );
                }
                wait_or_spin(sem, unsafe { pthread_main_np() != 0 });
                ok = retry_ok != 0;
                err = retry_err;
            }
        }
        if !ok {
            errln(&format!(
                "evaluatePolicy:LAPolicyTouchIDEnrollment error {} user={user}",
                err_desc(err)
            ));
        } else {
            let ext = la_externalized_context(ctx);
            if nsdata_len(ext) > 0 {
                return ext;
            }
        }
    }
    let mut data = NIL;
    let rc = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, *mut Id, Id) -> i32 =
            std::mem::transmute(objc_msgSend as *const ());
        f(
            ps as Id,
            sel("getCredentialsData:ctp:"),
            &mut data,
            nsstring(password),
        )
    };
    if rc == 0 && nsdata_len(data) > 0 {
        return data;
    }
    if !ctx.is_null() {
        data = NIL;
        let rc = unsafe {
            let f: unsafe extern "C" fn(Id, Sel, *mut Id, Id) -> i32 =
                std::mem::transmute(objc_msgSend as *const ());
            f(ps as Id, sel("getCredentialsData:ctp:"), &mut data, ctx)
        };
        if rc == 0 && nsdata_len(data) > 0 {
            return data;
        }
    }
    errln(&format!("getCredentialsData rc={rc} user={user}"));
    NIL
}

fn identity_named(wanted: &str) -> Id {
    let ids = unsafe { msg1(ps_class() as Id, "identitiesForUID:", getuid()) };
    for i in 0..array_count(ids) {
        let ident = array_at(ids, i);
        let name = nsstring_utf8(value_for_key(ident, "name"));
        let uuid = nsstring_utf8(value_for_key(ident, "uuid"));
        if name == wanted || uuid == wanted {
            return ident;
        }
    }
    NIL
}

fn write_enroll_status(phase: &str, percent: i32, prompt: &str, detail: &str) {
    let body = format!("phase={phase}\npercent={percent}\nprompt={prompt}\ndetail={detail}\n");
    let _ = std::fs::write(ENROLL_STATUS, body);
}

fn publish_state(st: &EnrollState) {
    let mut prompt = "Place Your Finger";
    let mut detail = "Lift and rest your finger on Touch ID repeatedly.";
    let mut percent = st.percent;
    match st.phase.as_str() {
        "edges" => detail = "Keep going to capture the edges of your fingerprint.",
        "ready" => {
            percent = 100;
            prompt = "Touch ID is Ready";
            detail = "Your fingerprint can be used to unlock your Mac.";
        }
        "cancel" => {
            prompt = "Enrollment cancelled.";
            detail = "";
        }
        "fail" => {
            prompt = "Touch ID enrollment failed.";
            detail = "";
        }
        "interrupted" => {
            prompt = "Touch ID enrollment was interrupted.";
            detail = "";
        }
        _ => {}
    }
    write_enroll_status(&st.phase, percent, prompt, detail);
}

fn sink_state(this: Id) -> &'static mut EnrollState {
    let p = ivar_get_id(this, "_state") as *mut EnrollState;
    unsafe { &mut *p }
}

fn apply_progress_info(this: Id, info: Id) {
    if info.is_null() {
        return;
    }
    let st = sink_state(this);
    let p = if responds(info, "progress") {
        unsafe { msg0_i(info, "progress") as i32 }
    } else {
        nsstring_utf8(value_for_key(info, "progress"))
            .parse()
            .unwrap_or(0)
    };
    if p > 0 {
        st.percent = p;
    }
    let component = unsafe { msg0_i(value_for_key(info, "currentPrimaryComponentID"), "integerValue") };
    if component >= 2 || st.percent >= 67 {
        st.phase = "edges".into();
    }
    publish_state(st);
}

unsafe extern "C" fn sink_percent(this: Id, _cmd: Sel, _op: Id, percent: isize) {
    let st = sink_state(this);
    if percent > 0 {
        st.percent = percent as i32;
    }
    if percent >= 67 && st.phase != "ready" {
        st.phase = "edges".into();
    }
    publish_state(st);
}

unsafe extern "C" fn sink_progress_info(this: Id, _cmd: Sel, _op: Id, info: Id) {
    apply_progress_info(this, info);
}

unsafe extern "C" fn sink_finished(this: Id, _cmd: Sel, _op: Id, _ident: Id) {
    let st = sink_state(this);
    st.phase = "ready".into();
    st.percent = 100;
    st.done = 1;
    publish_state(st);
}

unsafe extern "C" fn sink_failed(this: Id, _cmd: Sel, _op: Id, reason: isize) {
    errln(&format!("enroll failed reason={reason}"));
    let st = sink_state(this);
    if reason == 0 {
        st.phase = "cancel".into();
        st.done = 3;
    } else {
        st.phase = "fail".into();
        st.done = 2;
    }
    publish_state(st);
}

unsafe extern "C" fn sink_interrupted(this: Id, _cmd: Sel) {
    let st = sink_state(this);
    st.phase = "interrupted".into();
    st.done = 4;
    publish_state(st);
    if !st.operation.is_null() && responds(st.operation, "cancel") {
        msg_void0(st.operation, "cancel");
    }
}

unsafe extern "C" fn sink_result(this: Id, _cmd: Sel, result: Id, _details: Id, _client: Id) {
    let code = if responds(result, "integerValue") {
        msg0_i(result, "integerValue")
    } else {
        0
    };
    let st = sink_state(this);
    if code == 3 {
        st.phase = "ready".into();
        st.percent = 100;
        st.done = 1;
    } else if code == 1 || code == 2 {
        if code == 2 {
            st.phase = "edges".into();
        }
    } else if code >= 6 {
        st.phase = "fail".into();
        st.done = 2;
    }
    publish_state(st);
}

unsafe extern "C" fn sink_update(this: Id, _cmd: Sel, update: Id, _client: Id) {
    apply_progress_info(this, update);
}

unsafe extern "C" fn sink_status2(this: Id, _cmd: Sel, message: Id, _client: Id) {
    apply_progress_info(this, message);
}

unsafe extern "C" fn sink_status3(this: Id, _cmd: Sel, message: Id, _details: Id, _client: Id) {
    apply_progress_info(this, message);
}

fn register_sink_class() -> Class {
    let existing = class("SS2EnrollSink");
    if !existing.is_null() {
        return existing;
    }
    let name = CString::new("SS2EnrollSink").unwrap();
    let ivar = CString::new("_state").unwrap();
    let types_v = CString::new("^v").unwrap();
    let cls = unsafe { objc_allocateClassPair(class("NSObject"), name.as_ptr(), 0) };
    unsafe {
        class_addIvar(cls, ivar.as_ptr(), std::mem::size_of::<Id>(), 3, types_v.as_ptr());
        let add = |sel_name: &str, imp: *const (), enc: &str| {
            let enc = CString::new(enc).unwrap();
            class_addMethod(cls, sel(sel_name), imp as *const _, enc.as_ptr());
        };
        add(
            "enrollOperation:percentCompleted:",
            sink_percent as *const (),
            "v@:@q",
        );
        add(
            "enrollOperation:progressedWithTouchIDInfo:",
            sink_progress_info as *const (),
            "v@:@@",
        );
        add(
            "enrollOperation:finishedWithIdentity:",
            sink_finished as *const (),
            "v@:@@",
        );
        add(
            "enrollOperation:failedWithReason:",
            sink_failed as *const (),
            "v@:@q",
        );
        add("operationInterrupted", sink_interrupted as *const (), "v@:");
        add("enrollResult:details:client:", sink_result as *const (), "v@:@@@");
        add("enrollUpdate:client:", sink_update as *const (), "v@:@@");
        add("statusMessage:client:", sink_status2 as *const (), "v@:@@");
        add(
            "statusMessage:details:client:",
            sink_status3 as *const (),
            "v@:@@@",
        );
        objc_registerClassPair(cls);
    }
    cls
}

fn new_sink() -> Id {
    let cls = register_sink_class();
    let obj = alloc_init(cls);
    let st = Box::new(EnrollState {
        percent: 0,
        done: 0,
        phase: "place".into(),
        operation: NIL,
    });
    ivar_set_id(obj, "_state", Box::into_raw(st) as Id);
    obj
}

unsafe extern "C" fn enroll_signal(_sig: c_int) {
    let sink = SINK.load(Ordering::SeqCst);
    if sink.is_null() {
        return;
    }
    let st = sink_state(sink);
    if !st.operation.is_null() && responds(st.operation, "cancel") {
        msg_void0(st.operation, "cancel");
    }
    st.phase = "cancel".into();
    st.done = 3;
    publish_state(st);
}

fn read_password_stdin() -> String {
    let mut buf = String::new();
    let _ = std::io::stdin().read_to_string(&mut buf);
    buf.trim().to_string()
}

fn touchid_device(err: &mut Id) -> Id {
    let mgr = class("BKDeviceManager");
    if !mgr.is_null() && responds(mgr as Id, "availableDevices") {
        let devs = unsafe { msg0(mgr as Id, "availableDevices") };
        for i in 0..array_count(devs) {
            let dev = array_at(devs, i);
            if is_kind(dev, "BKDeviceTouchID") {
                return dev;
            }
            let desc = nsstring_utf8(unsafe { msg0(msg0(dev, "class"), "description") });
            if desc.contains("TouchID") {
                return dev;
            }
        }
        if array_count(devs) > 0 {
            return array_at(devs, 0);
        }
    }
    let desc_cls = class("BKDeviceDescriptor");
    let device_cls = class("BKDevice");
    if desc_cls.is_null() || device_cls.is_null() {
        return NIL;
    }
    let desc = unsafe { msg1(desc_cls as Id, "deviceDescriptorForType:", 1isize) };
    if desc.is_null() {
        return NIL;
    }
    unsafe {
        let f: unsafe extern "C" fn(Id, Sel, Id, *mut Id) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        f(
            device_cls as Id,
            sel("deviceWithDescriptor:error:"),
            desc,
            err,
        )
    }
}

fn enroll_lock() -> i32 {
    let path = CString::new(ENROLL_LOCK).unwrap();
    let fd = unsafe { open(path.as_ptr(), O_CREAT | O_RDWR, 0o644) };
    if fd < 0 {
        return 0;
    }
    if unsafe { flock(fd, LOCK_EX | LOCK_NB) } != 0 {
        unsafe { close(fd) };
        return -1;
    }
    0
}

fn enroll() -> i32 {
    if enroll_lock() != 0 {
        errln("enroll already running");
        return 0;
    }
    let ps = ps_class();
    if ps.is_null() {
        errln("PSBiometricIdentity missing");
        return 2;
    }
    let remain = unsafe { msg1_i(ps as Id, "remainingIdentityCountForUser:", getuid()) };
    if remain <= 0 {
        errln("fingerprint limit reached");
        return 3;
    }
    let password = read_password_stdin();
    let user = login_name();
    let auth_prompt = format!("Enter the password for “{user}” to add a fingerprint.");
    if password.is_empty() {
        write_enroll_status("auth", 0, &auth_prompt, "");
        errln("enroll needs login password on stdin");
        return 5;
    }
    let credset = credentials(&password);
    if nsdata_len(credset) == 0 {
        write_enroll_status("auth", 0, &auth_prompt, "Password was not accepted.");
        return 6;
    }
    let _ = std::fs::remove_file(ENROLL_STATUS);
    write_enroll_status(
        "place",
        0,
        "Place Your Finger",
        "Lift and rest your finger on Touch ID repeatedly.",
    );
    let mut err = NIL;
    let device = touchid_device(&mut err);
    if device.is_null() {
        errln(&format!("BKDeviceTouchID missing: {}", err_desc(err)));
        write_enroll_status("fail", 0, "Touch ID enrollment failed.", "");
        return 2;
    }
    let mut op = NIL;
    if responds(device, "createEnrollOperationWithError:") {
        op = unsafe {
            let f: unsafe extern "C" fn(Id, Sel, *mut Id) -> Id =
                std::mem::transmute(objc_msgSend as *const ());
            f(device, sel("createEnrollOperationWithError:"), &mut err)
        };
    }
    if op.is_null() {
        errln(&format!("createEnrollOperation failed: {}", err_desc(err)));
        write_enroll_status("fail", 0, "Touch ID enrollment failed.", "");
        return 2;
    }
    let sink = new_sink();
    sink_state(sink).operation = op;
    SINK.store(sink, Ordering::SeqCst);
    unsafe {
        signal(SIGTERM, Some(enroll_signal));
        signal(SIGINT, Some(enroll_signal));
    }
    if responds(op, "setUserID:") {
        unsafe { msg_void1(op, "setUserID:", nsnumber_uid(getuid())) };
    }
    if responds(op, "setCredentialSet:") {
        unsafe { msg_void1(op, "setCredentialSet:", credset) };
    }
    if responds(op, "setDelegate:") {
        unsafe { msg_void1(op, "setDelegate:", sink) };
    }
    if responds(op, "setQueue:") {
        unsafe { msg_void1(op, "setQueue:", std::ptr::addr_of_mut!(_dispatch_main_q) as Id) };
    }
    let mut started = false;
    if responds(op, "startWithError:") {
        started = unsafe {
            let f: unsafe extern "C" fn(Id, Sel, *mut Id) -> i8 =
                std::mem::transmute(objc_msgSend as *const ());
            f(op, sel("startWithError:"), &mut err)
        } != 0;
    } else if responds(op, "startWithReply:") {
        started = true;
        let sem = unsafe { dispatch_semaphore_create(0) };
        let mut reply_err = NIL;
        let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
        let block = stack_block(
            invoke_id as *const _,
            sig,
            IdSlot {
                value: &mut reply_err,
                sem,
            },
        );
        unsafe { msg_void1(op, "startWithReply:", block_id(&block)) };
        let _ = sem;
        if !reply_err.is_null() {
            errln(&format!("enroll start reply: {}", err_desc(reply_err)));
            let st = sink_state(sink);
            st.phase = "fail".into();
            st.done = 2;
            publish_state(st);
        }
    }
    if !started {
        errln(&format!("enroll start failed: {}", err_desc(err)));
        write_enroll_status("fail", 0, "Touch ID enrollment failed.", "");
        return 2;
    }
    publish_state(sink_state(sink));
    while sink_state(sink).done == 0 {
        runloop_spin(0.1);
    }
    let st = sink_state(sink);
    match st.done {
        1 => {
            let sec = security_shared();
            if !sec.is_null() && responds(sec, "updateEnrollmentState") {
                unsafe { msg_void0(sec, "updateEnrollmentState") };
            }
            write_enroll_status(
                "ready",
                100,
                "Touch ID is Ready",
                "Your fingerprint can be used to unlock your Mac.",
            );
            0
        }
        3 => {
            write_enroll_status("cancel", 0, "Enrollment cancelled.", "");
            4
        }
        4 => {
            write_enroll_status(
                "interrupted",
                st.percent,
                "Touch ID enrollment was interrupted.",
                "",
            );
            7
        }
        _ => {
            write_enroll_status("fail", 0, "Touch ID enrollment failed.", "");
            4
        }
    }
}

fn set_window_flag(sel_name: &str, on: bool) -> i32 {
    let sec = security_shared();
    if sec.is_null() {
        errln("SecurityShared missing");
        return 2;
    }
    let title = CString::new("Touch ID").unwrap();
    let window = unsafe { ss2_titled_window(title.as_ptr()) };
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
    let block = stack_block(
        invoke_id as *const _,
        sig,
        IdSlot {
            value: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void3(sec, sel_name, on as i8, window, block_id(&block));
    }
    let mut result = 0i32;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while unsafe { dispatch_semaphore_wait(sem, DISPATCH_TIME_NOW) } != 0
        && deadline.elapsed() < std::time::Duration::from_secs(120)
    {
        runloop_spin(0.05);
    }
    let timed_out = unsafe { dispatch_semaphore_wait(sem, DISPATCH_TIME_NOW) } != 0
        && deadline.elapsed() >= std::time::Duration::from_secs(120);
    if timed_out {
        result = 4;
    } else if is_kind(err, "NSError") {
        errln(&format!("{sel_name} failed: {}", err_desc(err)));
        result = 3;
    }
    unsafe { ss2_window_close(window) };
    result
}

fn set_flag(which: &str, on: bool, password: &str) -> i32 {
    match which {
        "stores" => {
            return set_window_flag("setCanUseTouchIDForStores:inWindow:completionHandler:", on)
        }
        "autofill" => {
            return set_window_flag("setCanUseTouchIDForAutofill:inWindow:completionHandler:", on)
        }
        "fast-user-switching" => {
            return set_window_flag(
                "setCanUseTouchIDForFastUserSwitching:inWindow:completionHandler:",
                on,
            )
        }
        _ => {}
    }
    let ps = ps_class();
    if ps.is_null() {
        errln("PSBiometricIdentity missing");
        return 2;
    }
    let data = credentials(password);
    let mut err = NIL;
    let sel_name = match which {
        "unlock" => "setUnlockEnabled:forUserId:data:error:",
        "applepay" => "setApplePayEnabled:forUserId:data:error:",
        _ => {
            errln(&format!("unknown flag {which}"));
            return 1;
        }
    };
    unsafe {
        let f: unsafe extern "C" fn(Id, Sel, i8, u32, Id, *mut Id) =
            std::mem::transmute(objc_msgSend as *const ());
        f(ps as Id, sel(sel_name), on as i8, getuid(), data, &mut err);
    }
    if !err.is_null() {
        errln(&format!("{which} failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn set_watch(on: bool, wanted: &str, password: &str) -> i32 {
    let devices = eligible_watches();
    let mut match_dev = NIL;
    for i in 0..array_count(devices) {
        let device = array_at(devices, i);
        if watch_id(device) == wanted || watch_name(device) == wanted {
            match_dev = device;
            break;
        }
    }
    if match_dev.is_null() {
        errln(&format!("apple watch not found: {wanted}"));
        return 3;
    }
    let mgr = alloc_init(class("SFAutoUnlockManager"));
    if on {
        if password.is_empty() {
            errln("apple-watch on needs the login password");
            return 3;
        }
        unsafe {
            msg_void2(
                mgr,
                "enableAutoUnlockWithDevice:passcode:",
                match_dev,
                nsstring(password),
            )
        };
        return 0;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
    let block = stack_block(
        invoke_id as *const _,
        sig,
        IdSlot {
            value: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void2(
            mgr,
            "disableAutoUnlockForDevice:completionHandler:",
            match_dev,
            block_id(&block),
        );
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while unsafe { dispatch_semaphore_wait(sem, DISPATCH_TIME_NOW) } != 0
        && deadline.elapsed() < std::time::Duration::from_secs(120)
    {
        runloop_spin(0.05);
    }
    if is_kind(err, "NSError") {
        errln(&format!("disable watch failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn set_password(oldp: &str, newp: &str) -> i32 {
    let user = current_adm_user();
    if user.is_null() {
        errln("ADMUser missing");
        return 2;
    }
    let rc = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, Id, Id) -> isize =
            std::mem::transmute(objc_msgSend as *const ());
        f(
            user,
            sel("setPassword:oldPassword:"),
            nsstring(newp),
            nsstring(oldp),
        )
    };
    let _ = rc;
    if rc != 0 {
        errln(&format!("setPassword failed rc={rc}"));
        return 3;
    }
    0
}

fn unset_password(oldp: &str) -> i32 {
    let user = current_adm_user();
    if user.is_null() {
        errln("ADMUser missing");
        return 2;
    }
    if !oldp.is_empty() {
        if !unsafe { msg1_bool(user, "verifyPassword:", nsstring(oldp)) } {
            errln("old password rejected");
            return 3;
        }
    }
    unsafe { msg_void0(user, "setNoLoginPassword") };
    if !unsafe { msg0_bool(user, "commitChanges") } {
        let rc = unsafe { msg0_i(user, "commitChangesReturningError") };
        if rc != 0 {
            errln(&format!(
                "unset password failed rc={rc} (FileVault/secure token may require a password)"
            ));
            return 3;
        }
    }
    0
}

fn delete_fingerprint(name: &str) -> i32 {
    let ident = identity_named(name);
    if ident.is_null() {
        errln(&format!("fingerprint not found: {name}"));
        return 3;
    }
    unsafe { msg_void1(ps_class() as Id, "removeIdentity:", ident) };
    0
}

fn rename_fingerprint(current: &str, next: &str) -> i32 {
    let ident = identity_named(current);
    if ident.is_null() {
        errln(&format!("fingerprint not found: {current}"));
        return 3;
    }
    unsafe { msg_void2(ps_class() as Id, "setName:forIdentity:", nsstring(next), ident) };
    0
}

fn usage() {
    errln("ss2-tidmgmt status");
    errln("ss2-tidmgmt password-set <old> <new>");
    errln("ss2-tidmgmt password-unset <old>");
    errln("ss2-tidmgmt unlock|applepay on|off <password>");
    errln("ss2-tidmgmt stores|autofill|fast-user-switching on|off");
    errln("ss2-tidmgmt apple-watch on|off <id-or-name> [password]");
    errln("ss2-tidmgmt delete-fingerprint <name-or-uuid>");
    errln("ss2-tidmgmt rename-fingerprint <name-or-uuid> <new-name>");
    errln("ss2-tidmgmt enroll   # login password on stdin; no Apple GUI");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    load_runtime();
    let rc = match args[1].as_str() {
        "status" => print_status(),
        "password-set" if args.len() >= 4 => set_password(&args[2], &args[3]),
        "password-unset" if args.len() >= 3 => unset_password(&args[2]),
        "unlock" | "applepay" if args.len() >= 4 => {
            set_flag(&args[1], args[2] == "on", &args[3])
        }
        "stores" | "autofill" | "fast-user-switching" if args.len() >= 3 => {
            set_flag(&args[1], args[2] == "on", "")
        }
        "apple-watch" if args.len() >= 4 => set_watch(
            args[2] == "on",
            &args[3],
            args.get(4).map(String::as_str).unwrap_or(""),
        ),
        "delete-fingerprint" if args.len() >= 3 => delete_fingerprint(&args[2]),
        "rename-fingerprint" if args.len() >= 4 => rename_fingerprint(&args[2], &args[3]),
        "enroll" => enroll(),
        _ => {
            usage();
            1
        }
    };
    std::process::exit(rc);
}
