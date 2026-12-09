#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod historico;
mod icones;
mod instancia;
mod recentes;
mod sintaxe;
mod tema;

use config::{Acao, Config, Tema, CORES};
use eframe::egui::{
    self, text::LayoutJob, vec2, Align, Align2, Color32, FontId, Galley, Key, KeyboardShortcut, Layout,
    Margin, Modifiers, PopupCloseBehavior, RichText, Sense, Stroke, TextWrapMode, Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use historico::Historico;
use icones::{Icone, Janela};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use recentes::{Ciclo, Recentes};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
};
use tema::Paleta;

/// Um arquivo aberto numa aba.
struct Documento {
    /// Id estável (o índice no Vec muda quando abas fecham).
    id: u64,
    caminho: PathBuf,
    texto: String,
    cache: CommonMarkCache,
    /// Mantido vivo enquanto a aba existir; ao ser descartado, para de observar.
    _watcher: Option<RecommendedWatcher>,
    eventos: Option<Receiver<()>>,
}

impl Documento {
    fn abrir(id: u64, caminho: PathBuf, ctx: &egui::Context) -> Self {
        let texto = ler(&caminho);
        let (watcher, eventos) = observar(&caminho, ctx);
        let mut cache = CommonMarkCache::default();
        sintaxe::registrar(&mut cache);
        Self { id, caminho, texto, cache, _watcher: watcher, eventos }
    }

    fn titulo(&self) -> String {
        self.caminho
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.caminho.display().to_string())
    }


    fn nome_da_pasta(&self) -> String {
        self.caminho
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn recarregar(&mut self) {
        self.texto = ler(&self.caminho);
    }

    /// Recarrega se o arquivo foi salvo desde o último quadro.
    /// Recarrega se o arquivo mudou no disco. Devolve se recarregou.
    fn verificar_mudancas(&mut self) -> bool {
        let mudou = self.eventos.as_ref().is_some_and(|rx| rx.try_iter().count() > 0);
        if mudou {
            self.recarregar();
        }
        mudou
    }
}

fn ler(p: &Path) -> String {
    match fs::read_to_string(p) {
        Ok(t) => sintaxe::normalizar_cercas(&t),
        Err(e) => format!("# Erro ao abrir\n\n`{}`\n\n{e}", p.display()),
    }
}

/// Observa a pasta do arquivo (editores que salvam via arquivo temporário trocam o arquivo inteiro)
/// e avisa só quando o evento envolve este arquivo.
fn observar(p: &Path, ctx: &egui::Context) -> (Option<RecommendedWatcher>, Option<Receiver<()>>) {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    let nome = p.file_name().map(|n| n.to_os_string());
    let w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            let deste = ev.paths.iter().any(|q| q.file_name().map(|n| n.to_os_string()) == nome);
            if deste && (ev.kind.is_modify() || ev.kind.is_create()) {
                let _ = tx.send(());
                ctx.request_repaint();
            }
        }
    });
    match w {
        Ok(mut w) => {
            let alvo = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
            if w.watch(alvo, RecursiveMode::NonRecursive).is_ok() {
                (Some(w), Some(rx))
            } else {
                (None, None)
            }
        }
        Err(_) => (None, None),
    }
}

/// Caminho absoluto normalizado, para reconhecer o mesmo arquivo aberto duas vezes.
fn normalizar(p: PathBuf) -> PathBuf {
    fs::canonicalize(&p).map(limpar_prefixo).unwrap_or(p)
}

/// No Windows, canonicalize devolve `\\?\C:\...`; tira o prefixo para exibir bonito.
fn limpar_prefixo(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(r) if !r.starts_with("UNC\\") => PathBuf::from(r),
        _ => p,
    }
}

