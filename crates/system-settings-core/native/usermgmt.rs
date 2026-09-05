//! Entitled Users & Groups helper. Same ADM* types Settings uses.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::{c_char, CString};

extern "C" {
    fn ss2_write_glyph_jpeg(
        glyph: *const c_char,
        style: *const c_char,
        monogram: i32,
        dest: *const c_char,
    ) -> i32;
}

fn load_runtime() {
    load("/System/Library/PrivateFrameworks/SystemAdministration.framework/SystemAdministration");
}

fn adm_user() -> Class {
    class("ADMUser")
}

fn login_prefs() -> Id {
    let cls = class("ADMLoginPrefs");
    if cls.is_null() {
        return NIL;
    }
    unsafe { msg0(cls as Id, "sharedLoginPrefs") }
}

fn is_display_user(user: Id) -> bool {
    if user.is_null() {
        return false;
    }
    let name = unsafe { msg0(user, "name") };
    let raw = nsstring_utf8(name);
    if raw.is_empty() || raw.starts_with('_') {
        return false;
    }
    if unsafe { msg0_bool(user, "isHidden") || msg0_bool(user, "isGuestUser") } {
        return false;
    }
    let uid = unsafe { msg0_i(user, "userID") };
    if uid < 500 {
        return false;
    }
    let cls = adm_user();
    if responds(cls as Id, "shouldDisplayUser:") {
        return unsafe { msg1_bool(cls as Id, "shouldDisplayUser:", user) };
    }
    true
}

fn find_user(name: &str) -> Id {
    let cls = adm_user();
    if cls.is_null() || name.is_empty() {
        return NIL;
    }
    unsafe { msg2(cls as Id, "findUserByName:searchParent:", nsstring(name), 0i8) }
}

fn print_status() -> i32 {
    let guest_cls = class("ADMGuestUserConfig");
    let guest = if guest_cls.is_null() {
        false
    } else {
        unsafe { msg0_bool(guest_cls as Id, "isGuestEnabled") }
    };
    let prefs = login_prefs();
    let auto_user = if prefs.is_null() {
        NIL
    } else {
        unsafe { msg0(prefs, "automaticLoginUser") }
    };
    let filevault = responds(adm_user() as Id, "isBootVolumeAPFSFDE")
        && unsafe { msg0_bool(adm_user() as Id, "isBootVolumeAPFSFDE") };
    let current = unsafe { msg0(adm_user() as Id, "currentUser") };
    let current_name = if current.is_null() {
        String::new()
    } else {
        nsstring_utf8(unsafe { msg0(current, "name") })
    };
    println!("guest={}", if guest { 1 } else { 0 });
    println!(
        "automatic-login={}",
        if auto_user.is_null() {
            "off".into()
        } else {
            nsstring_utf8(auto_user)
        }
    );
    println!("filevault={}", if filevault { 1 } else { 0 });
    let users = unsafe { msg0(adm_user() as Id, "allLocalUsers") };
    let mut index = 0usize;
    for i in 0..array_count(users) {
        let user = array_at(users, i);
        if !is_display_user(user) {
            continue;
        }
        let name = nsstring_utf8(unsafe { msg0(user, "name") });
        let full = nsstring_utf8(unsafe { msg0(user, "fullName") });
        let uid = unsafe { msg0_i(user, "userID") };
        let admin = unsafe { msg0_bool(user, "isAdministrator") };
        let is_current = !current_name.is_empty() && name == current_name;
        println!("user.{index}={name}");
        println!("user.{index}.full-name={full}");
        println!("user.{index}.uid={uid}");
        println!("user.{index}.admin={}", if admin { 1 } else { 0 });
        println!("user.{index}.current={}", if is_current { 1 } else { 0 });
        println!(
            "user.{index}.kind={}",
            if admin { "admin" } else { "standard" }
        );
        let picture = if responds(user, "picturePath") {
            nsstring_utf8(unsafe { msg0(user, "picturePath") })
        } else {
            String::new()
        };
        println!("user.{index}.picture={picture}");
        index += 1;
    }
    println!("user-count={index}");
    let groups = {
        let cls = class("ADMGroup");
        if cls.is_null() {
            NIL
        } else {
            unsafe { msg0(cls as Id, "allLocalGroups") }
        }
    };
    let mut gindex = 0usize;
    for i in 0..array_count(groups) {
        let group = array_at(groups, i);
        let name = nsstring_utf8(unsafe { msg0(group, "name") });
        if name.is_empty() || name.starts_with('_') {
            continue;
        }
        let gid = if responds(group, "gid") {
            unsafe { msg0_i(group, "gid") }
        } else {
            -1
        };
        if gid < 500 && gid != 80 {
            continue;
        }
        println!("group.{gindex}={name}");
        println!("group.{gindex}.gid={gid}");
        gindex += 1;
    }
    println!("group-count={gindex}");
    0
}

