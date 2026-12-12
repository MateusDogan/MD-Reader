//! Abas da barra lateral: desenho de uma aba e a lista com arrastar e soltar.

use super::*;

/// Altura de uma aba na barra lateral e a distância entre o topo de uma e o da próxima.
const ALTURA_ABA: f32 = 48.0;

const PASSO_ABA: f32 = 50.0;

/// Desenha uma aba da barra lateral. `fechar`: `Some(sobre)` mostra o botão de fechar
/// (`sobre` = o mouse está em cima dele).
#[allow(clippy::too_many_arguments)]
fn pintar_aba(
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

impl App {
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
}
