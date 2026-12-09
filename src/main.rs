#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
mod roteiro;
mod sintaxe;
mod tema;

use config::{Acao, Config, Tema, CORES, TEXTO_PADRAO};
use markdown::{Analise, Ocorrencia};
use serde::{Deserialize, Serialize};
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

/// Um arquivo aberto numa aba.
struct Documento {
    /// Id estável (o índice no Vec muda quando abas fecham).
    id: u64,
    caminho: PathBuf,
    texto: String,
    /// Codificação do arquivo quando não é UTF-8 (mostrada no topo).
    codificacao: Option<&'static str>,
    cache: CommonMarkCache,
    /// Seções, títulos, links e front-matter do texto.
    analise: Analise,
    /// Prefixo das imagens com caminho relativo (`file://<pasta>/`).
    esquema_imagens: String,
    /// Posição de rolagem atual (salva na sessão).
    rolagem: f32,
    /// Rolagem a aplicar no próximo quadro (ao restaurar a sessão).
    restaurar: Option<f32>,
    /// Topo de cada seção, relativo ao início do documento (do último quadro desenhado).
    secoes_y: Vec<f32>,
    /// Fim do último trecho desenhado (para a altura da última seção).
    altura_total: f32,
    /// Altura de cada seção da última vez que foi desenhada. Seções longe da tela não são
    /// desenhadas: viram um espaço desta altura (documentos grandes, #22).
    alturas: Vec<Option<f32>>,
    /// Largura, tamanho do texto, tema e busca com que as alturas foram medidas.
    chave_alturas: String,
    /// Rolar até esta seção (e fração dela) no próximo quadro.
    rolar_para: Option<(usize, f32)>,
    /// Mostrando o Markdown cru (Ctrl+U) em vez do texto renderizado.
    fonte: bool,
    /// Mantido vivo enquanto a aba existir; ao ser descartado, para de observar.
    _watcher: Option<RecommendedWatcher>,
    eventos: Option<Receiver<()>>,
}

impl Documento {
    fn abrir(id: u64, caminho: PathBuf, ctx: &egui::Context) -> Self {
        let (texto, codificacao) = ler(&caminho);
        let (watcher, eventos) = observar(&caminho, ctx);
        let mut cache = CommonMarkCache::default();
        sintaxe::registrar(&mut cache);
        let pasta = caminho.parent().map(|p| p.display().to_string().replace('\\', "/")).unwrap_or_default();
        let esquema_imagens = if pasta.starts_with('/') { format!("file://{pasta}/") } else { format!("file:///{pasta}/") };
        let mut d = Self {
            id,
            caminho,
            texto,
            codificacao,
            cache,
            analise: Analise::default(),
            esquema_imagens,
            rolagem: 0.0,
            restaurar: None,
            secoes_y: Vec::new(),
            altura_total: 0.0,
            alturas: Vec::new(),
            chave_alturas: String::new(),
            rolar_para: None,
            fonte: false,
            _watcher: watcher,
            eventos,
        };
        d.analisar();
        d
    }

    /// Recalcula seções e registra os links internos (o leitor trata o clique neles).
    fn analisar(&mut self) {
        self.analise = markdown::analisar(&self.texto);
        self.alturas.clear();
        for l in &self.analise.links_internos {
            if self.cache.get_link_hook(l).is_none() {
                self.cache.add_link_hook(l.clone());
            }
        }
    }

    /// Seção e posição do título que tem esta âncora.
    fn secao_da_ancora(&self, ancora: &str) -> Option<(usize, f32)> {
        let a = markdown::slug(&markdown::decodificar_url(ancora));
        self.analise.titulos.iter().find(|m| m.titulo.slug == a).map(|m| (m.secao, m.fracao))
    }

    /// Posição (relativa ao início do documento) de uma seção e fração dela.
    fn posicao(&self, secao: usize, fracao: f32) -> Option<f32> {
        let y0 = *self.secoes_y.get(secao)?;
        let y1 = self.secoes_y.get(secao + 1).copied().unwrap_or(self.altura_total);
        Some(y0 + (y1 - y0) * fracao)
    }

