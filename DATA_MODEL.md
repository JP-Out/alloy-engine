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

## Nome de exibição do dispositivo

Adicionar `custom_display_name` como texto anulável em `device_preferences`. Registros antigos iniciam com `NULL`, e o nome efetivo é o personalizado ou o original do dispositivo. O ID local estável, fabricante, modelo, nome original e identificadores de transporte permanecem independentes. A renomeação não altera firmware, Bluetooth nem a identificação no SO. Duas unidades podem usar o mesmo nome. Na reconexão, reaplicar a preferência apenas após reconhecer inequivocamente a identidade.

O núcleo Rust e a UI validam a mesma regra. Aparar espaços Unicode externos e exigir de 1 a 64 grafemas estendidos (caracteres percebidos pelo usuário, por exemplo uma letra com acento combinado). Preservar espaços internos e os caracteres digitados. Tratar o nome como texto de uma linha. Restaurar o original grava `NULL`. Gravar por ID e revisão numa transação local e publicar o nome efetivo apenas após commit. Falha ou revisão em conflito conserva o nome confirmado e permite nova tentativa. A mesma atualização alimenta todas as exibições, sem reenumerar o dispositivo.

Exportar o nome personalizado como exceção portátil no JSON de preferências. Incluir na prévia de exportação que os nomes são texto fornecido pelo usuário. Associar a exceção pelo vínculo portátil confirmado ou por associação explícita a uma unidade inequívoca (inclusive entre nomes duplicados). Nunca inferir a identidade pelo nome. Mostrar na prévia de importação qual nome será aplicado a qual unidade. Campo ausente preserva o valor local, `null` explícito restaura o original e texto inválido falha na validação sem gravar parcialmente. Itens sem associação confirmada ficam de fora do lote, com indicação na prévia. No reset global, remover nomes personalizados quando essa exceção estiver listada na confirmação. O reset não remove a identidade nem o nome original.

## Importação, exportação e restauração

Conforme APP_SETTINGS: JSON versionado, identificador Alloy Engine, preferências globais e exceções portáteis compatíveis. Limites de arquivo e profundidade propostos a definir/testar; rejeitar inválido, versão superior incompatível, valores fora de domínio e pares visualmente indisponíveis (preservar intenção antiga quando já existente no banco). Mostrar prévia e avisar campos desconhecidos; não executar conteúdo. Excluir logs, histórico, telemetria, biblioteca EQ, segredos e identidade física bruta. Referências portáteis opacas exigem associação explícita à unidade atual; nunca associar pelo nome apenas. Gravar lote local em transação após confirmação. Exportar arquivo temporário e substituir destino atomicamente, tratar falha sem perder original. Efeitos no SO são reconciliados depois, com estado efetivo e erro explícitos; não prometer atomicidade entre SQLite e desktop.

Restaurar preferências globais e exceções descritas na confirmação; preservar presets, logs, histórico e conteúdo físico. Reconciliar autostart pertencente ao Alloy. Estado de episódio de bateria segue deduplicação da política, não reenviar por reset. Presets `.astroeq` têm fluxo separado e validação integral conforme ASTRO_A50; não importar como configuração global.

## Privacidade

Não persistir áudio, digitação ou relatórios HID brutos por padrão. Logs não precisam de serial, caminhos pessoais ou nomes da máquina; exportação somente explícita com prévia sanitizada. Retenção e exclusão de logs precisam de critérios de teste. Recursos privados da investigação nunca entram no banco de produção ou exportação.
