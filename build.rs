//! No Windows, embute o ícone e as informações de versão no executável (Explorer, barra de
//! tarefas, "Abrir com"). O `.ico` é gerado a partir do SVG: `cargo test gerar_ico -- --ignored`.

/// Identificação da compilação (commit do git, com `+` se há mudanças não commitadas), para
/// distinguir duas versões com o mesmo número.
fn compilacao() -> String {
    let git = |args: &[&str]| {
        std::process::Command::new("git").args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let Some(hash) = git(&["rev-parse", "--short", "HEAD"]) else { return "sem git".to_owned() };
    let sujo = git(&["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
    if sujo { format!("{hash}+") } else { hash }
}

fn main() {
    println!("cargo:rustc-env=LEITOR_COMPILACAO={}", compilacao());
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/index");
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
