//! No Windows, embute o ícone e as informações de versão no executável (Explorer, barra de
//! tarefas, "Abrir com"). O `.ico` é gerado a partir do SVG: `cargo test gerar_ico -- --ignored`.

fn main() {
    println!("cargo:rerun-if-changed=assets/leitor-md.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/leitor-md.ico")
            .set("ProductName", "Leitor MD")
            .set("FileDescription", "Leitor MD")
            .set("LegalCopyright", "© 2026 Mateus Oliveira Dogan (MIT)");
        if let Err(e) = r.compile() {
            println!("cargo:warning=ícone do executável não foi embutido: {e}");
        }
    }
}