fn set_guest(on: bool) -> i32 {
    let cls = class("ADMGuestUserConfig");
    if cls.is_null() {
        errln("ADMGuestUserConfig missing");
        return 2;
    }
    unsafe { msg_void1(cls as Id, "setGuestEnabled:", on as i8) };
    if responds(cls as Id, "syncGuestState") {
        unsafe { msg_void0(cls as Id, "syncGuestState") };
    }
    0
}

fn set_autologin(name: &str, password: &str) -> i32 {
    let prefs = login_prefs();
    if prefs.is_null() {
        errln("ADMLoginPrefs missing");
        return 2;
    }
    let filevault = responds(adm_user() as Id, "isBootVolumeAPFSFDE")
        && unsafe { msg0_bool(adm_user() as Id, "isBootVolumeAPFSFDE") };
    let off = name == "off" || name.is_empty();
    if !off && filevault {
        errln("Automatic login can’t be turned on because FileVault is enabled.");
        return 3;
    }
    let user = if off { NIL } else { nsstring(name) };
    let pass = if off { NIL } else { nsstring(password) };
    unsafe { msg_void2(prefs, "setAutomaticLoginUser:password:", user, pass) };
    0
}

fn set_full_name(name: &str, full: &str) -> i32 {
    let user = find_user(name);
    if user.is_null() {
        errln(&format!("user not found: {name}"));
        return 3;
    }
    unsafe { msg_void1(user, "setFullName:", nsstring(full)) };
    if !unsafe { msg0_bool(user, "commitChanges") } {
        errln("setFullName commit failed");
        return 3;
    }
    0
}

fn admin_count() -> usize {
    let users = unsafe { msg0(adm_user() as Id, "allLocalUsers") };
    let mut n = 0usize;
    for i in 0..array_count(users) {
        let user = array_at(users, i);
        if is_display_user(user) && unsafe { msg0_bool(user, "isAdministrator") } {
            n += 1;
        }
    }
    n
}

fn set_admin(name: &str, on: bool) -> i32 {
    let user = find_user(name);
    if user.is_null() {
        errln(&format!("user not found: {name}"));
        return 3;
    }
    if !on && unsafe { msg0_bool(user, "isAdministrator") } && admin_count() <= 1 {
        errln(&format!(
            "You cannot remove the user “{name}” from administrators."
        ));
        return 3;
    }
    unsafe { msg_void1(user, "setAdministrator:", on as i8) };
    if !unsafe { msg0_bool(user, "commitChanges") } {
        errln("setAdministrator commit failed");
        return 3;
    }
    0
}

fn add_user(name: &str, full: &str, password: &str, admin: bool) -> i32 {
    let cls = adm_user();
    if cls.is_null() {
        errln("ADMUser missing");
        return 2;
    }
    if !unsafe { msg1_bool(cls as Id, "isUnixNameValid:", nsstring(name)) } {
        errln("Name is not available.");
        return 3;
    }
    let unique = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, Id, i8) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(
            cls as Id,
            sel("isUserNameUnique:searchParent:"),
            nsstring(name),
            0,
        )
    };
    if unique == 0 {
        errln("Name is not available.");
        return 3;
    }
    let user = unsafe { msg0(cls as Id, "newUser") };
    if user.is_null() {
        errln("newUser failed");
        return 3;
    }
    unsafe { msg_void1(user, "setName:", nsstring(name)) };
    if !full.is_empty() {
        unsafe { msg_void1(user, "setFullName:", nsstring(full)) };
    }
    if !password.is_empty() {
        unsafe { msg_void1(user, "setPassword:", nsstring(password)) };
    } else {
        unsafe { msg_void0(user, "setNoLoginPassword") };
    }
    unsafe { msg_void1(user, "setAdministrator:", admin as i8) };
    unsafe { msg_void0(user, "createHomeDirectory") };
    if !unsafe { msg0_bool(user, "commitChanges") } {
        errln("create user commit failed");
        return 3;
    }
    if find_user(name).is_null() {
        errln("create user did not persist");
        return 3;
    }
    0
}

