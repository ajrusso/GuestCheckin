fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");

        // winres compiles resource.res/.lib and emits cargo:rustc-link-lib=resource.
        // With lib+bin, that native link propagates into guest-checkin.exe. Do NOT also
        // pass resource.res via rustc-link-arg-bins — linking both causes
        // CVT1100 duplicate VERSION / LNK1123 on current MSVC toolchains.
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile()
            .expect("failed to compile Windows resources (icon)");
    }
}
