//! Shared libobjc / Foundation FFI for entitled helper binaries.
//! Compiled into each helper via `#[path]` — not the settings crate.

#![allow(dead_code, non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr;

pub type Id = *mut c_void;
pub type Sel = *const c_void;
pub type Class = *mut c_void;
pub type Sem = *mut c_void;

pub const NIL: Id = ptr::null_mut();

const BLOCK_HAS_COPY_DISPOSE: i32 = 1 << 25;
const BLOCK_HAS_SIGNATURE: i32 = 1 << 30;
const BLOCK_IS_GLOBAL: i32 = 1 << 28;

#[link(name = "objc")]
extern "C" {
    pub fn objc_getClass(name: *const c_char) -> Class;
    pub fn sel_registerName(name: *const c_char) -> Sel;
    pub fn objc_msgSend();
    pub fn objc_allocateClassPair(superclass: Class, name: *const c_char, extra: usize) -> Class;
    pub fn objc_registerClassPair(cls: Class);
    pub fn class_addMethod(cls: Class, name: Sel, imp: *const c_void, types: *const c_char) -> i8;
    pub fn class_addIvar(
        cls: Class,
        name: *const c_char,
        size: usize,
        align: u8,
        types: *const c_char,
    ) -> i8;
    pub fn object_setInstanceVariable(obj: Id, name: *const c_char, value: *mut c_void) -> *mut c_void;
    pub fn object_getInstanceVariable(obj: Id, name: *const c_char, out: *mut *mut c_void) -> *mut c_void;
    pub fn class_copyMethodList(cls: Class, out_count: *mut u32) -> *mut *mut c_void;
    pub fn method_getName(method: *mut c_void) -> Sel;
    pub fn method_getTypeEncoding(method: *mut c_void) -> *const c_char;
    pub fn sel_getName(name: Sel) -> *const c_char;
    pub fn object_getClass(obj: Id) -> Class;
    pub fn objc_copyClassList(out_count: *mut u32) -> *mut Class;
    pub fn class_getName(cls: Class) -> *const c_char;
    pub fn class_respondsToSelector(cls: Class, name: Sel) -> i8;
    pub fn class_getInstanceMethod(cls: Class, name: Sel) -> *mut c_void;
    pub fn class_getClassMethod(cls: Class, name: Sel) -> *mut c_void;
}

#[link(name = "System", kind = "dylib")]
extern "C" {
    pub fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    pub fn getuid() -> u32;
    pub fn pthread_main_np() -> c_int;
    pub fn dispatch_semaphore_create(value: isize) -> Sem;
    pub fn dispatch_semaphore_signal(sem: Sem) -> isize;
    pub fn dispatch_semaphore_wait(sem: Sem, timeout: u64) -> isize;
    pub fn dispatch_time(when: u64, delta: i64) -> u64;
    pub static mut _dispatch_main_q: u8;
    // libSystem declares `open` variadic and std links it that way. A fixed
    // 3-argument declaration now trips `invalid_runtime_symbol_definitions`
    // (rustc 1.100+), so mirror the C prototype and pass the mode variadically.
    pub fn open(path: *const c_char, oflag: c_int, ...) -> c_int;
    pub fn flock(fd: c_int, op: c_int) -> c_int;
    pub fn close(fd: c_int) -> c_int;
    pub fn signal(sig: c_int, handler: Option<unsafe extern "C" fn(c_int)>) -> *mut c_void;
}

extern "C" {
    pub fn NSUserName() -> Id;
    pub static _NSConcreteStackBlock: [u8; 32];
    pub static _NSConcreteGlobalBlock: [u8; 32];
}

pub const RTLD_NOW: c_int = 2;
pub const DISPATCH_TIME_NOW: u64 = 0;
pub const DISPATCH_TIME_FOREVER: u64 = !0;
pub const NSEC_PER_SEC: i64 = 1_000_000_000;
pub const O_RDWR: c_int = 2;
pub const O_CREAT: c_int = 0x200;
pub const LOCK_EX: c_int = 2;
pub const LOCK_NB: c_int = 4;
pub const SIGINT: c_int = 2;
pub const SIGTERM: c_int = 15;

pub fn sel(name: &str) -> Sel {
    let c = CString::new(name).unwrap();
    unsafe { sel_registerName(c.as_ptr()) }
}

pub fn class(name: &str) -> Class {
    let c = CString::new(name).unwrap();
    unsafe { objc_getClass(c.as_ptr()) }
}

