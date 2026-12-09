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
- `rfd` 0.15: diálogo nativo para abrir arquivos (no Linux, pelo portal do XDG, sem GTK).
- `ab_glyph`: métricas das fontes para a tipografia. `egui_extras` (svg): ícone da janela.
- `serde_json`: resposta da API do GitHub no `--atualizar`.
- Só no Windows: `windows-sys` 0.59 (`AllowSetForegroundWindow`, console, `SHChangeNotify`,
  `MessageBoxW`) e `winreg` 0.55 (associações no registro).

## Estrutura

- `src/main.rs`: app, documentos (abas), atalhos e interface (topo, sidebar, conteúdo,
  painel do Ctrl+Tab, modo foco e janela de configurações em `egui::Modal`).
- `src/config.rs`: `Config` (tema, cor de destaque, tamanho/largura do texto, sidebar, atalhos,
  modo foco em tela cheia, Ctrl+W na última aba) e `Acao` (ações com atalho configurável e seus
  padrões). Só os atalhos alterados ficam salvos.
- `src/markdown.rs`: análise do texto com o `pulldown-cmark` (mesma versão do egui_commonmark):
  front-matter, seções cortadas nos títulos, lista de títulos (`Marco`), links internos, busca e
  destaque. O documento é **desenhado seção a seção** para saber a posição de cada título na tela
  (sumário, âncoras, ocorrências da busca). Entre uma referência de nota de rodapé e a última
  definição o texto não é cortado (as notas só funcionam dentro do mesmo trecho). Definições de
  link por referência são repetidas no fim de cada seção.
- `src/sintaxe.rs`: temas .tmTheme gerados com as cores da paleta; troca ` ```rust ` por ` ```rs `
  (o egui_commonmark procura a sintaxe pela extensão).
- `vendor/egui_commonmark` e `vendor/egui_commonmark_backend`: cópias locais da 0.20.0, ligadas por
  `[patch.crates-io]` no Cargo.toml. Mudanças marcadas com "Leitor MD" (refazer ao atualizar):
  - margem interna dos blocos de código (o fundo é pintado em `response.rect + margem`);
  - tabela com linhas, cabeçalho com fundo e células com altura mínima de uma linha;
  - **tipografia** (`misc.rs`, seção "Leitor MD: tipografia"): famílias de fonte próprias, entrelinha,
    escala dos títulos, código inline (`codigo_inline` em `pulldown.rs`), linha sob H1/H2, riscado
    desenhado à mão, marcadores de lista no meio da altura do "x", `newline` e itens de lista com a
    altura da linha do texto, entrelinha nos blocos de código.
- `src/historico.rs`: histórico de abas para Voltar/Avançar (como num navegador).
- `src/tema.rs`: paletas clara/escura em tons quentes (inspiradas no app do Claude), estilo do
  egui e fontes do sistema (Segoe UI/Cascadia no Windows; Inter/Noto/DejaVu no Linux), com as
  variantes negrito, semibold, itálico e negrito-itálico.
- `src/icones.rs`: ícones desenhados com linhas pelo `Painter` (menu, sidebar, setas, recarregar,
  engrenagem…), seguindo um print de referência do usuário.
- `src/recentes.rs`: ordem de uso recente das abas (MRU) e estado do ciclo do Ctrl+Tab, com testes unitários.
- `src/instancia.rs`: instância única por TCP em `127.0.0.1:47813`. Protocolo 1: `"LEITORMD 1\n"` +
  um caminho por linha, resposta `"OK\n"`. Protocolo 2: `"LEITORMD 2\n"` aceita também comandos
  `?…`; hoje só `?sair` (o instalador fecha a janela aberta). Versões antigas ignoram o 2.
- `src/instalador.rs`: `--instalar`, `--atualizar`, `--desinstalar`, `--versao`, `--ajuda`
  (substituiu os scripts `atualizar.ps1` e `registrar.ps1`).
- `src/roteiro.rs`: modo de teste (`LEITOR_ROTEIRO`, `LEITOR_CAPTURA`): passos injetados na
  entrada do egui e print da janela pelo próprio egui.
- `assets/leitor-md.svg`: ícone (atalho do Linux e ícone da janela).
- `.cargo/config.toml`: aliases `cargo instalar` e `cargo desinstalar`.
- `.github/workflows/ci.yml` (testes no Windows e no Ubuntu, janela no Xvfb, instalar/desinstalar)
  e `release.yml` (tag `vX.Y.Z` → executáveis em Releases).
