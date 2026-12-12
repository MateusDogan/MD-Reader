#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod atalhos;
mod documento;
mod ui_abas;
mod ui_barras;
mod ui_config;
mod ui_conteudo;
mod codificacao;
mod config;
mod historico;
mod icones;
mod instalador;
mod instancia;
#[cfg(windows)]
mod janela_windows;
mod markdown;
mod recentes;
mod rodinha;
mod sintaxe;
mod tema;

use config::{Acao, Config, Tema, CORES, TEXTO_PADRAO};
use markdown::{Analise, Ocorrencia};
use serde::{Deserialize, Serialize};
use eframe::egui::{
    self, text::LayoutJob, vec2, Align, Align2, Color32, CornerRadius, FontId, Galley, Key, KeyboardShortcut, Layout,
    Margin, Modifiers, PopupCloseBehavior, RichText, Sense, Stroke, TextWrapMode, Ui,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use historico::Historico;
use icones::{Icone, Janela};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use recentes::{Ciclo, Recentes};
use std::{
    fs,
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
};
use tema::Paleta;
use atalhos::*;
use documento::*;
use ui_barras::*;
use ui_config::*;
use ui_conteudo::*;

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
    externos: Option<Receiver<instancia::Pedido>>,
    proximo_id: u64,
    /// Ordem de uso recente das abas, para o Ctrl+Tab.
    recentes: Recentes,
    /// Ctrl+Tab em andamento (Ctrl ainda segurado).
    ciclo: Option<Ciclo>,
    /// Ctrl+Tab recebidos neste quadro (true = com Shift), tirados da entrada do egui.
    ctrl_tab_pendentes: Vec<bool>,
    /// Rolagem pela rodinha do mouse (veja `rodinha.rs`).
    roda: rodinha::Rodinha,
    /// Abas visitadas, para Voltar/Avançar.
    historico: Historico,
    cfg: Config,
    /// Última configuração aplicada ao estilo (para reaplicar só quando mudar).
    cfg_aplicada: Option<Config>,
    config_aberta: bool,
    /// Janela "Sobre" (versão, repositório, licença).
    sobre_aberto: bool,
    aba_config: AbaConfig,
    /// Ação cujo atalho está sendo gravado na tela de configurações.
    gravando: Option<Acao>,
    /// Aviso rápido no rodapé (texto, momento em que apareceu).
    aviso: Option<(String, f64)>,
    /// Barra de busca aberta (Ctrl+F).
    busca: Option<Busca>,
    /// Ocorrências da busca na aba ativa.
    ocorrencias: Vec<Ocorrencia>,
    /// Aba sendo arrastada na sidebar.
    arrasto: Option<Arrasto>,
    /// Animação da lista de abas: para cada aba (por id), o lugar dela no último quadro e o
    /// deslocamento na tela em relação a esse lugar.
    anim_abas: HashMap<u64, (usize, f32)>,
    /// Quadro em que a lista de abas foi desenhada pela última vez.
    quadro_abas: u64,
    /// Aba que acabou de ser solta e ainda desliza até o lugar (desenhada por cima das outras).
    assentando: Option<u64>,
    /// Modo foco: só o texto, sem barra lateral, topo nem sumário.
    foco: bool,
    /// Rolagem pedida pelo teclado (j/k, Espaço, g/G…), em pontos; positivo desce.
    rolar_teclado: f32,
    /// Arquivos pedidos em menus desenhados com `&self` (abertos no fim do quadro).
    abrir_pendentes: RefCell<Vec<PathBuf>>,
}

/// Aba sendo arrastada na barra lateral.
#[derive(Clone, Copy)]
struct Arrasto {
    /// Lugar da aba na lista quando o arrasto começou.
    origem: usize,
    /// Distância entre o ponto em que a aba foi pega e o topo dela.
    pega: f32,
}

#[derive(Default)]
struct Busca {
    /// Texto e opções (maiúsculas, palavra inteira, expressão regular).
    consulta: markdown::Consulta,
    /// Índice da ocorrência atual em `App::ocorrencias`.
    atual: usize,
    /// Pôr o foco no campo no próximo quadro.
    focar: bool,
    /// (consulta, atual, aba) do último quadro, para rolar só quando mudar.
    ultima: (markdown::Consulta, usize, u64),
    /// Padrão compilado e a consulta de onde ele veio (recompilado só quando ela muda).
    padrao: Option<(markdown::Consulta, Result<Option<regex::Regex>, String>)>,
}

