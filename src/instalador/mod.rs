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
pub const ICONE_SVG: &str = include_str!("../../assets/leitor-md.svg");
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

// Parte de cada sistema: registrar/desregistrar as associações e apagar o exe ao sair.
#[cfg(windows)]
#[path = "windows.rs"]
mod sistema;
#[cfg(not(windows))]
#[path = "linux.rs"]
mod sistema;