/// Texto numa linha só, cortado com "…" se passar da largura.
fn texto_cortado(ui: &Ui, texto: &str, fonte: FontId, cor: Color32, largura: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(texto.to_owned(), fonte, cor);
    job.wrap = egui::text::TextWrapping {
        max_width: largura.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

/// Linha de menu: texto à esquerda e atalho (apagado) à direita.
fn item_menu(ui: &mut Ui, texto: &str, atalho: &str) -> bool {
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

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum AbaConfig {
    #[default]
    Aparencia,
    Atalhos,
}

/// Atraso antes de mostrar o painel do Ctrl+Tab, como no Firefox (200 ms):
/// um Ctrl+Tab rápido só alterna para a aba anterior, sem piscar o painel.
const ATRASO_PAINEL: f64 = 0.2;
const CHAVE_CONFIG: &str = "config";

#[derive(Default)]
struct App {
    docs: Vec<Documento>,
    ativa: usize,
    titulo_atual: String,
    /// Arquivos enviados por outras execuções do programa (duplo clique no Explorer).
    externos: Option<Receiver<Vec<PathBuf>>>,
    proximo_id: u64,
    /// Ordem de uso recente das abas, para o Ctrl+Tab.
    recentes: Recentes,
    /// Ctrl+Tab em andamento (Ctrl ainda segurado).
    ciclo: Option<Ciclo>,
    /// Ctrl+Tab recebidos neste quadro (true = com Shift), tirados da entrada do egui.
    ctrl_tab_pendentes: Vec<bool>,
    /// Abas visitadas, para Voltar/Avançar.
    historico: Historico,
    cfg: Config,
    /// Última configuração aplicada ao estilo (para reaplicar só quando mudar).
    cfg_aplicada: Option<Config>,
    config_aberta: bool,
    aba_config: AbaConfig,
    /// Ação cujo atalho está sendo gravado na tela de configurações.
    gravando: Option<Acao>,
    /// Aviso rápido no rodapé (texto, momento em que apareceu).
    aviso: Option<(String, f64)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        tema::carregar_fontes(&cc.egui_ctx);
        let cfg: Config = cc.storage.and_then(|s| eframe::get_value(s, CHAVE_CONFIG)).unwrap_or_default();
        Self { cfg, ..Default::default() }
    }

    /// Abre o arquivo numa nova aba, ou só ativa a aba se ele já estiver aberto.
    fn abrir(&mut self, p: PathBuf, ctx: &egui::Context) {
        let p = normalizar(p);
        if let Some(i) = self.docs.iter().position(|d| d.caminho == p) {
            self.ativa = i;
            return;
        }
        self.proximo_id += 1;
        self.docs.push(Documento::abrir(self.proximo_id, p, ctx));
        self.recentes.tocar(self.proximo_id);
        self.ativa = self.docs.len() - 1;
    }

    fn indice_do_id(&self, id: u64) -> Option<usize> {
        self.docs.iter().position(|d| d.id == id)
    }

    fn fechar(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        let era_ativa = i == self.ativa;
        let id = self.docs.remove(i).id;
        self.recentes.remover(id);
        self.historico.remover(id);
        if let Some(c) = &mut self.ciclo {
            c.apos_remocao(self.recentes.len());
            if self.recentes.len() < 2 {
                self.ciclo = None;
            }
        }
        if era_ativa {
            // Fechou a aba atual: volta para a usada mais recentemente.
            self.ativa = self.recentes.ids().first().and_then(|&id| self.indice_do_id(id)).unwrap_or(0);
        } else if self.ativa > i {
            self.ativa -= 1;
        }
    }

    fn dialogo_abrir(&mut self, ctx: &egui::Context) {
        if let Some(ps) = rfd::FileDialog::new().add_filter("Markdown", &["md", "markdown", "txt"]).pick_files() {
            for p in ps {
                self.abrir(p, ctx);
            }
        }
    }

    fn recarregar_ativa(&mut self, ctx: &egui::Context) {
        if let Some(d) = self.docs.get_mut(self.ativa) {
            d.recarregar();
            self.aviso = Some(("Recarregado".to_owned(), ctx.input(|i| i.time)));
        }
    }

    fn navegar(&mut self, para_tras: bool) {
        let id = if para_tras { self.historico.voltar() } else { self.historico.avancar() };
        if let Some(i) = id.and_then(|id| self.indice_do_id(id)) {
            self.ativa = i;
        }
    }

    /// Ctrl+Tab / Ctrl+Shift+Tab: inicia ou avança o ciclo por ordem de uso.
    fn ciclar(&mut self, para_tras: bool, agora: f64) {
        let n = self.recentes.len();
        match &mut self.ciclo {
            Some(c) => c.avancar(n, para_tras),
            None => self.ciclo = Ciclo::iniciar(n, para_tras, agora),
        }
    }

    /// Soltou o Ctrl (ou clicou no painel): vai para a aba destacada.
    fn confirmar_ciclo(&mut self) {
        if let Some(c) = self.ciclo.take() {
            if let Some(i) = self.recentes.ids().get(c.indice).and_then(|&id| self.indice_do_id(id)) {
                self.ativa = i;
            }
        }
    }

    /// Índice (em `docs`) da aba destacada no ciclo.
    fn destacada(&self) -> Option<usize> {
        let c = self.ciclo?;
        self.recentes.ids().get(c.indice).and_then(|&id| self.indice_do_id(id))
    }

    fn executar(&mut self, acao: Acao, ctx: &egui::Context) {
        let n = self.docs.len();
        match acao {
            Acao::Abrir => self.dialogo_abrir(ctx),
            Acao::FecharAba => {
                // Durante o ciclo, fecha a aba destacada no painel (como no Firefox).
                let alvo = self.destacada().unwrap_or(self.ativa);
                self.fechar(alvo);
            }
            Acao::Recarregar => self.recarregar_ativa(ctx),
            Acao::AlternarSidebar => self.cfg.sidebar_aberta = !self.cfg.sidebar_aberta,
            Acao::Voltar => self.navegar(true),
            Acao::Avancar => self.navegar(false),
            Acao::AbaProxima if n > 0 => self.ativa = (self.ativa + 1) % n,
            Acao::AbaAnterior if n > 0 => self.ativa = (self.ativa + n - 1) % n,
            Acao::AbaProxima | Acao::AbaAnterior => {}
            Acao::Configuracoes => self.config_aberta = !self.config_aberta,
            Acao::FecharPrograma => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Na tela de configurações: a próxima tecla apertada vira o atalho da ação.
    fn capturar_atalho(&mut self, ctx: &egui::Context) {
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

    fn atalhos(&mut self, ctx: &egui::Context) {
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
    }

    // ---------------------------------------------------------------- interface

    /// Botões de navegação (☰ e sidebar). Ficam no topo da sidebar,
    /// ou no topo do conteúdo quando a sidebar está fechada, como no app do Claude.
    fn botoes_nav(&self, ui: &mut egui::Ui, acoes: &mut Vec<Acao>) {
        let ctx = ui.ctx().clone();
        let cfg = &self.cfg;
        let atalho = |a: Acao| ctx.format_shortcut(&cfg.atalho(a));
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
            ] {
                if item_menu(ui, rotulo, &atalho(a)) {
                    acoes.push(a);
                }
            }
            ui.separator();
            for (rotulo, a) in [("Barra lateral", Acao::AlternarSidebar), ("Configurações", Acao::Configuracoes)] {
                if item_menu(ui, rotulo, &atalho(a)) {
                    acoes.push(a);
                }
            }
            ui.separator();
            if item_menu(ui, "Sair", &atalho(Acao::FecharPrograma)) {
                acoes.push(Acao::FecharPrograma);
            }
        });

        let dica = format!("Barra lateral ({})", atalho(Acao::AlternarSidebar));
        if icones::botao(ui, Icone::Sidebar, &dica, true, false).clicked() {
            acoes.push(Acao::AlternarSidebar);
        }
    }

    fn topo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut acoes: Vec<Acao> = Vec::new();
        let doc = self.docs.get(self.ativa).map(|d| (d.titulo(), trilha(&d.caminho), d.caminho.display().to_string()));
        let cfg = &self.cfg;
        let atalho = |a: Acao| ctx.format_shortcut(&cfg.atalho(a));
        let maximizada = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        egui::TopBottomPanel::top("topo")
            .exact_height(ALTURA_TOPO)
            .frame(egui::Frame::new().fill(p.fundo).inner_margin(Margin { left: 8, right: 0, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                area_de_arrasto(ui, "arrastar_topo");
                ui.horizontal_centered(|ui| {
                    if !cfg.sidebar_aberta {
                        self.botoes_nav(ui, &mut acoes);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if icones::botao_janela(ui, Janela::Fechar, ALTURA_TOPO).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let tipo = if maximizada { Janela::Restaurar } else { Janela::Maximizar };
                        if icones::botao_janela(ui, tipo, ALTURA_TOPO).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximizada));
                        }
                        if icones::botao_janela(ui, Janela::Minimizar, ALTURA_TOPO).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        ui.add_space(10.0);
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let dica = format!("Configurações ({})", atalho(Acao::Configuracoes));
                        if icones::botao(ui, Icone::Config, &dica, true, self.config_aberta).clicked() {
                            acoes.push(Acao::Configuracoes);
                        }
                        let dica = format!("Recarregar ({})", atalho(Acao::Recarregar));
                        if icones::botao(ui, Icone::Recarregar, &dica, doc.is_some(), false).clicked() {
                            acoes.push(Acao::Recarregar);
                        }
                        ui.add_space(12.0);

                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add_space(14.0);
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
                                        .on_hover_text(format!("{completo}\nClique para copiar o caminho"));
                                    if r.clicked() {
                                        ctx.copy_text(completo.clone());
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

    fn sidebar(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut ativar = None;
        let mut fechar = None;
        let mut abrir = false;
        let mut acoes: Vec<Acao> = Vec::new();
        let dica_abrir = format!("Abrir arquivos ({})", ctx.format_shortcut(&self.cfg.atalho(Acao::Abrir)));

        egui::SidePanel::left("sidebar")
            .show_separator_line(false)
            .resizable(true)
            .default_width(250.0)
            .width_range(190.0..=440.0)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 10 }))
            .show(ctx, |ui| {
                // cabeçalho da altura do topo: navegação + área para arrastar a janela
                let (cab, _) = ui.allocate_exact_size(vec2(ui.available_width(), ALTURA_TOPO), Sense::hover());
                let arr = ui.interact(cab, ui.id().with("arrastar_sidebar"), Sense::click_and_drag());
                tratar_arrasto(ui.ctx(), &arr);
                let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(cab).layout(Layout::left_to_right(Align::Center)));
                filho.add_space(-2.0);
                self.botoes_nav(&mut filho, &mut acoes);
                ui.add_space(6.0);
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
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, d) in self.docs.iter().enumerate() {
                        let largura = ui.available_width();
                        let (rect, resp) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::click());
                        let ativa = i == self.ativa;
                        let sobre = ui.rect_contains_pointer(rect);

                        // botão de fechar (por cima do item, então recebe o clique primeiro)
                        let r_fechar = egui::Rect::from_center_size(rect.right_center() - vec2(18.0, 0.0), vec2(22.0, 22.0));
                        let mostrar_x = sobre || ativa;
                        let x = ui.interact(r_fechar, ui.id().with(("fechar", d.id)), Sense::click());

                        if ui.is_rect_visible(rect) {
                            let fundo = if ativa {
                                p.selecionado
                            } else if sobre {
                                p.hover
                            } else {
                                Color32::TRANSPARENT
                            };
                            let pintor = ui.painter();
                            pintor.rect_filled(rect, 9.0, fundo);

                            let r_icone = egui::Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(14.0, 16.0));
                            let cor_icone = if ativa { p.destaque } else { p.fraco };
                            icones::desenhar(pintor, r_icone, Icone::Documento, cor_icone);

                            let x0 = rect.left() + 36.0;
                            let largura_texto = rect.right() - x0 - if mostrar_x { 34.0 } else { 10.0 };
                            let nome = texto_cortado(ui, &d.titulo(), FontId::proportional(14.0), p.texto, largura_texto);
                            let pasta = texto_cortado(ui, &d.nome_da_pasta(), FontId::proportional(11.5), p.fraco, largura_texto);
                            pintor.galley(egui::pos2(x0, rect.top() + 7.0), nome, p.texto);
                            pintor.galley(egui::pos2(x0, rect.top() + 27.0), pasta, p.fraco);

                            if mostrar_x {
                                if x.hovered() {
                                    pintor.rect_filled(r_fechar, 6.0, tema::misturar(fundo_ou(fundo, p.sidebar), p.texto, 0.1));
                                }
                                let cor_x = if x.hovered() { p.texto } else { p.fraco };
                                icones::desenhar(pintor, r_fechar.shrink(6.0), Icone::Fechar, cor_x);
                            }
                        }

                        if mostrar_x && x.clicked() {
                            fechar = Some(i);
                        } else if resp.clicked() {
                            ativar = Some(i);
                        }
                        if resp.middle_clicked() {
                            fechar = Some(i);
                        }
                        resp.on_hover_text(d.caminho.display().to_string());
                    }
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
    }

    /// Aviso discreto no rodapé que some sozinho depois de 1,6 s.
    fn mostrar_aviso(&mut self, ctx: &egui::Context, p: &Paleta) {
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

    fn conteudo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut abrir = false;
        let largura_max = self.cfg.largura_texto;
        let atalhos_dicas: Vec<(String, String)> = [
            (Acao::Abrir, "Abrir arquivos"),
            (Acao::AlternarSidebar, "Barra lateral"),
            (Acao::Configuracoes, "Configurações"),
        ]
        .into_iter()
        .map(|(a, t)| (ctx.format_shortcut(&self.cfg.atalho(a)), t.to_owned()))
        .chain([("Ctrl+Tab".to_owned(), "Abas por uso recente".to_owned())])
        .collect();

        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.fundo)).show(ctx, |ui| {
            match self.docs.get_mut(self.ativa) {
                Some(d) => {
                    // id_salt por arquivo: cada aba guarda a própria posição de rolagem.
                    egui::ScrollArea::vertical()
                        .id_salt(d.caminho.display().to_string())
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
                                    CommonMarkViewer::new()
                                        .syntax_theme_light(sintaxe::CLARO)
                                        .syntax_theme_dark(sintaxe::ESCURO)
                                        .show(ui, &mut d.cache, &d.texto);
                                    ui.add_space(60.0);
                                });
                            });
                        });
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
    }

    /// Painel no centro da janela com as abas em ordem de uso, enquanto o Ctrl está segurado.
    fn painel_ciclo(&mut self, ctx: &egui::Context, p: &Paleta) {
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

    fn janela_config(&mut self, ctx: &egui::Context, p: &Paleta) {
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
                egui::ScrollArea::vertical().max_height(400.0).auto_shrink([false, true]).show(ui, |ui| {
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

    fn config_aparencia(&mut self, ui: &mut Ui, p: &Paleta) {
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
        ui.add(egui::Slider::new(&mut self.cfg.tamanho_texto, 12.0..=22.0).step_by(0.5).suffix(" px"));

        titulo(ui, "Largura máxima do texto");
        ui.add(egui::Slider::new(&mut self.cfg.largura_texto, 560.0..=1400.0).step_by(20.0).suffix(" px"));

        ui.add_space(16.0);
        if ui.button("Restaurar aparência padrão").clicked() {
            let padrao = Config::default();
            self.cfg.tema = padrao.tema;
            self.cfg.destaque = padrao.destaque;
            self.cfg.tamanho_texto = padrao.tamanho_texto;
            self.cfg.largura_texto = padrao.largura_texto;
        }
    }

    fn config_atalhos(&mut self, ui: &mut Ui, p: &Paleta) {
        ui.label(RichText::new("Clique num atalho e pressione a nova combinação. Esc cancela.").color(p.fraco));
        ui.add_space(8.0);
        let ctx = ui.ctx().clone();
        egui::Grid::new("grade_atalhos").num_columns(3).spacing([14.0, 8.0]).show(ui, |ui| {
            for a in Acao::TODAS {
                ui.label(RichText::new(a.nome()).color(p.texto));
                let gravando = self.gravando == Some(a);
                let texto = if gravando { "Pressione as teclas…".to_owned() } else { ctx.format_shortcut(&self.cfg.atalho(a)) };
                let rotulo = if gravando {
                    RichText::new(texto).color(p.destaque)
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
                        let dica = format!("Voltar ao padrão ({})", ctx.format_shortcut(&a.padrao()));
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

/// Cor de fundo efetiva: se o item não tem fundo próprio, usa a da sidebar.
fn fundo_ou(fundo: Color32, padrao: Color32) -> Color32 {
    if fundo == Color32::TRANSPARENT {
        padrao
    } else {
        fundo
    }
}

impl eframe::App for App {
    /// Roda antes do egui processar a entrada. O Tab, para o egui, move o foco entre
    /// botões e abas; com o Ctrl segurado isso aconteceria junto com o ciclo das abas.
    /// Então os eventos de Ctrl+Tab saem daqui e só o nosso ciclo os recebe.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.retain(|e| match e {
            egui::Event::Key { key, physical_key, pressed, modifiers, .. }
                if modifiers.command && (*key == Key::Tab || *physical_key == Some(Key::Tab)) =>
            {
                if *pressed {
                    self.ctrl_tab_pendentes.push(modifiers.shift);
                }
                false
            }
            _ => true,
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, CHAVE_CONFIG, &self.cfg);
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.cfg_aplicada.as_ref() != Some(&self.cfg) {
            tema::aplicar(ctx, &self.cfg);
            self.cfg_aplicada = Some(self.cfg.clone());
        }

        let ativa_id = self.docs.get(self.ativa).map(|d| d.id);
        for d in &mut self.docs {
            if d.verificar_mudancas() && Some(d.id) == ativa_id {
                self.aviso = Some(("Arquivo atualizado no disco".to_owned(), ctx.input(|i| i.time)));
            }
        }

        if self.gravando.is_some() {
            self.capturar_atalho(ctx);
        } else {
            self.atalhos(ctx);
        }

        // Arquivos vindos de outra execução: abre como abas e traz a janela para a frente.
        let pedidos: Vec<Vec<PathBuf>> = self.externos.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        if !pedidos.is_empty() {
            for p in pedidos.into_iter().flatten() {
                self.abrir(p, ctx);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // Arrastar e soltar: cada arquivo vira uma aba.
        let soltos: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in soltos {
            self.abrir(p, ctx);
        }

        // Fora do ciclo, a aba ativa é sempre a mais recente e entra no histórico.
        if self.ciclo.is_none() {
            if let Some(id) = self.docs.get(self.ativa).map(|d| d.id) {
                self.recentes.tocar(id);
                self.historico.visitar(id);
            }
        }

        // Título da janela acompanha a aba ativa.
        let titulo = match self.docs.get(self.ativa) {
            Some(d) => format!("{} — Leitor MD", d.titulo()),
            None => "Leitor MD".to_owned(),
        };
        if titulo != self.titulo_atual {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titulo.clone()));
            self.titulo_atual = titulo;
            ctx.request_repaint(); // aplica o novo título já, sem esperar o próximo evento
        }

        let p = Paleta::atual(ctx, &self.cfg);
        // a sidebar vem antes do topo para ocupar a altura toda da janela
        if self.cfg.sidebar_aberta {
            self.sidebar(ctx, &p);
        }
        self.topo(ctx, &p);
        self.conteudo(ctx, &p);
        self.painel_ciclo(ctx, &p);
        self.janela_config(ctx, &p);
        self.mostrar_aviso(ctx, &p);
        borda_da_janela(ctx, &p);
        bordas_redimensionar(ctx);
    }
}

const ALTURA_TOPO: f32 = 46.0;

/// As duas últimas pastas do caminho, para o topo: `leitor_md › exemplos`.
fn trilha(p: &Path) -> String {
    let pastas: Vec<String> = p
        .parent()
        .map(|d| d.components().filter_map(|c| c.as_os_str().to_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let inicio = pastas.len().saturating_sub(2);
    let mut t = pastas[inicio..].join("  ›  ");
    if inicio > 0 {
        t = format!("…  ›  {t}");
    }
    t
}

/// Sem a moldura do sistema, desenha uma borda fina em volta da janela (exceto maximizada).
fn borda_da_janela(ctx: &egui::Context, p: &Paleta) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("borda")));
    pintor.rect_stroke(ctx.screen_rect(), 0.0, Stroke::new(1.0_f32, p.borda), egui::StrokeKind::Inside);
}

/// Botão de largura total com ícone e texto, como o "+ Criar" da sidebar do Claude.
fn botao_lista(ui: &mut egui::Ui, p: &Paleta, icone: Icone, texto: &str) -> egui::Response {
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
fn tratar_arrasto(ctx: &egui::Context, r: &egui::Response) {
    if r.double_clicked() {
        let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Registra o fundo do painel como área de arrasto. Chamada antes dos widgets,
/// para que botões e textos desenhados depois recebam o clique primeiro.
fn area_de_arrasto(ui: &mut egui::Ui, id: &str) {
    let r = ui.interact(ui.max_rect(), ui.id().with(id), Sense::click_and_drag());
    tratar_arrasto(ui.ctx(), &r);
}

/// Sem decoração do sistema, as bordas para redimensionar são nossas: perto da borda
/// mostra o cursor de redimensionar e, ao apertar, pede ao sistema para redimensionar.
fn bordas_redimensionar(ctx: &egui::Context) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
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

fn main() -> eframe::Result {
    // Caminhos absolutos: a outra janela roda em outra pasta de trabalho.
    let arquivos: Vec<PathBuf> = std::env::args().skip(1).map(|a| normalizar(PathBuf::from(a))).collect();

    // Já existe uma janela? Entrega os arquivos a ela e sai.
    // (LEITOR_NOVA_JANELA força uma janela independente.)
    let listener = if std::env::var_os("LEITOR_NOVA_JANELA").is_some() {
        None
    } else {
        match instancia::escutar() {
            Some(l) => Some(l),
            None => {
                instancia::permitir_foco();
                if instancia::enviar_para_existente(&arquivos) {
                    return Ok(());
                }
                None // porta ocupada por outra coisa: segue como janela independente
            }
        }
    };

    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Leitor MD")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([560.0, 360.0])
            .with_drag_and_drop(true)
            .with_decorations(false) // barra de título própria, desenhada no topo
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "Leitor MD",
        opcoes,
        Box::new(move |cc| {
            let mut app = App::new(cc);
            if let Some(l) = listener {
                let (tx, rx) = channel();
                let ctx = cc.egui_ctx.clone();
                instancia::atender(l, tx, move || ctx.request_repaint());
                app.externos = Some(rx);
            }
            for p in arquivos {
                app.abrir(p, &cc.egui_ctx);
            }
            if !app.docs.is_empty() {
                app.ativa = 0;
            }
            Ok(Box::new(app))
        }),
    )
}
