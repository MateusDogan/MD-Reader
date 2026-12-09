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

- `src/main.rs`: app, documentos (abas), atalhos e interface (topo, sidebar, conteúdo,
  painel do Ctrl+Tab e janela de configurações em `egui::Modal`).
- `src/config.rs`: `Config` (tema, cor de destaque, tamanho/largura do texto, sidebar, atalhos) e
  `Acao` (ações com atalho configurável e seus padrões). Só os atalhos alterados ficam salvos.
- `src/markdown.rs`: análise do texto com o `pulldown-cmark` (mesma versão do egui_commonmark):
  front-matter, seções cortadas nos títulos, lista de títulos (`Marco`), links internos, busca e
  destaque. O documento é **desenhado seção a seção** para saber a posição de cada título na tela
  (sumário, âncoras, ocorrências da busca). Entre uma referência de nota de rodapé e a última
  definição o texto não é cortado (as notas só funcionam dentro do mesmo trecho). Definições de
  link por referência são repetidas no fim de cada seção.
- `src/sintaxe.rs`: temas .tmTheme gerados com as cores da paleta; troca ` ```rust ` por ` ```rs `
  (o egui_commonmark procura a sintaxe pela extensão).
- `vendor/egui_commonmark` e `vendor/egui_commonmark_backend`: cópias locais da 0.20.0, ligadas por
  `[patch.crates-io]` no Cargo.toml. Mudanças marcadas com "Leitor MD": margem interna dos blocos
  de código (o fundo é pintado em `response.rect + margem`, porque a resposta do TextEdit cobre só
  o texto) e tabela com linhas entre colunas/linhas, cabeçalho com fundo e células com altura mínima
  de uma linha de texto. Ao atualizar o egui_commonmark, refazer essas mudanças.
- `src/historico.rs`: histórico de abas para Voltar/Avançar (como num navegador).
- `src/tema.rs`: paletas clara/escura em tons quentes (inspiradas no app do Claude), estilo do
  egui e fontes do sistema (Segoe UI/Cascadia no Windows; Inter/Noto/DejaVu no Linux).
- `src/icones.rs`: ícones desenhados com linhas pelo `Painter` (menu, sidebar, setas, recarregar,
  engrenagem…), seguindo um print de referência do usuário.
- `src/recentes.rs`: ordem de uso recente das abas (MRU) e estado do ciclo do Ctrl+Tab, com testes unitários.
- `src/instancia.rs`: instância única por TCP em `127.0.0.1:47813`. Protocolo:
  `"LEITORMD 1\n"` + um caminho por linha, e a resposta `"OK\n"`.
- `atualizar.ps1`: compila em release, fecha o leitor aberto, copia para
  `%LOCALAPPDATA%\Programs\LeitorMD\leitor_md.exe` e chama o `registrar.ps1`. Use `-SemBuild` para só copiar.
- `registrar.ps1`: registra no HKCU (sem admin) o ProgID `LeitorMD.md`, `Applications\leitor_md.exe`,
  Capabilities e RegisteredApplications, `OpenWithProgids` e a lista `OpenWithList` do Explorer.
- `exemplos/`: arquivos `.md` para testes.

## Decisões e o que foi aprendido

- **Configuração persistida** pelo eframe (feature `persistence`) na chave `"config"` em
  `%APPDATA%\Leitor MD\data\app.ron` (no Linux, `~/.local/share/leitor_md/`). Se editar esse
  arquivo à mão no Windows, grave **sem BOM**: com BOM o RON não é lido e tudo volta ao padrão.
- **Captura de tela para conferir a interface** sem tocar no teclado: `PrintWindow(hwnd, hdc, 2)`
  (PW_RENDERFULLCONTENT) via PowerShell + System.Drawing funciona com a janela OpenGL do egui.
- **Gravação de atalhos**: enquanto grava, `capturar_atalho` pega a próxima tecla e limpa os eventos
  do quadro, para a tecla não disparar ações. Ctrl vira `command` (`normalizar_modificadores`), para
  casar com `Modifiers::COMMAND`. Os atalhos são testados dos com mais modificadores para os com menos.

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

