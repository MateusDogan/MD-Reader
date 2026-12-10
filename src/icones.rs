//! Ícones desenhados com linhas (no estilo do print de referência) e o botão que os mostra.
//! Desenhar à mão deixa os ícones nítidos em qualquer escala, sem depender de fonte de símbolos.

use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icone {
    Menu,
    Sidebar,
    Recarregar,
    Config,
    Mais,
    Menos,
    Fechar,
    Documento,
    Buscar,
    Acima,
    Abaixo,
    Sumario,
    Copiar,
    Check,
}

/// Botão quadrado só com ícone. Fundo aparece ao passar o mouse; `ativo` deixa marcado.
pub fn botao(ui: &mut Ui, icone: Icone, dica: &str, habilitado: bool, ativo: bool) -> Response {
    let tamanho = vec2(30.0, 30.0);
    let sentido = if habilitado { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(tamanho, sentido);
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let fundo = if !habilitado {
            Color32::TRANSPARENT
        } else if resp.is_pointer_button_down_on() {
            v.widgets.active.weak_bg_fill
        } else if resp.hovered() || ativo {
            v.widgets.hovered.weak_bg_fill
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 7.0, fundo);
        let mut cor = v.widgets.noninteractive.fg_stroke.color;
        if !habilitado {
            cor = cor.gamma_multiply(0.3);
        } else if !resp.hovered() && !ativo {
            cor = cor.gamma_multiply(0.8);
        }
        desenhar(ui.painter(), rect.shrink(7.0), icone, cor);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, habilitado, dica));
    let resp = if habilitado { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.on_hover_text(dica)
}

/// Desenha o ícone dentro de `r` (um quadrado de ~16 px).
pub fn desenhar(p: &egui::Painter, r: Rect, icone: Icone, cor: Color32) {
    let s = Stroke::new(1.5_f32, cor);
    let c = r.center();
    let (w, h) = (r.width(), r.height());
    let em = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * h);
    match icone {
        Icone::Menu => {
            // três linhas alinhadas à esquerda, a do meio mais curta (como no print)
            p.line_segment([em(0.05, 0.22), em(0.95, 0.22)], s);
            p.line_segment([em(0.05, 0.5), em(0.62, 0.5)], s);
            p.line_segment([em(0.05, 0.78), em(0.95, 0.78)], s);
        }
        Icone::Sidebar => {
            let caixa = Rect::from_min_max(em(0.02, 0.1), em(0.98, 0.9));
            p.rect_stroke(caixa, 3.0, s, egui::StrokeKind::Middle);
            p.line_segment([em(0.38, 0.1), em(0.38, 0.9)], s);
        }
        Icone::Recarregar => {
            let raio = w * 0.4;
            let (ini, fim) = (-TAU * 0.20, TAU * 0.62); // arco aberto em cima à direita
            let pontos: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let a = ini + (fim - ini) * i as f32 / 28.0;
                    c + vec2(a.cos(), a.sin()) * raio
                })
                .collect();
            let ponta = *pontos.first().unwrap();
            p.add(Shape::line(pontos, s));
            // seta na ponta do começo do arco, apontando no sentido horário
            let tang = vec2(-(ini).sin(), (ini).cos()) * -1.0;
            let norm = vec2(tang.y, -tang.x);
            let t = w * 0.22;
            p.add(Shape::line(vec![ponta + (norm - tang) * t, ponta, ponta + (-norm - tang) * t], s));
        }
        Icone::Config => {
            // engrenagem: contorno com 8 dentes e um furo no meio
            let dentes = 8;
            let n = dentes * 8;
            let pontos: Vec<Pos2> = (0..n)
                .map(|i| {
                    let a = TAU * i as f32 / n as f32;
                    let fase = (i % 8) as f32;
                    let raio = if (2.0..6.0).contains(&fase) { w * 0.5 } else { w * 0.36 };
                    c + vec2(a.cos(), a.sin()) * raio
                })
                .collect();
            p.add(Shape::closed_line(pontos, s));
            p.circle_stroke(c, w * 0.15, s);
        }
        Icone::Mais => {
            p.line_segment([em(0.5, 0.12), em(0.5, 0.88)], s);
            p.line_segment([em(0.12, 0.5), em(0.88, 0.5)], s);
        }
        Icone::Menos => {
            p.line_segment([em(0.12, 0.5), em(0.88, 0.5)], s);
        }
        Icone::Fechar => {
            p.line_segment([em(0.2, 0.2), em(0.8, 0.8)], s);
            p.line_segment([em(0.8, 0.2), em(0.2, 0.8)], s);
        }
        Icone::Buscar => {
            p.circle_stroke(em(0.42, 0.42), w * 0.32, s);
            p.line_segment([em(0.66, 0.66), em(0.92, 0.92)], s);
        }
        Icone::Acima => {
            p.add(Shape::line(vec![em(0.15, 0.68), em(0.5, 0.32), em(0.85, 0.68)], s));
        }
        Icone::Sumario => {
            // títulos em níveis: um ponto e uma linha, as de baixo recuadas
            for (y, x) in [(0.2, 0.05), (0.5, 0.3), (0.8, 0.3)] {
                p.circle_filled(em(x + 0.03, y), s.width * 0.9, s.color);
                p.line_segment([em(x + 0.2, y), em(0.95, y)], s);
            }
        }
        Icone::Abaixo => {
            p.add(Shape::line(vec![em(0.15, 0.32), em(0.5, 0.68), em(0.85, 0.32)], s));
        }
        Icone::Copiar => {
            // duas folhas sobrepostas: a de trás só mostra o canto
            let frente = Rect::from_min_max(em(0.08, 0.3), em(0.7, 0.94));
            p.add(Shape::line(vec![em(0.3, 0.3), em(0.3, 0.06), em(0.92, 0.06), em(0.92, 0.7), em(0.7, 0.7)], s));
            p.rect_stroke(frente, 2.0, s, egui::StrokeKind::Middle);
        }
        Icone::Check => {
            p.add(Shape::line(vec![em(0.12, 0.54), em(0.4, 0.8), em(0.9, 0.24)], s));
        }
        Icone::Documento => {
            let pts = vec![em(0.2, 0.05), em(0.62, 0.05), em(0.84, 0.28), em(0.84, 0.95), em(0.2, 0.95)];
            p.add(Shape::closed_line(pts, s));
            p.add(Shape::line(vec![em(0.6, 0.05), em(0.6, 0.3), em(0.84, 0.3)], s));
        }
    }
}

