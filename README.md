# MD Reader (Leitor MD)

Leitor de Markdown leve e nativo, em Rust, para Windows e Linux (Debian).
Sem Electron, sem Tauri, sem webview: a interface é desenhada pela GPU com
[egui](https://github.com/emilk/egui). O binário de release tem cerca de 9 MB.

## Recursos

- Renderiza CommonMark com tabelas, listas e blocos de código com cores (`syntect`).
- **Tipografia de leitura**: entrelinha 1,6, títulos em semibold com linha sob H1 e H2,
  itálico de verdade, código inline na mesma linha de base do texto e blocos de código
  com entrelinha 1,5. Tabelas com linhas e cabeçalho destacado.
- Abas, uma por arquivo. Abrir um arquivo que já está aberto só ativa a aba dele.
- **Ctrl+Tab em ordem de uso recente**, como no Firefox: segure o Ctrl e aperte Tab.
  Um Ctrl+Tab rápido alterna entre as duas últimas abas usadas.
- **Arrastar as abas** na barra lateral: a aba segue o mouse por cima das outras, que abrem
  espaço para ela (`Esc` cancela).
- **Modo foco** (`F11`): só o texto, sem barra lateral, topo nem sumário, em tela cheia
  (opcional). Encostar o mouse no alto mostra uma barra para sair; `Esc` também sai.
- Instância única: abrir outro `.md` (por duplo clique, por exemplo) vira uma aba
  na janela que já está aberta.
- Recarrega sozinho quando o arquivo é salvo em outro editor.
- Arrastar e soltar arquivos na janela abre cada um numa aba.
- **Busca** (`Ctrl+F`) com contagem e destaque das ocorrências; `Enter` / `Shift+Enter` navegam.
- **Sumário** dos títulos (`Ctrl+Shift+O`), que marca a seção visível.
- **Links relativos**: `outro.md` abre numa aba nova; `#secao` rola até o título.
- **Imagens locais** com caminho relativo (png, jpg, gif, webp, bmp, svg).
- Listas de tarefas, notas de rodapé e front-matter YAML (mostrado como uma tabelinha no topo).
- **Zoom do texto** (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`).
- **Sessão**: reabre as abas da última vez, cada uma na posição de rolagem em que estava.
- **Recentes** no menu ☰ e na tela inicial; **Abrir no editor** (`Ctrl+E`, editor configurável).
- Visual em tons quentes, no estilo do app do Claude: barra lateral com as abas na altura
  toda (pode ser escondida), barra superior limpa com o nome e o caminho do arquivo e os
  botões da janela. As ações ficam no menu ☰ e na engrenagem do pé da barra lateral.
- Configurações (engrenagem ou `Ctrl+,`): tema (sistema, claro ou escuro), cor de destaque,
  tamanho e largura do texto, **atalhos personalizáveis**, tela cheia no modo foco e
  `Ctrl+W` na última aba fechando o programa. Tudo fica salvo entre sessões.

## Atalhos

Os atalhos abaixo são os padrões; todos podem ser trocados em Configurações → Atalhos.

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

## Instalar, atualizar e desinstalar

O próprio executável se instala, nos dois sistemas, sem administrador e sem scripts:

| Comando | O que faz |
|---|---|
| `leitor_md --instalar` | Copia o executável para a pasta do usuário e associa `.md` e `.markdown` |
| `leitor_md --atualizar` | Baixa a versão mais nova publicada no GitHub (Releases) e a instala |
| `leitor_md --desinstalar` | Remove o executável e as associações (a configuração fica) |
| `leitor_md --versao` | Mostra a versão |

| | Windows | Linux |
|---|---|---|
| Executável | `%LOCALAPPDATA%\Programs\LeitorMD\leitor_md.exe` | `~/.local/bin/leitor_md` |
| Associação | Registro do usuário (HKCU): "Abrir com" e Aplicativos padrão | `leitor-md.desktop`, ícone e `xdg-mime` (vira o app padrão de Markdown) |
| Configuração | `%APPDATA%\Leitor MD\data\app.ron` | `~/.local/share/leitor-md/app.ron` |

Se o leitor estiver aberto, o instalador pede para ele fechar (as abas ficam salvas), troca o
executável e abre de novo. No Windows, um executável em uso não pode ser apagado, mas pode ser
renomeado: se uma janela antiga não fechar, a cópia velha sai do caminho e é apagada na próxima
instalação.

### A partir do código

Com o Rust instalado, dentro da pasta do projeto:

```bash
cargo instalar      # compila em release e roda --instalar
cargo desinstalar   # roda --desinstalar
git pull && cargo instalar   # atualizar pelo código
```

(`instalar` e `desinstalar` são aliases definidos em `.cargo/config.toml`.)

No Windows, o Windows 11 não deixa um programa se tornar o app padrão sozinho. Depois de
instalar, escolha o Leitor MD em Configurações → Aplicativos padrão:

```powershell
Start-Process "ms-settings:defaultapps?registeredAppUser=LeitorMD"
```

### A partir de uma versão publicada

Com o repositório público, as versões ficam em
[Releases](https://github.com/MateusDogan/MD-Reader/releases) e dá para instalar sem compilar:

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

Enquanto o repositório for privado, o `--atualizar` usa um token: a variável `GITHUB_TOKEN`
(ou `GH_TOKEN`) ou, se não houver, a credencial que o git guardou para o github.com.
O download é feito pelo `curl`, que já vem no Windows 10/11 (no Debian: `sudo apt install curl`).

## Compilar

### Windows

É preciso ter o Rust instalado (`rustup`). Este projeto foi montado com a toolchain
`stable-x86_64-pc-windows-gnu` e com o WinLibs (MinGW), que fornece o `dlltool`.
Com a toolchain MSVC também funciona, se o Visual Studio Build Tools estiver instalado
(é a que a CI usa).

```powershell
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-gnu
winget install BrechtSanders.WinLibs.POSIX.UCRT
```

### Debian

As bibliotecas de janela (X11/Wayland) e de OpenGL são carregadas em tempo de execução, e o
diálogo de abrir arquivos usa o portal do XDG. Para compilar basta o básico:

```bash
sudo apt install build-essential pkg-config curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo instalar
```

## Testes

```bash
cargo test
```

Os testes cobrem a ordem do Ctrl+Tab, o histórico, a análise do Markdown, os atalhos, o
protocolo da instância única e o registro das associações (no Windows, numa chave
temporária do registro; no Linux, numa pasta temporária).

Para conferir a interface sem mexer no teclado nem no mouse de quem usa o computador, o leitor
tem um modo de teste: ele segue um roteiro de passos e tira um print da própria janela.

```bash
LEITOR_NOVA_JANELA=1 LEITOR_CAPTURA=print.png LEITOR_CAPTURA_SAIR=1 \
LEITOR_ROTEIRO="acao:AlternarSumario; mover:650,400; rolar:600; esperar:0.5" \
  target/debug/leitor_md exemplos/tipografia.md
```

Passos: `acao:<nome>` (uma ação de `config::Acao`, como `ModoFoco` ou `Buscar`), `busca:<texto>`,
`mover:x,y`, `clicar:x,y`, `apertar`, `soltar`, `rolar:<pontos>` e `esperar:<segundos>`.
No modo de teste a sessão e a configuração não são salvas e o modo foco não entra em tela cheia.

## CI (GitHub Actions)

- **`ci.yml`**, em cada push e pull request, em máquinas virtuais do GitHub:
  - Linux (Ubuntu): testes, compilação e a janela aberta de verdade numa tela virtual (Xvfb,
    com OpenGL por software). O print fica nos artefatos da execução (`print-linux`).
    Depois instala com uma janela aberta (que precisa fechar sozinha), valida o `.desktop`,
    confere o `xdg-mime` e desinstala.
  - Windows: testes, compilação, instalação (conferindo o registro) e desinstalação.
- **`release.yml`**, ao enviar uma tag `vX.Y.Z` igual à versão do `Cargo.toml`: compila em
  release no Windows e no Linux (Ubuntu 22.04, para rodar no Debian 12 e mais novos) e publica
  os executáveis em Releases, com os nomes que o `--atualizar` procura.

```bash
git tag v0.2.0 && git push origin v0.2.0
```

Num repositório privado, os minutos de Actions saem da cota da conta (no plano gratuito,
2.000 minutos por mês; no Windows cada minuto conta em dobro).

## Variáveis de ambiente

| Variável | Efeito |
|---|---|
| `LEITOR_NOVA_JANELA` | Abre uma janela independente, sem passar os arquivos para a já aberta |
| `LEITOR_ROTEIRO`, `LEITOR_CAPTURA`, `LEITOR_CAPTURA_SAIR` | Modo de teste (veja Testes) |
| `GITHUB_TOKEN` / `GH_TOKEN` | Token usado pelo `--atualizar` num repositório privado |
