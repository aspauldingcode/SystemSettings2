//! Entitled Apple Account helper. Same ACAccountStore path as Settings.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::CStr;

fn dump_on() -> bool {
    env::var_os("SS2_AAMGMT_DUMP").is_some() || env::var_os("SS2_AAMGMT_TRACE").is_some()
}

fn trace(line: &str) {
    if dump_on() {
        println!("{line}");
    }
}

fn apple_account() -> Id {
    load("/System/Library/Frameworks/Accounts.framework/Accounts");
    let store_cls = class("ACAccountStore");
    if store_cls.is_null() {
        errln("ACAccountStore missing");
        return NIL;
    }
    let store = alloc_init(store_cls);
    let types = unsafe { msg0(store, "allAccountTypes") };
    let mut best = NIL;
    let mut best_count = 0usize;
    for i in 0..array_count(types) {
        let ty = array_at(types, i);
        let accounts = unsafe { msg1(store, "accountsWithAccountType:", ty) };
        for j in 0..array_count(accounts) {
            let account = array_at(accounts, j);
            let provisioned = unsafe { msg0(account, "provisionedDataclasses") };
            let enabled = unsafe { msg0(account, "enabledDataclasses") };
            let n = set_count(provisioned).max(set_count(enabled));
            if n > best_count {
                best = account;
                best_count = n;
            }
        }
    }
    best
}

fn print_status() -> i32 {
    let account = apple_account();
    if account.is_null() {
        errln("no Apple Account with dataclasses");
        return 2;
    }
    let username = unsafe { msg0(account, "username") };
    let ident = unsafe { msg0(account, "identifier") };
    println!("configured=1");
    println!("username={}", nsstring_utf8(username));
    println!("identifier={}", nsstring_utf8(ident));
    let enabled = unsafe { msg0(account, "enabledDataclasses") };
    let provisioned = unsafe { msg0(account, "provisionedDataclasses") };
    let all = unsafe { msg0(class("NSMutableSet") as Id, "set") };
    if !provisioned.is_null() {
        unsafe { msg_void1(all, "unionSet:", provisioned) };
    }
    if !enabled.is_null() {
        unsafe { msg_void1(all, "unionSet:", enabled) };
    }
    let objects = set_all(all);
    let sorted = unsafe { msg1(objects, "sortedArrayUsingSelector:", sel("compare:")) };
    for i in 0..array_count(sorted) {
        let dc = array_at(sorted, i);
        let on = unsafe { msg1_bool(account, "isEnabledForDataclass:", dc) };
        println!(
            "dataclass.{}={}",
            nsstring_utf8(dc),
            if on { "on" } else { "off" }
        );
    }
    0
}

