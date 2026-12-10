//! Upscaler NVIDIA (RTX Video Super Resolution): se c'e' l'NVIDIA RTX Video SDK compila il ponte
//! C++ (src/rtx_shim.cpp), lo collega e attiva `cfg(gaia_rtx)`. Senza SDK il motore si compila
//! uguale, con il solo upscaler nello shader.
//! L'SDK non sta nel repo (licenza NVIDIA): NV_RTX_VIDEO_SDK, oppure %USERPROFILE%\sdk\rtx-video.
use std::path::PathBuf;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(gaia_rtx)");
    println!("cargo:rerun-if-env-changed=NV_RTX_VIDEO_SDK");
    println!("cargo:rerun-if-changed=src/rtx_shim.cpp");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("x86_64") {
        return;
    }
    let sdk = std::env::var_os("NV_RTX_VIDEO_SDK").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("sdk").join("rtx-video")))
        .filter(|p| p.join("include").join("nvsdk_ngx_helpers_vsr.h").exists());
    let Some(sdk) = sdk else { return };
    cc::Build::new().cpp(true).file("src/rtx_shim.cpp").include(sdk.join("include")).flag("/std:c++17").compile("rtx_shim");
    println!("cargo:rustc-link-search=native={}", sdk.join("lib").join("Windows").join("x64").display());
    println!("cargo:rustc-link-lib=static=nvsdk_ngx_d");
    for l in ["d3d12", "dxgi", "user32", "advapi32", "ole32", "shell32", "version", "setupapi", "crypt32", "wintrust"] {
        println!("cargo:rustc-link-lib={l}");
    }
    println!("cargo:rustc-cfg=gaia_rtx");
    // la DLL della funzione va accanto all'exe (target/<profilo>/): NGX la cerca li'
    let dll = sdk.join("bin").join("Windows").join("x64").join("rel").join("nvngx_vsr.dll");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    if let Some(prof) = out.ancestors().find(|p| p.file_name().is_some_and(|n| n == "build")).and_then(|b| b.parent()) {
        let dst = prof.join("nvngx_vsr.dll");
        if !dst.exists() { let _ = std::fs::copy(&dll, &dst); }
    }
}
