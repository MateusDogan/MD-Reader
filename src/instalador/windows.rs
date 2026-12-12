//! Registro do Windows (HKCU): "Abrir com", Aplicativos padrão e limpeza de entradas antigas.

use std::path::Path;
use winreg::{enums::*, RegKey, RegValue};

pub const DICA: &str = "\nPara abrir arquivos .md com duplo clique, escolha o Leitor MD em \
                        Configurações > Aplicativos > Aplicativos padrão.";

const PROGID: &str = "LeitorMD.md";
const EXTENSOES: [&str; 2] = [".md", ".markdown"];
const CLASSES: &str = r"Software\Classes";
const APLICATIVO: &str = r"Software\Classes\Applications\leitor_md.exe";
const CAPACIDADES: &str = r"Software\LeitorMD\Capabilities";
const REGISTRADOS: &str = r"Software\RegisteredApplications";
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
const NOME_EXE: &str = "leitor_md.exe";

fn erro(caminho: &str) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("registro ({caminho}): {e}")
}

/// Registra o leitor para .md e .markdown no usuário atual: "Abrir com", Aplicativos
/// padrão e o app usado enquanto o usuário não escolher outro. O padrão de verdade
/// (UserChoice) só o próprio usuário define, pela interface do Windows.
pub fn registrar(exe: &Path) -> Result<(), String> {
    registrar_em(&RegKey::predef(HKEY_CURRENT_USER), exe)?;
    avisar_explorer();
    Ok(())
}

pub fn desregistrar() -> Result<(), String> {
    desregistrar_em(&RegKey::predef(HKEY_CURRENT_USER));
    avisar_explorer();
    Ok(())
}

/// `raiz` é o HKCU; nos testes, uma chave temporária.
fn registrar_em(raiz: &RegKey, exe: &Path) -> Result<(), String> {
    let criar = |caminho: &str| raiz.create_subkey(caminho).map(|(k, _)| k).map_err(erro(caminho));
    let exe = exe.display().to_string();
    let comando = format!("\"{exe}\" \"%1\"");

    // ProgID
    let chave = format!(r"{CLASSES}\{PROGID}");
    let progid = criar(&chave)?;
    progid.set_value("", &"Documento Markdown").map_err(erro(&chave))?;
    progid.set_value("FriendlyTypeName", &"Documento Markdown").map_err(erro(&chave))?;
    let chave = format!(r"{CLASSES}\{PROGID}\DefaultIcon");
    criar(&chave)?.set_value("", &format!("\"{exe}\",0")).map_err(erro(&chave))?;
    let chave = format!(r"{CLASSES}\{PROGID}\shell\open\command");
    criar(&chave)?.set_value("", &comando).map_err(erro(&chave))?;

    // Uma entrada só no "Abrir com": o ProgID. Instalações antigas também registravam
    // `Applications\leitor_md.exe`, que aparecia como um segundo "Leitor MD".
    limpar_aplicativo(raiz);

    // Capabilities e RegisteredApplications: aparece em Aplicativos padrão
    let cap = criar(CAPACIDADES)?;
    cap.set_value("ApplicationName", &"Leitor MD").map_err(erro(CAPACIDADES))?;
    cap.set_value("ApplicationDescription", &"Leitor leve de Markdown").map_err(erro(CAPACIDADES))?;
    let associacoes = criar(&format!(r"{CAPACIDADES}\FileAssociations"))?;
    criar(REGISTRADOS)?.set_value("LeitorMD", &CAPACIDADES).map_err(erro(REGISTRADOS))?;

    for ext in EXTENSOES {
        let chave = format!(r"{CLASSES}\{ext}");
        criar(&chave)?.set_value("", &PROGID).map_err(erro(&chave))?;
        let chave = format!(r"{CLASSES}\{ext}\OpenWithProgids");
        criar(&chave)?.set_value(PROGID, &"").map_err(erro(&chave))?;
        associacoes.set_value(ext, &PROGID).map_err(erro(CAPACIDADES))?;

        // lista que o submenu "Abrir com" do Explorer usa
        let chave = format!(r"{EXPLORER}\{ext}\OpenWithProgids");
        let vazio = RegValue { bytes: Vec::new(), vtype: REG_NONE };
        criar(&chave)?.set_raw_value(PROGID, &vazio).map_err(erro(&chave))?;
    }
    Ok(())
}

/// Apaga o registro antigo por `Applications\leitor_md.exe`, o leitor da lista de
/// recentes do "Abrir com" e o `md_auto_file` que o Windows cria quando se escolhe um
/// exe por "Procurar" (apontava para uma compilação em `target\`). As entradas dos
/// outros programas ficam.
fn limpar_aplicativo(raiz: &RegKey) {
    let _ = raiz.delete_subkey_all(APLICATIVO);
    for ext in EXTENSOES {
        let auto = format!("{}_auto_file", &ext[1..]);
        let comando = format!(r"{CLASSES}\{auto}\shell\open\command");
        let do_leitor = raiz
            .open_subkey(&comando)
            .and_then(|k| k.get_value::<String, _>(""))
            .is_ok_and(|c| c.to_ascii_lowercase().contains(NOME_EXE));
        if do_leitor {
            let _ = raiz.delete_subkey_all(format!(r"{CLASSES}\{auto}"));
            if let Ok(k) = raiz.open_subkey_with_flags(format!(r"{EXPLORER}\{ext}\OpenWithProgids"), KEY_ALL_ACCESS) {
                let _ = k.delete_value(&auto);
            }
        }

        let Ok(k) = raiz.open_subkey_with_flags(format!(r"{EXPLORER}\{ext}\OpenWithList"), KEY_ALL_ACCESS) else { continue };
        for (c, v) in letras(&k) {
            if v.eq_ignore_ascii_case(NOME_EXE) {
                let _ = k.delete_value(c.to_string());
                let mru: String = k.get_value("MRUList").unwrap_or_default();
                let _ = k.set_value("MRUList", &mru.replace(c, ""));
            }
        }
    }
}

