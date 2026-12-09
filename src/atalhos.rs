use super::*;

/// As duas últimas pastas do caminho, para o topo: `leitor_md › exemplos`.
/// Atalho para exibir: `Ctrl+,` e `Alt+←` em vez de `Ctrl+Comma` e `Alt+Left`.
pub(crate) fn formatar_atalho(ctx: &egui::Context, a: &egui::KeyboardShortcut) -> String {
    ctx.format_shortcut(a)
        .split('+')
        .map(|t| match t {
            "Comma" => ",",
            "Period" => ".",
            "Minus" => "-",
            "Equals" => "=",
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            outro => outro,
        })
        .collect::<Vec<_>>()
        .join("+")
}

impl App {
    pub(crate) fn executar(&mut self, acao: Acao, ctx: &egui::Context) {
        let n = self.docs.len();
        match acao {
            Acao::Abrir => self.dialogo_abrir(ctx),
            Acao::FecharAba => {
                // Durante o ciclo, fecha a aba destacada no painel (como no Firefox).
                let alvo = self.destacada().unwrap_or(self.ativa);
                let ultima = self.docs.len() <= 1;
                self.fechar(alvo);
                // Fechou a última aba (ou não havia nenhuma): fecha o programa. A aba sai da
                // sessão antes, para não voltar na próxima vez.
                if ultima && self.cfg.fechar_com_ultima_aba {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Acao::ModoFoco => self.alternar_foco(ctx),
            Acao::Recarregar => self.recarregar_ativa(ctx),
            Acao::AlternarSidebar => self.cfg.sidebar_aberta = !self.cfg.sidebar_aberta,
            Acao::Voltar => self.navegar(true),
            Acao::Avancar => self.navegar(false),
            Acao::AbaProxima if n > 0 => self.ativa = (self.ativa + 1) % n,
            Acao::AbaAnterior if n > 0 => self.ativa = (self.ativa + n - 1) % n,
            Acao::AbaProxima | Acao::AbaAnterior => {}
            Acao::Configuracoes => self.config_aberta = !self.config_aberta,
            Acao::Sobre => self.sobre_aberto = !self.sobre_aberto,
            Acao::AbrirPorNome => self.nome_busca = Some(BuscaNome::nova()),
            Acao::AlternarArvore => self.cfg.arvore_aberta = !self.cfg.arvore_aberta,
            Acao::VerFonte => {
                if let Some(d) = self.docs.get_mut(self.ativa) {
                    d.fonte = !d.fonte;
                }
            }
            Acao::FecharPrograma => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Acao::Buscar => {
                if !self.docs.is_empty() {
                    self.busca.get_or_insert_with(Busca::default).focar = true;
                }
            }
            Acao::AlternarSumario => self.cfg.sumario_aberto = !self.cfg.sumario_aberto,
            Acao::ZoomMais => self.zoom(self.cfg.tamanho_texto + 1.0, ctx),
            Acao::ZoomMenos => self.zoom(self.cfg.tamanho_texto - 1.0, ctx),
            Acao::ZoomPadrao => self.zoom(TEXTO_PADRAO, ctx),
            Acao::AbrirNoEditor => {
                if let Some(d) = self.docs.get(self.ativa) {
                    if let Err(e) = abrir_no_editor(&self.cfg.editor, &d.caminho) {
                        self.aviso = Some((format!("Não consegui abrir o editor: {e}"), ctx.input(|i| i.time)));
                    }
                }
            }
        }
    }

    /// Entra ou sai do modo foco (e da tela cheia, se a opção estiver ligada).
    pub(crate) fn alternar_foco(&mut self, ctx: &egui::Context) {
        self.foco = !self.foco;
        if self.cfg.foco_tela_cheia {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.foco));
        }
        if self.foco {
            let atalho = formatar_atalho(&ctx, &self.cfg.atalho(Acao::ModoFoco));
            self.aviso = Some((format!("Modo foco: {atalho} ou Esc para sair"), ctx.input(|i| i.time)));
        }
    }

    /// Na tela de configurações: a próxima tecla apertada vira o atalho da ação.
    pub(crate) fn capturar_atalho(&mut self, ctx: &egui::Context) {
        let Some(acao) = self.gravando else { return };
        self.ctrl_tab_pendentes.clear();
        let tecla = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        if let Some((k, m)) = tecla {
            if !(k == Key::Escape && m.is_none()) {
                let atalho = KeyboardShortcut::new(config::normalizar_modificadores(m), k);
                self.cfg.definir_atalho(acao, atalho);
            }
            self.gravando = None;
            // Não deixa a tecla gravada disparar a ação nem fechar a janela.
            ctx.input_mut(|i| i.events.clear());
        }
    }