fn set_dataclass(dc: &str, on: bool) -> i32 {
    let account = apple_account();
    if account.is_null() {
        errln("no Apple Account with dataclasses");
        return 2;
    }
    unsafe {
        msg_void2(
            account,
            "setEnabled:forDataclass:",
            on as i8,
            nsstring(dc),
        );
    }
    let mut store = unsafe { msg0(account, "accountStore") };
    if store.is_null() {
        store = alloc_init(class("ACAccountStore"));
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut ok = 1i8;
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
        msg_void2(
            store,
            "saveAccount:withCompletionHandler:",
            account,
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 15) {
        errln("saveAccount timed out");
        return 4;
    }
    if ok == 0 {
        errln(&format!("saveAccount failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn load_apple_account_fw() {
    load("/System/Library/PrivateFrameworks/AppleAccount.framework/AppleAccount");
    load("/System/Library/PrivateFrameworks/AuthKit.framework/AuthKit");
}

fn dump_method_list(cls: Class, kind: &str, cls_name: &str) {
    if cls.is_null() {
        return;
    }
    let mut n = 0u32;
    let methods = unsafe { class_copyMethodList(cls, &mut n) };
    if methods.is_null() {
        return;
    }
    for i in 0..n as usize {
        let m = unsafe { *methods.add(i) };
        let name = unsafe { sel_getName(method_getName(m)) };
        if !name.is_null() {
            let s = unsafe { CStr::from_ptr(name) }.to_string_lossy();
            if dump_on()
                && (s.contains("fetchFamily")
                    || s.contains("fetchCached")
                    || s.contains("Photo")
                    || s.contains("startRequest"))
            {
                let enc = unsafe { method_getTypeEncoding(m) };
                let enc = if enc.is_null() {
                    String::new()
                } else {
                    unsafe { CStr::from_ptr(enc) }.to_string_lossy().into_owned()
                };
                if !enc.is_empty() {
                    println!("enc.{cls_name}.{kind}.{s}={enc}");
                }
            }
            println!("sel.{cls_name}.{kind}={s}");
        }
    }
    unsafe { libc_free(methods as *mut _) };
}

extern "C" {
    fn free(p: *mut std::ffi::c_void);
}

fn libc_free(p: *mut std::ffi::c_void) {
    unsafe { free(p) };
}

fn dump_methods(cls_name: &str) {
    let cls = class(cls_name);
    if cls.is_null() {
        errln(&format!("class {cls_name} missing"));
        return;
    }
    println!("class={cls_name}");
    dump_method_list(cls, "inst", cls_name);
    let meta = unsafe { object_getClass(cls as Id) };
    dump_method_list(meta, "class", cls_name);
}

fn account_property(account: Id, key: &str) -> String {
    if account.is_null() {
        return String::new();
    }
    if responds(account, "accountPropertyForKey:") {
        let s = nsstring_utf8(unsafe { msg1(account, "accountPropertyForKey:", nsstring(key)) });
        if !s.is_empty() {
            return s;
        }
    }
    let props = if responds(account, "accountProperties") {
        unsafe { msg0(account, "accountProperties") }
    } else if responds(account, "properties") {
        unsafe { msg0(account, "properties") }
    } else {
        NIL
    };
    if !props.is_null() {
        let s = nsstring_utf8(value_for_key(props, key));
        if !s.is_empty() {
            return s;
        }
    }
    String::new()
}

fn aa_account(ac: Id) -> Id {
    if ac.is_null() {
        return NIL;
    }
    load_apple_account_fw();
    for cls_name in ["AAAccount", "AAAppleAccount"] {
        let cls = class(cls_name);
        if cls.is_null() {
            continue;
        }
        let alloc = unsafe { msg0(cls as Id, "alloc") };
        if responds(alloc, "initWithAccount:") {
            let aa = unsafe { msg1(alloc, "initWithAccount:", ac) };
            if !aa.is_null() {
                return aa;
            }
        }
    }
    NIL
}

fn account_alt_dsid(account: Id) -> String {
    for key in ["altDSID", "alternateDSID", "aa_altDSID"] {
        if responds(account, key) {
            let s = nsstring_utf8(unsafe { msg0(account, key) });
            if !s.is_empty() {
                return s;
            }
        }
        let s = account_property(account, key);
        if !s.is_empty() {
            return s;
        }
    }
    let aa = aa_account(account);
    if !aa.is_null() {
        for key in ["altDSID", "alternateDSID", "personID"] {
            if responds(aa, key) {
                let s = nsstring_utf8(unsafe { msg0(aa, key) });
                if !s.is_empty() {
                    return s;
                }
            }
        }
    }
    String::new()
}

fn dump_account_identity(account: Id) {
    if account.is_null() {
        return;
    }
    println!("account.class={}", nsstring_utf8(unsafe { msg0(account, "className") }));
    if responds(account, "accountProperties") {
        println!(
            "accountProperties.keys={}",
            dict_keys(unsafe { msg0(account, "accountProperties") }).join(",")
        );
    }
    if responds(account, "properties") {
        println!(
            "account.properties.keys={}",
            dict_keys(unsafe { msg0(account, "properties") }).join(",")
        );
    }
    let alt = account_alt_dsid(account);
    println!("account.altDSID.len={}", alt.len());
    let aa = aa_account(account);
    if !aa.is_null() {
        println!("aa.class={}", nsstring_utf8(unsafe { msg0(aa, "className") }));
        dump_methods("AAAccount");
    }
}

fn pick_string(obj: Id, keys: &[&str]) -> String {
    for key in keys {
        if !responds(obj, key) {
            continue;
        }
        let v = unsafe { msg0(obj, key) };
        let s = nsstring_utf8(v);
        if !s.is_empty() {
            return s;
        }
    }
    String::new()
}

fn print_device_row(device: Id, index: usize) {
    let id = pick_string(
        device,
        &[
            "deviceId",
            "deviceID",
            "uniqueId",
            "uniqueID",
            "identifier",
            "serialNumber",
            "udid",
        ],
    );
    let name = pick_string(
        device,
        &[
            "deviceName",
            "name",
            "displayName",
            "localizedName",
            "computerName",
        ],
    );
    let model = pick_string(
        device,
        &[
            "modelDisplayName",
            "modelName",
            "productType",
            "deviceClass",
            "hardwareModel",
            "model",
        ],
    );
    if dump_on() && responds(device, "additionalInfo") {
        let info = unsafe { msg0(device, "additionalInfo") };
        if is_kind(info, "NSDictionary") {
            trace(&format!(
                "ak.device.additionalInfo.keys={}",
                dict_keys(info).join(",")
            ));
        }
    }
    if name.is_empty() && model.is_empty() && id.is_empty() {
        return;
    }
    let id = if id.is_empty() {
        format!("{index}")
    } else {
        id
    };
    println!("device.{id}={name}|{model}");
}

fn devices_from_array(list: Id) -> usize {
    let n = array_count(list);
    for i in 0..n {
        print_device_row(array_at(list, i), i);
    }
    n
}

#[allow(dead_code)]
fn account_manager() -> Id {
    load("/System/Library/PrivateFrameworks/AppleIDSSOAuthentication.framework/AppleIDSSOAuthentication");
    load_apple_account_fw();
    for cls_name in ["AAAccountManager", "AIDAServiceOwnersManager"] {
        let cls = class(cls_name);
        if cls.is_null() {
            continue;
        }
        for sel_name in ["sharedManager", "defaultManager", "sharedInstance"] {
            if responds(cls as Id, sel_name) {
                let mgr = unsafe { msg0(cls as Id, sel_name) };
                if !mgr.is_null() {
                    return mgr;
                }
            }
        }
        let inst = alloc_init(cls);
        if !inst.is_null() {
            return inst;
        }
    }
    NIL
}

#[allow(dead_code)]
fn fetch_aa_device_list(account: Id) -> usize {
    load_apple_account_fw();
    if !account.is_null() {
        if let n @ 1.. = fetch_device_list_request(account) {
            return n;
        }
    }
    let cls = class("AADeviceList");
    if cls.is_null() {
        return 0;
    }
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    let list = unsafe { msg0(alloc, "init") };
    if list.is_null() {
        return 0;
    }
    if responds(list, "_loadDeviceList") {
        unsafe { msg_void0(list, "_loadDeviceList") };
        for _ in 0..20 {
            let devices = unsafe { msg0(list, "devices") };
            let n = devices_from_array(devices);
            if n > 0 {
                return n;
            }
            let err = unsafe { msg0(list, "loadError") };
            if !err.is_null() {
                errln(&format!("AADeviceList loadError: {}", err_desc(err)));
                break;
            }
            runloop_spin(0.25);
        }
    }
    devices_from_array(unsafe { msg0(list, "devices") })
}

fn fetch_device_list_request(account: Id) -> usize {
    let cls = class("AADeviceListRequest");
    if cls.is_null() {
        return 0;
    }
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    if !responds(alloc, "initWithAccount:") {
        return 0;
    }
    let wrapped = aa_account(account);
    let target = if wrapped.is_null() { account } else { wrapped };
    let req = unsafe { msg1(alloc, "initWithAccount:", target) };
    if req.is_null() {
        return 0;
    }
    let mut out = NIL;
    let mut err = NIL;
    let sem = unsafe { dispatch_semaphore_create(0) };
    let sig = CStr::from_bytes_with_nul(b"v@?@@\0").unwrap();
    let block = stack_block(
        invoke_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut out,
            b: &mut err,
            sem,
        },
    );
    for sel_name in [
        "startRequestWithCompletionHandler:",
        "performRequestWithHandler:",
        "startWithCompletion:",
    ] {
        if responds(req, sel_name) {
            unsafe { msg_void1(req, sel_name, block_id(&block)) };
            if wait_timeout_ns(sem, 12) {
                if !err.is_null() {
                    errln(&format!("AADeviceListRequest: {}", err_desc(err)));
                }
                if !out.is_null() {
                    if responds(out, "devices") {
                        return devices_from_array(unsafe { msg0(out, "devices") });
                    }
                    return devices_from_array(out);
                }
            }
        }
    }
    0
}

fn account_store() -> Id {
    load("/System/Library/Frameworks/Accounts.framework/Accounts");
    alloc_init(class("ACAccountStore"))
}

fn aida_manager() -> Id {
    load("/System/Library/PrivateFrameworks/AppleIDSSOAuthentication.framework/AppleIDSSOAuthentication");
    load_apple_account_fw();
    let cls = class("AIDAAccountManager");
    if cls.is_null() {
        errln("AIDAAccountManager missing");
        return NIL;
    }
    let store = account_store();
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    if responds(alloc, "initWithAccountStore:") {
        unsafe { msg1(alloc, "initWithAccountStore:", store) }
    } else {
        alloc_init(cls)
    }
}

fn dict_keys(dict: Id) -> Vec<String> {
    if dict.is_null() || !is_kind(dict, "NSDictionary") {
        return Vec::new();
    }
    let keys = unsafe { msg0(dict, "allKeys") };
    let mut out = Vec::new();
    for i in 0..array_count(keys) {
        out.push(nsstring_utf8(array_at(keys, i)));
    }
    out
}

fn set_aida_accounts(mgr: Id, account: Id) -> bool {
    if mgr.is_null() || account.is_null() {
        return false;
    }
    let dict = unsafe { msg0(class("NSMutableDictionary") as Id, "dictionary") };
    for key in [
        "com.apple.appleaccount",
        "com.apple.iCloud",
        "iCloud",
        "com.apple.idms",
        "com.apple.Dataclass.CloudKit",
    ] {
        unsafe { msg_void2(dict, "setObject:forKey:", account, nsstring(key)) };
    }
    if responds(mgr, "setAccounts:") {
        unsafe { msg_void1(mgr, "setAccounts:", dict) };
    }
    is_kind(unsafe { msg0(mgr, "accounts") }, "NSDictionary")
}

fn fetch_devices_with_aida() -> usize {
    let account = apple_account();
    let mgr = aida_manager();
    if mgr.is_null() {
        return 0;
    }
    let mut accounts = unsafe { msg0(mgr, "accounts") };
    if !is_kind(accounts, "NSDictionary") || array_count(unsafe { msg0(accounts, "allKeys") }) == 0
    {
        if !set_aida_accounts(mgr, account) {
            errln("AIDAAccountManager.accounts is not a dictionary");
            return 0;
        }
        accounts = unsafe { msg0(mgr, "accounts") };
    }
    if dump_on() {
        for key in dict_keys(accounts) {
            println!("aida.service={key}");
        }
    }
    let cls = class("AADeviceList");
    if cls.is_null() {
        return 0;
    }
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    if !responds(alloc, "initWithAccountManager:") {
        return 0;
    }
    let list = unsafe { msg1(alloc, "initWithAccountManager:", mgr) };
    if list.is_null() {
        errln("AADeviceList initWithAccountManager: returned nil");
        return 0;
    }
    if responds(list, "_renewCredentials") {
        unsafe { msg_void0(list, "_renewCredentials") };
        runloop_spin(1.0);
    }
    if responds(list, "refreshDeviceList") {
        unsafe { msg_void0(list, "refreshDeviceList") };
    }
    for _ in 0..40 {
        let devices = unsafe { msg0(list, "devices") };
        let n = devices_from_array(devices);
        if n > 0 {
            return n;
        }
        let err = unsafe { msg0(list, "loadError") };
        if !err.is_null() {
            print_nserror("AADeviceList", err);
            break;
        }
        runloop_spin(0.25);
    }
    devices_from_array(unsafe { msg0(list, "devices") })
}

fn print_nserror(tag: &str, err: Id) {
    if err.is_null() {
        return;
    }
    let domain = nsstring_utf8(unsafe { msg0(err, "domain") });
    let code = unsafe { msg0_i(err, "code") };
    errln(&format!("{tag}: {domain} {code} {}", err_desc(err)));
    let info = unsafe { msg0(err, "userInfo") };
    for key in dict_keys(info) {
        let val = value_for_key(info, &key);
        errln(&format!("{tag}.userInfo.{key}={}", nsstring_utf8(val)));
    }
}

fn fill_device_list_context(ctx: Id, account: Id) {
    let alt = account_alt_dsid(account);
    if !alt.is_empty() && responds(ctx, "setAltDSID:") {
        unsafe { msg_void1(ctx, "setAltDSID:", nsstring(&alt)) };
        trace(&format!("ak.ctx.altDSID.len={}", alt.len()));
    } else {
        trace("ak.ctx.altDSID.len=0");
    }
    let username = if !account.is_null() {
        nsstring_utf8(unsafe { msg0(account, "username") })
    } else {
        String::new()
    };
    if !username.is_empty() && responds(ctx, "setUsername:") {
        unsafe { msg_void1(ctx, "setUsername:", nsstring(&username)) };
    }
    if responds(ctx, "setForceFetch:") {
        unsafe { msg_void1(ctx, "setForceFetch:", 1i8) };
    }
    if responds(ctx, "setIncludeFamilyDevices:") {
        unsafe { msg_void1(ctx, "setIncludeFamilyDevices:", 1i8) };
    }
    if responds(ctx, "setIncludeUntrustedDevices:") {
        unsafe { msg_void1(ctx, "setIncludeUntrustedDevices:", 1i8) };
    }
}

fn inspect_ak_response(out: Id) {
    if out.is_null() || !dump_on() {
        return;
    }
    println!(
        "ak.response.class={}",
        nsstring_utf8(unsafe { msg0(out, "className") })
    );
    for key in [
        "devices",
        "deviceList",
        "allDevices",
        "trustedDevices",
        "untrustedDevices",
        "familyDevices",
        "deviceMap",
        "items",
        "payload",
        "error",
        "status",
        "responseCode",
    ] {
        if !responds(out, key) {
            continue;
        }
        let v = unsafe { msg0(out, key) };
        if v.is_null() {
            println!("ak.response.{key}=nil");
            continue;
        }
        if is_kind(v, "NSArray") {
            println!("ak.response.{key}.count={}", array_count(v));
        } else if is_kind(v, "NSDictionary") {
            println!("ak.response.{key}.keys={}", dict_keys(v).join(","));
        } else if is_kind(v, "NSNumber") || is_kind(v, "NSString") {
            println!("ak.response.{key}={}", nsstring_utf8(v));
        } else {
            println!(
                "ak.response.{key}.class={}",
                nsstring_utf8(unsafe { msg0(v, "className") })
            );
        }
    }
}

fn devices_from_ak_result(out: Id) -> usize {
    if out.is_null() {
        return 0;
    }
    inspect_ak_response(out);
    for key in ["devices", "deviceList", "allDevices", "trustedDevices", "items"] {
        if responds(out, key) {
            let n = devices_from_array(unsafe { msg0(out, key) });
            if n > 0 {
                return n;
            }
        }
    }
    if is_kind(out, "NSArray") {
        return devices_from_array(out);
    }
    0
}

fn fetch_ak_devices() -> usize {
    load("/System/Library/PrivateFrameworks/AuthKit.framework/AuthKit");
    let cls = class("AKAppleIDAuthenticationController");
    if cls.is_null() {
        return 0;
    }
    let ctl = alloc_init(cls);
    if ctl.is_null() {
        return 0;
    }
    let account = apple_account();
    let ctx_cls = class("AKDeviceListRequestContext");
    if !ctx_cls.is_null() {
        let ctx = alloc_init(ctx_cls);
        fill_device_list_context(ctx, account);
        if responds(ctl, "deviceListWithContext:error:") {
            let mut err = NIL;
            let out = unsafe { msg2(ctl, "deviceListWithContext:error:", ctx, &mut err as *mut Id) };
            if !err.is_null() {
                print_nserror("AK.deviceListWithContext", err);
            }
            if dump_on() {
                if out.is_null() {
                    trace("ak.deviceListWithContext.out=nil");
                } else {
                    trace(&format!(
                        "ak.deviceListWithContext.out.class={}",
                        nsstring_utf8(unsafe { msg0(out, "className") })
                    ));
                }
            }
            let n = devices_from_ak_result(out);
            trace(&format!("ak.deviceListWithContext.count={n}"));
            if n > 0 || !out.is_null() {
                return n;
            }
        }
        if responds(ctl, "deviceListWithContext:completion:") {
            let mut out = NIL;
            let mut err = NIL;
            let sem = unsafe { dispatch_semaphore_create(0) };
            let sig = CStr::from_bytes_with_nul(b"v@?@@\0").unwrap();
            let block = stack_block(
                invoke_id_id as *const _,
                sig,
                IdIdSlot {
                    a: &mut out,
                    b: &mut err,
                    sem,
                },
            );
            unsafe { msg_void2(ctl, "deviceListWithContext:completion:", ctx, block_id(&block)) };
            if wait_timeout_ns(sem, 12) {
                if !err.is_null() {
                    print_nserror("AK.deviceListWithContext:completion", err);
                }
                let n = devices_from_ak_result(out);
                if n > 0 {
                    return n;
                }
            }
        }
        if responds(ctl, "fetchDeviceListWithContext:completion:") {
            let mut out = NIL;
            let mut err = NIL;
            let sem = unsafe { dispatch_semaphore_create(0) };
            let sig = CStr::from_bytes_with_nul(b"v@?@@\0").unwrap();
            let block = stack_block(
                invoke_id_id as *const _,
                sig,
                IdIdSlot {
                    a: &mut out,
                    b: &mut err,
                    sem,
                },
            );
            unsafe { msg_void2(ctl, "fetchDeviceListWithContext:completion:", ctx, block_id(&block)) };
            if wait_timeout_ns(sem, 12) {
                if !err.is_null() {
                    print_nserror("AK.fetchDeviceListWithContext", err);
                }
                let n = devices_from_ak_result(out);
                if n > 0 {
                    return n;
                }
            }
        }
    }
    let mut out = NIL;
    let mut err = NIL;
    let sem = unsafe { dispatch_semaphore_create(0) };
    let sig = CStr::from_bytes_with_nul(b"v@?@@\0").unwrap();
    let block = stack_block(
        invoke_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut out,
            b: &mut err,
            sem,
        },
    );
    for sel_name in [
        "fetchDeviceListWithCompletion:",
        "deviceListWithCompletion:",
        "trustedDeviceListWithCompletion:",
        "fetchTrustedDeviceListWithCompletion:",
    ] {
        if !responds(ctl, sel_name) {
            continue;
        }
        unsafe { msg_void1(ctl, sel_name, block_id(&block)) };
        if wait_timeout_ns(sem, 12) {
            if !err.is_null() {
                print_nserror(&format!("AK.{sel_name}"), err);
            }
            if !out.is_null() {
                if responds(out, "devices") {
                    return devices_from_array(unsafe { msg0(out, "devices") });
                }
                return devices_from_array(out);
            }
        }
    }
    0
}

fn print_devices() -> i32 {
    load_apple_account_fw();
    if env::var_os("SS2_AAMGMT_DUMP").is_some() {
        dump_account_identity(apple_account());
        dump_methods("AADeviceList");
        dump_methods("AADevice");
        dump_methods("AADeviceListRequest");
        dump_methods("AAAccountManager");
        dump_methods("AIDAAccountManager");
        dump_methods("AIDAServiceOwnersManager");
        dump_methods("AKAppleIDAuthenticationController");
        dump_methods("AKDeviceListResponse");
        dump_methods("AKRemoteDevice");
        dump_methods("AKDevice");
        for name in [
            "AKDeviceListRequestContext",
            "AKDeviceListContext",
            "AKAppleIDAuthenticationContext",
            "AKAuthenticationContext",
        ] {
            dump_methods(name);
        }
    }
    let mut n = fetch_ak_devices();
    if n == 0 {
        n = fetch_devices_with_aida();
    }
    println!("device-count={n}");
    if n == 0 {
        2
    } else {
        0
    }
}

fn load_family_fw() {
    load("/System/Library/PrivateFrameworks/FamilyCircle.framework/FamilyCircle");
    load("/System/Library/PrivateFrameworks/FamilyCircleUI.framework/FamilyCircleUI");
    load("/System/Library/PrivateFrameworks/AppleAccountUI.framework/AppleAccountUI");
    load("/System/Library/PrivateFrameworks/AppleAccount.framework/AppleAccount");
    load("/System/Library/PrivateFrameworks/PersonaKit.framework/PersonaKit");
    load("/System/Library/PrivateFrameworks/ContactsFoundation.framework/ContactsFoundation");
    load("/System/Library/Frameworks/Contacts.framework/Contacts");
    load_apple_account_fw();
}

fn dump_picture_api() {
    let needles = [
        "sharedProfilePictureStoreForAccount:",
        "profilePictureForFamilyMember:",
        "profilePictureForAccount:",
        "fetchProfilePictureForFamilyMember:",
        "profilePictureForFamilyMemberWithFirstName:lastName:email:",
        "setProfilePictureWithContact:",
        "updateProfilePicture",
        "fetchFamilyPhotoWithRequestedSize:fallbackToLocalAddressBook:completionHandler:",
    ];
    each_class(|cls, name| {
        let lname = name.to_ascii_lowercase();
        let name_hit = ["picture", "photo", "likeness", "persona", "avatar", "monogram"]
            .iter()
            .any(|n| lname.contains(n));
        let meta = unsafe { object_getClass(cls as Id) };
        let mut sel_hits: Vec<&str> = Vec::new();
        for sel_name in needles {
            if class_responds(cls, sel_name) || class_responds(meta, sel_name) {
                sel_hits.push(sel_name);
            }
        }
        if name_hit || !sel_hits.is_empty() {
            println!("pic-class={name}");
            for sel_name in &sel_hits {
                println!("pic-sel.{name}={sel_name}");
            }
            if name == "FAProfilePictureStore" || name.contains("AAUIProfilePicture") {
                dump_methods(name);
            }
        }
    });
}

fn print_family_photos() -> i32 {
    load_family_fw();
    if dump_on() {
        dump_picture_api();
        for name in [
            "FAFamilyCircle",
            "FAFamilyMember",
            "FAFetchFamilyCircleRequest",
            "FAFamilyMemberPhotoRequest",
            "AARequest",
            "AAFamilyRequest",
            "FAFamilyRequest",
            "AAUIProfilePictureStore",
        ] {
            dump_methods(name);
        }
    }
    let req = alloc_init(class("FAFetchFamilyCircleRequest"));
    if req.is_null() {
        errln("FAFetchFamilyCircleRequest missing");
        return 2;
    }
    if responds(req, "setDoNotFetchFromServer:") {
        unsafe { msg_void1(req, "setDoNotFetchFromServer:", 1i8) };
    }
    let mut err = NIL;
    let mut circle = unsafe { msg1(req, "fetchCachedFamilyCircle:", &mut err) };
    if circle.is_null() {
        err = NIL;
        circle = unsafe { msg1(req, "fetchFamilyCircleWithError:", &mut err) };
    }
    if circle.is_null() {
        errln(&format!(
            "family circle fetch failed: {}",
            err_desc(err)
        ));
        return 3;
    }
    let mut members = unsafe { msg0(circle, "members") };
    if is_kind(members, "NSSet") {
        members = set_all(members);
    }
    let n = array_count(members);
    println!("family-member-count={n}");
    if n == 0 {
        if dump_on() {
            errln("family circle has 0 members");
        }
    }
    let dest_dir = family_photo_dest_dir();
    let _ = std::fs::create_dir_all(&dest_dir);
    let store = profile_picture_store(circle);
    if store.is_null() {
        errln("FAProfilePictureStore missing");
    } else {
        prefetch_profile_images(store);
    }
    let mut wrote = 0usize;
    for i in 0..n {
        let member = array_at(members, i);
        let alt = if responds(member, "altDSID") {
            nsstring_utf8(unsafe { msg0(member, "altDSID") })
        } else {
            String::new()
        };
        if alt.is_empty() {
            continue;
        }
        let hashed = if responds(member, "hashedDSID") {
            nsstring_utf8(unsafe { msg0(member, "hashedDSID") })
        } else {
            String::new()
        };
        if dump_on() {
            println!(
                "member-meta alt_len={} hashed_len={} is_me={}",
                alt.len(),
                hashed.len(),
                if responds(member, "isMe") {
                    unsafe { msg0_bool(member, "isMe") }
                } else {
                    false
                }
            );
        }
        let Some(bytes) = store_member_photo(store, member, &alt).or_else(|| {
            if store.is_null() {
                fetch_member_photo(member).or_else(|| fetch_photo_request(&alt))
            } else {
                None
            }
        }) else {
            println!("member-photo.{alt}=—");
            continue;
        };
        if bytes.len() < 32 || bytes_are_local_aa_picture(&bytes) {
            println!("member-photo.{alt}=—");
            continue;
        }
        let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "png"
        } else {
            "jpg"
        };
        let dest = dest_dir.join(format!("{alt}.{ext}"));
        if std::fs::write(&dest, &bytes).is_err() {
            continue;
        }
        println!("member-photo.{alt}={}", dest.display());
        wrote += 1;
    }
    println!("member-photo-count={wrote}");
    if wrote == 0 {
        2
    } else {
        0
    }
}

fn bytes_are_local_aa_picture(bytes: &[u8]) -> bool {
    let Some(home) = env::var_os("HOME") else {
        return false;
    };
    let home = std::path::PathBuf::from(home);
    for rel in [
        "Library/Caches",
        "Library/Caches/com.apple.SetupAssistant",
        "Library/Caches/FamilyCircle/Images",
    ] {
        let Ok(entries) = std::fs::read_dir(home.join(rel)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let images = rel.ends_with("FamilyCircle/Images");
            if !images && (!name.starts_with("AAProfilePicture_") || !name.ends_with(".png")) {
                continue;
            }
            if !entry.path().is_file() {
                continue;
            }
            if std::fs::read(entry.path()).ok().as_deref() == Some(bytes) {
                return true;
            }
        }
    }
    false
}

fn profile_picture_store(circle: Id) -> Id {
    let cls = class("FAProfilePictureStore");
    if cls.is_null() {
        return NIL;
    }
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    if !responds(alloc, "initWithFamilyCircle:") {
        return NIL;
    }
    unsafe { msg1(alloc, "initWithFamilyCircle:", circle) }
}

fn prefetch_profile_images(store: Id) {
    if store.is_null() {
        return;
    }
    if dump_on() {
        let cls = class("FAProfilePictureStore");
        for sel_name in [
            "initWithFamilyCircle:",
            "profilePictureForFamilyMember:",
            "profilePictureForFamilyMember:pictureDiameter:",
            "profilePictureForFamilyMemberWithAltDSID:pictureDiameter:",
            "profilePicturesWithDiameter:",
            "fetchProfileImagesWithCompletion:",
            "profileImages",
            "_dataForImage:",
        ] {
            let enc = method_encoding(cls, sel_name, false);
            let cenc = method_encoding(cls, sel_name, true);
            if !enc.is_empty() {
                println!("store-enc.{sel_name}={enc}");
            }
            if !cenc.is_empty() {
                println!("store-cenc.{sel_name}={cenc}");
            }
        }
    }
    if !responds(store, "fetchProfileImagesWithCompletion:") {
        return;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut a = NIL;
    let mut b = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@@@\0").unwrap();
    let block = stack_block(
        invoke_id_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut a,
            b: &mut b,
            sem,
        },
    );
    unsafe {
        msg_void1(store, "fetchProfileImagesWithCompletion:", block_id(&block));
    }
    if !wait_timeout_ns(sem, 15) {
        errln("profile images prefetch timed out");
    } else if dump_on() {
        println!(
            "prefetch done a_null={} b_null={}",
            a.is_null(),
            b.is_null()
        );
    }
}

fn store_member_photo(store: Id, member: Id, alt: &str) -> Option<Vec<u8>> {
    if store.is_null() {
        return None;
    }
    let diam_enc = method_encoding(
        class("FAProfilePictureStore"),
        "profilePictureForFamilyMember:pictureDiameter:",
        false,
    );
    let img = if responds(store, "profilePictureForFamilyMember:pictureDiameter:") {
        if diam_enc.contains('d') {
            unsafe {
                msg2(
                    store,
                    "profilePictureForFamilyMember:pictureDiameter:",
                    member,
                    64.0f64,
                )
            }
        } else {
            unsafe {
                msg2(
                    store,
                    "profilePictureForFamilyMember:pictureDiameter:",
                    member,
                    64u64,
                )
            }
        }
    } else {
        NIL
    };
    let img = if img.is_null() && responds(store, "profilePictureForFamilyMemberWithAltDSID:pictureDiameter:")
    {
        if diam_enc.contains('d')
            || method_encoding(
                class("FAProfilePictureStore"),
                "profilePictureForFamilyMemberWithAltDSID:pictureDiameter:",
                false,
            )
            .contains('d')
        {
            unsafe {
                msg2(
                    store,
                    "profilePictureForFamilyMemberWithAltDSID:pictureDiameter:",
                    nsstring(alt),
                    64.0f64,
                )
            }
        } else {
            unsafe {
                msg2(
                    store,
                    "profilePictureForFamilyMemberWithAltDSID:pictureDiameter:",
                    nsstring(alt),
                    64u64,
                )
            }
        }
    } else {
        img
    };
    let img = if img.is_null() && responds(store, "profilePictureForFamilyMember:") {
        unsafe { msg1(store, "profilePictureForFamilyMember:", member) }
    } else {
        img
    };
    if img.is_null() {
        return None;
    }
    if dump_on() {
        println!("store-img-class={}", class_name(unsafe { object_getClass(img) }));
    }
    if looks_like_nsdata(img) {
        let bytes = nsdata_bytes(img);
        return (bytes.len() >= 32).then_some(bytes);
    }
    let cls = class("FAProfilePictureStore");
    let meta = unsafe { object_getClass(cls as Id) };
    if class_responds(meta, "_dataForImage:") {
        let data = unsafe { msg1(cls as Id, "_dataForImage:", img) };
        if looks_like_nsdata(data) {
            let bytes = nsdata_bytes(data);
            if bytes.len() >= 32 {
                return Some(bytes);
            }
        }
    }
    image_bytes(img)
}

fn looks_like_nsdata(obj: Id) -> bool {
    if obj.is_null() {
        return false;
    }
    let name = class_name(unsafe { object_getClass(obj) });
    name.contains("Data") && !name.contains("Database") && responds(obj, "bytes") && responds(obj, "length")
}

fn family_photo_dest_dir() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join("Library/Caches/FamilyCircle/ss2-member-photos")
}

