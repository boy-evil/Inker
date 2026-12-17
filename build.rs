use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-env-changed=LINKECHO_RUNTIME_MANIFEST");
    println!("cargo:rustc-check-cfg=cfg(linkecho_portable)");

    let resources = if let Some(path) = env::var_os("LINKECHO_RUNTIME_MANIFEST") {
        let path = PathBuf::from(path);
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rustc-cfg=linkecho_portable");

        // WinUI registrations and the application's UAC policy must share resource #1.
        let runtime = fs::read_to_string(path).expect("read WinUI runtime manifest");
        let runtime = runtime
            .trim_end()
            .strip_suffix("</assembly>")
            .expect("invalid WinUI manifest");
        assert!(
            !runtime.contains("requestedExecutionLevel"),
            "conflicting UAC policy"
        );
        let app = include_str!("assets/app.manifest");
        let trust = &app[app.find("<trustInfo").expect("missing UAC policy")..];
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::write(out.join("app.manifest"), format!("{runtime}\n{trust}")).unwrap();
        fs::copy("assets/logo.ico", out.join("logo.ico")).unwrap();
        let rc = out.join("portable.rc");
        fs::write(&rc, "1 24 \"app.manifest\"\n1 ICON \"logo.ico\"\n").unwrap();
        rc
    } else {
        PathBuf::from("assets/app.manifest.rc")
    };
    if !cfg!(debug_assertions) || env::var_os("LINKECHO_RUNTIME_MANIFEST").is_some() {
        embed_resource::compile(resources, embed_resource::NONE)
            .manifest_required()
            .expect("embed LinkEcho application manifest");
    }

    windows_reactor_setup::as_framework_dependent();
}
