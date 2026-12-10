//! Instalar, atualizar e desinstalar pelo próprio executável, no Windows e no Linux. Tudo
//! fica no perfil do usuário, sem administrador:
//!
//! - `leitor_md --instalar`: copia este executável para a pasta de programas do usuário e
//!   registra o leitor para arquivos Markdown. No Windows, no registro (HKCU), para aparecer
//!   no "Abrir com" e em Aplicativos padrão; no Linux, com um atalho `.desktop`, o ícone e
//!   `xdg-mime`.
//! - `leitor_md --atualizar`: de qualquer pasta, baixa o código novo (`git pull`) na pasta do
//!   código de onde foi compilado, compila e instala.
//! - `leitor_md --desinstalar`: desfaz o `--instalar` e apaga a configuração e a sessão.
//!
//! Se o leitor estiver aberto, ele recebe um pedido para fechar (e salva a sessão) e, depois
//! da instalação, abre de novo. Do código-fonte: `cargo instalar` (`.cargo/config.toml`).

use crate::instancia;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
/// Commit de onde este executável foi compilado (`+` = com mudanças não commitadas).
pub const COMPILACAO: &str = env!("LEITOR_COMPILACAO");
/// Endereço do repositório (campo `repository` do Cargo.toml).
pub const REPOSITORIO: &str = env!("CARGO_PKG_REPOSITORY");
/// Ícone do programa: atalho do Linux e ícone da janela.
pub const ICONE_SVG: &str = include_str!("../assets/leitor-md.svg");
/// Nome usado pelo eframe para a pasta da configuração: no Windows é o título do app (como
/// sempre foi); no Linux, o `app_id`, que também liga a janela ao atalho `.desktop`.
#[cfg(target_os = "linux")]
pub const ID_APP: &str = "leitor-md";
#[cfg(not(target_os = "linux"))]
pub const ID_APP: &str = "Leitor MD";

const AJUDA: &str = "\
Leitor MD: leitor de Markdown leve

Uso:
  leitor_md [arquivos...]     abre os arquivos (na janela já aberta, se houver)
  leitor_md --instalar        instala na pasta do usuário e associa os arquivos .md
  leitor_md --atualizar       baixa o código novo (git pull), compila e instala
  leitor_md --desinstalar     remove tudo: programa, associações e configuração
  leitor_md --versao          mostra a versão

Do código-fonte: cargo instalar / cargo desinstalar";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comando {
    Instalar,
    Desinstalar,
    Atualizar,
    Versao,
    Ajuda,
}

/// O comando pedido na linha de comando (`--instalar` etc.), se houver.
pub fn comando(args: &[String]) -> Option<Comando> {
    match args.first()?.as_str() {
        "--instalar" | "--install" => Some(Comando::Instalar),
        "--desinstalar" | "--uninstall" => Some(Comando::Desinstalar),
        "--atualizar" | "--update" => Some(Comando::Atualizar),
        "--versao" | "--version" | "-V" => Some(Comando::Versao),
        "--ajuda" | "--help" | "-h" => Some(Comando::Ajuda),
        _ => None,
    }
}

/// Executa o comando e devolve o código de saída do processo.
pub fn executar(c: Comando) -> i32 {
    saida::preparar();
    let resultado = match c {
        Comando::Instalar => instalar(),
        Comando::Desinstalar => desinstalar(),
        Comando::Atualizar => atualizar(),
        Comando::Versao => Ok(format!("Leitor MD {VERSAO} (compilação {COMPILACAO})")),
        Comando::Ajuda => Ok(AJUDA.to_owned()),
    };
    match resultado {
        Ok(msg) => {
            saida::resultado(&msg, false);
            0
        }
        Err(e) => {
            saida::resultado(&format!("Erro: {e}"), true);
            1
        }
    }
}

/// Onde o programa fica instalado.
pub fn destino() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let base = env::var_os("LOCALAPPDATA").ok_or("a variável LOCALAPPDATA não está definida")?;
        Ok(PathBuf::from(base).join("Programs").join("LeitorMD").join("leitor_md.exe"))
    }
    #[cfg(not(windows))]
    {
        Ok(sistema::casa()?.join(".local").join("bin").join("leitor_md"))
    }
}

