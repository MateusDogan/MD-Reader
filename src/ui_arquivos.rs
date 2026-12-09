//! Interface para achar arquivos: a árvore de pastas da barra lateral e a janela do `Ctrl+P`
//! (abrir por nome em todo o PC). A lógica de achar os arquivos fica em `arquivos.rs`.

use super::*;
use crate::arquivos::{self, Achados, Entrada};
use std::{
    collections::HashSet,
    sync::mpsc::Sender,
};

// ───────────────────────── árvore da pasta ─────────────────────────

/// Estado da árvore: a pasta da raiz (a do arquivo ativo), as pastas abertas e o que já foi lido.
#[derive(Default)]
pub(crate) struct Arvore {
    raiz: Option<PathBuf>,
    abertas: HashSet<PathBuf>,
    cache: HashMap<PathBuf, Vec<Entrada>>,
}

impl Arvore {
    fn entradas(&mut self, dir: &Path) -> Vec<Entrada> {
        self.cache.entry(dir.to_path_buf()).or_insert_with(|| arquivos::listar(dir)).clone()
    }
}

fn desenhar_nivel(
    ui: &mut Ui,
    p: &Paleta,
    arv: &mut Arvore,
    dir: &Path,
    nivel: usize,
    ativo: &Path,
    pendentes: &RefCell<Vec<PathBuf>>,
) {
    for e in arv.entradas(dir) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let eh_ativo = !e.pasta && e.caminho == ativo;
        if eh_ativo {
            ui.painter().rect_filled(rect, 7.0, p.selecionado);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 7.0, p.hover);
        }
        let recuo = 8.0 + nivel as f32 * 14.0;
        let aberta = arv.abertas.contains(&e.caminho);
        let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(recuo + 6.0, 0.0), vec2(11.0, 11.0));
        let (nome, cor) = if e.pasta {
            let seta = if aberta { Icone::Abaixo } else { Icone::Direita };
            icones::desenhar(ui.painter(), r_icone, seta, p.fraco);
            (e.nome.clone(), p.texto)
        } else {
            icones::desenhar(ui.painter(), r_icone.translate(vec2(2.0, 0.0)).shrink(1.0), Icone::Documento, if eh_ativo { p.destaque_texto } else { p.fraco });
            (sem_extensao(&e.nome), p.texto)
        };
        let x = recuo + 22.0;
        let g = texto_cortado(ui, &nome, FontId::proportional(13.5), cor, (rect.width() - x - 6.0).max(20.0));
        ui.painter().galley(rect.left_center() + vec2(x, -g.size().y / 2.0), g, cor);
        let tipo = if e.pasta { "Pasta" } else { "Arquivo" };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{tipo} {nome}")));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            if e.pasta {
                if !arv.abertas.remove(&e.caminho) {
                    arv.abertas.insert(e.caminho.clone());
                }
            } else {
                pendentes.borrow_mut().push(e.caminho.clone());
            }
        }
        if e.pasta && aberta {
            desenhar_nivel(ui, p, arv, &e.caminho, nivel + 1, ativo, pendentes);
        }
    }
}

impl App {
    /// A árvore da pasta do arquivo ativo. Clicar num arquivo o abre (como aba).
    pub(crate) fn arvore_ui(&mut self, ui: &mut Ui, p: &Paleta) {
        let Some(ativo) = self.docs.get(self.ativa).map(|d| d.caminho.clone()) else { return };
        let Some(raiz) = ativo.parent().map(Path::to_path_buf) else { return };
        if self.arvore.raiz.as_deref() != Some(raiz.as_path()) {
            self.arvore = Arvore { raiz: Some(raiz.clone()), ..Default::default() };
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let nome = raiz.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            ui.label(RichText::new(format!("Pasta · {nome}")).size(12.0).color(p.fraco)).on_hover_text(raiz.display().to_string());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icones::botao(ui, Icone::Recarregar, "Reler a pasta", true, false).clicked() {
                    self.arvore.cache.clear();
                }
            });
        });
        ui.add_space(2.0);
        desenhar_nivel(ui, p, &mut self.arvore, &raiz, 0, &ativo, &self.abrir_pendentes);
    }
}

// ───────────────────────── Ctrl+P: abrir por nome ─────────────────────────