fn fetch_member_photo(member: Id) -> Option<Vec<u8>> {
    if !responds(member, "fetchFamilyPhotoWithRequestedSize:fallbackToLocalAddressBook:completionHandler:")
    {
        return None;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut photo = NIL;
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@@@\0").unwrap();
    let block = stack_block(
        invoke_id_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut photo,
            b: &mut err,
            sem,
        },
    );
    // Q size, B fallback. Try iCloud first (NO). If empty, caller rejects
    // local 8-ball; we still attempt YES only when SS2_AAMGMT_FAMILY_AB=1.
    let fallback = if env::var_os("SS2_AAMGMT_FAMILY_AB").is_some() {
        1u8
    } else {
        0u8
    };
    unsafe {
        msg_void3(
            member,
            "fetchFamilyPhotoWithRequestedSize:fallbackToLocalAddressBook:completionHandler:",
            64u64,
            fallback,
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 12) {
        errln("family photo timed out");
        return None;
    }
    if photo.is_null() {
        if !err.is_null() {
            errln(&format!("family photo err: {}", err_desc(err)));
        } else {
            errln("family photo empty");
        }
        return None;
    }
    image_bytes(photo)
}

fn contact_image(member: Id) -> Option<Vec<u8>> {
    load("/System/Library/Frameworks/Contacts.framework/Contacts");
    if !responds(member, "contactIncludingImage:") {
        return None;
    }
    let contact = unsafe { msg1(member, "contactIncludingImage:", 1i8) };
    if contact.is_null() {
        return None;
    }
    for sel_name in ["imageData", "thumbnailImageData"] {
        if !responds(contact, sel_name) {
            continue;
        }
        let data = unsafe { msg0(contact, sel_name) };
        if let Some(bytes) = image_bytes(data) {
            if bytes.len() >= 32 {
                return Some(bytes);
            }
        }
    }
    None
}

fn fetch_photo_request(alt: &str) -> Option<Vec<u8>> {
    load("/System/Library/Frameworks/Accounts.framework/Accounts");
    load_family_fw();
    let cls = class("FAFamilyMemberPhotoRequest");
    if cls.is_null() {
        return None;
    }
    let store = alloc_init(class("ACAccountStore"));
    let alloc = unsafe { msg0(cls as Id, "alloc") };
    if !responds(alloc, "initWithMemberAltDSID:accountStore:") {
        return None;
    }
    let req = unsafe { msg2(alloc, "initWithMemberAltDSID:accountStore:", nsstring(alt), store) };
    if req.is_null() || !responds(req, "startRequestWithCompletionHandler:") {
        return None;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut a = NIL;
    let mut b = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@@@\0").unwrap();
    let block = stack_block(
        invoke_id_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut a,
            b: &mut b,
            sem,
        },
    );
    unsafe {
        msg_void1(req, "startRequestWithCompletionHandler:", block_id(&block));
    }
    if !wait_timeout_ns(sem, 12) {
        errln("family photo request timed out");
        return None;
    }
    image_bytes(a).or_else(|| image_bytes(b))
}

fn image_bytes(obj: Id) -> Option<Vec<u8>> {
    if obj.is_null() {
        return None;
    }
    if looks_like_nsdata(obj) || is_kind(obj, "NSData") {
        let bytes = nsdata_bytes(obj);
        return (!bytes.is_empty()).then_some(bytes);
    }
    load("/System/Library/Frameworks/AppKit.framework/AppKit");
    let tiff = if responds(obj, "TIFFRepresentation") {
        unsafe { msg0(obj, "TIFFRepresentation") }
    } else {
        NIL
    };
    if tiff.is_null() {
        return None;
    }
    let rep = unsafe {
        msg1(
            class("NSBitmapImageRep") as Id,
            "imageRepWithData:",
            tiff,
        )
    };
    if rep.is_null() {
        return Some(nsdata_bytes(tiff));
    }
    let png = unsafe {
        msg2(
            rep,
            "representationUsingType:properties:",
            4usize,
            unsafe { msg0(class("NSDictionary") as Id, "dictionary") },
        )
    };
    if png.is_null() {
        return Some(nsdata_bytes(tiff));
    }
    Some(nsdata_bytes(png))
}

fn print_family_home() -> i32 {
    load_family_fw();
    load("/System/Library/PrivateFrameworks/FMF.framework/FMF");
    load("/System/Library/PrivateFrameworks/FMFUI.framework/FMFUI");
    load("/System/Library/PrivateFrameworks/FindMyLocate.framework/FindMyLocate");
    load("/System/Library/PrivateFrameworks/FindMyLocateObjCWrapper.framework/FindMyLocateObjCWrapper");
    if dump_on() {
        each_class(|_cls, name| {
            let low = name.to_ascii_lowercase();
            if low.contains("checklist")
                || low.contains("familyview")
                || name.contains("FMFSession")
                || name.contains("FAFamilyViewContext")
                || low.contains("findmylocate")
                || (low.contains("locate") && low.contains("famil"))
            {
                println!("home-class={name}");
            }
        });
        for name in [
            "FMFSession",
            "FamilyCircleUI.FAFamilyViewContext",
            "FAFamilyCircle",
            "FindMyLocateSession",
            "FindMyLocateObjCWrapper.ObjCBootstrap",
            "FamilyCircleUI.FamilyChecklistStore",
            "FamilyCircleUI.ChecklistStoreCache",
            "FamilyCircleUI.ChecklistStateVars",
        ] {
            dump_methods(name);
        }
    }
    let members = cached_circle_member_count();
    let session = fmf_session();
    let locate = locate_session();
    let token = location_token(locate, members)
        .or_else(|| location_token(session, members))
        .unwrap_or("—");
    println!("location-sharing={token}");
    if dump_on() {
        println!("family-member-count={members}");
        println!(
            "fmf-session={}",
            if session.is_null() { "missing" } else { "ok" }
        );
        println!(
            "locate-session={}",
            if locate.is_null() { "missing" } else { "ok" }
        );
    }
    println!("recommended-count=—");
    0
}

fn location_token(session: Id, members: usize) -> Option<&'static str> {
    if session.is_null() {
        return None;
    }
    let sharing = fmf_bool(
        session,
        &[
            "isMyLocationEnabled",
            "sendMyLocation",
            "isMyLocationSharing",
            "isSharingLocationWithFamily",
            "sharingLocationWithFamily",
        ],
    );
    let handles = fmf_handle_count(session);
    let others = members.saturating_sub(1);
    if dump_on() {
        println!("session-sharing={}", if sharing { "on" } else { "off" });
        println!("session-handles={handles}");
    }
    Some(if others > 0 && handles >= others {
        "all-family"
    } else if sharing {
        "on"
    } else if handles > 0 {
        "on"
    } else {
        "off"
    })
}

