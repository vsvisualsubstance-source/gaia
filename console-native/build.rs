fn main() {
    // tema scuro anche per i controlli standard (campo di ricerca, lista), qualunque sia quello di Windows
    let cfg = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/console.slint", cfg).expect("ui/console.slint");
}
