#!/bin/sh
# ==============================================================================
# Install the PenguinDE graphical greeter for greetd.
#
# Run as root from anywhere:
#   sudo extra/greetd/install-greeter.sh
#
# It installs:
#   /usr/local/bin/penguimde-greeter            (if target/release exists)
#   /usr/local/bin/penguimde-greeter-session    (rpila launcher wrapper)
#   /etc/greetd/penguimde-greeter.toml          (minimal rpila config)
#   /etc/greetd/config.toml                     (greetd default session)
#
# The previous greetd config is backed up next to it. greetd is NOT restarted:
# restarting it would terminate the current graphical session. Log out or
# reboot to activate the new greeter.
# ==============================================================================
set -eu

if [ "$(id -u)" -ne 0 ]; then
    echo "Execute como root: sudo $0" >&2
    exit 1
fi

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="$PREFIX/bin"
GREETD_DIR="/etc/greetd"

if [ ! -d "$GREETD_DIR" ]; then
    echo "greetd não está instalado (falta $GREETD_DIR)." >&2
    exit 1
fi
if ! command -v greetd >/dev/null 2>&1; then
    echo "O daemon greetd não foi encontrado no PATH." >&2
    exit 1
fi

# Install a freshly built greeter when the workspace was compiled here.
if [ -x "$REPO_ROOT/target/release/penguimde-greeter" ]; then
    install -Dm755 "$REPO_ROOT/target/release/penguimde-greeter" "$BIN_DIR/penguimde-greeter"
fi
if [ ! -x "$BIN_DIR/penguimde-greeter" ] && ! command -v penguimde-greeter >/dev/null 2>&1; then
    echo "penguimde-greeter não encontrado. Rode 'cargo build --release' e depois './install.sh'." >&2
    exit 1
fi

if ! command -v pila >/dev/null 2>&1 && [ ! -x /usr/local/bin/pila ]; then
    echo "O compositor pila não foi encontrado (instale o rpila primeiro)." >&2
    exit 1
fi

install -Dm755 "$SCRIPT_DIR/penguimde-greeter-session" "$BIN_DIR/penguimde-greeter-session"
install -Dm644 "$SCRIPT_DIR/penguimde-greeter.toml" "$GREETD_DIR/penguimde-greeter.toml"

# The greeter starts penguimde-session by default; install the launcher from
# the repository too, so this script does not depend on a previous install.sh.
if [ -f "$REPO_ROOT/extra/penguimde-session" ]; then
    install -Dm755 "$REPO_ROOT/extra/penguimde-session" "$BIN_DIR/penguimde-session"
fi

if [ -f "$GREETD_DIR/config.toml" ]; then
    backup="$GREETD_DIR/config.toml.bak.$(date +%Y%m%d-%H%M%S)"
    cp -a "$GREETD_DIR/config.toml" "$backup"
    echo "Backup do greetd: $backup"
fi

cat > "$GREETD_DIR/config.toml" <<EOF
# Managed by the PenguinDE greeter installer.
# The graphical greeter runs inside a minimal rpila compositor; after a
# successful login greetd starts the user's Wayland session.
[terminal]
vt = 1
switch = true

[general]
source_profile = true

[default_session]
command = "$BIN_DIR/penguimde-greeter-session"
user = "greeter"
EOF

if ! id greeter >/dev/null 2>&1; then
    echo "O usuário 'greeter' não existe; o pacote greetd deveria criá-lo." >&2
    exit 1
fi

# DRM/KMS access on the greeter VT. logind normally grants this through the
# PAM session; the video group is the fallback used by many graphical greeters.
if ! id -nG greeter | tr ' ' '\n' | grep -qx video; then
    if command -v usermod >/dev/null 2>&1; then
        usermod -aG video greeter
        echo "Usuário 'greeter' adicionado ao grupo video."
    fi
fi

echo
echo "PenguinDE greeter instalado."
echo "Faça logout ou reinicie para o greetd usar a nova tela de login."
if command -v pila >/dev/null 2>&1; then
    echo "Validando a configuração do compositor do greeter:"
    pila --check-config --config "$GREETD_DIR/penguimde-greeter.toml"
fi
