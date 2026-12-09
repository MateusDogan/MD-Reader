//! Visual: paletas clara e escura em tons quentes (inspiradas no app do Claude), fontes do sistema
//! e o estilo do egui (cantos arredondados, espaçamentos e cor de destaque).

use crate::config::Config;
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Shadow, Stroke, TextStyle, Theme};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Paleta {
    pub fundo: Color32,
    pub sidebar: Color32,
    pub janela: Color32,
    pub borda: Color32,
    pub texto: Color32,
    pub fraco: Color32,
    pub hover: Color32,
    pub codigo: Color32,
    pub destaque: Color32,
    /// Fundo da aba selecionada: destaque bem suave sobre a sidebar.
    pub selecionado: Color32,
}

fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Mistura `b` sobre `a` na proporção `t` (0..1), sem transparência no resultado.
pub fn misturar(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Paleta {
    pub fn de(tema: Theme, destaque: Color32) -> Self {
        let mut p = match tema {
            Theme::Light => Paleta {
                fundo: hex(0xFAF9F5),
                sidebar: hex(0xF3F1EA),
                janela: hex(0xFFFFFF),
                borda: hex(0xE4E1D7),
                texto: hex(0x1F1E1D),
                fraco: hex(0x75736C),
                hover: hex(0xEAE7DD),
                codigo: hex(0xF0EEE6),
                destaque,
                selecionado: Color32::PLACEHOLDER,
            },
            Theme::Dark => Paleta {
                fundo: hex(0x262624),
                sidebar: hex(0x1F1E1D),
                janela: hex(0x30302E),
                borda: hex(0x3A3936),
                texto: hex(0xF3F2EE),
                fraco: hex(0xA3A097),
                hover: hex(0x31302D),
                codigo: hex(0x1A1A19),
                destaque,
                selecionado: Color32::PLACEHOLDER,
            },
        };
        let t = if tema == Theme::Light { 0.14 } else { 0.22 };
        p.selecionado = misturar(p.sidebar, destaque, t);
        p
    }

    pub fn atual(ctx: &egui::Context, cfg: &Config) -> Self {
        Self::de(ctx.theme(), cfg.cor_destaque())
    }
}

/// Aplica tema, cores e tamanhos de texto. Chamar quando a configuração mudar.
pub fn aplicar(ctx: &egui::Context, cfg: &Config) {
    ctx.set_theme(cfg.tema.preferencia());
    for tema in [Theme::Light, Theme::Dark] {
        let p = Paleta::de(tema, cfg.cor_destaque());
        let mut estilo = (*ctx.style_of(tema)).clone();
        estilo.visuals = visuais(tema, &p);

        let fs = cfg.tamanho_texto;
        estilo.text_styles = [
            (TextStyle::Small, FontId::proportional(fs * 0.8)),
            (TextStyle::Body, FontId::proportional(fs)),
            (TextStyle::Button, FontId::proportional(fs * 0.93)),
            (TextStyle::Heading, FontId::proportional(fs * 1.9)),
            (TextStyle::Monospace, FontId::monospace(fs * 0.9)),
        ]
        .into();
        estilo.spacing.item_spacing = egui::vec2(8.0, 6.0);
        estilo.spacing.button_padding = egui::vec2(10.0, 5.0);
        estilo.spacing.menu_margin = egui::Margin::same(6);
        estilo.spacing.window_margin = egui::Margin::same(16);
        estilo.spacing.scroll.floating = true;
        estilo.spacing.scroll.bar_width = 8.0;
        ctx.set_style_of(tema, estilo);
    }
}

fn visuais(tema: Theme, p: &Paleta) -> egui::Visuals {
    let mut v = match tema {
        Theme::Light => egui::Visuals::light(),
        Theme::Dark => egui::Visuals::dark(),
    };
    let r8 = CornerRadius::same(8);

    v.panel_fill = p.fundo;
    v.window_fill = p.janela;
    v.window_stroke = Stroke::new(1.0_f32, p.borda);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    let sombra = if tema == Theme::Light { 28 } else { 90 };
    v.window_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(sombra) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(sombra) };
    v.extreme_bg_color = p.codigo;
    // Código inline: um tom só um pouco acima do fundo (o `p.codigo` escuro parecia preto no meio do texto).
    v.code_bg_color = misturar(p.fundo, p.texto, if tema == Theme::Light { 0.065 } else { 0.085 });
    v.faint_bg_color = p.hover;
    v.hyperlink_color = p.destaque;
    v.selection.bg_fill = misturar(p.fundo, p.destaque, 0.35);
    v.selection.stroke = Stroke::new(1.0_f32, p.destaque);
    v.window_highlight_topmost = false;

    let w = &mut v.widgets;
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.texto);
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.borda);
    w.noninteractive.corner_radius = r8;

    w.inactive.weak_bg_fill = p.hover;
    w.inactive.bg_fill = p.hover;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.texto);
    w.inactive.corner_radius = r8;

    w.hovered.weak_bg_fill = misturar(p.hover, p.texto, 0.06);
    w.hovered.bg_fill = w.hovered.weak_bg_fill;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.0_f32, p.texto);
    w.hovered.corner_radius = r8;
    w.hovered.expansion = 0.0;

    w.active.weak_bg_fill = misturar(p.hover, p.texto, 0.12);
    w.active.bg_fill = w.active.weak_bg_fill;
    w.active.bg_stroke = Stroke::NONE;
    w.active.fg_stroke = Stroke::new(1.0_f32, p.texto);
    w.active.corner_radius = r8;
    w.active.expansion = 0.0;

    w.open.weak_bg_fill = p.hover;
    w.open.corner_radius = r8;
    v
}

/// Usa a fonte de interface do sistema (Segoe UI no Windows; Inter, Noto ou DejaVu no Linux).
/// As fontes embutidas do egui continuam como reserva, para símbolos e emojis.
pub fn carregar_fontes(ctx: &egui::Context) {
    let proporcionais = [
        r"C:\Windows\Fonts\segoeui.ttf",
        "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    let mono = [
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ];
    let mut fontes = FontDefinitions::default();
    let mut instalar = |nome: &str, caminhos: &[&str], familia: FontFamily, tweak: FontTweak| {
        if let Some(bytes) = caminhos.iter().find_map(|c| std::fs::read(c).ok()) {
            fontes.font_data.insert(nome.to_owned(), Arc::new(FontData::from_owned(bytes).tweak(tweak)));
            fontes.families.entry(familia).or_default().insert(0, nome.to_owned());
        }
    };
    instalar("sistema", &proporcionais, FontFamily::Proportional, FontTweak::default());
    // O egui centraliza fontes diferentes na mesma linha; como a mono tem proporções diferentes
    // da proporcional, o código inline ficava acima da linha de base do texto. Desce a mono.
    instalar("sistema_mono", &mono, FontFamily::Monospace, FontTweak { baseline_offset_factor: 0.11, ..Default::default() });
    ctx.set_fonts(fontes);
}
