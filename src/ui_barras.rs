use super::*;

/// Texto numa linha só, cortado com "…" se passar da largura.
pub(crate) fn texto_cortado(ui: &Ui, texto: &str, fonte: FontId, cor: Color32, largura: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(texto.to_owned(), fonte, cor);
    job.wrap = egui::text::TextWrapping {
        max_width: largura.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

/// Desenha uma aba da barra lateral. `fechar`: `Some(sobre)` mostra o botão de fechar
/// (`sobre` = o mouse está em cima dele).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pintar_aba(
    ui: &Ui,
    pintor: &egui::Painter,
    p: &Paleta,
    d: &Documento,
    rect: egui::Rect,
    fundo: Color32,
    ativa: bool,
    fechar: Option<bool>,
) {
    pintor.rect_filled(rect, 9.0, fundo);
    let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(14.0, 16.0));
    icones::desenhar(pintor, r_icone, Icone::Documento, if ativa { p.destaque } else { p.fraco });

    let x0 = rect.left() + 36.0;
    let largura_texto = rect.right() - x0 - if fechar.is_some() { 34.0 } else { 10.0 };
    let nome = texto_cortado(ui, &d.titulo(), FontId::proportional(14.0), p.texto, largura_texto);
    let pasta = texto_cortado(ui, &d.nome_da_pasta(), FontId::proportional(11.5), p.fraco, largura_texto);
    pintor.galley(egui::pos2(x0, rect.top() + 7.0), nome, p.texto);
    pintor.galley(egui::pos2(x0, rect.top() + 27.0), pasta, p.fraco);

    if let Some(sobre_x) = fechar {
        let r_fechar = egui::Rect::from_center_size(rect.right_center() - vec2(18.0, 0.0), vec2(22.0, 22.0));
        if sobre_x {
            pintor.rect_filled(r_fechar, 6.0, tema::misturar(fundo_ou(fundo, p.sidebar), p.texto, 0.1));
        }
        icones::desenhar(pintor, r_fechar.shrink(6.0), Icone::Fechar, if sobre_x { p.texto } else { p.fraco });
    }
}

/// Linha de menu: texto à esquerda e atalho (apagado) à direita.
pub(crate) fn item_menu(ui: &mut Ui, texto: &str, atalho: &str) -> bool {
    let largura = ui.available_width().max(230.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(largura, 30.0), Sense::click());
    let v = ui.visuals();
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, v.widgets.hovered.weak_bg_fill);
    }
    let cor = v.widgets.noninteractive.fg_stroke.color;
    let fonte = egui::TextStyle::Body.resolve(ui.style());
    ui.painter().text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, texto, fonte, cor);
    let pequena = egui::TextStyle::Small.resolve(ui.style());
    ui.painter()
        .text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, atalho, pequena, cor.gamma_multiply(0.55));
    resp.clicked()
}

/// Altura de uma aba na barra lateral e a distância entre o topo de uma e o da próxima.
pub(crate) const ALTURA_ABA: f32 = 48.0;

pub(crate) const PASSO_ABA: f32 = 50.0;

pub(crate) const ALTURA_TOPO: f32 = 44.0;

/// Faixa do alto da janela (menu, barra lateral e botões da janela).
pub(crate) const ALTURA_FAIXA: f32 = 36.0;

/// O painel do documento é um cartão arredondado, afastado das bordas da janela.
pub(crate) const MARGEM_CARTAO: f32 = 8.0;
pub(crate) const RAIO_CARTAO: u8 = 12;

/// Junta `r` ao retângulo do cartão deste quadro (cabeçalho, texto e sumário).
pub(crate) fn somar_cartao(ctx: &egui::Context, r: egui::Rect) {
    let id = egui::Id::new("cartao");
    let nr = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let atual = d.get_temp::<(u64, egui::Rect)>(id).filter(|(q, _)| *q == nr).map_or(r, |(_, c)| c.union(r));
        d.insert_temp(id, (nr, atual));
    });
}

