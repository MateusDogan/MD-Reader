//! Análise do texto Markdown antes de desenhar: front-matter, seções por título
//! (para o sumário, a busca e as âncoras), links internos e destaque da busca.
//!
//! O documento é desenhado seção a seção. Assim sabemos a posição de cada título
//! na tela, o que permite rolar até ele (sumário, `#âncora`, ocorrência da busca).

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq)]
pub struct Titulo {
    pub nivel: u8,
    pub texto: String,
    pub slug: String,
}

/// Um título e onde ele fica: seção e posição relativa (0..1) dentro dela.
#[derive(Clone, Debug)]
pub struct Marco {
    pub titulo: Titulo,
    pub secao: usize,
    pub fracao: f32,
}

#[derive(Clone, Debug)]
pub struct Secao {
    /// Markdown da seção (com as definições de links por referência repetidas no fim).
    pub texto: String,
    /// Quantas linhas a seção tem no arquivo (para estimar a posição de uma ocorrência).
    pub linhas: usize,
    /// Parte do texto original da seção, sem as definições anexadas (usada na busca).
    original: String,
}

#[derive(Clone, Debug, Default)]
pub struct Analise {
    /// Pares `chave: valor` do front-matter YAML, se houver.
    pub metadados: Vec<(String, String)>,
    pub secoes: Vec<Secao>,
    /// Todos os títulos, na ordem, para o sumário e as âncoras.
    pub titulos: Vec<Marco>,
    /// Destinos de links que o leitor trata sozinho: `#âncora` e arquivos `.md` relativos.
    pub links_internos: Vec<String>,
}

/// Uma ocorrência da busca: seção e posição relativa (0..1) dentro dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ocorrencia {
    pub secao: usize,
    pub fracao: f32,
}

fn opcoes() -> Options {
    // As mesmas do egui_commonmark, para os títulos e links baterem com o que é desenhado.
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_DEFINITION_LIST
}

/// Separa o front-matter (`---` … `---` no começo do arquivo) do corpo.
pub fn separar_front_matter(texto: &str) -> (Vec<(String, String)>, &str) {
    let sem_bom = texto.strip_prefix('\u{feff}').unwrap_or(texto);
    let Some(resto) = sem_bom.strip_prefix("---\n").or_else(|| sem_bom.strip_prefix("---\r\n")) else {
        return (Vec::new(), texto);
    };
    let mut pos = 0;
    for linha in resto.split_inclusive('\n') {
        let t = linha.trim_end();
        if t == "---" || t == "..." {
            let yaml = &resto[..pos];
            let corpo = &resto[pos + linha.len()..];
            let pares = yaml
                .lines()
                .filter(|l| !l.trim().is_empty() && !l.starts_with(' ') && !l.starts_with('#'))
                .filter_map(|l| l.split_once(':'))
                .map(|(k, v)| (k.trim().to_owned(), v.trim().trim_matches('"').to_owned()))
                .collect();
            return (pares, corpo);
        }
        pos += linha.len();
    }
    (Vec::new(), texto) // sem o `---` de fechamento: não é front-matter
}

