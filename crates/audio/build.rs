use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ffmpeg = root.join("vendor/ffmpeg");
    cc::Build::new()
        .file("src/sound.c")
        .include(ffmpeg.join("include"))
        .include(root.join("vendor/miniaudio"))
        .opt_level(2)
        .flag_if_supported("/std:c11")
        .flag_if_supported("/experimental:c11atomics")
        .warnings(false)
        .compile("amadeus_sound");
    println!("cargo:rustc-link-search=native={}", ffmpeg.join("lib").display());
    for lib in ["avformat", "avcodec", "avutil", "swresample"] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
    // Windows looks for DLLs beside the program. Tests run elsewhere, but Cargo puts OUT_DIR on their PATH.
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let profile = env::var("PROFILE").unwrap();
    let beside_app = out.ancestors().find(|d| d.ends_with(&profile)).expect("OUT_DIR is inside the profile folder");
    println!("cargo:rustc-link-search=native={}", out.display());
    for entry in fs::read_dir(ffmpeg.join("bin")).unwrap() {
        let dll = entry.unwrap().path();
        for dir in [&out, beside_app] {
            let to = dir.join(dll.file_name().unwrap());
            if fs::metadata(&to).map(|m| m.len()).ok() != fs::metadata(&dll).map(|m| m.len()).ok() {
                fs::copy(&dll, to).unwrap();
            }
        }
    }
    println!("cargo:rerun-if-changed=src/sound.c");
    println!("cargo:rerun-if-changed=build.rs");
}
