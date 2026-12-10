use super::*;

/// Front-matter do arquivo, como uma pequena tabela discreta.
pub(crate) fn metadados(ui: &mut Ui, p: &Paleta, pares: &[(String, String)]) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0_f32, p.borda))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("metadados").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, v) in pares {
                    ui.label(RichText::new(k).size(12.5).color(p.fraco));
                    ui.label(RichText::new(v).size(12.5).color(p.texto));
                    ui.end_row();
                }
            });
        });
}

/// Cor de fundo efetiva: se o item não tem fundo próprio, usa a da sidebar.
pub(crate) fn fundo_ou(fundo: Color32, padrao: Color32) -> Color32 {
    if fundo == Color32::TRANSPARENT {
        padrao
    } else {
        fundo
    }
}

impl App {
    /// Aviso discreto no rodapé que some sozinho depois de 1,6 s.
    pub(crate) fn mostrar_aviso(&mut self, ctx: &egui::Context, p: &Paleta) {
        let Some((texto, inicio)) = &self.aviso else { return };
        let passado = ctx.input(|i| i.time) - inicio;
        if passado > 1.6 {
            self.aviso = None;
            return;
        }
        let alfa = (((1.6 - passado) / 0.3).min(1.0)) as f32;
        egui::Area::new(egui::Id::new("aviso"))
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -24.0))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(alfa);
                egui::Frame::new()
                    .fill(p.janela)
                    .stroke(Stroke::new(1.0_f32, p.borda))
                    .corner_radius(8.0)
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| ui.label(RichText::new(texto.as_str()).color(p.texto).size(13.0)));
            });
        ctx.request_repaint();
    }

    pub(crate) fn conteudo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut abrir = false;
        let largura_max = self.cfg.largura_texto;
        let atalhos_dicas: Vec<(String, String)> = [
            (Acao::Abrir, "Abrir arquivos"),
            (Acao::AlternarSidebar, "Barra lateral"),
            (Acao::Configuracoes, "Configurações"),
        ]
        .into_iter()
        .map(|(a, t)| (formatar_atalho(ctx, &self.cfg.atalho(a)), t.to_owned()))
        .chain([("Ctrl+Tab".to_owned(), "Abas por uso recente".to_owned())])
        .collect();

        let padrao = self.busca.as_ref().and_then(Busca::regex);
        let secao_atual = padrao.as_ref().and_then(|_| self.ocorrencias.get(self.busca.as_ref()?.atual)).map(|o| o.secao);
        let mut links: Vec<String> = Vec::new();
        // Só na tela inicial: conferir se cada arquivo existe a cada quadro custava tempo
        // (um disco de rede demora para responder) e fazia a rolagem perder quadros.
        let recentes: Vec<PathBuf> = if self.docs.is_empty() {
            self.cfg.recentes.iter().map(PathBuf::from).filter(|p| p.is_file()).take(6).collect()
        } else {
            Vec::new()
        };
        let mut abrir_recente = None;
        let mut area = egui::Rect::NOTHING;
        let tamanho_texto = self.cfg.tamanho_texto;
        let rolar_teclado = std::mem::take(&mut self.rolar_teclado);
        // Link de um título copiado pelo "#" ao lado dele.
        let mut copiar_link: Option<String> = None;

        let cartao = !self.foco;
        let com_sumario = self.cfg.sumario_aberto && !self.docs.is_empty();
        let m = MARGEM_CARTAO as i8;
        let quadro = if cartao {
            let canto_direito = if com_sumario { 0 } else { RAIO_CARTAO };
            egui::Frame::new()
                .fill(p.fundo)
                .corner_radius(CornerRadius { nw: 0, ne: 0, sw: RAIO_CARTAO, se: canto_direito })
                .outer_margin(Margin {
                    left: if self.cfg.sidebar_aberta { 0 } else { m },
                    right: if com_sumario { 0 } else { m },
                    top: 0,
                    bottom: m,
                })
        } else {
            egui::Frame::new().fill(p.fundo)
        };
        egui::CentralPanel::default().frame(quadro).show(ctx, |ui| {
            area = ui.max_rect();
            if cartao {
                somar_cartao(ui.ctx(), area);
            }
            // A rolagem desenha até 3 px além da sua área (`clip_rect_margin`); no cartão isso
            // mostraria pedaços de letras na margem escura em volta dele.
            ui.style_mut().visuals.clip_rect_margin = 0.0;
            ui.set_clip_rect(ui.clip_rect().intersect(area));
            match self.docs.get_mut(self.ativa) {
                // Ctrl+U: o Markdown cru, selecionável, na mesma coluna do texto.
                Some(d) if d.fonte => {
                    egui::ScrollArea::vertical()
                        .id_salt(("fonte", d.caminho.display().to_string()))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let disponivel = ui.available_width();
                            let largura = largura_max.min(disponivel - 56.0).max(200.0);
                            let margem = ((disponivel - largura) / 2.0).max(28.0);
                            ui.horizontal(|ui| {
                                ui.add_space(margem);
                                ui.vertical(|ui| {
                                    ui.set_width(largura);
                                    ui.add_space(26.0);
                                    ui.add(
                                        egui::TextEdit::multiline(&mut d.texto.as_str())
                                            .font(FontId::monospace(tamanho_texto * 0.9))
                                            .text_color(p.texto)
                                            .frame(false)
                                            .desired_width(largura)
                                            .desired_rows(1),
                                    );
                                    ui.add_space(60.0);
                                    if rolar_teclado != 0.0 {
                                        ui.scroll_with_delta(vec2(0.0, -rolar_teclado));
                                    }
                                });
                            });
                        });
                }
                Some(d) => {
                    let nome_arquivo = d.nome_arquivo();
                    let Documento {
                        analise,
                        cache,
                        secoes_y,
                        rolar_para,
                        restaurar,
                        rolagem,
                        esquema_imagens,
                        caminho,
                        altura_total,
                        ..
                    } = d;
                    // id_salt pelo caminho: cada arquivo guarda a própria posição de rolagem.
                    let mut rolavel =
                        egui::ScrollArea::vertical().id_salt(("doc", caminho.display().to_string())).auto_shrink([false, false]);
                    if let Some(y) = restaurar.take() {
                        rolavel = rolavel.vertical_scroll_offset(y);
                    }
                    let saida = rolavel.show(ui, |ui| {
                        let origem = ui.cursor().top();
                        let disponivel = ui.available_width();
                        let largura = largura_max.min(disponivel - 56.0).max(200.0);
                        let margem = ((disponivel - largura) / 2.0).max(28.0);
                        ui.horizontal(|ui| {
                            ui.add_space(margem);
                            ui.vertical(|ui| {
                                ui.set_width(largura);
                                ui.add_space(26.0);
                                if !analise.metadados.is_empty() {
                                    metadados(ui, p, &analise.metadados);
                                    ui.add_space(14.0);
                                }
                                secoes_y.resize(analise.secoes.len(), 0.0);
                                let alertas = markdown::alertas(ui.visuals().dark_mode);
                                let fundo_busca = tema::misturar(p.fundo, p.destaque, 0.42);
                                for (i, secao) in analise.secoes.iter().enumerate() {
                                    // Cada seção começa num título: um respiro a mais antes dele
                                    // (mais espaço acima do título que abaixo).
                                    if i > 0 {
                                        ui.add_space(12.0);
                                    }
                                    let y0 = ui.cursor().top();
                                    let texto = match &padrao {
                                        Some(re) => Cow::Owned(markdown::destacar(&secao.texto, re)),
                                        None => Cow::Borrowed(secao.texto.as_str()),
                                    };
                                    ui.push_id(i, |ui| {
                                        if padrao.is_some() {
                                            ui.visuals_mut().code_bg_color = fundo_busca;
                                        }
                                        CommonMarkViewer::new()
                                            .syntax_theme_light(sintaxe::CLARO)
                                            .syntax_theme_dark(sintaxe::ESCURO)
                                            .default_implicit_uri_scheme(esquema_imagens.as_str())
                                            .alerts(alertas.clone())
                                            .show(ui, cache, &texto);
                                    });
                                    // O egui_commonmark zera os links a cada `show`: lê logo depois.
                                    links.extend(cache.link_hooks().iter().filter(|(_, &c)| c).map(|(l, _)| l.clone()));
                                    let y1 = ui.cursor().top();
                                    secoes_y[i] = y0 - origem;
                                    // "#" ao lado do título, ao passar o mouse: copia `arquivo.md#ancora`.
                                    if let Some(m) = analise.titulos.iter().find(|m| m.secao == i && m.fracao == 0.0) {
                                        use egui_commonmark_backend::misc::{ENTRELINHA, ENTRELINHA_TITULO, ESCALA_TITULOS};
                                        let escala = ESCALA_TITULOS[(m.titulo.nivel as usize).saturating_sub(1).min(5)];
                                        let h = tamanho_texto * escala * ENTRELINHA_TITULO;
                                        // O egui_commonmark põe uma linha de texto antes de cada título.
                                        let topo = y0 + tamanho_texto * ENTRELINHA;
                                        let esquerda = ui.min_rect().left();
                                        let faixa = egui::Rect::from_min_max(
                                            egui::pos2(esquerda - 34.0, topo),
                                            egui::pos2(esquerda + largura, topo + h),
                                        );
                                        if ui.rect_contains_pointer(faixa) {
                                            let r = egui::Rect::from_center_size(egui::pos2(esquerda - 17.0, topo + h / 2.0), vec2(24.0, 24.0));
                                            let resp = ui.interact(r, ui.id().with(("link_titulo", i)), Sense::click());
                                            let cor = if resp.hovered() { p.destaque } else { p.fraco };
                                            ui.painter().text(r.center(), Align2::CENTER_CENTER, "#", FontId::proportional(17.0), cor);
                                            if resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text("Copiar o link deste título")
                                                .clicked()
                                            {
                                                copiar_link = Some(format!("{nome_arquivo}#{}", m.titulo.slug));
                                            }
                                        }
                                    }
                                    if secao_atual == Some(i) {
                                        let x = ui.min_rect().left() - 16.0;
                                        let barra = egui::Rect::from_min_max(egui::pos2(x, y0 + 2.0), egui::pos2(x + 3.0, y1 - 6.0));
                                        ui.painter().rect_filled(barra, 2.0, p.destaque);
                                    }
                                    if let Some((alvo, fracao)) = *rolar_para {
                                        if alvo == i {
                                            *rolar_para = None;
                                            let y = y0 + (y1 - y0) * fracao;
                                            let r = egui::Rect::from_min_size(egui::pos2(ui.min_rect().left(), y - 18.0), vec2(1.0, 40.0));
                                            let titulo = analise.titulos.iter().any(|m| m.secao == i && m.fracao == fracao);
                                            ui.scroll_to_rect(r, Some(if titulo { Align::TOP } else { Align::Center }));
                                        }
                                    }
                                }
                                *altura_total = ui.cursor().top() - origem;
                                ui.add_space(60.0);
                                if rolar_teclado != 0.0 {
                                    ui.scroll_with_delta(vec2(0.0, -rolar_teclado));
                                }
                            });
                        });
                    });
                    *rolagem = saida.state.offset.y;
                }
                None => {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.28).max(30.0));
                        ui.label(RichText::new("Leitor MD").size(30.0).strong().color(p.texto));
                        ui.add_space(4.0);
                        ui.label(RichText::new("Abra ou arraste arquivos Markdown para começar").color(p.fraco));
                        ui.add_space(22.0);
                        let botao = egui::Button::new(RichText::new("Abrir arquivos").color(Color32::WHITE).size(15.0))
                            .fill(p.destaque)
                            .corner_radius(10.0)
                            .min_size(vec2(170.0, 40.0));
                        if ui.add(botao).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            abrir = true;
                        }
                        if !recentes.is_empty() {
                            ui.add_space(26.0);
                            ui.label(RichText::new("Recentes").size(12.0).color(p.fraco));
                            ui.add_space(4.0);
                            for c in &recentes {
                                let nome = c.file_name().map(|n| sem_extensao(&n.to_string_lossy())).unwrap_or_default();
                                let r = ui
                                    .add(egui::Label::new(RichText::new(nome).color(p.destaque_texto)).sense(Sense::click()))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(c.display().to_string());
                                if r.clicked() {
                                    abrir_recente = Some(c.clone());
                                }
                            }
                        }
                        ui.add_space(28.0);
                        for (tecla, texto) in &atalhos_dicas {
                            ui.horizontal(|ui| {
                                let total = 300.0;
                                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                                ui.allocate_ui_with_layout(vec2(150.0, 22.0), Layout::right_to_left(Align::Center), |ui| {
                                    egui::Frame::new()
                                        .fill(p.codigo)
                                        .corner_radius(5.0)
                                        .inner_margin(Margin::symmetric(6, 2))
                                        .show(ui, |ui| ui.label(RichText::new(tecla).monospace().size(12.0).color(p.texto)));
                                });
                                ui.add_space(6.0);
                                ui.label(RichText::new(texto).color(p.fraco));
                            });
                        }
                    });
                }
            }
        });

        if abrir {
            self.dialogo_abrir(ctx);
        }
        if let Some(l) = copiar_link {
            ctx.copy_text(l.clone());
            self.aviso = Some((format!("Link copiado: {l}"), ctx.input(|i| i.time)));
        }
        if let Some(c) = abrir_recente {
            self.abrir(c, ctx);
        }
        for l in links {
            self.abrir_link(&l, ctx);
        }
        if self.busca.is_some() && !self.docs.is_empty() {
            self.barra_busca(ctx, p, area);
        }
    }

    /// Barra de busca flutuante no canto do documento.
    pub(crate) fn barra_busca(&mut self, ctx: &egui::Context, p: &Paleta, area: egui::Rect) {
        let n = self.ocorrencias.len();
        let Some(b) = &mut self.busca else { return };
        let invalida = b.invalida();
        let mut fechar = false;
        let mut passo: Option<bool> = None;
        let largura = 420.0;
        egui::Area::new(egui::Id::new("barra_busca"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(area.right() - largura - 22.0, area.top() + 12.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.janela)
                    .stroke(Stroke::new(1.0_f32, p.borda))
                    .corner_radius(10.0)
                    .shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(40) })
                    .inner_margin(Margin { left: 10, right: 4, top: 4, bottom: 4 })
                    .show(ui, |ui| {
                        ui.set_width(largura - 14.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let r_icone = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()).0;
                            icones::desenhar(ui.painter(), r_icone.shrink(1.0), Icone::Buscar, p.fraco);
                            ui.add_space(4.0);
                            let campo = ui.add(
                                egui::TextEdit::singleline(&mut b.consulta.texto)
                                    .id(egui::Id::new("campo_busca"))
                                    .hint_text("Buscar no documento")
                                    .frame(false)
                                    .desired_width(140.0),
                            );
                            if std::mem::take(&mut b.focar) {
                                campo.request_focus();
                                if let Some(mut estado) = egui::TextEdit::load_state(ctx, campo.id) {
                                    let tudo = egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(b.consulta.texto.chars().count()),
                                    );
                                    estado.cursor.set_char_range(Some(tudo));
                                    estado.store(ctx, campo.id);
                                }
                            }
                            if campo.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                                passo = Some(ctx.input(|i| i.modifiers.shift));
                                campo.request_focus();
                            }
                            // Opções: maiúsculas, palavra inteira e expressão regular (como no VS Code).
                            for (ligada, rotulo, dica) in [
                                (&mut b.consulta.maiusculas, "Aa", "Diferenciar maiúsculas e minúsculas"),
                                (&mut b.consulta.palavra, "ab", "Só palavras inteiras"),
                                (&mut b.consulta.regex, ".*", "Expressão regular"),
                            ] {
                                let texto = RichText::new(rotulo).monospace().size(12.0).color(if *ligada { p.destaque_texto } else { p.fraco });
                                let mut botao = egui::Button::new(texto).selected(*ligada).min_size(vec2(26.0, 24.0));
                                if !*ligada {
                                    botao = botao.frame(false);
                                }
                                if ui.add(botao).on_hover_text(dica).clicked() {
                                    *ligada = !*ligada;
                                }
                            }
                            let contagem = if b.consulta.texto.is_empty() {
                                String::new()
                            } else if invalida {
                                "inválida".to_owned()
                            } else if n == 0 {
                                "nenhum".to_owned()
                            } else {
                                format!("{}/{}", b.atual + 1, n)
                            };
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icones::botao(ui, Icone::Fechar, "Fechar (Esc)", true, false).clicked() {
                                    fechar = true;
                                }
                                if icones::botao(ui, Icone::Abaixo, "Próxima (Enter)", n > 0, false).clicked() {
                                    passo = Some(false);
                                }
                                if icones::botao(ui, Icone::Acima, "Anterior (Shift+Enter)", n > 0, false).clicked() {
                                    passo = Some(true);
                                }
                                ui.label(RichText::new(contagem).size(12.0).color(p.fraco));
                            });
                        });
                    });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !self.config_aberta {
            fechar = true;
        }
        if fechar {
            self.busca = None;
        } else if let Some(para_tras) = passo {
            self.proxima_ocorrencia(para_tras);
        }
    }

    /// Painel à direita com os títulos do documento.
    pub(crate) fn sumario(&mut self, ctx: &egui::Context, p: &Paleta) {
        let Some(d) = self.docs.get_mut(self.ativa) else { return };
        let menor = d.analise.titulos.iter().map(|m| m.titulo.nivel).min().unwrap_or(1);
        // título visível: o último cujo topo já passou do alto da tela
        let visivel = d
            .analise
            .titulos
            .iter()
            .rposition(|m| d.posicao(m.secao, m.fracao).is_some_and(|y| y <= d.rolagem + 80.0));
        let mut ir = None;
        egui::SidePanel::right("sumario")
            .resizable(true)
            .default_width(240.0)
            .width_range(170.0..=420.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.fundo)
                    .corner_radius(CornerRadius { nw: 0, ne: 0, sw: 0, se: RAIO_CARTAO })
                    .outer_margin(Margin { left: 0, right: MARGEM_CARTAO as i8, top: 0, bottom: MARGEM_CARTAO as i8 })
                    .inner_margin(Margin { left: 10, right: 10, top: 14, bottom: 10 }),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let caixa = egui::Rect::from_min_max(r.min - vec2(10.0, 14.0), r.max + vec2(10.0, 10.0));
                somar_cartao(ui.ctx(), caixa);
                ui.style_mut().visuals.clip_rect_margin = 0.0;
                ui.painter().vline(caixa.left() + 0.5, caixa.y_range(), Stroke::new(1.0_f32, p.borda));
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Sumário").size(12.0).color(p.fraco));
                });
                ui.add_space(6.0);
                if d.analise.titulos.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Sem títulos").color(p.fraco));
                    });
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (i, m) in d.analise.titulos.iter().enumerate() {
                        let t = &m.titulo;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        let atual = visivel == Some(i);
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 6.0, p.hover);
                        }
                        if atual {
                            let barra = egui::Rect::from_min_size(rect.left_top() + vec2(0.0, 6.0), vec2(2.5, 16.0));
                            ui.painter().rect_filled(barra, 1.0, p.destaque);
                        }
                        let recuo = 10.0 + (t.nivel.saturating_sub(menor)) as f32 * 14.0;
                        let cor = if atual { p.texto } else { p.fraco };
                        let tamanho = if t.nivel == menor { 13.5 } else { 13.0 };
                        let g = texto_cortado(ui, &t.texto, FontId::proportional(tamanho), cor, rect.width() - recuo - 6.0);
                        ui.painter().galley(egui::pos2(rect.left() + recuo, rect.center().y - g.size().y / 2.0), g, cor);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&t.texto).clicked() {
                            ir = Some((m.secao, m.fracao));
                        }
                    }
                });
            });
        if ir.is_some() {
            d.rolar_para = ir;
        }
    }

    /// Painel no centro da janela com as abas em ordem de uso, enquanto o Ctrl está segurado.
    pub(crate) fn painel_ciclo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let Some(c) = self.ciclo else { return };
        let decorrido = ctx.input(|i| i.time) - c.inicio;
        if decorrido < ATRASO_PAINEL {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(ATRASO_PAINEL - decorrido));
            return;
        }
        let mut escolhida = None;
        egui::Area::new(egui::Id::new("painel_ctrl_tab"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(10.0).corner_radius(12.0).show(ui, |ui| {
                    ui.set_width(340.0);
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new("ABAS RECENTES").size(11.5).strong().color(p.fraco));
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (pos, &id) in self.recentes.ids().iter().enumerate() {
                            let Some(d) = self.docs.iter().find(|d| d.id == id) else { continue };
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                            let marcada = pos == c.indice;
                            let fundo = if marcada {
                                tema::misturar(p.janela, p.destaque, 0.18)
                            } else if resp.hovered() {
                                p.hover
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 8.0, fundo);
                            let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(16.0, 0.0), vec2(12.0, 14.0));
                            icones::desenhar(ui.painter(), r_icone, Icone::Documento, if marcada { p.destaque } else { p.fraco });
                            let g = texto_cortado(ui, &d.titulo(), FontId::proportional(14.0), p.texto, rect.width() - 44.0);
                            ui.painter().galley(egui::pos2(rect.left() + 32.0, rect.center().y - g.size().y / 2.0), g, p.texto);
                            if marcada {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                escolhida = Some(pos);
                            }
                        }
                    });
                });
            });
        if let Some(pos) = escolhida {
            if let Some(c) = &mut self.ciclo {
                c.indice = pos;
            }
            self.confirmar_ciclo();
        }
    }
}