impl Busca {
    /// Padrão da consulta atual (`None` se vazia ou inválida).
    fn regex(&self) -> Option<regex::Regex> {
        match &self.padrao {
            Some((c, Ok(Some(re)))) if *c == self.consulta => Some(re.clone()),
            _ => None,
        }
    }

    fn invalida(&self) -> bool {
        matches!(&self.padrao, Some((c, Err(_))) if *c == self.consulta)
    }
}

/// Abas abertas, salvas ao fechar o programa.
#[derive(Serialize, Deserialize, Default)]
struct Sessao {
    /// (caminho, posição de rolagem)
    arquivos: Vec<(String, f32)>,
    ativa: usize,
}

const CHAVE_SESSAO: &str = "sessao";

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // O zoom do egui (Ctrl+= / Ctrl+-) aumentaria a interface toda; aqui só o texto muda.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let cfg: Config = cc.storage.and_then(|s| eframe::get_value(s, CHAVE_CONFIG)).unwrap_or_default();
        tema::carregar_fontes(&cc.egui_ctx);
        #[cfg(windows)]
        janela_windows::preparar(cc, &cc.egui_ctx);
        let mut app = Self { cfg, ..Default::default() };
        if app.cfg.restaurar_sessao {
            let sessao: Sessao = cc.storage.and_then(|s| eframe::get_value(s, CHAVE_SESSAO)).unwrap_or_default();
            for (c, y) in &sessao.arquivos {
                let p = PathBuf::from(c);
                if p.is_file() {
                    app.abrir(p, &cc.egui_ctx);
                    if let Some(d) = app.docs.last_mut() {
                        d.restaurar = Some(*y);
                    }
                }
            }
            if !app.docs.is_empty() {
                app.ativa = sessao.ativa.min(app.docs.len() - 1);
            }
        }
        app
    }

    fn sessao(&self) -> Sessao {
        Sessao {
            arquivos: self.docs.iter().map(|d| (d.caminho.display().to_string(), d.rolagem)).collect(),
            ativa: self.ativa,
        }
    }

    /// Link clicado no documento: `#âncora` rola até o título; `outro.md` abre numa aba.
    fn abrir_link(&mut self, destino: &str, ctx: &egui::Context) {
        let Some(d) = self.docs.get_mut(self.ativa) else { return };
        if let Some(ancora) = destino.strip_prefix('#') {
            match d.secao_da_ancora(ancora) {
                Some(alvo) => d.rolar_para = Some(alvo),
                None => self.aviso = Some((format!("Título não encontrado: #{ancora}"), ctx.input(|i| i.time))),
            }
            return;
        }
        let (arquivo, ancora) = match destino.split_once('#') {
            Some((a, b)) => (a, Some(b)),
            None => (destino, None),
        };
        let alvo = d.caminho.parent().unwrap_or(Path::new(".")).join(markdown::decodificar_url(arquivo));
        if !alvo.is_file() {
            self.aviso = Some((format!("Arquivo não encontrado: {arquivo}"), ctx.input(|i| i.time)));
            return;
        }
        self.abrir(alvo, ctx);
        if let (Some(a), Some(d)) = (ancora, self.docs.get_mut(self.ativa)) {
            d.rolar_para = d.secao_da_ancora(a);
        }
    }

    /// Recalcula as ocorrências da busca e rola até a atual quando ela muda.
    fn atualizar_busca(&mut self) {
        let (Some(b), Some(d)) = (&mut self.busca, self.docs.get_mut(self.ativa)) else {
            self.ocorrencias.clear();
            return;
        };
        if b.padrao.as_ref().is_none_or(|(c, _)| *c != b.consulta) {
            b.padrao = Some((b.consulta.clone(), b.consulta.padrao()));
        }
        self.ocorrencias = b.regex().map(|re| markdown::buscar(&d.analise.secoes, &re)).unwrap_or_default();
        if b.atual >= self.ocorrencias.len() {
            b.atual = 0;
        }
        let chave = (b.consulta.clone(), b.atual, d.id);
        if b.ultima != chave {
            b.ultima = chave;
            if let Some(o) = self.ocorrencias.get(b.atual) {
                d.rolar_para = Some((o.secao, o.fracao));
            }
        }
    }

    fn proxima_ocorrencia(&mut self, para_tras: bool) {
        let n = self.ocorrencias.len();
        if let (Some(b), true) = (&mut self.busca, n > 0) {
            b.atual = if para_tras { (b.atual + n - 1) % n } else { (b.atual + 1) % n };
        }
    }

    /// Move a aba `de` para o lugar `para` da lista.
    fn mover_aba(&mut self, de: usize, para: usize) {
        if de >= self.docs.len() || de == para {
            return;
        }
        let id_ativa = self.docs.get(self.ativa).map(|d| d.id);
        let d = self.docs.remove(de);
        self.docs.insert(para.min(self.docs.len()), d);
        if let Some(i) = id_ativa.and_then(|id| self.indice_do_id(id)) {
            self.ativa = i;
        }
    }

    fn zoom(&mut self, tamanho: f32, ctx: &egui::Context) {
        self.cfg.tamanho_texto = tamanho.clamp(10.0, 32.0);
        self.aviso = Some((format!("Texto: {} px", self.cfg.tamanho_texto), ctx.input(|i| i.time)));
    }

    /// Abre o arquivo numa nova aba, ou só ativa a aba se ele já estiver aberto.
    fn abrir(&mut self, p: PathBuf, ctx: &egui::Context) {
        let p = normalizar(p);
        if let Some(i) = self.docs.iter().position(|d| d.caminho == p) {
            self.ativa = i;
            return;
        }
        self.cfg.lembrar_recente(&p.display().to_string());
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

}

