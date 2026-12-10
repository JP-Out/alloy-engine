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

## Etapa 06.1 · Núcleo e biblioteca do equalizador

- Base integrada pelo PR #5. Núcleo de cinco bandas com Q12 exato, cinco presets de fábrica, resposta visual calculada, biblioteca SQLite na migração 004 e IPC local para edição e intercâmbio `.astroeq`.
- Validação local: 109 testes Rust e 17 frontend passaram, com 10 ensaios opt-in ignorados. Formatação, Clippy, contratos, ESLint, TypeScript e builds frontend/Tauri release passaram.
- Pendentes nos próximos incrementos: interface e fluxo de arquivos, validação do intercâmbio no Command Center Gen 4 e integração de slots com gates próprios. A curva usa a hipótese de visualização, sem medição do DSP.

## Etapa 06.2 · Interface do Equalizador

- Destino contextual ASTRO com modos Básico e Avançado, rascunho compartilhado pela sessão, histórico, restauração e curva calculada com consolidação de IPC. A biblioteca usa salvamento após o gesto, revisão otimista e recuperação explícita de conflitos. O seletor GTK valida o arquivo antes da prévia.
- Validado em Chromium isolado e WebKitGTK real com inventário simulado. Os dois modos e temas foram capturados em 1440 × 900, 1024 × 768 e 800 × 600. Os 110 testes Rust e 21 frontend passaram, com 10 ensaios opt-in ignorados. Formatação, Clippy, contratos, lint, TypeScript e builds frontend/Tauri release passaram.
- O slot 02 é uma demonstração identificada e os demais aparecem indisponíveis. A interoperabilidade com o Command Center e os gates físicos permanecem pendentes. Capturas conservadas em diretório privado.
- Revisão do PR #6: rascunhos pendentes exigem confirmação vinculada à revisão externa antes de substituir bandas. A escala de exibição expande durante o arraste, preservando a escala inicial do gesto. A ajuda distingue os pontos da resposta combinada.
- Regressões e trajetos afetados verificados no Chromium e no WebKitGTK. Em XWayland, o fluxo GTK com perfil descartável passou por cancelamento, rejeição acima de 16 KiB, prévia cancelada sem gravação, confirmação, exportação e reimportação com cinco bandas e Q12 idênticos. A revisão teve 110 testes Rust e 24 frontend aprovados. A interoperabilidade com o Command Center continua pendente.

## Etapa 06.3 · Leitura de memória

- GET tipado dos três slots em dois bancos, com dupla leitura concordante e autorização do worker limitada à visão Equalizador. A inspeção mantém seleção e rascunho locais distintos do slot ativo. Falha ou mudança de contexto invalida a leitura, e o estado Vazio continua sem evidência física.

## Etapa 06.4 · Operações preparadas

- Ativação, aplicação volátil, gravação e ciclo de energia simulados com destino explícito. O lote tipado confirma os estados intermediários e o plano de reversão exige releitura coerente. O transporte real bloqueia SET e SAVE_VALUES. A gravação aguarda comprovação de que outras mudanças nativas não seriam persistidas.

## Etapa 06.5 · Integração offline

