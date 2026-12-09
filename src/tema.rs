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
    /// O destaque ajustado para ter contraste de texto (4,5:1) sobre o fundo: links e rótulos.
    pub destaque_texto: Color32,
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

/// Luminância relativa (WCAG) e razão de contraste entre duas cores.
pub fn contraste(a: Color32, b: Color32) -> f64 {
    let lum = |c: Color32| {
        let f = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    };
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Aproxima `cor` de `alvo` aos poucos até ter contraste de 4,5:1 com `fundo` (a cor não muda se já tem).
fn com_contraste(cor: Color32, fundo: Color32, alvo: Color32) -> Color32 {
    (0..=20)
        .map(|i| misturar(cor, alvo, i as f32 / 20.0))
        .find(|c| contraste(*c, fundo) >= 4.5)
        .unwrap_or(alvo)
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
                fraco: hex(0x6A6860),
                hover: hex(0xEAE7DD),
                codigo: hex(0xF0EEE6),
                destaque,
                destaque_texto: destaque,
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
                destaque_texto: destaque,
                selecionado: Color32::PLACEHOLDER,
            },
        };
        let t = if tema == Theme::Light { 0.14 } else { 0.22 };
        p.selecionado = misturar(p.sidebar, destaque, t);
        p.destaque_texto = com_contraste(destaque, p.fundo, p.texto);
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
    v.hyperlink_color = p.destaque_texto;
    v.selection.bg_fill = misturar(p.fundo, p.destaque, 0.35);
    v.selection.stroke = Stroke::new(1.0_f32, p.destaque);
    v.window_highlight_topmost = false;

    let w = &mut v.widgets;
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.texto);
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.borda);
    w.noninteractive.corner_radius = r8;

    w.inactive.weak_bg_fill = p.hover;
    // bg_fill é o trilho do slider: precisa se destacar do fundo da janela de configurações
    w.inactive.bg_fill = misturar(p.hover, p.texto, 0.14);
    v.slider_trailing_fill = true;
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

/// Fonte proporcional do sistema, com as variantes: normal, semibold, negrito, itálico e
/// negrito itálico (vazio = a variante não existe nesse conjunto).
const PROPORCIONAIS: [[&str; 5]; 5] = [
    [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\segoeuii.ttf",
        r"C:\Windows\Fonts\segoeuiz.ttf",
    ],
    [
        "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
        "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf",
        "/usr/share/fonts/opentype/inter/Inter-Bold.otf",
        "/usr/share/fonts/opentype/inter/Inter-Italic.otf",
        "/usr/share/fonts/opentype/inter/Inter-BoldItalic.otf",
    ],
    [
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/inter/Inter-SemiBold.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Bold.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Italic.ttf",
        "/usr/share/fonts/truetype/inter/Inter-BoldItalic.ttf",
    ],
    [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Italic.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-BoldItalic.ttf",
    ],
    [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf",
    ],
];

const MONO: [&str; 5] = [
    r"C:\Windows\Fonts\CascadiaMono.ttf",
    r"C:\Windows\Fonts\consola.ttf",
    "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
];

/// Proporções verticais de uma fonte como o egui as usa. O "tamanho" da fonte no egui é o em
/// (`units_per_em`): a Segoe UI em 15 tem subida de 16,2 px e linha de 19,9 px.
#[derive(Clone, Copy)]
struct Metricas {
    /// Subida (ascent), em frações do tamanho.
    subida: f32,
    /// Altura natural da linha (subida + descida + espaço entre linhas), em frações do tamanho.
    altura: f32,
}

fn metricas(bytes: &[u8]) -> Metricas {
    use ab_glyph::Font;
    let padrao = Metricas { subida: 1.0, altura: 1.3 };
    let Ok(f) = ab_glyph::FontRef::try_from_slice(bytes) else { return padrao };
    let Some(em) = f.units_per_em().filter(|e| *e > 0.0) else { return padrao };
    let (sobe, desce, folga) = (f.ascent_unscaled(), f.descent_unscaled(), f.line_gap_unscaled());
    Metricas { subida: sobe / em, altura: (sobe - desce + folga) / em }
}

/// Lê o arquivo e o mantém na memória até o fim do programa (as fontes nunca são
/// descarregadas), para várias famílias usarem os mesmos bytes sem cópia.
fn ler(caminho: &str) -> Option<&'static [u8]> {
    if caminho.is_empty() {
        return None;
    }
    std::fs::read(caminho).ok().map(|b| &*Box::leak(b.into_boxed_slice()))
}

