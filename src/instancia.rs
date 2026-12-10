//! Instância única: a primeira janela escuta numa porta local; as próximas
//! execuções mandam os arquivos para ela e saem, em vez de abrir outra janela.
//!
//! Protocolo (texto, uma conexão por pedido):
//!   cliente -> "LEITORMD 2\n" + um caminho absoluto por linha, depois fecha a escrita
//!   servidor -> "OK\n"
//! A resposta "OK" garante que quem escuta na porta é mesmo o Leitor MD. A linha "?sair" pede
//! para a janela fechar (salvando a sessão); o instalador usa antes de trocar o executável.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};

const MAGICA: &str = "LEITORMD 2";

/// O que outra execução do programa pediu à janela aberta.
#[derive(Debug, PartialEq)]
pub enum Pedido {
    /// Abrir estes arquivos (lista vazia: só trazer a janela para a frente).
    Abrir(Vec<PathBuf>),
    /// Fechar a janela.
    Sair,
}

/// Porta fixa só no loopback. Num sistema com vários usuários logados ao mesmo tempo,
/// cada um precisaria de uma porta própria; para uso pessoal, uma basta.
fn endereco() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 47_813))
}

/// Manda um pedido à janela aberta. Devolve `true` se ela respondeu "OK".
fn enviar(cabecalho: &str, linhas: &[String]) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&endereco(), Duration::from_millis(300)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));

    let mut msg = format!("{cabecalho}\n");
    for l in linhas {
        msg.push_str(l);
        msg.push('\n');
    }
    if s.write_all(msg.as_bytes()).is_err() || s.shutdown(Shutdown::Write).is_err() {
        return false;
    }
    let mut resposta = String::new();
    let _ = s.take(16).read_to_string(&mut resposta);
    resposta.trim() == "OK"
}

/// Tenta entregar os arquivos a uma janela já aberta. Devolve `true` se ela aceitou.
pub fn enviar_para_existente(arquivos: &[PathBuf]) -> bool {
    let linhas: Vec<String> = arquivos.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    enviar(MAGICA, &linhas)
}

/// Pede para a janela aberta fechar. Devolve `true` se havia uma janela e ela aceitou.
pub fn pedir_para_fechar() -> bool {
    enviar(MAGICA, &["?sair".to_owned()])
}

/// Espera a janela aberta fechar (a porta fica livre quando o processo termina).
pub fn esperar_fechar(limite: Duration) -> bool {
    let inicio = Instant::now();
    while inicio.elapsed() < limite {
        if TcpStream::connect_timeout(&endereco(), Duration::from_millis(200)).is_err() {
            return true;
        }
        thread::sleep(Duration::from_millis(150));
    }
    false
}

/// Ocupa a porta. Se outra instância já a ocupa (ou falhar), devolve `None`
/// e o programa segue como janela independente.
pub fn escutar() -> Option<TcpListener> {
    TcpListener::bind(endereco()).ok()
}

/// Lê um pedido (as linhas depois do cabeçalho). `None` se não for do Leitor MD.
fn ler_pedido(cabecalho: Option<&str>, linhas: impl Iterator<Item = String>) -> Option<Pedido> {
    if cabecalho? != MAGICA {
        return None;
    }
    let mut caminhos = Vec::new();
    for l in linhas.filter(|l| !l.is_empty()) {
        match l.as_str() {
            "?sair" => return Some(Pedido::Sair),
            _ if l.starts_with('?') => {} // comando desconhecido: ignora
            _ => caminhos.push(PathBuf::from(l)),
        }
    }
    Some(Pedido::Abrir(caminhos))
}

/// Atende pedidos em segundo plano, repassando-os pelo canal.
pub fn atender(listener: TcpListener, tx: Sender<Pedido>, acordar: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        for conexao in listener.incoming() {
            let Ok(mut s) = conexao else { continue };
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut linhas = BufReader::new(&s).lines().map_while(Result::ok);
            let cabecalho = linhas.next();
            let Some(pedido) = ler_pedido(cabecalho.as_deref(), linhas) else {
                continue; // não é o Leitor MD: ignora
            };
            let _ = s.write_all(b"OK\n");
            if tx.send(pedido).is_err() {
                break; // a janela fechou
            }
            acordar();
        }
    });
}

/// No Windows, só o processo em primeiro plano pode trazer outra janela para a frente.
/// Quem foi aberto pelo duplo clique tem essa permissão e a cede à janela existente.
pub fn permitir_foco() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
            windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY,
        );
    }
}
