use std::{env, fs, path::PathBuf, process::Command};

fn run(c: &mut Command) {
    let status = c
        .status()
        .expect("CMake and a C++ toolchain are required for desktop builds");
    assert!(status.success(), "Native Qt bridge build failed: {c:?}");
}

fn main() {
    for path in ["native", "src/ui", "assets", "QT_ROOT", "CMAKE_PREFIX_PATH"] {
        if path.contains('_') {
            println!("cargo:rerun-if-env-changed={path}");
        } else {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if env::var_os("CARGO_FEATURE_DESKTOP").is_none() {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("native");
    let mut cmake = Command::new("cmake");
    cmake
        .args(["-S", "native", "-B"])
        .arg(&dir)
        .arg("-DCMAKE_BUILD_TYPE=Release");
    if let Some(qt) = env::var_os("QT_ROOT") {
        cmake.arg(format!("-DCMAKE_PREFIX_PATH={}", qt.to_string_lossy()));
    }
    run(&mut cmake);
    run(Command::new("cmake").arg("--build").arg(&dir).args([
        "--config",
        "Release",
        "--parallel",
        "2",
    ]));
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-search=native={}/Release", dir.display());
    println!("cargo:rustc-link-lib=static=xylar_ui");
    for line in fs::read_to_string(dir.join("qt-paths-Release.txt"))
        .unwrap()
        .lines()
    {
        let file = PathBuf::from(line);
        let path = file.parent().unwrap();
        if line.contains(".framework/") {
            let (root, _) = line.split_once(".framework/").unwrap();
            let framework = PathBuf::from(root);
            println!(
                "cargo:rustc-link-search=framework={}",
                framework.parent().unwrap().display()
            );
            println!(
                "cargo:rustc-link-lib=framework={}",
                framework.file_name().unwrap().to_string_lossy()
            );
        } else {
            println!("cargo:rustc-link-search=native={}", path.display());
            let name = file.file_name().unwrap().to_string_lossy();
            let name = name
                .strip_prefix("lib")
                .unwrap_or(&name)
                .split('.')
                .next()
                .unwrap();
            println!("cargo:rustc-link-lib=dylib={name}");
            if env::var("CARGO_CFG_TARGET_OS").unwrap() == "linux" {
                println!("cargo:rustc-link-arg=-Wl,-rpath,{}", path.display());
            }
        }
    }
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => println!("cargo:rustc-link-lib=c++"),
        _ if env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() != "msvc" => {
            println!("cargo:rustc-link-lib=stdc++")
        }
        _ => {}
    }
}