- `exemplos/`: arquivos `.md` para testes (`tipografia.md` mostra todos os casos da tipografia).
- `docs/print.png`: print do README, feito com o modo de teste. `vendor/LEIA-ME.md` explica as cópias.

## Decisões e o que foi aprendido

- **Configuração persistida** pelo eframe (feature `persistence`) na chave `"config"` em
  `%APPDATA%\Leitor MD\data\app.ron` (no Linux, `~/.local/share/leitor-md/app.ron`). Se editar esse
  arquivo à mão no Windows, grave **sem BOM**: com BOM o RON não é lido e tudo volta ao padrão.
- **A pasta da configuração depende do `app_id`** (eframe: `app_id` da viewport ou, sem ele, o nome
  passado ao `run_native`). Por isso o `app_id` (`leitor-md`, que liga a janela ao `.desktop`) só é
  definido no Linux: no Windows, defini-lo mudaria a pasta e o usuário perderia a configuração.
- **Conferir a interface**: use o modo de teste, que funciona em qualquer build e na CI:
  `LEITOR_NOVA_JANELA=1 LEITOR_CAPTURA=print.png LEITOR_CAPTURA_SAIR=1 LEITOR_ROTEIRO="…" leitor_md arquivo.md`.
  Os cliques e a rolagem do roteiro entram só na entrada do egui (`raw_input_hook`), sem mexer no
  mouse do usuário; o print vem de `ViewportCommand::Screenshot`. No modo de teste a sessão e a
  configuração não são salvas e o modo foco não entra em tela cheia (`App::teste`; o roteiro sai
  de `App::roteiro` enquanto um passo roda, então não use `roteiro.is_some()` para isso).
  O `PrintWindow` via PowerShell deu tela preta com o build de debug.
- **Gravação de atalhos**: enquanto grava, `capturar_atalho` pega a próxima tecla e limpa os eventos
  do quadro, para a tecla não disparar ações. Ctrl vira `command` (`normalizar_modificadores`), para
  casar com `Modifiers::COMMAND`. Os atalhos são testados dos com mais modificadores para os com menos.

- **Toolchain no Windows**: `stable-x86_64-pc-windows-gnu` + WinLibs (MinGW, via winget),
  porque o MSVC exigiria o Visual Studio Build Tools. O MinGW já está no PATH do usuário.
  A CI usa a MSVC (padrão das máquinas do GitHub). O alvo `x86_64-unknown-linux-gnu` está instalado:
  `cargo check --target x86_64-unknown-linux-gnu --tests` confere o código do Linux no Windows.
- **App padrão no Windows 11**: escrever o valor padrão de `HKCU\Software\Classes\.md` NÃO basta.
  O Explorer usa o `UserChoice` (no Windows 11 atual, `FileExts\.md\UserChoiceLatest\ProgId`), protegido
  por hash e definido só pela interface do Windows. Não tente forjar esse hash. O usuário escolheu
  o leitor: `UserChoiceLatest\ProgId = Applications\leitor_md.exe`, por isso o instalador mantém
  `Software\Classes\Applications\leitor_md.exe\shell\open\command` apontando para o exe instalado.
  O `--desinstalar` apaga essa chave (o Windows volta a perguntar o app); **não rode o
  `--desinstalar` na máquina do usuário só para testar**: o teste do registro usa uma chave
  temporária (`HKCU\Software\LeitorMD-Teste-<pid>`) e a CI testa instalar/desinstalar de verdade.
- **Instalador no próprio executável** (no lugar dos .ps1): funciona igual no Windows e no Linux.
  - Antes de trocar o exe, pede para a janela aberta fechar (`?sair`); ela salva a sessão e, depois
    da instalação, é reaberta.
  - No Windows um exe em uso não pode ser apagado, mas pode ser renomeado: o antigo vira
    `leitor_md.antigo-<ms>.exe` e é apagado na próxima instalação. No Linux, copia ao lado e
    `rename` (funciona com o programa aberto).
  - O `--desinstalar` rodando do próprio exe instalado: no Windows, um `cmd` escondido apaga o
    arquivo depois que o processo sai.
  - O exe de release não tem console (`windows_subsystem`): os comandos se ligam ao console de quem
    chamou (`AttachConsole`) ou, sem console, mostram o resultado numa `MessageBoxW`.
  - Linux: `~/.local/bin/leitor_md`, `~/.local/share/applications/leitor-md.desktop`, ícone em
    `icons/hicolor/scalable/apps/` e `xdg-mime default` (o desinstalar limpa o `mimeapps.list`).
  - `--atualizar`: `curl` (vem no Windows 10/11) com as opções pela entrada padrão (`--config -`),
    para o token não aparecer na lista de processos. API `releases/latest`; o repositório é
    **privado**, então usa `GITHUB_TOKEN`/`GH_TOKEN` ou a credencial do git (`git credential fill`).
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
  enquanto o usuário digitava. Use o modo de teste (acima).
