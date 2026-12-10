<p align="center">
  <img src="assets/leitor-md.svg" alt="" width="80">
</p>

<h1 align="center">Leitor MD</h1>

<p align="center">
  Leitor de Markdown leve e nativo para Windows e Linux, feito em Rust com <a href="https://github.com/emilk/egui">egui</a>.<br>
  Sem Electron, sem Tauri, sem webview.
</p>

<p align="center">
  <img src="assets/tela.png" alt="Leitor MD no tema escuro, com a barra de abas e o sumário abertos" width="900">
</p>

## Instalar

Com o [Rust](https://rustup.rs) instalado:

```bash
git clone https://github.com/MateusDogan/MD-Reader.git
cd MD-Reader
cargo instalar
```

Instala na pasta do usuário, sem administrador, e associa os arquivos `.md`. No Windows 11,
escolha o Leitor MD como app padrão em Configurações → Aplicativos padrão.

| Comando | O que faz |
|---|---|
| `leitor_md --atualizar` | Baixa o código novo (`git pull`), compila e instala |
| `leitor_md --desinstalar` | Remove tudo: programa, associações e configuração |
| `leitor_md --versao` / `--ajuda` | Versão / comandos |

## Recursos

- Markdown do GitHub: tabelas, tarefas, notas de rodapé, alertas, imagens e código com cores.
- Abas, sessão restaurada, recentes, instância única e recarga automática ao salvar.
- `Ctrl+Tab` por uso recente, como no Firefox.
- Busca (`Ctrl+F`), sumário (`Ctrl+Shift+O`), zoom do texto e modo foco (`F11`).
- Links entre arquivos e para títulos; abrir no editor externo (`Ctrl+E`).
- Tema claro ou escuro, cor de destaque e atalhos configuráveis (`Ctrl+,`).

<details>
<summary>Atalhos</summary>

| Atalho | Ação |
|---|---|
| `Ctrl+O` / `Ctrl+W` | Abrir / fechar aba |
| `Ctrl+Tab` / `Ctrl+1…9` | Trocar de aba |
| `Alt+←` / `Alt+→` | Voltar / avançar |
| `Ctrl+F` / `Ctrl+Shift+O` | Buscar / sumário |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Tamanho do texto |
| `Ctrl+B` / `F11` | Barra lateral / modo foco |
| `Ctrl+U` / `Ctrl+E` | Markdown cru / abrir no editor |
| `F5` / `F1` / `Ctrl+,` | Recarregar / Sobre / configurações |

Os atalhos podem ser trocados em Configurações → Atalhos.

</details>

## Desenvolvimento

```bash
cargo run -- README.md   # rodar sem instalar
cargo test               # testes
```

No Windows o projeto usa a toolchain `stable-x86_64-pc-windows-gnu` com o WinLibs (MinGW); a
MSVC também funciona. No Debian basta `build-essential` e `pkg-config`. A cópia ajustada do
egui_commonmark em `vendor/` está explicada no [LEIA-ME](vendor/LEIA-ME.md).

## Pendências

1. Buscar arquivos por nome.
2. Árvore de pastas ou agrupamento das abas na barra lateral.
3. Recarregar mostrando a diferença.
4. Editor: editar, salvar, criar e "salvar como".
5. Instalador e atualizador melhores (Windows e Debian).
6. Leitor duplo: dois documentos lado a lado.

## Licença

[MIT](LICENSE) © 2026 Mateus Oliveira Dogan. As bibliotecas em `vendor/` mantêm as licenças delas.
