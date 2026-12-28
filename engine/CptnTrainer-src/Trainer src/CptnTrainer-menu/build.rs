fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=src/game/vipose.cpp");
    println!("cargo:rerun-if-changed=src/game/pose_core.hpp");
    // ViceDeck's guarded updates to the Roadster's active particle effects.
    println!("cargo:rerun-if-changed=../../../../deck/roadster_fx.cpp");
    cc::Build::new()
        .cpp(true)
        .file("src/game/vipose.cpp")
        .file("../../../../deck/roadster_fx.cpp")
        .flag_if_supported("/std:c++20")
        .flag_if_supported("/EHa")
        .flag_if_supported("/O2")
        .flag_if_supported("/utf-8")
        .flag_if_supported("/permissive-")
        .compile("vipose");
}