- **Busca**: as ocorrências são marcadas como `código` (o fundo do código fica na cor de destaque
  durante a busca). Linhas com código inline, links ou HTML não são marcadas, para não quebrar o
  Markdown; a seção da ocorrência atual ganha uma barra na lateral e a tela rola até ela.
- **Links internos** usam os *link hooks* do egui_commonmark. Ele zera os hooks a cada `show`,
  por isso o clique é lido logo depois de cada seção.
- **Imagens**: `default_implicit_uri_scheme` recebe `file:///<pasta do arquivo>/`, e as features
  `load-images` + `svg` instalam os carregadores (o SVG não desenha texto, pois não carrega fontes).
- **Código inline desalinhado**: o egui centraliza fontes diferentes na mesma linha
  (`override_text_valign = Center`), e a Cascadia Mono tem proporções diferentes da Segoe UI, então o
  código ficava ~1,5 px acima da linha de base. Corrigido com `FontTweak { baseline_offset_factor: 0.11 }`
  na fonte mono (medido por captura com recorte ampliado). O fundo do código inline é um tom só um
  pouco acima do fundo da página (antes era quase preto).
- **Interface**: o topo tem só nome/caminho do arquivo e os botões da janela. Ações ficam no menu ☰
  (abrir, recentes, recarregar, editor, busca, vista) e na engrenagem do pé da barra lateral
  (configurações, atalhos, tema, tamanho do texto, sumário, barra lateral).
- **Sessão** salva na chave `"sessao"` do `app.ron` (caminhos e rolagem). A rolagem do egui
  também é persistida por `id_salt` (o caminho do arquivo).
- **Zoom**: `zoom_with_keyboard` do egui desligado; Ctrl+= / Ctrl+- mudam só o `tamanho_texto`.
- **Abrir no editor (Windows)**: `cmd /C ""editor" "arquivo""` com `CREATE_NO_WINDOW`, para achar
  também scripts como `code.cmd`.
- **Issues** no GitHub com rótulos P1–P4 (backlog). O `gh` não está instalado; as issues foram
  criadas pela API com a credencial do git.

## Estado atual

Pronto e verificado:
- Compila no Windows sem avisos, e o `cargo test` passa (6 testes em `recentes`).
- Abas, Ctrl+W, Ctrl+1…9, Ctrl+D e instância única (4 aberturas pelo Explorer ficaram em 1 processo).
- Associação de `.md` no Windows funcionando, definida pelo usuário.

Interface nova (2026-12-09): verificada por captura de tela nos temas claro e escuro (sidebar,
topo, conteúdo); configuração salva e lida entre sessões. 14 testes passam.

P2 e P3 (2026-12-09): busca, sumário, zoom, links relativos, sessão, recentes, abrir no editor,
imagens, tarefas/front-matter e reordenar abas. 24 testes passam. Conferido por captura: sumário,
front-matter, imagem SVG, tarefas, código, sessão restaurada. Não visto na tela: busca (precisa de
teclado), clique em links, arrastar abas, zoom, Ctrl+E.
Pendente do P3: issue "Tipografia avançada" (vendorizar o egui_commonmark).

A verificar:
- Janela de configurações (nunca vista na tela), gravação de atalhos, menu ☰, Voltar/Avançar (só atalho Alt+←/→).
- Janela sem decoração (barra própria): arrastar, clique duplo, redimensionar pelas bordas, minimizar/maximizar.
- O Ctrl+Tab MRU foi confirmado pelo usuário. Falta confirmar que o Tab não move mais o foco junto,
  além de Ctrl+Shift+Tab, Ctrl+PageUp/PageDown, Ctrl+O e F5.
- Se a janela vem para a frente quando recebe um arquivo de outra execução.
- Compilar e testar no Debian. Falta também a associação de arquivos lá (`.desktop` + `xdg-mime`).

Ideias para o futuro:
- Fechar a última aba com Ctrl+W poderia fechar o programa (hoje volta para a tela inicial).
- Lembrar as abas abertas entre sessões.
- Busca dentro do documento (Ctrl+F).
