//! Configurações do usuário (tema, cores, texto e atalhos), salvas pelo eframe entre sessões.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ações que têm atalho configurável.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Acao {
    Abrir,
    FecharAba,
    Recarregar,
    AlternarSidebar,
    Voltar,
    Avancar,
    AbaProxima,
    AbaAnterior,
    Configuracoes,
    FecharPrograma,
    Buscar,
    AlternarSumario,
    ZoomMais,
    ZoomMenos,
    ZoomPadrao,
    AbrirNoEditor,
    ModoFoco,
    Sobre,
    VerFonte,
    AbrirPorNome,
    AlternarArvore,
}

impl Acao {
    pub const TODAS: [Acao; 21] = [
        Acao::Abrir,
        Acao::FecharAba,
        Acao::Recarregar,
        Acao::AlternarSidebar,
        Acao::Voltar,
        Acao::Avancar,
        Acao::AbaProxima,
        Acao::AbaAnterior,
        Acao::Configuracoes,
        Acao::FecharPrograma,
        Acao::Buscar,
        Acao::AlternarSumario,
        Acao::ZoomMais,
        Acao::ZoomMenos,
        Acao::ZoomPadrao,
        Acao::AbrirNoEditor,
        Acao::ModoFoco,
        Acao::Sobre,
        Acao::VerFonte,
        Acao::AbrirPorNome,
        Acao::AlternarArvore,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Acao::Abrir => "Abrir arquivos",
            Acao::FecharAba => "Fechar aba",
            Acao::Recarregar => "Recarregar",
            Acao::AlternarSidebar => "Mostrar/ocultar a barra lateral",
            Acao::Voltar => "Voltar",
            Acao::Avancar => "Avançar",
            Acao::AbaProxima => "Próxima aba (ordem da barra)",
            Acao::AbaAnterior => "Aba anterior (ordem da barra)",
            Acao::Configuracoes => "Configurações",
            Acao::FecharPrograma => "Fechar o programa",
            Acao::Buscar => "Buscar no documento",
            Acao::AlternarSumario => "Mostrar/ocultar o sumário",
            Acao::ZoomMais => "Aumentar o texto",
            Acao::ZoomMenos => "Diminuir o texto",
            Acao::ZoomPadrao => "Tamanho padrão do texto",
            Acao::AbrirNoEditor => "Abrir no editor",
            Acao::ModoFoco => "Modo foco",
            Acao::Sobre => "Sobre o Leitor MD",
            Acao::VerFonte => "Ver o Markdown (código-fonte)",
            Acao::AbrirPorNome => "Abrir arquivo por nome",
            Acao::AlternarArvore => "Mostrar/ocultar a árvore de pastas",
        }
    }

    pub fn padrao(self) -> KeyboardShortcut {
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let alt = |k| KeyboardShortcut::new(Modifiers::ALT, k);
        match self {
            Acao::Abrir => ctrl(Key::O),
            Acao::FecharAba => ctrl(Key::W),
            Acao::Recarregar => KeyboardShortcut::new(Modifiers::NONE, Key::F5),
            Acao::AlternarSidebar => ctrl(Key::B),
            Acao::Voltar => alt(Key::ArrowLeft),
            Acao::Avancar => alt(Key::ArrowRight),
            Acao::AbaProxima => ctrl(Key::PageDown),
            Acao::AbaAnterior => ctrl(Key::PageUp),
            Acao::Configuracoes => ctrl(Key::Comma),
            Acao::FecharPrograma => ctrl(Key::D),
            Acao::Buscar => ctrl(Key::F),
            Acao::AlternarSumario => KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::O),
            Acao::ZoomMais => ctrl(Key::Equals),
            Acao::ZoomMenos => ctrl(Key::Minus),
            Acao::ZoomPadrao => ctrl(Key::Num0),
            Acao::AbrirNoEditor => ctrl(Key::E),
            Acao::ModoFoco => KeyboardShortcut::new(Modifiers::NONE, Key::F11),
            Acao::Sobre => KeyboardShortcut::new(Modifiers::NONE, Key::F1),
            Acao::VerFonte => ctrl(Key::U),
            Acao::AbrirPorNome => ctrl(Key::P),
            Acao::AlternarArvore => KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::E),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tema {
    Sistema,
    Claro,
    Escuro,
}

impl Tema {
    pub fn preferencia(self) -> egui::ThemePreference {
        match self {
            Tema::Sistema => egui::ThemePreference::System,
            Tema::Claro => egui::ThemePreference::Light,
            Tema::Escuro => egui::ThemePreference::Dark,
        }
    }
}

pub const MAX_RECENTES: usize = 12;
pub const TEXTO_PADRAO: f32 = 15.0;

