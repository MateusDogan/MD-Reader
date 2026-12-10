<p align="center">
  <img src="assets/leitor-md.svg" alt="" width="80">
</p>

<h1 align="center">Leitor MD</h1>

<p align="center">
  Leitor de Markdown leve e nativo para Windows e Linux, feito em Rust.<br>
  Sem Electron, sem Tauri, sem webview: a interface é desenhada pela GPU com <a href="https://github.com/emilk/egui">egui</a>.
</p>

<p align="center">
  <a href="#instalar">Instalar</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#atalhos">Atalhos</a> ·
  <a href="#desenvolvimento">Desenvolvimento</a> ·
  <a href="#pendências">Pendências</a>
</p>

<p align="center">
  <img src="assets/tela.png" alt="Leitor MD no tema escuro, com a barra de abas e o sumário abertos" width="900">
</p>

## Instalar

O leitor é instalado a partir do código. Com o Rust instalado
([como instalar](#compilar)):

```bash
git clone https://github.com/MateusDogan/MD-Reader.git
cd MD-Reader
cargo instalar
```

O `cargo instalar` compila e o próprio executável se instala, sem administrador. Depois, para
atualizar: botão **Atualizar pelo código** na janela Sobre (`F1`), ou `leitor_md --atualizar`
de qualquer pasta, ou `git pull` e `cargo instalar` dentro da pasta do código.

| Comando | O que faz |
|---|---|
| `leitor_md --instalar` | Copia o executável para a pasta do usuário e associa `.md` e `.markdown` |
| `leitor_md --atualizar` | Na pasta do código de onde foi compilado: `git pull`, compila e instala |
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
- `<br>` e `<kbd>` dentro do Markdown viram quebra de linha e código.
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
- Nomes sem a extensão `.md` nas abas e no topo; ao lado do nome, o caminho com um botão para copiá-lo.

**Visual e configurações**
- Tema escuro em grafite com destaque terracota (ou claro): o documento fica num cartão
  arredondado, com o nome e o caminho do arquivo no cabeçalho e o botão do Sumário; barra
  lateral com as abas (pode ser escondida).
- Configurações (engrenagem ou `Ctrl+,`): tema (sistema, claro ou escuro), cor de destaque,
  tamanho e largura do texto, atalhos personalizáveis, tela cheia no modo foco e `Ctrl+W` na
  última aba fechando o programa. Tudo fica salvo entre sessões.

## Atalhos

Os padrões podem ser trocados em Configurações → Atalhos.

<details>
<summary>Ver todos os atalhos</summary>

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

</details>

## Desenvolvimento

### Compilar

Com o Rust instalado, dentro da pasta do projeto:

```bash
cargo run -- README.md              # rodar sem instalar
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

Poucos testes, só de lógica que pode quebrar sem aparecer na tela: a ordem do Ctrl+Tab, o corte
do Markdown em seções (notas de rodapé e referências), o destaque da busca, a rolagem da rodinha,
a leitura de arquivos em Windows-1252 e o registro das associações (no Windows, numa chave
temporária do registro; no Linux, numa pasta temporária). A interface se confere a olho:
`cargo run -- README.md`.

| Variável | Efeito |
|---|---|
| `LEITOR_NOVA_JANELA` | Abre uma janela independente, sem passar os arquivos para a já aberta |

A CI (`.github/workflows/ci.yml`) roda o `cargo test` no Linux e no Windows a cada push.

### Estrutura do projeto

<details>
<summary>Ver os arquivos</summary>

| Caminho | Conteúdo |
|---|---|
| `src/main.rs` | Estado do app, abas, busca, `update` e `main` |
| `src/rodinha.rs` | Rolagem pela rodinha do mouse (espalha os pacotes da roda livre) |
| `src/documento.rs` | Um arquivo aberto: leitura, recarga ao salvar, nomes |
| `src/atalhos.rs` | Ações, atalhos de teclado, gravação de atalhos e teclas de leitura |
| `src/ui_barras.rs` | Topo, barra lateral, abas, menu ☰, modo foco e bordas da janela |
| `src/ui_conteudo.rs` | Texto do documento, busca, sumário e painel do Ctrl+Tab |
| `src/ui_config.rs` | Janelas de Configurações e Sobre |
| `src/config.rs` | Configuração salva e ações com atalho |
| `src/markdown.rs` | Análise do Markdown: front-matter, seções, títulos, links internos e busca |
| `src/tema.rs` | Paletas clara e escura, estilo do egui e fontes do sistema |
| `src/sintaxe.rs` | Temas de cores do código, gerados a partir da paleta |
| `src/icones.rs` | Ícones desenhados com linhas |
| `src/recentes.rs`, `src/historico.rs` | Ordem de uso recente (Ctrl+Tab) e Voltar/Avançar |
| `src/instancia.rs` | Instância única (TCP em `127.0.0.1:47813`) |
| `src/instalador.rs` | `--instalar`, `--atualizar`, `--desinstalar` |
| `vendor/` | Cópia ajustada do egui_commonmark ([LEIA-ME](vendor/LEIA-ME.md)) |
| `assets/leitor-md.svg` | Ícone |

</details>

## Pendências

O que falta depois da 0.3.0:

1. **Buscar arquivos por nome**: abrir um arquivo digitando parte do nome.
2. **Árvore de pastas ou agrupamento das abas** na barra lateral.
3. **Recarregar mostrando a diferença**: quando o arquivo muda no disco, destacar o que mudou.
4. **Editor**: editar e salvar o arquivo, criar um arquivo novo e "salvar como".
5. **Instalador e atualizador melhores** no Windows e no Linux (Debian).
6. **Centralizar melhor** a coluna de leitura.
7. **Leitor duplo**: dois documentos lado a lado.

## Licença

[MIT](LICENSE) © 2026 Mateus Oliveira Dogan. As bibliotecas em `vendor/` mantêm as licenças
delas (MIT ou Apache-2.0).
