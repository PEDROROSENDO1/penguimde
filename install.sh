#!/usr/bin/env bash
# ==============================================================================
# Script de Instalação do PenguinDE
# Compila todos os componentes em modo release e instala os binários no sistema.
# ==============================================================================

set -euo pipefail

# Cores para saída formatada
BOLD='\033[1m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

# Valores padrão de instalação
INSTALL_USER=false
CUSTOM_PREFIX=""

show_help() {
    echo -e "${BOLD}Uso:${NC} ./install.sh [OPÇÕES]"
    echo ""
    echo -e "${BOLD}Opções:${NC}"
    echo -e "  --user              Instala apenas para o usuário atual em ~/.local (não requer sudo/root)"
    echo -e "  --prefix <DIR>      Define um diretório de prefixo customizado (padrão: /usr/local)"
    echo -e "  -h, --help          Exibe esta mensagem de ajuda"
    echo ""
    echo -e "${BOLD}Exemplos:${NC}"
    echo -e "  sudo ./install.sh          # Instalação global do sistema em /usr/local"
    echo -e "  ./install.sh --user        # Instalação local sem necessidade de root"
}

# Parse argumentos de linha de comando
while [[ $# -gt 0 ]]; do
    case "$1" in
        --user)
            INSTALL_USER=true
            shift
            ;;
        --prefix)
            CUSTOM_PREFIX="$2"
            shift 2
            ;;
        -h|--help)
            show_help
            exit 0
            ;;
        *)
            echo -e "${RED}[ERRO] Opção desconhecida: $1${NC}" >&2
            show_help
            exit 1
            ;;
    esac
done

# Função para verificar se um caminho exige privilégios de root para escrita
needs_sudo() {
    local target="$1"
    while [ "$target" != "/" ] && [ ! -e "$target" ]; do
        target=$(dirname "$target")
    done
    [ ! -w "$target" ]
}

# Determina os caminhos de instalação de destino
if [ "$INSTALL_USER" = true ]; then
    PREFIX="${HOME}/.local"
    BIN_DIR="${PREFIX}/bin"
    APP_DIR="${PREFIX}/share/applications"
    SESSION_DIR="${PREFIX}/share/wayland-sessions"
    SUDO_CMD=""
elif [ -n "$CUSTOM_PREFIX" ]; then
    PREFIX="$CUSTOM_PREFIX"
    BIN_DIR="${PREFIX}/bin"
    APP_DIR="${PREFIX}/share/applications"
    SESSION_DIR="${PREFIX}/share/wayland-sessions"
    SUDO_CMD=""
    if needs_sudo "$PREFIX" && [ "$(id -u)" -ne 0 ]; then
        if command -v sudo >/dev/null 2>&1; then
            SUDO_CMD="sudo"
        fi
    fi
else
    PREFIX="/usr/local"
    BIN_DIR="${PREFIX}/bin"
    APP_DIR="${PREFIX}/share/applications"
    # Sessões do Wayland para Display Managers normalmente requerem /usr/share/wayland-sessions
    SESSION_DIR="/usr/share/wayland-sessions"
    SUDO_CMD=""
    if needs_sudo "$PREFIX" && [ "$(id -u)" -ne 0 ]; then
        if command -v sudo >/dev/null 2>&1; then
            SUDO_CMD="sudo"
        else
            echo -e "${RED}[ERRO] Instalação em /usr/local requer privilégios de superusuário (root ou sudo).${NC}" >&2
            echo -e "Dica: Execute com 'sudo ./install.sh' ou use './install.sh --user' para instalar na sua pasta de usuário." >&2
            exit 1
        fi
    fi
fi

echo -e "${BOLD}${BLUE}==============================================${NC}"
echo -e "${BOLD}${BLUE}      PenguinDE — Instalador Automatizado     ${NC}"
echo -e "${BOLD}${BLUE}==============================================${NC}"
echo -e "Diretório de Binários: ${GREEN}${BIN_DIR}${NC}"
echo -e "Diretório de Apps:     ${GREEN}${APP_DIR}${NC}"
echo -e "Diretório de Sessão:   ${GREEN}${SESSION_DIR}${NC}"
echo ""

# 1. Verificação do compilador Rust / Cargo
echo -e "${BOLD}[1/4] Verificando ambiente de desenvolvimento...${NC}"
if ! command -v cargo >/dev/null 2>&1; then
    echo -e "${RED}[ERRO] O gerenciador de pacotes 'cargo' não foi encontrado.${NC}" >&2
    echo -e "Por favor, instale o Rust (versão estável recente com suporte a Rust 2024):" >&2
    echo -e "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
    exit 1
fi

RUST_VER=$(rustc --version 2>/dev/null || echo "desconhecido")
echo -e "  → Rust detectado: ${GREEN}${RUST_VER}${NC}"