fn remove_user(name: &str) -> i32 {
    let current = unsafe { msg0(adm_user() as Id, "currentUser") };
    let current_name = if current.is_null() {
        String::new()
    } else {
        nsstring_utf8(unsafe { msg0(current, "name") })
    };
    if current_name == name {
        errln("cannot delete the logged-in user");
        return 3;
    }
    let user = find_user(name);
    if user.is_null() {
        errln(&format!("user not found: {name}"));
        return 3;
    }
    if unsafe { msg0_bool(user, "isAdministrator") } && admin_count() <= 1 {
        errln("You cannot delete the only administrator on this computer.");
        return 3;
    }
    unsafe { msg_void0(user, "deleteUser") };
    0
}

fn set_picture_path(name: &str, path: &str) -> i32 {
    let user = find_user(name);
    if user.is_null() {
        errln(&format!("user not found: {name}"));
        return 3;
    }
    if !std::path::Path::new(path).is_file() {
        errln(&format!("picture file missing: {path}"));
        return 3;
    }
    let image = unsafe {
        msg1(
            msg0(class("NSImage") as Id, "alloc"),
            "initWithContentsOfFile:",
            nsstring(path),
        )
    };
    let _ = image;
    if !image.is_null() {
        unsafe { msg_void1(user, "setPicture:", image) };
        if responds(user, "setPictureImmideately:") {
            unsafe { msg_void1(user, "setPictureImmideately:", image) };
        }
    }
    unsafe { msg_void1(user, "setPicturePath:", nsstring(path)) };
    if responds(user, "setPicturePathImmideately:") {
        unsafe { msg_void1(user, "setPicturePathImmideately:", nsstring(path)) };
    }
    let _ = unsafe { msg0_bool(user, "commitChanges") };
    let now = unsafe { msg0(user, "picturePath") };
    if now.is_null() || nsstring_utf8(now) != path {
        errln("setPicture did not persist");
        return 3;
    }
    0
}

fn set_picture_glyph(name: &str, glyph: &str, style: &str, monogram: bool) -> i32 {
    let dest = std::env::temp_dir().join(format!("ss2-picture-{name}.jpg"));
    let dest_s = dest.to_string_lossy();
    let g = CString::new(glyph).unwrap();
    let s = CString::new(style).unwrap();
    let d = CString::new(dest_s.as_bytes()).unwrap();
    let rc = unsafe { ss2_write_glyph_jpeg(g.as_ptr(), s.as_ptr(), monogram as i32, d.as_ptr()) };
    if rc != 0 {
        errln("failed to rasterize picture");
        return 3;
    }
    set_picture_path(name, &dest_s)
}

fn usage() {
    errln("ss2-usermgmt status");
    errln("ss2-usermgmt guest on|off");
    errln("ss2-usermgmt automatic-login off|<user> [password]");
    errln("ss2-usermgmt full-name <user> <name>");
    errln("ss2-usermgmt admin <user> on|off");
    errln("ss2-usermgmt add <user> <full-name> <password> [admin|standard]");
    errln("ss2-usermgmt remove <user>");
    errln("ss2-usermgmt picture-set <user> <path>");
    errln("ss2-usermgmt picture-emoji <user> <emoji> <style>");
    errln("ss2-usermgmt picture-monogram <user> <letters> <style>");
}

fn main() {
    load_runtime();
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    let rc = match args[1].as_str() {
        "status" => print_status(),
        "guest" if args.len() >= 3 => set_guest(args[2] == "on"),
        "automatic-login" if args.len() >= 3 => {
            set_autologin(&args[2], args.get(3).map(String::as_str).unwrap_or(""))
        }
        "full-name" if args.len() >= 4 => set_full_name(&args[2], &args[3]),
        "admin" if args.len() >= 4 => set_admin(&args[2], args[3] == "on"),
        "add" if args.len() >= 5 => {
            let admin = args.get(5).map(|s| s.as_str()) == Some("admin");
            add_user(&args[2], &args[3], &args[4], admin)
        }
        "remove" if args.len() >= 3 => remove_user(&args[2]),
        "picture-set" if args.len() >= 4 => set_picture_path(&args[2], &args[3]),
        "picture-emoji" if args.len() >= 5 => set_picture_glyph(&args[2], &args[3], &args[4], false),
        "picture-monogram" if args.len() >= 5 => {
            set_picture_glyph(&args[2], &args[3], &args[4], true)
        }
        _ => {
            errln("ss2-usermgmt: unknown command");
            1
        }
    };
    std::process::exit(rc);
}
