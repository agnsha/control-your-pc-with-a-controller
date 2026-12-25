//! Builds whisper.cpp (in `whisper.cpp/`) and the few C lines that call it.
//! CPU only, and only for Windows: elsewhere there is no microphone code.

fn main() {
    println!("cargo:rerun-if-changed=whisper.cpp");
    println!("cargo:rerun-if-changed=c/shim.c");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os != "windows") {
        return;
    }
    // The shim comes first, because it needs what follows.
    cc::Build::new()
        .file("c/shim.c")
        .include("whisper.cpp/include")
        .include("whisper.cpp/ggml/include")
        .opt_level(3)
        .compile("hears_shim");
    let mut config = cmake::Config::new("whisper.cpp");
    // Always optimised: an unoptimised build takes minutes for a sentence.
    config.profile("Release");
    for (what, is) in [
        ("BUILD_SHARED_LIBS", "OFF"),
        ("WHISPER_BUILD_TESTS", "OFF"),
        ("WHISPER_BUILD_EXAMPLES", "OFF"),
        ("WHISPER_BUILD_SERVER", "OFF"),
        // Not for the processor of the PC that builds it: AVX2 and no more.
        ("GGML_NATIVE", "OFF"),
        ("GGML_OPENMP", "OFF"),
        ("GGML_CCACHE", "OFF"),
    ] {
        config.define(what, is);
    }
    // The cmake crate replaces CMake's own release flags, and with them the
    // optimiser. Without these lines a sentence takes minutes.
    for flag in ["/O2", "/Ob2", "/DNDEBUG", "/EHsc"] {
        config.cflag(flag);
        config.cxxflag(flag);
    }
    let built = config.build();
    println!("cargo:rustc-link-search=native={}", built.join("lib").display());
    for part in ["whisper", "ggml", "ggml-cpu", "ggml-base"] {
        println!("cargo:rustc-link-lib=static={part}");
    }
    println!("cargo:rustc-link-lib=advapi32");
}
