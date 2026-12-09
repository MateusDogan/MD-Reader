//! Modo de teste: um roteiro de passos que o próprio leitor executa, e um print da janela
//! tirado pelo egui. Serve para conferir a interface sem simular teclas no sistema
//! (os cliques são injetados só na entrada do leitor) e para a CI tirar prints no Linux.
//!
//! Variáveis de ambiente:
//! - `LEITOR_ROTEIRO`: passos separados por `;`, por exemplo
//!   `acao:AlternarSumario; esperar:0.5; clicar:225,733; busca:rust`
//! - `LEITOR_CAPTURA`: arquivo PNG para o print, tirado depois do último passo.
//! - `LEITOR_CAPTURA_SAIR`: se definida, fecha o leitor depois do print.
//!
//! No modo de teste o leitor não restaura nem salva a sessão e a configuração, e o modo foco
//! não põe a janela em tela cheia.
//!
//! Passos: `acao:<Acao>` (nome como em `config::Acao`), `busca:<texto>`, `mover:x,y`,
//! `apertar`, `soltar`, `clicar:x,y`, `rolar:<pontos>` (positivo desce o texto),
//! `tecla:<atalho>` (como `tecla:j`, `tecla:Shift+G`, `tecla:Ctrl+U`; só na entrada do leitor)
//! e `esperar:<segundos>`.

use eframe::egui::{self, pos2, Pos2};
use std::{collections::VecDeque, path::PathBuf};

/// Espera antes do primeiro passo (fontes, imagens e o primeiro desenho).
const ESPERA_INICIAL: f64 = 1.5;
/// Intervalo entre passos.
const INTERVALO: f64 = 0.15;

#[derive(Clone, Debug, PartialEq)]
pub enum Passo {
    /// Executar uma ação do leitor (o nome da variante de `Acao`).
    Acao(String),
    /// Abrir a busca com este texto.
    Busca(String),
    Mover(f32, f32),
    Apertar,
    Soltar,
    /// Rolar o conteúdo sob o mouse (pontos; positivo desce no documento).
    Rolar(f32),
    /// Apertar e soltar uma tecla (com modificadores), só dentro do leitor.
    Tecla(egui::Modifiers, egui::Key),
    Esperar(f64),
}

pub struct Roteiro {
    passos: VecDeque<Passo>,
    proximo_em: f64,
    captura: Option<PathBuf>,
    pub sair: bool,
    captura_pedida: bool,
    pos: Pos2,
    eventos: Vec<egui::Event>,
}

/// Lê um roteiro em texto (o formato de `LEITOR_ROTEIRO`).
pub fn ler_passos(texto: &str) -> Result<Vec<Passo>, String> {
    let mut passos = Vec::new();
    for item in texto.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (nome, arg) = item.split_once(':').map_or((item, ""), |(a, b)| (a.trim(), b.trim()));
        let ponto = |arg: &str| -> Result<(f32, f32), String> {
            let (x, y) = arg.split_once(',').ok_or(format!("esperava x,y em \"{item}\""))?;
            Ok((x.trim().parse().map_err(|_| format!("x inválido em \"{item}\""))?, y.trim().parse().map_err(|_| format!("y inválido em \"{item}\""))?))
        };
        match nome {
            "acao" => passos.push(Passo::Acao(arg.to_owned())),
            "busca" => passos.push(Passo::Busca(arg.to_owned())),
            "mover" => {
                let (x, y) = ponto(arg)?;
                passos.push(Passo::Mover(x, y));
            }
            "apertar" => passos.push(Passo::Apertar),
            "soltar" => passos.push(Passo::Soltar),
            "clicar" => {
                let (x, y) = ponto(arg)?;
                passos.extend([Passo::Mover(x, y), Passo::Apertar, Passo::Soltar]);
            }
            "tecla" => {
                let (m, k) = atalho(arg).ok_or(format!("tecla inválida em \"{item}\""))?;
                passos.push(Passo::Tecla(m, k));
            }
            "rolar" => passos.push(Passo::Rolar(arg.parse().map_err(|_| format!("valor inválido em \"{item}\""))?)),
            "esperar" => passos.push(Passo::Esperar(arg.parse().map_err(|_| format!("tempo inválido em \"{item}\""))?)),
            _ => return Err(format!("passo desconhecido: \"{item}\"")),
        }
    }
    Ok(passos)
}

/// `Ctrl+Shift+G` → (modificadores, tecla). Letras sozinhas valem minúsculas ou maiúsculas.
fn atalho(texto: &str) -> Option<(egui::Modifiers, egui::Key)> {
    let mut m = egui::Modifiers::NONE;
    let partes: Vec<&str> = texto.split('+').map(str::trim).collect();
    let (tecla, mods) = partes.split_last()?;
    for p in mods {
        match p.to_ascii_lowercase().as_str() {
            "ctrl" => {
                m.ctrl = true;
                m.command = true;
            }
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            _ => return None,
        }
    }
    let k = egui::Key::from_name(tecla).or_else(|| egui::Key::from_name(&tecla.to_uppercase()))?;
    Some((m, k))
}