- **Arrastar abas**: a aba segue o mouse numa camada `Order::Foreground` com sombra, e as outras
  abrem espaço. Animação estilo FLIP (`anim_abas`: lugar no quadro anterior + deslocamento por id):
  quando uma aba muda de lugar na lista, o deslocamento compensa a mudança e decai até zero, então
  a mesma animação vale para soltar, fechar e mover por atalho. `mover_aba(de, para)` recebe o
  lugar final. `Esc` cancela o arrasto.
- **Modo foco** (`Acao::ModoFoco`, F11): esconde sidebar, topo e sumário; tela cheia opcional
  (`foco_tela_cheia`); `Esc` sai (se não houver busca nem configurações abertas). Uma barra aparece
  ao encostar o mouse no alto (`barra_foco`) e move a janela fora da tela cheia.
- **Ctrl+W na última aba** fecha o programa (`fechar_com_ultima_aba`); a aba sai da sessão antes,
  para não voltar. O X da aba e o botão do meio só fecham a aba.

- **Tipografia** (issue #11):
  - No egui o "tamanho" da fonte é o em (`units_per_em`): a Segoe UI em 15 px sobe 16,2 px e a
    linha natural tem 19,9 px. As métricas vêm do `ab_glyph` (`tema::metricas`).
  - A linha tem `ENTRELINHA × tamanho` (`TextFormat::line_height`), e o egui desenha o texto no
    topo dela. Cada família do Markdown tem um `FontTweak::y_offset_factor` que desce o texto metade
    da sobra (o "half-leading" do CSS). O código inline (90% do tamanho) desce até a mesma linha de
    base; o fundo dele é um retângulo pintado por baixo (`codigo_inline`).
  - Sem as famílias prontas (`familias_prontas()`), o vendor volta ao comportamento original.
  - Armadilhas resolvidas: o riscado do egui fica no meio da caixa da fonte (acima do texto
    descido), então é desenhado à mão; o `horizontal_wrapped` dos itens de lista começava com a
    altura de um botão (18 px) e descia o texto 6 px em relação ao marcador; o `newline` herdava a
    altura da linha anterior (título).
- **Busca**: as ocorrências são marcadas como `código` (o fundo do código fica na cor de destaque
  durante a busca). Linhas com código inline, links ou HTML não são marcadas, para não quebrar o
  Markdown; a seção da ocorrência atual ganha uma barra na lateral e a tela rola até ela.
- **Links internos** usam os *link hooks* do egui_commonmark. Ele zera os hooks a cada `show`,
  por isso o clique é lido logo depois de cada seção.
- **Imagens**: `default_implicit_uri_scheme` recebe `file:///<pasta do arquivo>/`, e as features
  `load-images` + `svg` instalam os carregadores (o SVG não desenha texto, pois não carrega fontes).
- **Interface**: o topo tem só nome/caminho do arquivo e os botões da janela. Ações ficam no menu ☰
  (abrir, recentes, recarregar, editor, busca, vista) e na engrenagem do pé da barra lateral
  (configurações, atalhos, tema, tamanho do texto, sumário, barra lateral, modo foco).
- **Sessão** salva na chave `"sessao"` do `app.ron` (caminhos e rolagem). A rolagem do egui
  também é persistida por `id_salt` (o caminho do arquivo).
- **Zoom**: `zoom_with_keyboard` do egui desligado; Ctrl+= / Ctrl+- mudam só o `tamanho_texto`.
- **Abrir no editor (Windows)**: `cmd /C ""editor" "arquivo""` com `CREATE_NO_WINDOW`, para achar
  também scripts como `code.cmd`.
- **Issues** no GitHub com rótulos P1–P4 (backlog). O `gh` não está instalado; as issues e a API
  são acessadas com a credencial do git (`git credential fill`, sem imprimir o token).

## Estado atual

Pronto e verificado:
- Compila no Windows sem avisos; `cargo check --target x86_64-unknown-linux-gnu --tests` passa.
  32 testes passam no Windows (no Linux são 33: dois testes do instalador são só de lá e um só do Windows).
- Abas, Ctrl+W, Ctrl+1…9, Ctrl+D e instância única (4 aberturas pelo Explorer ficaram em 1 processo).
- Associação de `.md` no Windows funcionando, definida pelo usuário.
- Interface (sidebar, topo, conteúdo) nos temas claro e escuro; busca, sumário, zoom, links
  relativos, sessão, recentes, abrir no editor, imagens, tarefas/front-matter.
- 2026-12-09, conferido por print do modo de teste: tipografia (#11), arrastar abas (no meio do
  arrasto e depois de soltar), modo foco e a barra do alto (#17). Ctrl+W com uma aba fecha o
  programa (código de saída 0); com duas, não. `--versao`, `--ajuda`, `--atualizar` (sem versão
  publicada: avisa) e `--instalar` de verdade (versão 0.2.0 instalada, registro conferido).

- CI verde no Windows e no Ubuntu (commit 19121ed). Versão **v0.2.0 publicada** em Releases
  (2026-12-09); o `--atualizar` da cópia instalada encontrou a versão e respondeu que já está nela.
  Para uma versão nova: subir `version` no Cargo.toml, commit e tag `vX.Y.Z`
  (**pedir ao usuário antes** de criar tag ou release).

Pendências: todas estão nas issues do GitHub (tabela "Pendências" no README). As principais:
- #18 (P2): testes manuais da interface que o modo de teste não cobre (configurações, gravação
  de atalhos, menu ☰, Voltar/Avançar, janela sem decoração, tela cheia, janela vir para a frente).
- #19–#23 (P3): Snap Layouts/sombra no Windows 11, busca em linhas com código, arquivos fora do
  UTF-8, desempenho em documentos grandes, ícone no `.exe` e tela Sobre.
- #12 (P4): Debian de verdade, Wayland, job da CI em `debian:12` e pacote `.deb`.
- Licença: MIT (arquivo `LICENSE`), escolhida pelo usuário em 2026-12-09. O repositório pode ficar público.

## Retomar na próxima sessão (2026-12-09, limite de uso atingido)

Feito e commitado (não verificado na CI ainda; 38 testes passam no Windows, Linux só compila):
- #21 arquivos fora do UTF-8 (`src/codificacao.rs`, etiqueta no topo; `exemplos/windows-1252.md`).
- #23 ícone no `.exe` (`build.rs` + `assets/leitor-md.ico`, regerar com `cargo test gerar_ico -- --ignored`)
  e janela "Sobre" (F1, menu ☰ e engrenagem).
- #19 Windows 11: cantos arredondados, sombra e Snap Layouts (`src/janela_windows.rs`, subclass da
  janela respondendo `HTMAXBUTTON`). Verificado por mensagens (hit-test, maximizar/restaurar); falta ver
  o menu do Snap Layouts com o mouse de verdade.
