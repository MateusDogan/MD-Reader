//! Temas de destaque de código (.tmTheme) gerados com as cores da paleta, para o
//! bloco de código combinar com o resto (os temas do syntect pintam um fundo azulado).

pub const CLARO: &str = "leitor-claro";
pub const ESCURO: &str = "leitor-escuro";

struct Cores {
    fundo: &'static str,
    texto: &'static str,
    comentario: &'static str,
    palavra: &'static str,
    string: &'static str,
    numero: &'static str,
    funcao: &'static str,
    tipo: &'static str,
    selecao: &'static str,
}

const C_CLARO: Cores = Cores {
    fundo: "#F0EEE6",
    texto: "#2B2A27",
    comentario: "#8C8A82",
    palavra: "#B0543A",
    string: "#557A2A",
    numero: "#A0661A",
    funcao: "#2F6A96",
    tipo: "#87509C",
    selecao: "#E2DCCB",
};

const C_ESCURO: Cores = Cores {
    fundo: "#1A1A19",
    texto: "#E6E3DA",
    comentario: "#7F7C73",
    palavra: "#E0886A",
    string: "#A7C080",
    numero: "#DDB06A",
    funcao: "#8DB3D6",
    tipo: "#C9A2D8",
    selecao: "#3A3936",
};

fn regra(escopo: &str, cor: &str) -> String {
    format!(
        "<dict><key>scope</key><string>{escopo}</string><key>settings</key><dict><key>foreground</key><string>{cor}</string></dict></dict>"
    )
}

fn gerar(nome: &str, c: &Cores) -> String {
    let regras = [
        regra("comment, punctuation.definition.comment", c.comentario),
        regra("keyword, storage, keyword.operator.word", c.palavra),
        regra("string, punctuation.definition.string", c.string),
        regra("constant.numeric, constant.language, constant.character", c.numero),
        regra("entity.name.function, support.function, support.macro", c.funcao),
        regra("entity.name.type, entity.name.class, support.type, support.class, storage.type", c.tipo),
        regra("entity.name.tag", c.palavra),
        regra("entity.other.attribute-name, variable.parameter", c.numero),
    ]
    .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>name</key><string>{nome}</string>
<key>settings</key><array>
<dict><key>settings</key><dict>
<key>background</key><string>{}</string>
<key>foreground</key><string>{}</string>
<key>selection</key><string>{}</string>
</dict></dict>
{regras}
</array></dict></plist>"#,
        c.fundo, c.texto, c.selecao
    )
}

/// Registra os dois temas no cache do documento.
pub fn registrar(cache: &mut egui_commonmark::CommonMarkCache) {
    let _ = cache.add_syntax_theme_from_bytes(CLARO, gerar(CLARO, &C_CLARO).as_bytes());
    let _ = cache.add_syntax_theme_from_bytes(ESCURO, gerar(ESCURO, &C_ESCURO).as_bytes());
}

/// O egui_commonmark procura a sintaxe pela *extensão* (`rs`), mas os arquivos usam o
/// nome da linguagem (```` ```rust ````). Troca os nomes comuns pela extensão.
pub fn normalizar_cercas(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for linha in texto.split_inclusive('\n') {
        let recuo = linha.len() - linha.trim_start().len();
        let resto = &linha[recuo..];
        let cerca = ["```", "~~~"].into_iter().find(|c| resto.starts_with(c));
        if let Some(c) = cerca {
            let info = resto[c.len()..].trim_end();
            let nome = info.split_whitespace().next().unwrap_or("");
            let ext = match nome.to_ascii_lowercase().as_str() {
                "rust" => "rs",
                "python" | "python3" => "py",
                "javascript" | "jsx" | "node" => "js",
                "typescript" | "tsx" => "ts",
                "bash" | "shell" | "zsh" | "console" => "sh",
                "powershell" | "pwsh" | "ps" => "ps1",
                "markdown" => "md",
                "c++" => "cpp",
                "csharp" | "c#" => "cs",
                "ruby" => "rb",
                "golang" => "go",
                "kotlin" => "kt",
                "yml" => "yaml",
                "text" | "plaintext" => "txt",
                _ => "",
            };
            if !ext.is_empty() {
                let fim = &linha[recuo + c.len() + nome.len()..];
                saida.push_str(&linha[..recuo + c.len()]);
                saida.push_str(ext);
                saida.push_str(fim);
                continue;
            }
        }
        saida.push_str(linha);
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::normalizar_cercas;

    #[test]
    fn troca_nome_pela_extensao() {
        assert_eq!(normalizar_cercas("a\n```rust\nfn x(){}\n```\n"), "a\n```rs\nfn x(){}\n```\n");
        assert_eq!(normalizar_cercas("  ~~~Python title\n"), "  ~~~py title\n");
        assert_eq!(normalizar_cercas("```js\n```\n"), "```js\n```\n");
        assert_eq!(normalizar_cercas("texto rust\n"), "texto rust\n");
    }
}
