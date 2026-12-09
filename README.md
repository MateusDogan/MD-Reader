# MD Reader (Leitor MD)

Leitor de Markdown leve e nativo, em Rust, para Windows e Linux (Debian).
Sem Electron, sem Tauri, sem webview: a interface é desenhada pela GPU com
[egui](https://github.com/emilk/egui). O executável tem cerca de 10 MB no Windows e 16 MB no Linux.

![Leitor MD com duas abas abertas e o sumário](docs/print.png)

- [Instalar](#instalar)
- [Recursos](#recursos)
- [Atalhos](#atalhos)
- [Desenvolvimento](#desenvolvimento)
- [Estrutura do projeto](#estrutura-do-projeto)
- [Pendências](#pendências)
- [Licença](#licença)

## Instalar

O próprio executável se instala, sem administrador e sem scripts. Baixe a versão mais nova em
[Releases](https://github.com/MateusDogan/MD-Reader/releases) e rode `--instalar`:

```powershell
# Windows
curl.exe -L -o leitor_md.exe https://github.com/MateusDogan/MD-Reader/releases/latest/download/leitor_md-windows-x86_64.exe
.\leitor_md.exe --instalar
```

```bash
# Linux
curl -L -o leitor_md https://github.com/MateusDogan/MD-Reader/releases/latest/download/leitor_md-linux-x86_64
chmod +x leitor_md && ./leitor_md --instalar
```

Enquanto o repositório for privado, esses links pedem login: baixe pela página de Releases
ou instale [a partir do código](#compilar).

| Comando | O que faz |
|---|---|
| `leitor_md --instalar` | Copia o executável para a pasta do usuário e associa `.md` e `.markdown` |
| `leitor_md --atualizar` | Baixa a versão mais nova publicada em Releases e a instala |
| `leitor_md --desinstalar` | Remove o executável e as associações (a configuração fica) |
| `leitor_md --versao` / `--ajuda` | Mostra a versão / os comandos |

| | Windows | Linux |
|---|---|---|
| Executável | `%LOCALAPPDATA%\Programs\LeitorMD\leitor_md.exe` | `~/.local/bin/leitor_md` |
| Associação | Registro do usuário (HKCU): "Abrir com" e Aplicativos padrão | `leitor-md.desktop`, ícone e `xdg-mime` (vira o app padrão de Markdown) |
| Configuração | `%APPDATA%\Leitor MD\data\app.ron` | `~/.local/share/leitor-md/app.ron` |

- Se o leitor estiver aberto, o instalador pede para ele fechar (as abas ficam salvas), troca o
  executável e abre de novo.
- O Windows 11 não deixa um programa se tornar o app padrão sozinho. Depois de instalar, escolha
  o Leitor MD em Configurações → Aplicativos padrão:

  ```powershell
  Start-Process "ms-settings:defaultapps?registeredAppUser=LeitorMD"
  ```

- O `--atualizar` usa o `curl` (já vem no Windows 10/11; no Debian: `sudo apt install curl`).
  Num repositório privado ele precisa de um token: `GITHUB_TOKEN`, `GH_TOKEN` ou a credencial
  que o git guardou para o github.com.

## Recursos

**Leitura**
- CommonMark com tabelas, listas de tarefas, notas de rodapé e blocos de código com cores (`syntect`).
- Tipografia de leitura: entrelinha 1,6, títulos em semibold com linha sob H1 e H2, itálico de
  verdade, código inline na linha de base do texto e blocos de código com entrelinha 1,5.
- Front-matter YAML mostrado como uma tabelinha no topo.
- Imagens locais com caminho relativo (png, jpg, gif, webp, bmp, svg).
- Links relativos: `outro.md` abre numa aba nova; `#secao` rola até o título.
- Busca (`Ctrl+F`) com contagem e destaque, também em linhas com código e links, e opções de maiúsculas (`Aa`), palavra inteira (`ab`) e expressão regular (`.*`); sumário dos títulos (`Ctrl+Shift+O`) que marca a seção visível.
- Zoom do texto (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`).
- Alertas do GitHub (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`, também `[!NOTA]`, `[!DICA]` etc.).
- Ver o Markdown cru (`Ctrl+U`) e copiar o link de um título pelo botão `#` ao lado dele.
- Teclas de leitura: `j`/`k` e setas, `Espaço`/`Shift+Espaço`, `PageUp`/`PageDown`, `g`/`Home` e `G`/`End`.
- Arquivos fora do UTF-8 (UTF-16, Windows-1252) abrem convertidos, com a codificação indicada no topo.
- Documentos grandes: só as seções perto da tela são desenhadas.
- Janela "Sobre" (`F1`). No Windows 11: cantos arredondados, sombra e Snap Layouts no botão de maximizar.
- Modo foco (`F11`): só o texto, em tela cheia (opcional). Encostar o mouse no alto mostra uma barra para sair.

**Abas e arquivos**
- Uma aba por arquivo; abrir um arquivo já aberto só ativa a aba dele.
- `Ctrl+Tab` em ordem de uso recente, como no Firefox: um Ctrl+Tab rápido alterna entre as duas últimas abas.
- Arrastar as abas na barra lateral: a aba segue o mouse e as outras abrem espaço.
- Instância única: abrir outro `.md` (por duplo clique, por exemplo) vira uma aba na janela aberta.
- Recarrega sozinho quando o arquivo é salvo em outro editor; arrastar arquivos para a janela abre cada um numa aba.
- Sessão: reabre as abas da última vez, cada uma na rolagem em que estava. Recentes no menu ☰ e na tela inicial.
- Abrir no editor externo (`Ctrl+E`, editor configurável).

**Visual e configurações**
- Tons quentes, no estilo do app do Claude: barra lateral com as abas na altura toda (pode ser
  escondida) e barra superior com o nome e o caminho do arquivo e os botões da janela.
- Configurações (engrenagem ou `Ctrl+,`): tema (sistema, claro ou escuro), cor de destaque,
  tamanho e largura do texto, atalhos personalizáveis, tela cheia no modo foco e `Ctrl+W` na
  última aba fechando o programa. Tudo fica salvo entre sessões.

## Atalhos

Os padrões abaixo podem ser trocados em Configurações → Atalhos.

| Atalho | Ação |
|---|---|
| `Ctrl+O` | Abrir arquivos |
| `Ctrl+W` | Fechar a aba atual (durante o Ctrl+Tab, a aba destacada). Na última aba, fecha o programa |
| `F5` | Recarregar |
| `Ctrl+B` | Mostrar/ocultar a barra lateral |
| `F11` | Modo foco |
| `Alt+←` / `Alt+→` | Voltar / avançar no histórico de abas |
| `Ctrl+PageDown` / `Ctrl+PageUp` | Próxima / anterior na ordem da barra |
| `Ctrl+F` | Buscar no documento |
| `Ctrl+Shift+O` | Mostrar/ocultar o sumário |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Aumentar / diminuir / tamanho padrão do texto |
| `Ctrl+E` | Abrir no editor externo |
| `Ctrl+,` | Configurações |
| `F1` | Sobre |
| `Ctrl+U` | Ver o Markdown cru |
| `Ctrl+D` | Fechar o programa |

Fixos:

| Atalho | Ação |
|---|---|
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Percorrer as abas por uso recente; soltar o Ctrl confirma, `Esc` cancela |
| `Ctrl+1` … `Ctrl+8`, `Ctrl+9` | Ir para a aba N / para a última |
| Botão do meio na aba | Fechar a aba |
| Arrastar uma aba | Mudar a ordem das abas (`Esc` cancela) |
| `Esc` no modo foco | Sair do modo foco |
| `Enter` / `Shift+Enter` / `Esc` na busca | Próxima / anterior / fechar |

## Desenvolvimento

### Compilar

Com o Rust instalado, dentro da pasta do projeto:

```bash
cargo run -- exemplos/recursos.md   # rodar sem instalar
cargo instalar                      # compilar em release e rodar --instalar
cargo desinstalar                   # rodar --desinstalar
git pull && cargo instalar          # atualizar pelo código
```

(`instalar` e `desinstalar` são aliases definidos em `.cargo/config.toml`.)

**Windows.** Este projeto usa a toolchain `stable-x86_64-pc-windows-gnu` com o WinLibs (MinGW),
que fornece o `dlltool`. A toolchain MSVC também funciona se o Visual Studio Build Tools estiver
instalado (é a que a CI usa).

```powershell
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-gnu
winget install BrechtSanders.WinLibs.POSIX.UCRT
```

**Debian.** As bibliotecas de janela (X11/Wayland) e de OpenGL são carregadas em tempo de
execução, e o diálogo de abrir arquivos usa o portal do XDG. Para compilar basta o básico:

```bash
sudo apt install build-essential pkg-config curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo instalar
```

No Windows, `cargo check --target x86_64-unknown-linux-gnu --tests` confere o código do Linux
(com `rustup target add x86_64-unknown-linux-gnu`).

### Testes

```bash
cargo test
```

Os testes cobrem a ordem do Ctrl+Tab, o histórico, a análise do Markdown, os atalhos, o
protocolo da instância única e o registro das associações (no Windows, numa chave temporária
do registro; no Linux, numa pasta temporária).

Para conferir a interface sem mexer no teclado nem no mouse, o leitor tem um **modo de teste**:
segue um roteiro de passos e tira um print da própria janela (o print do topo deste README
foi feito assim).

```bash
LEITOR_NOVA_JANELA=1 LEITOR_CAPTURA=print.png LEITOR_CAPTURA_SAIR=1 \
LEITOR_ROTEIRO="acao:AlternarSumario; mover:650,400; rolar:600; esperar:0.5" \
  target/debug/leitor_md exemplos/tipografia.md
```

Passos: `acao:<nome>` (uma ação de `config::Acao`, como `ModoFoco` ou `Buscar`), `busca:<texto>`,
`mover:x,y`, `clicar:x,y`, `apertar`, `soltar`, `rolar:<pontos>` e `esperar:<segundos>`.
No modo de teste a sessão e a configuração não são salvas e o modo foco não entra em tela cheia.

| Variável | Efeito |
|---|---|
| `LEITOR_NOVA_JANELA` | Abre uma janela independente, sem passar os arquivos para a já aberta |
| `LEITOR_ROTEIRO`, `LEITOR_CAPTURA`, `LEITOR_CAPTURA_SAIR` | Modo de teste |
| `GITHUB_TOKEN` / `GH_TOKEN` | Token usado pelo `--atualizar` num repositório privado |

### CI e versões (GitHub Actions)

- **`ci.yml`**, em cada push e pull request:
  - Linux (Ubuntu 24.04): testes, compilação e a janela aberta de verdade numa tela virtual
    (Xvfb, com OpenGL por software); o print fica nos artefatos da execução (`print-linux`).
    Depois instala com uma janela aberta (que precisa fechar sozinha), valida o `.desktop`,
    confere o `xdg-mime` e desinstala.
  - Windows: testes, compilação, instalação (conferindo o registro) e desinstalação.
- **`release.yml`**, ao enviar uma tag `vX.Y.Z` igual à versão do `Cargo.toml`: compila em
  release no Windows e no Linux (Ubuntu 22.04, para rodar no Debian 12 e mais novos) e publica
  os executáveis em Releases, com os nomes que o `--atualizar` procura.

Para lançar uma versão: suba a `version` no `Cargo.toml`, faça o commit e envie a tag.

```bash
git tag -a v0.2.1 -m "Leitor MD 0.2.1" && git push origin v0.2.1
```

Num repositório privado, os minutos de Actions saem da cota da conta (no plano gratuito,
2.000 minutos por mês; no Windows cada minuto conta em dobro).

## Estrutura do projeto

| Caminho | Conteúdo |
|---|---|
| `src/main.rs` | App, abas, atalhos e interface (topo, barra lateral, conteúdo, Ctrl+Tab, modo foco, configurações) |
| `src/config.rs` | Configuração salva e ações com atalho |
| `src/markdown.rs` | Análise do Markdown: front-matter, seções, títulos, links internos e busca |
| `src/tema.rs` | Paletas clara e escura, estilo do egui e fontes do sistema |
| `src/sintaxe.rs` | Temas de cores do código, gerados a partir da paleta |
| `src/icones.rs` | Ícones desenhados com linhas |
| `src/recentes.rs`, `src/historico.rs` | Ordem de uso recente (Ctrl+Tab) e Voltar/Avançar |
| `src/instancia.rs` | Instância única (TCP em `127.0.0.1:47813`) |
| `src/instalador.rs` | `--instalar`, `--atualizar`, `--desinstalar` |
| `src/roteiro.rs` | Modo de teste |
| `vendor/` | Cópia ajustada do egui_commonmark ([LEIA-ME](vendor/LEIA-ME.md)) |
| `exemplos/` | Arquivos para testar; `tipografia.md` mostra todos os casos da tipografia |
| `assets/leitor-md.svg` | Ícone |
| `docs/` | Imagens do README |
| `CLAUDE.md` | Contexto e decisões do projeto, para continuar o trabalho numa conversa nova |

## Pendências

O backlog fica nas [issues](https://github.com/MateusDogan/MD-Reader/issues), com prioridade de P1 (mais alta) a P4.

| # | Prioridade | Pendência |
|---|---|---|
| [#18](https://github.com/MateusDogan/MD-Reader/issues/18) | P2 | Checklist de testes manuais da interface |
| [#12](https://github.com/MateusDogan/MD-Reader/issues/12) | P4 | Debian: testar de verdade, Wayland, CI em `debian:12` e pacote `.deb` |
| [#14](https://github.com/MateusDogan/MD-Reader/issues/14) | P4 | Exportar para HTML/PDF e imprimir |
| [#15](https://github.com/MateusDogan/MD-Reader/issues/15) | P4 | Fórmulas (KaTeX) e diagramas Mermaid |
| [#16](https://github.com/MateusDogan/MD-Reader/issues/16) | P4 | Árvore da pasta na barra lateral |
| [#24](https://github.com/MateusDogan/MD-Reader/issues/24) | P4 | Renderizar HTML básico dentro do Markdown |
| [#25](https://github.com/MateusDogan/MD-Reader/issues/25) | P4 | Texto dentro de imagens SVG |
| [#26](https://github.com/MateusDogan/MD-Reader/issues/26) | P4 | Tabela: célula só com código ~1 px acima do texto vizinho |

## Licença

[MIT](LICENSE) © 2026 Mateus Oliveira Dogan. As bibliotecas em `vendor/` mantêm as licenças
delas (MIT ou Apache-2.0).