/// Cores de destaque prontas (a primeira é o padrão, no tom do Claude).
pub const CORES: [(&str, [u8; 3]); 6] = [
    ("Terracota", [0xD9, 0x77, 0x57]),
    ("Azul", [0x3B, 0x82, 0xF6]),
    ("Verde", [0x10, 0xA3, 0x7F]),
    ("Roxo", [0x8B, 0x5C, 0xF6]),
    ("Rosa", [0xE5, 0x48, 0x8A]),
    ("Grafite", [0x6B, 0x72, 0x80]),
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub tema: Tema,
    pub destaque: [u8; 3],
    pub tamanho_texto: f32,
    pub largura_texto: f32,
    pub sidebar_aberta: bool,
    pub sumario_aberto: bool,
    /// Árvore de pastas na barra lateral, abaixo das abas.
    pub arvore_aberta: bool,
    /// Reabrir as abas da última sessão ao iniciar.
    pub restaurar_sessao: bool,
    /// O modo foco também põe a janela em tela cheia.
    pub foco_tela_cheia: bool,
    /// Fechar a última aba com o atalho (Ctrl+W) fecha o programa.
    pub fechar_com_ultima_aba: bool,
    /// Comando do editor externo (Ctrl+E). Vazio = Bloco de Notas / xdg-open.
    pub editor: String,
    /// Arquivos abertos recentemente (o mais novo primeiro).
    pub recentes: Vec<String>,
    /// Só os atalhos alterados; os demais usam o padrão de `Acao::padrao`.
    pub atalhos: BTreeMap<Acao, KeyboardShortcut>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tema: Tema::Sistema,
            destaque: CORES[0].1,
            tamanho_texto: TEXTO_PADRAO,
            largura_texto: 720.0,
            sidebar_aberta: true,
            sumario_aberto: false,
            arvore_aberta: true,
            restaurar_sessao: true,
            foco_tela_cheia: true,
            fechar_com_ultima_aba: true,
            editor: "code".to_owned(),
            recentes: Vec::new(),
            atalhos: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn atalho(&self, a: Acao) -> KeyboardShortcut {
        self.atalhos.get(&a).copied().unwrap_or_else(|| a.padrao())
    }

    pub fn definir_atalho(&mut self, a: Acao, s: KeyboardShortcut) {
        if s == a.padrao() {
            self.atalhos.remove(&a);
        } else {
            self.atalhos.insert(a, s);
        }
    }

    /// Outra ação que usa o mesmo atalho, se houver.
    pub fn conflito(&self, a: Acao) -> Option<Acao> {
        let s = self.atalho(a);
        Acao::TODAS.into_iter().find(|&b| b != a && self.atalho(b) == s)
    }

    /// Coloca o arquivo no topo da lista de recentes.
    pub fn lembrar_recente(&mut self, caminho: &str) {
        self.recentes.retain(|c| c != caminho);
        self.recentes.insert(0, caminho.to_owned());
        self.recentes.truncate(MAX_RECENTES);
    }

    pub fn cor_destaque(&self) -> egui::Color32 {
        let [r, g, b] = self.destaque;
        egui::Color32::from_rgb(r, g, b)
    }
}

/// Converte as teclas apertadas na forma usada pelos atalhos:
/// Ctrl (ou Cmd no macOS) vira `command`, para casar com `Modifiers::COMMAND`.
pub fn normalizar_modificadores(m: Modifiers) -> Modifiers {
    Modifiers {
        alt: m.alt,
        shift: m.shift,
        command: m.command || m.ctrl || m.mac_cmd,
        ctrl: false,
        mac_cmd: false,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn padroes_nao_conflitam() {
        let c = Config::default();
        for a in Acao::TODAS {
            assert_eq!(c.conflito(a), None, "{a:?}");
        }
    }

    #[test]
    fn definir_padrao_remove_personalizacao() {
        let mut c = Config::default();
        c.definir_atalho(Acao::Abrir, KeyboardShortcut::new(Modifiers::COMMAND, Key::P));
        assert_eq!(c.atalhos.len(), 1);
        c.definir_atalho(Acao::Abrir, Acao::Abrir.padrao());
        assert!(c.atalhos.is_empty());
    }

    #[test]
    fn detecta_conflito() {
        let mut c = Config::default();
        c.definir_atalho(Acao::Abrir, Acao::FecharAba.padrao());
        assert_eq!(c.conflito(Acao::Abrir), Some(Acao::FecharAba));
    }

    #[test]
    fn recentes_sem_repetir() {
        let mut c = Config::default();
        for i in 0..20 {
            c.lembrar_recente(&format!("{i}.md"));
        }
        c.lembrar_recente("5.md");
        assert_eq!(c.recentes.len(), MAX_RECENTES);
        assert_eq!(c.recentes[0], "5.md");
        assert_eq!(c.recentes.iter().filter(|r| *r == "5.md").count(), 1);
    }

    #[test]
    fn ctrl_vira_command() {
        let m = normalizar_modificadores(Modifiers { ctrl: true, ..Modifiers::NONE });
        assert_eq!(m, Modifiers::COMMAND);
    }
}