fn instalar() -> Result<String, String> {
    let origem = env::current_exe().map_err(|e| format!("não achei o executável atual: {e}"))?;
    let destino = destino()?;
    let mesmo = mesmo_arquivo(&origem, &destino);
    let estava_aberto = !mesmo && fechar_aberto();
    if !mesmo {
        let pasta = destino.parent().ok_or("caminho de instalação inválido")?;
        fs::create_dir_all(pasta).map_err(|e| format!("não consegui criar {}: {e}", pasta.display()))?;
        substituir(&origem, &destino)?;
    }
    sistema::registrar(&destino)?;

    let mut msg = format!("Leitor MD {VERSAO} instalado em {}", destino.display());
    msg.push_str(sistema::DICA);
    if estava_aberto {
        // Reabre a janela que estava aberta; ela restaura as abas da sessão.
        let aberto = Command::new(&destino).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        if aberto.is_ok() {
            msg.push_str("\nO leitor que estava aberto foi reaberto na versão nova.");
        }
    }
    Ok(msg)
}

fn desinstalar() -> Result<String, String> {
    let destino = destino()?;
    fechar_aberto();
    sistema::desregistrar()?;
    if let Some(pasta) = destino.parent() {
        limpar_sobras(pasta);
    }
    if destino.exists() {
        let rodando_dele = env::current_exe().is_ok_and(|a| mesmo_arquivo(&a, &destino));
        if rodando_dele {
            sistema::apagar_ao_sair(&destino)?;
        } else {
            fs::remove_file(&destino).map_err(|e| format!("não consegui apagar {}: {e}", destino.display()))?;
            #[cfg(windows)]
            if let Some(pasta) = destino.parent() {
                let _ = fs::remove_dir(pasta); // só se ficou vazia
            }
        }
    }
    let mut msg = String::from("Leitor MD desinstalado.");
    // Configuração e sessão também saem (a janela já fechou e salvou antes disso).
    if let Some(dados) = eframe::storage_dir(ID_APP).filter(|d| d.exists()) {
        match fs::remove_dir_all(&dados) {
            Ok(()) => {
                // No Windows os dados ficam em `%APPDATA%\Leitor MD\data`: a pasta de cima
                // também sai, se ficou vazia.
                if let Some(pai) = dados.parent().filter(|p| p.file_name().is_some_and(|n| n == ID_APP)) {
                    let _ = fs::remove_dir(pai);
                }
            }
            Err(e) => msg.push_str(&format!("\nNão consegui apagar a configuração em {}: {e}", dados.display())),
        }
    }
    Ok(msg)
}

/// Pede para a janela aberta fechar (ela salva a sessão) e espera ela sair.
/// Devolve `true` se havia uma janela aberta e ela fechou.
fn fechar_aberto() -> bool {
    instancia::pedir_para_fechar() && instancia::esperar_fechar(Duration::from_secs(8))
}

