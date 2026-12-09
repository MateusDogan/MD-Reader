# Contexto do projeto: MD Reader (Leitor MD)

Este arquivo guarda o contexto e as decisões do projeto, para continuar o trabalho
numa conversa nova. O usuário escreve em português; responda em português.

## Objetivo

Leitor de Markdown **leve**, nativo e multiplataforma: Windows 11 (máquina principal)
e Debian (máquina pessoal). Requisito explícito: **sem Tauri, sem Electron, sem webview**
(no Linux o webview puxaria o WebKitGTK, que é pesado).

## Stack

- `eframe`/`egui` 0.31: GUI com renderização própria (OpenGL via glow).
- `egui_commonmark` 0.20 com a feature `better_syntax_highlighting`: renderiza Markdown
  (usa o `pulldown-cmark`) e destaca código com o `syntect`. A versão precisa casar com a do egui.
- `notify` 8: recarrega o arquivo quando ele é salvo.
- `rfd` 0.15: diálogo nativo para abrir arquivos.
- `windows-sys` 0.59 (só no Windows): `AllowSetForegroundWindow`, para a instância única.

## Estrutura

- `src/main.rs`: app, documentos (abas), atalhos, interface.
- `src/recentes.rs`: ordem de uso recente das abas (MRU) e estado do ciclo do Ctrl+Tab, com testes unitários.
- `src/instancia.rs`: instância única por TCP em `127.0.0.1:47813`. Protocolo:
  `"LEITORMD 1\n"` + um caminho por linha, e a resposta `"OK\n"`.
- `atualizar.ps1`: compila em release, fecha o leitor aberto, copia para
  `%LOCALAPPDATA%\Programs\LeitorMD\leitor_md.exe` e chama o `registrar.ps1`. Use `-SemBuild` para só copiar.
- `registrar.ps1`: registra no HKCU (sem admin) o ProgID `LeitorMD.md`, `Applications\leitor_md.exe`,
  Capabilities e RegisteredApplications, `OpenWithProgids` e a lista `OpenWithList` do Explorer.
- `exemplos/`: arquivos `.md` para testes.

## Decisões e o que foi aprendido

- **Toolchain no Windows**: `stable-x86_64-pc-windows-gnu` + WinLibs (MinGW, via winget),
  porque o MSVC exigiria o Visual Studio Build Tools. O MinGW já está no PATH do usuário.
- **Scripts .ps1 precisam ser salvos em UTF-8 com BOM** (o PowerShell 5.1 lê acentos errado sem o BOM).
- **App padrão no Windows 11**: escrever o valor padrão de `HKCU\Software\Classes\.md` NÃO basta.
  O Explorer usa o `UserChoice`, que é protegido por hash e só pode ser definido pela interface do Windows.
  Não tente forjar esse hash. O usuário definiu o Leitor MD como padrão em Configurações → Aplicativos padrão.
- **Ctrl+Tab**: o egui usa o Tab para mover o foco entre widgets, então sem cuidado o Tab
  "vazava" e movia o foco junto com o ciclo das abas. A solução é `eframe::App::raw_input_hook`:
  ele tira os eventos de Ctrl+Tab de `RawInput.events` antes do egui processar a entrada e os
  guarda em `ctrl_tab_pendentes`. Não use `consume_shortcut` para o Tab, porque nesse ponto o
  foco já se moveu.
- **Ordem de uso recente (MRU)**: copiada do `browser-ctrlTab.js` do Firefox
  (`browser/components/tabbrowser/content/` no gecko-dev):
  - um array `_recentlyUsedTabs`. Ao selecionar uma aba, ela vai para a frente (`attachTab(tab, 0)`);
    ao fechar, sai da lista (`detachTab`);
  - o primeiro Ctrl+Tab destaca a posição 1 (`_selectedIndex = 1`), e cada Tab seguinte avança no painel;
  - a seleção só é confirmada ao soltar o Ctrl (`keyup` de `DOM_VK_CONTROL` chama `pick()`).
    A lista não muda durante o ciclo, por isso o Ctrl+Tab rápido alterna entre as duas últimas abas;
  - o painel só aparece depois de 200 ms; Ctrl+W com o painel aberto fecha a aba destacada.
  - Estrutura escolhida: `Vec<u64>` de ids (e não lista ligada). Com dezenas de abas, o O(n)
    de um vetor contíguo é mais rápido na prática e evita `unsafe` ou `Rc<RefCell>`.
  - Diferença em relação ao Firefox: Ctrl+Shift+Tab (sem ciclo em andamento) começa pela aba mais antiga.
    No Firefox ele abre a lista de todas as abas (bug 1384251, WONTFIX).
  - Ao fechar a aba ativa, o leitor vai para a aba usada mais recentemente.
- **Ids estáveis**: cada `Documento` tem um `id: u64`, porque o índice no `Vec` muda quando abas fecham.
- **Testes de interface**: NÃO use `SendKeys`/`AppActivate` para simular teclas. Isso roubou o foco
  enquanto o usuário digitava. Para testar sem teclado, use `explorer.exe arquivo.md` e leia o
  título da janela (`MainWindowTitle`, que mostra a aba ativa).

## Estado atual

Pronto e verificado:
- Compila no Windows sem avisos, e o `cargo test` passa (6 testes em `recentes`).
- Abas, Ctrl+W, Ctrl+1…9, Ctrl+D e instância única (4 aberturas pelo Explorer ficaram em 1 processo).
- Associação de `.md` no Windows funcionando, definida pelo usuário.

A verificar:
- O Ctrl+Tab MRU foi confirmado pelo usuário. Falta confirmar que o Tab não move mais o foco junto,
  além de Ctrl+Shift+Tab, Ctrl+PageUp/PageDown, Ctrl+O e F5.
- Se a janela vem para a frente quando recebe um arquivo de outra execução.
- Compilar e testar no Debian. Falta também a associação de arquivos lá (`.desktop` + `xdg-mime`).

Ideias para o futuro:
- Fechar a última aba com Ctrl+W poderia fechar o programa (hoje volta para a tela inicial).
- Lembrar as abas abertas entre sessões.
- Busca dentro do documento (Ctrl+F).
