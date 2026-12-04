# Progresso do Alloy Engine

## Etapa 01 · Fundação verificada

- Arquitetura aprovada. Workspace Rust com `alloy-core` independente e shell Tauri no Arch Linux. React, TypeScript, Vite, Tailwind e duas primitivas de UI sustentam o cabeçalho e a prova de integração.
- Inventário A50/VATA simulado, três operações IPC permitidas e uma preferência local de tema com migração SQLite. Os três modos de decoração estão representados na política interna. A fundação usa Automático.
- Build debug e release, 11 testes Rust, análise estática e ciclo de tema verificados no Arch/Hyprland com WebKitGTK real. A medição inicial está em [TESTING.md](TESTING.md).
## Etapa 02 · Home e navegação verificadas

- A Home usa um inventário simulado no IPC v2, ordenação A–Z e grade/lista persistidas na migração 002. O cabeçalho compartilhado conserva tema e decoração adaptativa.
- A sidebar contextual abre os destinos iniciais de A50 e VATA, com retorno ao card e à rolagem anterior. Os destinos de dispositivo são provisórios. As duas imagens são ilustrações genéricas, com as fotos oficiais condicionadas à autorização de uso.
- WebKitGTK real verificado nos dois temas e nas três resoluções de referência. Testes e medição de CPU, RSS e PSS em [TESTING.md](TESTING.md).
- Configurações globais definitivas e integrações físicas ficam nas próximas etapas de [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md).

Comandos e resultados de validação em [README.md](README.md) e [TESTING.md](TESTING.md).
