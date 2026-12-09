#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod instancia;
mod recentes;

use eframe::egui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use recentes::{Ciclo, Recentes};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
};

const BOAS_VINDAS: &str = "# Leitor MD

Clique em **Abrir** ou arraste arquivos `.md` para a janela.

| Atalho | Ação |
|---|---|
| `Ctrl+O` | Abrir arquivos |
| `Ctrl+W` | Fechar a aba atual |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Abas em ordem de uso recente (segure o Ctrl e aperte Tab) |
| `Ctrl+PageDown` / `Ctrl+PageUp` | Próxima / aba anterior na barra |
| `Ctrl+1` … `Ctrl+9` | Ir para a aba N |
| `F5` | Recarregar |
| `Ctrl+D` | Fechar o programa |

Clique com o botão do meio numa aba para fechá-la.";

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
        Self { id, caminho, texto, cache: CommonMarkCache::default(), _watcher: watcher, eventos }
    }

    fn titulo(&self) -> String {
        self.caminho
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.caminho.display().to_string())
    }

    fn recarregar(&mut self) {
        self.texto = ler(&self.caminho);
    }

    /// Recarrega se o arquivo foi salvo desde o último quadro.
    fn verificar_mudancas(&mut self) {
        if let Some(rx) = &self.eventos {
            if rx.try_iter().count() > 0 {
                self.recarregar();
            }
        }
    }
}

fn ler(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| format!("# Erro ao abrir\n\n`{}`\n\n{e}", p.display()))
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

#[derive(Default)]
struct App {
    docs: Vec<Documento>,
    ativa: usize,
    boas_vindas: CommonMarkCache,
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
}

/// Atraso antes de mostrar o painel do Ctrl+Tab, como no Firefox (200 ms):
/// um Ctrl+Tab rápido só alterna para a aba anterior, sem piscar o painel.
const ATRASO_PAINEL: f64 = 0.2;

impl App {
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

    fn dialogo_abrir(&mut self, ctx: &egui::Context) {
        if let Some(ps) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown", "txt"])
            .pick_files()
        {
            for p in ps {
                self.abrir(p, ctx);
            }
        }
    }

    fn atalhos(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let usar = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));

        // Diagnóstico: com LEITOR_LOG definido, registra as teclas recebidas.
        if let Ok(arq) = std::env::var("LEITOR_LOG") {
            let linhas: Vec<String> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, pressed, modifiers, .. } => {
                            Some(format!("{key:?} pressed={pressed} ctrl={} shift={}", modifiers.ctrl, modifiers.shift))
                        }
                        _ => None,
                    })
                    .collect()
            });
            if !linhas.is_empty() {
                use std::io::Write;
                if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(arq) {
                    for l in linhas {
                        let _ = writeln!(f, "{l} | abas={} ativa={}", self.docs.len(), self.ativa);
                    }
                }
            }
        }

        if usar(ctrl(Key::D)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if usar(ctrl(Key::O)) {
            self.dialogo_abrir(ctx);
        }
        // Ciclo do Ctrl+Tab: soltar o Ctrl confirma, Esc cancela.
        if self.ciclo.is_some() {
            if usar(KeyboardShortcut::new(Modifiers::NONE, Key::Escape))
                || usar(ctrl(Key::Escape))
            {
                self.ciclo = None;
            } else if !ctx.input(|i| i.modifiers.command) {
                self.confirmar_ciclo();
            }
        }
        if usar(ctrl(Key::W)) {
            // Durante o ciclo, fecha a aba destacada no painel (como no Firefox).
            let alvo = self.destacada().unwrap_or(self.ativa);
            self.fechar(alvo);
        }
        if usar(KeyboardShortcut::new(Modifiers::NONE, Key::F5)) {
            if let Some(d) = self.docs.get_mut(self.ativa) {
                d.recarregar();
            }
        }
        // Ctrl+Tab já foi separado em `raw_input_hook` (antes do egui ver a tecla).
        let agora = ctx.input(|i| i.time);
        for para_tras in std::mem::take(&mut self.ctrl_tab_pendentes) {
            self.ciclar(para_tras, agora);
        }
        let n = self.docs.len();
        if n > 0 {
            // Ctrl+PageUp/PageDown: ordem da barra de abas.
            let anterior = usar(ctrl(Key::PageUp));
            let proxima = usar(ctrl(Key::PageDown));
            if anterior {
                self.ativa = (self.ativa + n - 1) % n;
            } else if proxima {
                self.ativa = (self.ativa + 1) % n;
            }
            let numeros = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
            for (i, k) in numeros.into_iter().enumerate() {
                if usar(ctrl(k)) && i < n {
                    self.ativa = i;
                }
            }
            if usar(ctrl(Key::Num9)) {
                self.ativa = n - 1; // como nos navegadores: Ctrl+9 = última aba
            }
        }
    }

    /// Painel no centro da janela com as abas em ordem de uso, enquanto o Ctrl está segurado.
    fn painel_ciclo(&mut self, ctx: &egui::Context) {
        let Some(c) = self.ciclo else { return };
        let decorrido = ctx.input(|i| i.time) - c.inicio;
        if decorrido < ATRASO_PAINEL {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(ATRASO_PAINEL - decorrido));
            return;
        }
        let mut escolhida = None;
        egui::Area::new(egui::Id::new("painel_ctrl_tab"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(12.0).show(ui, |ui| {
                    ui.set_min_width(320.0);
                    ui.label(egui::RichText::new("Abas recentes").weak());
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                        for (pos, &id) in self.recentes.ids().iter().enumerate() {
                            let Some(d) = self.docs.iter().find(|d| d.id == id) else { continue };
                            let resp = ui.selectable_label(pos == c.indice, d.titulo());
                            if pos == c.indice {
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

    fn barra_de_abas(&mut self, ui: &mut egui::Ui) {
        let mut fechar = None;
        egui::ScrollArea::horizontal().id_salt("abas").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, d) in self.docs.iter().enumerate() {
                    let resp = ui
                        .selectable_label(i == self.ativa, d.titulo())
                        .on_hover_text(d.caminho.display().to_string());
                    if resp.clicked() {
                        self.ativa = i;
                    }
                    if resp.middle_clicked() {
                        fechar = Some(i);
                    }
                    if ui.small_button("✕").on_hover_text("Fechar (Ctrl+W)").clicked() {
                        fechar = Some(i);
                    }
                    ui.separator();
                }
            });
        });
        if let Some(i) = fechar {
            self.fechar(i);
        }
    }
}