/// Fundo da janela: a cor da barra lateral, que aparece em volta do cartão.
pub(crate) fn fundo_da_janela(ctx: &egui::Context, p: &Paleta) {
    ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.screen_rect(), 0.0, p.sidebar);
}

/// Borda fina em volta do cartão (por cima do conteúdo, que não chega até ela).
pub(crate) fn borda_do_cartao(ctx: &egui::Context, p: &Paleta) {
    let nr = ctx.cumulative_pass_nr();
    let Some((q, r)) = ctx.data(|d| d.get_temp::<(u64, egui::Rect)>(egui::Id::new("cartao"))) else { return };
    if q != nr {
        return;
    }
    let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("borda_cartao")));
    pintor.rect_stroke(r, RAIO_CARTAO, Stroke::new(1.0_f32, p.borda), egui::StrokeKind::Inside);
}

/// Botão "Sumário" do cabeçalho: ícone e texto; ligado, ganha o fundo da aba ativa.
pub(crate) fn botao_sumario(ui: &mut Ui, p: &Paleta, ligado: bool) -> egui::Response {
    let g = ui.fonts(|f| f.layout_no_wrap("Sumário".to_owned(), FontId::proportional(13.0), p.texto));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 28.0), Sense::click());
    let fundo = if ligado {
        p.selecionado
    } else if resp.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 8.0, fundo);
    let cor_icone = if ligado { p.destaque_texto } else { p.fraco };
    let cor_texto = if ligado || resp.hovered() { p.texto } else { p.fraco };
    let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(17.0, 0.0), vec2(13.0, 12.0));
    icones::desenhar(ui.painter(), r_icone, Icone::Sumario, cor_icone);
    ui.painter().galley(egui::pos2(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, cor_texto);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, ligado, "Sumário"));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Sem a moldura do sistema, desenha uma borda fina em volta da janela (exceto maximizada).
pub(crate) fn borda_da_janela(ctx: &egui::Context, p: &Paleta) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("borda")));
    pintor.rect_stroke(ctx.screen_rect(), 0.0, Stroke::new(1.0_f32, p.borda), egui::StrokeKind::Inside);
}

/// Botão de largura total com ícone e texto, como o "+ Criar" da sidebar do Claude.
pub(crate) fn botao_lista(ui: &mut egui::Ui, p: &Paleta, icone: Icone, texto: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, p.hover);
    }
    let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(13.0, 13.0));
    icones::desenhar(ui.painter(), r_icone, icone, p.texto);
    ui.painter().text(rect.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, texto, FontId::proportional(14.0), p.texto);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Arrastar move a janela; clique duplo maximiza/restaura (como numa barra de título).
pub(crate) fn tratar_arrasto(ctx: &egui::Context, r: &egui::Response) {
    if r.double_clicked() {
        let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Registra o fundo do painel como área de arrasto. Chamada antes dos widgets,
/// para que botões e textos desenhados depois recebam o clique primeiro.
pub(crate) fn area_de_arrasto(ui: &mut egui::Ui, id: &str) {
    let r = ui.interact(ui.max_rect(), ui.id().with(id), Sense::click_and_drag());
    tratar_arrasto(ui.ctx(), &r);
}

/// Sem decoração do sistema, as bordas para redimensionar são nossas: perto da borda
/// mostra o cursor de redimensionar e, ao apertar, pede ao sistema para redimensionar.
pub(crate) fn bordas_redimensionar(ctx: &egui::Context) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let r = ctx.screen_rect();
    let m = 5.0;
    let (e, d, c, b) = (pos.x < r.left() + m, pos.x > r.right() - m, pos.y < r.top() + m, pos.y > r.bottom() - m);
    let dir = match (e, d, c, b) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
        (true, ..) => (D::West, C::ResizeWest),
        (_, true, ..) => (D::East, C::ResizeEast),
        (_, _, true, _) => (D::North, C::ResizeNorth),
        (.., true) => (D::South, C::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(dir.1);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir.0));
    }
}

/// O mouse está sobre o botão de maximizar, segundo o Windows (veja `janela_windows`).
pub(crate) fn sobre_maximizar() -> bool {
    #[cfg(windows)]
    return janela_windows::sobre_maximizar();
    #[cfg(not(windows))]
    false
}