/// Âncora no estilo do GitHub: minúsculas, espaços viram `-`, pontuação sai.
pub fn slug(texto: &str) -> String {
    texto
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn nivel(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Link que o leitor abre por conta própria (âncora ou `.md` relativo)?
pub fn link_interno(destino: &str) -> bool {
    if destino.starts_with('#') {
        return destino.len() > 1;
    }
    if destino.contains("://") || destino.starts_with("mailto:") {
        return false;
    }
    let arquivo = destino.split('#').next().unwrap_or("").to_ascii_lowercase();
    arquivo.ends_with(".md") || arquivo.ends_with(".markdown")
}

/// Definição de link por referência (`[nome]: url`), que precisa valer em todas as seções.
fn definicao_de_referencia(linha: &str) -> bool {
    let t = linha.trim_start();
    linha.len() - t.len() <= 3 && t.starts_with('[') && !t.starts_with("[^") && t.contains("]:")
}

pub fn analisar(texto: &str) -> Analise {
    let (metadados, corpo) = separar_front_matter(texto);

    // Títulos (com a posição no texto) e links.
    let mut titulos: Vec<(usize, Titulo)> = Vec::new();
    let mut links_internos = Vec::new();
    let mut atual: Option<(usize, u8, String)> = None;
    // Notas de rodapé só funcionam se a referência e a definição estão na mesma seção:
    // não cortamos o texto entre a primeira referência e a última definição.
    let mut notas: Option<(usize, usize)> = None;
    let mut estender = |ini: usize, fim: usize| {
        notas = Some(notas.map_or((ini, fim), |(a, b)| (a.min(ini), b.max(fim))));
    };
    for (ev, faixa) in Parser::new_ext(corpo, opcoes()).into_offset_iter() {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => atual = Some((faixa.start, nivel(level), String::new())),
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, _, s)) = &mut atual {
                    s.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((ini, n, s)) = atual.take() {
                    let slug = slug(&s);
                    titulos.push((ini, Titulo { nivel: n, texto: s, slug }));
                }
            }
            Event::FootnoteReference(_) => estender(faixa.start, faixa.end),
            Event::Start(Tag::FootnoteDefinition(_)) => estender(faixa.start, faixa.end),
            Event::Start(Tag::Link { dest_url, .. }) if link_interno(&dest_url) => {
                if !links_internos.iter().any(|l: &String| l == dest_url.as_ref()) {
                    links_internos.push(dest_url.to_string());
                }
            }
            _ => {}
        }
    }

    // Âncoras repetidas ganham sufixo, como no GitHub (`titulo`, `titulo-1`, …).
    let mut vistos: Vec<String> = Vec::new();
    for (_, t) in &mut titulos {
        let base = t.slug.clone();
        let mut n = 0;
        while vistos.contains(&t.slug) {
            n += 1;
            t.slug = format!("{base}-{n}");
        }
        vistos.push(t.slug.clone());
    }

    let referencias: String = corpo.lines().filter(|l| definicao_de_referencia(l)).map(|l| format!("{l}\n")).collect();

    // Cortes: início do texto e o começo de cada título (fora da zona das notas).
    let mut cortes: Vec<usize> = vec![0];
    for (ini, _) in &titulos {
        let nas_notas = notas.is_some_and(|(a, b)| *ini > a && *ini < b);
        if *ini > 0 && !nas_notas {
            cortes.push(*ini);
        }
    }
    let mut secoes: Vec<Secao> = Vec::new();
    let mut inicios: Vec<usize> = Vec::new();
    for (i, ini) in cortes.iter().enumerate() {
        let fim = cortes.get(i + 1).copied().unwrap_or(corpo.len());
        let original = &corpo[*ini..fim];
        if original.trim().is_empty() {
            continue;
        }
        let mut texto = original.to_owned();
        if !referencias.is_empty() {
            texto.push_str("\n\n");
            texto.push_str(&referencias);
        }
        inicios.push(*ini);
        secoes.push(Secao { texto, linhas: original.lines().count().max(1), original: original.to_owned() });
    }

    let marcos = titulos
        .into_iter()
        .filter_map(|(ini, titulo)| {
            let secao = inicios.iter().rposition(|&s| s <= ini)?;
            // Só linhas em branco antes do título: ele está no topo da seção.
            let trecho = &corpo[inicios[secao]..ini];
            let antes = if trecho.trim().is_empty() { 0 } else { trecho.lines().count() };
            let fracao = antes as f32 / secoes[secao].linhas as f32;
            Some(Marco { titulo, secao, fracao })
        })
        .collect();

    Analise { metadados, secoes, titulos: marcos, links_internos }
}

/// O que procurar e como (opções da barra de busca).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Consulta {
    pub texto: String,
    /// Diferenciar maiúsculas de minúsculas.
    pub maiusculas: bool,
    /// Só palavras inteiras.
    pub palavra: bool,
    /// `texto` é uma expressão regular.
    pub regex: bool,
}

impl Consulta {
    /// Expressão que acha as ocorrências. `Ok(None)`: consulta vazia; `Err`: expressão inválida.
    pub fn padrao(&self) -> Result<Option<regex::Regex>, String> {
        if self.texto.is_empty() {
            return Ok(None);
        }
        let mut p = if self.regex { self.texto.clone() } else { regex::escape(&self.texto) };
        if self.palavra {
            p = format!(r"\b(?:{p})\b");
        }
        regex::RegexBuilder::new(&p)
            .case_insensitive(!self.maiusculas)
            .build()
            .map(Some)
            .map_err(|_| "expressão inválida".to_owned())
    }
}