/// Põe o executável novo no lugar do instalado. O novo é copiado ao lado e depois renomeado:
/// no Linux isso funciona mesmo com o programa aberto. No Windows, um executável em uso não
/// pode ser apagado, mas pode ser renomeado; o antigo sai do caminho e é apagado depois.
fn substituir(origem: &Path, destino: &Path) -> Result<(), String> {
    let pasta = destino.parent().ok_or("caminho de instalação inválido")?;
    limpar_sobras(pasta);
    let novo = destino.with_extension("novo");
    fs::copy(origem, &novo).map_err(|e| format!("não consegui copiar para {}: {e}", novo.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&novo, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    #[cfg(windows)]
    if destino.exists() && fs::remove_file(destino).is_err() {
        let antigo = pasta.join(format!("leitor_md.antigo-{}.exe", agora_ms()));
        fs::rename(destino, &antigo).map_err(|e| format!("o executável instalado está em uso e não pôde ser trocado: {e}"))?;
    }
    fs::rename(&novo, destino).map_err(|e| format!("não consegui pôr o executável novo no lugar: {e}"))
}

/// Apaga cópias antigas que ficaram de instalações anteriores (as que ainda estiverem em uso ficam).
fn limpar_sobras(pasta: &Path) {
    let Ok(itens) = fs::read_dir(pasta) else { return };
    for item in itens.flatten() {
        let nome = item.file_name().to_string_lossy().into_owned();
        if nome.starts_with("leitor_md.antigo-") || nome == "leitor_md.novo" {
            let _ = fs::remove_file(item.path());
        }
    }
}

fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(windows)]
fn agora_ms() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

// ---------------------------------------------------------------- atualizar

/// Pasta do código-fonte de onde este executável foi compilado.
const FONTE: &str = env!("CARGO_MANIFEST_DIR");

/// Atualiza pelo código, de qualquer pasta: `git pull` no código de onde este executável foi
/// compilado, compila em release e roda o `--instalar` do executável novo.
fn atualizar() -> Result<String, String> {
    let fonte = Path::new(FONTE);
    if !fonte.join("Cargo.toml").is_file() {
        return Err(format!(
            "não achei o código-fonte em {} (a pasta foi movida?). Rode `cargo instalar` na pasta do código.",
            fonte.display()
        ));
    }
    if fonte.join(".git").exists() {
        println!("Baixando o código novo (git pull) em {}...", fonte.display());
        rodar(Command::new("git").args(["pull", "--ff-only"]).current_dir(fonte), "o git pull")?;
    }
    println!("Compilando (a primeira vez leva alguns minutos)...");
    let alvo = fonte.join("target").join("instalar");
    rodar(
        Command::new("cargo").args(["build", "--release", "--target-dir"]).arg(&alvo).current_dir(fonte),
        "a compilação",
    )?;
    let exe = alvo.join("release").join(if cfg!(windows) { "leitor_md.exe" } else { "leitor_md" });
    rodar(Command::new(&exe).arg("--instalar"), "a instalação")?;
    Ok("Atualizado.".to_owned())
}

/// Abre um terminal que roda o `--atualizar` deste executável (botão da janela Sobre).
/// O terminal mostra o andamento; o leitor aberto fecha e reabre na versão nova.
pub fn atualizar_em_terminal() -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        // `start /wait` espera o leitor (programa de janela) terminar; `pause` segura o terminal.
        let linha = format!("/C start /wait \"\" \"{}\" --atualizar & pause", exe.display());
        Command::new("cmd").raw_arg(linha).creation_flags(CREATE_NEW_CONSOLE).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let script = format!("\"{}\" --atualizar; echo; read -p 'Enter para fechar ' x", exe.display());
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            let mut c = Command::new(term);
            if term == "gnome-terminal" {
                c.args(["--", "sh", "-c", &script]);
            } else {
                c.args(["-e", "sh", "-c", &script]);
            }
            if c.spawn().is_ok() {
                return Ok(());
            }
        }
        Err("não achei um terminal; rode `leitor_md --atualizar`".to_owned())
    }
}

/// Roda um comando com a saída no terminal e falha se ele falhar.
fn rodar(c: &mut Command, oque: &str) -> Result<(), String> {
    let status = c.status().map_err(|e| format!("não consegui rodar {oque}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{oque} falhou ({status})"))
    }
}

// ---------------------------------------------------------------- saída das mensagens

/// No Windows, o executável de release não tem console. Num terminal, ele se liga ao console
/// de quem o chamou; aberto de outro jeito (Executar, atalho), o resultado aparece numa caixa
/// de mensagem.
mod saida {
    use super::*;

    static TEM_CONSOLE: AtomicBool = AtomicBool::new(true);

    pub fn preparar() {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
            use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            // Com saída herdada (cargo run, redirecionamento) já está tudo certo.
            let tem = (!h.is_null() && h != INVALID_HANDLE_VALUE) || AttachConsole(ATTACH_PARENT_PROCESS) != 0;
            TEM_CONSOLE.store(tem, Ordering::Relaxed);
        }
    }

    pub fn resultado(texto: &str, erro: bool) {
        if TEM_CONSOLE.load(Ordering::Relaxed) {
            if erro {
                eprintln!("{texto}");
            } else {
                println!("{texto}");
            }
            return;
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
            let largo = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
            let icone = if erro { MB_ICONERROR } else { MB_ICONINFORMATION };
            MessageBoxW(std::ptr::null_mut(), largo(texto).as_ptr(), largo("Leitor MD").as_ptr(), MB_OK | icone);
        }
    }
}

// ---------------------------------------------------------------- Windows

#[cfg(windows)]
mod sistema {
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
}

// ---------------------------------------------------------------- Linux

#[cfg(not(windows))]
mod sistema {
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
}
