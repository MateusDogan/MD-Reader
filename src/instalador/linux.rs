//! Linux: atalho `.desktop`, ícone e `xdg-mime`.

use super::ICONE_SVG;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const DICA: &str = "";
const ATALHO: &str = "leitor-md.desktop";
const TIPOS: [&str; 2] = ["text/markdown", "text/x-markdown"];

pub fn casa() -> Result<PathBuf, String> {
    std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| "a variável HOME não está definida".to_owned())
}

/// Pasta definida por uma variável XDG (se for absoluta) ou o padrão dentro da casa.
fn xdg(var: &str, padrao: &str) -> Result<PathBuf, String> {
    match std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(p) => Ok(p),
        None => Ok(casa()?.join(padrao)),
    }
}

/// Roda uma ferramenta opcional do sistema (se não existir, tudo bem).
fn rodar(programa: &str, args: &[&str]) {
    let _ = Command::new(programa).args(args).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Atalho `.desktop` (menu de aplicativos e "Abrir com"), ícone e app padrão para Markdown.
pub fn registrar(exe: &Path) -> Result<(), String> {
    let dados = xdg("XDG_DATA_HOME", ".local/share")?;
    registrar_em(&dados, exe)?;
    let apps = dados.join("applications");
    rodar("update-desktop-database", &[&apps.to_string_lossy()]);
    for tipo in TIPOS {
        rodar("xdg-mime", &["default", ATALHO, tipo]);
    }
    Ok(())
}

pub fn desregistrar() -> Result<(), String> {
    let dados = xdg("XDG_DATA_HOME", ".local/share")?;
    desregistrar_em(&dados, &xdg("XDG_CONFIG_HOME", ".config")?.join("mimeapps.list"));
    rodar("update-desktop-database", &[&dados.join("applications").to_string_lossy()]);
    Ok(())
}

/// Caminho no `Exec=` do atalho, entre aspas, com os escapes da especificação.
fn exec(exe: &Path) -> String {
    let mut s = String::from("\"");
    for c in exe.to_string_lossy().chars() {
        match c {
            // dentro das aspas: `\"`; no arquivo, a barra também é escapada (`\\"`)
            '"' | '`' | '$' => {
                s.push_str("\\\\");
                s.push(c);
            }
            '\\' => s.push_str("\\\\\\\\"),
            '%' => s.push_str("%%"),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

fn icone(dados: &Path) -> PathBuf {
    dados.join("icons/hicolor/scalable/apps/leitor-md.svg")
}

/// `dados` é a pasta de dados do usuário (~/.local/share); nos testes, uma temporária.
fn registrar_em(dados: &Path, exe: &Path) -> Result<(), String> {
    let apps = dados.join("applications");
    fs::create_dir_all(&apps).map_err(|e| format!("não consegui criar {}: {e}", apps.display()))?;
    let atalho = format!(
        "[Desktop Entry]\nType=Application\nName=Leitor MD\nGenericName=Leitor de Markdown\n\
         Comment=Leitor de Markdown leve\nExec={} %F\nIcon=leitor-md\nTerminal=false\n\
         Categories=Utility;TextTools;\nMimeType={};\nStartupWMClass={}\n",
        exec(exe),
        TIPOS.join(";"),
        super::ID_APP,
    );
    fs::write(apps.join(ATALHO), atalho).map_err(|e| format!("não consegui criar o atalho: {e}"))?;
    let icone = icone(dados);
    if let Some(pasta) = icone.parent() {
        fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    }
    fs::write(&icone, ICONE_SVG).map_err(|e| format!("não consegui gravar o ícone: {e}"))
}

fn desregistrar_em(dados: &Path, mimeapps: &Path) {
    let _ = fs::remove_file(dados.join("applications").join(ATALHO));
    let _ = fs::remove_file(icone(dados));
    limpar_mimeapps(mimeapps);
}

/// Tira o atalho do leitor das escolhas de app padrão (`xdg-mime` não sabe desfazer).
fn limpar_mimeapps(arquivo: &Path) {
    let Ok(texto) = fs::read_to_string(arquivo) else { return };
    if !texto.contains(ATALHO) {
        return;
    }
    let mut novo = String::new();
    for linha in texto.lines() {
        match linha.split_once('=') {
            Some((tipo, apps)) if apps.contains(ATALHO) => {
                let resto: Vec<&str> = apps.split(';').filter(|a| !a.is_empty() && *a != ATALHO).collect();
                if !resto.is_empty() {
                    novo.push_str(&format!("{tipo}={};\n", resto.join(";")));
                }
            }
            _ => {
                novo.push_str(linha);
                novo.push('\n');
            }
        }
    }
    let _ = fs::write(arquivo, novo);
}


/// No Linux um executável em uso pode ser apagado (o processo continua até sair).
pub fn apagar_ao_sair(exe: &Path) -> Result<(), String> {
    fs::remove_file(exe).map_err(|e| format!("não consegui apagar {}: {e}", exe.display()))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_temporaria(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("leitor-md-teste-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn registra_e_desregistra() {
        let dados = pasta_temporaria("dados");
        let exe = Path::new("/home/eu/.local/bin/leitor_md");
        registrar_em(&dados, exe).unwrap();
        let atalho = fs::read_to_string(dados.join("applications").join(ATALHO)).unwrap();
        assert!(atalho.contains("Exec=\"/home/eu/.local/bin/leitor_md\" %F"), "{atalho}");
        assert!(atalho.contains("MimeType=text/markdown;text/x-markdown;"), "{atalho}");
        assert!(icone(&dados).exists());

        let mimeapps = dados.join("mimeapps.list");
        let antes = "[Default Applications]\ntext/markdown=leitor-md.desktop;\n\
                     text/x-markdown=leitor-md.desktop;outro.desktop;\ntext/plain=gedit.desktop;\n";
        fs::write(&mimeapps, antes).unwrap();
        desregistrar_em(&dados, &mimeapps);
        assert!(!dados.join("applications").join(ATALHO).exists());
        assert!(!icone(&dados).exists());
        let depois = fs::read_to_string(&mimeapps).unwrap();
        assert_eq!(depois, "[Default Applications]\ntext/x-markdown=outro.desktop;\ntext/plain=gedit.desktop;\n");
        let _ = fs::remove_dir_all(&dados);
    }
}
