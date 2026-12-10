# Alloy Engine — Persistência e modelo de dados

Modelo lógico proposto para SQLite. Definir migrações concretas e constraints ao iniciar o código. Valores físicos confirmados pertencem ao snapshot do adaptador; cache histórico não habilita escrita. Preferências do sistema pertencem aos respectivos serviços.

## Entidades e invariantes

| Entidade | Chave e conteúdo | Regras |
| --- | --- | --- |
| `app_preferences` | singleton, versão/revisão, preferências de APP_SETTINGS | Defaults centralizados; valores solicitados e efetivos distintos |
| `device_identity` | ID opaco, vínculo local verificado, categoria, modelo, última presença | Não persistir identidade individual ambígua; nenhum ID efêmero como chave |
| `device_preferences` | FK device, nome personalizado opcional, modo de representação, par visual, modo de bateria, limiar | Exceção individual por identidade inequívoca; herança conforme APP_SETTINGS |
| `device_access` | FK device, último acesso intencional | Não atualizar em polling, reconexão, abas internas ou restauração |
| `home_custom_order` | FK device, posição única | Atualizar lista atomicamente; preservar posições de itens ocultos |
| `window_session` | singleton, rota, identidade opcional, grade/lista, contexto válido | Não persistir modal nem intenção de hardware; fallback à Home |
| `eq_presets` | UUID estável, origem, nome, schema, revisão, timestamps | Fábrica imutável; personalizados com identidade independente do nome |
| `eq_bands` | FK preset, índice, ganho, frequência, largura Q12 | Cinco bandas; inteiros originais e constraints do ASTRO_A50; atualizar conjunto em uma transação |
| `lighting_restore` | device, modo, slot, último brilho positivo verificado, contexto | Referência de restauração, não fonte de estado; invalidar contexto incompatível; nunca reaplicar automaticamente |
| `battery_episode` | device, limiar/contexto, episódio ativo, aceite do serviço, rearme | Uma notificação por episódio; persistir deduplicação e não rearmar por desconexão |
| `diagnostic_log` | ID, instante UTC, nível, componente, mensagem sanitizada | Retenção por idade e tamanho; limites definidos e testados antes de release |

Chaves estáveis e IDs independentes de nomes; FKs explícitas, revisão otimista para atualizações concorrentes, timestamps UTC (apresentação localizada). Separar schema do banco, versão de IPC e schema de exportação. Preferir campos tipados e constraints; dados extensíveis só em payload validado com versão. Fábrica pode ser fixture imutável em vez de tabela gravável, mantendo os mesmos IDs. Operações de memória nativa não são transações SQLite e nunca simulam atomicidade física.

## Inicialização, migração e falha

Abrir banco em diretório de dados do usuário resolvido pelo ambiente, não no diretório de instalação. Criar schema e defaults uma vez; migrar sequencialmente em transação, com backup local antes de migração destrutiva. Banco de versão superior deve bloquear escrita, informar incompatibilidade e preservar arquivo. Falha de migração/abertura não sobrescreve banco com defaults; permitir diagnóstico e recuperação explícita. Testar concorrência, interrupção, disco cheio, backup/restauração e integridade. Definir política de journaling e busy timeout após teste. Restringir acesso local conforme permissões do usuário.

### Sessão da Home

A migração SQL 002 inicializa `window_session` com apresentação `grid` e revisão 0. O formato de tema e a revisão da tabela `app_preferences` permanecem compatíveis com o esquema 001. A alteração de apresentação valida o enum e a revisão e confirma por transação. Somente a última apresentação cruza o reinício nesta etapa. Foco, rolagem e rota ficam na sessão corrente.

## Esquema 003 e intercâmbio local

A migração 003 é aditiva e transacional. Preserva o tema com sua revisão original e a apresentação da Home na tabela da sessão. As demais preferências globais ficam em um payload JSON validado e compartilham a revisão existente. A última rota é um contrato separado e não persiste modal ou trabalho pendente. Identidade, preferências, acesso, ordem e registros têm tabelas próprias. IDs da simulação são verificados contra o catálogo antes de gravar.

O formato portátil atual é `alloy-engine` v1 e limita a leitura a 128 KiB e 64 exceções. `preferences` é obrigatório e pode ser parcial. `exceptions` é opcional. Cada entrada tem `reference` anônima. O membro `customName` ausente preserva a escolha existente e o valor `null` a restaura. `battery` e `keyboard` são políticas tipadas, associadas apenas a um modelo compatível. O arquivo omite IDs locais, logs, ordem, histórico e estado da sessão. Campos desconhecidos são informados na prévia. Uma associação omitida deixa a unidade local intacta.

