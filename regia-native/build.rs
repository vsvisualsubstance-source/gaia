fn main() {
    // tema scuro anche per i controlli standard (tendine, campi), qualunque sia quello di Windows
    let cfg = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/regia.slint", cfg).expect("ui/regia.slint");
}
