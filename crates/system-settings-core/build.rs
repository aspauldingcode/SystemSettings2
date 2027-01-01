use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn rustc() -> PathBuf {
    env::var_os("RUSTC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("rustc"))
}

fn compile_appkit_abi(manifest: &Path, out: &Path) -> PathBuf {
    let src = manifest.join("native/appkit_abi.m");
    let obj = out.join("appkit_abi.o");
    println!("cargo:rerun-if-changed=native/appkit_abi.m");
    let status = Command::new("/usr/bin/clang")
        .args(["-fobjc-arc", "-c", "-o"])
        .arg(&obj)
        .arg(&src)
        .status()
        .expect("clang appkit_abi.m");
    if !status.success() {
        panic!("clang failed to compile appkit_abi.m");
    }
    obj
}

fn compile_signed_helper(manifest: &Path, out: &Path, name: &str, appkit: Option<&Path>) {
    let src = manifest.join(format!("native/{name}.rs"));
    let entitlements = manifest.join(format!("native/{name}.entitlements"));
    let dest = out.join(format!("ss2-{name}"));
    println!("cargo:rerun-if-changed=native/{name}.rs");
    println!("cargo:rerun-if-changed=native/objc_rt.rs");
    println!("cargo:rerun-if-changed=native/{name}.entitlements");

    let mut rustc = Command::new(rustc());
    rustc
        .args(["--edition", "2021", "-C", "panic=abort", "-l", "objc"])
        .args(["-l", "framework=Foundation"])
        .arg("-o")
        .arg(&dest)
        .arg(&src);
    if let Some(obj) = appkit {
        rustc
            .args(["-l", "framework=AppKit"])
            .args(["-l", "framework=AVFoundation"])
            .args(["-l", "framework=CoreMedia"])
            .arg("-C")
            .arg(format!("link-arg={}", obj.display()));
    }
    if env::var("PROFILE").as_deref() == Ok("release") {
        rustc.args(["-C", "opt-level=3", "-C", "lto=thin"]);
    } else {
        rustc.args(["-C", "opt-level=2"]);
    }
    let status = rustc.status().unwrap_or_else(|_| panic!("rustc ss2-{name}"));
    if !status.success() {
        panic!("rustc failed to build ss2-{name}");
    }

    let signed = Command::new("/usr/bin/codesign")
        .args(["-s", "-", "--entitlements"])
        .arg(&entitlements)
        .arg("-f")
        .arg(&dest)
        .status()
        .unwrap_or_else(|_| panic!("codesign ss2-{name}"));
    if !signed.success() {
        panic!("codesign failed for ss2-{name}");
    }

    let helper_path = if name == "tidmgmt" {
        let info = manifest.join("native/tidmgmt.Info.plist");
        println!("cargo:rerun-if-changed=native/tidmgmt.Info.plist");
        let app = out.join("ss2-tidmgmt.app");
        let macos = app.join("Contents/MacOS");
        std::fs::create_dir_all(&macos).expect("ss2-tidmgmt.app MacOS");
        std::fs::copy(&info, app.join("Contents/Info.plist")).expect("copy Info.plist");
        let bundled = macos.join("ss2-tidmgmt");
        std::fs::copy(&dest, &bundled).expect("copy ss2-tidmgmt into app");
        let app_signed = Command::new("/usr/bin/codesign")
            .args(["-s", "-", "--entitlements"])
            .arg(&entitlements)
            .args(["-f", "--deep"])
            .arg(&app)
            .status()
            .unwrap_or_else(|_| panic!("codesign ss2-tidmgmt.app"));
        if !app_signed.success() {
            panic!("codesign failed for ss2-tidmgmt.app");
        }
        if let Ok(profile) = out.join("../../..").canonicalize() {
            let profile_app = profile.join("ss2-tidmgmt.app");
            let _ = std::fs::remove_dir_all(&profile_app);
            let _ = copy_dir(&app, &profile_app);
        }
        bundled
    } else {
        if let Ok(profile) = out.join("../../..").canonicalize() {
            let _ = std::fs::copy(&dest, profile.join(format!("ss2-{name}")));
        }
        dest
    };
    println!(
        "cargo:rustc-env=SS2_{}_HELPER={}",
        name.to_ascii_uppercase(),
        helper_path.display()
    );
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

fn compile_trackpad_demo(manifest: &Path, out: &Path, appkit: &Path) {
    let src = manifest.join("native/trackpad-demo.rs");
    let dest = out.join("ss2-trackpad-demo");
    println!("cargo:rerun-if-changed=native/trackpad-demo.rs");
    let mut rustc = Command::new(rustc());
    rustc
        .args(["--edition", "2021", "-C", "panic=abort", "-l", "objc"])
        .args(["-l", "framework=Foundation"])
        .args(["-l", "framework=AppKit"])
        .args(["-l", "framework=AVFoundation"])
        .args(["-l", "framework=CoreMedia"])
        .arg("-C")
        .arg(format!("link-arg={}", appkit.display()))
        .arg("-o")
        .arg(&dest)
        .arg(&src);
    if env::var("PROFILE").as_deref() == Ok("release") {
        rustc.args(["-C", "opt-level=3"]);
    } else {
        rustc.args(["-C", "opt-level=2"]);
    }
    let status = rustc.status().expect("rustc ss2-trackpad-demo");
    if !status.success() {
        panic!("rustc failed to build ss2-trackpad-demo");
    }
    if let Ok(profile) = out.join("../../..").canonicalize() {
        let _ = std::fs::copy(&dest, profile.join("ss2-trackpad-demo"));
    }
    println!("cargo:rustc-env=SS2_TRACKPAD_DEMO={}", dest.display());
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // Flake may install entitled helpers in postFixup. Skip rustc/codesign here.
    if env::var_os("SS2_SKIP_NATIVE_HELPERS").is_some() {
        return;
    }
    if cfg!(target_os = "macos") {
        let abi = compile_appkit_abi(&manifest, &out);
        compile_signed_helper(&manifest, &out, "stmgmt", None);
        compile_signed_helper(&manifest, &out, "aamgmt", None);
        compile_signed_helper(&manifest, &out, "idms", None);
        compile_signed_helper(&manifest, &out, "locaccess", None);
        compile_signed_helper(&manifest, &out, "tidmgmt", Some(&abi));
        compile_signed_helper(&manifest, &out, "usermgmt", Some(&abi));
        compile_signed_helper(&manifest, &out, "locread", None);
        compile_signed_helper(&manifest, &out, "adread", None);
        compile_signed_helper(&manifest, &out, "cssread", None);
        compile_signed_helper(&manifest, &out, "ldread", None);
        compile_signed_helper(&manifest, &out, "crread", None);
        compile_signed_helper(&manifest, &out, "gkread", None);
        compile_signed_helper(&manifest, &out, "storread", None);
        compile_trackpad_demo(&manifest, &out, &abi);
    }
}
