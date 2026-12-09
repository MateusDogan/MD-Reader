use super::*;

/// Um arquivo aberto numa aba.
pub(crate) struct Documento {
    /// Id estável (o índice no Vec muda quando abas fecham).
    pub(crate) id: u64,
    pub(crate) caminho: PathBuf,
    pub(crate) texto: String,
    /// Codificação do arquivo quando não é UTF-8 (mostrada no topo).
    pub(crate) codificacao: Option<&'static str>,
    pub(crate) cache: CommonMarkCache,
    /// Seções, títulos, links e front-matter do texto.
    pub(crate) analise: Analise,
    /// Prefixo das imagens com caminho relativo (`file://<pasta>/`).
    pub(crate) esquema_imagens: String,
    /// Posição de rolagem atual (salva na sessão).
    pub(crate) rolagem: f32,
    /// Rolagem a aplicar no próximo quadro (ao restaurar a sessão).
    pub(crate) restaurar: Option<f32>,
    /// Topo de cada seção, relativo ao início do documento (do último quadro desenhado).
    pub(crate) secoes_y: Vec<f32>,
    /// Fim do último trecho desenhado (para a altura da última seção).
    pub(crate) altura_total: f32,
    /// Altura de cada seção da última vez que foi desenhada. Seções longe da tela não são
    /// desenhadas: viram um espaço desta altura (documentos grandes, #22).
    pub(crate) alturas: Vec<Option<f32>>,
    /// Largura, tamanho do texto, tema e busca com que as alturas foram medidas.
    pub(crate) chave_alturas: String,
    /// Rolar até esta seção (e fração dela) no próximo quadro.
    pub(crate) rolar_para: Option<(usize, f32)>,
    /// Mostrando o Markdown cru (Ctrl+U) em vez do texto renderizado.
    pub(crate) fonte: bool,
    /// Mantido vivo enquanto a aba existir; ao ser descartado, para de observar.
    pub(crate) _watcher: Option<RecommendedWatcher>,
    pub(crate) eventos: Option<Receiver<()>>,
}

impl Documento {
    pub(crate) fn abrir(id: u64, caminho: PathBuf, ctx: &egui::Context) -> Self {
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
    pub(crate) fn analisar(&mut self) {
        self.analise = markdown::analisar(&self.texto);
        self.alturas.clear();
        for l in &self.analise.links_internos {
            if self.cache.get_link_hook(l).is_none() {
                self.cache.add_link_hook(l.clone());
            }
        }
    }

    /// Seção e posição do título que tem esta âncora.
    pub(crate) fn secao_da_ancora(&self, ancora: &str) -> Option<(usize, f32)> {
        let a = markdown::slug(&markdown::decodificar_url(ancora));
        self.analise.titulos.iter().find(|m| m.titulo.slug == a).map(|m| (m.secao, m.fracao))
    }

    /// Posição (relativa ao início do documento) de uma seção e fração dela.
    pub(crate) fn posicao(&self, secao: usize, fracao: f32) -> Option<f32> {
        let y0 = *self.secoes_y.get(secao)?;
        let y1 = self.secoes_y.get(secao + 1).copied().unwrap_or(self.altura_total);
        Some(y0 + (y1 - y0) * fracao)
    }

    /// Nome para mostrar: o arquivo sem `.md`/`.markdown` (todos os arquivos daqui são Markdown).
    pub(crate) fn titulo(&self) -> String {
        match self.caminho.file_name() {
            Some(n) => sem_extensao(&n.to_string_lossy()),
            None => self.caminho.display().to_string(),
        }
    }

    /// Nome completo do arquivo, como está no disco (para os links `arquivo.md#titulo`).
    pub(crate) fn nome_arquivo(&self) -> String {
        self.caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }


    pub(crate) fn nome_da_pasta(&self) -> String {
        self.caminho
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub(crate) fn recarregar(&mut self) {
        (self.texto, self.codificacao) = ler(&self.caminho);
        self.analisar();
    }

    /// Recarrega se o arquivo mudou no disco. Devolve se recarregou.
    pub(crate) fn verificar_mudancas(&mut self) -> bool {
        let mudou = self.eventos.as_ref().is_some_and(|rx| rx.try_iter().count() > 0);
        if mudou {
            self.recarregar();
        }
        mudou
    }
}

/// Lê o arquivo (em UTF-8, UTF-16 ou Windows-1252) e devolve o texto e a codificação,
/// quando não é UTF-8.
pub(crate) fn ler(p: &Path) -> (String, Option<&'static str>) {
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
pub(crate) fn observar(p: &Path, ctx: &egui::Context) -> (Option<RecommendedWatcher>, Option<Receiver<()>>) {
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
pub(crate) fn normalizar(p: PathBuf) -> PathBuf {
    fs::canonicalize(&p).map(limpar_prefixo).unwrap_or(p)
}

/// No Windows, canonicalize devolve `\\?\C:\...`; tira o prefixo para exibir bonito.
pub(crate) fn limpar_prefixo(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(r) if !r.starts_with("UNC\\") => PathBuf::from(r),
        _ => p,
    }
}

/// Tira a extensão `.md`/`.markdown` do nome (sem diferenciar maiúsculas).
pub(crate) fn sem_extensao(nome: &str) -> String {
    for ext in [".markdown", ".md"] {
        if nome.len() > ext.len() && nome.to_lowercase().ends_with(ext) {
            return nome[..nome.len() - ext.len()].to_owned();
        }
    }
    nome.to_owned()
}

pub(crate) fn trilha(p: &Path) -> String {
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
