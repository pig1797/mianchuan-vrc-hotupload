fn main() {
    let sdk = "native/lzma-sdk/C";
    let sources = [
        "native/lzma_bridge.c",
        "native/lzma-sdk/C/LzmaEnc.c",
        "native/lzma-sdk/C/LzFind.c",
        "native/lzma-sdk/C/LzFindMt.c",
        "native/lzma-sdk/C/LzFindOpt.c",
        "native/lzma-sdk/C/Threads.c",
        "native/lzma-sdk/C/CpuArch.c",
        "native/lzma-sdk/C/Alloc.c",
    ];
    for s in &sources {
        println!("cargo:rerun-if-changed={}", s);
    }
    let mut build = cc::Build::new();
    build
        .include(sdk)
        .define("UNICODE", None)
        .define("_UNICODE", None)
        .define("NDEBUG", None)
        .opt_level(3)
        .warnings(false);
    for s in &sources {
        build.file(s);
    }
    build.compile("lzma_native");

    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        if std::path::Path::new("assets/app.ico").exists() {
            res.set_icon("assets/app.ico");
        }
        res.set("ProductName", "Mianchuan VRC Uploader");
        res.set("FileDescription", "Mianchuan VRC Hot Uploader (Rust + WebView2)");
        let _ = res.compile();
    }
}