A prévia mantém o conteúdo validado em memória com token e revisão. Confirmar revalida o lote e faz uma única transação. Conflito de revisão invalida o token obsoleto e descarta as associações do rascunho. Selecionar novamente o arquivo cria outra prévia vinculada à revisão atual, com nova confirmação explícita. O seletor de arquivos pertence à plataforma. A exportação usa arquivo temporário no diretório de destino e substituição atômica. Restaurar remove as exceções, nomes personalizados e a ordem explícita após confirmação. Identidades, histórico, registros e a sessão existente permanecem no banco.

Os registros guardam até 256 eventos dos últimos 30 dias. O conteúdo usa marcadores de componente e códigos fixos, sem incorporar o texto bruto das exceções, erros de filesystem ou arquivos importados. A consulta e exportação oferecem intervalos de 1, 7 ou 30 dias.

## Nome de exibição do dispositivo

Adicionar `custom_display_name` como texto anulável em `device_preferences`. Registros antigos iniciam com `NULL`, e o nome efetivo é o personalizado ou o original do dispositivo. O ID local estável, fabricante, modelo, nome original e identificadores de transporte permanecem independentes. A renomeação não altera firmware, Bluetooth nem a identificação no SO. Duas unidades podem usar o mesmo nome. Na reconexão, reaplicar a preferência apenas após reconhecer inequivocamente a identidade.

O núcleo Rust e a UI validam a mesma regra. Aparar espaços Unicode externos e exigir de 1 a 64 grafemas estendidos (caracteres percebidos pelo usuário, por exemplo uma letra com acento combinado). Preservar espaços internos e os caracteres digitados. Tratar o nome como texto de uma linha. Na janela modal, Restaurar nome original preenche o rascunho. Confirmar a restauração grava `NULL`. Cancelar ou pressionar Escape conserva o valor anterior. Gravar por ID e revisão numa transação local e publicar o nome efetivo apenas após commit. Falha ou revisão em conflito conserva o nome confirmado e permite nova tentativa. A mesma atualização alimenta todas as exibições, sem reenumerar o dispositivo.

Exportar o nome personalizado como exceção portátil no JSON de preferências. Incluir na prévia de exportação que os nomes são texto fornecido pelo usuário. Associar a exceção pelo vínculo portátil confirmado ou por associação explícita a uma unidade inequívoca (inclusive entre nomes duplicados). Nunca inferir a identidade pelo nome. Mostrar na prévia de importação qual nome será aplicado a qual unidade. Campo ausente preserva o valor local, `null` explícito restaura o original e texto inválido falha na validação sem gravar parcialmente. Itens sem associação confirmada ficam de fora do lote, com indicação na prévia. No reset global, remover nomes personalizados quando essa exceção estiver listada na confirmação. O reset não remove a identidade nem o nome original.

## Importação, exportação e restauração

Conforme APP_SETTINGS: JSON versionado, identificador Alloy Engine, preferências globais e exceções portáteis compatíveis. Limites de arquivo e profundidade propostos a definir/testar; rejeitar inválido, versão superior incompatível, valores fora de domínio e pares visualmente indisponíveis (preservar intenção antiga quando já existente no banco). Mostrar prévia e avisar campos desconhecidos; não executar conteúdo. Excluir logs, histórico, telemetria, biblioteca EQ, segredos e identidade física bruta. Referências portáteis opacas exigem associação explícita à unidade atual; nunca associar pelo nome apenas. Gravar lote local em transação após confirmação. Exportar arquivo temporário e substituir destino atomicamente, tratar falha sem perder original. Efeitos no SO são reconciliados depois, com estado efetivo e erro explícitos; não prometer atomicidade entre SQLite e desktop.

Restaurar preferências globais e exceções descritas na confirmação; preservar presets, logs, histórico e conteúdo físico. Reconciliar autostart pertencente ao Alloy. Estado de episódio de bateria segue deduplicação da política, não reenviar por reset. Presets `.astroeq` têm fluxo separado e validação integral conforme ASTRO_A50; não importar como configuração global.

## Identidades reais na Etapa 04