/// Abre o arquivo no editor configurado, sem travar o leitor.
fn abrir_no_editor(editor: &str, arquivo: &Path) -> std::io::Result<()> {
    let editor = editor.trim();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const SEM_JANELA: u32 = 0x0800_0000; // CREATE_NO_WINDOW
        let editor = if editor.is_empty() { "notepad" } else { editor };
        // Pelo cmd, para achar também scripts como `code.cmd` no PATH.
        // `cmd /C ""prog" "arq""`: o cmd tira só as aspas externas.
        std::process::Command::new("cmd")
            .raw_arg(format!("/C \"\"{editor}\" \"{}\"\"", arquivo.display()))
            .creation_flags(SEM_JANELA)
            .spawn()?;
    }
    #[cfg(not(windows))]
    {
        let editor = if editor.is_empty() { "xdg-open" } else { editor };
        std::process::Command::new(editor).arg(arquivo).spawn()?;
    }
    Ok(())
}

impl eframe::App for App {
    /// Roda antes do egui processar a entrada. O Tab, para o egui, move o foco entre
    /// botões e abas; com o Ctrl segurado isso aconteceria junto com o ciclo das abas.
    /// Então os eventos de Ctrl+Tab saem daqui e só o nosso ciclo os recebe.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.rodinha(ctx, raw);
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
        if janela_independente() {
            return;
        }
        eframe::set_value(storage, CHAVE_CONFIG, &self.cfg);
        eframe::set_value(storage, CHAVE_SESSAO, &self.sessao());
    }

    fn persist_egui_memory(&self) -> bool {
        !janela_independente()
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
        // O instalador pede para fechar antes de trocar o executável (a sessão é salva).
        let pedidos: Vec<instancia::Pedido> = self.externos.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        let mut trazer = false;
        for pedido in pedidos {
            match pedido {
                instancia::Pedido::Abrir(caminhos) => {
                    for p in caminhos {
                        self.abrir(p, ctx);
                    }
                    trazer = true;
                }
                instancia::Pedido::Sair => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        if trazer {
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
        // a faixa vem primeiro (largura toda); depois a barra lateral e o cartão do documento
        if self.foco {
            #[cfg(windows)]
            janela_windows::definir_botao_maximizar(ctx, None);
            self.barra_foco(ctx, &p);
        } else {
            fundo_da_janela(ctx, &p);
            self.faixa(ctx, &p);
            if self.cfg.sidebar_aberta {
                self.sidebar(ctx, &p);
            }
            self.topo(ctx, &p);
            if self.cfg.sumario_aberto && !self.docs.is_empty() {
                self.sumario(ctx, &p);
            }
        }
        self.atualizar_busca();
        self.conteudo(ctx, &p);
        if !self.foco {
            borda_do_cartao(ctx, &p);
        }
        let pendentes: Vec<PathBuf> = self.abrir_pendentes.borrow_mut().drain(..).collect();
        for c in pendentes {
            self.abrir(c, ctx);
        }
        self.painel_ciclo(ctx, &p);
        self.janela_config(ctx, &p);
        self.janela_sobre(ctx, &p);
        if let Some(e) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("erro_atualizar"))) {
            let agora = ctx.input(|i| i.time);
            self.aviso = Some((format!("Não consegui atualizar: {e}"), agora));
        }
        self.mostrar_aviso(ctx, &p);
        borda_da_janela(ctx, &p);
        bordas_redimensionar(ctx);
    }
}