    pub(crate) fn atalhos(&mut self, ctx: &egui::Context) {
        // Ciclo do Ctrl+Tab: soltar o Ctrl confirma, Esc cancela.
        if self.ciclo.is_some() {
            let esc = ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::COMMAND, Key::Escape)
            });
            if esc {
                self.ciclo = None;
            } else if !ctx.input(|i| i.modifiers.command) {
                self.confirmar_ciclo();
            }
        }

        // Esc sai do modo foco (se não houver busca nem configurações abertas, que usam o Esc).
        if self.foco
            && self.ciclo.is_none()
            && self.busca.is_none()
            && !self.config_aberta
            && !self.sobre_aberto
            && self.nome_busca.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.alternar_foco(ctx);
        }

        // Ctrl+Tab já foi separado em `raw_input_hook` (antes do egui ver a tecla).
        let agora = ctx.input(|i| i.time);
        for para_tras in std::mem::take(&mut self.ctrl_tab_pendentes) {
            self.ciclar(para_tras, agora);
        }

        // Atalhos configuráveis. Os com mais modificadores primeiro, para Ctrl+Shift+X
        // não ser pego por um Ctrl+X.
        let mut lista: Vec<(Acao, KeyboardShortcut)> = Acao::TODAS.iter().map(|&a| (a, self.cfg.atalho(a))).collect();
        lista.sort_by_key(|(_, s)| {
            let m = s.modifiers;
            std::cmp::Reverse(m.alt as u8 + m.shift as u8 + m.command as u8 + m.ctrl as u8 + m.mac_cmd as u8)
        });
        let disparadas: Vec<Acao> =
            lista.into_iter().filter(|(_, s)| ctx.input_mut(|i| i.consume_shortcut(s))).map(|(a, _)| a).collect();
        for a in disparadas {
            self.executar(a, ctx);
        }

        // Fixos: Ctrl+1..8 vai para a aba N, Ctrl+9 para a última (como nos navegadores).
        let n = self.docs.len();
        let numeros = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
        for (i, k) in numeros.into_iter().enumerate() {
            if ctx.input_mut(|inp| inp.consume_key(Modifiers::COMMAND, k)) && i < n {
                self.ativa = i;
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num9)) && n > 0 {
            self.ativa = n - 1;
        }
        self.teclas_de_leitura(ctx);

        // "+" do teclado numérico também aumenta o texto.
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Plus)) {
            self.executar(Acao::ZoomMais, ctx);
        }
    }

    /// Ler sem mouse, como no `less` e nos leitores de PDF: j/k e setas (linhas), Espaço e
    /// PageDown/PageUp (páginas), g/Home e G/End (início e fim). Só quando nenhum campo de
    /// texto nem janela está aberto.
    pub(crate) fn teclas_de_leitura(&mut self, ctx: &egui::Context) {
        if self.docs.is_empty()
            || self.ciclo.is_some()
            || self.config_aberta
            || self.sobre_aberto
            || self.nome_busca.is_some()
            || ctx.wants_keyboard_input()
        {
            return;
        }
        let pagina = (ctx.screen_rect().height() - 140.0).max(100.0);
        let linha = self.cfg.tamanho_texto * 1.6 * 3.0;
        let fim = 1.0e7;
        // Com Shift primeiro: o egui ignora o Shift a mais ao comparar.
        let teclas = [
            (Modifiers::SHIFT, Key::G, fim),
            (Modifiers::SHIFT, Key::Space, -pagina),
            (Modifiers::NONE, Key::G, -fim),
            (Modifiers::NONE, Key::Home, -fim),
            (Modifiers::NONE, Key::End, fim),
            (Modifiers::NONE, Key::Space, pagina),
            (Modifiers::NONE, Key::PageDown, pagina),
            (Modifiers::NONE, Key::PageUp, -pagina),
            (Modifiers::NONE, Key::J, linha),
            (Modifiers::NONE, Key::ArrowDown, linha),
            (Modifiers::NONE, Key::K, -linha),
            (Modifiers::NONE, Key::ArrowUp, -linha),
        ];
        for (m, k, delta) in teclas {
            while ctx.input_mut(|i| i.consume_key(m, k)) {
                self.rolar_teclado += delta;
            }
        }
    }

    // ---------------------------------------------------------------- interface
}
