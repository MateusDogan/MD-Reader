# MD Reader (Leitor MD)

Leitor de Markdown leve e nativo, em Rust, para Windows e Linux (Debian).
Sem Electron, sem Tauri, sem webview: a interface é desenhada pela GPU com
[egui](https://github.com/emilk/egui). O binário de release tem cerca de 7 MB.

## Recursos

- Renderiza CommonMark com tabelas, listas e blocos de código com cores (`syntect`).
- Abas, uma por arquivo. Abrir um arquivo que já está aberto só ativa a aba dele.
- **Ctrl+Tab em ordem de uso recente**, como no Firefox: segure o Ctrl e aperte Tab.
  Um Ctrl+Tab rápido alterna entre as duas últimas abas usadas.
- Instância única: abrir outro `.md` (por duplo clique, por exemplo) vira uma aba
  na janela que já está aberta.
- Recarrega sozinho quando o arquivo é salvo em outro editor.
- Arrastar e soltar arquivos.
- Visual em tons quentes, no estilo do app do Claude: barra lateral com as abas
  (pode ser escondida), barra superior com menu, voltar/avançar, nome e caminho do arquivo.
- Configurações (engrenagem ou `Ctrl+,`): tema (sistema, claro ou escuro), cor de
  destaque, tamanho e largura do texto, e **atalhos personalizáveis**. Tudo fica salvo
  entre sessões.

## Atalhos

Os atalhos abaixo são os padrões; todos podem ser trocados em Configurações → Atalhos.

| Atalho | Ação |
|---|---|
| `Ctrl+O` | Abrir arquivos |
| `Ctrl+W` | Fechar a aba atual (durante o Ctrl+Tab, fecha a aba destacada) |
| `F5` | Recarregar |
| `Ctrl+B` | Mostrar/ocultar a barra lateral |
| `Alt+←` / `Alt+→` | Voltar / avançar no histórico de abas |
| `Ctrl+PageDown` / `Ctrl+PageUp` | Próxima / anterior na ordem da barra |
| `Ctrl+,` | Configurações |
| `Ctrl+D` | Fechar o programa |

Fixos:

| Atalho | Ação |
|---|---|
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Percorrer as abas por uso recente; soltar o Ctrl confirma, `Esc` cancela |
| `Ctrl+1` … `Ctrl+8`, `Ctrl+9` | Ir para a aba N / para a última |
| Botão do meio na aba | Fechar a aba |

## Compilar

### Windows

É preciso ter o Rust instalado (`rustup`). Este projeto foi montado com a toolchain
`stable-x86_64-pc-windows-gnu` e com o WinLibs (MinGW), que fornece o `dlltool`.
Com a toolchain MSVC também funciona, se o Visual Studio Build Tools estiver instalado.

```powershell
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-gnu
winget install BrechtSanders.WinLibs.POSIX.UCRT
```

Para compilar, instalar em `%LOCALAPPDATA%\Programs\LeitorMD` e registrar no "Abrir com":

```powershell
.\atualizar.ps1
```

Para tornar o leitor o app padrão de `.md`, use Configurações → Aplicativos padrão
(o Windows 11 não deixa um programa fazer isso sozinho):

```powershell
Start-Process "ms-settings:defaultapps?registeredAppUser=LeitorMD"
```

### Debian

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libgl1-mesa-dev \
  libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgtk-3-dev
cargo build --release
./target/release/leitor_md exemplos/exemplo.md
```

## Testes

```powershell
cargo test
```

## Variáveis de ambiente

| Variável | Efeito |
|---|---|
| `LEITOR_NOVA_JANELA` | Abre uma janela independente, sem passar os arquivos para a já aberta |
| `LEITOR_LOG=<arquivo>` | Grava no arquivo as teclas recebidas (diagnóstico de atalhos) |
