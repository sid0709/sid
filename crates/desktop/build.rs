fn main() {
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => println!("cargo:rustc-link-arg-bin=sid=-Wl,-rpath,$ORIGIN"),
        Ok("macos") => {
            const SPEECH: &str = "src/speech/macos.m";
            println!("cargo:rerun-if-changed={SPEECH}");
            cc::Build::new()
                .file(SPEECH)
                .flag("-fobjc-arc")
                .compile("sid_speech");
            println!("cargo:rustc-link-lib=framework=AVFoundation");
            println!("cargo:rustc-link-lib=framework=Foundation");
            println!("cargo:rustc-link-lib=framework=Speech");
        }
        _ => {}
    }
}