fn locate_session() -> Id {
    for name in ["FindMyLocateSession", "FindMyLocate.Session"] {
        let cls = class(name);
        if cls.is_null() {
            continue;
        }
        let meta = unsafe { object_getClass(cls as Id) };
        for sel_name in ["sharedInstance", "sharedSession", "session", "currentSession"] {
            if class_responds(cls, sel_name) || class_responds(meta, sel_name) {
                let session = unsafe { msg0(cls as Id, sel_name) };
                if !session.is_null() {
                    return session;
                }
            }
        }
        let alloc = alloc_init(cls);
        if !alloc.is_null() {
            return alloc;
        }
    }
    NIL
}

fn cached_circle_member_count() -> usize {
    let req = alloc_init(class("FAFetchFamilyCircleRequest"));
    if req.is_null() {
        return 0;
    }
    if responds(req, "setDoNotFetchFromServer:") {
        unsafe { msg_void1(req, "setDoNotFetchFromServer:", 1i8) };
    }
    let mut err = NIL;
    let mut circle = unsafe { msg1(req, "fetchCachedFamilyCircle:", &mut err) };
    if circle.is_null() {
        return 0;
    }
    let mut members = unsafe { msg0(circle, "members") };
    if is_kind(members, "NSSet") {
        members = set_all(members);
    }
    array_count(members)
}