impl eframe::App for App {
    /// Roda antes do egui processar a entrada. O Tab, para o egui, move o foco entre
    /// botões e abas; com o Ctrl segurado isso aconteceria junto com o ciclo das abas.
    /// Então os eventos de Ctrl+Tab saem daqui e só o nosso ciclo os recebe.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.retain(|e| match e {
            egui::Event::Key { key, physical_key, pressed, modifiers, .. }
                if modifiers.command
                    && (*key == egui::Key::Tab || *physical_key == Some(egui::Key::Tab)) =>
            {
                if *pressed {
                    self.ctrl_tab_pendentes.push(modifiers.shift);
                }
                false
            }
            _ => true,
        });
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        for d in &mut self.docs {
            d.verificar_mudancas();
        }

        self.atalhos(ctx);

        // Arquivos vindos de outra execução: abre como abas e traz a janela para a frente.
        let pedidos: Vec<Vec<PathBuf>> =
            self.externos.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        if !pedidos.is_empty() {
            for p in pedidos.into_iter().flatten() {
                self.abrir(p, ctx);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // Arrastar e soltar: cada arquivo vira uma aba.
        let soltos: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in soltos {
            self.abrir(p, ctx);
        }

        // Fora do ciclo, a aba ativa é sempre a mais recente.
        if self.ciclo.is_none() {
            if let Some(id) = self.docs.get(self.ativa).map(|d| d.id) {
                self.recentes.tocar(id);
            }
        }
        self.painel_ciclo(ctx);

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

        egui::TopBottomPanel::top("barra").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("📂 Abrir").on_hover_text("Ctrl+O").clicked() {
                    self.dialogo_abrir(ctx);
                }
                if ui.button("🔄 Recarregar").on_hover_text("F5").clicked() {
                    if let Some(d) = self.docs.get_mut(self.ativa) {
                        d.recarregar();
                    }
                }
                ui.separator();
                egui::widgets::global_theme_preference_buttons(ui);
                if let Some(d) = self.docs.get(self.ativa) {
                    ui.separator();
                    ui.label(egui::RichText::new(d.caminho.display().to_string()).weak());
                }
            });
            if !self.docs.is_empty() {
                ui.separator();
                self.barra_de_abas(ui);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // id_salt por arquivo: cada aba guarda a própria posição de rolagem.
            let (id, cache, texto) = match self.docs.get_mut(self.ativa) {
                Some(d) => (d.caminho.display().to_string(), &mut d.cache, d.texto.as_str()),
                None => ("boas_vindas".to_owned(), &mut self.boas_vindas, BOAS_VINDAS),
            };
            egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(900.0);
                CommonMarkViewer::new().show(ui, cache, texto);
            });
        });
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
            .with_inner_size([900.0, 700.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Leitor MD",
        opcoes,
        Box::new(move |cc| {
            let mut app = App::default();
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