# Verifica se o compositor rpila / pila já está presente
if command -v pila >/dev/null 2>&1 || command -v rpila >/dev/null 2>&1; then
    COMP_BIN=$(command -v pila 2>/dev/null || command -v rpila 2>/dev/null)
    echo -e "  → Compositor rpila detectado em: ${GREEN}${COMP_BIN}${NC}"
else
    echo -e "  ${YELLOW}→ ATENÇÃO: O binário do compositor 'pila' não foi detectado no PATH.${NC}"
    echo -e "    O PenguinDE requer o compositor rpila (pila). Consulte o INSTALLATION_GUIDE.md"
    echo -e "    para instruções sobre como compilar e instalar o pila."
fi

# 2. Compilação do workspace em modo release
echo ""
echo -e "${BOLD}[2/4] Compilando componentes do PenguinDE (--release)...${NC}"
echo -e "  Isso pode levar alguns minutos na primeira execução..."

cargo build --release --workspace

echo -e "  → ${GREEN}Compilação concluída com sucesso!${NC}"

# 3. Criação dos diretórios de destino
echo ""
echo -e "${BOLD}[3/4] Preparando diretórios de instalação...${NC}"
$SUDO_CMD mkdir -p "$BIN_DIR"
$SUDO_CMD mkdir -p "$APP_DIR"
$SUDO_CMD mkdir -p "$SESSION_DIR"

# 4. Instalação dos binários e arquivos do sistema
echo ""
echo -e "${BOLD}[4/4] Instalando binários e arquivos de desktop...${NC}"

BINARIES=(
    "target/release/penguimde"
    "target/release/penguimde-settings"
    "target/release/penguimde-files"
    "target/release/penguimde-greeter"
)

for bin in "${BINARIES[@]}"; do
    if [ -f "$bin" ]; then
        name=$(basename "$bin")
        echo -e "  → Instalando ${BOLD}$name${NC} em ${BIN_DIR}/"
        $SUDO_CMD install -m 755 "$bin" "${BIN_DIR}/${name}"
    else
        echo -e "${RED}[ERRO] Binário compilado não encontrado: $bin${NC}" >&2
        exit 1
    fi
done

# Instala o script da sessão penguimde-session
if [ -f "extra/penguimde-session" ]; then
    echo -e "  → Instalando ${BOLD}penguimde-session${NC} em ${BIN_DIR}/"
    $SUDO_CMD install -m 755 "extra/penguimde-session" "${BIN_DIR}/penguimde-session"
fi

# Instala os arquivos .desktop das aplicações
if [ -d "extra/desktop" ]; then
    echo -e "  → Instalando arquivos .desktop em ${APP_DIR}/"
    for desktop_file in extra/desktop/penguimde-settings.desktop extra/desktop/penguimde-files.desktop; do
        if [ -f "$desktop_file" ]; then
            $SUDO_CMD install -m 644 "$desktop_file" "${APP_DIR}/"
        fi
    done

    # Instala o arquivo de sessão Wayland
    if [ -f "extra/desktop/penguimde.desktop" ]; then
        echo -e "  → Instalando sessão Wayland em ${SESSION_DIR}/"
        $SUDO_CMD install -m 644 "extra/desktop/penguimde.desktop" "${SESSION_DIR}/penguimde.desktop"
    fi
fi

# Atualiza base de dados do desktop se as ferramentas estiverem disponíveis
if command -v update-desktop-database >/dev/null 2>&1; then
    $SUDO_CMD update-desktop-database "$APP_DIR" 2>/dev/null || true
fi

echo ""
echo -e "${BOLD}${GREEN}==============================================${NC}"
echo -e "${BOLD}${GREEN}  PenguinDE foi instalado com sucesso!       ${NC}"
echo -e "${BOLD}${GREEN}==============================================${NC}"
echo ""
echo -e "Binários instalados:"
echo -e "  • ${BOLD}penguimde${NC}           (Shell principal: bar, dock, launcher, overview)"
echo -e "  • ${BOLD}penguimde-settings${NC}  (Painel de configurações do sistema e temas)"
echo -e "  • ${BOLD}penguimde-files${NC}     (Gerenciador de arquivos ultra-leve)"
echo -e "  • ${BOLD}penguimde-greeter${NC}   (Tela de login para greetd/display managers)"
echo -e "  • ${BOLD}penguimde-session${NC}   (Script de inicialização da sessão Wayland)"
echo ""
echo -e "Para iniciar o PenguinDE:"
echo -e "  1. Diretamente pelo terminal/TTY: execute ${BOLD}penguimde-session${NC}"
echo -e "  2. Pelo gerenciador de login (GDM/SDDM/greetd): selecione ${BOLD}PenguinDE${NC} na lista de sessões."
echo ""
echo -e "Para usar a tela de login gráfica sobre o greetd, execute:"
echo -e "  sudo ${BOLD}./extra/greetd/install-greeter.sh${NC}"
echo ""
echo -e "Para mais detalhes e configuração de atalhos, consulte o arquivo ${BOLD}INSTALLATION_GUIDE.md${NC}."
