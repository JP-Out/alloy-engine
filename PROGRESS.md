# Progresso do Alloy Engine

## Etapa 01 · Fundação verificada

- Arquitetura aprovada. Workspace Rust com `alloy-core` independente e shell Tauri no Arch Linux. React, TypeScript, Vite, Tailwind e duas primitivas de UI sustentam o cabeçalho e a prova de integração.
- Inventário A50/VATA simulado, três operações IPC permitidas e uma preferência local de tema com migração SQLite. Os três modos de decoração estão representados na política interna. A fundação usa Automático.
- Build debug e release, 11 testes Rust, análise estática e ciclo de tema verificados no Arch/Hyprland com WebKitGTK real. A medição inicial está em [TESTING.md](TESTING.md).
## Etapa 02 · Home e navegação verificadas

- A Home usa um inventário simulado no IPC v2, ordenação A–Z e grade/lista persistidas na migração 002. O cabeçalho compartilhado conserva tema e decoração adaptativa.
- A sidebar contextual abre os destinos iniciais de A50 e VATA, com retorno ao card e à rolagem anterior. Os destinos de dispositivo são provisórios. As duas imagens são ilustrações genéricas, com as fotos oficiais condicionadas à autorização de uso.
- WebKitGTK real verificado nos dois temas e nas três resoluções de referência. Testes e medição de CPU, RSS e PSS em [TESTING.md](TESTING.md).
## Etapa 03 · Configurações globais

- Página contínua com sete categorias, navegação que acompanha a rolagem e catálogos pt-BR/en. Tema, visualização, animações, preferências da Home e política de janela ligadas ao aplicativo.
- Migração 003 compatível com as duas anteriores. Preferências globais e exceções, renomeação por identidade, acesso intencional e ordem local. Importação versionada com prévia e associação explícita, exportação atômica e restauração confirmada.
- Linux usa seletor de arquivo GTK e valida o host antes do fechamento na bandeja. Autostart e início minimizado dependem de empacotamento e integração da sessão. Preferências de notificações, geometria e prévia RGB aguardam telemetria e renderer reais.
- A etapa seguinte de integração Linux depende de solicitação própria. Resultados e condições dos ensaios estão em [TESTING.md](TESTING.md).

Comandos e resultados de validação em [README.md](README.md) e [TESTING.md](TESTING.md).
