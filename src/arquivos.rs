//! Achar arquivos Markdown: por nome em todo o PC (usando um indexador que já exista, sem
//! indexar nada por conta própria) e a listagem de uma pasta para a árvore da barra lateral.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
};

pub const EXTENSOES: [&str; 2] = ["md", "markdown"];
const MAX_RESULTADOS: usize = 60;
/// Pastas que nunca entram na árvore nem na busca de reserva.
const IGNORADAS: [&str; 4] = ["node_modules", "target", ".git", "$RECYCLE.BIN"];

pub fn eh_markdown(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSOES.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

// ───────────────────────── busca por nome ─────────────────────────

/// Resultado de uma busca: os arquivos e, se faltar um indexador, um aviso para mostrar.
pub struct Achados {
    pub arquivos: Vec<PathBuf>,
    pub aviso: Option<String>,
}

/// Procura `.md` pelo nome. Usa o Everything (Windows) ou `plocate`/`locate`/`fd` (Linux); sem
/// nenhum deles, procura só dentro de `pasta_reserva`.
pub fn buscar_por_nome(consulta: &str, pasta_reserva: Option<&Path>) -> Achados {
    let palavras: Vec<String> = consulta.split_whitespace().map(str::to_lowercase).collect();
    if palavras.is_empty() {
        return Achados { arquivos: Vec::new(), aviso: None };
    }
    let linhas = if cfg!(windows) { via_everything(&palavras) } else { via_indexador(&palavras) };
    match linhas {
        Some(l) => Achados { arquivos: filtrar(&l, &palavras), aviso: None },
        None => {
            let mut v = Vec::new();
            if let Some(p) = pasta_reserva {
                varrer(p, &palavras, 0, &mut v, &mut 0);
            }
            let aviso = if cfg!(windows) {
                "Para buscar no PC todo, instale o Everything (voidtools.com) com o es.exe. Buscando só nesta pasta."
            } else {
                "Para buscar no PC todo, instale o plocate (sudo apt install plocate). Buscando só nesta pasta."
            };
            Achados { arquivos: ordenar(v, &palavras), aviso: Some(aviso.to_owned()) }
        }
    }
}

fn sem_janela(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn saida(c: &mut Command) -> Option<String> {
    let o = sem_janela(c).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn via_everything(palavras: &[String]) -> Option<String> {
    let candidatos = [
        "es".to_owned(),
        r"C:\Program Files\Everything\es.exe".to_owned(),
        r"C:\Program Files (x86)\Everything\es.exe".to_owned(),
        r"C:\Program Files\Everything 1.5a\es.exe".to_owned(),
    ];
    candidatos.iter().find_map(|exe| {
        saida(Command::new(exe).args(["-n", "2000", "ext:md;markdown"]).args(palavras))
    })
}

fn via_indexador(palavras: &[String]) -> Option<String> {
    for exe in ["plocate", "locate"] {
        let mut todas = String::new();
        let mut achou = false;
        for ext in [".md", ".markdown"] {
            if let Some(s) = saida(Command::new(exe).args(["-i", "-A", "-l", "2000", "--"]).args(palavras).arg(ext)) {
                achou = true;
                todas.push_str(&s);
            }
        }
        if achou {
            return Some(todas);
        }
    }
    let home = std::env::var("HOME").ok()?;
    let regex = palavras.join(".*");
    saida(Command::new("fd").args(["-e", "md", "-e", "markdown", "-i", "-a", "--", &regex, &home]))
}

/// Linhas de caminhos → arquivos Markdown cujo nome tem todas as palavras, melhores primeiro.
pub fn filtrar(linhas: &str, palavras: &[String]) -> Vec<PathBuf> {
    let mut vistos = HashSet::new();
    let v: Vec<PathBuf> = linhas
        .lines()
        .map(|l| PathBuf::from(l.trim()))
        .filter(|p| eh_markdown(p) && nome_tem(p, palavras) && vistos.insert(p.clone()))
        .collect();
    ordenar(v, palavras)
}

fn nome_tem(p: &Path, palavras: &[String]) -> bool {
    let nome = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    palavras.iter().all(|w| nome.contains(w.as_str()))
}

/// Nome que começa pela primeira palavra primeiro; depois o caminho mais curto; só os que existem.
fn ordenar(mut v: Vec<PathBuf>, palavras: &[String]) -> Vec<PathBuf> {
    let comeca = |p: &PathBuf| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        palavras.first().is_some_and(|w| n.starts_with(w.as_str()))
    };
    v.sort_by_key(|p| (!comeca(p), p.as_os_str().len()));
    v.into_iter().filter(|p| p.is_file()).take(MAX_RESULTADOS).collect()
}

/// Busca de reserva: anda pelas pastas (com limite de profundidade e de entradas).
fn varrer(dir: &Path, palavras: &[String], nivel: usize, saida: &mut Vec<PathBuf>, visitados: &mut usize) {
    if nivel > 6 || *visitados > 20_000 {
        return;
    }
    let Ok(lista) = std::fs::read_dir(dir) else { return };
    for e in lista.flatten() {
        *visitados += 1;
        let p = e.path();
        let nome = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !nome.starts_with('.') && !IGNORADAS.contains(&nome.as_str()) {
                varrer(&p, palavras, nivel + 1, saida, visitados);
            }
        } else if eh_markdown(&p) && nome_tem(&p, palavras) {
            saida.push(p);
        }
    }
}

// ───────────────────────── árvore da pasta ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Entrada {
    pub nome: String,
    pub caminho: PathBuf,
    pub pasta: bool,
}