fn fmf_session() -> Id {
    let cls = class("FMFSession");
    if cls.is_null() {
        return NIL;
    }
    let meta = unsafe { object_getClass(cls as Id) };
    for sel_name in ["sharedInstance", "sharedSession", "session"] {
        if class_responds(cls, sel_name) || class_responds(meta, sel_name) {
            let session = unsafe { msg0(cls as Id, sel_name) };
            if !session.is_null() {
                return session;
            }
        }
    }
    NIL
}

fn fmf_bool(obj: Id, names: &[&str]) -> bool {
    for name in names {
        if responds(obj, name) {
            return unsafe { msg0_bool(obj, name) };
        }
    }
    false
}

fn fmf_handle_count(session: Id) -> usize {
    for name in [
        "cachedFriendsSharingLocationsWithMe",
        "cachedFriendsSharingLocationWithMe",
        "cachedFriendsFollowingMyLocation",
        "cachedGetHandlesSharingLocationsWithMe",
        "getHandlesSharingLocationsWithMe",
        "cachedGetHandlesFollowingMyLocation",
        "getHandlesFollowingMyLocation",
        "handlesSharingLocationsWithMe",
        "allLocations",
    ] {
        if !responds(session, name) {
            continue;
        }
        let set = unsafe { msg0(session, name) };
        if set.is_null() {
            continue;
        }
        if is_kind(set, "NSSet") {
            return set_count(set);
        }
        return array_count(set);
    }
    0
}