/// Procura o padrão em todas as seções (inclusive dentro de código).
pub fn buscar(secoes: &[Secao], padrao: &regex::Regex) -> Vec<Ocorrencia> {
    let mut achadas = Vec::new();
    for (i, s) in secoes.iter().enumerate() {
        for (n, linha) in s.original.lines().enumerate() {
            let vezes = padrao.find_iter(linha).filter(|m| !m.is_empty()).count();
            for _ in 0..vezes {
                achadas.push(Ocorrencia { secao: i, fracao: n as f32 / s.linhas as f32 });
            }
        }
    }
    achadas
}

/// Trechos da linha que não podem receber marcação: código inline, destino de links,
/// rótulos de referência e notas, HTML e o começo da linha (marcadores de lista, título,
/// citação e tarefa).
fn trechos_protegidos(linha: &str) -> Vec<(usize, usize)> {
    let b = linha.as_bytes();
    let mut p = Vec::new();

    // Marcadores no começo: espaços, `>`, `#`, `-`/`*`/`+`, `1.`/`1)` e `[ ]`/`[x]`.
    let mut i = 0;
    loop {
        let antes = i;
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t' || b[i] == b'>') {
            i += 1;
        }
        let ini = i;
        while i < b.len() && (b[i] == b'#' || b[i].is_ascii_digit()) {
            i += 1;
        }
        if i < b.len() && i > ini && (b[i] == b'.' || b[i] == b')') && b[ini].is_ascii_digit() {
            i += 1;
        }
        if i < b.len() && i == ini && matches!(b[i], b'-' | b'*' | b'+') && b.get(i + 1) == Some(&b' ') {
            i += 1;
        }
        if linha[i..].starts_with("[ ]") || linha[i..].starts_with("[x]") || linha[i..].starts_with("[X]") {
            i += 3;
        }
        if i == antes {
            break;
        }
    }
    if i > 0 {
        p.push((0, i));
    }

    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'`' => {
                // código inline: uma sequência de N crases até a próxima de N crases
                let ini = i;
                while i < b.len() && b[i] == b'`' {
                    i += 1;
                }
                let n = i - ini;
                let mut fim = None;
                let mut j = i;
                while j < b.len() {
                    if b[j] == b'`' {
                        let k = j;
                        while j < b.len() && b[j] == b'`' {
                            j += 1;
                        }
                        if j - k == n {
                            fim = Some(j);
                            break;
                        }
                    } else {
                        j += 1;
                    }
                }
                let fim = fim.unwrap_or(b.len()); // sem fechamento: protege o resto da linha
                p.push((ini, fim));
                i = fim;
            }
            b'<' => {
                // HTML ou link automático: até o `>`
                let fim = linha[i..].find('>').map_or(b.len(), |f| i + f + 1);
                p.push((i, fim));
                i = fim;
            }
            b']' if matches!(b.get(i + 1), Some(b'(') | Some(b'[')) => {
                // destino `](url)` ou rótulo `][ref]`
                let (abre, fecha) = if b[i + 1] == b'(' { (b'(', b')') } else { (b'[', b']') };
                let mut nivel = 0;
                let mut j = i + 1;
                let mut fim = b.len();
                while j < b.len() {
                    if b[j] == abre {
                        nivel += 1;
                    } else if b[j] == fecha {
                        nivel -= 1;
                        if nivel == 0 {
                            fim = j + 1;
                            break;
                        }
                    }
                    j += 1;
                }
                p.push((i, fim));
                i = fim;
            }
            b'[' if b.get(i + 1) == Some(&b'^') => {
                // nota de rodapé `[^1]`
                let fim = linha[i..].find(']').map_or(b.len(), |f| i + f + 1);
                p.push((i, fim));
                i = fim;
            }
            _ => i += 1,
        }
    }
    p
}

