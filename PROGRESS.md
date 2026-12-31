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
- Linux usa seletor de arquivo GTK e valida o host antes do fechamento na bandeja. Autostart e início minimizado foram implementados na REF-069. Preferências de notificações, geometria e prévia RGB aguardam telemetria e renderer reais.
- Integrada na main pelo PR #2. Resultados e condições dos ensaios em [TESTING.md](TESTING.md).

## Etapa 04 · Núcleo de integração Linux

- Inventário real padrão em Linux, com catálogo passivo, supervisão udev e Home no IPC v3. Cenários simulados mantidos em modo explícito.
- Bancada confirmou A50 e VATA, ambos com acesso negado ao hidraw, e Game, Chat e microfone no grafo PipeWire da base A50. Sem serial USB, as identidades reais ficam restritas à sessão. Telemetria HID e ajustes de áudio seguem bloqueados.
- A revisão do PR #3 separou a geração HID da conexão USB, protegeu o vínculo PipeWire contra reutilização de índices e acrescentou recuperação conservadora após falha de monitor.
- A segunda revisão do PR #3 acrescentou recuperação do primeiro vínculo de áudio com evidência parcial verificável, inclusive quando um nó aparece antes de seu cartão.
- Verificações e limites da etapa em [TESTING.md](TESTING.md#integração-linux--etapa-04). Os controles de áudio e do headset dependem da Etapa 05 e de autorização própria.

Comandos e resultados de validação em [docs/DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md) e [TESTING.md](TESTING.md).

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
- **Gravação persistente (Gates 6A a 6C).** `SAVE_VALUES` foi confirmado em bancada e no aplicativo, com ida, restauração e dois ciclos de energia por fase. **Gravar no headset** exige `ALLOY_ASTRO_EQ_SAVE=enabled`, a base `40372.43` com o fone `39964.43`, leituras concordantes dos seis bancos e dez pares nativos e um registro `pending` durável. Desde a REF-013/017, grava também o slot em uso e pede aceite só quando há outros ajustes pendentes. Brilho, desligamento automático, Dolby e campos não enumerados continuam fora da cobertura. [Gravação integrada](TESTING.md#integração-da-gravação-persistente-no-alloy)
- **Gate 7.** A comparação final somente GET encontrou os seis bancos, os bytes opacos e os dez pares nativos idênticos ao backup original. Falhas ao gravar registros aparecem na interface. Validado em 800 × 600 nos dois temas. [Gate 7](TESTING.md#gate-7--validação-e-consolidação-final)
- **Revisão independente.** Mudar de tela não interrompe a confirmação de um comando enviado. A gravação é recusada com troca pendente do slot em uso. Todo `pending` recebe um desfecho, inclusive `aborted_before_send`. Os bloqueios de recuperação persistem entre reinícios até a reconexão física. Uma alteração volátil posterior não substitui o backup original, minimizar a janela não descarta o resultado de uma operação enviada e falhas ao ler ou gravar bloqueios USB fecham as escritas e chegam à interface. O bloqueio é gravado antes de cada escrita física e removido só depois de um término sem problemas. A interoperabilidade `.astroeq` foi confirmada no Command Center para quatro presets de fábrica e um local, com quantização possível de larguras. [Revisão](TESTING.md#revisão-independente-do-pr-6)
- **Integração.** Integrada na main pelo PR #6, depois do CI e das revisões independentes. Limitações mantidas: curva calculada, renomeação bloqueada com bytes opacos, campos fora do `SAVE_VALUES`, STUDIO sem ensaio individual no Command Center e quarentena só de leitura dependente da gravação posterior do bloqueio. A próxima etapa planejada é a 06.6 (empacotamento e primeira Stable), seguida da Etapa 07 (VATA). Cada uma só começa com autorização.

## Etapa 06.6 · Empacotamento e primeira Stable · concluída

- Política de canais, isolamento, segurança física compartilhada, pacote Arch, versionamento e releases consolidada em [RELEASE_POLICY.md](RELEASE_POLICY.md), com as decisões D1 a D6 do responsável. Incrementos, critérios e ordem (06.6.2 antes da 06.6.1) em [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md#etapa-066--empacotamento-e-primeira-release-stable).
- Ponto crítico: quarentenas e registros do EQ estão hoje no perfil do identifier e precisam passar a uma raiz por usuário, comum aos canais, antes de existir o canal Dev. Nada foi empacotado, instalado, movido ou liberado. `~/.local/share/alloy-stable/` fica preservado até identificar a origem.
- **06.6.2 · Segurança física compartilhada · concluída e integrada.** PR #9, merge `51a1e9b`, com os três checks aprovados no HEAD `0efaeac`. Revisão independente final aprovada; ajustes finais de durabilidade do marcador e documentação concluídos. Raiz `~/.local/state/alloy-engine/hardware/` pela base de contas, importação verificada dos legados, releitura sob a trava e espelhamento das quarentenas no legado da Stable. Trava por dispositivo em `/run/user/<UID>/alloy-engine/` para HID, memória do EQ, escritas PipeWire e medidor. Estados de preparação, falha e **Em uso** com **Tentar novamente**. Duas revisões corretivas: a segunda corrigiu a autoquarentena por bloqueio do próprio processo, o procedimento de conflito (`.resolved-`), a trava do medidor, o TOCTOU (acesso por descritores), o custo da aquisição e o marcador versão 2. A validação visual no WebKitGTK real corrigiu **Tentar novamente** (sem permissão IPC) e a apresentação dos controles bloqueados. I6 concluído sem escrita física, com medidor, sessão HID e leitura da memória do EQ (ACL temporária autorizada e removida). [Evidências](TESTING.md#segurança-física-compartilhada--0662) e [decisões de implementação](RELEASE_POLICY.md#detalhes-da-implementação-0662)
- **06.6.1 · Canal e isolamento · concluída e integrada.** Sobreposição `tauri.dev.conf.json` com `com.alloyengine.desktop.dev` e **Alloy Engine Dev**, identidade única em `src-tauri/src/channel.rs` derivada da configuração, bandeja `alloy-engine-dev`, título e distintivo `DEV`. Instância única por canal por trava no diretório de execução do UID, com ativação pelo nome D-Bus `<identifier>.Instance`, decidida antes do Tauri. Classe no Hyprland igual ao identifier pelo nome do programa; `enableGTKAppId` medido e descartado. `npm run tauri dev` abre o Dev, e os builds Stable e Dev saem em diretórios distintos. Dois canais validados ao mesmo tempo no WebKitGTK real, sem alteração da segurança física e sem repetir o I6. A revisão corretiva do PR #10 confirmou e corrigiu quatro achados: dois barramentos, diretórios de saída, ativação durante a abertura e canal desconhecido. Também verificou o isolamento da renomeação e da ordem da Home. [Evidências](TESTING.md#canais-e-isolamento--0661) e [decisões](RELEASE_POLICY.md#detalhes-da-implementação-0661)
- **06.6.3 · Capacidades sem variáveis · concluída e integrada (D7).** Perfil tipado `STABLE_PROFILE` em `src-tauri/src/capabilities.rs`, resolvido pelo canal compilado: a Stable libera leitura HID, controles nativos, ganhos e mute PipeWire, medidor, leitura, escrita volátil e gravação do EQ sem variáveis nem consentimento; o balanço (Experimental) fica fora e aparece bloqueado com motivo. Controles nativos e escritas do EQ exigem o firmware validado na Stable. Variáveis do Dev são ignoradas na Stable e registradas só pelo nome no diagnóstico; simulação e `simulate_eq_memory` recusados. Dev inalterado. Nenhuma mudança de transporte, escrita, `pending`, quarentena, trava ou confirmação da gravação. Validação visual no WebKitGTK real (Stable passiva e Dev simulado). Ensaio físico I7 concluído com autorização: Stable sem variáveis, ACL temporária restaurada, leituras, medidor, Sidetone 0 → 1 → 0 e Volume Game 100 → 99 → 100 por releitura, balanço recusado, nenhuma reaplicação na abertura ou reconexão e nenhum registro de segurança novo. A revisão corretiva final, sem nova bancada, descarta o firmware da memória ao perder a comunicação, reabrir a sessão ou perder o fone, relê o firmware antes de cada escrita volátil na Stable (preservando backups e registros), unifica o julgamento de firmware da interface e do worker com bloqueio que falha fechado, prova por transporte falso a ausência de relatórios modificadores na abertura, reconexão e observação, desabilita **Ler memória** com negação de acesso conhecida e mostra motivo próprio para firmware incompatível. [Evidências](TESTING.md#capacidades-sem-variáveis--0663) e [decisões](RELEASE_POLICY.md#detalhes-da-implementação-0663)
- **06.6.4 · Dados entre versões · concluída e integrada.** Cópia do banco pela API de backup do SQLite (WAL incluído), dentro da transação da migração, em `backups/preferences-v<schema>-<UTC>.sqlite3` do canal, conferida, sincronizada e nunca sobrescrita. Migração recusada com `backup_failure` se a cópia falhar; banco mais novo preservado intacto com `newer_database` e mensagem que indica o retorno. Registros físicos desconhecidos já recusavam toda operação. Retorno documentado e exercitado com perfis descartáveis. [Detalhes](RELEASE_POLICY.md#detalhes-da-implementação-0664) e [testes](TESTING.md#dados-entre-versões-e-metadados--0664-e-0665)
- **06.6.5 · Versão e metadados · concluída e integrada.** `npm run version:check` no CI (manifestos, locks, `pkgver` quando existir e tag com seção no changelog), commit embutido pelo `build.rs`, versão, commit e canal na linha existente de **Sobre** (aprovação visual pendente, I10) e `CHANGELOG.md` com a seção _Não publicado_. A versão `0.1.0` e a tag ficam para o PR de release.
- **06.6.3 · encerramento.** As escritas nativas (Retorno de voz, Noise Gate e alertas) passaram a reler o par de firmware imediatamente antes do primeiro SET na Stable, como a memória do EQ.
- **Pendências não bloqueantes.** Adiadas para depois da v0.1.0: captura da mensagem de banco mais novo no tema claro e validação visual dos textos de firmware incompatível. Demais pendências em [RELEASE_POLICY.md](RELEASE_POLICY.md#11-decisões-registradas-e-pendências).
- **Integração do PR #10.** 06.6.1, 06.6.3, 06.6.4 e 06.6.5 integradas na main pelo merge `922ea75`, com os três checks aprovados no HEAD `4b4cd9a`.
- **06.6.6 · Pacote Arch · integrada (PR #12, merge `95af786`, três checks aprovados).** A revisão independente apontou que o `make-source.sh` usava o PKGBUILD do checkout; passou a ler PKGBUILD, versão e código da mesma referência (`5795206`). `packaging/arch/PKGBUILD` + `make-source.sh`, `.desktop`, ícones da marca 03B (original preservado), exemplo udev inativo e `NOTICE`. Pacote candidato `alloy-engine-0.1.0-1-x86_64.pkg.tar.zst` (4,05 MB) a partir do commit `147b359`, duas compilações em chroot limpo com payload idêntico. `namcap` e `ldd` sem pendências bloqueantes. Artefatos no arquivo privado do projeto, em `empacotamento/0.1.0-1-candidato/release/` com `SHA256SUMS`. Nada instalado, nenhuma tag criada. [Evidências](TESTING.md#pacote-arch--0666) e [detalhes](RELEASE_POLICY.md#5-empacotamento-inicial-para-arch-linux)
- **06.6.7 · Regra udev · integrada (PR #13, merge `dd90abd`, três checks aprovados no HEAD `3a35370`).** A regra de exemplo nunca casaria (`ATTRS` de ancestrais diferentes). Nova regra por `usb_id` (`70-alloy-engine.rules`), validada na bancada: ACL só no hidraw da interface 06 do ASTRO, demais nós inalterados, Stable leu 85% sem variável nem ACL manual, reconexão manteve o acesso e a remoção restaurou `root:root 600` após reconectar. Regra temporária removida, nenhum SET, nenhuma quarentena. Pacote passa a instalá-la em `/usr/lib/udev/rules.d/`. [Registro](TESTING.md#gate-da-regra-udev--0667)
- **06.6.8 · Primeira Stable v0.1.0 · publicada, aceite completo.** PR #14 integrado (merge `52e2a15`, três checks aprovados no PR, na `main` e na tag), tag anotada `v0.1.0` criada pelo responsável nesse commit. Pacote definitivo `alloy-engine-0.1.0-1-x86_64.pkg.tar.zst` (4.053.023 bytes, SHA256 `6df195a06450b87c6464577fdf3bf821cbe6ec4c999faba66fc56d87728f77f2`) compilado do checkout limpo da tag, duas compilações em chroot com payload idêntico, `namcap`/`ldd` sem pendências bloqueantes. Perfil anterior preservado em `~/.local/share/com.alloyengine.desktop.pre-v0.1.0/` (manifesto de 80 arquivos conferido), os 6 registros de recuperação reais importados para a raiz de segurança (`result: ok`, 0 conflitos), instalação por `pacman -U` e aceite no Arch/Hyprland sem escritas físicas. Regra udev provada após reconexão física da base e abertura pelo Rofi confirmada pelo responsável. A publicação da release privada foi aprovada. [Registro](TESTING.md#aceite-da-release-stable--etapa-066)
- **Adiadas para depois da v0.1.0.** Captura da mensagem de banco mais novo no tema claro, validação visual dos textos de firmware incompatível, autostart (I4), exclusão entre duas instâncias com hardware real (I6, opcional), assinatura dos artefatos e eventual release pública.
- **Release publicada.** `v0.1.0` no GitHub Releases (repositório privado, Latest), na tag `v0.1.0` (`52e2a15`), com o pacote e o `SHA256SUMS`. O SHA256 registrado pelo GitHub (`6df195a0…f77f2`) confere com o do pacote instalado.
- Sequência seguinte: Etapa 07 (Redragon VATA PRO, `v0.2.0`) e Etapa 08 (integração e qualidade geral), cada uma com autorização. A Etapa 07 começa pelo desdobramento em incrementos, sem código nem hardware antes da aprovação.

## Etapa 07.1 e 07.2 · VATA PRO em demonstração · integrada

- **07.1 · Núcleo.** Catálogo dos 19 efeitos, `fields_for(mode)` e geometria ABNT2 Full Size vivem em `alloy-core` (`vata.rs`, `keyboard.rs`) e chegam ao TypeScript como contrato e constantes geradas. Compatibilidade, domínio, leitura e validação de escrita são perguntas independentes por campo. Nenhum transporte HID.
- **07.2 · Interface.** Iluminação e Configurações do VATA PRO conforme o Figma, nos dois temas: prévia SVG calculada (Sólido, Spectrum e Surmount), toggle, catálogo, brilho, velocidade, direção, seletor HSV/HEX, paleta e Customizável com editor indisponível. Os controles só existem com `source === "simulation"` (canal Dev). Em inventário real, a tela mostra o estado indisponível, sem valores simulados. A única persistência nova é a preferência de representação do teclado, pelo mesmo caminho e revisão da renomeação (`set_device_keyboard`).
- Validado no WebKitGTK real (canal Dev, simulação, perfil XDG descartável) nos dois temas e em 1440 × 900, 1024 × 768 e 800 × 600. [Evidências e divergências](TESTING.md#vata-pro--iluminação-e-configurações-0712)
- Limites mantidos: nenhum relatório HID, ACL, udev, escrita física, editor por tecla, macros ou DEX. A 07.3 só começa com autorização.
- **Revisão corretiva do PR #17.** Brilho 0 em Spectrum apaga a prévia e reconcilia o interruptor, com restauração do último brilho positivo; sem leitura, a iluminação é "desconhecida" (sem interruptor). A identificação deixou de exibir constantes da bancada (ID e revisão USB indisponíveis até a 07.3). A prévia desenha a geometria que nomeia e declara pares ainda não suportados. Acessibilidade do catálogo, do campo de cor e do HEX corrigida. `npm run preview` não altera o checkout, descarta `ALLOY_*`, restringe `--fresh` ao perfil marcado e recusa `--no-build` de outro estado. [Evidências](TESTING.md#revisão-corretiva-do-pr-17)
- **Integração do PR #17.** Ajustes finais do script de preview já estavam em `e217e7c` (perfil alheio ou link recusado, registro vinculado ao SHA-256 do binário). Três checks aprovados, merge `733262d` em 12/12/2026.

## Etapa 07.3 e 07.4 · Identidade e leitura do VATA PRO · integrada

- **Agrupamento.** 07.3 e 07.4 seguem juntas, com autorização, na branch `feat/vata-secure-read`. Autorização física recebida: somente inspeção passiva de USB, udev e sysfs.
- **07.3 · Identidade.** Veredito no núcleo (`vata::identity`) por revisão `0105`, interfaces 00/01, nó único da interface 01, SHA-256 do descritor e coleção `ff1c:0092` analisada. Compatível, inconclusivo, incompatível (revisão, interface ou descritor), desconectado, acesso indisponível e ambíguo. Configurações mostram ID, revisão e porta USB observados. [Detalhes](REDRAGON_VATA_PRO.md#identidade-acesso-e-leitura-073-e-074)
- **Acesso.** Quem abre o hidraw da interface 01 recebe a digitação, e não há abertura exclusiva. ACL ou `uaccess` permanente rejeitado. Recomendado para a 07.6, sujeito a aprovação: auxiliar `setgid` mínimo com regra udev de grupo só nesse nó. O Alloy não altera permissões, e a leitura fica bloqueada como **acesso indisponível**. [Análise](REDRAGON_VATA_PRO.md#acesso-à-interface-01-e-isolamento)
- **07.4 · Leitura offline.** `03` e `05` × 3 com validação de tamanho, report, eco e status, campos confirmados decodificados e brutos preservados. Snapshot com geração da conexão e do nó, revisão e origem. Trava compartilhada Stable/Dev, leitura só por demanda (entrada, foco, reconexão e **Ler novamente** nos estados recuperáveis) e opt-in do Dev (`ALLOY_VATA_READ`). Stable não lê.
- **Interface.** Leitura confirmada em controles somente leitura com prévia calculada, valores brutos fora do domínio, campos em validação e mensagens por estado. Demonstração do Dev intacta e separada. Validado no WebKitGTK real. [Evidências](TESTING.md#vata-pro--identidade-e-leitura-073074)
- **Ensaio físico autorizado.** ACL temporária só no hidraw da interface 01, conferida pelo sysfs no mesmo comando elevado, leitura real Sólido / brilho 0 / `#FFFFFF` e revogação pela reconexão do cabo, com permissões idênticas às originais. Nenhuma escrita. [Registro](TESTING.md#vata-pro--identidade-e-leitura-073074)
- **Confirmação visual.** O responsável confirmou o teclado apagado, coerente com o brilho 0 lido. Efeito e cor vieram só da leitura, porque não são visíveis com brilho 0.
- **Integração.** PR #18, merge `5848663`, três checks aprovados.
- **Decisão de acesso (12/12/2026).** Aprovada a arquitetura do auxiliar `setgid` mínimo em Rust (grupo `alloy-hid`, regra udev restrita, operações semânticas fixas, falha fechada) para a 07.6, sem implementação antecipada. [Condições](REDRAGON_VATA_PRO.md#decisão-auxiliar-setgid-alternativa-b-aprovada-em-12122026)
- **Pendente.** Ressalvas da revisão, sem bloqueio: amostra `#FFFFFF` acinzentada no tema escuro pela opacidade de controle desativado (ajuste de design a decidir) e **Ler novamente** ausente com leitura real confirmada (texto ajustado; exibir o botão depende do Figma). Sem escritas, editor por tecla, macros ou firmware.

## Etapa 07.5 · Escritas e acesso definitivo do VATA PRO · integrada

- **Escopo autorizado (12/12/2026).** Escritas validadas e antecipação do auxiliar `setgid` da 07.6. A aprovação não cobre instalação do auxiliar, ACL, regra udev nem escritas físicas: cada uma tem gate próprio.
- **Núcleo.** Transação `01 → 06 → 02` só no slot 0 e nos domínios com evidência (seleção 4/6/12/20, brilho e velocidade no Spectrum, brilho 4/5 na Passagem Dupla, cor do Sólido), com digest do estado lido, releitura, preservação dos bytes não planejados e desfechos confirmado, recusado e não confirmado, sem nova tentativa. [Detalhes](REDRAGON_VATA_PRO.md#escritas-e-auxiliar-075)
- **Auxiliar `alloy-hid-helper`.** `setgid alloy-hid`, gramática fixa, sessão local ativa, endurecimento, serialização e limites próprios, verificação do nó aberto, relatórios de digitação descartados e diário sem dados de teclas. Instalação em `packaging/vata-helper/` e `scripts/vata-helper-dev.sh`, executada só no Dev com autorização (gate 6).
- **Aplicativo e interface.** Modo `ALLOY_VATA_READ=helper` sem fallback, `ALLOY_VATA_WRITE=enabled` só com auxiliar ou simulação, `apply_vata` semântico, registros `vata-recovery/` e quarentena da conexão após desfecho não confirmado. Sliders ao fim do gesto, cor pelo **Aplicar**, efeitos liberados e interruptor do Spectrum (estendido ao Sólido em 12/12/2026). Validado no WebKitGTK real em simulação e sem auxiliar. [Evidências e plano de bancada](TESTING.md#vata-pro--escritas-e-acesso-definitivo-075)
- **Bancada (12/12/2026).** Auxiliar instalado no Dev com autorização, regra aplicada só ao `hidraw1` (`root:alloy-hid 0660`), usuário comum sem acesso aos nós de digitação e leitura única pelo auxiliar: Sólido, brilho 0, `#FFFFFF`. Nenhuma escrita. [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 1 (12/12/2026).** Sólido → Spectrum → Sólido pela interface e pelo auxiliar, cada passo confirmado pela releitura, só o byte do efeito alterado e estado original restaurado byte a byte; registros `vata-recovery` e diário coerentes. [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 2 (12/12/2026).** Spectrum com brilho 0 → 5 → 4 → 5 → 0 pelo slider, cada passo confirmado e só o byte do brilho alterado; Sólido restaurado byte a byte após reabrir o app (seletor desabilitado com o Spectrum apagado, achado registrado). [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 3 (12/12/2026).** Spectrum velocidade 3 → 4 → 3 (com preparação de efeito e brilho 5), cada passo confirmado e só o byte da velocidade alterado; original restaurado byte a byte. Brilho do gate 2 confirmado visualmente pelo responsável. [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 4 (12/12/2026).** Sólido `#FFFFFF` → `#0000FF` → `#FFFFFF` pelo editor (com brilho 5 preparado via Spectrum), cada cor aplicada só no **Aplicar**/Enter e confirmada, só os bytes da cor alterados; original restaurado byte a byte. Visualmente, o branco apareceu vermelho no teclado e na prévia e o azul ficou fraco (pendência abaixo). [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 5 (12/12/2026).** Spectrum brilho 5: interruptor desligou (brilho 0) e religou em 5, cada passo confirmado e só o byte do brilho alterado; original restaurado byte a byte após reabrir o app. [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Gate 6 (12/12/2026).**
  - Auxiliar reinstalado (`ab1cbba3…`).
  - Brilho 0–5 do Sólido escrito, relido e visto.
  - Interruptor no Sólido e no Spectrum, e velocidade 3 → 4 → 3.
  - Aceitação: do Spectrum apagado e bloqueado, o original voltou byte a byte (`bc5b1ffc`) na mesma sessão, sem outro perfil nem edição de arquivos.
  - 25 alterações confirmadas.
  - Cor: o branco vai de dourado a vermelho com o brilho, e as misturas perdem azul e depois verde. Compatível com limite de alimentação ou de corrente, sem comprovação.
  - [Registro](TESTING.md#plano-de-bancada-a-autorizar-075)
- **Encerramento (12/12/2026).** Encerrada por decisão do responsável. Ficou aberta uma pendência, a velocidade sem confirmação visual, resolvida depois com o domínio 0–5 (ver abaixo). A causa da perda de cor física foi identificada depois: a porta USB original. Situação de cada item:
  - Brilho 1, 2 e 3 do Spectrum: **liberados e confirmados por releitura** (12/12/2026); a nota "Níveis liberados" saiu do brilho. Confirmados visualmente pelo responsável.
  - Bloqueio e restauração com a iluminação desligada: **rearquitetado** (12/12/2026). Uma regra de apagado no núcleo (Spectrum e Sólido), referência por slot (`vata-restore.json` v2) e `locked` no contrato, com recusa `lighting_off`. O estado original volta na mesma sessão pelo interruptor do Sólido, coberto por testes de alcançabilidade. A versão anterior exigia um perfil novo. Aceito em bancada no gate 6.
  - Prévia de cores neutras: **corrigida** (o branco aparecia vermelho).
  - Fidelidade da cor física: **causa identificada** (12/12/2026). A porta USB original (`3-3`, controlador Matisse) não alimentava as misturas de cor. Na porta `1-4` (chipset A320), todo o espectro aparece. Bytes, flag, software oficial, firmware, desgaste dos LEDs e limite do circuito estão descartados. O Alloy grava a cor correta, e as cores foram confirmadas a olho na porta nova (gate 6 breve).
  - Spectrum e níveis 1–5 confirmados visualmente. Interruptor confirmado a olho no Spectrum e no Sólido (gate 6).
  - Velocidade: **confirmada visualmente com 0–5** (12/12/2026). Na porta original, 3 e 4 eram indistinguíveis porque o Spectrum só mostrava blocos de vermelho e verde. Na porta nova, o gate 6 breve repetiu o ensaio com transições contínuas e 3 e 4 continuaram indistinguíveis; só se vê o piscar da reinicialização. Evidência estática (firmware 0105): no Spectrum, o período é `40 × (velocidade + 1)` tiques. O domínio seguro é 0–5, de 6 em diante o ciclo congela, e valor maior é mais lento.
- **Gate 6 breve na porta nova (12/12/2026).** Sólido branco nos brilhos 1 e 5, sete cores e laranja, Spectrum com velocidade 3 → 4 → 3 e interruptor. Foram 30 alterações confirmadas, incluindo as feitas pelo responsável. O estado final só difere da partida (Rainbow) no byte do efeito. Relato: cores, branco e interruptor corretos. Brilho 3–5 parece igual, coerente com a tabela do firmware (passos ×1,48 e ×1,34 contra ×2 de 1 a 3). Velocidade 3/4 continua imperceptível. [Registro](TESTING.md#gate-6-breve-na-porta-nova-12122026)
- **Revisão de segurança pós-encerramento (12/12/2026).** O auxiliar passou a manter o próprio bloqueio da conexão: grava o token em `vata.state` antes de qualquer envio, mantém o bloqueio em desfecho não confirmado ou interrompido e recusa `vata apply` com `quarantined` até a reconexão. O app reflete essa recusa como quarentena. Na revisão antes da integração, o bloqueio passou a ser da conexão USB (sobrevive à reenumeração do hidraw) e só sai com o desfecho registrado no diário. Coberto por testes de regressão. Instalado no Dev (`df0ab0eb…`, substituído depois por `51962293…` com a velocidade 0–5). [Registro](TESTING.md#bloqueio-da-conexão-no-próprio-auxiliar-075-revisão-de-segurança)
- **Velocidade 0–5 no Spectrum (12/12/2026, autorizada pelo responsável).** Domínio ampliado para os bytes 0–5. A tela mostra um nível que cresce com a rapidez (`speed_level`: `5 − byte` no Spectrum), por decisão do responsável; o byte gravado, o auxiliar e o diário continuam brutos. Auxiliar do Dev reinstalado (`51962293…`) e bancada curta executada: níveis 5 → 0 → 2 confirmados pela releitura, só `+2` alterado, estado final idêntico à partida. Relato do responsável: diferença de velocidade perceptível. Escrita validada. [Registro](TESTING.md#velocidade-05-do-spectrum)
- **Seguinte.** Integração ao PKGBUILD e `v0.2.0` na 07.6, só após o merge do PR #21 e autorização própria. O auxiliar do Dev continua instalado até lá. Sem Customizável, macros, remapeamento, firmware, laterais, direção ou paleta.

## Etapa 07.6 · Fechamento e release v0.2.0 · concluída e publicada

- **Início (12/12/2026).** PR #21 integrado (merge `4521817`, CI verde no HEAD revisado `d0dd38f`). Branch `feat/vata-release-v0.2.0`. Nenhum gate físico repetido.
- **Pacote.** O PKGBUILD compila e instala `alloy-hid-helper` em `/usr/lib/alloy-engine/`, mais `sysusers`, `tmpfiles` e `71-alloy-engine-vata.rules` em `/usr/lib`. O `alloy-engine.install` cria o grupo e aplica `root:alloy-hid 2755` no destino. `make-source.sh` leva o script junto da origem. [Ciclo no pacote](RELEASE_POLICY.md#auxiliar-do-vata-pro-no-pacote-076)
- **Stable.** Perfil da release com `VataLightingRead` e `VataLightingWrite` (revisão `0105`): leitura e escrita só pelo auxiliar do pacote, sem variáveis. `ALLOY_VATA_*` continuam ignoradas na Stable. A interface não mudou.
- **Auxiliar desatualizado.** Protocolo 2 na gramática e na resposta. O auxiliar do Dev instalado na 07.5 (`51962293…`, protocolo 1) recusa as linhas da 0.2.0 antes de abrir o nó, e a 0.2.0 recusa as respostas dele. Ele precisa ser substituído pelo build corrigido.
- **Bancada do Dev.** `vata-helper-dev.sh` ganhou `adopt`, que remove as cópias de `/etc` idênticas às do pacote. `install` passou a recusar protocolo antigo e, com o pacote instalado, não grava em `/etc`. Nenhum comando apaga `/run/alloy-hid`. `uninstall` preserva o grupo do pacote.
- **Versão.** `0.2.0` em todos os manifestos, com `alloy-hid-helper` na verificação. CHANGELOG `[0.2.0]` com retorno para a 0.1.0 avaliado: schema 4 inalterado.
- **Bancada autorizada (12/12/2026, só leituras).** Auxiliar do Dev trocado do protocolo 1 para o 2. Candidato `0.2.0-1` gerado em chroot (`027ded38…`). Atualização da 0.1.0, `adopt`, aceite da Stable com leitura do VATA pelo auxiliar do pacote, canais simultâneos, retorno à 0.1.0, nova atualização, remoção e reinstalação. Dados, presets, registros, quarentenas, grupo e permissões preservados. [Resultados](TESTING.md#validação-autorizada-12122026-passos-1-a-7)
- **Reboot real (12/12/2026).** A regra 71 do pacote, única em uso, deu `root:alloy-hid 0660` só à interface 01 do VATA, com a numeração nova dos nós. O `tmpfiles` recriou `/run/alloy-hid` com inodes novos. Auxiliares, grupo sem membros e registros `vata-recovery` preservados. [Registro](TESTING.md#reboot-real-12122026)
- **Integração.** PR #23 integrado (merge `8d4ed4f`, três checks aprovados no HEAD `b21c06d` e na `main`).
- **Stable v0.2.0 · publicada.** Tag anotada `v0.2.0` no merge `8d4ed4f`. Pacote `alloy-engine-0.2.0-1-x86_64.pkg.tar.zst` (4.354.654 bytes, SHA256 `6da397c9201b60d62a1fe8989ffc4d5bc7e171123c924979edd9bae091e6c79b`) compilado do checkout limpo da tag. As duas compilações em chroot têm payload idêntico, e em relação ao candidato validado só muda o commit embutido no binário. Instalado por `pacman -U` e publicado no GitHub Releases (repositório privado, Latest) com o `SHA256SUMS`, conferido no download. [Registro](TESTING.md#release-v020-12122026)
- **Sobre (13/12/2026).** A Stable instalada mostra `0.2.0 · 8d4ed4f` na linha *Versão do Alloy Engine*, conferida pelo responsável. Nenhuma verificação pendente na 07.6.
- Sequência seguinte: Etapa 08 (integração e qualidade geral), com autorização própria.

## DEX-INVESTIGACAO · 18/12/2026

[Bancada D01–D37](diagnosticos/logitech-dex/RESULTADOS.md). Cabo e LIGHTSPEED confirmaram leituras, rejeição dos ajustes em onboard e escrita reversível de X/Y, LOD e taxa em host. Perfil 1 preservado. Movimento medido a 993 e 4.707 quadros/s, respectivamente. D32–D37 registraram retorno ao onboard e perda do passo de X após inatividade, desligamento e troca do rádio para o cabo. ACLs temporárias encerradas. D39–D40 registraram pedidos de reconfiguração após repouso prolongado. X 805 permaneceu aos 133,85 s e voltou a 800 aos 342,07 s em ensaios distintos. Sono sem confirmação direta. [Matriz e pendências](LOGITECH_DEX.md). Interface e produto suspensos.

## DEX-PERFIL · 19–20/12/2026

[6A–6B.1](diagnosticos/logitech-dex/PERFIL.md) com backup GET dos seis setores de diretório e perfis validado em duas leituras. D42 simulou X 800 → 805 no setor 2 desabilitado e restauração integral em RAM. 6B.2 autorizado para uma ida e uma restauração. D47 confirmou por duas leituras a ida no cabo após a comparação das portas USB. D48 confirmou a retenção e a restauração imediata. D49 confirmou os 1530 bytes originais após novo ciclo. 6B.2 encerrado apenas para o X armazenado no perfil 2 desabilitado. Produto suspenso.


## DEX-PERFIL-2 · 20/12/2026

[D50–D65](diagnosticos/logitech-dex/RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y) concluídos. Y, LOD e taxa cabeada persistiram no setor 2 inativo. X do perfil 1 persistiu após ciclo, troca para rádio e inatividade. Restauração integral confirmada após segundo ciclo. ACLs encerradas. [Matriz e limites](LOGITECH_DEX.md). Produto suspenso.

## DEX-PERFIL-3 · 20/12/2026

[D66–D86](diagnosticos/logitech-dex/RESULTADOS.md#d66--20122026--dex-perfil-3-níveis-e-referência-de-y) concluídos. Y, LOD e taxa ativos pelo cabo. X gravado, retido e aplicado via LIGHTSPEED. Nível 1 persistiu. Índice 1 mudou o padrão sem alterar o DPI atual na partida. Restauração e ACLs conferidas. [Matriz por transporte](LOGITECH_DEX.md). Produto suspenso.

## DEX · lotes LIGHTSPEED · 20/12/2026

[D87–D94](diagnosticos/logitech-dex/RESULTADOS.md#d87--20122026--lote-a-referências) confirmaram gravação, retenção e aplicação de Y, LOD e taxas pelo receptor em dois ciclos. Restaurações imediatas pelo cabo idênticas ao backup. ACLs encerradas. [D95](diagnosticos/logitech-dex/RESULTADOS.md#d95--20122026--conferência-final-após-ciclo) confirmou a referência final após ciclo pelo receptor. [Matriz](LOGITECH_DEX.md). Produto suspenso.

## REF-055 · Estados dos periféricos · 21/12/2026

PR #70 em revisão. [Pranchas e critérios](docs/NOTAS-USO.md#ref-055--textos-de-estado-dos-periféricos-documentar-no-figma-e-padronizar). A50 e VATA PRO em pt-BR e inglês, validados com dados simulados. DEX somente no Figma. [Roteiro de validação](TESTING.md#ref-055). A suíte do frontend passou com 240 testes em `6e5e5b5`. A última revisão do DuoForge cobriu `5798fd5`, antes do azul dos ícones e das iniciais maiúsculas.

## REF-013/017 · Slots e memória do A50 · 22/12/2026

PR #77. [Decisões](docs/NOTAS-USO.md#ref-013--reorganizar-as-ações-dos-slots-de-memória-do-headset-em-um-menu-de-contexto). Nove passos do [roteiro](TESTING.md#ref-013017--slots-e-memória-do-a50) executados no A50. Sem ensaio no aparelho: "Aplicar ao slot NN" e a sobrevivência de uma edição não gravada ao ciclo de energia.

## REF-052 e REF-061 · Layout do Equalizador · 22/12/2026

PR #78. [Decisões](docs/NOTAS-USO.md#ref-052--equalizador-sem-sobreposição-na-janela-estreita-360-px). [Validação](TESTING.md#ref-052-e-ref-061--equalizador-estreito-e-altura-dos-painéis) no WebKitGTK com headset simulado. Tamanho aprovado pelo usuário pelas capturas, sem ensaio na janela real.

## REF-025 · Layouts e formatos de teclado · 22/12/2026

PR #79. ABNT2, ANSI e ISO em Full Size, TKL, 75%, 65% e 60%, conforme o [protótipo aprovado](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=858-72005). [Resultado e decisões](docs/NOTAS-USO.md#ref-025--ampliar-as-opções-de-layout-e-formato-padrão-de-teclado). [Validação](TESTING.md#ref-025--layouts-e-formatos-de-teclado) no WebKitGTK com teclado simulado.

## REF-023 · Sempre exibir · 22/12/2026

PR #81. [Causa e decisão](docs/NOTAS-USO.md#ref-023--investigar-e-implementar-a-opção-sempre-exibir-do-controle-de-janela). [Validação](TESTING.md#ref-023--sempre-exibir) no Alloy Dev com compositores substitutos e no Hyprland do usuário. Maximizar removido após o ensaio.

## REF-062 · Texto de Meus presets vazio · 22/12/2026

[Decisões](docs/NOTAS-USO.md#ref-062--texto-quando-não-há-presets-em-meus-presets). [Validação](TESTING.md#ref-062--texto-de-meus-presets-vazio) no WebKitGTK com IPC simulado. PR #82 mesclado, com os textos aprovados pelo usuário.

## REF-045 · Imagem do teclado que some · 22/12/2026

PR #83. [Causa e correção](docs/NOTAS-USO.md#ref-045--investigar-a-imagem-do-teclado-ausente-em-uma-sessão-do-aplicativo). [Validação](TESTING.md#ref-045--foto-do-periférico-que-não-carrega) com a falha original reproduzida no contêiner, antes e depois. No computador do usuário, a falha não se repetiu nem houve regressão.

## REF-043 · Teclas pressionadas na prévia · 22/12/2026

PR #84. [Decisões](docs/NOTAS-USO.md#ref-043--feedback-de-tecla-pressionada-na-prévia-do-teclado-acende-e-esmaece-com-opção-para-ligar-ou-desligar). [Validação](TESTING.md#ref-043--teclas-pressionadas-na-prévia) no Alloy Dev com teclado simulado, no contêiner e no Hyprland do usuário. No primeiro uso com o VATA real, o bloco numérico não correspondia; corrigido no PR #90, com merge aprovado pelo usuário. Falta repetir o "0" e o "." no teclado real.

## REF-057 · Lista única em Gravar no headset · 22/12/2026

PR #85. [Decisões](docs/NOTAS-USO.md#ref-057--listar-os-slots-e-os-ajustes-pendentes-juntos-em-gravar-no-headset). [Validação](TESTING.md#ref-057--lista-única-em-gravar-no-headset) no WebKitGTK e no Hyprland do usuário, com headset simulado. Sem ensaio no A50 real.

## REF-056 · Ativar e editar o slot com um clique · 22/12/2026

PR #86. [Decisões](docs/NOTAS-USO.md#ref-056--ativar-e-editar-o-slot-do-a50-com-um-único-clique). [Validação e roteiro](TESTING.md#ref-056--ativar-e-editar-o-slot-com-um-clique) no WebKitGTK e no Hyprland do usuário, só com headset simulado. Merge aprovado pelo usuário. O ensaio no A50 passou em 23/12/2026, sem gravar.

## REF-060 · Ouvir o preset com um clique · 22/12/2026

PR #87. [Decisões](docs/NOTAS-USO.md#ref-060--ouvir-o-preset-ao-selecioná-lo-na-biblioteca-do-a50). [Validação e ensaio](TESTING.md#ref-060--ouvir-o-preset-com-um-clique). Bancada no A50 percorrida até o passo 11, com os slots iguais ao backup no fim. O passo 9 foi reprovado com o Alloy aberto e corrigido com uma espera de 20 segundos após a enumeração, confirmada no aparelho. A seleção do editor após a prévia e a escuta de presets recém-criados foram corrigidas depois da bancada. A [repetição no A50](TESTING.md#ref-060--repetição-no-a50) passou nos seis passos, com a edição preservada ao fechar e os slots iguais ao backup. Merge aprovado pelo usuário.

## REF-058 · Gravar os ajustes do headset sozinho · 22/12/2026

PR #88. [Decisões](docs/NOTAS-USO.md#ref-058--gravar-os-ajustes-do-headset-sem-editar-o-equalizador). [Validação e ensaio](TESTING.md#ref-058--gravar-os-ajustes-do-headset-sozinho). No A50, sete dos oito passos do ensaio passaram, com cinco gravações e o headset igual ao backup no fim; o 6 corrigiu a expectativa sobre desligar o headset. Merge aprovado pelo usuário em 23/12/2026.

**Retomada quando o headset volta (23/12/2026).** Decidida pelo usuário e implementada no PR #91. O [teste no A50](TESTING.md#retomada-da-gravação-quando-o-headset-volta) passou nos três passos, com duas gravações e o headset igual ao backup no fim. Merge aprovado pelo usuário em 23/12/2026.

## REF-063 · Reduzir os estalos ao mudar a equalização · 23/12/2026

PR #92. Menos mudanças audíveis e menos leituras por troca de preset. [Decisões](docs/NOTAS-USO.md#ref-063--reduzir-os-estalos-ao-mudar-a-equalização-do-a50). [Validação e comparação](TESTING.md#ref-063--estalos-ao-mudar-a-equalização). Na comparação de ouvido no A50, às cegas, a ordem nova estalou menos nas cinco rodadas; o headset ainda estala sozinho ao trocar de slot pelo botão. A causa dos estalos não está comprovada. Merge aprovado pelo usuário em 23/12/2026.

## REF-050 · Controles do mouse DEX · 23/12/2026

PR #97. Tela Controles com mouse simulado, conforme o protótipo aprovado. [Decisões](docs/NOTAS-USO.md#ref-050--tela-de-controles-do-mouse-em-dois-cards-sem-card-de-perfis). [Validação](TESTING.md#ref-050--controles-do-mouse-dex) no WebKitGTK. [Roteiro do ensaio dos níveis](diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050) pronto e não executado.

## REF-048 · Configurações do mouse DEX · 23/12/2026

Identificação, bateria e notificações com mouse simulado, conforme as imagens aprovadas. [Decisões](docs/NOTAS-USO.md#ref-048--prototipar-a-tela-do-mouse-logitech-dex-com-apenas-os-controles-efetivos-sem-expor-o-modo-host). [Validação](TESTING.md#ref-048--configurações-do-mouse-dex) no WebKitGTK.

## Leitura do mouse DEX pelo app · 23/12/2026

O app encontra o DEX pelo cabo ou pelo receptor e lê identificação, bateria e níveis de DPI, sem ajustar nem gravar. No Dev, com `ALLOY_DEX_READ=read-only`. [Escopo liberado](IMPLEMENTATION_PLAN.md#mouse-dex--escopo-liberado). A leitura [passou no aparelho](TESTING.md#resultado-no-aparelho--25122026) em 25/12/2026.

## Ajuste ao vivo do mouse DEX · 25/12/2026

DPI, LOD, taxa e escolha de nível valem na hora, sem gravar na memória. No Dev, desligado sem `ALLOY_DEX_ADJUST=enabled`. [Passou no aparelho](TESTING.md#ajuste-ao-vivo-no-aparelho--26122026) em 26/12/2026, pelo cabo e pelo receptor.

## Gravação no mouse DEX pelo app · 26/12/2026

**Gravar no mouse** grava os níveis, os LODs e a taxa, com backup antes e releitura depois. No Dev, desligado sem `ALLOY_DEX_SAVE=enabled`. [Passou no aparelho](TESTING.md#gravação-no-aparelho--26122026) em 26/12/2026, pelo cabo e pelo receptor, com quatro gravações e o original devolvido.

## Mouse DEX na Stable e no pacote · 26/12/2026

A Stable passa a ler, ajustar e gravar no mouse sem variável, e o pacote instala a regra udev. A Stable e o pacote foram [testados só com mouse simulado](TESTING.md#mouse-dex-na-stable-e-no-pacote); os testes no aparelho usaram o Dev.

## REF-018 e REF-047 · Balanço e equalizador por canal · 23/12/2026

[Causa do bloqueio](docs/NOTAS-USO.md#ref-018--investigar-e-validar-o-controle-de-balanço-gamechat-do-headset) identificada: o balanço existe e ficou fora da Stable por falta de ensaio em toda a faixa. [Roteiro único](TESTING.md#ref-018-e-ref-047--balanço-e-equalizador-por-canal) executado no A50 em 23/12/2026: o balanço funciona em toda a faixa e o equalizador atua só no canal Game. Balanço liberado na Stable, sem o selo **Experimental**. Ao fechar, o Alloy [devolve o volume](ASTRO_A50.md#ao-fechar-o-alloy-e-depois-de-uma-queda) que o balanço baixou; depois de uma queda, devolve ao abrir. A devolução ao fechar [passou no A50](TESTING.md#devolução-ao-fechar-no-a50--24122026) em 24/12/2026. PR #94.

## REF-069 · Iniciar o Alloy com o sistema · 24/12/2026

Registro na sessão do usuário e, no Hyprland que não lê a pasta, uma linha para copiar. [Decisões](docs/NOTAS-USO.md#ref-069--iniciar-o-alloy-com-o-sistema). [Validação](TESTING.md#ref-069--iniciar-com-o-sistema) no WebKitGTK, com sessões simuladas, e em três logins reais no computador do usuário.

## REF-072 · Áudio do A50 ao religar a base · 25/12/2026

Os controles de áudio voltam sozinhos quando a base é conectada com o Alloy aberto. [Causa e correção](docs/NOTAS-USO.md#ref-072--recuperar-o-áudio-do-a50-ao-religar-a-base-com-o-alloy-aberto). [Validação](TESTING.md#ref-072--áudio-ao-religar-a-base) com uma base de mentira e no A50 real, em duas reconexões.

## REF-073 · Janela segue o ambiente · 25/12/2026

Sem barra nem botão de fechar no Hyprland; a opção **Controles de janela** saiu. [Decisão](docs/NOTAS-USO.md#ref-073--a-janela-segue-o-ambiente-sem-a-opção-controles-de-janela). [Validação](TESTING.md#ref-073--janela-segue-o-ambiente).

## REF-074 · Botões da janela no cabeçalho · 26/12/2026

Minimizar, maximizar e fechar no cabeçalho, no lugar da barra do sistema, onde há gerenciador de janelas (PR #133). [Decisão](docs/NOTAS-USO.md#ref-074--botões-de-janela-ao-lado-da-engrenagem). [Validação](TESTING.md#ref-074--botões-da-janela-no-cabeçalho).

## REF-076 · Sobre no leitor de tela · 25/12/2026

Os dados de **Sobre** voltam à árvore de acessibilidade, sem mudança visual. [Causa](docs/NOTAS-USO.md#ref-076--dados-de-sobre-fora-do-leitor-de-tela). [Validação](TESTING.md#ref-076--sobre-no-leitor-de-tela).

## Release v0.3.0 · publicada · 25/12/2026

Tag anotada `v0.3.0` no merge `623aebb` (PR #122). Pacote `alloy-engine-0.3.0-1-x86_64.pkg.tar.zst` compilado da tag, com duas compilações comparadas, instalado e publicado. [Registro](TESTING.md#pacote-da-release-v030-25122026). As verificações do CI [rodaram fora do GitHub](TESTING.md#release-v030), exceção só desta versão. A paleta do Surmount (REF-041, PR #119) e a janela sem barra no Hyprland (REF-073, PR #125) entraram. O mouse DEX fica para a `v0.4.0`, por decisão do responsável.

## REF-070 · Animações da interface · 26/12/2026

Cards, telas, listas, chaves e janelas com movimento curto; desligada, a opção não deixa nada rodar. [Catálogo e regra para função nova](docs/ANIMACOES.md). [Decisões](docs/NOTAS-USO.md#ref-070--enriquecer-as-animações-do-alloy-e-fazer-a-opção-de-reduzi-las-poupar-cpu). [Validação e CPU](TESTING.md#ref-070--animações-da-interface). Falta ver no computador do usuário.

## Release v0.4.0 · publicada · 27/12/2026

Tag anotada `v0.4.0` no merge `17cc739` (PR #146). Pacote `alloy-engine-0.4.0-1-x86_64.pkg.tar.zst` compilado do commit da tag, com duas compilações comparadas, instalado e publicado. [Registro](TESTING.md#pacote-da-release-v040-27122026). Traz a Onda 7 inteira: mouse DEX (ler, ajustar e gravar), balanço invertido, botões da janela, animações e correções. As verificações do CI [rodaram fora do GitHub](TESTING.md#release-v040), exceção que o responsável repetiu só para esta versão. O primeiro candidato foi recusado porque o mouse [ficava em "Sem resposta"](TESTING.md#mouse-em-sem-resposta-depois-de-reconectar-26122026) na Home depois de reconectar o receptor; corrigido antes da tag. A Onda 8 fica para a `v0.5.0`.

## Release v0.5.0 · publicada · 29/12/2026

Tag anotada `v0.5.0` no merge `80899f3` (PR #152). Pacote `alloy-engine-0.5.0-1-x86_64.pkg.tar.zst` compilado do commit da tag, com duas compilações comparadas, instalado e publicado. [Registro](TESTING.md#pacote-da-release-v050-29122026). Traz a Onda 8 inteira: pesquisa nas Configurações, cor por tecla do VATA PRO, recarregamento suave, painéis no centro, Home sem o botão de busca, aviso da base bloqueada do A50 e barra do balanço que acompanha o headset. As verificações do CI [rodaram fora do GitHub](TESTING.md#verificações-do-ci-fora-do-github-29122026), exceção que o responsável repetiu só para esta versão. O segundo candidato foi recusado no ensaio, porque desligar o headset no meio de uma leitura bloqueava a base; corrigido antes da tag (PR #153), e o [terceiro](TESTING.md#terceiro-pacote-candidato-050-1-28122026) passou no computador do responsável.

## Release v0.6.0 · publicada · 31/12/2026

Tag anotada `v0.6.0` no merge `cbbf796` ([PR #4](https://github.com/JP-Out/alloy-engine/pull/4)). Primeira release pública, no [GitHub](https://github.com/JP-Out/alloy-engine/releases/tag/v0.6.0). AppImage compilado num Ubuntu 24.04 limpo, assinado no computador do responsável e instalado nele pelo comando oficial. [Registro](TESTING.md#pacote-da-release-v060-31122026). Traz a Onda 9: instalação com um comando, atualização pelo aplicativo, correções da base bloqueada do A50, aviso de bateria baixa ao gravar no mouse, painel do VATA PRO parado e ícone do tamanho certo. O CI voltou a rodar no GitHub. As correções da trava do A50 foram provadas só com headset simulado; no [uso real](TESTING.md#aparelhos-reais-com-a-v060-31122026), a base não travou.

## Release v0.6.1 · publicada · 31/12/2026

Tag anotada `v0.6.1` no merge `a30debd` ([PR #9](https://github.com/JP-Out/alloy-engine/pull/9)), publicada no [GitHub](https://github.com/JP-Out/alloy-engine/releases/tag/v0.6.1). [Registro](TESTING.md#pacote-da-release-v061-31122026). Corrige a 0.6.0: animações com o motor de tela do sistema, leitura de arquivos JSON mais segura, aviso das ações de dados à vista e os acertos de GNOME e KDE da Onda 10. O responsável atualizou pelo próprio Alloy, a primeira vez com o GitHub de verdade.
