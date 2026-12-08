# Guia de Instalação do PenguinDE & Compositor rpila (pila)

Este guia apresenta o passo a passo completo para instalar, configurar e executar o ambiente desktop **PenguinDE** em conjunto com o compositor Wayland **rpila** (`pila`).

---

## Sumário

1. [Visão Geral da Arquitetura](#1-visão-geral-da-arquitetura)
2. [Pré-requisitos e Dependências do Sistema](#2-pré-requisitos-e-dependências-do-sistema)
3. [Passo 1: Instalação do Compositor rpila (pila)](#3-passo-1-instalação-do-compositor-rpila-pila)
4. [Passo 2: Compilação e Instalação do PenguinDE](#4-passo-2-compilação-e-instalação-do-penguimde)
   - [Opção A: Instalação Automatizada (install.sh)](#opção-a-instalação-automatizada-installsh)
   - [Opção B: Instalação Manual](#opção-b-instalação-manual)
5. [Passo 3: Configuração da Integração (Pila + PenguinDE)](#5-passo-3-configuração-da-integração-pila--penguimde)
6. [Passo 4: Iniciando a Sessão do PenguinDE](#6-passo-4-iniciando-a-sessão-do-penguimde)
7. [Configurações do Usuário e Personalização](#7-configurações-do-usuário-e-personalização)
8. [Solução de Problemas (Troubleshooting)](#8-solução-de-problemas-troubleshooting)

---

## 1. Visão Geral da Arquitetura

O ecossistema do **PenguinDE** é composto por duas camadas principais e complementares:

* **Compositor Wayland (`rpila` / `pila`):** Um compositor stacking moderno desenvolvido em Rust baseado na biblioteca **Smithay**. É o responsável por gerenciar monitores, saídas de vídeo, janelas flutuantes, inputs de teclado/mouse e os protocolos Wayland (`wlroots layer-shell`, `xdg-shell`). O binário de controle e execução é o `pila`.
* **Shell & Aplicações PenguinDE:**
  - `penguimde`: O shell do desktop (barra superior, dock flutuante, lançador de aplicativos, visão geral/overview e central de controle/control center).
  - `penguimde-settings`: Painel de configurações do sistema, aparência e temas.
  - `penguimde-files`: Gerenciador de arquivos ultra-leve nativo em Rust.
  - `penguimde-greeter`: Tela de login compatível com o daemon `greetd`.
  - `penguimde-session`: Wrapper de inicialização da sessão Wayland.

---

## 2. Pré-requisitos e Dependências do Sistema

### 2.1. Toolchain Rust

O PenguinDE utiliza os recursos da **Edição Rust 2024**. Certifique-se de possuir o Rust atualizado:

```bash
# Se ainda não tiver o rustup instalado:
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Atualize para a versão estável mais recente:
rustup update stable
rustup default stable
```

### 2.2. Pacotes de Sistema por Distribuição

O PenguinDE e o compositor Pila necessitam de bibliotecas C para gráficos, Wayland, fontes e áudio. Instale as dependências para a sua distribuição:

#### Arch Linux / Manjaro / EndeavourOS
```bash
sudo pacman -S --needed \
    base-devel \
    git \
    pkgconf \
    wayland \
    wayland-protocols \
    libxkbcommon \
    libinput \
    libpulse \
    pipewire \
    pipewire-pulse \
    mesa \
    libglvnd \
    seatd \
    dbus
```

#### Ubuntu / Debian / Pop!_OS / Linux Mint
```bash
sudo apt update
sudo apt install -y \
    build-essential \
    git \
    pkg-config \
    libwayland-dev \
    wayland-protocols \
    libxkbcommon-dev \
    libinput-dev \
    libpulse-dev \
    libgl1-mesa-dev \
    libegl1-mesa-dev \
    libseat-dev \
    libdbus-1-dev
```

#### Fedora / RHEL
```bash
sudo dnf groupinstall "Development Tools" -y
sudo dnf install -y \
    git \
    pkgconf-pkg-config \
    wayland-devel \
    wayland-protocols-devel \
    libxkbcommon-devel \
    libinput-devel \
    pulseaudio-libs-devel \
    mesa-libGL-devel \
    mesa-libEGL-devel \
    libseat-devel \
    dbus-devel
```

---

## 3. Passo 1: Instalação do Compositor rpila (pila)

O `pila` (ou `rpila`) é o compositor Wayland que hospeda o PenguinDE.

### Método 1: Compilação via Código-Fonte (Recomendado para qualquer distribuição)

1. Clone o repositório oficial do compositor:
   ```bash
   git clone https://github.com/igalmarino/pila.git
   cd pila
   ```

2. Compile em modo release (otimizado):
   ```bash
   cargo build --release
   ```

3. Instale o binário `pila` no sistema:
   ```bash
   sudo install -m 755 target/release/pila /usr/local/bin/pila
   ```

4. Verifique a instalação:
   ```bash
   pila --help
   ```

### Método 2: Via AUR (Arch Linux)

Se você utiliza Arch Linux ou derivados com um AUR helper (como `yay` ou `paru`):

```bash
yay -S pila-git
```

---

## 4. Passo 2: Compilação e Instalação do PenguinDE

Clone ou acerte seu diretório no repositório do PenguinDE:

```bash
cd ~/Projects/penguimde
```

### Opção A: Instalação Automatizada (install.sh)

Criamos um instalador completo para automatizar a compilação e a cópia de todos os binários, lançadores `.desktop` e a sessão Wayland.

1. **Instalação no Sistema (Recomendada):**
   ```bash
   sudo ./install.sh
   ```
   *Instala os binários em `/usr/local/bin`, atalhos de apps em `/usr/local/share/applications` e a entrada de sessão em `/usr/share/wayland-sessions`.*

2. **Instalação Local (Usuário sem root):**
   ```bash
   ./install.sh --user
   ```
   *Instala em `~/.local/bin` e `~/.local/share/applications`.*

---

### Opção B: Instalação Manual

Se preferir compilar e instalar manualmente cada componente:

1. **Compilar todos os crates do workspace:**
   ```bash
   cargo build --release --workspace
   ```

2. **Instalar os binários executáveis em `/usr/local/bin`:**
   ```bash
   sudo install -m 755 target/release/penguimde /usr/local/bin/
   sudo install -m 755 target/release/penguimde-settings /usr/local/bin/
   sudo install -m 755 target/release/penguimde-files /usr/local/bin/
   sudo install -m 755 target/release/penguimde-greeter /usr/local/bin/
   sudo install -m 755 extra/penguimde-session /usr/local/bin/
   ```

3. **Instalar os arquivos de atalho `.desktop`:**
   ```bash
   sudo install -d /usr/local/share/applications
   sudo install -m 644 extra/desktop/penguimde-settings.desktop /usr/local/share/applications/
   sudo install -m 644 extra/desktop/penguimde-files.desktop /usr/local/share/applications/
   ```

4. **Instalar a sessão Wayland (para Display Managers):**
   ```bash
   sudo install -d /usr/share/wayland-sessions
   sudo install -m 644 extra/desktop/penguimde.desktop /usr/share/wayland-sessions/
   ```

---

## 5. Passo 3: Configuração da Integração (Pila + PenguinDE)

Para que o compositor `pila` inicialize automaticamente o shell do PenguinDE e vincule as teclas de atalho (Super, Super+Tab, controle de volume, etc.) ao `penguimde`, configure o arquivo de configuração do Pila.

Crie ou edite o arquivo `~/.config/pila/config.toml`:

```bash
mkdir -p ~/.config/pila
nano ~/.config/pila/config.toml
```

Adicione o seguinte conteúdo de configuração integrada:

```toml
# ==============================================================================
# Configuração do Pila para o PenguinDE (~/.config/pila/config.toml)
# ==============================================================================

# Inicialização automática do shell PenguinDE ao iniciar o compositor
[autostart]
exec = [
    "penguimde"
]

# Regras de camada para desativar blur/opacidade indesejada em overlays
[[layer-rule]]
namespace = "penguimde-control-center"
blur = false

[[layer-rule]]
namespace = "penguimde-menu"
blur = false

# Configurações de teclado e atalhos
[bindings]
# Abrir / fechar lançador de aplicativos do PenguinDE
"Super" = "exec penguimde --toggle-launcher"

# Visão Geral de Janelas e Áreas de Trabalho (Overview)
"Super+Tab" = "exec penguimde --toggle-overview"

# Abrir / fechar Central de Controle (Notificações, Áudio, Wi-Fi, Brilho)
"Super+a" = "exec penguimde --toggle-control-center"

# Abrir o Gerenciador de Arquivos do PenguinDE
"Super+e" = "exec penguimde-files"

# Abrir as Configurações do Sistema
"Super+i" = "exec penguimde-settings"

# Controle de Volume de Áudio
"XF86AudioRaiseVolume" = "exec penguimde --volume-up"
"XF86AudioLowerVolume" = "exec penguimde --volume-down"
"XF86AudioMute"        = "exec penguimde --mute"

# Controle de Brilho da Tela
"XF86MonBrightnessUp"   = "exec penguimde --brightness-up"
"XF86MonBrightnessDown" = "exec penguimde --brightness-down"

# Atalhos padrão de gerenciamento de janelas do Pila
"Super+q" = "close"
"Super+f" = "fullscreen"
"Super+m" = "maximize"

# Alternância de Áreas de Trabalho
"Super+1" = "workspace 1"
"Super+2" = "workspace 2"
"Super+3" = "workspace 3"
"Super+4" = "workspace 4"

# Mover janela focada para outra Área de Trabalho
"Super+Shift+1" = "move-to-workspace 1"
"Super+Shift+2" = "move-to-workspace 2"
"Super+Shift+3" = "move-to-workspace 3"
"Super+Shift+4" = "move-to-workspace 4"
```

---

## 6. Passo 4: Iniciando a Sessão do PenguinDE

### Opção 1: Inicialização Direta pelo TTY (Terminal)

Faça login em um TTY limpo (`Ctrl + Alt + F3`) e execute o comando:

```bash
penguimde-session
```

*O script `penguimde-session` configura as variáveis de ambiente necessárias (`XDG_CURRENT_DESKTOP=PenguinDE`, backends Wayland) e inicia o compositor `pila` com o shell.*

### Opção 2: Pelo Gerenciador de Login (GDM, SDDM, LightDM)

Após rodar o `./install.sh`, o arquivo `penguimde.desktop` estará presente em `/usr/share/wayland-sessions/`.
1. Reinicie seu display manager ou faça logout da sessão atual.
2. Na tela de login, clique no ícone de seleção de sessão (geralmente uma engrenagem).
3. Selecione **PenguinDE**.
4. Insira sua senha e entre no sistema.

### Opção 3: Usando o `penguimde-greeter` com `greetd`

O `penguimde-greeter` é um cliente Wayland: ele **não** pode ser executado diretamente pelo greetd em um VT vazio, porque não existe compositor para desenhar a janela. A integração correta usa o `pila` em modo greeter, com uma configuração mínima e sem atalhos/autostart, e o `penguimde-greeter` como único cliente.

O instalador dedicado faz isso automaticamente e com backup da configuração atual:

```bash
# 1. Compile e instale os binários do PenguinDE
cargo build --release
sudo ./install.sh

# 2. Instale a integração com o greetd
sudo ./extra/greetd/install-greeter.sh

# 3. Saia da sessão ou reinicie para o greetd carregar a nova tela
```

Ele instala:

* `/usr/local/bin/penguimde-greeter-session` — wrapper que inicia o `pila` com o config mínimo do greeter;
* `/etc/greetd/penguimde-greeter.toml` — compositor do login, com `default-bindings = false`, `autostart = []` e a janela do greeter em tela cheia;
* `/etc/greetd/config.toml` — aponta o `default_session` para o wrapper acima, com `user = "greeter"`.

O fluxo real é:

1. O greetd inicia `penguimde-greeter-session` como usuário `greeter` no VT 1.
2. O `pila` inicia com o config mínimo e abre o `penguimde-greeter` em tela cheia.
3. O greeter autentica via PAM pelo protocolo IPC do greetd (`$GREETD_SOCK`).
4. Após o sucesso, o greeter envia `start_session`, sai, e o wrapper encerra o compositor do greeter.
5. O greetd inicia a sessão do usuário autenticado (`penguimde-session` ou `pila`).

Se quiser um comando de sessão diferente, defina `PENGUIMDE_SESSION_CMD` no ambiente do greetd. Por padrão o greeter usa `penguimde-session` quando instalado e cai para `pila` caso contrário.

---

## 7. Configurações do Usuário e Personalização

As preferências do PenguinDE são persistidas em formato declarativo no diretório `~/.config/penguimde/`:

* **`~/.config/penguimde/config.toml`:**
  - Altura e formato do relógio na Top Bar.
  - Tamanho dos ícones, auto-ocultamento e aplicativos fixados na Dock.
  - Papel de parede da área de trabalho.

  *Exemplo:*
  ```toml
  [top_bar]
  height = 30
  show_clock_seconds = false

  [dock]
  icon_size = 46
  auto_hide = true
  pinned_apps = [
      "penguimde-files",
      "penguimde-settings"
  ]

  [desktop]
  wallpaper_path = "/usr/share/backgrounds/default.jpg"
  ```

* **`~/.config/penguimde/theme.ron`:**
  - Sistema de tokens de design (cores de destaque, transparência das superfícies de vidro/glass, raios de borda, espaçamentos e fontes como Inter e Geist).
  - É gerenciado visualmente através do aplicativo **Configurações** (`penguimde-settings`).

---

## 8. Solução de Problemas (Troubleshooting)

### 1. "Compositor 'pila' não encontrado no PATH"
- Certifique-se de que compilou e instalou o `pila` em `/usr/local/bin` ou `~/.local/bin`.
- Adicione o diretório ao seu `PATH` se necessário:
  ```bash
  export PATH="$HOME/.local/bin:/usr/local/bin:$PATH"
  ```

### 2. Mensagens do compositor `pila msg` falhando
- Verifique se a variável de ambiente `XDG_RUNTIME_DIR` está definida e com permissões `0700`:
  ```bash
  echo "$XDG_RUNTIME_DIR"
  ls -la "$XDG_RUNTIME_DIR"
  ```

### 3. Tela preta ou erro com GPUs NVIDIA
- Utilize os módulos DRM ativados (`nvidia_drm.modeset=1` nos parâmetros do kernel).
- Para renderização Wayland com EGLStreams/GBM, certifique-se de ter os pacotes `egl-wayland` e drivers proprietários 535+.

### 4. Áudio ou controle de volume não responde
- O PenguinDE utiliza integração com `libpulse` / `pipewire-pulse`.
- Certifique-se de que o PipeWire/PulseAudio esteja ativo:
  ```bash
  systemctl --user status pipewire pipewire-pulse
  ```

### 5. Recarregar o Shell sem fechar aplicações
- Se fizer alterações de configuração ou tema, recarregue o shell instantaneamente:
  ```bash
  penguimde --reload
  ```
- Para fechar o shell:
  ```bash
  penguimde --quit
  ```