impl App {
    /// Botões de navegação (☰ e sidebar). Ficam no topo da sidebar,
    /// ou no topo do conteúdo quando a sidebar está fechada, como no app do Claude.
    pub(crate) fn botoes_nav(&self, ui: &mut egui::Ui, acoes: &mut Vec<Acao>) {
        let ctx = ui.ctx().clone();
        let cfg = &self.cfg;
        let atalho = |a: Acao| formatar_atalho(&ctx, &cfg.atalho(a));
        ui.spacing_mut().item_spacing.x = 2.0;

        let id_menu = ui.make_persistent_id("menu");
        let aberto = ui.memory(|m| m.is_popup_open(id_menu));
        let menu = icones::botao(ui, Icone::Menu, "Menu", true, aberto);
        if menu.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id_menu));
        }
        egui::popup_below_widget(ui, id_menu, &menu, PopupCloseBehavior::CloseOnClick, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (rotulo, a) in [
                ("Abrir arquivos…", Acao::Abrir),
                ("Recarregar", Acao::Recarregar),
                ("Fechar aba", Acao::FecharAba),
                ("Abrir no editor", Acao::AbrirNoEditor),
                ("Ver o Markdown", Acao::VerFonte),
                ("Buscar…", Acao::Buscar),
            ] {
                if item_menu(ui, rotulo, &atalho(a)) {
                    acoes.push(a);
                }
            }
            ui.separator();
            for (rotulo, a) in [
                ("Barra lateral", Acao::AlternarSidebar),
                ("Sumário", Acao::AlternarSumario),
                ("Configurações", Acao::Configuracoes),
            ] {
                if item_menu(ui, rotulo, &atalho(a)) {
                    acoes.push(a);
                }
            }
            let recentes: Vec<PathBuf> = cfg.recentes.iter().map(PathBuf::from).filter(|p| p.is_file()).take(8).collect();
            if !recentes.is_empty() {
                ui.separator();
                ui.label(RichText::new("   Recentes").size(11.5).color(ui.visuals().weak_text_color()));
                for p in recentes {
                    let nome = p.file_name().map(|n| sem_extensao(&n.to_string_lossy())).unwrap_or_default();
                    let pasta = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if item_menu(ui, &nome, &pasta) {
                        self.abrir_pendentes.borrow_mut().push(p);
                    }
                }
            }
            ui.separator();
            if item_menu(ui, "Atualizar pelo código", "") {
                if let Err(e) = instalador::atualizar_em_terminal() {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("erro_atualizar"), e));
                }
            }
            if item_menu(ui, "Sobre o Leitor MD", &atalho(Acao::Sobre)) {
                acoes.push(Acao::Sobre);
            }
            if item_menu(ui, "Sair", &atalho(Acao::FecharPrograma)) {
                acoes.push(Acao::FecharPrograma);
            }
        });

        let dica = format!("Barra lateral ({})", atalho(Acao::AlternarSidebar));
        if icones::botao(ui, Icone::Sidebar, &dica, true, false).clicked() {
            acoes.push(Acao::AlternarSidebar);
        }
    }

    /// Menu da engrenagem (pé da barra lateral): configurações, tema, tamanho do texto e vista.
    pub(crate) fn menu_opcoes(&self, ui: &mut Ui, p: &Paleta, acoes: &mut Vec<Acao>, tema: &mut Option<Tema>, atalhos: &mut bool) {
        let ctx = ui.ctx().clone();
        let atalho = |a: Acao| formatar_atalho(&ctx, &self.cfg.atalho(a));
        ui.set_min_width(250.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let fechar = |ui: &mut Ui| ui.memory_mut(|m| m.close_popup());
        if item_menu(ui, "Configurações…", &atalho(Acao::Configuracoes)) {
            acoes.push(Acao::Configuracoes);
            fechar(ui);
        }
        if item_menu(ui, "Atalhos de teclado…", "") {
            *atalhos = true;
            fechar(ui);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("Tema").color(p.texto));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                for (t, nome) in [(Tema::Escuro, "Escuro"), (Tema::Claro, "Claro"), (Tema::Sistema, "Sistema")] {
                    let sel = self.cfg.tema == t;
                    let texto = RichText::new(nome).size(12.5).color(if sel { p.texto } else { p.fraco });
                    if ui.add(egui::Button::new(texto).selected(sel).min_size(vec2(0.0, 24.0))).clicked() {
                        *tema = Some(t);
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("Texto").color(p.texto));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                let dica = format!("Aumentar ({})", atalho(Acao::ZoomMais));
                if icones::botao(ui, Icone::Mais, &dica, true, false).clicked() {
                    acoes.push(Acao::ZoomMais);
                }
                let r = ui
                    .add(
                        egui::Label::new(RichText::new(format!("{} px", self.cfg.tamanho_texto)).size(12.5).color(p.texto))
                            .sense(Sense::click()),
                    )
                    .on_hover_text(format!("Tamanho padrão ({})", atalho(Acao::ZoomPadrao)));
                if r.clicked() {
                    acoes.push(Acao::ZoomPadrao);
                }
                let dica = format!("Diminuir ({})", atalho(Acao::ZoomMenos));
                if icones::botao(ui, Icone::Menos, &dica, true, false).clicked() {
                    acoes.push(Acao::ZoomMenos);
                }
            });
        });
        ui.separator();
        if item_menu(ui, "Sumário", &atalho(Acao::AlternarSumario)) {
            acoes.push(Acao::AlternarSumario);
            fechar(ui);
        }
        if item_menu(ui, "Barra lateral", &atalho(Acao::AlternarSidebar)) {
            acoes.push(Acao::AlternarSidebar);
            fechar(ui);
        }
        if item_menu(ui, "Modo foco", &atalho(Acao::ModoFoco)) {
            acoes.push(Acao::ModoFoco);
            fechar(ui);
        }
        ui.separator();
        if item_menu(ui, "Sobre o Leitor MD", &atalho(Acao::Sobre)) {
            acoes.push(Acao::Sobre);
            fechar(ui);
        }
    }

    /// No modo foco o topo some. Encostar o mouse no alto da janela mostra uma barra pequena
    /// com o nome do arquivo e o botão para sair (fora da tela cheia, ela também move a janela).
    pub(crate) fn barra_foco(&mut self, ctx: &egui::Context, p: &Paleta) {
        let id = egui::Id::new("barra_foco");
        let pos = ctx.input(|i| i.pointer.hover_pos());
        let ultima = ctx.memory(|m| m.area_rect(id));
        let perto = pos.is_some_and(|pos| pos.y <= 8.0 || ultima.is_some_and(|r| r.expand(16.0).contains(pos)));
        let t = ctx.animate_bool_with_time(id.with("visivel"), perto, 0.15);
        if t == 0.0 {
            return;
        }
        let titulo = self.docs.get(self.ativa).map_or_else(|| "Leitor MD".to_owned(), |d| d.titulo());
        let atalho = formatar_atalho(ctx, &self.cfg.atalho(Acao::ModoFoco));
        let tela_cheia = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let mut sair = false;
        egui::Area::new(id)
            .anchor(Align2::CENTER_TOP, vec2(0.0, 12.0 * t - 4.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_opacity(t);
                egui::Frame::new()
                    .fill(p.janela)
                    .stroke(Stroke::new(1.0_f32, p.borda))
                    .corner_radius(10.0)
                    .shadow(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(40) })
                    .inner_margin(Margin { left: 14, right: 6, top: 5, bottom: 5 })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let nome = ui.add(
                                egui::Label::new(RichText::new(&titulo).color(p.texto).size(13.5))
                                    .selectable(false)
                                    .sense(Sense::click_and_drag()),
                            );
                            if !tela_cheia {
                                tratar_arrasto(ctx, &nome);
                            }
                            ui.add_space(10.0);
                            let texto = RichText::new(format!("Sair do modo foco  {atalho}")).size(12.5).color(p.fraco);
                            if ui.add(egui::Button::new(texto).min_size(vec2(0.0, 26.0))).clicked() {
                                sair = true;
                            }
                        });
                    });
            });
        if sair {
            self.alternar_foco(ctx);
        }
    }

    /// Faixa fina no alto da janela, da largura toda: menu e barra lateral à esquerda,
    /// minimizar, maximizar e fechar à direita. Serve para arrastar a janela.
    pub(crate) fn faixa(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut acoes: Vec<Acao> = Vec::new();
        let maximizada = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut botao_maximizar = None;
        egui::TopBottomPanel::top("faixa")
            .exact_height(ALTURA_FAIXA)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(Margin { left: 8, right: 0, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                area_de_arrasto(ui, "arrastar_faixa");
                ui.horizontal_centered(|ui| {
                    self.botoes_nav(ui, &mut acoes);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if icones::botao_janela(ui, Janela::Fechar, ALTURA_FAIXA, false).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let tipo = if maximizada { Janela::Restaurar } else { Janela::Maximizar };
                        let r = icones::botao_janela(ui, tipo, ALTURA_FAIXA, sobre_maximizar());
                        if r.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximizada));
                        }
                        botao_maximizar = Some(r.rect);
                        if icones::botao_janela(ui, Janela::Minimizar, ALTURA_FAIXA, false).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });
        // No Windows, o botão de maximizar responde como o do sistema (menu do Snap Layouts).
        #[cfg(windows)]
        janela_windows::definir_botao_maximizar(ctx, botao_maximizar);
        let _ = botao_maximizar;
        for a in acoes {
            self.executar(a, ctx);
        }
    }

    /// Cabeçalho do painel do documento: nome, caminho (com o botão de copiar) e o botão do sumário.
    pub(crate) fn topo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut acoes: Vec<Acao> = Vec::new();
        let doc = self.docs.get(self.ativa).map(|d| (d.titulo(), trilha(&d.caminho), d.caminho.display().to_string()));
        // Etiquetas ao lado do caminho: codificação (quando não é UTF-8) e modo código-fonte.
        let mut etiquetas: Vec<(&str, String)> = Vec::new();
        if let Some(d) = self.docs.get(self.ativa) {
            if let Some(c) = d.codificacao {
                etiquetas.push((c, "O arquivo não está em UTF-8; foi convertido para exibir".to_owned()));
            }
            if d.fonte {
                let atalho = formatar_atalho(ctx, &self.cfg.atalho(Acao::VerFonte));
                etiquetas.push(("Markdown", format!("Mostrando o código-fonte ({atalho} volta ao texto)")));
            }
        }
        let sumario_aberto = self.cfg.sumario_aberto;
        let dica_sumario = format!("Sumário ({})", formatar_atalho(ctx, &self.cfg.atalho(Acao::AlternarSumario)));
        let esquerda = if self.cfg.sidebar_aberta { 0 } else { MARGEM_CARTAO as i8 };

        egui::TopBottomPanel::top("topo")
            .exact_height(ALTURA_TOPO)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.fundo)
                    .corner_radius(CornerRadius { nw: RAIO_CARTAO, ne: RAIO_CARTAO, sw: 0, se: 0 })
                    .outer_margin(Margin { left: esquerda, right: MARGEM_CARTAO as i8, top: 0, bottom: 0 })
                    .inner_margin(Margin { left: 16, right: 8, top: 0, bottom: 0 }),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let caixa = egui::Rect::from_min_max(egui::pos2(r.left() - 16.0, r.top()), egui::pos2(r.right() + 8.0, r.bottom()));
                somar_cartao(ui.ctx(), caixa);
                ui.painter().hline(caixa.x_range(), caixa.bottom() - 0.5, Stroke::new(1.0_f32, p.borda));
                ui.horizontal_centered(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if doc.is_some() && botao_sumario(ui, p, sumario_aberto).on_hover_text(&dica_sumario).clicked() {
                            acoes.push(Acao::AlternarSumario);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            match &doc {
                                Some((nome, pasta, completo)) => {
                                    ui.add(
                                        egui::Label::new(RichText::new(nome).strong().color(p.texto).size(14.5))
                                            .wrap_mode(TextWrapMode::Truncate)
                                            .selectable(false),
                                    )
                                    .on_hover_text(completo);
                                    let r = ui
                                        .add(
                                            egui::Label::new(RichText::new(pasta).color(p.fraco).size(12.5))
                                                .wrap_mode(TextWrapMode::Truncate)
                                                .sense(Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(completo);
                                    // botão de copiar o caminho completo; vira um "ok" por um instante
                                    let id_copia = egui::Id::new("caminho_copiado");
                                    let agora = ctx.input(|i| i.time);
                                    let copiado = ctx.data(|d| d.get_temp::<f64>(id_copia)).is_some_and(|t| agora - t < 1.5);
                                    let icone = if copiado { Icone::Check } else { Icone::Copiar };
                                    let dica = if copiado { "Caminho copiado" } else { "Copiar o caminho completo" };
                                    let b = icones::botao(ui, icone, dica, true, copiado);
                                    if copiado {
                                        ctx.request_repaint_after(std::time::Duration::from_millis(1600));
                                    }
                                    if b.clicked() || r.clicked() {
                                        ctx.copy_text(completo.clone());
                                        ctx.data_mut(|d| d.insert_temp(id_copia, agora));
                                    }
                                    for (texto, dica) in &etiquetas {
                                        let g = texto_cortado(ui, texto, FontId::proportional(11.0), p.fraco, 200.0);
                                        let (rect, r) = ui.allocate_exact_size(g.size() + vec2(12.0, 4.0), Sense::hover());
                                        ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.0_f32, p.borda), egui::StrokeKind::Inside);
                                        ui.painter().galley(rect.min + vec2(6.0, 2.0), g, p.fraco);
                                        r.on_hover_text(dica);
                                    }
                                }
                                None => {
                                    ui.add(egui::Label::new(RichText::new("Leitor MD").strong().color(p.texto).size(14.5)).selectable(false));
                                }
                            }
                        });
                    });
                });
            });
        for a in acoes {
            self.executar(a, ctx);
        }
    }

    /// Lista de abas da barra lateral. A aba arrastada segue o mouse por cima das outras, que
    /// abrem espaço para ela; ao soltar, ela desliza até o lugar. Devolve (origem, destino)
    /// quando uma aba é solta num lugar novo.
    pub(crate) fn lista_de_abas(
        &mut self,
        ui: &mut Ui,
        p: &Paleta,
        ativar: &mut Option<usize>,
        fechar: &mut Option<usize>,
    ) -> Option<(usize, usize)> {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = PASSO_ABA - ALTURA_ABA;
        let largura = ui.available_width();
        let lugares: Vec<(egui::Rect, egui::Response)> = (0..self.docs.len())
            .map(|_| ui.allocate_exact_size(vec2(largura, ALTURA_ABA), Sense::click_and_drag()))
            .collect();
        if lugares.is_empty() {
            return None;
        }

        // FLIP: uma aba que mudou de lugar na lista (arrastada, fechada, movida) continua onde
        // estava na tela e desliza até o lugar novo. Se a lista não foi desenhada no quadro
        // anterior (barra lateral escondida), não há o que animar.
        let quadro = ctx.cumulative_pass_nr();
        if quadro > self.quadro_abas + 1 {
            self.anim_abas.clear();
        }
        self.quadro_abas = quadro;
        self.anim_abas.retain(|id, _| self.docs.iter().any(|d| d.id == *id));
        for (i, d) in self.docs.iter().enumerate() {
            let (lugar, desloc) = self.anim_abas.entry(d.id).or_insert((i, 0.0));
            if *lugar != i {
                *desloc += (*lugar as f32 - i as f32) * PASSO_ABA;
                *lugar = i;
            }
        }

        // Arrasto: a aba segue o mouse (só na vertical, dentro da lista).
        for (i, (rect, resp)) in lugares.iter().enumerate() {
            if resp.drag_started_by(egui::PointerButton::Primary) {
                let pega = ctx.input(|e| e.pointer.press_origin()).map_or(ALTURA_ABA / 2.0, |o| o.y - rect.top());
                self.arrasto = Some(Arrasto { origem: i, pega });
                self.assentando = None;
            }
        }
        if self.arrasto.is_some_and(|a| a.origem >= lugares.len()) {
            self.arrasto = None;
        }
        let arrasto = self.arrasto;
        let mut destino = None;
        let mut soltar = None;
        if let Some(a) = arrasto {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let natural = lugares[a.origem].0;
            let primeiro = lugares[0].0.top();
            let ultimo = lugares[lugares.len() - 1].0.top();
            let y = ctx.pointer_latest_pos().map_or(natural.top() + a.pega, |pos| pos.y);
            let topo = (y - a.pega).clamp(primeiro, ultimo);
            let d = (((topo - primeiro) / PASSO_ABA).round() as usize).min(lugares.len() - 1);
            destino = Some(d);
            let id = self.docs[a.origem].id;
            if let Some(v) = self.anim_abas.get_mut(&id) {
                v.1 = topo - natural.top();
            }
            // Rola a lista quando a aba passa da parte visível.
            let r = natural.translate(vec2(0.0, topo - natural.top()));
            if !ui.clip_rect().contains_rect(r) {
                ui.scroll_to_rect(r, None);
            }
            let cancelar = ctx.input(|e| e.key_pressed(Key::Escape));
            if cancelar || !ctx.input(|e| e.pointer.primary_down()) {
                self.arrasto = None;
                self.assentando = Some(id);
                if !cancelar && d != a.origem {
                    soltar = Some((a.origem, d));
                }
            }
        }

        // As abas entre a origem e o destino abrem espaço; as outras voltam ao lugar.
        let dt = ctx.input(|e| e.stable_dt).min(0.05);
        let fator = 1.0 - (-dt * 18.0).exp();
        let mut animando = false;
        for (i, d) in self.docs.iter().enumerate() {
            let alvo = match (arrasto, destino) {
                (Some(a), _) if i == a.origem => continue,
                (Some(a), Some(dest)) if a.origem < dest && i > a.origem && i <= dest => -PASSO_ABA,
                (Some(a), Some(dest)) if dest < a.origem && i >= dest && i < a.origem => PASSO_ABA,
                _ => 0.0,
            };
            if let Some(v) = self.anim_abas.get_mut(&d.id) {
                v.1 += (alvo - v.1) * fator;
                if (alvo - v.1).abs() < 0.3 {
                    v.1 = alvo;
                } else {
                    animando = true;
                }
            }
        }
        if animando {
            ctx.request_repaint();
        }
        if let Some(id) = self.assentando {
            if self.anim_abas.get(&id).is_none_or(|v| v.1 == 0.0) {
                self.assentando = None;
            }
        }

        // Desenho: cada aba no lugar mais o deslocamento; a arrastada (ou a que acabou de ser
        // solta) vai numa camada por cima, com sombra.
        let por_cima = arrasto.map(|a| a.origem).or_else(|| self.assentando.and_then(|id| self.indice_do_id(id)));
        let livre = arrasto.is_none();
        for (i, (d, (lugar, resp))) in self.docs.iter().zip(lugares).enumerate() {
            let ativa = i == self.ativa;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, ativa, d.titulo()));
            let sobre = livre && ui.rect_contains_pointer(lugar);
            // botão de fechar (por cima do item, então recebe o clique primeiro)
            let r_fechar = egui::Rect::from_center_size(lugar.right_center() - vec2(18.0, 0.0), vec2(22.0, 22.0));
            let mostrar_x = sobre || ativa;
            let x = ui.interact(r_fechar, ui.id().with(("fechar", d.id)), Sense::click());
            let rect = lugar.translate(vec2(0.0, self.anim_abas.get(&d.id).map_or(0.0, |v| v.1)));
            if Some(i) == por_cima {
                let camada = egui::LayerId::new(egui::Order::Foreground, ui.id().with("aba_por_cima"));
                let pintor = ctx.layer_painter(camada).with_clip_rect(ui.clip_rect().expand(16.0));
                let sombra = egui::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(if ui.visuals().dark_mode { 120 } else { 40 }),
                };
                pintor.add(sombra.as_shape(rect, 9.0));
                let fundo = if ativa { p.selecionado } else { p.hover };
                pintar_aba(ui, &pintor, p, d, rect, fundo, ativa, ativa.then_some(false));
            } else if ui.is_rect_visible(rect) {
                let fundo = if ativa {
                    p.selecionado
                } else if sobre {
                    p.hover
                } else {
                    Color32::TRANSPARENT
                };
                pintar_aba(ui, ui.painter(), p, d, rect, fundo, ativa, mostrar_x.then_some(x.hovered()));
            }
            if livre {
                if mostrar_x && x.clicked() {
                    *fechar = Some(i);
                } else if resp.clicked() {
                    *ativar = Some(i);
                }
                if resp.middle_clicked() {
                    *fechar = Some(i);
                }
                resp.on_hover_text(d.caminho.display().to_string());
            }
        }
        soltar
    }

    pub(crate) fn sidebar(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut ativar = None;
        let mut fechar = None;
        let mut abrir = false;
        let mut acoes: Vec<Acao> = Vec::new();
        let mut mover = None;
        let mut tema_novo = None;
        let mut abrir_atalhos = false;
        let dica_abrir = format!("Abrir arquivos ({})", formatar_atalho(ctx, &self.cfg.atalho(Acao::Abrir)));

        egui::SidePanel::left("sidebar")
            .show_separator_line(false)
            .resizable(true)
            .default_width(250.0)
            .width_range(190.0..=440.0)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(Margin { left: 8, right: MARGEM_CARTAO as i8, top: 2, bottom: 8 }))
            .show(ctx, |ui| {
                // pé da barra: nome do programa e a engrenagem com as opções
                egui::TopBottomPanel::bottom("pe_sidebar")
                    .show_separator_line(false)
                    .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 6, bottom: 0 }))
                    .show_inside(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_min_height(34.0);
                            ui.add_space(10.0);
                            let r = ui.allocate_exact_size(vec2(13.0, 15.0), Sense::hover()).0;
                            icones::desenhar(ui.painter(), r, Icone::Documento, p.destaque);
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(RichText::new("Leitor MD").size(14.0).color(p.texto)).selectable(false));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let id = ui.make_persistent_id("menu_opcoes");
                                let aberto = ui.memory(|m| m.is_popup_open(id));
                                let eng = icones::botao(ui, Icone::Config, "Configurações e opções", true, aberto);
                                if eng.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(id));
                                }
                                egui::popup_above_or_below_widget(
                                    ui,
                                    id,
                                    &eng,
                                    egui::AboveOrBelow::Above,
                                    PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| self.menu_opcoes(ui, p, &mut acoes, &mut tema_novo, &mut abrir_atalhos),
                                );
                            });
                        });
                    });
                if botao_lista(ui, p, Icone::Mais, "Abrir arquivo").on_hover_text(&dica_abrir).clicked() {
                    abrir = true;
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new("Abas").size(12.0).color(p.fraco));
                });
                ui.add_space(4.0);

                if self.docs.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Nenhum arquivo aberto").color(p.fraco));
                    });
                    return;
                }

                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    mover = self.lista_de_abas(ui, p, &mut ativar, &mut fechar);
                });
            });

        if abrir {
            self.dialogo_abrir(ctx);
        }
        for a in acoes {
            self.executar(a, ctx);
        }
        if let Some(i) = ativar {
            self.ativa = i;
        }
        if let Some(i) = fechar {
            self.fechar(i);
        }
        if let Some((de, para)) = mover {
            self.arrasto = None;
            self.mover_aba(de, para);
        }
        if let Some(t) = tema_novo {
            self.cfg.tema = t;
        }
        if abrir_atalhos {
            self.aba_config = AbaConfig::Atalhos;
            self.config_aberta = true;
        }
    }
}
