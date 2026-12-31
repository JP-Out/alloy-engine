# Alloy Engine — Política de release e canais de distribuição

Política permanente de versionamento, empacotamento e distribuição. Ela separa a versão de uso diário (**Stable**) da versão de implementação (**Development**) sem duplicar o código. A implementação acontece na [Etapa 06.6](IMPLEMENTATION_PLAN.md#etapa-066--empacotamento-e-primeira-release-stable). Este documento não afirma que algum desses mecanismos já existe.

Convenções usadas aqui:

- **Verificado no código** descreve o estado da `main` lido no repositório em 10/12/2026, sem ensaio físico.
- **Decisão** é uma regra adotada por esta política. As decisões D1 a D7 foram tomadas pelo responsável.
- **Proposta** é uma solução técnica a confirmar na Etapa 06.6, com teste ou decisão registrada antes de virar regra.
- **Pendente** exige investigação, autorização ou decisão do responsável.

## 1. Canais

| | Stable — Alloy Engine | Development — Alloy Engine Dev |
| --- | --- | --- |
| Finalidade | Uso diário | Implementação, investigação, depuração e validação |
| Origem | Tag `vX.Y.Z` na `main` | Qualquer branch, no ambiente de desenvolvimento |
| Execução | Instalação na pasta do usuário ([§5.1](#51-instalação-em-qualquer-distribuição)) ou pacote do Arch | `npm run tauri dev` ou binário local de `target/` |
| Dependências de execução | Bibliotecas do sistema declaradas no pacote. Sem Node.js, Vite, repositório ou Codex | Toolchain completa do [guia de desenvolvimento](docs/DESENVOLVIMENTO.md#desenvolvimento-local) |
| Identidade visual | Nome e marca oficiais, sem distintivo | Nome **Alloy Engine Dev** e distintivo discreto de canal |
| Dados | Perfil próprio, preservado entre atualizações | Perfil próprio e descartável |
| Simulação de dispositivos | Indisponível | Disponível por `ALLOY_SIMULATION_SCENARIO` e `ALLOY_ASTRO_DEMO` |
| Prévias calculadas (RGB, curva do EQ) | Permitidas, identificadas como calculadas | Permitidas |
| Capacidades físicas | Somente as liberadas na release e tecnicamente disponíveis; escritas por ação explícita | Gates, opt-ins de validação e bancada |
| Atualização | Baixada pelo aplicativo, aplicada só quando a pessoa pede (§8) | Contínua, a cada alteração do código |

**Decisão.** Os dois canais usam o mesmo código e a mesma `main`. A Stable não tem branch permanente própria: ela é sempre o artefato de uma tag. Correções de uma release publicada entram por PR na `main` e saem em uma nova tag. Uma branch `release/vX.Y` só será criada se uma correção precisar sair sem levar trabalho já integrado depois da tag, e esse motivo deve ser registrado.

**Decisão.** Merges na `main` não geram release e não atualizam a instalação. A Stable só busca releases publicadas, e a troca de versão sempre espera um clique (§8).

**Decisão.** Funcionalidades ausentes ou experimentais aparecem na Stable como indisponíveis, com motivo, conforme as regras de capacidade de [DEVICE_UI_SPEC.md](DEVICE_UI_SPEC.md) e [ARCHITECTURE.md](ARCHITECTURE.md). A Stable não tem simulação de dispositivos (D3). As prévias calculadas permitidas nela são sempre identificadas como tal e nunca representam estado do hardware.

### Identificação do canal

**Decisão (D1).** A Stable mantém o identifier `com.alloyengine.desktop` e o Development usa `com.alloyengine.desktop.dev`.

| Item | Stable | Development | Situação |
| --- | --- | --- | --- |
| `identifier` Tauri | `com.alloyengine.desktop` | `com.alloyengine.desktop.dev` | Implementado na 06.6.1 (D1) |
| `productName` e título da janela | Alloy Engine | Alloy Engine Dev | Implementado na 06.6.1 |
| Configuração | `src-tauri/tauri.conf.json` | Sobreposição `src-tauri/tauri.dev.conf.json` aplicada com `--config` pela CLI | Implementado na 06.6.1. A sobreposição contém só `identifier` e `productName` |
| `app_id` Wayland e classe no Hyprland | `com.alloyengine.desktop` | `com.alloyengine.desktop.dev` | Medido na 06.6.1. Vem do nome do programa, definido como o identifier; `enableGTKAppId` não muda a classe no GTK 3 e fica desligado |
| Arquivo `.desktop` | `com.alloyengine.desktop.desktop` (nome igual ao `app_id`) | Nenhum instalado. Opcional e local | Implementado na 06.6.6 (`packaging/arch/`), instalado pelo pacote |
| ID da bandeja | `alloy-engine` | `alloy-engine-dev` | Implementado na 06.6.1 |
| Instância única | Uma por canal | Uma por canal | Implementado na 06.6.1: trava por canal no diretório de execução do UID, ativação pelo nome D-Bus `<identifier>.Instance` |

O backend deriva o canal da configuração carregada (`identifier`), e não de uma variável de ambiente, para que nome, distintivo, bandeja, simulação e capacidades não possam divergir. O distintivo Dev precisa de referência no Figma ou de registro de divergência, e de validação nos dois temas no WebKitGTK real ([DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)).

## 2. Isolamento dos ambientes

**Verificado no código.** O Tauri 2.13 resolve os diretórios do aplicativo como `<base XDG>/<identifier>`. O Alloy usa `app_local_data_dir()` (`$XDG_DATA_HOME/<identifier>`, por padrão `~/.local/share/<identifier>`) para `preferences.sqlite3`. Esse banco contém preferências, perfis, sessão, ordem, registros de diagnóstico e biblioteca de presets EQ (migrações 001 a 004). No mesmo diretório ficam hoje `astro-eq-recovery/` e `astro-usb-blocked/`. O WebKitGTK grava cache e armazenamento da WebView nesse diretório.

| Recurso | Stable | Development | Regra |
| --- | --- | --- | --- |
| Preferências, perfis, sessão, ordem e geometria | `~/.local/share/com.alloyengine.desktop/preferences.sqlite3` | `~/.local/share/com.alloyengine.desktop.dev/preferences.sqlite3` | Separados pelo identifier |
| Biblioteca de presets EQ | Mesmo SQLite da Stable | Mesmo SQLite do Dev | Separada. Copiar presets entre canais só por exportação/importação `.astroeq` explícita |
| Cache e armazenamento WebKit | Diretório do identifier Stable | Diretório do identifier Dev | Separados |
| Registros de diagnóstico | Tabela de registros do SQLite Stable | SQLite Dev | Separados |
| Evidências de testes e bancada | Nunca | Fora do Git, em diretórios privados ou descartáveis | Conforme [TESTING.md](TESTING.md) e [AGENTS.md](AGENTS.md) |
| Inscrição de início automático | `~/.config/autostart/com.alloyengine.desktop.desktop` | Nenhuma | Implementada na REF-069. Só a Stable instalada altera a própria inscrição |
| Registros de segurança física | Raiz compartilhada (§3) | Raiz compartilhada (§3) | **Não** separados pelo canal |

**Decisão.** O Development nunca abre, migra, copia ou sobrescreve automaticamente o perfil da Stable, e vice-versa. Testes que gravam preferências continuam usando um `XDG_DATA_HOME` descartável. Isso não altera a raiz de segurança física (D2).

**Decisão (atualizada na 06.6.1).** `npm run tauri dev` abre o canal Dev. `npm run tauri build -- --no-bundle` (ou `npm run build:stable`) gera a configuração Stable em `target/release/alloy-engine`, e `npm run build:dev` gera o Dev em `target/channel-dev/release/alloy-engine`, sem sobrescrever o outro. `cargo build` e `cargo test` usam a configuração base e não definem um canal de uso. A Stable instalada continua vindo só de uma release.

### Perfis existentes e primeira Stable (D6)

**Decisão (D6).** A primeira Stable começa com um perfil limpo. Os dados anteriores são preservados como backup e não são migrados para o perfil da Stable. Nenhum arquivo é movido ou excluído antes da 06.6.8, e só com autorização do responsável nesse momento.

Inventário somente por nomes e datas, feito em 10/12/2026:

| Local | Conteúdo observado | Tratamento |
| --- | --- | --- |
| `~/.local/share/com.alloyengine.desktop/` | `preferences.sqlite3` e dados do WebKit, de 04/12/2026, produzidos por execuções de desenvolvimento. Sem `astro-eq-recovery/` nem `astro-usb-blocked/` | Antes da primeira abertura da Stable, renomear para `~/.local/share/com.alloyengine.desktop.pre-v0.1.0/`, com inventário e checksums registrados. A renomeação garante o perfil limpo sem apagar nada |
| `~/.local/share/alloy-stable/` | Contém `com.alloyengine.desktop/` com `preferences.sqlite3` de 07/12/2026, além de `gvfs-metadata` e `recently-used.xbel`. Parece um `XDG_DATA_HOME` alternativo, de origem não identificada | **Preservar intacto** até identificar a origem. Não é lido pela Stable nem pelo Dev |
| Arquivo privado do projeto, `desenvolvimento/evidencias-06-gravacao.*/real/data/com.alloyengine.desktop/astro-eq-recovery/` | Único diretório de registros de recuperação do EQ encontrado | Evidência privada preservada. Fonte candidata da importação abaixo |

**Decisão — migração dos registros de segurança.** Antes da primeira execução física de qualquer canal com a raiz compartilhada, os registros de recuperação e as quarentenas existentes são **copiados**, nunca movidos, para a raiz de segurança (§3):

1. As fontes formam uma lista explícita, confirmada pelo responsável: os diretórios dos dois identifiers, o backup `*.pre-v0.1.0` e os perfis de evidência indicados. O aplicativo não procura fontes por conta própria.
2. Cada arquivo é copiado com `fsync` do arquivo e do diretório e comparado byte a byte com a origem.
3. Um nome já existente com conteúdo diferente não é sobrescrito. A cópia recebe sufixo, e todas as conexões ficam em quarentena até inspeção.
4. Quarentenas de boots anteriores não têm efeito, mas também são copiadas para auditoria.
5. Um marcador de importação registra fontes, arquivos e resultado. Qualquer falha bloqueia as operações físicas e aparece na interface.
6. Os diretórios legados continuam sendo lidos (§3) até uma decisão posterior de retirada. Os originais permanecem onde estão.

A importação não acontece uma única vez. Ela se repete a cada abertura e a cada aquisição da trava de dispositivo, para incluir o que binários antigos tenham gravado nos legados (§3, *Transição dos binários antigos*).

## 3. Segurança e concorrência de hardware

Stable e Development podem estar abertos ao mesmo tempo. Separar dados não separa o hardware: os dois processos enxergam o mesmo headset, o mesmo hidraw e o mesmo grafo PipeWire.

### Estado atual

- **Implementado na 06.6.2.** Quarentenas USB (`astro-usb-blocked/`) e registros de recuperação do EQ (`astro-eq-recovery/`) ficam na raiz compartilhada descrita abaixo, com importação verificada dos legados, releitura após cada aquisição da trava e espelhamento das quarentenas no legado da Stable. A trava de dispositivo cobre sessão HID, memória do EQ, escritas PipeWire e medidor. As regressões usam diretórios temporários e transporte falso ([TESTING.md](TESTING.md#segurança-física-compartilhada--0662)).
- **Verificado no código.** O `flock` do hidraw continua somado à trava de dispositivo. Ele também é consultivo: o Command Center, scripts de bancada ou outro configurador não o respeitam. A exclusão entre duas instâncias com o headset real **não foi ensaiada** (I6).
- **Antes da 06.6.2.** Os registros ficavam no diretório de dados do identifier, e escritas PipeWire e medidor não tinham coordenação entre processos. Com identifiers diferentes, uma quarentena criada por um canal seria invisível para o outro. Por isso a 06.6.2 antecede a criação do canal Dev.

### Raiz de segurança compartilhada (D2)

**Decisão.** Registros de segurança física são do usuário e do hardware, não do canal. Os dois canais leem e respeitam o mesmo conjunto de quarentenas, bloqueios e registros de recuperação. Nenhum canal libera um bloqueio criado pelo outro por meio diferente do previsto hoje: reconexão física com novo token ou término limpo da operação que o armou.

**Decisão (D2).** A raiz fica em `<home>/.local/state/alloy-engine/hardware/`, onde `<home>` vem da base de contas do sistema para o UID real do processo (`getpwuid_r`). A resolução ignora `XDG_STATE_HOME`, `XDG_DATA_HOME`, `HOME` e qualquer outra variável, nos dois canais. Não há variável nem opção que redirecione a raiz em produção. Os testes automatizados injetam diretórios temporários diretamente nas funções, como já fazem hoje.

Validações obrigatórias antes de qualquer leitura ou escrita na raiz:

- `<home>` existe, é diretório, pertence ao UID real e não é gravável por grupo ou outros.
- Cada componente a partir de `<home>` (`.local`, `state`, `alloy-engine`, `hardware`) é diretório real, sem link simbólico. A abertura usa descritores relativos com `O_NOFOLLOW` e `O_DIRECTORY`.
- Componentes ausentes são criados com `0700`. `alloy-engine/` e `hardware/` exigem dono igual ao UID real e nenhum bit para grupo ou outros. A permissão existente não é corrigida silenciosamente: uma divergência é falha.
- O processo recusa operar com `euid` 0 ou com UID real diferente do efetivo.

**Comportamento em falha.** UID sem entrada na base de contas, diretório pessoal ausente, dono ou permissão incorretos, link simbólico, erro de E/S, disco cheio ou falha de `fsync` resultam em:

- todas as conexões em quarentena e todas as operações físicas recusadas no processo;
- publicação de `physicalSafety` com motivo tipado na interface (`AstroSnapshot` e `EqMemorySnapshot`), sem caminhos pessoais no texto;
- nova tentativa somente por ação explícita ou na próxima abertura, nunca em laço;
- nenhuma alternativa automática para outro diretório.

O inventário passivo, a observação PipeWire somente leitura e a biblioteca local continuam funcionando.

**Leitura dos legados.** Além da raiz, cada canal lê `astro-usb-blocked/` e `astro-eq-recovery/` dos diretórios de dados dos dois identifiers e das fontes da importação (§2). Falha ao ler qualquer fonte coloca todas as conexões em quarentena, como já acontece com a pasta atual. Os registros novos ganham campos aditivos de canal e versão para auditoria.

### Transição dos binários antigos

Binário antigo é todo binário compilado antes da integração da 06.6.2: execuções de `npm run tauri dev` em branches antigas, `./target/release/alloy-engine` antigos e binários de bancada. Eles gravam quarentenas e registros só no diretório do identifier, não conhecem a raiz compartilhada e não obtêm a trava de dispositivo. O `flock` do hidraw continua protegendo a sessão HID contra eles. Escritas PipeWire e medidor não ficam protegidos.

**Decisão.** Nenhuma operação física é autorizada por um binário novo antes da verificação e importação dos registros legados:

1. Na abertura, a interface mostra as capacidades físicas como em preparação. O backend valida a raiz (D2), lê todas as fontes legadas e importa por cópia verificada (§2) os registros ainda ausentes na raiz.
2. As capacidades só ficam disponíveis depois de a importação terminar sem falha, sem conflito pendente e com o marcador gravado e sincronizado. Qualquer falha mantém as operações físicas recusadas e aparece na interface.
3. Um registro legado que surja depois da importação, por exemplo gravado por um binário antigo aberto em paralelo, é encontrado na releitura feita após cada aquisição da trava (*Coordenação entre processos*) e importado antes da autorização.
4. Um registro legado que o binário novo não consiga interpretar coloca todas as conexões em quarentena.

**Decisão — regra operacional.** Depois da integração da 06.6.2, binários antigos só podem rodar sem opt-ins físicos ou em simulação. Um binário antigo com opt-in físico, aberto junto com um binário novo, não respeita a trava nem as quarentenas da raiz. Isso viola a política, e nenhum mecanismo do binário novo consegue impedi-lo. As instruções de desenvolvimento e de bancada passam a citar essa regra.

**Decisão — espelhamento durante a transição (implementado na 06.6.2).** Enquanto houver binários antigos em uso, o binário novo também grava cada quarentena criada no `astro-usb-blocked/` legado do identifier `com.alloyengine.desktop`, onde os binários antigos a procuram. Falha no espelhamento recusa a operação física, como uma falha na raiz. O espelhamento reduz o risco, mas não substitui a regra operacional, porque um binário antigo só relê a pasta nos pontos em que já relia. Sua retirada é uma decisão registrada, tomada quando não houver binários antigos em uso.

### Coordenação entre processos

**Decisão.** Uma trava de dispositivo cobre **todas** as operações físicas incompatíveis entre si, e não só o HID:

| Operação | Exige a trava |
| --- | --- |
| Sessão HID, inclusive leitura (o GET é enviado como relatório de saída) | Sim, durante toda a sessão |
| Sidetone, Noise Gate e alertas | Sim |
| Leitura, ativação, aplicação volátil, renomeação, restauração e gravação da memória do EQ | Sim |
| Escritas PipeWire de ganho, mute e balanço | Sim, por toda a operação, até a confirmação por releitura |
| Captura do medidor (vínculo exclusivo) | Sim, enquanto a captura existir |
| Inventário passivo udev/sysfs e observação PipeWire somente leitura | Não |
| Simulação de dispositivos no canal Dev e prévias calculadas | Não. Não tocam hardware |

**Decisão — mecanismo (implementado na 06.6.2).** `flock` exclusivo e não bloqueante em `/run/user/<UID real>/alloy-engine/device-<boot_id>-<token USB>.lock`, que se soma ao `flock` do hidraw. Pela mesma razão do D2, o caminho é derivado do UID e não de `XDG_RUNTIME_DIR`. Um valor desviado dessa variável separaria as travas de PipeWire e medidor entre os canais, enquanto o hidraw continuaria protegido só pela própria trava. O diretório de execução do usuário é privativo e apagado pelo logind no fim da última sessão. Ele passa pelas mesmas validações de dono, permissões e links simbólicos. Se estiver ausente, pertencer a outro usuário ou tiver permissões abertas, as operações físicas ficam recusadas, e o processo não recorre a `/tmp` nem a outro diretório.

**Decisão — o arquivo da trava não é removido enquanto puder estar em uso.** Com `flock`, a posse está no inode. Se o arquivo fosse apagado ou substituído enquanto um processo mantém a trava, outro processo criaria um arquivo novo no mesmo caminho e também obteria uma trava. As duas instâncias se considerariam donas. Por isso:

- o arquivo é aberto com `O_CREAT`, sem `O_TRUNC` nem `O_EXCL`, com `O_NOFOLLOW` e `O_CLOEXEC`, e verificado como arquivo regular do UID real;
- o Alloy nunca apaga, renomeia nem substitui arquivos de trava, nem ao encerrar, nem em recuperação, nem em limpeza;
- os arquivos persistem até o logind remover `/run/user/<UID>` no fim da última sessão do usuário, quando não há processo da sessão que os use;
- canal, versão e PID da dona ficam em um arquivo informativo separado (`device-<boot_id>-<token USB>.owner`), gravado só depois de obter a trava e lido apenas para a mensagem da interface. Esse conteúdo não é prova de posse.

**Decisão — sequência de autorização.** Obter a trava não basta para operar. Depois de adquiri-la, e antes de autorizar qualquer operação física, a instância:

1. relê os bloqueios e os registros `pending` da raiz compartilhada e dos legados, importando os legados novos;
2. revalida identidade, gerações USB/HID, ACL e firmware pelos critérios já existentes;
3. só então autoriza a operação solicitada.

Uma falha em qualquer passo libera a trava sem operar e mantém a conexão bloqueada pelas regras vigentes. Enquanto mantiver a trava, a instância continua aplicando antes de cada escrita física as verificações que já existem hoje, inclusive o registro do bloqueio antes do envio.

A instância que obtém a trava e conclui essa sequência é a **dona física** do dispositivo. Ela mantém a trava enquanto tiver sessão HID aberta, escrita em andamento ou captura ativa, e a libera ao fechar a sessão (por exemplo, ao ocultar a tela, como já ocorre com o HID). A outra instância não tenta tomar a trava automaticamente.

**Recuperação após encerramento inesperado.** O kernel libera a trava quando o processo termina. Os bloqueios persistentes e os registros `pending` continuam valendo e são lidos pelos dois canais na abertura seguinte. O arquivo da trava permanece, e a próxima aquisição repete a sequência de autorização. O estado físico é desconhecido até nova releitura. Nenhum canal reaplica configurações na conexão, inicialização ou encerramento.

### Detalhes da implementação (06.6.2)

Decisões tomadas na implementação, dentro das regras acima:

- **Fontes da importação.** Lista fixa no código: o diretório de dados do identifier em execução e, em duas bases, os diretórios dos dois identifiers (`com.alloyengine.desktop` e `.dev`) e o backup `com.alloyengine.desktop.pre-v0.1.0`. As bases são o diretório pai dos dados do processo, que `XDG_DATA_HOME` pode desviar, e o convencional `<home>/.local/share` da base de contas. Assim, um `XDG_DATA_HOME` descartável não esconde os legados convencionais. Os perfis de evidência privados só entram por mudança de código depois da confirmação do I9. Nenhuma fonte é procurada.
- **Importação sob a trava.** Um bloqueio desta inicialização só é copiado enquanto o processo detém a trava do dispositivo correspondente. Se outro processo a detém, a cópia é adiada (`deferred` no marcador): o dono grava a raiz antes do espelho e remove o espelho antes da raiz, então a raiz já reflete o estado dele, e uma aquisição posterior importa o restante. Isso impede que a importação ressuscite um bloqueio removido depois de listado. Registros do EQ nunca são removidos e não precisam da trava.
- **Durabilidade.** Uma cópia já existente e idêntica só conta depois de `fsync` do arquivo e do diretório, uma vez por processo. Uma cópia deixada por uma falha anterior de `fsync` não é aceita sem nova sincronização.
- **Interpretação.** Bloqueios aceitam apenas nomes `<boot>_<token>` e conteúdo vazio. O motivo de um bloqueio do A50 fica no `diagnostic_log` do canal que o viu (`a50_usb_block`), nunca no arquivo. Registros do EQ aceitam os esquemas 1 e 2 já gravados (`save_values` com `pending`, `confirmed`, `aborted_before_send` ou `indeterminate`). Qualquer outro nome ou conteúdo é `unreadable_record`. Os registros novos ganham `channel`, `appVersion` e `boot`.
- **`pending` sem desfecho.** Um `pending` desta inicialização sem registro posterior que o cite em `intent` bloqueia a gravação persistente em todos os canais. A inicialização é reconhecida pelo campo `boot` ou, nos registros antigos, por `createdAtMs` posterior ao `btime` do kernel. Registros de inicializações anteriores são preservados sem efeito.
- **Conflito.** A cópia divergente recebe o sufixo `.conflict-<uuid>` e não se repete em importações seguintes. Enquanto houver qualquer cópia de conflito na raiz, todas as conexões ficam em quarentena. A liberação exige inspeção, a renomeação manual da cópia para `.resolved-<uuid>` e **Tentar novamente**. Os registros legados e as duas cópias ficam preservados, e uma cópia resolvida com os mesmos bytes do legado não gera novo conflito.
- **Marcador.** `import-marker.json` versão 2 lista as fontes e, por arquivo, o que foi copiado, já idêntico, em conflito, resolvido ou adiado (com motivo), com `result` `ok`, `deferred`, `conflict` ou `failed`. É gravado também em falha e só é regravado quando algo além do horário muda. Um marcador idêntico ao já existente só é aceito depois de `fsync` do arquivo e do diretório neste processo, porque uma publicação anterior pode ter renomeado o arquivo e falhado ao sincronizar.
- **Descritores.** Cada diretório da raiz, dos legados e das travas é validado uma vez pelo descritor aberto (dono, tipo e permissões), e todo acesso posterior é relativo a ele, com `O_NOFOLLOW`. Um diretório trocado depois da validação nunca é usado.
- **Bloqueios armados pelo próprio processo.** Um cadeado de registros por processo guarda os tokens com operação armada. A releitura depois da trava e a importação ignoram ou adiam esses tokens, para que uma escrita PipeWire ou o medidor concorrentes não leiam a operação do próprio processo como quarentena. Ao terminar, o token sai do conjunto antes de o bloqueio ser levantado; um bloqueio mantido por resposta ambígua passa a valer para todos.
- **Espelhos.** Cada quarentena nova é gravada na raiz e depois em `astro-usb-blocked/` de `com.alloyengine.desktop` nas duas bases (convencional e, se desviada, a do processo). Uma falha em qualquer espelho recusa a escrita.
- **Quarentena importada.** A cópia na raiz só é removida pelo término limpo da operação que a armou no binário novo, que remove primeiro os espelhos legados e depois a raiz. Uma quarentena criada por binário antigo e importada só sai por reconexão física.
- **Ordem no worker HID.** A trava, com a releitura, vem antes do bloqueio preventivo dos ajustes nativos. Armar antes faria o processo ler o próprio bloqueio como quarentena e, numa aquisição recusada, remover o bloqueio armado pelo dono.
- **Trava após troca inconclusiva.** A sessão fecha imediatamente, mas a trava só é liberada depois que todos os bloqueios resultantes estão gravados na raiz e nos espelhos. Enquanto a gravação falhar, a trava continua retida.
- **Janela do `fork`.** Um processo filho criado pelo Alloy mantém a descrição da trava até o `exec`. Se o arquivo informativo indicar o próprio PID, a aquisição é repetida por até 200 ms antes de declarar o dispositivo em uso.
- **Dispositivo em uso.** A sessão HID marca o dispositivo como em uso e não tenta de novo sozinha. **Tentar novamente**, uma leitura ou alteração da memória do EQ, uma escrita PipeWire ou o medidor contam como nova ação do usuário. **Tentar novamente** tenta cada dispositivo em uso uma única vez e solta a trava em seguida, para mostrar o dono atual ou liberar os controles, e encerra o recuo da sessão HID. Uma falha da raiz também só é repetida por **Tentar novamente** ou na próxima abertura.
- **Preparação.** A validação e a importação rodam fora da thread de inicialização. Enquanto isso, a interface mostra **Preparação** e nenhuma operação física é aceita.
- **Medidor.** A trava pertence à captura: dura até a parada explícita, a troca de tela, a perda de foco da janela ou o término da captura por conta própria.
- **Processos sem opt-in físico.** A raiz só é validada e importada quando o processo tem leitura HID, escrita PipeWire ou medidor habilitados. Simulação e testes automatizados nunca resolvem a raiz real.
- **Bancada.** Os testes de bancada ignorados (`a50_bench`, `write_bench`) não obtêm a trava e seguem a regra dos binários antigos.
- **Componentes intermediários.** `.local` e `state` precisam ser diretórios reais, sem link, mas suas permissões não são exigidas, para não recusar perfis com `umask 002`. `alloy-engine/` e `hardware/` exigem dono e `0700`.

### Detalhes da implementação (06.6.1)

- **Identidade centralizada.** `src-tauri/src/channel.rs` guarda a tabela única de identifier, nome e ID de bandeja. O par `identifier` e `productName` da configuração compilada precisa coincidir com uma das duas entradas; qualquer outra combinação impede a abertura. Título, bandeja, instância única, registros de segurança e distintivo leem essa identidade. O frontend a recebe por um script de inicialização que define `window.__ALLOY_RELEASE_CHANNEL__` somente leitura, com o comando `get_release_channel` como alternativa. Canal pendente ou indisponível aparece como não identificado, nunca como Stable.
- **Instância única.** Antes do `tauri::Builder`, o processo obtém `flock` em `/run/user/<UID>/alloy-engine/instance-<identifier>.lock`, derivado do UID real e validado como as travas de dispositivo (dono, permissões, links), nunca removido. Isso vale para qualquer barramento, perfil ou `XDG_RUNTIME_DIR`. A dona exporta `Activate(token)` em `/com/alloyengine/desktop/Instance` e mantém o nome `<identifier>.Instance`. Quem encontra a trava ocupada chama `Activate` com o `XDG_ACTIVATION_TOKEN` ou `DESKTOP_STARTUP_ID` recebido e sai antes de abrir banco, workers ou transporte. Se a dona não estiver no mesmo barramento (outra sessão) ou não responder em 5 s, a execução sai com erro. Uma ativação recebida antes de a janela aparecer é guardada e aplicada logo depois do `show()`. Sem barramento de sessão ou com o diretório de execução inseguro, o aplicativo não abre.
- **`enableGTKAppId`.** Não adotado. Não muda o `app_id` no GTK 3, e um `GtkApplication` secundário encaminharia `activate`, que o Tauri transforma em novo `Ready` e nova execução do `setup`.
- **Diretórios de saída.** `scripts/tauri.mjs` define `CARGO_TARGET_DIR` em `dev` e `build`: a Stable usa a base (`CARGO_TARGET_DIR` do ambiente ou `target/`) e o Dev usa `<base>/channel-dev`. Uma base dentro de `channel-dev` é recusada. A primeira compilação de cada perfil do Dev refaz as dependências.
- **Distintivo.** `DEV` em Bai Jamjuree 11/16, negrito, com borda e texto em `--alloy-accent`, depois da marca. Divergência deliberada do Figma, que não tem esse elemento ([DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)).
- **Segurança física.** A raiz, os legados, o espelho no identifier da Stable e as travas não dependem da identidade. Só o canal gravado nos registros e exibido como dono vem dela.
- **Dependências para a 06.6.3.** Até lá, os dois canais aceitam as mesmas variáveis. A 06.6.3 precisa condicionar a `channel::current()`: `ALLOY_SIMULATION_SCENARIO` (lido em `main.rs`), `ALLOY_ASTRO_DEMO`, o comando `simulate_eq_memory` e os modos `validation*`, ignorados na Stable com registro no diagnóstico; os opt-ins `ALLOY_ASTRO_*` substituídos na Stable pelo perfil de capacidades da release (D7), mantidos no Dev; e os testes de bancada fora da Stable. A validação visual desta etapa usou simulação no build Stable, o que deixará de valer: validações futuras da Stable usarão inventário passivo ou o Dev. A inscrição de autostart, quando implementada, deve usar o identifier da identidade e não existir no Dev por padrão.

### Detalhes da implementação (06.6.3)

- **Perfil tipado.** `src-tauri/src/capabilities.rs` declara `STABLE_PROFILE`: para cada capacidade, modelo (`AstroA50Gen4PcXbox`), escopo de firmware, dependências e evidência. `Grants::resolve` deriva as concessões do processo a partir de `channel::current()` uma única vez, antes do Tauri. Sem `install` (testes), nada é concedido.
- **Matriz liberada na Stable.**

| Capacidade | Depende de | Firmware | Evidência |
| --- | --- | --- | --- |
| Leitura HID (firmware, estado, bateria) | — | Qualquer | Gates A e B |
| Controles nativos (Sidetone, Noise Gate, alertas) | Leitura HID | Base `40372.43` e fone `39964.43` | Gates F, G e H |
| Escritas PipeWire (ganhos Game, Chat e microfone, mute e balanço) | — | Não se aplica | Gates C a E e REF-018 |
| Medidor do microfone | — | Não se aplica | Gate I |
| Leitura da memória do EQ | Leitura HID | Qualquer | Gates 1 e 2 |
| Escrita volátil do EQ (ativação, bandas, nome, restauração) | Leitura da memória | Base `40372.43` e fone `39964.43` | Gates 3 a 5 |
| Gravação persistente (`SAVE_VALUES`) | Escrita volátil | Base `40372.43` e fone `39964.43` | Gates 6A a 6C e 7 |
| Leitura do mouse DEX | — | Revisões, descritor e modelo da bancada | [Leitura no aparelho](TESTING.md#resultado-no-aparelho--25122026) |
| Ajuste ao vivo do mouse DEX | Leitura do mouse DEX | Os mesmos, com a memória no formato conhecido | [Ajuste no aparelho](TESTING.md#ajuste-ao-vivo-no-aparelho--26122026) |
| Gravação na memória do mouse DEX | Ajuste ao vivo do mouse DEX | Os mesmos, com as versões da bancada | [Gravação no aparelho](TESTING.md#gravação-no-aparelho--26122026) |

- **Fora da Stable.** Até a 0.2.0, o balanço Game/Chat também ficou fora do perfil; a REF-018 o liberou. Ficam só no Dev os modos `validation*` (`ALLOY_ASTRO_HID_NATIVE`, `ALLOY_ASTRO_AUDIO_WRITE`, `ALLOY_ASTRO_METER`), a leitura `ALLOY_ASTRO_EQ_READ=validation` como gate, `ALLOY_ASTRO_DEMO`, `ALLOY_SIMULATION_SCENARIO`, o comando `simulate_eq_memory` e a memória simulada. Os testes de bancada (`a50_bench`, `write_bench`) só existem em binários de teste.
- **Firmware.** Na Stable, controles nativos e escritas voláteis do EQ exigem o par validado, além da gravação. Interface e worker usam o mesmo julgamento (`capabilities::FirmwareCheck::native`): base lida na instância e fone com leitura atual; leitura do fone desatualizada é **desconhecida** e nunca autoriza. O worker HID o reaplica imediatamente antes do SET nativo. O bloqueio falha fechado (`Grants::firmware_locked`): só um processo Dev resolvido o dispensa, e uma sessão criada antes da resolução do canal o mantém. O Dev mantém a regra anterior (firmware só na gravação).
- **Ciclo de vida do firmware da memória (revisão final).** O firmware lido com a memória não autoriza nada sozinho. Perda de comunicação, abertura de um novo handle e fone inalcançável na telemetria invalidam a leitura e descartam o firmware; o backup, o estado de recuperação, as falhas de registro e a última leitura com sua revisão são preservados, e a restauração volta a ser oferecida depois de nova leitura com o par validado. Toda leitura completa relê o firmware, e toda escrita volátil da Stable o relê imediatamente antes de transmitir, como a gravação já fazia: outro fone pareado à mesma base é recusado antes de qualquer relatório modificador ou backup.
- **Motivo de firmware.** `AstroSnapshot.firmwareUnvalidated` e `EqMemorySnapshot.firmwareUnvalidated` indicam que a release concede a operação, mas o par lido difere do validado. A página mostra **Firmware não validado para esta operação.** nos controles nativos e **Firmware não validado para alterar a memória do headset.** na memória do EQ, nos lugares onde já aparecem os motivos de bloqueio. Firmware desconhecido continua com os motivos existentes.
- **Ler memória.** Desde a REF-012, a leitura é automática ao abrir o Equalizador e o botão só aparece depois de uma falha. Não é tentada quando o acesso do dispositivo já é conhecido como negado, com o motivo existente **Acesso HID negado.**; o backend recusa essa leitura da mesma forma. Com acesso desconhecido ou permitido, a tentativa e sua recuperação continuam como antes, e uma nova ACL muda o acesso e remonta o painel.
- **Caminhos de autorização.** As concessões substituem as leituras de variáveis nos mesmos pontos: `discovery.rs` (leitor HID), `a50_read.rs` (gates do EQ e `eq_memory`), `a50_edit.rs` (gates nativos e `permits_process_mode`), `audio_control.rs` (`AudioGates::for_process`), `meter.rs` (modo do medidor), `commands/inventory.rs` (diagnóstico do Gate I) e `main.rs` (cenário de simulação). Os `Gates` continuam impostos pelo transporte a cada relatório, e a fila revalida no worker, no momento do envio, revisão, gerações, visibilidade, quarentena, trava, raiz compartilhada e firmware. A interface só reflete `canWrite`.
- **Revisão dos contornos (revisão final).** IPC: nenhum comando concede capacidade; `change_eq_memory` exige inventário real e a geração HID atual, `simulate_eq_memory` é recusado fora do Dev, `read_eq_memory` só serve memória simulada com inventário simulado (inexistente na Stable) e `eq_memory` recusa mudanças sem os gates do processo. Variáveis: nenhuma leitura de `ALLOY_*` fora de `capabilities::install`, do cenário condicionado a `simulation` e dos binários de teste. Solicitações obsoletas: revisão, gerações USB/HID, época da tela e `authorizes` (nenhum relatório modificador sem operação explícita ativa) continuam no worker. Nenhum contorno encontrado; o único ponto que falhava aberto era o bloqueio de firmware derivado de `validated_firmware_writes` antes da resolução do canal, corrigido acima.
- **Diagnóstico.** Variáveis do Dev presentes na Stable são registradas por nome, nunca pelo valor, no `stderr` e no `diagnostic_log` (`stable_ignored_variable`), incluído na exportação de diagnóstico.
- **Equivalência.** Nenhum transporte, protocolo, caminho de escrita, backup, registro `pending`, quarentena, trava ou confirmação mudou. A Stable passa a resolver a raiz compartilhada sempre que abre com inventário real, porque as leituras e escritas do perfil a exigem.

### Stable e Development abertas ao mesmo tempo

| Aspecto | Comportamento |
| --- | --- |
| Perfis, preferências, presets e WebKit | Independentes. Mudanças em um canal não aparecem no outro |
| Inventário e observação PipeWire | Os dois mostram o dispositivo e as leituras passivas |
| Primeira operação física | A primeira instância que precisar abre a sessão e se torna dona física |
| Segunda instância | Mostra **Em uso pelo Alloy Engine** ou **Em uso pelo Alloy Engine Dev**, com os controles físicos desabilitados e a opção **Tentar novamente**. Rascunhos locais e a biblioteca continuam editáveis |
| Liberação | Quando a dona fecha a sessão ou encerra. A outra só assume por nova ação do usuário, depois de nova verificação de identidade e de gerações |
| Quarentena ou `pending` criado por um canal | Bloqueia o outro imediatamente na próxima verificação, pela raiz compartilhada |
| Valores físicos alterados pela dona | A outra instância os vê como mudança externa e invalida rascunhos dependentes pelas regras existentes. Nada é reaplicado |
| Dev em simulação | Não disputa a trava e não lê nem grava a raiz compartilhada. A Stable opera o hardware normalmente |
| Bandeja, título e classe da janela | Distintos por canal (§1) |
| Encerramento de um canal | Não afeta o outro, exceto pela liberação da trava |
| Configuradores externos | Não coordenados. Continua valendo isolar outros escritores ([TESTING.md](TESTING.md#gates-por-capacidade-física)) |

**Decisão (D3).** A política distingue duas coisas:

- **Simulação de dispositivos:** inventário de demonstração, cenários e fixtures do ASTRO (`ALLOY_SIMULATION_SCENARIO`, `ALLOY_ASTRO_DEMO`), memória simulada do EQ e qualquer resposta que represente um dispositivo ou operação física sem hardware. Existe só no canal Development. A Stable ignora essas variáveis e registra o fato no diagnóstico. No Dev, a simulação não abre transporte físico, não obtém travas e não grava na raiz compartilhada. A memória simulada do EQ continua por processo.
- **Prévias visuais calculadas:** a prévia RGB universal ([RGB_EFFECT_PREVIEW.md](RGB_EFFECT_PREVIEW.md)) e a curva calculada do EQ. Elas mostram o resultado esperado de uma configuração, não o estado do dispositivo. São permitidas na Stable quando identificadas como prévia ou cálculo, sem sugerir que o hardware já está assim e sem substituir a confirmação por releitura. Não abrem transporte, não obtêm travas e não dependem de opt-in físico.

**Decisão.** As proteções das Etapas 05, 05.1 e 06 ficam inalteradas: opt-in por capacidade no Dev e perfil restrito da release na Stable (D7), ACL específica, verificação de identidade, firmware e gerações, confirmação por releitura, backup durável antes de escrita, registro `pending`, nenhuma retransmissão automática e quarentena em resposta ambígua. Mudanças de caminho ou de coordenação precisam de regressões que provem a equivalência ([TESTING.md](TESTING.md#aceite-da-release-stable--etapa-066)).

## 4. Capacidades físicas na Stable

**Verificado no código.** Até a 06.6.2, cada capacidade dependia de uma variável lida no início do processo: `ALLOY_ASTRO_HID_READ=read-only`, `ALLOY_ASTRO_HID_NATIVE=enabled`, `ALLOY_ASTRO_AUDIO_WRITE=enabled`, `ALLOY_ASTRO_METER=enabled`, `ALLOY_ASTRO_EQ_READ=validation`, `ALLOY_ASTRO_EQ_WRITE=enabled` e `ALLOY_ASTRO_EQ_SAVE=enabled`. Também existem modos `validation*` e variáveis de bancada usadas apenas em binários de teste. A combinação de firmware exigida pela gravação persistente está no código. Desde a 06.6.3, essas variáveis valem só no Dev; a Stable usa o perfil tipado ([detalhes](#detalhes-da-implementação-0663)).

**Decisão.** A Stable não exige digitar variáveis de ambiente e não habilita todas as operações físicas indiscriminadamente.

**Decisão (D7) — perfil de capacidades por release, sem consentimento inicial.**

1. Cada release declara no código a lista das capacidades liberadas para produto, com o gate e a evidência de cada uma ([ASTRO_A50.md](ASTRO_A50.md#etapa-051--matriz-de-evidências)). Nada fora dessa lista pode ser habilitado na Stable.
2. Na Stable, as capacidades liberadas ficam disponíveis automaticamente quando atendem aos requisitos técnicos e de segurança. Não há aviso inicial obrigatório, consentimento global ou individual, interruptores de autorização, nem persistência de consentimentos. A leitura e observação normais seguem o ciclo de vida existente; o medidor só captura quando necessário e conforme as regras existentes. Uma ação explícita nos controles autoriza somente a operação correspondente, sem liberar operações fora do perfil. Exibir motivos contextuais de indisponibilidade quando faltar ACL, firmware compatível, identidade, trava ou segurança física. Não solicitar privilégios nem modificar ACL automaticamente.
3. A gravação persistente do EQ é sempre uma ação explícita, além de todas as condições já exigidas. Quando o headset também gravaria outros ajustes pendentes, a operação exige o aceite da lista exata deles; sem outros pendentes, grava direto. O aceite de riscos residuais a cada operação saiu com a decisão de 18/12/2026 na REF-013/017. Nenhum aceite genérico substitui o da lista.
4. Na Stable, os modos `validation*`, a leitura `ALLOY_ASTRO_EQ_READ=validation` como gate, as variáveis de bancada e as de simulação de dispositivos (D3) são ignorados ou ficam fora da compilação. As variáveis continuam aceitas no canal Dev.
5. Reavaliar a elegibilidade no backend no momento de executar cada operação. Perda de elegibilidade impede novos envios, invalida solicitações obsoletas e encerra sessões e capturas afetadas com segurança, preservando a confirmação e recuperação de operações já iniciadas. Não reaplicar nem desfazer estado físico automaticamente na abertura, reconexão ou mudança de elegibilidade.

**Alternativas avaliadas e não adotadas.** Não gravar variáveis de opt-in no `Exec` do `.desktop`, nem exigir consentimento inicial global ou individual: o usuário não precisa conhecer gates, HID ou PipeWire para operar os controles comuns. Preservar o design atual do Figma, usando avisos contextuais e confirmações específicas já necessárias. D7 substitui a proposta anterior de consentimento por capacidade; não altera os limites técnicos, os gates de desenvolvimento nem as exigências de segurança.

### Permissões do sistema

- **Decisão.** O aplicativo nunca roda como root (a sessão HID já recusa `euid` 0, verificado no código). O pacote não usa setuid, capabilities de arquivo, daemon ou serviço privilegiado. **Exceção aprovada em 12/12/2026 (0.2.0):** o auxiliar `setgid alloy-hid` do VATA PRO, nunca root, nas [condições da decisão](REDRAGON_VATA_PRO.md#decisão-auxiliar-setgid-alternativa-b-aprovada-em-12122026) ([ciclo no pacote](#auxiliar-do-vata-pro-no-pacote-076)).
- **Verificado no código.** As escritas PipeWire dependem apenas da sessão do usuário. A leitura e as escritas HID exigem ACL no hidraw da interface 06 da base A50, hoje aplicada temporariamente em cada ensaio autorizado.
- **Regra validada (06.6.7).** `/usr/lib/udev/rules.d/70-alloy-engine.rules`, com `TAG+="uaccess"` restrita ao hidraw da interface 06 da base `9886:002c`. A ACL vale para o usuário do assento ativo. Nenhuma ACL para o VATA PRO ou para outros dispositivos. Desde a 0.2.0, `71-alloy-engine-vata.rules` dá `root:alloy-hid 0660` só ao hidraw da interface 01 do VATA PRO (`0c45:5004`, revisão `0105`), sem `uaccess`.
- **Decisão (D5).** A ativação definitiva da regra ficou condicionada a um gate autorizado próprio (06.6.7): correspondência só com a interface pretendida, comparação de ACLs antes e depois, remoção que restaura o estado original e ausência de efeito em outras interfaces. **O gate foi aprovado em 11/12/2026** (registro em [TESTING.md](TESTING.md#gate-da-regra-udev--0667)). O pacote da `v0.1.0` instala a regra em `/usr/lib/udev/rules.d/`, sem script de instalação, e nunca chama `udevadm trigger` por conta própria. A instalação do pacote na sessão pertence à 06.6.8.

**Regra udev · instalação, atualização, remoção e reversão.**

- **Local e mecanismo.** `/usr/lib/udev/rules.d/70-alloy-engine.rules`, entre `60-persistent-hidraw.rules` (que importa as propriedades USB) e `73-seat-late.rules` (que processa `uaccess`). A regra casa por `ID_BUS=usb`, `ID_VENDOR_ID=9886`, `ID_MODEL_ID=002c` e `ID_USB_INTERFACE_NUM=06`, no próprio hidraw. Não usa `ATTRS{idVendor}` junto de `ATTRS{bInterfaceNumber}`: são atributos de ancestrais diferentes, e o udev exige todas as chaves `ATTRS` no mesmo ancestral, então essa combinação nunca corresponde (era o defeito da regra de exemplo da 06.6.6). O acesso é a ACL `uaccess` do assento ativo, nunca `chmod` global nem grupo.
- **Reconexão após instalar.** O hook do pacman (`30-systemd-udev-reload`) só recarrega as regras (`udevadm control --reload`). A ACL é aplicada quando a base for (re)conectada. Reconecte o cabo USB da base. Não há `udevadm trigger` automático.
- **Atualização.** O arquivo é substituído e as regras são recarregadas. O nó já existente mantém a ACL, e uma regra alterada só vale na próxima reconexão.
- **Remoção do pacote.** A regra some e o hook recarrega as regras. A ACL do nó atual **permanece** até a próxima reconexão da base, quando o nó nasce de novo como `root:root 600`, sem ACL (observado na bancada). Se quiser revogar na hora, reconecte a base.
- **Reversão manual.** Remover o pacote (ou apagar `70-alloy-engine.rules` de `/usr/lib/udev/rules.d/`), executar `udevadm control --reload` e reconectar a base. Nenhuma ação em outros dispositivos.

### Regra do mouse DEX no pacote

A partir da 0.4.0, o pacote instala `packaging/logitech-dex/72-alloy-engine-dex.rules` em `/usr/lib/udev/rules.d/`, com o mesmo mecanismo, ciclo e reversão da regra do A50.

- **Alcance.** `uaccess` só no hidraw da interface 02 do mouse no cabo (`046d:c0a0`, revisão `3703`) e do receptor (`046d:c54d`, revisão `1404`). Ficam sem acesso as interfaces 00 e 01, com movimento, botões e teclas, e o nó que o kernel pode criar para o mouse pareado, por onde passam os movimentos.
- **Outros mouses.** O mesmo receptor acompanha outros modelos, e a regra não os distingue. O Alloy só usa o receptor que informa um DEX pareado.
- **Outra revisão.** Uma atualização de firmware que mude a revisão USB deixa o mouse sem acesso e sem suporte até nova validação.
- **Validação.** Correspondência conferida com o udev e [dispositivos simulados](TESTING.md#mouse-dex-na-stable-e-no-pacote). No aparelho, a regra foi usada em cópia temporária nos ensaios de 25/12/2026. A instalação pelo pacote pede autorização e a conferência das ACLs, como na D5.

### Auxiliar do VATA PRO no pacote (07.6)

**Implementado na 07.6.** O auxiliar e a configuração da bancada da 07.5 entram no pacote sem mudança de conteúdo:

| Arquivo do pacote | Origem | Estado instalado |
| --- | --- | --- |
| `/usr/lib/alloy-engine/alloy-hid-helper` | `cargo build --release --locked -p alloy-hid-helper` | No arquivo do pacote, `root:root 0755`, sem privilégio. O `alloy-engine.install` aplica `root:alloy-hid 2755` |
| `/usr/lib/sysusers.d/alloy-hid.conf` | `packaging/vata-helper/alloy-hid.sysusers` | Grupo de sistema `alloy-hid`, sem membros |
| `/usr/lib/tmpfiles.d/alloy-hid.conf` | `packaging/vata-helper/alloy-hid.tmpfiles` | `/run/alloy-hid` `0770`, `vata.state` e `vata.journal` `0660`, todos `root:alloy-hid` |
| `/usr/lib/udev/rules.d/71-alloy-engine-vata.rules` | `packaging/vata-helper/71-alloy-engine-vata.rules` | Interface 01 do VATA PRO, `GROUP`/`MODE 0660`, sem `uaccess` |

- **GID no destino.** O GID do grupo só existe no sistema de destino, e o pacman extrai o dono numérico. Por isso o binário vai sem `setgid`. Em `post_install` e `post_upgrade`, o `alloy-engine.install` cria o grupo pelo `sysusers` do próprio pacote, porque o hook `30-systemd-sysusers` só rodaria depois. Em seguida, aplica `chgrp` e depois `chmod 2755`, nessa ordem, porque a troca de grupo limpa o `setgid`. Em qualquer falha, o auxiliar fica sem `setgid` e o VATA fica indisponível (falha fechada). O script avisa se o grupo tiver membros. Os hooks do pacman criam `/run/alloy-hid` (`35-systemd-tmpfiles`) e recarregam o udev, sem `udevadm trigger`. Consequência esperada: `pacman -Qkk` aponta permissão e GID diferentes do arquivo do pacote no auxiliar.
- **Atualização.** O pacman substitui o auxiliar por um arquivo sem `setgid` até o `post_upgrade`. Nesse intervalo, o aplicativo o recusa (`helper_unavailable`). `/run/alloy-hid` nunca é recriado nem truncado: o `tmpfiles` com `f` só cria o que falta, e trava, limites e bloqueios sobrevivem.
- **Remoção.** Saem o auxiliar, a configuração e a regra. Ficam o grupo, que o Arch não remove, e `/run/alloy-hid`, que some no boot: um bloqueio do auxiliar continua valendo até a reconexão ou o boot. O `hidraw` da interface 01 mantém `root:alloy-hid 0660` até a reconexão, sem membros nem auxiliar. Reconecte o teclado para voltar a `root:root 0600`.
- **Retorno para a 0.1.0.** É a remoção acima mais a 0.1.0. A 0.1.0 não acessa o VATA e ignora `vata-recovery/`. O schema do banco é o mesmo (4).
- **Protocolo 2.** O aplicativo só aceita o auxiliar do caminho fixo do canal (`/usr/lib/alloy-engine/` na Stable, `/usr/local/lib/alloy-engine/` no Dev). A linha de comando leva a versão do protocolo (`vata --protocol 2 …`): um auxiliar da 07.5 recusa a gramática antes de abrir o nó (`usage`), e o aplicativo recusa respostas de outra versão. Assim, nenhum auxiliar anterior à correção de segurança da 07.5 executa uma escrita pedida pela 0.2.0, e um auxiliar novo não atende um aplicativo antigo.
- **Serialização entre canais.** Os auxiliares do pacote (Stable) e da bancada (Dev) usam o mesmo `/run/alloy-hid/vata.state`, com `flock`, limites de frequência e bloqueio da conexão. No aplicativo, os dois canais usam a mesma raiz de segurança (D2) e os mesmos registros `vata-recovery/`.
- **Transição da bancada do Dev.** A bancada da 07.5 instalou grupo, `tmpfiles` e regra em `/etc`. Com o mesmo nome de arquivo, essas cópias mascaram as do pacote, sem duplicar a regra. Depois de instalar o pacote, `scripts/vata-helper-dev.sh adopt` remove só as cópias de `/etc` idênticas às do pacote, sem tocar em `/run/alloy-hid` nem no grupo. Com o pacote instalado, `install` troca apenas o auxiliar do Dev e recusa um binário cujo protocolo não seja o atual. Nenhum comando apaga `/run/alloy-hid`, e `uninstall` só remove o grupo quando o pacote não está instalado.

## 5. Empacotamento inicial para Arch Linux

**Verificado no código.** `bundle.active` é `false`, há um único ícone PNG de 192 × 192 e os builds usam `npm run tauri build -- --no-bundle`. O bundler do Tauri não gera pacotes pacman. O frontend é embutido no binário pelo Tauri.

**Decisão (D4).** O pacote é gerado a partir de um checkout da tag de release:

- O checkout é limpo, feito a partir da tag anotada `vX.Y.Z`. O commit é verificado contra o registrado na release, e `git status` precisa estar vazio.
- O PKGBUILD recebe o código como fonte local: o checkout ou um arquivo `git archive` da tag. Ele não contém URL autenticada, token, chave SSH, `.netrc` nem caminho privado. A compilação não precisa de rede para o repositório.
- Fontes, ambiente de build, logs e pacote não carregam credenciais nem recursos privados. O conteúdo do pacote é listado e conferido antes da publicação. Ele não inclui `.git`, `diagnosticos/`, `experimentos/`, evidências ou dados locais.
- As dependências de terceiros vêm dos lockfiles, com `npm ci` e `cargo fetch --locked` antes da compilação. A compilação usa `--locked` e `--offline` quando possível.

**Proposta — estrutura.**

| Item | Proposta |
| --- | --- |
| Receita | `packaging/arch/PKGBUILD` versionado, com `pkgver` igual à tag sem o `v` |
| Build | `npm ci`, build do frontend e `cargo build --release --locked` da configuração Stable, com toolchain de `rust-toolchain.toml` e Node de `package.json` |
| Instalação | `/usr/bin/alloy-engine` |
| Integração | `/usr/share/applications/com.alloyengine.desktop.desktop`, ícones em `/usr/share/icons/hicolor/<tamanho>/apps/` e `scalable/`, documentação em `/usr/share/doc/alloy-engine/` |
| Licença | `/usr/share/licenses/alloy-engine/` `LICENSE`, `THIRD_PARTY_LICENSES.txt` e `NOTICE` |
| Artefato | `alloy-engine-X.Y.Z-N-x86_64.pkg.tar.zst` |
| Verificação | `namcap` no PKGBUILD e no pacote, `ldd` do binário e build em chroot limpo (`devtools`) |

**Dependências de execução, a confirmar com `namcap`/`ldd`:** `webkit2gtk-4.1`, `gtk3`, `glib2`, `systemd-libs` (libudev), `libpipewire`, `sqlite` (o build atual usa o SQLite do sistema) e a biblioteca AppIndicator usada pela bandeja. **Dependências de build:** `rustup`, `nodejs`, `npm`, `clang`, `pkgconf` e cabeçalhos PipeWire/SPA. Nenhuma dependência é declarada sem verificação.

**Reprodutibilidade.** Tag, `Cargo.lock`, `package-lock.json`, `rust-toolchain.toml` e a versão de Node fixam as entradas. `SOURCE_DATE_EPOCH` vem do commit da tag. Duas compilações da mesma tag em chroot limpo devem ser comparadas, e qualquer diferença deve ser registrada. A reprodutibilidade bit a bit não é prometida antes dessa medição.

**Integração com a sessão.**

- Rofi (`drun`) e menus leem o `.desktop` instalado.
- Hyprland: regras de janela por classe dependem do `app_id` (§1). A medição do valor efetivo fica na Etapa 06.6.
- Waybar e bandeja: o ícone aparece pelo StatusNotifier já usado. O Alloy não fornece um módulo próprio de Waybar. Um módulo futuro não poderá abrir um segundo cliente HID ([DEVICE_CAPABILITIES.md](DEVICE_CAPABILITIES.md)).
- Início automático: a inscrição XDG pertence ao canal Stable e precisa ser validada com o pacote instalado na sessão Hyprland ([APP_SETTINGS.md](APP_SETTINGS.md)). No Hyprland que não consome XDG Autostart, a tela oferece uma linha para a pessoa colar; o Alloy não edita os arquivos dele (REF-069).

**Implementado na 06.6.6.** `packaging/arch/` contém o `PKGBUILD`, `make-source.sh` (gera o arquivo `git archive` de um commit ou tag, o commit completo e uma cópia do PKGBUILD com os `sha256sums`; exige árvore limpa), o `.desktop`, os ícones hicolor de 16 a 512 px mais o SVG (cópia byte a byte da matriz 03B de `src/assets/alloy-03b.svg`, gerados por `generate-icons.sh`), o aviso (`NOTICE`) e a regra udev. Na 06.6.6 a regra era só um exemplo inativo em `/usr/share/doc/alloy-engine/examples/`. Após o gate da 06.6.7 ela é instalada como `70-alloy-engine.rules` em `/usr/lib/udev/rules.d/` (D5). O pacote não instala serviço, daemon nem autostart e não executa `udevadm`.

- O `prepare()` confere que o commit do arquivo (`git get-tar-commit-id`) é o declarado e que `pkgver` é a versão do aplicativo. A compilação usa `npm run build:stable -- -- --locked` (o CLI do Tauri liga `custom-protocol`; `cargo build` direto carregaria a `devUrl`), `ALLOY_SOURCE_COMMIT` e `--remap-path-prefix`, sem caminhos de build no binário.
- `options=(!debug !lto)`: o `-flto` do `makepkg.conf` gera objetos que o `rust-lld` não liga no wrapper C do `libspa-sys`.
- Rust (`rust-toolchain.toml`) vem do rustup dentro de `$srcdir`. Node e npm são os do Arch (26.15.0 e 12.2.3, enquanto `package.json` fixa 26.13.1), pois só constroem o frontend. A reprodutibilidade do `dist/` não depende deles, conforme a medição.
- A documentação instalada é README, CHANGELOG, APP_SETTINGS e ASTRO_A50, mais REDRAGON_VATA_PRO desde a 0.2.0 e LOGITECH_DEX desde a 0.4.0. A política de release fica fora do pacote por citar caminhos privados.
- Dependências: `cairo dbus gdk-pixbuf2 glib2 glibc gtk3 libayatana-appindicator libgcc libpipewire libsoup3 sqlite systemd-libs wayland webkit2gtk-4.1`.
- Limitações: a compilação precisa de rede para npm e crates (`npm ci`, `cargo fetch --locked`); o pacote definitivo sai da tag `v0.1.0`, ainda não criada.

### 5.1 Instalação em qualquer distribuição

**Decisão (REF-089).** A instalação principal não usa gerenciador de pacotes. Um comando, rodado com o usuário comum, baixa a release, confere o SHA-256 e instala em `~/.local/share/alloy-engine`:

```sh
curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh
```

O endereço responde a partir da release `v0.6.0`. O pacote do Arch ainda pode ser gerado, mas não se atualiza sozinho e não entra nas releases.

| Item | Como é |
| --- | --- |
| Transporte | AppImage gerado por `packaging/appimage/empacotar.sh`, extraído na instalação. Não depende de FUSE |
| Requisitos | Linux x86_64, glibc 2.39 ou mais nova e PipeWire instalado. O instalador confere os três e para antes de mudar algo |
| Pasta | `versions/<versão>/`, com a atual e a anterior; `current` e `previous` dizem qual é qual; `alloy-engine` é o lançador |
| Integração | Atalho em `~/.local/bin`, `.desktop` e ícones em `~/.local/share` |
| Acesso aos aparelhos | `permissoes.sh`, única parte que pede senha: regras udev, `sysusers` e `tmpfiles` em `/etc`, auxiliar do VATA PRO em `/var/lib/alloy-engine`. São as mesmas regras e o mesmo auxiliar do pacote do Arch |
| Senha nas atualizações | Só quando muda o que `permissoes.sh` instala. `permissoes-id.sh` calcula essa identidade pelas fontes |
| Remover | O mesmo comando, com `sh -s remover` no fim. Os ajustes pessoais ficam |

**Motor de tela (REF-100).** O pacote leva um WebKitGTK, para abrir onde o sistema não tem um. Ao abrir, o executável procura o do sistema. Se ele carregar inteiro e não for mais velho que o do pacote, o Alloy recomeça com as bibliotecas do sistema, no mesmo processo e sem as variáveis do pacote. `ALLOY_MOTOR=pacote` mantém o do pacote, para comparar ou contornar um defeito.

**Licenças.** O AppImage leva WebKitGTK, GTK e outras bibliotecas do Ubuntu, algumas em LGPL. `licencas.sh` descobre de que pacote veio cada arquivo e inclui as licenças em `usr/share/doc/`. `FONTES.txt`, no pacote e na release, traz a versão de cada uma e onde baixar o código-fonte. Uma biblioteca sem origem conhecida interrompe a geração. `fontes.sh` baixa, nas versões exatas, o código-fonte de todas (97 fontes, 510 MB em 29/12/2026) para `Alloy-Engine-X.Y.Z-fontes.tar`, publicado em cada release. `LICENSE` e `THIRD_PARTY_LICENSES.txt` também entram no pacote.

**Início do AppImage.** O programa que extrai o pacote é o type2-runtime, do projeto AppImage, com a libfuse (LGPL), o squashfuse e outras bibliotecas. `runtime.txt` fixa a versão e a soma dele e das fontes: `empacotar.sh` recusa outro runtime, `fontes.sh` põe o código do type2-runtime, da libfuse e do squashfuse no mesmo tar, e `runtime-licencas.txt` leva as licenças no pacote.

**Assinatura.** Cada AppImage é assinado (minisign, pelo `tauri signer`), e o Alloy recusa uma atualização cuja assinatura não corresponda a `packaging/appimage/update.pub`. A chave privada fica só com o responsável, com cópia fora do computador, e nunca entra no Git, em conversa ou em log. Ela também não vai para a máquina que compila: `empacotar.sh` deixa a pasta sem assinatura, com as somas, e `assinar.sh` a termina no computador do responsável. Ele confere as somas, assina e recusa uma chave que não seja a que o pacote espera. Quem a perde não consegue mais atualizar as instalações existentes: cada pessoa teria de rodar o instalador de novo. Enquanto `update.pub` estiver vazio, `empacotar.sh` recusa gerar a release e o aplicativo mostra que a instalação não se atualiza.

A primeira instalação confia no HTTPS do GitHub, porque o instalador e a soma vêm do mesmo lugar.

**Limite aceito.** A assinatura é conferida no download. Depois, a pasta extraída fica gravável pelo usuário até a senha: um programa malicioso na conta dele poderia trocar `permissoes.sh` ou o auxiliar antes de o root usá-los.

**Janela de senha.** Na atualização, ela vem do `pkexec` e precisa de um agente do polkit, que o Hyprland não traz. Sem ele, a versão que pede senha não entra pelo aplicativo, e a tela manda usar o comando de instalação, que usa `sudo`.

## 6. Versionamento

**Decisão.** Semantic Versioning `MAJOR.MINOR.PATCH`, com tag `vX.Y.Z`.

**Verificado no código.** A versão `0.1.0` aparece em três lugares: `[workspace.package]` no `Cargo.toml` (herdada pelos crates), `package.json` e `src-tauri/tauri.conf.json`.

**Decisão.** Essas três declarações e o `pkgver` do PKGBUILD precisam coincidir. Uma verificação automática no CI (`npm run version:check`) compara os valores e, em uma tag, compara-os também com o nome da tag.

**Implementado na 06.6.5.** `scripts/version-check.mjs` compara a versão do `[workspace.package]`, das entradas `alloy-core` e `alloy-engine` do `Cargo.lock`, do `package.json`, das duas declarações do `package-lock.json`, do `tauri.conf.json` e, quando existir, do `pkgver` em `packaging/arch/PKGBUILD`. Exige `MAJOR.MINOR.PATCH`. Em uma tag (`--tag vX.Y.Z` ou `GITHUB_REF_TYPE=tag`), exige a tag `v<versão>` e a seção `## [X.Y.Z]` no [CHANGELOG](CHANGELOG.md). O job `frontend` do CI executa o script, e o workflow também roda em tags `v*`. O `build.rs` grava o commit curto da origem (`git rev-parse --short=7 HEAD`) na compilação; um empacotador sem metadados Git pode informá-lo pela variável de compilação `ALLOY_SOURCE_COMMIT`, que nunca é lida em execução. Sem commit conhecido, **Sobre** mostra *Commit não identificado*. A linha existente *Versão do Alloy Engine* exibe `0.1.0 · <commit>` na Stable e `0.1.0 · <commit> · Dev` no Dev, sem nova tela ou controle; a apresentação aguarda aprovação visual no Figma (§11).

**Decisão.** A versão declarada na `main` é a da última release ou a da release em preparação. A mudança de versão acontece em um PR próprio, *Prepara a release vX.Y.Z*, com changelog. O canal Dev exibe em **Sobre** a versão, o commit curto e o canal. A Stable exibe a versão e o commit da tag.

**Política para a série 0.x.**

| Incremento | Pode conter | Não pode conter |
| --- | --- | --- |
| MINOR (`0.Y.0`) | Funcionalidades, novas capacidades físicas liberadas, migrações SQLite aditivas e mudanças incompatíveis declaradas | Mudança incompatível sem nota, sem backup e sem procedimento de recuperação |
| PATCH (`0.Y.Z`) | Correções, restrições adicionais de segurança e ajustes de documentação | Migração SQLite, mudança de formato de exportação ou de registro físico, nova capacidade física ou dado que uma PATCH anterior da mesma MINOR leia com outro significado |

**Compatibilidade de dados entre PATCHes.** Não ter migração não basta para tornar o retorno seguro. Uma PATCH também precisa manter a **compatibilidade semântica**: todo valor que ela gravar no SQLite, nos payloads JSON de preferências, nos arquivos `.astroeq`, nos registros de recuperação ou nas quarentenas precisa ser lido com o mesmo significado pelas PATCHes anteriores da mesma MINOR. Exemplos que impedem a PATCH: um valor novo de enum, um campo cuja ausência mude o comportamento antigo, um domínio ampliado ou uma regra de revisão alterada. Nesses casos, a mudança vai para uma MINOR. Uma versão que encontrar um registro de segurança física que não consegue interpretar trata a conexão como em quarentena e não o ignora. Cada release declara no changelog, em *Retorno para versões anteriores*, até qual versão o retorno foi avaliado e com quais limites.

Toda mudança incompatível de dados ou comportamento aparece na seção *Incompatibilidades* do changelog. Os critérios para `1.0.0` ficam pendentes e incluem, no mínimo, a decisão sobre distribuição pública.

**Roteiro proposto, sem compromisso de data ou conteúdo.**

| Versão | Entrega |
| --- | --- |
| `v0.1.0` | Primeira Stable com o ASTRO A50 (Etapa 06.6) |
| `v0.1.x` | Correções da primeira Stable |
| `v0.2.0` | Integração consolidada do Redragon VATA PRO (Etapa 07) |
| `v0.3.0` | Refinamentos das Ondas 1 a 6 do [NOTAS-USO](docs/NOTAS-USO.md#ordem-de-execução), sem o mouse DEX |
| `v0.4.0` | [Onda 7](docs/NOTAS-USO.md#ordem-de-execução): mouse DEX, balanço invertido, botões de janela e animações, conforme os gates |
| `v0.5.0` | [Onda 8](docs/NOTAS-USO.md#ordem-de-execução): pesquisa nas Configurações, cor por tecla do VATA PRO, recarregamento suave e acertos |
| `v0.6.0` | [Onda 9](docs/NOTAS-USO.md#ordem-de-execução): instalação com um comando em qualquer distribuição, atualização pelo aplicativo e acertos do A50. Primeira release pública |
| `v0.6.1` | Correções da `v0.6.0` e [Onda 10](docs/NOTAS-USO.md#ordem-de-execução), com GNOME e KDE |
| Posteriores | Conforme o [plano](IMPLEMENTATION_PLAN.md#sequência-das-próximas-etapas), inclusive a Etapa 08 de integração e qualidade |

**Decisão.** Etapas de desenvolvimento não estão vinculadas a releases. Uma etapa pode terminar sem release, e uma release pode reunir várias etapas.

## 7. Fluxo de desenvolvimento e publicação

1. Implementação em branch de desenvolvimento ([guia de desenvolvimento](docs/DESENVOLVIMENTO.md#fluxo-de-desenvolvimento)).
2. Testes automatizados e validações locais.
3. Pull Request contra a `main`.
4. Revisão independente.
5. CI aprovado (`rust-core`, `frontend`, `desktop-linux`).
6. Merge manual na `main`.
7. Avaliação dos critérios de release (§9).
8. PR *Prepara a release vX.Y.Z* (versão e changelog), com o mesmo CI e revisão.
9. Tag anotada `vX.Y.Z` no commit de merge desse PR, criada pelo responsável.
10. Geração do pacote a partir do checkout da tag, em ambiente limpo, com checksums (D4), e assinatura no computador do responsável (§5.1).
11. Instalação e aceite no sistema-alvo (§9).
12. Publicação no GitHub Releases.
13. Atualização voluntária da Stable instalada.

**Decisão.** Nem todo merge gera release. Nenhuma Stable é publicada a partir de uma branch diferente da `main` (ou de uma `release/vX.Y` justificada). Um pacote que falhar no aceite não é publicado. A correção segue como nova versão, e a tag não é movida.

## 8. Atualizações e recuperação

| Situação | Procedimento |
| --- | --- |
| Primeira instalação | Executar o passo de perfil limpo e a importação dos registros de segurança (§2, D6) antes de abrir a Stable e antes de qualquer operação física |
| Atualizar | O Alloy procura uma release 15 s depois de abrir e a cada 6 h, baixa, confere a assinatura e mostra **Atualização pronta**. **Reiniciar e atualizar** troca a versão. Nada muda sem esse clique |
| Versão nova que não abre | Se ela sair, ou não mostrar a janela em 60 s, o lançador volta à anterior, com as preferências de antes da troca, e o Alloy avisa. O banco da versão que falhou fica em `backups/`. Ela só é oferecida de novo se a pessoa pedir |
| Atualizar o pacote do Arch | Encerrar a Stable e executar `pacman -U alloy-engine-X.Y.Z-N-x86_64.pkg.tar.zst`. O pacman não toca nos diretórios pessoais, então preferências, presets e registros ficam preservados |
| Migração SQLite | Na abertura, migrar em sequência e em uma transação. Antes de qualquer migração que altere `user_version`, o banco é copiado para `backups/preferences-v<schema>-<UTC>.sqlite3` no diretório do canal, e a migração é recusada se a cópia falhar (implementado na 06.6.4, [detalhes](#detalhes-da-implementação-0664)) |
| Banco de versão superior | O banco com `user_version` maior é recusado com `newer_database` e preservado intacto, sem cópia nem escrita ao lado. A interface explica que as preferências vieram de uma versão mais nova e indica *Retorno para versões anteriores* no changelog |
| Retornar a uma release anterior | Encerrar a Stable, consultar *Retorno para versões anteriores* no changelog das versões envolvidas e instalar o pacote anterior pelo cache do pacman ou pelo GitHub Releases. O retorno só é considerado seguro quando o schema e a compatibilidade semântica foram avaliados (§6). Caso contrário, restaurar manualmente o backup feito antes da migração e aceitar a perda das alterações posteriores. Nunca há downgrade silencioso de banco |
| Reinstalar | `pacman -S`/`-U` do mesmo pacote. Os dados ficam preservados |
| Recuperar instalação com problema | Executar `alloy-engine` no terminal para ver erros, conferir a integridade com `pacman -Qkk alloy-engine` e testar com um `XDG_DATA_HOME` temporário. A raiz de segurança física continua a mesma (D2) |
| Remover | `pacman -R alloy-engine` remove apenas arquivos do sistema. Dados pessoais e a raiz de segurança permanecem |
| Limpeza manual | Remover os diretórios do identifier Stable só por decisão do usuário. Antes de apagar registros de recuperação, na raiz ou nos legados, seguir a [retenção dos registros do EQ](DATA_MODEL.md#retenção-dos-registros-do-eq), porque um registro pode ser o único backup do estado original do headset |

**Decisão (REF-089).** Esta política dizia que não haveria atualizador. O usuário pediu um em 29/12/2026. A única conexão é com o GitHub, para `latest.json` e o pacote, sem identificação da pessoa ou dos aparelhos. **Baixar atualizações automaticamente**, em Sobre, desliga a busca periódica. Essa escolha fica em `updates.json`, na pasta da instalação: não entra na exportação nem em **Restaurar padrões**. O canal Development e o pacote do Arch não procuram versões.

### Retorno a uma versão anterior

1. Encerrar a Stable pelo menu da bandeja (**Sair**) e confirmar que nenhum processo `alloy-engine` do canal continua aberto.
2. Consultar, no [CHANGELOG](CHANGELOG.md), *Incompatibilidades* e *Retorno para versões anteriores* de todas as versões entre a instalada e a de destino.
3. Instalar o pacote anterior: `pacman -U /var/cache/pacman/pkg/alloy-engine-X.Y.Z-N-x86_64.pkg.tar.zst` ou o arquivo baixado do GitHub Releases, conferido pelo `SHA256SUMS`.
4. Se o changelog declarar o retorno seguro, abrir a versão anterior normalmente. Caso contrário, ou se ela recusar as preferências por serem de uma versão mais nova, restaurar o backup feito antes da migração:
   1. no diretório do canal (`~/.local/share/com.alloyengine.desktop/` na Stable), mover `preferences.sqlite3` e eventuais `preferences.sqlite3-wal` e `preferences.sqlite3-shm` para fora dele, sem apagá-los;
   2. copiar o arquivo de `backups/` cujo `v<schema>` corresponde ao schema da versão de destino como `preferences.sqlite3`;
   3. abrir a versão anterior. As alterações feitas depois da migração ficam no arquivo guardado no passo 1, não no restaurado.
5. Nunca editar `user_version` à mão nem apagar backups: o Alloy não faz downgrade de banco. Registros de segurança física ficam na raiz comum (§3) e não fazem parte desse procedimento.

O procedimento foi exercitado com perfis descartáveis no teste `restoring_a_backup_returns_the_previous_state`. Uma versão que não interpreta um registro de segurança física recusa as operações físicas (`UnreadableRecord`), em vez de ignorá-lo (§6).

### Detalhes da implementação (06.6.4)

- **Momento da cópia.** Dentro da transação `IMMEDIATE` da migração, depois de ler `user_version` e antes do primeiro comando de migração. Um banco novo (`user_version` 0) não tem o que preservar: o schema e a versão sempre são gravados juntos. Um banco já atual não é copiado.
- **Consistência.** O SQLite recusa copiar pela conexão que detém a trava de escrita, então uma segunda conexão lê as páginas confirmadas, inclusive as que ainda estão no WAL, enquanto a migração mantém essa trava sem ter escrito nada. Nenhum outro processo confirma escritas no intervalo, e a cópia é o estado exato que será migrado. Uma origem ocupada é tentada no máximo 20 vezes. A cópia é conferida com `PRAGMA integrity_check` e com o `user_version` de origem, e depois sincronizada no disco com o diretório. A criação de `backups/` é persistida pela sincronização do diretório do canal antes da cópia.
- **Sem sobrescrita.** O arquivo é criado com `create_new`. Se o nome já existir, recebe o sufixo `-2`, `-3` etc. Em qualquer falha, só o arquivo criado nessa tentativa é removido, e a abertura falha com `backup_failure`, sem alterar o banco.
- **Mensagens.** `newer_database` e `backup_failure` substituem, para o banco de preferências, o `incompatible_schema` genérico e o `storage_failure`. Aparecem nos lugares em que os erros de preferências já aparecem, sem nova tela ou notificação. `incompatible_schema` continua para arquivos importados.
- **Escopo.** Cada canal migra apenas o próprio diretório. Nenhuma migração nova foi criada, e os perfis pessoais existentes não foram abertos, movidos nem migrados; o perfil limpo da primeira Stable fica para a 06.6.8.
- **Registros de segurança física.** Já tratados de forma conservadora: um registro de nome ou versão desconhecida faz `scan` falhar com `UnreadableRecord`, o que recusa toda operação física, e uma importação ilegível fica marcada como `failed` (testes de `safety`).

## 9. Critérios de aceite de uma Stable

Uma release só é considerada apta à instalação quando:

- os testes obrigatórios do [guia de desenvolvimento](docs/DESENVOLVIMENTO.md#desenvolvimento-local) passam no commit da tag;
- o CI do PR de preparação e do merge está verde (exceção só para a 0.3.0, a 0.4.0 e a 0.5.0, decidida pelo responsável a cada versão, em 25/12/2026, 26/12/2026 e 29/12/2026: com o CI do GitHub desativado, as verificações dos três jobs rodam fora dele, no commit final, com o resultado em [TESTING.md](TESTING.md));
- o build release e o pacote foram gerados a partir do checkout da tag em ambiente limpo, sem credenciais, com `namcap` sem erros não justificados;
- a instalação, a abertura pelo Rofi e o encerramento pelo menu e pela bandeja foram verificados no sistema-alvo;
- as funcionalidades incluídas foram validadas no binário instalado, e as não incluídas aparecem como indisponíveis;
- não há regressões bloqueantes conhecidas;
- a fluidez do **pacote final** foi comparada com a da release anterior instalada, no sistema-alvo e na taxa do monitor dele: abrir e fechar um aparelho e as Configurações, em rodadas alternadas, com quadros, maior intervalo e processador anotados. Uma queda que se repete nas rodadas segura a publicação até ser explicada (REF-100);
- os temas claro e escuro foram validados no WebKitGTK real;
- a persistência foi verificada: preferências e presets sobrevivem à atualização a partir da release anterior (a partir da `v0.1.1`), e o retorno declarado no changelog foi exercitado quando a release altera dados;
- o isolamento entre Stable e Development foi verificado, com os dois canais abertos (§3);
- a segurança de acesso ao hardware foi verificada: raiz compartilhada e suas falhas, trava entre processos para HID, PipeWire e medidor, capacidades limitadas ao perfil da release e disponíveis sem consentimento inicial, escritas apenas por ação explícita, confirmação de gravação persistente por operação, simulação de dispositivos ausente na Stable, prévias calculadas identificadas e nenhuma reaplicação na abertura;
- a documentação, o changelog e as limitações estão atualizados.

**Decisão.** Ensaios físicos anteriores não são repetidos quando a release não altera o transporte, os gates, as condições de firmware ou o caminho de escrita envolvidos. A nota da release cita a evidência vigente. Uma mudança nesses pontos reabre o gate correspondente ([TESTING.md](TESTING.md#gates-por-capacidade-física)).

## 10. GitHub Releases

Cada release traz, quando aplicável:

- `Alloy-Engine-X.Y.Z-x86_64.AppImage`, `instalar.sh` e `FONTES.txt`, gerados juntos por `packaging/appimage/empacotar.sh` no Ubuntu 24.04 (§5.1); a assinatura `.sig` e `latest.json`, de `packaging/appimage/assinar.sh`; e `Alloy-Engine-X.Y.Z-fontes.tar`, por `packaging/appimage/fontes.sh` na mesma máquina e no mesmo dia, porque versões antigas saem do repositório do Ubuntu. `latest.json` faz as instalações enxergarem a versão: publicar a release completa de uma vez, a partir de um rascunho;
- o pacote `.pkg.tar.zst`, se houver, e o `SHA256SUMS`;
- a versão, a tag e o commit de origem;
- o changelog com *Incompatibilidades*, *Retorno para versões anteriores*, *Adicionado*, *Corrigido* e *Limitações conhecidas*;
- instruções de instalação, atualização, retorno e remoção (§8);
- as dependências de execução;
- as capacidades físicas liberadas, com a combinação de firmware e o link da evidência;
- as capacidades indisponíveis e o motivo.

**Decisão (29/12/2026).** O projeto foi aberto em 30/12/2026, num repositório público novo, sob a GPL 3.0. O repositório anterior fica privado, com os PRs e as releases até a `v0.5.0`.

Tipos de release:

- **Stable pessoal (até a `v0.5.0`):** release no repositório privado, marcada *Uso pessoal — não redistribuir*. Ela pode depender de recursos gráficos sem autorização de redistribuição registrada.
- **Release pública:** exige licença do projeto, verificação de licenças transitivas, autorização dos recursos gráficos, pesquisa de marca e decisão de visibilidade ([DOCUMENTATION_REVIEW.md](DOCUMENTATION_REVIEW.md)). Antes de cada uma, rodar `npm run licenses:generate` e conferir se `THIRD_PARTY_LICENSES.txt` mudou.

**Pendente.** Criar a chave de assinatura das atualizações (§5.1).

## 11. Decisões registradas e pendências

| ID | Decisão do responsável | Seção |
| --- | --- | --- |
| D1 | Manter `com.alloyengine.desktop` (Stable) e `com.alloyengine.desktop.dev` (Development) | §1 |
| D2 | Raiz de segurança por usuário, resolvida pela base de contas e imune a variáveis XDG, com validação de dono, permissões e falhas | §3 |
| D3 | Simulação de dispositivos restrita ao canal Development. Prévias visuais calculadas (RGB, curva do EQ) permitidas na Stable quando identificadas | §1, §3, §4 |
| D4 | Pacote gerado do checkout da tag, sem credenciais privadas | §5 |
| D5 | Ativação definitiva da regra udev só após o gate específico | §4 |
| D6 | Stable com perfil limpo, dados anteriores preservados como backup e cópia verificada dos registros de segurança antes da primeira execução física. Nada movido ou excluído agora. `~/.local/share/alloy-stable/` preservado até identificar a origem | §2 |
| D7 | Stable sem consentimento inicial global ou por capacidade. Perfil de release e requisitos técnicos no backend; escritas comuns por ação explícita, gravação persistente com confirmação e aceite por operação. Dev mantém opt-ins. | §1, §3, §4 |

| ID | Pendência | Encaminhamento |
| --- | --- | --- |
| I1 | `app_id` Wayland efetivo com e sem `enableGTKAppId` e regras do Hyprland | Resolvido na 06.6.1: classe igual ao identifier pelo nome do programa ([TESTING.md](TESTING.md#canais-e-isolamento--0661)) |
| I2 | Mecanismo de instância única por canal | Resolvido na 06.6.1: trava por canal e ativação por D-Bus ([detalhes](#detalhes-da-implementação-0661)) |
| I3 | Lista exata de dependências de execução e biblioteca AppIndicator | Resolvido na 06.6.6: `namcap` e `ldd` ([TESTING.md](TESTING.md#pacote-arch--0666)). `libayatana-appindicator` é carregada por `dlopen` e declarada à mão |
| I4 | XDG Autostart com o pacote instalado na sessão Hyprland | Resolvido na REF-069: [três logins reais](TESTING.md#ref-069--iniciar-com-o-sistema) com o pacote instalado, em 25/12/2026. Antes disso: Limitação registrada na 06.6.8: o autostart não está implementado (`ServiceStatus::NotImplemented`), o pacote não instala entrada XDG e `xdg-desktop-autostart.target` está inativo na sessão. Nenhum mecanismo novo. Iniciar com o sistema e minimizado seguem indisponíveis |
| I5 | Ícones derivados da 03B e autorização dos recursos gráficos | Aprovado pelo responsável: uso da marca 03B original e dos recursos gráficos existentes autorizado na release pessoal; identidade visual preservada integralmente. Em 29/12/2026, o responsável confirmou que a marca e os desenhos Alloy Core são dele; imagens dos periféricos originais ficam fora do repositório público |
| I6 | Exclusão entre duas instâncias com hardware real | Ensaio autorizado opcional, depois de passar com transporte falso |
| I7 | Reprodutibilidade de duas compilações da mesma tag | Medido na 06.6.6 com a origem candidata: binário e arquivos instalados idênticos; só `.PKGINFO` (`builddate`), `.BUILDINFO` e `.MTREE` diferem. Repetido com a tag em cada release; na `v0.3.0`, o `.MTREE` não foi comparado ([registro](TESTING.md#pacote-da-release-v030-25122026)); na `v0.4.0`, foi, e só mudam as datas e as somas de `.PKGINFO` e `.BUILDINFO` ([registro](TESTING.md#pacote-da-release-v040-27122026)); na `v0.5.0`, o `.PKGINFO` também saiu igual, e só muda a pasta da compilação no `.BUILDINFO` ([registro](TESTING.md#pacote-da-release-v050-29122026)) |
| I8 | Origem de `~/.local/share/alloy-stable/` | Identificada na 06.6.8 e preservado intacto: `XDG_DATA_HOME` alternativo de execuções manuais de 07/12/2026 de um binário release copiado para `~/.local/opt/alloy-engine/` (histórico do shell, três execuções, 11:11, 13:27 e 13:42). Sem registros de recuperação nem quarentenas. Não migrado nem importado ([TESTING.md](TESTING.md#aceite-da-release-stable--etapa-066)) |
| I9 | Lista final de fontes da importação dos registros de segurança | Inventário da 06.6.8 em [TESTING.md](TESTING.md#aceite-da-release-stable--etapa-066), aguardando confirmação do responsável antes da importação |
| I10 | Apresentação de versão, commit e canal em **Sobre** (linha existente *Versão do Alloy Engine*, 06.6.5) sem referência aprovada no Figma | Aprovada pelo responsável na 06.6.8, sem alterar layout, controles nem Figma |