A migração 003 permanece vigente. A coluna `device_identity.id` só recebe identidades de demonstração autorizadas nesta etapa. Os IDs opacos reais representam sessões de conexão e vivem na memória. As unidades verificadas em bancada não oferecem serial USB. Um vínculo físico persistente requer evidência individual e uma migração aditiva própria. Ordem personalizada, alias, restauração de rota e associação de importação exigem essa autoridade. Último acesso às conexões temporárias funciona na sessão. A Home pode mostrar as últimas conexões reconhecidas após remoção, sem fundi-las com uma reconexão por identidade presumida.

A geração de conexão se refere ao USB e é usada pela publicação do áudio. O campo `hidGeneration` identifica o contexto HID e muda em alterações de acesso ou reenumeração da interface. Após perda de continuidade, o ID temporário só é preservado se a mesma instância USB for revalidada. Em remoção confirmada seguida de nova conexão, o ID anterior fica restrito ao histórico da sessão.

Preferências globais são compartilhadas entre os modos. No modo real, o IPC oculta as exceções simuladas, a exportação não as inclui e a restauração do escopo real as preserva. Valores globais continuam sendo gravados na mesma transação, com as revisões existentes. O formato portátil permanece na versão 1 e sem IDs de inventário. O DTO de inventário passa para v3.

## Privacidade

Não persistir áudio, digitação ou relatórios HID brutos por padrão. Logs não precisam de serial, caminhos pessoais ou nomes da máquina; exportação somente explícita com prévia sanitizada. Retenção e exclusão de logs precisam de critérios de teste. Recursos privados da investigação nunca entram no banco de produção ou exportação.

## ASTRO · Estado e preferências

O snapshot do dispositivo mantém porta USB apenas como texto informativo da conexão atual. Instância do nó, revisões, telemetria, ativo/salvo, operação e intenções não entram em preferências ou no JSON portátil. O comando de política individual de bateria reutiliza `device_preferences.battery_json` da migração 003 e a revisão existente. Somente a autoridade de identidade persistente pode associar a exceção. A unidade real observada não tem essa autoridade. A máquina de episódio é testada separadamente e a emissão real depende de identidade, armazenamento de episódios compatível e confirmação do serviço.

O snapshot ASTRO informa capacidade de ganho e de mute separadamente. O canal dedicado do medidor envia apenas estado, dBFS e clip. O consumidor pode abandonar o canal ao fechar a tela, e o backend encerra a captura pelo ciclo da visualização. A publicação de nível não muda a revisão das operações de áudio. Nenhuma amostra é armazenada no SQLite ou no formato portátil.

## Biblioteca EQ do ASTRO A50 Gen 4

A migração 004 adiciona `eq_presets` e `eq_bands` ao mesmo banco de preferências. Somente presets personalizados são persistidos, com UUID v4, schema 1, revisão e timestamps UTC. Os cinco presets de fábrica usam IDs estáveis do catálogo imutável no núcleo e podem servir de origem para uma nova cópia. Nomes são texto de uma linha, validados pela regra local de 64 grafemas, e podem se repetir. Cada preset tem cinco bandas com ganhos, frequências e larguras Q12 inteiros. Edição e renomeação comparam a revisão antes de gravar, e duplicação, exclusão e exportação verificam a revisão de origem. A exclusão remove as bandas em cascata. Restaurar preferências globais preserva a biblioteca.

O seletor nativo entrega o conteúdo textual `.astroeq` e a prévia validada sem expor o caminho ao frontend. O limite de 16 KiB é checado antes da leitura e aplicado de novo ao conteúdo. A confirmação envia o mesmo texto à importação, que revalida e cria uma nova entrada em transação. A exportação valida o preset e a revisão selecionados e escreve o texto CRLF no destino escolhido pelo seletor, com substituição atômica. A estrutura aceita as cinco bandas do Gen 4 e rejeita campos e seções fora do formato documentado. O formato não carrega um identificador de geração. Para preservar o mínimo documentado do Alloy, `0.10` quantiza para Q12 409 e é a representação usada na exportação desse extremo. Os demais inteiros são serializados com o decimal exato.

