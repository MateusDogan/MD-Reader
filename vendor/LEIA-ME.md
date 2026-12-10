# Bibliotecas copiadas (vendor)

Cópias locais do [egui_commonmark](https://github.com/lampsitter/egui_commonmark) 0.20.0
(licença MIT ou Apache-2.0, arquivos `LICENSE-*` em cada pasta), ligadas ao projeto pelo
`[patch.crates-io]` do `Cargo.toml`.

Foram copiadas para ajustar a tipografia e o visual. Cada mudança está marcada com um comentário
`Leitor MD` (`grep -rn "Leitor MD" vendor`):

- margem interna e entrelinha dos blocos de código;
- tabelas com linhas, cabeçalho com fundo e altura mínima das células; tabela larga rola para o lado em vez de alargar a coluna;
- famílias de fonte próprias, entrelinha do texto e dos títulos, escala dos títulos e linha sob H1/H2;
- código inline na mesma linha de base do texto, riscado desenhado à mão;
- marcadores e itens de lista alinhados ao texto.

Ao atualizar o egui_commonmark, copie a versão nova e refaça as mudanças marcadas.