pub(crate) struct BuscaNome {
    texto: String,
    enviado: Option<String>,
    seq: u64,
    achados: Vec<PathBuf>,
    aviso: Option<String>,
    buscando: bool,
    sel: usize,
    tx: Sender<(u64, Achados)>,
    rx: Receiver<(u64, Achados)>,
}

impl BuscaNome {
    pub(crate) fn nova() -> Self {
        let (tx, rx) = channel();
        Self { texto: String::new(), enviado: None, seq: 0, achados: Vec::new(), aviso: None, buscando: false, sel: 0, tx, rx }
    }
}

impl App {
    pub(crate) fn janela_busca_nome(&mut self, ctx: &egui::Context, p: &Paleta) {
        let Some(mut b) = self.nome_busca.take() else { return };
        while let Ok((seq, a)) = b.rx.try_recv() {
            if seq == b.seq {
                b.achados = a.arquivos;
                b.aviso = a.aviso;
                b.buscando = false;
                b.sel = 0;
            }
        }
        // Teclas da lista (o campo de texto não usa as setas nem o Enter numa linha só).
        let desce = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
        let sobe = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
        let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if desce && b.sel + 1 < b.achados.len() {
            b.sel += 1;
        }
        if sobe {
            b.sel = b.sel.saturating_sub(1);
        }
        let reserva = self.docs.get(self.ativa).and_then(|d| d.caminho.parent().map(Path::to_path_buf));
        let mut escolhido: Option<PathBuf> = if enter { b.achados.get(b.sel).cloned() } else { None };

        let resp = egui::Modal::new(egui::Id::new("busca_nome"))
            .backdrop_color(Color32::from_black_alpha(70))
            .frame(egui::Frame::popup(&ctx.style()).fill(p.janela).corner_radius(14.0).inner_margin(16.0))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                let campo = ui.add(
                    egui::TextEdit::singleline(&mut b.texto)
                        .hint_text("Abrir arquivo por nome…")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 8)),
                );
                if b.enviado.is_none() {
                    campo.request_focus();
                }
                if b.enviado.as_deref() != Some(b.texto.as_str()) {
                    b.enviado = Some(b.texto.clone());
                    b.seq += 1;
                    b.buscando = !b.texto.trim().is_empty();
                    if !b.buscando {
                        b.achados.clear();
                        b.aviso = None;
                    } else {
                        let (tx, seq, consulta, pasta, c) = (b.tx.clone(), b.seq, b.texto.clone(), reserva.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send((seq, arquivos::buscar_por_nome(&consulta, pasta.as_deref())));
                            c.request_repaint();
                        });
                    }
                }
                ui.add_space(8.0);
                if let Some(aviso) = &b.aviso {
                    ui.label(RichText::new(aviso).size(12.0).color(p.fraco));
                    ui.add_space(4.0);
                }
                if b.achados.is_empty() {
                    let msg = if b.buscando { "Buscando…" } else if b.texto.trim().is_empty() { "Digite parte do nome." } else { "Nenhum arquivo encontrado." };
                    ui.label(RichText::new(msg).color(p.fraco));
                }
                egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, caminho) in b.achados.iter().enumerate() {
                        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                        if i == b.sel {
                            ui.painter().rect_filled(rect, 8.0, p.selecionado);
                            ui.scroll_to_rect(rect, None);
                        } else if r.hovered() {
                            ui.painter().rect_filled(rect, 8.0, p.hover);
                        }
                        let nome = caminho.file_name().map(|n| sem_extensao(&n.to_string_lossy())).unwrap_or_default();
                        let g1 = texto_cortado(ui, &nome, FontId::proportional(14.0), p.texto, rect.width() - 20.0);
                        let g2 = texto_cortado(ui, &caminho.display().to_string(), FontId::proportional(11.5), p.fraco, rect.width() - 20.0);
                        ui.painter().galley(rect.min + vec2(10.0, 4.0), g1, p.texto);
                        ui.painter().galley(rect.min + vec2(10.0, 22.0), g2, p.fraco);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, nome.clone()));
                        if r.clicked() {
                            escolhido = Some(caminho.clone());
                        }
                    }
                });
            });
        if let Some(c) = escolhido {
            self.abrir(c, ctx);
        } else if !resp.should_close() {
            self.nome_busca = Some(b);
        }
    }
}
