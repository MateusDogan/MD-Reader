//! Instância única: a primeira janela escuta numa porta local; as próximas
//! execuções mandam os arquivos para ela e saem, em vez de abrir outra janela.
//!
//! Protocolo (texto, uma conexão por pedido):
//!   cliente -> "LEITORMD 1\n" + um caminho absoluto por linha, depois fecha a escrita
//!   servidor -> "OK\n"
//! A resposta "OK" garante que quem escuta na porta é mesmo o Leitor MD.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

const MAGICA: &str = "LEITORMD 1";

/// Porta fixa só no loopback. Num sistema com vários usuários logados ao mesmo tempo,
/// cada um precisaria de uma porta própria; para uso pessoal, uma basta.
fn endereco() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 47_813))
}

/// Tenta entregar os arquivos a uma janela já aberta. Devolve `true` se ela aceitou.
pub fn enviar_para_existente(arquivos: &[PathBuf]) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&endereco(), Duration::from_millis(300)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));

    let mut msg = format!("{MAGICA}\n");
    for p in arquivos {
        msg.push_str(&p.to_string_lossy());
        msg.push('\n');
    }
    if s.write_all(msg.as_bytes()).is_err() || s.shutdown(Shutdown::Write).is_err() {
        return false;
    }
    let mut resposta = String::new();
    let _ = s.take(16).read_to_string(&mut resposta);
    resposta.trim() == "OK"
}

/// Ocupa a porta. Se outra instância já a ocupa (ou falhar), devolve `None`
/// e o programa segue como janela independente.
pub fn escutar() -> Option<TcpListener> {
    TcpListener::bind(endereco()).ok()
}

/// Atende pedidos em segundo plano, repassando os caminhos pelo canal.
pub fn atender(listener: TcpListener, tx: Sender<Vec<PathBuf>>, acordar: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        for conexao in listener.incoming() {
            let Ok(mut s) = conexao else { continue };
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut linhas = BufReader::new(&s).lines().map_while(Result::ok);
            if linhas.next().as_deref() != Some(MAGICA) {
                continue; // não é o Leitor MD: ignora
            }
            let caminhos: Vec<PathBuf> = linhas.filter(|l| !l.is_empty()).map(PathBuf::from).collect();
            let _ = s.write_all(b"OK\n");
            if tx.send(caminhos).is_err() {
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