pub fn class_name(cls: Class) -> String {
    if cls.is_null() {
        return String::new();
    }
    unsafe {
        let p = class_getName(cls);
        if p.is_null() {
            return String::new();
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

pub fn method_encoding(cls: Class, name: &str, class_method: bool) -> String {
    if cls.is_null() {
        return String::new();
    }
    let m = unsafe {
        if class_method {
            class_getClassMethod(cls, sel(name))
        } else {
            class_getInstanceMethod(cls, sel(name))
        }
    };
    if m.is_null() {
        return String::new();
    }
    unsafe {
        let enc = method_getTypeEncoding(m);
        if enc.is_null() {
            String::new()
        } else {
            CStr::from_ptr(enc).to_string_lossy().into_owned()
        }
    }
}

pub fn class_responds(cls: Class, name: &str) -> bool {
    if cls.is_null() {
        return false;
    }
    unsafe { class_respondsToSelector(cls, sel(name)) != 0 }
}

pub fn each_class(mut visit: impl FnMut(Class, &str)) {
    let mut n = 0u32;
    let list = unsafe { objc_copyClassList(&mut n) };
    if list.is_null() {
        return;
    }
    for i in 0..n as usize {
        let cls = unsafe { *list.add(i) };
        let name = class_name(cls);
        if !name.is_empty() {
            visit(cls, &name);
        }
    }
    unsafe { free(list as *mut c_void) };
}

extern "C" {
    fn free(p: *mut c_void);
}

pub fn load(path: &str) {
    let c = CString::new(path).unwrap();
    unsafe {
        dlopen(c.as_ptr(), RTLD_NOW);
    }
}

#[link(name = "Foundation", kind = "framework")]
extern "C" {
    static NSDefaultRunLoopMode: Id;
}

pub unsafe fn msg0(obj: Id, name: &str) -> Id {
    let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name))
}

pub unsafe fn msg1<A>(obj: Id, name: &str, a: A) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, A) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a)
}

pub unsafe fn msg2<A, B>(obj: Id, name: &str, a: A, b: B) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, A, B) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b)
}

pub unsafe fn msg3<A, B, C>(obj: Id, name: &str, a: A, b: B, c: C) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b, c)
}

pub unsafe fn msg0_bool(obj: Id, name: &str) -> bool {
    let f: unsafe extern "C" fn(Id, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name)) != 0
}

pub unsafe fn msg1_bool<A>(obj: Id, name: &str, a: A) -> bool {
    let f: unsafe extern "C" fn(Id, Sel, A) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a) != 0
}

pub unsafe fn msg0_i(obj: Id, name: &str) -> isize {
    let f: unsafe extern "C" fn(Id, Sel) -> isize = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name))
}

pub unsafe fn msg1_i<A>(obj: Id, name: &str, a: A) -> isize {
    let f: unsafe extern "C" fn(Id, Sel, A) -> isize = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a)
}

pub unsafe fn msg_void0(obj: Id, name: &str) {
    let f: unsafe extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name));
}

pub unsafe fn msg_void1<A>(obj: Id, name: &str, a: A) {
    let f: unsafe extern "C" fn(Id, Sel, A) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a);
}

pub unsafe fn msg_void2<A, B>(obj: Id, name: &str, a: A, b: B) {
    let f: unsafe extern "C" fn(Id, Sel, A, B) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b);
}

pub unsafe fn msg_void3<A, B, C>(obj: Id, name: &str, a: A, b: B, c: C) {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b, c);
}

pub unsafe fn msg_void4<A, B, C, D>(obj: Id, name: &str, a: A, b: B, c: C, d: D) {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C, D) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b, c, d);
}

pub unsafe fn msg_void5<A, B, C, D, E>(obj: Id, name: &str, a: A, b: B, c: C, d: D, e: E) {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C, D, E) =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a, b, c, d, e);
}

pub fn responds(obj: Id, name: &str) -> bool {
    if obj.is_null() {
        return false;
    }
    unsafe { msg1_bool(obj, "respondsToSelector:", sel(name)) }
}

pub fn is_kind(obj: Id, cls: &str) -> bool {
    if obj.is_null() {
        return false;
    }
    let c = class(cls);
    if c.is_null() {
        return false;
    }
    unsafe { msg1_bool(obj, "isKindOfClass:", c) }
}

pub fn nsstring(s: &str) -> Id {
    let c = CString::new(s).unwrap();
    unsafe { msg1(class("NSString") as Id, "stringWithUTF8String:", c.as_ptr()) }
}