/// Same IDMS key Settings `PrivacyAnalyticsService.updateICloudAnalytics` writes
/// via `AKAppleIDAuthenticationController.setConfigurationInfo:…`.
const ICLOUD_ANALYTICS_KEY: &str = "com.apple.idms.config.privacy.icloud.data";

fn ak_controller() -> Id {
    load_apple_account_fw();
    let cls = class("AKAppleIDAuthenticationController");
    if cls.is_null() {
        errln("AKAppleIDAuthenticationController missing");
        return NIL;
    }
    alloc_init(cls)
}

fn parse_icloud_on(raw: &str) -> Option<bool> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    match t {
        "1" | "true" | "YES" | "on" => Some(true),
        "0" | "false" | "NO" | "off" => Some(false),
        _ => None,
    }
}

fn local_icloud_analytics(account: Id) -> Option<bool> {
    let raw = account_property(account, ICLOUD_ANALYTICS_KEY);
    parse_icloud_on(&raw)
}

fn read_icloud_analytics_ak(alt: &str) -> Option<bool> {
    if alt.is_empty() {
        return None;
    }
    let ctl = ak_controller();
    if ctl.is_null() {
        return None;
    }
    let ids = unsafe {
        msg1(
            class("NSArray") as Id,
            "arrayWithObject:",
            nsstring(ICLOUD_ANALYTICS_KEY),
        )
    };
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut info = NIL;
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@@\0").unwrap();
    let block = stack_block(
        invoke_id_id as *const _,
        sig,
        IdIdSlot {
            a: &mut info,
            b: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void3(
            ctl,
            "configurationInfoWithIdentifiers:forAltDSID:completion:",
            ids,
            nsstring(alt),
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 15) {
        errln("configurationInfo timed out");
        return None;
    }
    if !err.is_null() {
        errln(&format!("configurationInfo: {}", err_desc(err)));
    }
    if info.is_null() {
        return None;
    }
    // NSDictionary keyed by identifier, or a bare string/number.
    if is_kind(info, "NSDictionary") {
        let v = value_for_key(info, ICLOUD_ANALYTICS_KEY);
        let s = if v.is_null() {
            // Sometimes the only value is under an arbitrary key.
            let keys = dict_keys(info);
            if keys.len() == 1 {
                nsstring_utf8(value_for_key(info, &keys[0]))
            } else {
                String::new()
            }
        } else {
            nsstring_utf8(v)
        };
        return parse_icloud_on(&s);
    }
    parse_icloud_on(&nsstring_utf8(info))
}

fn set_icloud_analytics_ak(alt: &str, on: bool) -> i32 {
    if alt.is_empty() {
        errln("altDSID missing");
        return 2;
    }
    let ctl = ak_controller();
    if ctl.is_null() {
        return 3;
    }
    let val = if on { "1" } else { "0" };
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut ok = 1i8;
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
        msg_void4(
            ctl,
            "setConfigurationInfo:forIdentifier:forAltDSID:completion:",
            nsstring(val),
            nsstring(ICLOUD_ANALYTICS_KEY),
            nsstring(alt),
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 25) {
        errln("setConfigurationInfo timed out");
        return 4;
    }
    if ok == 0 {
        errln(&format!("setConfigurationInfo failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn print_icloud_analytics() -> i32 {
    let account = apple_account();
    if account.is_null() {
        errln("no Apple Account");
        return 2;
    }
    // Accounts mirror of IDMS key (Settings reads this after updateICloudAnalytics).
    let raw = account_property(account, ICLOUD_ANALYTICS_KEY);
    match parse_icloud_on(&raw) {
        Some(true) => println!("analytics-share-icloud=on"),
        Some(false) => println!("analytics-share-icloud=off"),
        None => {
            errln(&format!(
                "icloud analytics state unknown (raw_len={})",
                raw.len()
            ));
            return 5;
        }
    }
    if dump_on() {
        println!("altDSID.len={}", account_alt_dsid(account).len());
        println!("raw={raw}");
    }
    0
}

fn set_icloud_analytics(on: bool) -> i32 {
    let account = apple_account();
    if account.is_null() {
        errln("no Apple Account");
        return 2;
    }
    let alt = account_alt_dsid(account);
    // Prefer AuthKit IDMS write (same path as PrivacyAnalyticsService).
    let rc = set_icloud_analytics_ak(&alt, on);
    if rc == 0 {
        let _ = print_icloud_analytics();
        return 0;
    }
    // Fallback: ACAccount property + saveAccount (may leave IDMS stale).
    errln("AuthKit setConfigurationInfo failed; trying ACAccount saveAccount");
    let val = if on { "1" } else { "0" };
    if responds(account, "setAccountProperty:forKey:") {
        unsafe {
            msg_void2(
                account,
                "setAccountProperty:forKey:",
                nsstring(val),
                nsstring(ICLOUD_ANALYTICS_KEY),
            );
        }
    } else {
        errln("setAccountProperty:forKey: missing");
        return 3;
    }
    let store = account_store();
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut ok = 1i8;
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
        msg_void2(
            store,
            "saveAccount:withCompletionHandler:",
            account,
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 15) {
        errln("saveAccount timed out");
        return 4;
    }
    if ok == 0 {
        errln(&format!("saveAccount failed: {}", err_desc(err)));
        return 3;
    }
    let _ = print_icloud_analytics();
    0
}

fn usage() {
    errln(
        "usage: ss2-aamgmt status | devices | family-photos | family-home | icloud-analytics [on|off] | set <dataclass> on|off",
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    let rc = match args[1].as_str() {
        "status" => print_status(),
        "devices" => print_devices(),
        "family-photos" => print_family_photos(),
        "family-home" => print_family_home(),
        "icloud-analytics" if args.len() == 2 => print_icloud_analytics(),
        "icloud-analytics" if args.len() >= 3 => {
            let on = args[2] == "on" || args[2] == "1";
            if !on && args[2] != "off" && args[2] != "0" {
                errln("value must be on or off");
                1
            } else {
                set_icloud_analytics(on)
            }
        }
        "set" if args.len() >= 4 => {
            let on = args[3] == "on" || args[3] == "1";
            if !on && args[3] != "off" && args[3] != "0" {
                errln("value must be on or off");
                1
            } else {
                set_dataclass(&args[2], on)
            }
        }
        _ => {
            usage();
            1
        }
    };
    std::process::exit(rc);
}