- #20 busca com opções (Aa, palavra inteira, regex) e destaque em linhas com código/links/HTML.
- #22 só desenha seções perto da tela (quadro de 39 ms para 3,6 ms num arquivo de 8 mil linhas).
- Melhorias: alertas do GitHub (`> [!NOTE]`, também em português), `Ctrl+U` (ver Markdown), botão "#"
  que copia o link do título, teclas de leitura (j/k, Espaço, PageUp/Down, g/G, Home/End),
  passo `tecla:` no modo de teste.

Falta:
1. **#26 continua aberta**: medido, o código inline fica ~1 px acima do texto (2 px com texto maior);
   a altura-x da fonte mono a 90% é menor. Um ajuste de arredondamento não mudou nada e foi desfeito.
2. **#18**: usar o modo de teste (`tecla:`, `clicar:`) para conferir configurações, gravação de atalhos,
   menu ☰ e Voltar/Avançar; o resto (borda, tela cheia, janela vindo para a frente) só com mouse real.
3. **README**: documentar os recursos novos acima (atalhos F1, Ctrl+U, j/k…, busca com opções, alertas,
   Sobre, UTF-8) e atualizar a tabela de Pendências; o README ainda lista #19–#23 como abertas.
4. Fechar no GitHub as issues #19–#23 (e #26 só se resolvida) e ver a CI do commit.
5. Opcional: novas issues das melhorias restantes (Ctrl+P, busca na pasta, barra de status, mais temas).