/// Valores de uma letra (a…z) com o nome de um programa: a lista do "Abrir com".
fn letras(chave: &RegKey) -> Vec<(char, String)> {
    chave
        .enum_values()
        .filter_map(Result::ok)
        .filter_map(|(nome, _)| {
            let mut cs = nome.chars();
            let c = cs.next().filter(|c| c.is_ascii_lowercase() && cs.next().is_none())?;
            Some((c, chave.get_value::<String, _>(&nome).ok()?))
        })
        .collect()
}

fn desregistrar_em(raiz: &RegKey) {
    let abrir = |caminho: &str| raiz.open_subkey_with_flags(caminho, KEY_ALL_ACCESS).ok();
    let _ = raiz.delete_subkey_all(format!(r"{CLASSES}\{PROGID}"));
    limpar_aplicativo(raiz);
    let _ = raiz.delete_subkey_all(r"Software\LeitorMD");
    if let Some(k) = abrir(REGISTRADOS) {
        let _ = k.delete_value("LeitorMD");
    }
    for ext in EXTENSOES {
        if let Some(k) = abrir(&format!(r"{CLASSES}\{ext}")) {
            if k.get_value::<String, _>("").is_ok_and(|v| v == PROGID) {
                let _ = k.delete_value("");
            }
        }
        for caminho in [format!(r"{CLASSES}\{ext}\OpenWithProgids"), format!(r"{EXPLORER}\{ext}\OpenWithProgids")] {
            if let Some(k) = abrir(&caminho) {
                let _ = k.delete_value(PROGID);
            }
        }
    }
}

/// Avisa o Explorer que as associações de arquivo mudaram.
fn avisar_explorer() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}


/// Um executável em uso não pode ser apagado no Windows: um `cmd` escondido espera este
/// processo sair e apaga o arquivo e a pasta (se ficar vazia).
pub fn apagar_ao_sair(exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let pasta = exe.parent().ok_or("caminho inválido")?;
    let linha = format!(
        "/C ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"",
        exe.display(),
        pasta.display()
    );
    std::process::Command::new("cmd")
        .raw_arg(linha)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui agendar a remoção de {}: {e}", exe.display()))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Registra e desregistra numa chave temporária do HKCU (não mexe nas associações de verdade).
    #[test]
    fn registra_e_desregistra() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let caminho = format!(r"Software\LeitorMD-Teste-{}", std::process::id());
        let (raiz, _) = hkcu.create_subkey(&caminho).unwrap();
        let lista = format!(r"{EXPLORER}\.md\OpenWithList");
        // Outro programa já estava na lista do "Abrir com".
        let (antes, _) = raiz.create_subkey(&lista).unwrap();
        antes.set_value("a", &"notepad.exe").unwrap();
        // Uma instalação antiga pôs o leitor na lista e em Applications.
        antes.set_value("b", &NOME_EXE).unwrap();
        antes.set_value("MRUList", &"ba").unwrap();
        raiz.create_subkey(APLICATIVO).unwrap();
        // ... e o "Procurar" do "Abrir com" criou um md_auto_file para um exe de teste.
        let auto = format!(r"{CLASSES}\md_auto_file");
        let (cmd, _) = raiz.create_subkey(format!(r"{auto}\shell\open\command")).unwrap();
        cmd.set_value("", &r#""C:\codigo\target\release\leitor_md.exe" "%1""#).unwrap();
        let progids = format!(r"{EXPLORER}\.md\OpenWithProgids");
        raiz.create_subkey(&progids).unwrap().0.set_value("md_auto_file", &"").unwrap();

        let exe = Path::new(r"C:\Programas\Leitor MD\leitor_md.exe");
        registrar_em(&raiz, exe).unwrap();
        registrar_em(&raiz, exe).unwrap(); // instalar de novo não duplica nada
        let valor = |chave: &str, nome: &str| raiz.open_subkey(chave).and_then(|k| k.get_value::<String, _>(nome));
        assert_eq!(
            valor(r"Software\Classes\LeitorMD.md\shell\open\command", "").unwrap(),
            r#""C:\Programas\Leitor MD\leitor_md.exe" "%1""#
        );
        assert_eq!(valor(r"Software\Classes\.md", "").unwrap(), PROGID);
        assert_eq!(valor(r"Software\RegisteredApplications", "LeitorMD").unwrap(), CAPACIDADES);
        // só uma entrada no "Abrir com": a antiga sumiu, o outro programa ficou
        assert!(raiz.open_subkey(APLICATIVO).is_err());
        assert!(valor(&lista, "b").is_err());
        assert_eq!(valor(&lista, "MRUList").unwrap(), "a");
        assert!(raiz.open_subkey(&auto).is_err());
        assert!(valor(&progids, "md_auto_file").is_err());

        desregistrar_em(&raiz);
        assert!(raiz.open_subkey(r"Software\Classes\LeitorMD.md").is_err());
        assert!(valor(r"Software\Classes\.md", "").is_err());
        assert!(valor(&lista, "b").is_err());
        assert_eq!(valor(&lista, "a").unwrap(), "notepad.exe");
        assert_eq!(valor(&lista, "MRUList").unwrap(), "a");
        hkcu.delete_subkey_all(&caminho).unwrap();
    }
}