impl App {
    /// Rolagem pela rodinha do mouse, no lugar da suavização do egui (o porquê está em `rodinha.rs`).
    /// Os pedaços saem como eventos em pixels menores que 8 px, que o egui aplica sem suavizar.
    /// Touchpads (eventos em pixels) e Ctrl+rodinha (zoom) seguem direto para o egui.
    fn rodinha(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let linha = ctx.options(|o| o.line_scroll_speed);
        let pagina = raw.screen_rect.map_or(600.0, |r| r.height());
        let mut modificadores = Modifiers::NONE;
        let mut chegou = egui::Vec2::ZERO;
        raw.events.retain(|e| match e {
            egui::Event::MouseWheel { unit, delta, modifiers } if !modifiers.command && !modifiers.ctrl => {
                let d = match unit {
                    egui::MouseWheelUnit::Point => return true,
                    egui::MouseWheelUnit::Line => *delta * linha,
                    egui::MouseWheelUnit::Page => *delta * pagina,
                };
                chegou += d;
                modificadores = *modifiers;
                false
            }
            _ => true,
        });
        if chegou == egui::Vec2::ZERO && !self.roda.rolando() {
            return;
        }
        static INICIO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let t = INICIO.get_or_init(std::time::Instant::now).elapsed().as_secs_f64();
        let agora = self.roda.passo(t, chegou);
        let pedacos = (agora.length() / 7.5).ceil().max(1.0);
        for _ in 0..pedacos as usize {
            raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: agora / pedacos,
                modifiers: modificadores,
            });
        }
        ctx.request_repaint();
    }
}

/// Ícone da janela e da barra de tarefas, desenhado a partir do SVG do programa.
fn icone_da_janela() -> Option<Arc<egui::IconData>> {
    let svg = instalador::ICONE_SVG.as_bytes();
    let img = egui_extras::image::load_svg_bytes_with_size(svg, Some(egui::SizeHint::Size(128, 128))).ok()?;
    let rgba = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    Some(Arc::new(egui::IconData { rgba, width: img.size[0] as u32, height: img.size[1] as u32 }))
}

/// `LEITOR_NOVA_JANELA`: janela independente, para testes. Ela lê a configuração e a sessão,
/// mas não grava nada (não troca as abas nem a posição da janela de quem usa o leitor).
fn janela_independente() -> bool {
    std::env::var_os("LEITOR_NOVA_JANELA").is_some()
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --instalar, --atualizar, --desinstalar, --versao, --ajuda
    if let Some(c) = instalador::comando(&args) {
        std::process::exit(instalador::executar(c));
    }
    // Caminhos absolutos: a outra janela roda em outra pasta de trabalho.
    let arquivos: Vec<PathBuf> = args.into_iter().map(|a| normalizar(PathBuf::from(a))).collect();

    // Já existe uma janela? Entrega os arquivos a ela e sai.
    // (LEITOR_NOVA_JANELA força uma janela independente.)
    let listener = if janela_independente() {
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

    let mut janela = egui::ViewportBuilder::default()
        .with_title("Leitor MD")
        .with_inner_size([1100.0, 760.0])
        .with_min_inner_size([560.0, 360.0])
        .with_drag_and_drop(true)
        .with_decorations(false) // barra de título própria, desenhada no topo
        .with_resizable(true);
    if let Some(icone) = icone_da_janela() {
        janela = janela.with_icon(icone);
    }
    // No Linux, o app_id liga a janela ao atalho leitor-md.desktop (ícone na doca) e dá o
    // nome da pasta da configuração. No Windows a pasta continua sendo a do título.
    #[cfg(target_os = "linux")]
    {
        janela = janela.with_app_id(instalador::ID_APP);
    }
    let opcoes = eframe::NativeOptions { viewport: janela, persist_window: !janela_independente(), ..Default::default() };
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
            // Arquivos da linha de comando entram depois das abas restauradas;
            // o primeiro deles fica ativo.
            let mut primeiro = None;
            for p in arquivos {
                app.abrir(p, &cc.egui_ctx);
                primeiro.get_or_insert(app.ativa);
            }
            if let Some(i) = primeiro {
                app.ativa = i;
            }
            Ok(Box::new(app))
        }),
    )
}