/// Conteúdo de uma pasta para a árvore: pastas (só as que têm Markdown dentro) e arquivos
/// `.md`/`.markdown`, em ordem alfabética, pastas primeiro. Ocultos não aparecem.
pub fn listar(dir: &Path) -> Vec<Entrada> {
    let Ok(lista) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<Entrada> = lista
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().into_owned();
            if nome.starts_with('.') || IGNORADAS.contains(&nome.as_str()) {
                return None;
            }
            let caminho = e.path();
            let pasta = caminho.is_dir();
            let vale = if pasta { tem_markdown(&caminho, 0, &mut 0) } else { eh_markdown(&caminho) };
            vale.then_some(Entrada { nome, caminho, pasta })
        })
        .collect();
    v.sort_by(|a, b| b.pasta.cmp(&a.pasta).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    v
}

/// Há algum Markdown na pasta ou até 3 níveis abaixo? (com limite de entradas olhadas)
fn tem_markdown(dir: &Path, nivel: usize, visitados: &mut usize) -> bool {
    if nivel > 3 || *visitados > 2_000 {
        return false;
    }
    let Ok(lista) = std::fs::read_dir(dir) else { return false };
    let mut subpastas = Vec::new();
    for e in lista.flatten() {
        *visitados += 1;
        let p = e.path();
        let nome = e.file_name().to_string_lossy().into_owned();
        if nome.starts_with('.') || IGNORADAS.contains(&nome.as_str()) {
            continue;
        }
        if p.is_dir() {
            subpastas.push(p);
        } else if eh_markdown(&p) {
            return true;
        }
    }
    subpastas.iter().any(|p| tem_markdown(p, nivel + 1, visitados))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pal(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn extensoes() {
        assert!(eh_markdown(Path::new("a/B.MD")));
        assert!(eh_markdown(Path::new("a/b.markdown")));
        assert!(!eh_markdown(Path::new("a/b.mdx")));
        assert!(!eh_markdown(Path::new("a/b.txt")));
    }

    #[test]
    fn nome_precisa_ter_todas_as_palavras() {
        let p = Path::new("/x/Meu Relatorio Final.md");
        assert!(nome_tem(p, &pal("relat final")));
        assert!(!nome_tem(p, &pal("relat inicial")));
        // só o nome conta, não as pastas
        assert!(!nome_tem(Path::new("/relatorio/leia.md"), &pal("relatorio")));
    }

    #[test]
    fn listar_so_pastas_com_markdown() {
        let base = std::env::temp_dir().join(format!("leitor-arvore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("com/fundo")).unwrap();
        std::fs::create_dir_all(base.join("sem")).unwrap();
        std::fs::create_dir_all(base.join(".oculta")).unwrap();
        std::fs::write(base.join("com/fundo/n.md"), "x").unwrap();
        std::fs::write(base.join("sem/a.txt"), "x").unwrap();
        std::fs::write(base.join(".oculta/o.md"), "x").unwrap();
        std::fs::write(base.join("b.md"), "x").unwrap();
        std::fs::write(base.join("a.markdown"), "x").unwrap();
        std::fs::write(base.join("c.txt"), "x").unwrap();
        let nomes: Vec<(String, bool)> = listar(&base).into_iter().map(|e| (e.nome, e.pasta)).collect();
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(
            nomes,
            vec![("com".into(), true), ("a.markdown".into(), false), ("b.md".into(), false)]
        );
    }

    #[test]
    fn ordenar_prefere_nome_que_comeca_pela_palavra() {
        let base = std::env::temp_dir().join(format!("leitor-ordem-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let (a, b) = (base.join("zz-guia.md"), base.join("guia.md"));
        std::fs::write(&a, "x").unwrap();
        std::fs::write(&b, "x").unwrap();
        let linhas = format!("{}\n{}\n{}\n", a.display(), b.display(), a.display());
        let r = filtrar(&linhas, &pal("guia"));
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(r, vec![b, a]); // sem repetir, o que começa por "guia" primeiro
    }
}
