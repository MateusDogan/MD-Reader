use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AbaConfig {
    #[default]
    Aparencia,
    Atalhos,
}

impl App {
    pub(crate) fn janela_config(&mut self, ctx: &egui::Context, p: &Paleta) {
        if !self.config_aberta {
            return;
        }
        let resp = egui::Modal::new(egui::Id::new("configuracoes"))
            .backdrop_color(Color32::from_black_alpha(70))
            .frame(egui::Frame::popup(&ctx.style()).fill(p.janela).corner_radius(14.0).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.set_width(540.0);
                let mut fechar = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Configurações").size(20.0).strong().color(p.texto));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icones::botao(ui, Icone::Fechar, "Fechar (Esc)", true, false).clicked() {
                            fechar = true;
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for (aba, nome) in [(AbaConfig::Aparencia, "Aparência"), (AbaConfig::Atalhos, "Atalhos")] {
                        let sel = self.aba_config == aba;
                        let texto = RichText::new(nome).color(if sel { p.texto } else { p.fraco });
                        if ui.add(egui::Button::new(texto).selected(sel).min_size(vec2(96.0, 30.0))).clicked() {
                            self.aba_config = aba;
                            self.gravando = None;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .min_scrolled_height((ctx.screen_rect().height() - 300.0).clamp(300.0, 640.0))
                    .max_height((ctx.screen_rect().height() - 300.0).clamp(300.0, 640.0))
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                    match self.aba_config {
                        AbaConfig::Aparencia => self.config_aparencia(ui, p),
                        AbaConfig::Atalhos => self.config_atalhos(ui, p),
                    }
                });
                fechar
            });
        if (resp.inner || resp.should_close()) && self.gravando.is_none() {
            self.config_aberta = false;
        }
    }

    /// Janela "Sobre": ícone, versão, repositório, licença e como atualizar.
    pub(crate) fn janela_sobre(&mut self, ctx: &egui::Context, p: &Paleta) {
        if !self.sobre_aberto {
            return;
        }
        let resp = egui::Modal::new(egui::Id::new("sobre"))
            .backdrop_color(Color32::from_black_alpha(70))
            .frame(egui::Frame::popup(&ctx.style()).fill(p.janela).corner_radius(14.0).inner_margin(24.0))
            .show(ctx, |ui| {
                ui.set_width(360.0);
                let mut fechar = false;
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::from_bytes("bytes://leitor-md.svg", instalador::ICONE_SVG.as_bytes())
                            .fit_to_exact_size(vec2(64.0, 64.0)),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Leitor MD").size(22.0).strong().color(p.texto));
                    ui.label(RichText::new(format!("Versão {} · compilação {}", instalador::VERSAO, instalador::COMPILACAO)).color(p.fraco));
                    ui.add_space(10.0);
                    ui.label(RichText::new("Leitor de Markdown leve e nativo para Windows e Linux.").color(p.texto));
                    ui.add_space(8.0);
                    ui.hyperlink_to(RichText::new("Repositório no GitHub").color(p.destaque_texto), instalador::REPOSITORIO);
                    ui.add_space(10.0);
                    ui.label(RichText::new("Baixa o código novo (git pull), compila e reinstala.").size(12.5).color(p.fraco));
                    ui.add_space(4.0);
                    if ui.add(egui::Button::new("Atualizar pelo código").min_size(vec2(180.0, 30.0))).clicked() {
                        if let Err(e) = instalador::atualizar_em_terminal() {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("erro_atualizar"), e));
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new("Licença MIT · © 2026 Mateus Oliveira Dogan").size(12.0).color(p.fraco));
                    ui.add_space(12.0);
                    if ui.add(egui::Button::new("Fechar").min_size(vec2(100.0, 30.0))).clicked() {
                        fechar = true;
                    }
                });
                fechar
            });
        if resp.inner || resp.should_close() {
            self.sobre_aberto = false;
        }
    }

    pub(crate) fn config_aparencia(&mut self, ui: &mut Ui, p: &Paleta) {
        let titulo = |ui: &mut Ui, t: &str| {
            ui.add_space(8.0);
            ui.label(RichText::new(t).strong().color(p.texto));
            ui.add_space(2.0);
        };

        titulo(ui, "Tema");
        ui.horizontal(|ui| {
            for (t, nome) in [(Tema::Sistema, "Sistema"), (Tema::Claro, "Claro"), (Tema::Escuro, "Escuro")] {
                if ui.add(egui::Button::new(nome).selected(self.cfg.tema == t).min_size(vec2(90.0, 30.0))).clicked() {
                    self.cfg.tema = t;
                }
            }
        });

        titulo(ui, "Cor de destaque");
        ui.horizontal(|ui| {
            for (nome, cor) in CORES {
                let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                let c = Color32::from_rgb(cor[0], cor[1], cor[2]);
                if self.cfg.destaque == cor {
                    ui.painter().circle_stroke(rect.center(), 14.0, Stroke::new(2.0_f32, c));
                }
                ui.painter().circle_filled(rect.center(), if resp.hovered() { 11.0 } else { 10.0 }, c);
                if resp.on_hover_text(nome).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.cfg.destaque = cor;
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Personalizada").color(p.fraco));
            ui.color_edit_button_srgb(&mut self.cfg.destaque);
        });

        titulo(ui, "Tamanho do texto");
        ui.add(egui::Slider::new(&mut self.cfg.tamanho_texto, 10.0..=32.0).step_by(0.5).suffix(" px"));

        titulo(ui, "Largura máxima do texto");
        ui.add(egui::Slider::new(&mut self.cfg.largura_texto, 560.0..=1400.0).step_by(20.0).suffix(" px"));

        ui.add_space(8.0);
        ui.separator();
        titulo(ui, "Editor externo");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.cfg.editor).hint_text("code, notepad, gedit…").desired_width(220.0));
            let atalho = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::AbrirNoEditor));
            ui.label(RichText::new(format!("comando usado por \"Abrir no editor\" ({atalho})")).color(p.fraco).size(12.5));
        });
        titulo(ui, "Sessão");
        ui.checkbox(&mut self.cfg.restaurar_sessao, "Reabrir as abas da última vez ao iniciar");
        let fechar_aba = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::FecharAba));
        ui.checkbox(&mut self.cfg.fechar_com_ultima_aba, format!("{fechar_aba} na última aba fecha o programa"));
        titulo(ui, "Modo foco");
        let foco = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::ModoFoco));
        ui.checkbox(&mut self.cfg.foco_tela_cheia, format!("Usar tela cheia no modo foco ({foco})"));
        if !self.cfg.recentes.is_empty() && ui.button("Limpar arquivos recentes").clicked() {
            self.cfg.recentes.clear();
        }

        ui.add_space(16.0);
        if ui.button("Restaurar aparência padrão").clicked() {
            let padrao = Config::default();
            self.cfg.tema = padrao.tema;
            self.cfg.destaque = padrao.destaque;
            self.cfg.tamanho_texto = padrao.tamanho_texto;
            self.cfg.largura_texto = padrao.largura_texto;
        }
    }

    pub(crate) fn config_atalhos(&mut self, ui: &mut Ui, p: &Paleta) {
        ui.label(RichText::new("Clique num atalho e pressione a nova combinação. Esc cancela.").color(p.fraco));
        ui.add_space(8.0);
        let ctx = ui.ctx().clone();
        egui::Grid::new("grade_atalhos").num_columns(3).spacing([14.0, 8.0]).show(ui, |ui| {
            for a in Acao::TODAS {
                ui.label(RichText::new(a.nome()).color(p.texto));
                let gravando = self.gravando == Some(a);
                let texto = if gravando { "Pressione as teclas…".to_owned() } else { formatar_atalho(&ctx, &self.cfg.atalho(a)) };
                let rotulo = if gravando {
                    RichText::new(texto).color(p.destaque_texto)
                } else {
                    RichText::new(texto).monospace().color(p.texto)
                };
                let mut botao = egui::Button::new(rotulo).min_size(vec2(170.0, 28.0));
                if gravando {
                    botao = botao.stroke(Stroke::new(1.5_f32, p.destaque));
                }
                if ui.add(botao).clicked() {
                    self.gravando = if gravando { None } else { Some(a) };
                }
                ui.horizontal(|ui| {
                    if self.cfg.atalhos.contains_key(&a) {
                        let dica = format!("Voltar ao padrão ({})", formatar_atalho(&ctx, &a.padrao()));
                        if icones::botao(ui, Icone::Recarregar, &dica, true, false).clicked() {
                            self.cfg.atalhos.remove(&a);
                        }
                    }
                    if let Some(outra) = self.cfg.conflito(a) {
                        ui.label(RichText::new(format!("Conflito com \"{}\"", outra.nome())).color(ui.visuals().error_fg_color).size(12.0));
                    }
                });
                ui.end_row();
            }
        });

        ui.add_space(14.0);
        ui.label(RichText::new("Fixos").strong().color(p.texto));
        ui.add_space(4.0);
        egui::Grid::new("grade_fixos").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            for (tecla, texto) in [
                ("Ctrl+Tab / Ctrl+Shift+Tab", "Abas por uso recente (segure o Ctrl)"),
                ("Ctrl+1 … Ctrl+8", "Ir para a aba N"),
                ("Ctrl+9", "Ir para a última aba"),
                ("Botão do meio", "Fechar a aba clicada"),
                ("Arrastar uma aba", "Mudar a ordem das abas"),
                ("Enter / Shift+Enter", "Próxima / anterior ocorrência na busca"),
                ("Esc", "Fechar a busca"),
            ] {
                ui.label(RichText::new(tecla).monospace().color(p.texto));
                ui.label(RichText::new(texto).color(p.fraco));
                ui.end_row();
            }
        });

        ui.add_space(16.0);
        if ui.button("Restaurar atalhos padrão").clicked() {
            self.cfg.atalhos.clear();
            self.gravando = None;
        }
    }
}
