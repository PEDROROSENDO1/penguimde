# AGENTS.md — PenguinDE

Guia oficial de arquitetura e boas práticas do **PenguinDE** (rodando sobre o compositor **rpila**).
Objetivo: ambiente desktop modular, leve, sem código legado, sem duplicação e sem overengineering.

## 1. Estrutura do Workspace

```text
penguimde/
├── Cargo.toml                  # [workspace], edition = "2024", resolver = "3"
├── crates/
│   ├── penguimde-core/         # Dados, config.toml, theme.ron, IPC e integração rpila (SEM iced/wayland)
│   └── penguimde-ui/           # Sistema de design, estilos Iced e componentes compartilhados (Shell + Apps)
└── apps/
    ├── penguimde-shell/        # Shell principal (binário `penguimde`: top_bar, dock, launcher, control_center)
    ├── penguimde-settings/     # Configurações do sistema e aparência
    ├── penguimde-files/        # Gerenciador de arquivos
    └── penguimde-greeter/      # Tela de login (compatível com greetd)
```

## 2. Regras de Organização

1. **Estilização única em `penguimde-ui`:**
   - Todos os tokens visuais ficam em `ThemeTokens` (`crates/penguimde-core/src/theme.rs`), persistidos em `~/.config/penguimde/theme.ron`.
   - Todas as funções de estilo Iced (`glass_panel`, `card_surface`, `primary_button`, `styled_input`, etc.) e componentes compartilhados moram em `crates/penguimde-ui`.
   - Apps e Shell consomem `penguimde-ui` para garantir identidade visual única.
2. **Isolamento de responsabilidades:**
   - `penguimde-core` nunca depende de `iced` nem de `wayland-client`.
   - `penguimde-ui` nunca depende de lógica de compositor (`rpila`), `layer-shell` ou regras de negócio de um único app.
3. **Dependências:**
   - Sempre adicionar novos crates usando `cargo add` no membro apropriado para manter versões atualizadas e enxutas.
4. **Falhas seguras em I/O:**
   - Ao ler `.toml` ou `.ron`, nunca usar `unwrap()`/`panic!`; logar em `stderr` e usar `Default`.
