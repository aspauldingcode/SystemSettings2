fn main() {
    println!("cargo:rerun-if-changed=src/view_dump.m");
    cc::Build::new()
        .file("src/view_dump.m")
        .flag("-fobjc-arc")
        .flag("-Wno-unused-parameter")
        .compile("ss2_view_dump");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
    println!("cargo:rustc-link-lib=framework=CoreFoundation");
    println!("cargo:rustc-link-lib=framework=Foundation");
}
