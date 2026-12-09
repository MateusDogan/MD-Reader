//! Instalar, atualizar e desinstalar pelo próprio executável, no Windows e no Linux. Tudo
//! fica no perfil do usuário, sem administrador:
//!
//! - `leitor_md --instalar`: copia este executável para a pasta de programas do usuário e
//!   registra o leitor para arquivos Markdown. No Windows, no registro (HKCU), para aparecer
//!   no "Abrir com" e em Aplicativos padrão; no Linux, com um atalho `.desktop`, o ícone e
//!   `xdg-mime`.
//! - `leitor_md --atualizar`: baixa a versão mais nova publicada no GitHub e a instala.
//! - `leitor_md --desinstalar`: desfaz o `--instalar` (a configuração do usuário fica).
//!
//! Se o leitor estiver aberto, ele recebe um pedido para fechar (e salva a sessão) e, depois
//! da instalação, abre de novo. Do código-fonte: `cargo instalar` (`.cargo/config.toml`).

use crate::instancia;
use serde::Deserialize;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
/// Commit de onde este executável foi compilado (`+` = com mudanças não commitadas).
/// `a` é uma versão maior que `b`? ("0.10.0" > "0.9.1"; partes que não são número valem 0.)
fn mais_nova(a: &str, b: &str) -> bool {
    let partes = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    partes(a) > partes(b)
}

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
  leitor_md --atualizar       baixa a versão mais nova do GitHub e instala
  leitor_md --desinstalar     remove a instalação e as associações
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
    if let Some(dados) = eframe::storage_dir(ID_APP).filter(|d| d.exists()) {
        msg.push_str(&format!("\nA configuração continua em {} (apague a pasta se quiser).", dados.display()));
    }
    Ok(msg)
}

/// Pede para a janela aberta fechar (ela salva a sessão) e espera ela sair.
/// Devolve `true` se havia uma janela aberta e ela fechou.
fn fechar_aberto() -> bool {
    if !instancia::pedir_para_fechar() {
        return false;
    }
    println!("Fechando o leitor aberto...");
    instancia::esperar_fechar(Duration::from_secs(8))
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

fn agora_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

// ---------------------------------------------------------------- atualizar

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<ArquivoRelease>,
}

#[derive(Deserialize)]
struct ArquivoRelease {
    name: String,
    /// Endereço na API (com credencial, para repositórios privados).
    url: String,
    browser_download_url: String,
    size: u64,
}

/// Nome do executável desta plataforma nas versões publicadas (o mesmo da CI).
fn nome_na_release() -> Result<&'static str, String> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => Ok("leitor_md-windows-x86_64.exe"),
        ("linux", "x86_64") => Ok("leitor_md-linux-x86_64"),
        (os, arq) => Err(format!("não há versão publicada para {os}/{arq}; compile com `cargo instalar`")),
    }
}

fn atualizar() -> Result<String, String> {
    let nome = nome_na_release()?;
    let repo = REPOSITORIO.trim_end_matches('/').trim_start_matches("https://github.com/");
    let api = format!("https://api.github.com/repos/{repo}/releases/latest");
    println!("Procurando a versão mais nova em {REPOSITORIO}...");

    let temp = env::temp_dir().join(format!("leitor_md-atualizar-{}", agora_ms()));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let resultado = baixar_e_instalar(&api, nome, &temp);
    let _ = fs::remove_dir_all(&temp);
    resultado
}