/// Marca as ocorrências como `código` para aparecerem destacadas (o fundo do código
/// fica na cor de destaque durante a busca). Só marca o que está em texto comum: dentro de
/// blocos de código, código inline, destinos de links e HTML a ocorrência fica sem marca
/// (é contada e a seção ganha a barra lateral), para não quebrar o Markdown.
pub fn destacar(texto: &str, padrao: &regex::Regex) -> String {
    let mut saida = String::with_capacity(texto.len() + 32);
    let mut em_bloco = false;
    for linha in texto.split_inclusive('\n') {
        let t = linha.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            em_bloco = !em_bloco;
            saida.push_str(linha);
            continue;
        }
        let recuo = linha.len() - t.len();
        // Sem letras nem números: separador de tabela, linha horizontal, sublinhado de título.
        let sem_texto = !linha.chars().any(char::is_alphanumeric);
        if em_bloco || recuo >= 4 || sem_texto || definicao_de_referencia(linha) {
            saida.push_str(linha);
            continue;
        }
        let protegidos = trechos_protegidos(linha);
        let mut ultimo = 0;
        for m in padrao.find_iter(linha) {
            let (ini, fim) = (m.start(), m.end());
            let livre = !m.is_empty()
                && !protegidos.iter().any(|&(a, b)| ini < b && fim > a)
                && !m.as_str().contains(['`', '*', '_', '[', ']', '\\', '~', '|', '<', '>', '\n', '\r'])
                && !linha[..ini].ends_with('\\');
            if !livre {
                continue;
            }
            saida.push_str(&linha[ultimo..ini]);
            saida.push('`');
            saida.push_str(m.as_str());
            saida.push('`');
            ultimo = fim;
        }
        saida.push_str(&linha[ultimo..]);
    }
    saida
}

/// Alertas do GitHub (`> [!NOTE]`, `> [!TIP]`…) com nomes em português e as cores do GitHub
/// para o tema claro ou escuro. Aceita também os nomes em português (`> [!NOTA]`, `> [!DICA]`…).
pub fn alertas(escuro: bool) -> egui_commonmark::AlertBundle {
    use eframe::egui::Color32;
    let cor = |claro: u32, esc: u32| {
        let c = if escuro { esc } else { claro };
        Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    };
    let tipos = [
        (["NOTE", "NOTA"], "Nota", '❕', cor(0x0969DA, 0x4493F8)),
        (["TIP", "DICA"], "Dica", '💡', cor(0x1A7F37, 0x3FB950)),
        (["IMPORTANT", "IMPORTANTE"], "Importante", '💬', cor(0x8250DF, 0xAB7DF8)),
        (["WARNING", "AVISO"], "Atenção", '⚠', cor(0x9A6700, 0xD29922)),
        (["CAUTION", "CUIDADO"], "Cuidado", '🔴', cor(0xCF222E, 0xF85149)),
    ];
    let lista = tipos
        .into_iter()
        .flat_map(|(ids, nome, icone, accent_color)| {
            ids.map(|id| egui_commonmark::Alert {
                accent_color,
                icon: icone,
                identifier: id.to_owned(),
                identifier_rendered: nome.to_owned(),
            })
        })
        .collect();
    egui_commonmark::AlertBundle::from_alerts(lista)
}

