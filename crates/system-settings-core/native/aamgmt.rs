//! Entitled Apple Account helper. Same ACAccountStore path as Settings.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::CStr;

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

fn usage() {
    errln("usage: ss2-aamgmt status | set <dataclass> on|off");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    let rc = match args[1].as_str() {
        "status" => print_status(),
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