/// Usa a fonte de interface do sistema (Segoe UI no Windows; Inter, Noto ou DejaVu no Linux) e
/// monta as famílias do texto Markdown: corpo, negrito, itálico, títulos (semibold) e código.
/// As fontes embutidas do egui continuam como reserva, para símbolos e emojis.
pub fn carregar_fontes(ctx: &egui::Context) {
    use egui_commonmark_backend::misc as md;

    let mut fontes = FontDefinitions::default();
    let reserva_prop = fontes.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let reserva_mono = fontes.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let embutida = |familia: &[String]| -> &'static [u8] {
        let dados = familia.first().and_then(|n| fontes.font_data.get(n)).map(|d| d.font.to_vec()).unwrap_or_default();
        Box::leak(dados.into_boxed_slice())
    };

    // O primeiro conjunto cujo arquivo normal existe; as variantes que faltarem usam a mais próxima.
    let conjunto = PROPORCIONAIS.iter().find_map(|c| {
        let normal = ler(c[0])?;
        Some([Some(normal), ler(c[1]), ler(c[2]), ler(c[3]), ler(c[4])])
    });
    let normal = conjunto.and_then(|c| c[0]).unwrap_or_else(|| embutida(&reserva_prop));
    let semibold = conjunto.and_then(|c| c[1].or(c[2])).unwrap_or(normal);
    let negrito = conjunto.and_then(|c| c[2].or(c[1])).unwrap_or(normal);
    let italico = conjunto.and_then(|c| c[3]);
    let negrito_italico = conjunto.and_then(|c| c[4]).or(italico).unwrap_or(negrito);
    let italico_real = italico.is_some();
    let italico = italico.unwrap_or(normal);
    let mono = MONO.iter().find_map(|c| ler(c)).unwrap_or_else(|| embutida(&reserva_mono));

    let mut instalar = |nome: &str, bytes: &'static [u8], familia: FontFamily, reserva: &[String], descer: f32| {
        let tweak = FontTweak { y_offset_factor: descer, ..Default::default() };
        fontes.font_data.insert(nome.to_owned(), Arc::new(FontData::from_static(bytes).tweak(tweak)));
        let mut lista = vec![nome.to_owned()];
        lista.extend(reserva.iter().filter(|n| *n != nome).cloned());
        fontes.families.insert(familia, lista);
    };

    // Interface: as fontes do sistema na frente das embutidas, sem ajuste.
    instalar("sistema", normal, FontFamily::Proportional, &reserva_prop, 0.0);
    instalar("sistema_mono", mono, FontFamily::Monospace, &reserva_mono, 0.0);

    // Markdown: a linha tem `ENTRELINHA × tamanho`; desce o texto metade da sobra para ele
    // ficar no meio da linha (o egui o desenharia colado no topo).
    let meia_sobra = |m: Metricas, entrelinha: f32| (entrelinha - m.altura) / 2.0;
    let (ent, ent_t) = (md::ENTRELINHA, md::ENTRELINHA_TITULO);
    let familia = |n: &str| FontFamily::Name(n.into());
    instalar("md-texto", normal, familia(md::FAMILIA_TEXTO), &reserva_prop, meia_sobra(metricas(normal), ent));
    instalar("md-negrito", negrito, familia(md::FAMILIA_NEGRITO), &reserva_prop, meia_sobra(metricas(negrito), ent));
    instalar("md-italico", italico, familia(md::FAMILIA_ITALICO), &reserva_prop, meia_sobra(metricas(italico), ent));
    let m_ni = metricas(negrito_italico);
    instalar("md-negrito-italico", negrito_italico, familia(md::FAMILIA_NEGRITO_ITALICO), &reserva_prop, meia_sobra(m_ni, ent));
    instalar("md-titulo", semibold, familia(md::FAMILIA_TITULO), &reserva_prop, meia_sobra(metricas(semibold), ent_t));

    // Linha de base a partir do topo da linha, em múltiplos do tamanho do texto.
    let base_corpo = meia_sobra(metricas(normal), ent) + metricas(normal).subida;
    let base_titulo = meia_sobra(metricas(semibold), ent_t) + metricas(semibold).subida;
    // Código inline (menor, `ESCALA_CODIGO` × texto): desce até a linha de base do texto em volta.
    let m_mono = metricas(mono);
    // O 0,075 é empírico (#26): sem ele o código inline fica ~1 px acima do texto vizinho.
    let descer_mono = |base: f32| base / md::ESCALA_CODIGO - m_mono.subida + 0.075;
    instalar("md-mono", mono, familia(md::FAMILIA_MONO), &reserva_mono, descer_mono(base_corpo));
    instalar("md-mono-titulo", mono, familia(md::FAMILIA_MONO_TITULO), &reserva_mono, descer_mono(base_titulo));
    // Blocos de código: linha de `ENTRELINHA_BLOCO × tamanho`, com o texto no meio.
    let descer_bloco = meia_sobra(m_mono, md::ENTRELINHA_BLOCO);
    instalar("md-mono-bloco", mono, familia(md::FAMILIA_MONO_BLOCO), &reserva_mono, descer_bloco);

    ctx.set_fonts(fontes);
    md::familias_definidas(italico_real, base_corpo / ent, base_titulo / ent_t);
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::config::CORES;

    /// WCAG AA: 4,5:1 para texto. O texto principal e o fraco sobre o fundo do documento e a barra
    /// lateral, nos dois temas. O destaque (links) só é conferido na cor padrão.
    #[test]
    fn contraste_do_texto() {
        let mut falhas = Vec::new();
        for (nome, tema) in [("claro", Theme::Light), ("escuro", Theme::Dark)] {
          for (cor, [r, g, b]) in CORES {
            let p = Paleta::de(tema, Color32::from_rgb(r, g, b));
            let pares = [
                ("texto/fundo", p.texto, p.fundo),
                ("texto/sidebar", p.texto, p.sidebar),
                ("fraco/fundo", p.fraco, p.fundo),
                ("fraco/sidebar", p.fraco, p.sidebar),
                ("destaque_texto/fundo", p.destaque_texto, p.fundo),
            ];
            for (par, fg, bg) in pares {
                let c = contraste(fg, bg);
                if c < 4.5 {
                    falhas.push(format!("{nome} {cor} {par}: {c:.2}"));
                }
            }
          }
        }
        assert!(falhas.is_empty(), "abaixo de 4,5:1: {falhas:?}");
    }
}