/// Decodifica `%20` e afins em links (`meu%20arquivo.md`).
pub fn decodificar_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut saida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                saida.push(v);
                i += 3;
                continue;
            }
        }
        saida.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&saida).into_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn front_matter() {
        let (m, corpo) = separar_front_matter("---\ntitle: \"Oi\"\ntags: [a]\n---\n# T\n");
        assert_eq!(m, vec![("title".into(), "Oi".into()), ("tags".into(), "[a]".into())]);
        assert_eq!(corpo, "# T\n");
        let (m, corpo) = separar_front_matter("---\nsem fim\n");
        assert!(m.is_empty());
        assert_eq!(corpo, "---\nsem fim\n");
    }

    #[test]
    fn secoes_e_titulos() {
        let a = analisar("intro\n\n# Um\ntexto\n```\n# não é título\n```\n## Dois\n# Um\n");
        let t: Vec<_> = a.titulos.iter().map(|m| (m.titulo.slug.as_str(), m.secao)).collect();
        assert_eq!(t, vec![("um", 1), ("dois", 2), ("um-1", 3)]);
        assert_eq!(a.secoes.len(), 4);
        assert!(a.secoes[1].texto.contains("# não é título"));
    }

    #[test]
    fn notas_de_rodape_ficam_na_mesma_secao() {
        let a = analisar("# A\ntexto[^1]\n# B\nmais\n# C\n[^1]: nota\n# D\nfim\n");
        // A, B e C juntas (da referência até a definição); D separada.
        assert_eq!(a.secoes.len(), 2);
        let b = a.titulos.iter().find(|m| m.titulo.slug == "b").unwrap();
        assert_eq!(b.secao, 0);
        assert!(b.fracao > 0.0);
    }

    #[test]
    fn decodifica_url() {
        assert_eq!(decodificar_url("meu%20arq%C3%A3o.md"), "meu arqão.md");
        assert_eq!(decodificar_url("50%"), "50%");
    }

    #[test]
    fn slug_estilo_github() {
        assert_eq!(slug("Olá, Mundo! (v2)"), "olá-mundo-v2");
    }

    #[test]
    fn links_internos() {
        let a = analisar("[a](#um) [b](outro.md#x) [c](https://x.md) [d](img.png)\n");
        assert_eq!(a.links_internos, vec!["#um".to_owned(), "outro.md#x".to_owned()]);
    }

    #[test]
    fn referencias_valem_em_todas_as_secoes() {
        let a = analisar("# A\n[x][r]\n# B\n[r]: https://e.com\n");
        assert!(a.secoes[0].texto.contains("[r]: https://e.com"));
    }

    fn re(texto: &str) -> regex::Regex {
        Consulta { texto: texto.to_owned(), ..Default::default() }.padrao().unwrap().unwrap()
    }

    #[test]
    fn busca_e_destaque() {
        let a = analisar("# Rust\nrust é bom\n# Outro\nnada\n");
        assert_eq!(buscar(&a.secoes, &re("RUST")).len(), 2);
        assert_eq!(destacar("Rust e rust\n", &re("rust")), "`Rust` e `rust`\n");
        assert_eq!(destacar("```\nrust\n```\n", &re("rust")), "```\nrust\n```\n");
    }

    #[test]
    fn destaque_em_linhas_com_codigo_e_links() {
        // texto do link e texto comum são marcados; destino, código e HTML não
        assert_eq!(destacar("ver [rust](rust.md) e rust\n", &re("rust")), "ver [`rust`](rust.md) e `rust`\n");
        assert_eq!(destacar("use `rust` com rust\n", &re("rust")), "use `rust` com `rust`\n");
        assert_eq!(destacar("<b>rust</b> rust\n", &re("rust")), "<b>`rust`</b> `rust`\n");
        assert_eq!(destacar("nota[^rust] rust\n", &re("rust")), "nota[^rust] `rust`\n");
        // marcadores do começo da linha ficam de fora
        assert_eq!(destacar("- [x] item\n", &re("x")), "- [x] item\n");
        assert_eq!(destacar("## Item 2\n", &re("#")), "## Item 2\n");
        // separador de tabela não é tocado
        assert_eq!(destacar("|---|---|\n", &re("-")), "|---|---|\n");
        // ocorrência que cruza a marcação de ênfase não é marcada
        assert_eq!(destacar("**ru**st\n", &re("ru**st")), "**ru**st\n");
    }

    #[test]
    fn opcoes_da_busca() {
        let c = |texto: &str, maiusculas, palavra, regex| Consulta { texto: texto.to_owned(), maiusculas, palavra, regex };
        let n = |c: Consulta, t: &str| c.padrao().unwrap().unwrap().find_iter(t).count();
        assert_eq!(n(c("rust", false, false, false), "Rust rust rustico"), 3);
        assert_eq!(n(c("rust", true, false, false), "Rust rust rustico"), 2);
        assert_eq!(n(c("rust", false, true, false), "Rust rust rustico"), 2);
        assert_eq!(n(c("r.st", false, false, false), "rust r.st"), 1);
        assert_eq!(n(c("r.st", false, false, true), "rust r.st"), 2);
        assert_eq!(n(c("ação", false, true, false), "ação açãox"), 1);
        assert!(c("(", false, false, true).padrao().is_err());
        assert!(matches!(c("", false, false, false).padrao(), Ok(None)));
    }
}