O backup de recuperação do EQ físico fica em `astro-eq-recovery/`, no diretório de dados local do Alloy, separado do SQLite e das exportações portáteis. O esquema 1 conserva a revisão, o contexto USB/HID de sessão, o estado original, o estado confirmado antes da escrita e os ajustes nativos monitorados. Cada snapshot contém os três pares de bancos, a seleção e os bytes opacos de nome em campo privado. O diretório é privativo ao usuário e cada lote modificador recebe um arquivo novo e sincronizado antes de a escrita ser autorizada. Os arquivos sobrevivem à sessão, são mantidos para inspeção e não constituem identidade persistente nem fila de operações pendentes. O esquema 2, com `operation: "save_values"`, registra cada gravação. O registro `pending` é sincronizado antes do envio e guarda o slot, o firmware, a leitura dos seis bancos e dos dez pares nativos e o estado esperado. Um segundo arquivo com `confirmed` ou `indeterminate` aponta para o primeiro pelo nome e guarda a releitura ou a causa. Nenhum desses registros autoriza nova gravação. Uma falha ao gravar o backup ou o `pending` impede o envio. Se a última releitura anterior ao envio falhar ou divergir, ou se o adaptador recusar o relatório antes da transmissão, o segundo arquivo usa `aborted_before_send` com a causa. Se o resultado não puder ser gravado após o envio, o `pending` fica sem par, o snapshot publica `recordFailure` e a sessão recusa novas escritas até outra conexão. Uma falha ao gravar o `aborted_before_send` também é publicada, sem bloquear novas tentativas.

`astro-usb-blocked/` guarda arquivos vazios, nomeados pelo `boot_id` e pelo token da conexão USB, para cada conexão em quarentena, com operação do EQ interrompida ou com resultado de gravação sem registro. O worker os carrega ao iniciar, de modo que reiniciar o aplicativo não libera a conexão. A reconexão física gera outro token. Arquivos de boots anteriores não têm efeito. Se a pasta não puder ser lida, todas as conexões ficam em quarentena até uma leitura bem-sucedida. Se um bloqueio não puder ser gravado, ele continua valendo no processo e é tentado de novo. Nos dois casos, as escritas físicas ficam recusadas e o snapshot publica `recordFailure: "usb_block"`. Antes de cada escrita física, o worker grava o bloqueio da conexão. Esse bloqueio só é removido depois de uma escrita sem quarentena e sem interrupção. Se o registro prévio falhar, a escrita não começa. Um encerramento inesperado deixa a conexão bloqueada até a reconexão física.

### Retenção dos registros do EQ

O Alloy não exclui automaticamente registros de `astro-eq-recovery/`, porque qualquer um deles pode ser o único backup de um estado original. Cada arquivo tem poucos KiB e é criado somente em operações físicas autorizadas. Para limpeza manual, o usuário deve encerrar o Alloy e conferir se a memória atual coincide com o estado esperado. Também deve verificar se nenhum `pending` está sem `confirmed` ou `aborted_before_send` correspondente e se nenhum `indeterminate` aguarda inspeção. Só então pode arquivar ou remover os arquivos mais antigos. Os bloqueios de boots anteriores em `astro-usb-blocked/` podem ser removidos a qualquer momento. Uma retenção automática futura deverá preservar o registro mais recente de cada operação sem desfecho confirmado e exigir confirmação explícita.

## Canais e compatibilidade entre versões

Cada canal tem perfil próprio no diretório de dados do seu `identifier`: `preferences.sqlite3`, biblioteca EQ, registros e armazenamento da WebView. Nenhum canal abre ou migra o perfil do outro. Presets passam de um canal ao outro só por `.astroeq`. A primeira Stable começa com perfil limpo. O perfil anterior é preservado como backup, sem migração.

`astro-usb-blocked/` e `astro-eq-recovery/` deixam de pertencer ao perfil e passam à raiz de segurança física `~/.local/state/alloy-engine/hardware/`. Ela é resolvida pela base de contas do sistema, sem variáveis XDG, e validada quanto a dono, permissões e links. Os registros existentes são copiados com verificação a partir de fontes explícitas. A importação se repete a cada abertura e a cada aquisição da trava de dispositivo, e nenhuma operação física é autorizada antes de ela terminar. Os diretórios legados continuam sendo lidos e não são movidos. Uma falha na raiz ou nos legados coloca as conexões em quarentena.

O banco com schema superior já é recusado e preservado. A Etapa 06.6 acrescenta backup antes de cada migração. Na série 0.x, migrações só entram em versões MINOR. O retorno entre PATCHes também depende de compatibilidade semântica: valores gravados por uma PATCH precisam ter o mesmo significado para as anteriores da mesma MINOR. Um registro físico que a versão não interpreta vale como quarentena. Remover o pacote não apaga dados pessoais. Regras completas em [RELEASE_POLICY.md](RELEASE_POLICY.md#2-isolamento-dos-ambientes) e [atualizações e recuperação](RELEASE_POLICY.md#8-atualizações-e-recuperação).