- WebKitGTK/Hyprland em perfil simulado descartável confirmou os bancos, gravação e ciclo, com biblioteca intacta. Capturas dos dois temas ficam privadas. Chromium verificou confirmação, cancelamento, teclado e largura de 800 e 1024 px. Em uma execução release nativa, a soma de PSS do processo e de dois filhos foi de 387,4 para 386,2 MiB. A sequência automatizada de aplicação, gravação e ciclo levou 222 ms, incluindo a automação. A amostra não caracteriza o consumo em sessão longa.
- O roteiro de [TESTING.md](TESTING.md#etapa-06--gates-da-memória-astro) inclui sete gates, sonda GET e ensaio de interoperabilidade. Nenhum gate físico foi executado. A sonda volátil ignorada aceita gates independentes de ativação, ganho, frequência, Q12 ou nome e compara a restauração com o backup. SAVE_VALUES segue bloqueado.

## Etapa 06 · Revisão final do PR #6

- Quarentena compartilhada para falhas ambíguas. Nomes físicos preservam espaços e rejeitam preenchimento desconhecido. Lotes interrompidos mantêm o último estado próprio confirmado, o número de escritas confirmadas e o indicador de transmissão pendente.
- A interface mostra o horário da última leitura confirmada e conserva o rascunho quando muda o slot observado ou quando uma releitura falha. Validação direcionada com respostas sintéticas confirmou ambos os temas, navegação por teclado e preservação do rascunho a 800 px.
- Validação local da correção: 119 testes Rust e 25 frontend passaram, com 12 testes Rust opt-in ignorados. Formatação, Clippy, contratos, lint, TypeScript, build frontend e Tauri release sem bundle passaram. Gates físicos e interoperabilidade permanecem pendentes de evidência.
- Release WebKitGTK em Hyprland/XWayland, com perfil descartável, em 938 × 1008 e nos dois temas. Uma execução simulada registrou 316,1 MiB de PSS na Home e mediana de 337,5 MiB no Equalizador (backend 104,5; rede WebKit 31,3; renderizador WebKit 201,7 MiB na última amostra), 46 descritores e 43 threads no backend. O trajeto da leitura simulada levou 290 ms com a espera incluída pelo roteiro de automação. Os números descrevem a amostra local.
- Bancada: identidade e ACL temporária confirmadas no Gate 1. O Gate 2 parou na primeira leitura com `Malformed`, antes de confirmar os três slots. A regra foi removida e a ACL original foi restaurada e comparada. A sonda ganhou diagnóstico de consulta e cabeçalho, somente para uma futura rodada autorizada em outra conexão USB.
- Segunda bancada com nova conexão: estado do fone e slot em uso confirmados. A leitura do nome ativo do slot 1 foi rejeitada (ID 02, status 02, corpo declarado de 52 bytes). Sem SET, com ACL original verificada após a remoção. A próxima sonda registra somente o relatório rejeitado em arquivo privado, mediante nova autorização.
- A captura privada isolada confirmou quatro bytes não nulos depois do terminador do nome ativo do slot 1. O decoder conserva o formato observado e os bytes adicionais para comparação e backup, com renomeação física bloqueada quando qualquer banco contiver a extensão. ACL original verificada. A rodada integral continua pendente.
- Gate 2 validado pela sonda em 64 GETs. Os três slots, os dois bancos e ajustes nativos conhecidos foram lidos duas vezes e o backup ficou privado. O release confirmou os três nomes do banco gravado e o marcador do slot 03 em uso. A automação de capturas parou antes de concluí-las. A ACL foi restaurada e verificada.
- Gate 3 parcial. O visor foi a 02 após o comando; a releitura detectou a transição e não confirmou o lote. O usuário restaurou 03 pelo botão físico e a ACL original foi verificada. A espera observacional pelo destino tem regressão e aguarda novo teste autorizado.
- Gate 3 validado na sonda em nova conexão ociosa: 03→02→03 com releitura dos seis bancos e dos ajustes nativos, mais confirmação no visor. ACL original verificada. A ativação no Alloy normal continua pendente.
- Gate 4, ganho na sonda: banda 3 do slot 01 confirmada em 0→1→0 dB, com slot 03 em uso, banco gravado intacto e os seis bancos conferidos ao final. ACL temporária removida por restauração do backup e acesso negado verificado. [Evidência do ensaio](TESTING.md#gate-4--ganho-de-uma-banda)
- Gate 4, frequência na sonda: banda 3 do slot 01 confirmada em 783 → 784 → 783 Hz, com ganho e Q12 preservados, banco gravado intacto e os seis bancos iguais ao backup no fim. Regra removida, ACLs originais conferidas e acesso HID novamente negado. [Evidência do ensaio](TESTING.md#gate-4--frequência-de-uma-banda)
- Gate 4C na sonda: banda 3 do slot 01 confirmada em Q12 8192 → 8193 → 8192, com 0 dB, 783 Hz e slot 03 em uso. Os seis bancos voltaram ao backup, com ACLs originais conferidas e acesso HID novamente negado. [Evidência do ensaio](TESTING.md#gate-4c--q12-de-uma-banda)
- Gate de nome bloqueado antes de qualquer envio: os slots 01 e 03 têm bytes adicionais e o slot 02 ainda carece de evidência de restauração fiel por `SET_NAME`. [Decisão de bancada](TESTING.md#gate-4--nome-de-um-slot)
- Gate 4D.1 confirmou o reenvio idêntico do nome no slot 02. O Gate 4D.2 confirmou a troca volátil e o retorno ao nome original com o slot 03 em uso, todos os dados dos seis bancos e ajustes nativos restaurados ou preservados e ACLs originais conferidas. [Gate 4D.1](TESTING.md#gate-4d1--reenvio-do-nome-original-do-slot-02) · [Gate 4D.2](TESTING.md#gate-4d2--alteração-reversível-do-nome-do-slot-02)
- Gate 5 concluído com evidência física existente e testes direcionados. Uma alteração externa após o segundo eco preserva o backup e o último estado próprio confirmado. O plano de restauração passou a recusar divergência de dados opacos em ambos os bancos. [Gate 5](TESTING.md#gate-5--recuperação-de-falhas-e-alterações-externas)

## Etapa 06 · Integração dos Gates 1 a 5 no PR #6

- O release usa ações voláteis explícitas com opt-in separado, releitura integral, restauração do backup da operação e indicador atualizado pelo slot em uso. O roteiro via AT-SPI confirmou ativação, edição das três grandezas em lote, renomeação elegível, atualização 03 → 01 pelo botão físico, retorno a 03 e preservação do rascunho. `SAVE_VALUES` permanece bloqueado. [Validação integrada](TESTING.md#integração-dos-gates-1-a-5-no-alloy)

## Etapa 06 · Gate 6A

- A referência trata `SAVE_VALUES` como global e o escopo por firmware continua aberto. A checagem offline rejeita diferenças além de um ganho autorizado. O EQ físico exige backup local sincronizado antes de modificar ou restaurar bancos. Gate 6A concluído sem bancada e com `0x61` bloqueado. [Evidências e condições para ensaio](TESTING.md#gate-6a--investigação-e-preparação-da-gravação-persistente)

## Etapa 06 · Gate 6B.1

- A bancada fez 35 GETs. Os dez pares nativos coincidiram em duas leituras e o preflight confirmou a linha de base nativa limpa, com escopo global ainda indeterminado. A documentação distingue diferenças concretas, efeitos não observados e requisitos de isolamento. `SAVE_VALUES` segue bloqueado. [Resultado e condições](TESTING.md#gate-6b1--backup-nativo-exclusivamente-get)

## Etapa 06 · Gate 6B.2

- Ensaio autorizado confirmou `SAVE_VALUES` e a retenção após ciclo de energia na banda 3 do slot 01. Ida **0 → +1 dB** e restauração **+1 → 0 dB**, com uma gravação e um ciclo autorizados por fase. O estado observado final coincidiu com o backup. A interface de produção mantém `0x61` bloqueado. [Resultados](TESTING.md#gate-6b2--ensaio-controlado-de-save_values)

## Etapa 06 · Integração da gravação persistente

- **Gravar no headset** exige `ALLOY_ASTRO_EQ_SAVE=enabled`, a combinação de firmware do Gate 6B.2 e o aceite dos riscos na confirmação. O worker confere duas leituras dos seis bancos e dez pares nativos, recusa pendências fora do destino e nomes protegidos, sincroniza a intenção e envia um único `0x61` com timeout de 3,5 s, confirmado por duas releituras. Na interface real, a ida 0 → +1 dB e a restauração +1 → 0 dB foram confirmadas, cada uma com um ciclo de energia autorizado. ACL original verificada. [Resultados](TESTING.md#integração-da-gravação-persistente-no-alloy)

## Etapa 06 · Gate 7

- A comparação final, feita somente com GET, confirmou os seis bancos do EQ, os bytes opacos dos nomes e os dez pares nativos idênticos ao backup original do Gate 6B.2. A ACL original foi conferida. Falhas ao gravar os registros de recuperação agora aparecem na interface. Uma falha depois do `0x61` bloqueia novas escritas até reconectar. A interface foi validada em 800 × 600 nos dois temas. O Command Center continua pendente por falta de ambiente. [Gate 7](TESTING.md#gate-7--validação-e-consolidação-final)