fn baixar_e_instalar(api: &str, nome: &str, temp: &Path) -> Result<String, String> {
    // Repositório público: a API responde sem credencial. Privado: responde 404 e é preciso
    // um token (GITHUB_TOKEN, GH_TOKEN ou a credencial que o git guardou para o github.com).
    let json = temp.join("release.json");
    let mut token = None;
    let mut codigo = curl(api, None, "application/vnd.github+json", &json)?;
    if codigo == 404 || codigo == 401 || codigo == 403 {
        if let Some(t) = token_github() {
            codigo = curl(api, Some(&t), "application/vnd.github+json", &json)?;
            token = Some(t);
        }
    }
    match codigo {
        200 => {}
        404 if token.is_none() => {
            return Err("nenhuma versão publicada (ou o repositório é privado: defina GITHUB_TOKEN ou entre no GitHub pelo git)".into())
        }
        404 => return Err("ainda não há nenhuma versão publicada no GitHub (Releases)".into()),
        c => return Err(format!("o GitHub respondeu {c} ao procurar a versão mais nova")),
    }
    let texto = fs::read_to_string(&json).map_err(|e| e.to_string())?;
    let release: Release = serde_json::from_str(&texto).map_err(|e| format!("resposta inesperada do GitHub: {e}"))?;
    let versao = release.tag_name.trim_start_matches('v').to_owned();
    if !mais_nova(&versao, VERSAO) {
        return Ok(format!("Já está na versão mais nova ({VERSAO})."));
    }
    let arquivo = release
        .assets
        .iter()
        .find(|a| a.name == nome)
        .ok_or(format!("a versão {versao} não tem o arquivo {nome}"))?;

    println!("Baixando a versão {versao} ({:.1} MB)...", arquivo.size as f64 / 1e6);
    let exe = temp.join(if cfg!(windows) { "leitor_md.exe" } else { "leitor_md" });
    let codigo = match &token {
        None => curl(&arquivo.browser_download_url, None, "application/octet-stream", &exe)?,
        Some(t) => curl(&arquivo.url, Some(t), "application/octet-stream", &exe)?,
    };
    if codigo != 200 {
        return Err(format!("o download falhou (HTTP {codigo})"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }

    // A versão nova se instala sozinha (ela sabe onde e como).
    let saida = Command::new(&exe)
        .arg("--instalar")
        .output()
        .map_err(|e| format!("não consegui rodar a versão baixada: {e}"))?;
    let texto = String::from_utf8_lossy(&saida.stdout).trim().to_owned();
    let erro = String::from_utf8_lossy(&saida.stderr).trim().to_owned();
    if saida.status.success() {
        Ok(format!("Atualizado de {VERSAO} para {versao}.\n{texto}"))
    } else {
        Err(format!("a instalação da versão {versao} falhou. {erro}"))
    }
}

/// Baixa `url` para o arquivo `saida` com o `curl` (vem no Windows 10/11 e na maioria dos
/// Linux) e devolve o código HTTP. As opções vão pela entrada padrão (`--config -`), para o
/// token não aparecer na lista de processos.
fn curl(url: &str, token: Option<&str>, aceita: &str, saida: &Path) -> Result<u16, String> {
    let aspas = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut config = format!(
        "url = {}\noutput = {}\nlocation\nsilent\nshow-error\nwrite-out = \"%{{http_code}}\"\n\
         header = {}\nheader = {}\n",
        aspas(url),
        aspas(&saida.to_string_lossy()),
        aspas(&format!("User-Agent: leitor-md/{VERSAO}")),
        aspas(&format!("Accept: {aceita}")),
    );
    if let Some(t) = token {
        config.push_str(&format!("header = {}\n", aspas(&format!("Authorization: Bearer {t}"))));
    }
    let mut filho = Command::new("curl")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("não achei o curl ({e}); no Linux: sudo apt install curl"))?;
    if let Some(mut entrada) = filho.stdin.take() {
        entrada.write_all(config.as_bytes()).map_err(|e| e.to_string())?;
    }
    let r = filho.wait_with_output().map_err(|e| e.to_string())?;
    let codigo = String::from_utf8_lossy(&r.stdout).trim().parse::<u16>().unwrap_or(0);
    if codigo == 0 {
        return Err(format!("o curl falhou: {}", String::from_utf8_lossy(&r.stderr).trim()));
    }
    Ok(codigo)
}

/// Token para ler um repositório privado: das variáveis de ambiente ou da credencial que o
/// git guardou para o github.com (sem perguntar nada, se não houver).
fn token_github() -> Option<String> {
    for var in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Some(t) = env::var(var).ok().filter(|t| !t.trim().is_empty()) {
            return Some(t.trim().to_owned());
        }
    }
    let mut git = Command::new("git")
        .args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    git.stdin.take()?.write_all(b"protocol=https\nhost=github.com\n\n").ok()?;
    let saida = git.wait_with_output().ok()?;
    let texto = String::from_utf8_lossy(&saida.stdout).into_owned();
    texto.lines().find_map(|l| l.strip_prefix("password=")).map(str::to_owned).filter(|t| !t.is_empty())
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

        // Applications\leitor_md.exe
        criar(APLICATIVO)?.set_value("FriendlyAppName", &"Leitor MD").map_err(erro(APLICATIVO))?;
        let chave = format!(r"{APLICATIVO}\shell\open\command");
        criar(&chave)?.set_value("", &comando).map_err(erro(&chave))?;
        let tipos = criar(&format!(r"{APLICATIVO}\SupportedTypes"))?;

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
            tipos.set_value(ext, &"").map_err(erro(APLICATIVO))?;
            associacoes.set_value(ext, &PROGID).map_err(erro(CAPACIDADES))?;

            // lista que o submenu "Abrir com" do Explorer usa
            let chave = format!(r"{EXPLORER}\{ext}\OpenWithProgids");
            let vazio = RegValue { bytes: Vec::new(), vtype: REG_NONE };
            criar(&chave)?.set_raw_value(PROGID, &vazio).map_err(erro(&chave))?;
            // primeira opção da lista de recentes do "Abrir com"
            let chave = format!(r"{EXPLORER}\{ext}\OpenWithList");
            primeiro_no_abrir_com(&criar(&chave)?).map_err(erro(&chave))?;
        }
        Ok(())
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

    fn primeiro_no_abrir_com(chave: &RegKey) -> std::io::Result<()> {
        let lista = letras(chave);
        let letra = match lista.iter().find(|(_, v)| v.eq_ignore_ascii_case(NOME_EXE)) {
            Some((c, _)) => *c,
            None => {
                let livre = ('a'..='z').find(|c| lista.iter().all(|(u, _)| u != c)).unwrap_or('z');
                chave.set_value(livre.to_string(), &NOME_EXE)?;
                livre
            }
        };
        let mru: String = chave.get_value("MRUList").unwrap_or_default();
        let mru: String = std::iter::once(letra).chain(mru.chars().filter(|&c| c != letra)).collect();
        chave.set_value("MRUList", &mru)
    }

    fn desregistrar_em(raiz: &RegKey) {
        let abrir = |caminho: &str| raiz.open_subkey_with_flags(caminho, KEY_ALL_ACCESS).ok();
        let _ = raiz.delete_subkey_all(format!(r"{CLASSES}\{PROGID}"));
        let _ = raiz.delete_subkey_all(APLICATIVO);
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
            if let Some(k) = abrir(&format!(r"{EXPLORER}\{ext}\OpenWithList")) {
                for (c, v) in letras(&k) {
                    if v.eq_ignore_ascii_case(NOME_EXE) {
                        let _ = k.delete_value(c.to_string());
                        let mru: String = k.get_value("MRUList").unwrap_or_default();
                        let _ = k.set_value("MRUList", &mru.replace(c, ""));
                    }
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
            antes.set_value("MRUList", &"a").unwrap();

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
            assert_eq!(valor(&lista, "b").unwrap(), NOME_EXE);
            assert_eq!(valor(&lista, "MRUList").unwrap(), "ba");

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
        fn exec_entre_aspas() {
            assert_eq!(exec(Path::new("/home/a b/leitor_md")), "\"/home/a b/leitor_md\"");
            assert_eq!(exec(Path::new("/x/100%/$y")), "\"/x/100%%/\\\\$y\"");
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

#[cfg(test)]
mod testes {
    #[test]
    fn compara_versoes() {
        assert!(super::mais_nova("0.2.1", "0.2.0"));
        assert!(super::mais_nova("0.10.0", "0.9.9"));
        assert!(!super::mais_nova("0.2.0", "0.2.1"));
        assert!(!super::mais_nova("0.2.0", "0.2.0"));
    }

    use super::*;

    #[test]
    fn le_comandos() {
        let a = |s: &str| vec![s.to_owned()];
        assert_eq!(comando(&a("--instalar")), Some(Comando::Instalar));
        assert_eq!(comando(&a("--uninstall")), Some(Comando::Desinstalar));
        assert_eq!(comando(&a("--versao")), Some(Comando::Versao));
        assert_eq!(comando(&a("notas.md")), None);
        assert_eq!(comando(&[]), None);
    }

    #[test]
    fn icone_desenha() {
        let tamanho = Some(eframe::egui::SizeHint::Size(128, 128));
        let img = egui_extras::image::load_svg_bytes_with_size(ICONE_SVG.as_bytes(), tamanho).unwrap();
        assert_eq!(img.size, [128, 128]);
    }

    /// Desenha o ícone do SVG nos tamanhos do Windows, cada um como PNG dentro do `.ico`.
    fn ico_do_svg() -> Vec<u8> {
        use image::ImageEncoder;
        let tamanhos = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
        let imagens: Vec<Vec<u8>> = tamanhos
            .iter()
            .map(|&t| {
                let dica = Some(eframe::egui::SizeHint::Size(t, t));
                let img = egui_extras::image::load_svg_bytes_with_size(ICONE_SVG.as_bytes(), dica).unwrap();
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                let mut png = Vec::new();
                image::codecs::png::PngEncoder::new(&mut png)
                    .write_image(&rgba, t, t, image::ExtendedColorType::Rgba8)
                    .unwrap();
                png
            })
            .collect();
        // ICONDIR (6 bytes) + uma ICONDIRENTRY (16 bytes) por imagem + os PNGs.
        let mut ico = vec![0, 0, 1, 0];
        ico.extend((tamanhos.len() as u16).to_le_bytes());
        let mut deslocamento = 6 + 16 * tamanhos.len() as u32;
        for (t, png) in tamanhos.iter().zip(&imagens) {
            let lado = if *t >= 256 { 0 } else { *t as u8 }; // 0 = 256
            ico.extend([lado, lado, 0, 0]);
            ico.extend(1u16.to_le_bytes()); // planos
            ico.extend(32u16.to_le_bytes()); // bits por pixel
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(deslocamento.to_le_bytes());
            deslocamento += png.len() as u32;
        }
        for png in imagens {
            ico.extend(png);
        }
        ico
    }

    /// Regera `assets/leitor-md.ico` depois de mudar o SVG:
    /// `cargo test gerar_ico -- --ignored`
    #[test]
    #[ignore]
    fn gerar_ico() {
        fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/leitor-md.ico"), ico_do_svg()).unwrap();
    }

    /// O `.ico` embutido no executável do Windows precisa acompanhar o SVG.
    #[test]
    fn ico_atualizado() {
        let gravado = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/leitor-md.ico")).unwrap();
        assert!(gravado == ico_do_svg(), "rode `cargo test gerar_ico -- --ignored` para regerar o .ico");
    }

    #[test]
    fn repositorio_vem_do_cargo_toml() {
        assert!(REPOSITORIO.starts_with("https://github.com/"), "{REPOSITORIO}");
    }
}