/// Botões da janela (minimizar, maximizar/restaurar, fechar), no estilo do Windows 11:
/// retângulo da altura do topo, sem cantos; o de fechar fica vermelho ao passar o mouse.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Janela {
    Minimizar,
    Maximizar,
    Restaurar,
    Fechar,
}

/// `sobre_externo`: o mouse está em cima, segundo o sistema (no Windows, o botão de maximizar
/// é área não-cliente por causa do Snap Layouts e o egui não vê o mouse sobre ele).
pub fn botao_janela(ui: &mut Ui, tipo: Janela, altura: f32, sobre_externo: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, altura), Sense::click());
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let fechar = tipo == Janela::Fechar;
        let mut cor = v.widgets.noninteractive.fg_stroke.color;
        if resp.hovered() || sobre_externo {
            let fundo = if fechar {
                Color32::from_rgb(0xC4, 0x2B, 0x1C)
            } else if resp.is_pointer_button_down_on() {
                v.widgets.active.weak_bg_fill
            } else {
                v.widgets.hovered.weak_bg_fill
            };
            ui.painter().rect_filled(rect, 0.0, fundo);
            if fechar {
                cor = Color32::WHITE;
            }
        } else {
            cor = cor.gamma_multiply(0.85);
        }
        let s = Stroke::new(1.0_f32, cor);
        let c = rect.center();
        let p = ui.painter();
        match tipo {
            Janela::Minimizar => {
                p.line_segment([c + vec2(-5.0, 0.5), c + vec2(5.0, 0.5)], s);
            }
            Janela::Maximizar => {
                p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 1.5, s, egui::StrokeKind::Inside);
            }
            Janela::Restaurar => {
                p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), 1.5, s, egui::StrokeKind::Inside);
                p.line_segment([c + vec2(-3.0, -4.5), c + vec2(4.5, -4.5)], s);
                p.line_segment([c + vec2(4.5, -4.5), c + vec2(4.5, 3.0)], s);
            }
            Janela::Fechar => {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                p.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], s);
            }
        }
    }
    let nome = match tipo {
        Janela::Minimizar => "Minimizar",
        Janela::Maximizar => "Maximizar",
        Janela::Restaurar => "Restaurar",
        Janela::Fechar => "Fechar",
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, nome));
    resp
}