pub fn nsstring_utf8(obj: Id) -> String {
    if obj.is_null() {
        return String::new();
    }
    unsafe {
        let desc = if is_kind(obj, "NSString") {
            obj
        } else {
            msg0(obj, "description")
        };
        let p = msg0(desc, "UTF8String") as *const c_char;
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

pub fn nsstring_len(obj: Id) -> usize {
    if obj.is_null() {
        return 0;
    }
    unsafe { msg0_i(obj, "length") as usize }
}

pub fn nsdata_utf8(s: &str) -> Id {
    let bytes = s.as_bytes();
    unsafe {
        msg2(
            class("NSData") as Id,
            "dataWithBytes:length:",
            bytes.as_ptr(),
            bytes.len(),
        )
    }
}

pub fn nsdata_len(obj: Id) -> usize {
    if obj.is_null() {
        return 0;
    }
    unsafe { msg0_i(obj, "length") as usize }
}

pub fn nsdata_bytes(obj: Id) -> Vec<u8> {
    let n = nsdata_len(obj);
    if n == 0 || obj.is_null() {
        return Vec::new();
    }
    let p = unsafe { msg0(obj, "bytes") } as *const u8;
    if p.is_null() {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(p, n).to_vec() }
}

pub fn nsnumber_uid(uid: u32) -> Id {
    unsafe { msg1(class("NSNumber") as Id, "numberWithUnsignedInt:", uid) }
}

pub fn alloc_init(cls: Class) -> Id {
    if cls.is_null() {
        return NIL;
    }
    unsafe { msg0(msg0(cls as Id, "alloc"), "init") }
}

pub fn class_new(cls: Class) -> Id {
    if cls.is_null() {
        return NIL;
    }
    unsafe { msg0(cls as Id, "new") }
}

pub fn array_count(arr: Id) -> usize {
    if arr.is_null() {
        return 0;
    }
    unsafe { msg0_i(arr, "count") as usize }
}

pub fn array_at(arr: Id, i: usize) -> Id {
    unsafe { msg1(arr, "objectAtIndex:", i) }
}

pub fn set_count(set: Id) -> usize {
    if set.is_null() {
        return 0;
    }
    unsafe { msg0_i(set, "count") as usize }
}

pub fn set_all(set: Id) -> Id {
    if set.is_null() {
        return NIL;
    }
    unsafe { msg0(set, "allObjects") }
}

pub fn value_for_key(obj: Id, key: &str) -> Id {
    if obj.is_null() {
        return NIL;
    }
    unsafe { msg1(obj, "valueForKey:", nsstring(key)) }
}

pub fn err_desc(err: Id) -> String {
    if err.is_null() {
        return "unknown".into();
    }
    let loc = unsafe { msg0(err, "localizedDescription") };
    let s = nsstring_utf8(if loc.is_null() { err } else { loc });
    if s.is_empty() {
        nsstring_utf8(err)
    } else {
        s
    }
}

pub fn runloop_spin(seconds: f64) {
    unsafe {
        let rl = msg0(class("NSRunLoop") as Id, "currentRunLoop");
        let date = msg1(
            class("NSDate") as Id,
            "dateWithTimeIntervalSinceNow:",
            seconds,
        );
        let f: unsafe extern "C" fn(Id, Sel, Id, Id) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(rl, sel("runMode:beforeDate:"), NSDefaultRunLoopMode, date);
    }
}

pub fn wait_or_spin(sem: Sem, on_main: bool) {
    if on_main {
        while unsafe { dispatch_semaphore_wait(sem, DISPATCH_TIME_NOW) } != 0 {
            runloop_spin(0.05);
        }
    } else {
        unsafe {
            dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);
        }
    }
}

pub fn wait_timeout_ns(sem: Sem, secs: i64) -> bool {
    if unsafe { pthread_main_np() != 0 } {
        let slices = (secs * 20).max(1);
        for _ in 0..slices {
            if unsafe { dispatch_semaphore_wait(sem, DISPATCH_TIME_NOW) } == 0 {
                return true;
            }
            runloop_spin(0.05);
        }
        false
    } else {
        unsafe {
            let t = dispatch_time(DISPATCH_TIME_NOW, secs * NSEC_PER_SEC);
            dispatch_semaphore_wait(sem, t) == 0
        }
    }
}

#[repr(C)]
pub struct BlockDesc {
    pub reserved: usize,
    pub size: usize,
    pub copy: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub dispose: Option<unsafe extern "C" fn(*mut c_void)>,
    pub signature: *const c_char,
}

#[repr(C)]
pub struct Block<T> {
    pub isa: *const c_void,
    pub flags: i32,
    pub reserved: i32,
    pub invoke: *const c_void,
    pub descriptor: *const BlockDesc,
    pub data: T,
}

unsafe extern "C" fn block_copy(_dst: *mut c_void, _src: *mut c_void) {}
unsafe extern "C" fn block_dispose(_blk: *mut c_void) {}

pub fn stack_block<T>(invoke: *const c_void, signature: &'static CStr, data: T) -> Block<T> {
    let desc = Box::leak(Box::new(BlockDesc {
        reserved: 0,
        size: std::mem::size_of::<Block<T>>(),
        copy: Some(block_copy),
        dispose: Some(block_dispose),
        signature: signature.as_ptr(),
    }));
    Block {
        isa: unsafe { _NSConcreteStackBlock.as_ptr() as *const c_void },
        flags: BLOCK_HAS_COPY_DISPOSE | BLOCK_HAS_SIGNATURE,
        reserved: 0,
        invoke,
        descriptor: desc,
        data,
    }
}

pub fn block_id(block: &Block<impl Sized>) -> Id {
    block as *const _ as Id
}

pub struct BoolErr {
    pub ok: *mut i8,
    pub err: *mut Id,
    pub sem: Sem,
}

pub unsafe extern "C" fn invoke_bool_err(block: *mut Block<BoolErr>, success: i8, error: Id) {
    let d = &(*block).data;
    if !d.ok.is_null() {
        *d.ok = success;
    }
    if !d.err.is_null() {
        *d.err = error;
    }
    dispatch_semaphore_signal(d.sem);
}

pub struct IdSlot {
    pub value: *mut Id,
    pub sem: Sem,
}

pub unsafe extern "C" fn invoke_id(block: *mut Block<IdSlot>, value: Id) {
    let d = &(*block).data;
    if !d.value.is_null() {
        *d.value = value;
    }
    dispatch_semaphore_signal(d.sem);
}

pub struct IdIdSlot {
    pub a: *mut Id,
    pub b: *mut Id,
    pub sem: Sem,
}

pub unsafe extern "C" fn invoke_id_id_id(block: *mut Block<IdIdSlot>, a: Id, b: Id, c: Id) {
    let d = &(*block).data;
    let pick = if !a.is_null() {
        a
    } else if !b.is_null() {
        b
    } else {
        c
    };
    if !d.a.is_null() {
        *d.a = pick;
    }
    if !d.b.is_null() {
        *d.b = if !a.is_null() { b } else { c };
    }
    dispatch_semaphore_signal(d.sem);
}

pub unsafe extern "C" fn invoke_id_id(block: *mut Block<IdIdSlot>, a: Id, b: Id) {
    let d = &(*block).data;
    if !d.a.is_null() {
        *d.a = a;
    }
    if !d.b.is_null() {
        *d.b = b;
    }
    dispatch_semaphore_signal(d.sem);
}

pub fn errln(msg: &str) {
    use std::io::Write;
    let _ = std::io::stderr().write_all(msg.as_bytes());
    let _ = std::io::stderr().write_all(b"\n");
}

pub fn ivar_set_id(obj: Id, name: &str, value: Id) {
    let c = CString::new(name).unwrap();
    unsafe {
        object_setInstanceVariable(obj, c.as_ptr(), value);
    }
}

pub fn ivar_get_id(obj: Id, name: &str) -> Id {
    let c = CString::new(name).unwrap();
    let mut out: *mut c_void = ptr::null_mut();
    unsafe {
        object_getInstanceVariable(obj, c.as_ptr(), &mut out);
    }
    out
}

pub fn ivar_set_i32(obj: Id, name: &str, value: i32) {
    let boxed = Box::leak(Box::new(value));
    let c = CString::new(name).unwrap();
    unsafe {
        object_setInstanceVariable(obj, c.as_ptr(), boxed as *mut i32 as *mut c_void);
    }
}

pub fn ivar_get_i32(obj: Id, name: &str) -> i32 {
    let c = CString::new(name).unwrap();
    let mut out: *mut c_void = ptr::null_mut();
    unsafe {
        object_getInstanceVariable(obj, c.as_ptr(), &mut out);
    }
    if out.is_null() {
        0
    } else {
        unsafe { *(out as *mut i32) }
    }
}
