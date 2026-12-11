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
- Integrada na main pelo PR #2. Resultados e condições dos ensaios em [TESTING.md](TESTING.md).

## Etapa 04 · Núcleo de integração Linux

- Inventário real padrão em Linux, com catálogo passivo, supervisão udev e Home no IPC v3. Cenários simulados mantidos em modo explícito.
- Bancada confirmou A50 e VATA, ambos com acesso negado ao hidraw, e Game, Chat e microfone no grafo PipeWire da base A50. Sem serial USB, as identidades reais ficam restritas à sessão. Telemetria HID e ajustes de áudio seguem bloqueados.
- A revisão do PR #3 separou a geração HID da conexão USB, protegeu o vínculo PipeWire contra reutilização de índices e acrescentou recuperação conservadora após falha de monitor.
- A segunda revisão do PR #3 acrescentou recuperação do primeiro vínculo de áudio com evidência parcial verificável, inclusive quando um nó aparece antes de seu cartão.
- Verificações e limites da etapa em [TESTING.md](TESTING.md#integração-linux--etapa-04). Os controles de áudio e do headset dependem da Etapa 05 e de autorização própria.

Comandos e resultados de validação em [README.md](README.md) e [TESTING.md](TESTING.md).

## Etapa 05 · ASTRO A50 em implementação

- Controles e Configurações ligados aos contratos ASTRO e a cenários de demonstração. O observador PipeWire publica ganho linear e mute dos três nós verificados com uma instância de áudio própria. Os controles reais de escrita e o medidor seguem bloqueados.
- Os Gates A e B verificaram a regra temporária, o firmware da base e o estado do fone desligado. A regra foi removida e as ACLs foram comparadas com as originais. As leituras que exigem o fone ativo ficam pendentes de outro ensaio autorizado. O adaptador de bancada só é incluído em binários de teste. [Bancada e gates](TESTING.md#etapa-05--astro-a50-gen-4)
- A primeira revisão do PR #4 consolidou a fila dos controles ASTRO e vinculou as leituras PipeWire à instância que originou cada assinatura. As regressões cobrem ajustes concorrentes, ocultação da tela e respostas antigas após troca de perfil, rota ou geração USB. [Validação da revisão](TESTING.md#primeira-revisão-do-pr-4)

## Etapa 05.1 · Consolidação física

- O transporte confirmou firmware, bateria e ajustes nativos, com 72% na Home do Alloy. Sidetone e Noise Gate foram confirmados e restaurados em bancada e no aplicativo. A liberação por opt-in foi aprovada. As ACLs temporárias foram restauradas.
- Após corrigir a perda da associação observacional, os Gates C, D e E confirmaram ganhos, mute e balanço com restauração na bancada e no Alloy. A liberação exige opt-in por execução. [Gates e testes](TESTING.md#etapa-051--integração-física-do-astro)
- O Gate H confirmou a mudança volátil de alertas e a restauração dos ajustes e ACLs. O Gate I confirmou nível na interface e remoção da captura ao abrir Configurações. Ambos foram liberados por opt-in. As notificações reais aguardam identidade persistente comprovada. [Matriz de evidências](ASTRO_A50.md#etapa-051--matriz-de-evidências)

## Etapa 06 · Equalizador ASTRO A50 Gen 4 · concluída

- **Núcleo e biblioteca (06.1).** Cinco bandas com Q12 exato, cinco presets de fábrica, curva calculada, biblioteca SQLite na migração 004 e intercâmbio `.astroeq`. A curva é um modelo de visualização, sem medição do DSP.
- **Interface (06.2).** Modos Básico e Avançado, rascunho preservado, histórico, biblioteca com revisão otimista e seletor GTK com prévia. Validada no WebKitGTK real nos dois temas e em 1440 × 900, 1024 × 768 e 800 × 600.
- **Memória do headset (06.3 a 06.5).** Leitura GET dos três slots em dois bancos, com dupla leitura concordante. Ativação, aplicação volátil, renomeação elegível e restauração exigem opt-in, confirmação por releitura, backup durável e nenhuma retransmissão automática. Respostas ambíguas colocam a conexão USB em quarentena. [Gates da memória](TESTING.md#etapa-06--gates-da-memória-astro)
- **Gates físicos 1 a 5.** Identidade, leitura, ativação, ganho, frequência, Q12, nome do slot 02 e recuperação confirmados em bancada e no aplicativo, com ACLs originais restauradas. A renomeação continua bloqueada nos slots com bytes opacos após o terminador. [Integração](TESTING.md#integração-dos-gates-1-a-5-no-alloy)
- **Gravação persistente (Gates 6A a 6C).** `SAVE_VALUES` foi confirmado em bancada e no aplicativo, com ida, restauração e dois ciclos de energia por fase. **Gravar no headset** exige `ALLOY_ASTRO_EQ_SAVE=enabled`, a base `40372.43` com o fone `39964.43`, o aceite dos riscos, seis bancos e dez pares nativos limpos e um registro `pending` durável. Brilho, desligamento automático, Dolby e campos não enumerados continuam fora da cobertura. [Gravação integrada](TESTING.md#integração-da-gravação-persistente-no-alloy)
- **Gate 7.** A comparação final somente GET encontrou os seis bancos, os bytes opacos e os dez pares nativos idênticos ao backup original. Falhas ao gravar registros aparecem na interface. Validado em 800 × 600 nos dois temas. [Gate 7](TESTING.md#gate-7--validação-e-consolidação-final)
- **Revisão independente.** Mudar de tela não interrompe a confirmação de um comando enviado. A gravação é recusada com troca pendente do slot em uso. Todo `pending` recebe um desfecho, inclusive `aborted_before_send`. Os bloqueios de recuperação persistem entre reinícios até a reconexão física. Uma alteração volátil posterior não substitui o backup original, minimizar a janela não descarta o resultado de uma operação enviada e falhas ao ler ou gravar bloqueios USB fecham as escritas e chegam à interface. O bloqueio é gravado antes de cada escrita física e removido só depois de um término sem problemas. A interoperabilidade `.astroeq` foi confirmada no Command Center para quatro presets de fábrica e um local, com quantização possível de larguras. [Revisão](TESTING.md#revisão-independente-do-pr-6)
- **Integração.** Integrada na main pelo PR #6, depois do CI e das revisões independentes. Limitações mantidas: curva calculada, renomeação bloqueada com bytes opacos, campos fora do `SAVE_VALUES`, STUDIO sem ensaio individual no Command Center e quarentena só de leitura dependente da gravação posterior do bloqueio. A próxima etapa planejada é a 06.6 (empacotamento e primeira Stable), seguida da Etapa 07 (VATA). Cada uma só começa com autorização.

## Etapa 06.6 · Empacotamento e primeira Stable · em implementação

- Política de canais, isolamento, segurança física compartilhada, pacote Arch, versionamento e releases consolidada em [RELEASE_POLICY.md](RELEASE_POLICY.md), com as decisões D1 a D6 do responsável. Incrementos, critérios e ordem (06.6.2 antes da 06.6.1) em [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md#etapa-066--empacotamento-e-primeira-release-stable).
- Ponto crítico: quarentenas e registros do EQ estão hoje no perfil do identifier e precisam passar a uma raiz por usuário, comum aos canais, antes de existir o canal Dev. Nada foi empacotado, instalado, movido ou liberado. `~/.local/share/alloy-stable/` fica preservado até identificar a origem.
- **06.6.2 · Segurança física compartilhada · concluída e integrada.** PR #9, merge `51a1e9b`, com os três checks aprovados no HEAD `0efaeac`. Revisão independente final aprovada; ajustes finais de durabilidade do marcador e documentação concluídos. Raiz `~/.local/state/alloy-engine/hardware/` pela base de contas, importação verificada dos legados, releitura sob a trava e espelhamento das quarentenas no legado da Stable. Trava por dispositivo em `/run/user/<UID>/alloy-engine/` para HID, memória do EQ, escritas PipeWire e medidor. Estados de preparação, falha e **Em uso** com **Tentar novamente**. Duas revisões corretivas: a segunda corrigiu a autoquarentena por bloqueio do próprio processo, o procedimento de conflito (`.resolved-`), a trava do medidor, o TOCTOU (acesso por descritores), o custo da aquisição e o marcador versão 2. A validação visual no WebKitGTK real corrigiu **Tentar novamente** (sem permissão IPC) e a apresentação dos controles bloqueados. I6 concluído sem escrita física, com medidor, sessão HID e leitura da memória do EQ (ACL temporária autorizada e removida). [Evidências](TESTING.md#segurança-física-compartilhada--0662) e [decisões de implementação](RELEASE_POLICY.md#detalhes-da-implementação-0662)
- **06.6.1 · Canal e isolamento · em revisão.** Sobreposição `tauri.dev.conf.json` com `com.alloyengine.desktop.dev` e **Alloy Engine Dev**, identidade única em `src-tauri/src/channel.rs` derivada da configuração, bandeja `alloy-engine-dev`, título e distintivo `DEV`. Instância única por canal por trava no diretório de execução do UID, com ativação pelo nome D-Bus `<identifier>.Instance`, decidida antes do Tauri. Classe no Hyprland igual ao identifier pelo nome do programa; `enableGTKAppId` medido e descartado. `npm run tauri dev` abre o Dev, e os builds Stable e Dev saem em diretórios distintos. Dois canais validados ao mesmo tempo no WebKitGTK real, sem alteração da segurança física e sem repetir o I6. A revisão corretiva do PR #10 confirmou e corrigiu quatro achados: dois barramentos, diretórios de saída, ativação durante a abertura e canal desconhecido. Também verificou o isolamento da renomeação e da ordem da Home. [Evidências](TESTING.md#canais-e-isolamento--0661) e [decisões](RELEASE_POLICY.md#detalhes-da-implementação-0661)
- Decisão D7 para a 06.6.3: remover a proposta de consentimentos globais e individuais da Stable. Capacidades elegíveis pelo perfil da release ficam disponíveis automaticamente; alterações comuns por ação explícita, gravação persistente com confirmação e aceite por operação. Manter as proteções físicas e o design vigente, com avisos contextuais. Política e critérios atualizados; implementação ainda não iniciada.
- Sequência seguinte: 06.6.3 após aprovação do CI da 06.6.1 e nova autorização, no mesmo PR #10 conforme o plano. Depois, Etapa 07 (Redragon VATA PRO) e Etapa 08 (integração e qualidade geral).