impl Roteiro {
    /// Monta o roteiro a partir do ambiente; `None` se o modo de teste não foi pedido.
    pub fn do_ambiente() -> Option<Self> {
        let texto = std::env::var("LEITOR_ROTEIRO").ok();
        let captura = std::env::var_os("LEITOR_CAPTURA").map(PathBuf::from);
        if texto.is_none() && captura.is_none() {
            return None;
        }
        let passos = match ler_passos(texto.as_deref().unwrap_or("")) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("LEITOR_ROTEIRO: {e}");
                Vec::new()
            }
        };
        Some(Self {
            passos: passos.into(),
            proximo_em: ESPERA_INICIAL,
            captura,
            sair: std::env::var_os("LEITOR_CAPTURA_SAIR").is_some(),
            captura_pedida: false,
            pos: pos2(0.0, 0.0),
            eventos: Vec::new(),
        })
    }

    /// Passos de mouse viram eventos (injetados por `injetar`); os passos do leitor
    /// (ação, busca) são devolvidos para o app executar.
    pub fn proximo(&mut self, agora: f64) -> Option<Passo> {
        if agora < self.proximo_em {
            return None;
        }
        let passo = self.passos.pop_front()?;
        self.proximo_em = agora + INTERVALO;
        match passo {
            Passo::Mover(x, y) => {
                self.pos = pos2(x, y);
                self.eventos.push(egui::Event::PointerMoved(self.pos));
                None
            }
            Passo::Apertar | Passo::Soltar => {
                self.eventos.push(egui::Event::PointerButton {
                    pos: self.pos,
                    button: egui::PointerButton::Primary,
                    pressed: passo == Passo::Apertar,
                    modifiers: egui::Modifiers::NONE,
                });
                None
            }
            Passo::Rolar(d) => {
                self.eventos.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -d),
                    modifiers: egui::Modifiers::NONE,
                });
                None
            }
            Passo::Tecla(modifiers, key) => {
                for pressed in [true, false] {
                    self.eventos.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
                }
                None
            }
            Passo::Esperar(s) => {
                self.proximo_em = agora + s;
                None
            }
            outro => Some(outro),
        }
    }

    /// Chamada no `raw_input_hook`: entrega ao egui os eventos de mouse do roteiro.
    pub fn injetar(&mut self, raw: &mut egui::RawInput) {
        raw.events.append(&mut self.eventos);
    }

    /// Terminou os passos e já pode tirar o print (devolve o arquivo uma vez só).
    pub fn pedir_captura(&mut self, agora: f64) -> bool {
        let pronto = self.passos.is_empty() && agora >= self.proximo_em + 0.3;
        if pronto && !self.captura_pedida && self.captura.is_some() {
            self.captura_pedida = true;
            return true;
        }
        false
    }

    pub fn terminou(&self, agora: f64) -> bool {
        self.passos.is_empty() && agora >= self.proximo_em + 0.3 && (self.captura.is_none() || self.captura_pedida)
    }

    /// Salva o print recebido do egui.
    pub fn salvar(&self, imagem: &egui::ColorImage) -> Result<PathBuf, String> {
        let caminho = self.captura.clone().ok_or("sem LEITOR_CAPTURA")?;
        let bytes: Vec<u8> = imagem.pixels.iter().flat_map(|c| c.to_array()).collect();
        let [l, a] = imagem.size;
        image::save_buffer_with_format(&caminho, &bytes, l as u32, a as u32, image::ColorType::Rgba8, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(caminho)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_roteiro() {
        let p = ler_passos("acao:Buscar; busca: rust ;clicar:10,20; rolar:300; esperar:0.5").unwrap();
        assert_eq!(
            p,
            vec![
                Passo::Acao("Buscar".into()),
                Passo::Busca("rust".into()),
                Passo::Mover(10.0, 20.0),
                Passo::Apertar,
                Passo::Soltar,
                Passo::Rolar(300.0),
                Passo::Esperar(0.5),
            ]
        );
        let t = ler_passos("tecla:j; tecla:Shift+G; tecla:Ctrl+U").unwrap();
        assert_eq!(t[0], Passo::Tecla(egui::Modifiers::NONE, egui::Key::J));
        assert_eq!(t[1], Passo::Tecla(egui::Modifiers::SHIFT, egui::Key::G));
        assert!(matches!(t[2], Passo::Tecla(m, egui::Key::U) if m.command));
        assert!(ler_passos("tecla:Hiper+X").is_err());
        assert!(ler_passos("voar:1").is_err());
        assert!(ler_passos("clicar:1").is_err());
    }
}
