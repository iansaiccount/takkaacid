fn main() {
    println!("cargo:rerun-if-changed=src/stretch_shim.cpp");
    println!("cargo:rerun-if-changed=third_party/signalsmith/signalsmith-stretch.h");
    println!("cargo:rerun-if-changed=third_party/signalsmith/signalsmith-linear/linear.h");
    println!("cargo:rerun-if-changed=third_party/signalsmith/signalsmith-linear/fft.h");
    println!("cargo:rerun-if-changed=third_party/signalsmith/signalsmith-linear/stft.h");
    println!("cargo:rerun-if-changed=third_party/signalsmith/signalsmith-linear/approx.h");
    println!(
        "cargo:rerun-if-changed=third_party/signalsmith/signalsmith-linear/platform/fft-linear.h"
    );

    cc::Build::new()
        .cpp(true)
        .std("c++14")
        .include("third_party/signalsmith")
        .file("src/stretch_shim.cpp")
        .opt_level(2)
        .compile("acid_stretch_shim");
}