    /// Nome para mostrar: o arquivo sem `.md`/`.markdown` (todos os arquivos daqui são Markdown).
    fn titulo(&self) -> String {
        match self.caminho.file_name() {
            Some(n) => sem_extensao(&n.to_string_lossy()),
            None => self.caminho.display().to_string(),
        }
    }

    /// Nome completo do arquivo, como está no disco (para os links `arquivo.md#titulo`).
    fn nome_arquivo(&self) -> String {
        self.caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }


    fn nome_da_pasta(&self) -> String {
        self.caminho
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn recarregar(&mut self) {
        (self.texto, self.codificacao) = ler(&self.caminho);
        self.analisar();
    }

    /// Recarrega se o arquivo mudou no disco. Devolve se recarregou.
    fn verificar_mudancas(&mut self) -> bool {
        let mudou = self.eventos.as_ref().is_some_and(|rx| rx.try_iter().count() > 0);
        if mudou {
            self.recarregar();
        }
        mudou
    }
}

/// Lê o arquivo (em UTF-8, UTF-16 ou Windows-1252) e devolve o texto e a codificação,
/// quando não é UTF-8.
fn ler(p: &Path) -> (String, Option<&'static str>) {
    match fs::read(p) {
        Ok(bytes) => {
            let (texto, codificacao) = codificacao::decodificar(&bytes);
            (sintaxe::normalizar_cercas(&texto), codificacao)
        }
        Err(e) => (format!("# Erro ao abrir\n\n`{}`\n\n{e}", p.display()), None),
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
    externos: Option<Receiver<instancia::Pedido>>,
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
    /// Modo de teste (`LEITOR_ROTEIRO` / `LEITOR_CAPTURA`): não restaura nem salva nada.
    roteiro: Option<roteiro::Roteiro>,
    /// Rodando no modo de teste (o roteiro sai de `roteiro` enquanto um passo é executado).
    teste: bool,
}

/// Aba sendo arrastada na barra lateral.
#[derive(Clone, Copy)]
struct Arrasto {
    /// Lugar da aba na lista quando o arrasto começou.
    origem: usize,
    /// Distância entre o ponto em que a aba foi pega e o topo dela.
    pega: f32,
}

/// Altura de uma aba na barra lateral e a distância entre o topo de uma e o da próxima.
const ALTURA_ABA: f32 = 48.0;
const PASSO_ABA: f32 = 50.0;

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
        let roteiro = roteiro::Roteiro::do_ambiente();
        let mut app = Self { cfg, teste: roteiro.is_some(), roteiro, ..Default::default() };
        if app.cfg.restaurar_sessao && !app.teste {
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

    fn executar(&mut self, acao: Acao, ctx: &egui::Context) {
        let n = self.docs.len();
        match acao {
            Acao::Abrir => self.dialogo_abrir(ctx),
            Acao::FecharAba => {
                // Durante o ciclo, fecha a aba destacada no painel (como no Firefox).
                let alvo = self.destacada().unwrap_or(self.ativa);
                let ultima = self.docs.len() <= 1;
                self.fechar(alvo);
                // Fechou a última aba (ou não havia nenhuma): fecha o programa. A aba sai da
                // sessão antes, para não voltar na próxima vez.
                if ultima && self.cfg.fechar_com_ultima_aba {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Acao::ModoFoco => self.alternar_foco(ctx),
            Acao::Recarregar => self.recarregar_ativa(ctx),
            Acao::AlternarSidebar => self.cfg.sidebar_aberta = !self.cfg.sidebar_aberta,
            Acao::Voltar => self.navegar(true),
            Acao::Avancar => self.navegar(false),
            Acao::AbaProxima if n > 0 => self.ativa = (self.ativa + 1) % n,
            Acao::AbaAnterior if n > 0 => self.ativa = (self.ativa + n - 1) % n,
            Acao::AbaProxima | Acao::AbaAnterior => {}
            Acao::Configuracoes => self.config_aberta = !self.config_aberta,
            Acao::Sobre => self.sobre_aberto = !self.sobre_aberto,
            Acao::VerFonte => {
                if let Some(d) = self.docs.get_mut(self.ativa) {
                    d.fonte = !d.fonte;
                }
            }
            Acao::FecharPrograma => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Acao::Buscar => {
                if !self.docs.is_empty() {
                    self.busca.get_or_insert_with(Busca::default).focar = true;
                }
            }
            Acao::AlternarSumario => self.cfg.sumario_aberto = !self.cfg.sumario_aberto,
            Acao::ZoomMais => self.zoom(self.cfg.tamanho_texto + 1.0, ctx),
            Acao::ZoomMenos => self.zoom(self.cfg.tamanho_texto - 1.0, ctx),
            Acao::ZoomPadrao => self.zoom(TEXTO_PADRAO, ctx),
            Acao::AbrirNoEditor => {
                if let Some(d) = self.docs.get(self.ativa) {
                    if let Err(e) = abrir_no_editor(&self.cfg.editor, &d.caminho) {
                        self.aviso = Some((format!("Não consegui abrir o editor: {e}"), ctx.input(|i| i.time)));
                    }
                }
            }
        }
    }

    /// Entra ou sai do modo foco (e da tela cheia, se a opção estiver ligada).
    fn alternar_foco(&mut self, ctx: &egui::Context) {
        self.foco = !self.foco;
        // No modo de teste a janela não vai para a tela cheia (cobriria a tela de quem usa o PC).
        if self.cfg.foco_tela_cheia && !self.teste {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.foco));
        }
        if self.foco {
            let atalho = formatar_atalho(&ctx, &self.cfg.atalho(Acao::ModoFoco));
            self.aviso = Some((format!("Modo foco: {atalho} ou Esc para sair"), ctx.input(|i| i.time)));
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

        // Esc sai do modo foco (se não houver busca nem configurações abertas, que usam o Esc).
        if self.foco
            && self.ciclo.is_none()
            && self.busca.is_none()
            && !self.config_aberta
            && !self.sobre_aberto
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.alternar_foco(ctx);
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
        self.teclas_de_leitura(ctx);

        // "+" do teclado numérico também aumenta o texto.
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Plus)) {
            self.executar(Acao::ZoomMais, ctx);
        }
    }

    /// Ler sem mouse, como no `less` e nos leitores de PDF: j/k e setas (linhas), Espaço e
    /// PageDown/PageUp (páginas), g/Home e G/End (início e fim). Só quando nenhum campo de
    /// texto nem janela está aberto.
    fn teclas_de_leitura(&mut self, ctx: &egui::Context) {
        if self.docs.is_empty()
            || self.ciclo.is_some()
            || self.config_aberta
            || self.sobre_aberto
            || ctx.wants_keyboard_input()
        {
            return;
        }
        let pagina = (ctx.screen_rect().height() - 140.0).max(100.0);
        let linha = self.cfg.tamanho_texto * 1.6 * 3.0;
        let fim = 1.0e7;
        // Com Shift primeiro: o egui ignora o Shift a mais ao comparar.
        let teclas = [
            (Modifiers::SHIFT, Key::G, fim),
            (Modifiers::SHIFT, Key::Space, -pagina),
            (Modifiers::NONE, Key::G, -fim),
            (Modifiers::NONE, Key::Home, -fim),
            (Modifiers::NONE, Key::End, fim),
            (Modifiers::NONE, Key::Space, pagina),
            (Modifiers::NONE, Key::PageDown, pagina),
            (Modifiers::NONE, Key::PageUp, -pagina),
            (Modifiers::NONE, Key::J, linha),
            (Modifiers::NONE, Key::ArrowDown, linha),
            (Modifiers::NONE, Key::K, -linha),
            (Modifiers::NONE, Key::ArrowUp, -linha),
        ];
        for (m, k, delta) in teclas {
            while ctx.input_mut(|i| i.consume_key(m, k)) {
                self.rolar_teclado += delta;
            }
        }
    }

    // ---------------------------------------------------------------- interface

    /// Botões de navegação (☰ e sidebar). Ficam no topo da sidebar,
    /// ou no topo do conteúdo quando a sidebar está fechada, como no app do Claude.
    fn botoes_nav(&self, ui: &mut egui::Ui, acoes: &mut Vec<Acao>) {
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
    fn menu_opcoes(&self, ui: &mut Ui, p: &Paleta, acoes: &mut Vec<Acao>, tema: &mut Option<Tema>, atalhos: &mut bool) {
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
    fn barra_foco(&mut self, ctx: &egui::Context, p: &Paleta) {
        let id = egui::Id::new("barra_foco");
        let pos = ctx.input(|i| i.pointer.hover_pos());
        let ultima = ctx.memory(|m| m.area_rect(id));
        let perto = pos.is_some_and(|pos| pos.y <= 8.0 || ultima.is_some_and(|r| r.expand(16.0).contains(pos)));
        let t = ctx.animate_bool_with_time(id.with("visivel"), perto, 0.15);
        if t == 0.0 {
            return;
        }
        let titulo = self.docs.get(self.ativa).map_or_else(|| "Leitor MD".to_owned(), |d| d.titulo());
        let atalho = formatar_atalho(&ctx, &self.cfg.atalho(Acao::ModoFoco));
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

    fn topo(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut acoes: Vec<Acao> = Vec::new();
        let doc = self.docs.get(self.ativa).map(|d| (d.titulo(), trilha(&d.caminho), d.caminho.display().to_string()));
        // Etiquetas ao lado do caminho: codificação (quando não é UTF-8) e modo código-fonte.
        let mut etiquetas: Vec<(&str, String)> = Vec::new();
        if let Some(d) = self.docs.get(self.ativa) {
            if let Some(c) = d.codificacao {
                etiquetas.push((c, "O arquivo não está em UTF-8; foi convertido para exibir".to_owned()));
            }
            if d.fonte {
                let atalho = formatar_atalho(&ctx, &self.cfg.atalho(Acao::VerFonte));
                etiquetas.push(("Markdown", format!("Mostrando o código-fonte ({atalho} volta ao texto)")));
            }
        }
        let cfg = &self.cfg;
        let maximizada = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut botao_maximizar = None;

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
                        if icones::botao_janela(ui, Janela::Fechar, ALTURA_TOPO, false).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let tipo = if maximizada { Janela::Restaurar } else { Janela::Maximizar };
                        let r = icones::botao_janela(ui, tipo, ALTURA_TOPO, sobre_maximizar());
                        if r.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximizada));
                        }
                        botao_maximizar = Some(r.rect);
                        if icones::botao_janela(ui, Janela::Minimizar, ALTURA_TOPO, false).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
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
                                    // separador fino entre o nome e o caminho
                                    let (sep, _) = ui.allocate_exact_size(vec2(1.0, 16.0), Sense::hover());
                                    ui.painter().rect_filled(sep, 0.0, p.borda);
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
                                    if b.clicked() {
                                        ctx.copy_text(completo.clone());
                                        ctx.data_mut(|d| d.insert_temp(id_copia, agora));
                                    }
                                    let r = ui
                                        .add(
                                            egui::Label::new(RichText::new(pasta).color(p.fraco).size(12.5))
                                                .wrap_mode(TextWrapMode::Truncate)
                                                .sense(Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(completo);
                                    if r.clicked() {
                                        ctx.copy_text(completo.clone());
                                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("caminho_copiado"), ctx.input(|i| i.time)));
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

        // No Windows, o botão de maximizar responde como o do sistema (menu do Snap Layouts).
        #[cfg(windows)]
        janela_windows::definir_botao_maximizar(ctx, botao_maximizar);
        let _ = botao_maximizar;
        for a in acoes {
            self.executar(a, ctx);
        }
    }

    /// Lista de abas da barra lateral. A aba arrastada segue o mouse por cima das outras, que
    /// abrem espaço para ela; ao soltar, ela desliza até o lugar. Devolve (origem, destino)
    /// quando uma aba é solta num lugar novo.
    fn lista_de_abas(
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
            if self.anim_abas.get(&id).map_or(true, |v| v.1 == 0.0) {
                self.assentando = None;
            }
        }

        // Desenho: cada aba no lugar mais o deslocamento; a arrastada (ou a que acabou de ser
        // solta) vai numa camada por cima, com sombra.
        let por_cima = arrasto.map(|a| a.origem).or_else(|| self.assentando.and_then(|id| self.indice_do_id(id)));
        let livre = arrasto.is_none();
        for (i, (d, (lugar, resp))) in self.docs.iter().zip(lugares).enumerate() {
            let ativa = i == self.ativa;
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

    fn sidebar(&mut self, ctx: &egui::Context, p: &Paleta) {
        let mut ativar = None;
        let mut fechar = None;
        let mut abrir = false;
        let mut acoes: Vec<Acao> = Vec::new();
        let mut mover = None;
        let mut tema_novo = None;
        let mut abrir_atalhos = false;
        let dica_abrir = format!("Abrir arquivos ({})", formatar_atalho(&ctx, &self.cfg.atalho(Acao::Abrir)));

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

    /// Modo de teste: executa o próximo passo do roteiro e, no fim, tira o print da janela.
    fn seguir_roteiro(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.roteiro.take() else { return };
        let agora = ctx.input(|i| i.time);
        while let Some(passo) = r.proximo(agora) {
            match passo {
                roteiro::Passo::Acao(nome) => match Acao::TODAS.iter().find(|a| format!("{a:?}") == nome) {
                    Some(&a) => self.executar(a, ctx),
                    None => eprintln!("roteiro: ação desconhecida \"{nome}\""),
                },
                roteiro::Passo::Busca(texto) => self.busca.get_or_insert_with(Busca::default).consulta.texto = texto,
                _ => {}
            }
        }
        if r.pedir_captura(agora) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let print = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(imagem) = &print {
            match r.salvar(&imagem) {
                Ok(c) => eprintln!("captura salva em {}", c.display()),
                Err(e) => eprintln!("captura: {e}"),
            }
            if r.sair {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if !r.terminou(agora) || print.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.roteiro = Some(r);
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
        .map(|(a, t)| (formatar_atalho(&ctx, &self.cfg.atalho(a)), t.to_owned()))
        .chain([("Ctrl+Tab".to_owned(), "Abas por uso recente".to_owned())])
        .collect();

        let padrao = self.busca.as_ref().and_then(Busca::regex);
        let secao_atual = padrao.as_ref().and_then(|_| self.ocorrencias.get(self.busca.as_ref()?.atual)).map(|o| o.secao);
        let mut links: Vec<String> = Vec::new();
        let recentes: Vec<PathBuf> = self.cfg.recentes.iter().map(PathBuf::from).filter(|p| p.is_file()).take(6).collect();
        let mut abrir_recente = None;
        let mut area = egui::Rect::NOTHING;
        let tamanho_texto = self.cfg.tamanho_texto;
        let rolar_teclado = std::mem::take(&mut self.rolar_teclado);
        // Link de um título copiado pelo "#" ao lado dele.
        let mut copiar_link: Option<String> = None;

        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.fundo)).show(ctx, |ui| {
            area = ui.max_rect();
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
                        alturas,
                        chave_alturas,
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
                                // As alturas medidas valem enquanto largura, texto, tema e busca não mudam.
                                let chave = format!(
                                    "{largura:.0}|{tamanho_texto}|{}|{}",
                                    ui.visuals().dark_mode,
                                    padrao.as_ref().map_or("", |r| r.as_str())
                                );
                                if *chave_alturas != chave || alturas.len() != analise.secoes.len() {
                                    *chave_alturas = chave;
                                    *alturas = vec![None; analise.secoes.len()];
                                }
                                // Desenha só o que está a até uma tela de distância da parte visível.
                                let visivel = ui.clip_rect().expand2(vec2(0.0, ui.clip_rect().height()));
                                for (i, secao) in analise.secoes.iter().enumerate() {
                                    // Cada seção começa num título: um respiro a mais antes dele
                                    // (mais espaço acima do título que abaixo).
                                    if i > 0 {
                                        ui.add_space(12.0);
                                    }
                                    let y0 = ui.cursor().top();
                                    let longe = alturas[i].is_some_and(|h| y0 > visivel.bottom() || y0 + h < visivel.top());
                                    let medir_de_novo = rolar_para.is_some_and(|(alvo, _)| alvo == i);
                                    if longe && !medir_de_novo {
                                        ui.add_space(alturas[i].unwrap_or_default());
                                    } else {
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
                                        alturas[i] = Some(ui.cursor().top() - y0);
                                    }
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
                                    .add(egui::Label::new(RichText::new(nome).color(p.destaque)).sense(Sense::click()))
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
    fn barra_busca(&mut self, ctx: &egui::Context, p: &Paleta, area: egui::Rect) {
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
                                let texto = RichText::new(rotulo).monospace().size(12.0).color(if *ligada { p.destaque } else { p.fraco });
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
    fn sumario(&mut self, ctx: &egui::Context, p: &Paleta) {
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
            .frame(egui::Frame::new().fill(p.fundo).inner_margin(Margin { left: 10, right: 10, top: 14, bottom: 10 }))
            .show(ctx, |ui| {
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
                egui::ScrollArea::vertical()
                    .min_scrolled_height((ctx.screen_rect().height() - 300.0).clamp(300.0, 640.0))
                    .max_height((ctx.screen_rect().height() - 300.0).clamp(300.0, 640.0))
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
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

    /// Janela "Sobre": ícone, versão, repositório, licença e como atualizar.
    fn janela_sobre(&mut self, ctx: &egui::Context, p: &Paleta) {
        if !self.sobre_aberto {
            return;
        }
        let resp = egui::Modal::new(egui::Id::new("sobre"))
            .backdrop_color(Color32::from_black_alpha(70))
            .frame(egui::Frame::popup(&ctx.style()).fill(p.janela).corner_radius(14.0).inner_margin(24.0))
            .show(ctx, |ui| {
                ui.set_width(360.0);
                let mut fechar = false;
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::from_bytes("bytes://leitor-md.svg", instalador::ICONE_SVG.as_bytes())
                            .fit_to_exact_size(vec2(64.0, 64.0)),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Leitor MD").size(22.0).strong().color(p.texto));
                    ui.label(RichText::new(format!("Versão {}", instalador::VERSAO)).color(p.fraco));
                    ui.add_space(10.0);
                    ui.label(RichText::new("Leitor de Markdown leve e nativo para Windows e Linux.").color(p.texto));
                    ui.add_space(8.0);
                    ui.hyperlink_to(RichText::new("Repositório no GitHub").color(p.destaque), instalador::REPOSITORIO);
                    ui.add_space(10.0);
                    ui.label(RichText::new("Para atualizar, rode no terminal:").size(12.5).color(p.fraco));
                    egui::Frame::new().fill(p.codigo).corner_radius(6.0).inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                        ui.label(RichText::new("leitor_md --atualizar").monospace().color(p.texto));
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new("Licença MIT · © 2026 Mateus Oliveira Dogan").size(12.0).color(p.fraco));
                    ui.add_space(12.0);
                    if ui.add(egui::Button::new("Fechar").min_size(vec2(100.0, 30.0))).clicked() {
                        fechar = true;
                    }
                });
                fechar
            });
        if resp.inner || resp.should_close() {
            self.sobre_aberto = false;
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
        ui.add(egui::Slider::new(&mut self.cfg.tamanho_texto, 10.0..=32.0).step_by(0.5).suffix(" px"));

        titulo(ui, "Largura máxima do texto");
        ui.add(egui::Slider::new(&mut self.cfg.largura_texto, 560.0..=1400.0).step_by(20.0).suffix(" px"));

        ui.add_space(8.0);
        ui.separator();
        titulo(ui, "Editor externo");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.cfg.editor).hint_text("code, notepad, gedit…").desired_width(220.0));
            let atalho = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::AbrirNoEditor));
            ui.label(RichText::new(format!("comando usado por \"Abrir no editor\" ({atalho})")).color(p.fraco).size(12.5));
        });
        titulo(ui, "Sessão");
        ui.checkbox(&mut self.cfg.restaurar_sessao, "Reabrir as abas da última vez ao iniciar");
        let fechar_aba = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::FecharAba));
        ui.checkbox(&mut self.cfg.fechar_com_ultima_aba, format!("{fechar_aba} na última aba fecha o programa"));
        titulo(ui, "Modo foco");
        let foco = formatar_atalho(ui.ctx(), &self.cfg.atalho(Acao::ModoFoco));
        ui.checkbox(&mut self.cfg.foco_tela_cheia, format!("Usar tela cheia no modo foco ({foco})"));
        if !self.cfg.recentes.is_empty() && ui.button("Limpar arquivos recentes").clicked() {
            self.cfg.recentes.clear();
        }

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
                let texto = if gravando { "Pressione as teclas…".to_owned() } else { formatar_atalho(&ctx, &self.cfg.atalho(a)) };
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
                        let dica = format!("Voltar ao padrão ({})", formatar_atalho(&ctx, &a.padrao()));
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
                ("Arrastar uma aba", "Mudar a ordem das abas"),
                ("Enter / Shift+Enter", "Próxima / anterior ocorrência na busca"),
                ("Esc", "Fechar a busca"),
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

/// Front-matter do arquivo, como uma pequena tabela discreta.
fn metadados(ui: &mut Ui, p: &Paleta, pares: &[(String, String)]) {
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
        if let Some(r) = &mut self.roteiro {
            r.injetar(raw);
        }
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
        if self.teste {
            return; // modo de teste: não mexe na configuração nem na sessão de quem usa
        }
        eframe::set_value(storage, CHAVE_CONFIG, &self.cfg);
        eframe::set_value(storage, CHAVE_SESSAO, &self.sessao());
    }

    fn persist_egui_memory(&self) -> bool {
        !self.teste
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.cfg_aplicada.as_ref() != Some(&self.cfg) {
            tema::aplicar(ctx, &self.cfg);
            self.cfg_aplicada = Some(self.cfg.clone());
        }
        self.seguir_roteiro(ctx);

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
        // a sidebar vem antes do topo para ocupar a altura toda da janela
        if self.foco {
            #[cfg(windows)]
            janela_windows::definir_botao_maximizar(ctx, None);
            self.barra_foco(ctx, &p);
        } else {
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
        let pendentes: Vec<PathBuf> = self.abrir_pendentes.borrow_mut().drain(..).collect();
        for c in pendentes {
            self.abrir(c, ctx);
        }
        self.painel_ciclo(ctx, &p);
        self.janela_config(ctx, &p);
        self.janela_sobre(ctx, &p);
        self.mostrar_aviso(ctx, &p);
        borda_da_janela(ctx, &p);
        bordas_redimensionar(ctx);
    }
}

const ALTURA_TOPO: f32 = 46.0;

/// As duas últimas pastas do caminho, para o topo: `leitor_md › exemplos`.
/// Atalho para exibir: `Ctrl+,` e `Alt+←` em vez de `Ctrl+Comma` e `Alt+Left`.
fn formatar_atalho(ctx: &egui::Context, a: &egui::KeyboardShortcut) -> String {
    ctx.format_shortcut(a)
        .split('+')
        .map(|t| match t {
            "Comma" => ",",
            "Period" => ".",
            "Minus" => "-",
            "Equals" => "=",
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            outro => outro,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Tira a extensão `.md`/`.markdown` do nome (sem diferenciar maiúsculas).
fn sem_extensao(nome: &str) -> String {
    for ext in [".markdown", ".md"] {
        if nome.len() > ext.len() && nome.to_lowercase().ends_with(ext) {
            return nome[..nome.len() - ext.len()].to_owned();
        }
    }
    nome.to_owned()
}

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
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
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
fn sobre_maximizar() -> bool {
    #[cfg(windows)]
    return janela_windows::sobre_maximizar();
    #[cfg(not(windows))]
    false
}

/// Ícone da janela e da barra de tarefas, desenhado a partir do SVG do programa.
fn icone_da_janela() -> Option<Arc<egui::IconData>> {
    let svg = instalador::ICONE_SVG.as_bytes();
    let img = egui_extras::image::load_svg_bytes_with_size(svg, Some(egui::SizeHint::Size(128, 128))).ok()?;
    let rgba = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    Some(Arc::new(egui::IconData { rgba, width: img.size[0] as u32, height: img.size[1] as u32 }))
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

    // Modo de teste: não grava a posição da janela de quem usa o leitor.
    let teste = std::env::var_os("LEITOR_ROTEIRO").is_some() || std::env::var_os("LEITOR_CAPTURA").is_some();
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
    let opcoes = eframe::NativeOptions { persist_window: !teste, viewport: janela, ..Default::default() };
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
