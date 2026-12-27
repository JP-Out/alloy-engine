# DEX-PERFIL · persistência nativa

Escopo de bancada do DEX 40b8c0a00000, aplicação MPM 37.03.0007, BL2 38.03.0007. [Ensaios anteriores](RESULTADOS.md) e [protocolo](PROTOCOL.md). Produto bloqueado. O ensaio individual de escrita foi encerrado. A autorização foi consumida. A autorização de host temporário do PR #54 não cobre esta etapa.

## Gate 6A · investigação sem escrita

A leitura local confirma setores íntegros e valores coerentes com a telemetria. Há uma transação pública candidata para substituir um setor. D47–D48 confirmaram depois a aceitação e a retenção apenas no setor 2 desabilitado. O momento em que o firmware altera a memória, a atomicidade, o desgaste e a recuperação de escrita parcial continuam desconhecidos. O resultado de SAVE_VALUES do ASTRO não transfere nenhuma garantia ao DEX.

### Escopo de 8100

- GET 0 descreve memória 1, formato de perfil 7, formato de macro 1, cinco perfis de usuário, um de fábrica anunciado, cinco botões e 16 setores de 255 bytes. GET 2 e 4 consultam modo e perfil em uso. Esses controles pertencem ao dispositivo. O índice do perfil ativo é separado do nível de DPI e do slot de enlace do receptor.
- O setor 0 é o diretório compartilhado. Cada entrada tem endereço de setor em dois bytes big-endian, habilitação e um byte preservado. No DEX observado, 1 habilitado, 2–5 desabilitados. Desabilitado não significa vazio. Cada setor 1–5 contém um perfil independente na leitura. A abrangência física de uma gravação ainda não foi medida.
- GET 5 lê blocos de 16 bytes. Setor e offset são inteiros de 16 bits big-endian. Para 255 bytes, ler 0, 16, …, 224 e 239. O byte 239 sobreposto deve coincidir. O CRC cobre os bytes 0–252, inclusive opacos. CRC-16/IBM-3740 (CCITT-FALSE), polinômio 1021 hex, inicial ffff, sem reflexão, XOR final 0000, resultado big-endian em 253–254. Vetor ASCII 123456789 → 29b1 hex.
- A sequência candidata das referências abre o setor com função 6 (setor, offset zero e comprimento 255, todos u16 big-endian), transmite em ordem pela função 7 (15 blocos de 16 e 15 bytes úteis no último relatório, preenchimento zero fora do tamanho) e finaliza com 8. Uma transação de 18 relatórios por imagem, cada qual com resposta correlacionada. É substituição integral mesmo para um único campo. Tratar o primeiro envio como potencialmente destrutivo. Não há prova de cancelamento seguro antes da finalização.
- Nenhuma função acima autoriza alterar modo, selecionar ou habilitar perfil, editar o diretório ou regravar os demais setores. Permanecem desconhecidos os efeitos internos sobre cópias, índices, perfil em RAM e outras áreas não lidas. Não usar escrita global, fallback, reset ou serialização que reconstrua campos.

### Mapa do setor de perfil

Offsets decimais a partir de zero. A preservação proposta é cópia exata da imagem lida, inclusive campos ausentes da interface. Não se atribui função a bytes desconhecidos.

| Bytes | Interpretação e força da evidência |
| --- | --- |
| 0, 1 | Índices de taxa de rádio e cabo. Perfil 1 contém 6 e 3, coerentes com 8000 e 1000 Hz nos GET por transporte. Perfis 2–5 contêm 3 e 3. Correspondência observada, sem prova de escrita. |
| 2, 3 | Índices de nível padrão e shift segundo PeriHub e #1676. Ambos zero na coleta anterior, significado não isolado fisicamente. |
| 4–28 | Cinco níveis, início 4 + 5i para i de 0 a 4. X e Y u16 little-endian, seguidos de um código LOD. Leituras coerentes com 800, 1200, 1600, 2400 e 3200 DPI, LOD 2. Não inferir rótulos nem milímetros. |
| 29–43 | Opacos. Referências propõem BHOP no byte 37. Sem comprovação local. |
| 44–47 | Dois u16 little-endian. Valores 60 e 300 no perfil 1, significado temporal proposto, sem prova de unidades ou causalidade. |
| 48–111, 112–159 | Áreas de vínculos primários e alternativos propostas. Cinco registros de quatro bytes observados em cada início. Preservar integralmente, sem interpretar ou executar ações. |
| 160–207 | Área candidata de nome UTF-16LE. Não decodificar, normalizar ou publicar. |
| 208–252 | Opacos. Há hipóteses de blocos de LED e reserva, sem controle de LED comprovado. |
| 253–254 | CRC do setor, validado localmente em D04 e D10. |

### Comparação das fontes públicas

- [Solaar, OnboardProfiles](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py) descreve leitura e escrita por setor. O carregador observado recusa formatos acima de 5 e a rotina global pode escrever o diretório e múltiplos perfis. Não usar como editor de formato 7.
- [PeriHub, leitura de formato 7](https://github.com/hex-dump/perihub/blob/b03e825ea879c365713d19bc9943790c49446224/crates/perihub-core/src/hidpp/profile.rs), [transação genérica](https://github.com/hex-dump/perihub/blob/b03e825ea879c365713d19bc9943790c49446224/crates/perihub-core/src/hidpp/mod.rs) e [relato do DEX](https://github.com/hex-dump/perihub/issues/32). Interpretador de leitura coerente com a unidade. A função genérica de escrita não demonstra suporte de gravação no DEX.
- [logi-cli, Features.swift](https://github.com/meech-io/logi-cli/blob/986f62cce5b46f08bd6eb6d561622430787fadb0/Sources/logi/Features.swift) e [relato em macOS](https://github.com/meech-io/logi-cli). Confirma a hipótese de transação e CRC. O editor de DPI usa o byte 1 como estágio, escreve ambos os eixos e pode preencher LOD. O byte 1 coincide com a taxa cabeada local. Não reproduzir esse editor.
- [libratbag #1676](https://github.com/libratbag/libratbag/pull/1676/files) em 30ffb47 propõe X/Y/LOD a partir de 4, duas taxas e campos opacos. Não transferir enumeração de LOD ou reconstrução do setor. [#1806](https://github.com/libratbag/libratbag/pull/1806/files) em f35c425 sugere LOD antes de X, força host para a família e admite preenchimento ff em falha de leitura. O endereço de X coincide, mas os demais pressupostos não estabelecem o layout nem a gravabilidade deste DEX. Ambos os PRs estavam abertos na consulta. Nenhuma dessas fontes substitui um ensaio nesta unidade.

## Gate 6B.1 · backup nativo validado

[Registro D41](RESULTADOS.md#d41--backup-nativo-do-diretório-e-dos-cinco-perfis). A sonda [backup_perfil.py](backup_perfil.py) abre a interface 02 como usuário comum para transmitir somente consultas. Confere o receptor, o vínculo e a versão das entidades, valida a instância e compara o identificador de unidade em memória. Duas passagens completas na mesma abertura, com 96 leituras de bloco por passagem. Compara os 1.530 bytes, os firmwares, a identidade e o contexto (descritor, modo, slot, sensor e taxa). A trava é consultiva. A triagem de processos não exclui escritores invisíveis.

O arquivo privado `setores.bin` concatena os setores 0 a 5 na ordem numérica, sem cabeçalho. O setor n ocupa [255n, 255n + 255), em bytes. O manifesto local contém hashes individualizados, identidade resumida e contexto. Os dois arquivos são criados sem sobrescrever, com modo 0600 em pasta 0700, sincronizados e relidos. Registrar os hashes independentemente do manifesto. O backup cobre todo o diretório e todos os perfis de usuário referenciados. Não constitui imagem dos 16 setores anunciados, da ROM, de áreas internas ou de macros. Não existe recuperação demonstrada para essas áreas.

## Gate 6B.2 · escopo do ensaio único

**Pergunta do ensaio.** O firmware desta unidade aceita substituir e restaurar os 255 bytes de um perfil desabilitado, mantendo o diretório e os demais perfis byte a byte e retendo a imagem após perda de alimentação externa e ciclo do interruptor?

**Alvo.** Setor 2 desabilitado, primeiro nível, somente X de 800 para 805 DPI. Os setores 2–5 coincidem integralmente. Preferir o 2 ao único ativo (1) reduz o impacto esperado de um perfil inválido. Um defeito no diretório, no firmware ou na alimentação ainda pode comprometer o mouse inteiro. Nunca habilitar o setor, mudar de modo ou trocar de alvo caso seja recusado.

| Campo | Referência | Candidato em RAM | Restauração |
| --- | --- | --- | --- |
| X, bytes 4–5 do setor 2 | 20 03 hex | 25 03 hex | 20 03 hex |
| CRC, bytes 253–254 | original | recalculado | original do backup |
| Todo o restante | original | idêntico, inclusive Y 800, LOD 2, taxas 3/3, botões e opacos | idêntico |

A simulação [simular_perfil.py](simular_perfil.py) recebe a pasta privada e o SHA-256 integral de D41. Valida e compara a imagem candidata somente em RAM. Os únicos offsets alterados na concatenação são 514, 763 e 764. A volta copia a fatia original [510, 765) do backup, sem reconstruir o perfil. Essa simulação não abre o HID, não publica uma imagem candidata e não prova reversibilidade física.

### Sequência condicionada a autorização

1. Registrar autorização específica para **uma ida no setor 2 e uma restauração exata desse setor**, separadamente identificadas. Nunca interpretar autorização de ida como autorização implícita de retorno. Pausar antes de cada troca física e ajuste de ACL. Usar cabo de dados c0a0 isolado, alimentação estável, bateria carregada e conexão direta. Não depender do rádio durante a gravação. Sem suspensão do computador, comandos concorrentes ou movimento durante o lote. Aguardar confirmação da mesma unidade após cada reenumeração.
2. Antes de qualquer envio modificador, validar offline o executor de bancada restrito às duas imagens, inclusive falhas injetadas em cada etapa. Reabrir e validar D41. Redescobrir revisão 3703, descritor, modelo e identidade da unidade, MPM, BL2 e 8100. Confirmar perfil 1 ativo em onboard, sensor 800/800, LOD 2 e taxa cabeada de 1000 Hz (seletor 00, índice 3, diferente do índice 6 do rádio). Duas novas leituras GET pelo cabo devem coincidir com D41 nos seis setores e entre si no contexto cabeado. Salvar e sincronizar essa referência contemporânea. A sonda de D41 é exclusiva do receptor. A coleta cabeada e o executor físico não fazem parte da etapa A–C.
3. Gerar em RAM a partir da referência apenas o candidato acima. Conferir CRC e lista exata de diferenças. Persistir fora do Git um diário com identidade privada, autorização, hashes, instância, fase e marca de envio pendente sincronizada antes de cada relatório modificador. Exigir exclusividade, nó contínuo, um relatório em voo, resposta no formato e correlação esperados e prazo finito, sem retransmissão. Usar a transação 6/7/8 de 6A só para o setor 2. Não executar nenhuma função modificadora de modo ou de seleção.
4. Após a ida exigir duas leituras integrais iguais ao candidato e contexto ativo inalterado. Aguardar confirmação física para o ciclo. Para evitar alimentação pelo cabo, desligar o interruptor, desconectar a alimentação USB, aguardar 10 s e reconectar e ligar como combinado com o responsável. Reconfirmar identidade com o responsável, renovar acesso se autorizado e comparar duas leituras com o candidato completo. Sem ação do app. A comparação de bytes no perfil inativo não demonstra que o sensor os aplicaria.
5. Só com correspondência total e autorização de volta, revalidar o candidato ainda presente. Transmitir uma única vez a imagem **original** do setor 2 retirada do backup verificado. Duas leituras imediatas e outras duas após um segundo ciclo físico confirmado devem reproduzir os seis setores, CRCs, hash integral e contexto cabeado originais. Verificar ACLs finais. Encerrar o diário apenas ao confirmar a restauração, mantendo evidência.
6. **Parada e quarentena.** Em qualquer divergência, erro, timeout, perda de permissão, mudança de instância inesperada, energia instável ou interrupção, parar imediatamente, registrar o último envio possível e avisar o responsável. Se houver envio potencial, considerar a gravação indeterminada. Não reenviar, completar um fluxo truncado, restaurar automaticamente, trocar de slot, resetar ou ciclar energia por conta própria. Preservar a alimentação e o diário. Bloquear novas escritas na unidade inclusive após reconexão. Uma inspeção GET de recuperação depende de orientação explícita, com duas leituras completas, comparação por byte e classificação em original, candidato exato ou outro estado. Original íntegro dispensa escrita. Candidato exato permite propor apenas o retorno autorizado à imagem original. Outro estado ou leitura impossível mantém a quarentena e exige avaliação independente antes de qualquer intervenção. O backup não garante recuperação de uma unidade que deixe de responder.

### Critério de decisão

Mesmo um ensaio positivo provaria somente retenção e restauração do campo X no setor inativo desta unidade. Não promover a escrita do slot 1, edição de taxas ou LOD, aplicação durante uso, resistência a inatividade, segurança contra falta de energia ou gravação no produto. Qualquer outro campo, ativação ou novo ensaio exige decisão própria.

## Gate 6B.2 · preparação da execução autorizada

O responsável aceitou o risco residual e autorizou o ensaio proposto, incluindo uma ida e uma restauração exata do setor 2. A autorização se restringe à unidade de D41 e não é reutilizável. O [executor de bancada](ensaio_perfil.py) tem três fases manuais, em instâncias USB distintas. Na ida, valida D41 e guarda uma referência cabeada antes de transmitir o candidato. Na volta, exige o candidato completo em duas leituras após o primeiro ciclo e só então permite a restauração. A fase final só consulta o aparelho. A presença de um diário incompleto bloqueia prosseguimento e repetição.

Antes de cada fase, confirmar a ação física com o responsável, validar a interface isolada e a ACL específica, garantir alimentação estável, manter o equipamento em repouso e inibir a suspensão do computador. Os registros e backups adicionais ficam no diretório privado de perfis do usuário. A correlação de cada resposta usa tamanho, relatório longo, destino, índice e função com software ID. Um ACK não substitui as leituras integrais. Prazo de cinco segundos por relatório modificador. Não limpar registros de quarentena para liberar um novo envio.

## Fechamento 6B.2 · 20/12/2026

[D47–D49](RESULTADOS.md#d47--20122026--ida-física-do-setor-2) confirmaram duas transações pelo cabo. O primeiro X armazenado no perfil 2 desabilitado passou de 800 para 805 DPI e voltou a 800. Cada imagem sobreviveu ao respectivo ciclo de energia. A última leitura dupla reproduziu integralmente D41. O controle da memória mostrou-se viável neste caso. O perfil ativo permaneceu intacto. Continuam pendentes o efeito em uso, a retenção após inatividade e a segurança de uma edição do perfil 1. Nenhum novo envio está autorizado.

## DEX-PERFIL-2 · sequência de ensaios independentes

[Mapa e backup D50](RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y). Antes de cada campo, `mapa_perfil.py` exige D41, a mesma unidade e duas leituras cabeadas idênticas. Guarda uma referência privada nova por campo. `campo_perfil.py` usa o executor com diário próprio, uma transação de ida, outra de volta e conferência final GET em três instâncias distintas. Cada ensaio depende de autorização individual após o respectivo backup. Sem automatizar o próximo campo.

| Campo no setor 2 | Única alteração além do CRC | Invariantes |
| --- | --- | --- |
| Y inicial | byte 6, 800 → 805 DPI em 6–7 | X 800, LOD 2, byte 1 = 3 |
| LOD inicial | byte 8, 2 → 1 | 800/800, byte 1 = 3 |
| Taxa do cabo | byte 1, índice 3 → 2 (1000 → 500 Hz) | byte 0 = 3, índices 0/0 e cinco níveis intactos |

Comparar todos os bytes de 0–5 e conferir 8061.2 no cabo após cada transação. Com perfil 2 inativo, o perfil 1 deve continuar em 1000 Hz mesmo ao testar o byte 1 do setor 2. A restauração sempre usa o setor original do novo backup. Divergência interrompe o executor sem retransmissão. Avisar o responsável e avaliar a recuperação pelo backup somente com identidade, canal e encerramento da transação comprovados. Não enviar dados às cegas em quarentena.

### Proposta separada para o perfil ativo

Somente após terminar os ensaios do perfil 2, obter outro backup duplo e autorização específica. Setor 1 habilitado, nível 0, primeiro X de 800 para 805. Simulação sobre D41 altera apenas os bytes globais 259, 508 e 509. O risco adicional é modificar o perfil efetivamente usado ao iniciar. Não habilitar outro slot nem forçar recarga. Registrar em 2202.5 o X atual e o X padrão separadamente. A aplicação imediata e a aplicação ao ligar são perguntas distintas. Em cada janela exigir duas leituras idênticas, incluindo estado do sensor. Antes do ensaio e após o ciclo final exigir o contexto original completo.

Usar dois ciclos com a mesma sequência física e a mesma porta, um após a ida e outro após restaurar. Para verificar inatividade e receptor sem gravar o perfil duas vezes, aproveitar o intervalo após o primeiro ciclo, antes de restaurar. Identificar c54d, WPID e slot de enlace, consultar os seis setores por rádio e comparar ao candidato. Somente se o nível ativo for 805, usar um marcador temporário host distinto por um passo e observar a volta ao onboard. Aguardar pelo menos 342 s sem atividade e sem consultas. Verificar com GET o modo, o valor do sensor, o perfil e os seis setores. Retornar ao cabo para a restauração. Sem gravação de memória pelo receptor. A mudança de transporte requer ação física e confirmação separada.

### Fechamento DEX-PERFIL-2

[D50–D65](RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y) encerram as quatro autorizações específicas. Y, LOD e taxa cabeada persistiram no perfil 2 desabilitado. O primeiro X do perfil 1 ativo mudou no sensor imediatamente e após ciclo. A leitura pelo rádio confirmou a mesma imagem e, após a inatividade, o retorno de X temporário 810 para 805 armazenado. O ciclo final confirmou restauração integral. Nenhum envio adicional está autorizado. A [matriz](../../LOGITECH_DEX.md) distingue armazenamento, aplicação e limites de uso.

## DEX-PERFIL-3 · plano do perfil ativo

Em cada ensaio, referência nova dos seis setores por duas leituras integrais idênticas no cabo antes da autorização. Revalidar os 1530 bytes, CRCs, FW e unidade antes de alterar. Conferir antes e depois de cada transação e após cada ciclo. Comparar o setor lido com a imagem candidata exata. Registrar também 2202.5 (X e Y atuais e padrões, LOD) e 8061.2 para distinguir memória, aplicação imediata e aplicação ao ligar. Estado estável ainda no valor anterior significa ausência de aplicação naquela janela. Leituras discordantes entre si ou mudança fora do campo interrompem o ensaio. Nenhuma ativação ou reaplicação para obter efeito.

| Ensaio | Único campo além do CRC | Conferência |
| --- | --- | --- |
| Y | byte 6, 800 → 805 | X 800, LOD 2, cabo 1000 Hz |
| LOD | byte 8, 2 → 1 | 800/800, cabo 1000 Hz |
| Cabo | byte 1, 3 → 2 | 8061.2 1000 → 500 Hz, rádio e níveis intactos |
| Nível 1 | X nos bytes 9–10, 1200 → 1210 | passo 10, índice 0 mantido, sensor continua em 800/800 |
| Índice inicial | byte 2, 0 → 1 | nível 1 original em 1200/1200, shift 0 |
| Rádio | byte 4, X 800 → 805 | taxa 8000 Hz pelo receptor, 1000 Hz ao voltar ao cabo |

### Critérios para LIGHTSPEED definidos antes do envio

Último ensaio, uma ida via c54d e restauração exclusiva pelo cabo. Exigir retorno do setor 1 já demonstrado em D64–D65, novo backup integral e isolado no cabo e dupla independente pelo rádio. Conferir vínculo 1 WPID 40b8, Model ID e assinatura de D41, firmware de ambos, memória, perfil e taxa. Usar o mouse próximo ao receptor, sem concorrentes. Critério conservador desta bancada para o rádio de pelo menos 50% em duas consultas estáveis de bateria em descarga, sem alerta de carga baixa. A porcentagem não mede reserva elétrica real. Sem confirmação, não iniciar.

Um pacote por vez, com destino 1. Abortar na primeira resposta ausente em 5 s, curta, sem correlação, erro, ACK parcial, evento inesperado no canal, perda de identidade ou acesso, leitura instável, CRC inválido ou delta imprevisto. Não retransmitir, completar transação truncada ou tentar restauração pelo rádio. Avisar e preservar o diário privado. Se o estado da transação for indeterminado, manter alimentação e quarentena até poder estabelecer encerramento e comunicação confiável. Com troca física confirmada para o cabo, verificar a mesma unidade em duas leituras GET. Original exato dispensa escrita. Candidato exato permite uma única restauração do setor 1 pelo backup aprovado. Outro estado exige isolar a divergência e confirmar integridade dos demais setores antes de recuperar. CRC inválido persistente, dados instáveis ou falha de identificação impedem restauração cega. Não tocar em diretório ou outros setores. Confirmar o retorno integral e telemetria em duas leituras imediatas e após ciclo. O backup não garante recuperação se o dispositivo deixar de responder.

### Manuseio do cabo e quantidade de ciclos

Para poupar a porta USB-C, manter a ponta do mouse encaixada e interromper a alimentação pela ponta do computador. Confirmar a saída do c0a0 no inventário USB e a presença isolada do c54d para o ensaio por rádio. Para verificar retenção por rádio, manter o receptor conectado e desligar o mouse pelo interruptor por 10 s, sem alimentação pelo cabo. Revalidar o vínculo e os seis setores após religar. Para restaurar, retirar o receptor e reconectar o cabo no computador. O ciclo de confirmação da restauração usa interruptor e desconexão pela ponta do computador por 10 s. Conferir em conjunto todos os campos, CRCs e telemetria em cada janela. Não misturar alterações de campos distintos na mesma transação.

### Fechamento DEX-PERFIL-3

[D66–D86](RESULTADOS.md#d66--20122026--dex-perfil-3-níveis-e-referência-de-y) encerram os seis ensaios. O byte 2 alterou o padrão e não o par efetivamente usado na partida. A escrita via LIGHTSPEED foi demonstrada para X do nível 0 e a volta foi exclusivamente pelo cabo. A última dupla após ciclo reproduziu os 1530 bytes originais. Nenhuma autorização de gravação em aberto.

## DEX · dois lotes pelo LIGHTSPEED

A sequência autorizada após D86 restringe-se a um lote A com três substituições cumulativas do perfil 1 (Y, LOD e índice de cabo), um lote B isolado para o índice de rádio e uma volta pelo cabo por lote. [Executor](lote_radio.py) e [simulações](test_lote_radio.py). Cada lote parte de um novo backup cabeado privado, duplo e idêntico à referência. O B exige confirmação da volta do A. Registram-se confirmação física e permissão por conexão. O cabo pode permanecer encaixado no mouse sem alimentação.

Cada ida valida o enlace, firmware, identidade, perfil, seis setores e CRCs em duas passagens pelo rádio. Exige antes de cada transação duas leituras de bateria estáveis em descarga, pelo menos 50%, além de exclusividade, contexto esperado, identidade e backup revalidados. Um relatório por vez. Exigir confirmação correlacionada dos 18 relatórios e nova dupla integral antes de prosseguir. Mudam apenas o campo escolhido e o CRC em cada etapa. Ausência de resposta, ACK incompleto, perda de acesso, divergência de dispositivo, CRC, imagem ou estado bloqueiam o restante do lote. Preservar o diário, avisar e não repetir. Recuperação somente pelo cabo em estado confiável conforme o protocolo de quarentena. Nunca sobrescrever às cegas uma transação indeterminada.

A retenção é aferida em um ciclo pelo interruptor por lote. No A, a taxa do cabo é conferida com o transporte ativo na volta antes de restaurar. No B, 8061.2 seletor 01 mede a configuração do rádio. Comparar com o backup após a volta. Uma conferência imediata da restauração não demonstra sua retenção após novo ciclo. A fase final GET pode aproveitar uma reinicialização natural em nova instância do cabo. Não atribuir ao A um ciclo isolado se houver outra escrita entre a restauração e a conferência.

[D87–D94](RESULTADOS.md#d87--20122026--lote-a-referências) registram as duas sequências concluídas. Todas as imagens previstas foram reproduzidas, inclusive a restauração imediata byte a byte nos dois lotes. As verificações de retenção ocorreram antes das restaurações. D95 verificou a referência final por GET após ciclo, com `conferencia_final.py`, sem reaplicar ajustes. Não repetir gravações.

## Ensaio dos níveis de DPI · REF-050

Preparado em 23/12/2026, revisto em 25/12/2026 e **[aprovado no aparelho](RESULTADOS.md#d96--26122026--ensaio-dos-níveis-pelos-dois-transportes) em 26/12/2026**. As autorizações foram usadas; repetir pede outra. Prova a gravação dos níveis 2 a 5 (contados como na tela) e a escolha de um nível ao vivo. [Executor](niveis.py) e [simulações](test_niveis.py). Exige autorização específica para **quatro gravações do setor 1**, já contando a restauração.

```
python3 niveis.py <pasta do backup D41> --conferir
python3 niveis.py <pasta do backup D41> --confirmacao niveis-4-gravacoes
```

O primeiro comando só confere o backup, os programas e a situação do ensaio, sem abrir o mouse.

| Fase | O que faz | Gravações |
| --- | --- | --- |
| cabo | Compara com o backup e grava X, Y e LOD dos níveis 2 a 5, com LODs alternados. A segunda gravação inverte os LODs | 2 |
| ao-vivo | Depois de religar, confere a memória, escolhe os cinco níveis e um valor editado e alterna entre os níveis 1 e 5 | 0 |
| receptor | Grava outros valores dos mesmos níveis e a taxa do rádio | 1 |
| retencao | Desliga e liga pelo interruptor, com 10 s de silêncio comprovado, e confere pelo receptor | 0 |
| volta | Pelo cabo, devolve os 1530 bytes originais | 1 |
| final | Depois de religar, confere os 1530 bytes | 0 |

O script avisa cada ação física (cabo, receptor e interruptor), percebe quando ela foi feita e segue. Só há uma pergunta: se a velocidade do ponteiro mudou. A permissão temporária de acesso pede a senha para dar e para retirar, em cada uma das seis conexões, se a conta ainda não tiver acesso à interface 02. O ensaio só começa com 50% de carga, o mínimo para gravar pelo receptor. Antes de cada gravação ele confere unidade, firmware, seis setores, carga e ausência de outro programa no mouse, e depois lê a memória duas vezes. Uma leitura sem resposta se repete, depois de 5 s descartando respostas atrasadas; um envio, nunca. Ctrl+C ou fechar a janela só vale depois do envio e da conferência. No cabo, o script percebe a reconexão, mas não comprova que o mouse foi desligado.

**Aprovado se** cada imagem for relida igual, continuar igual depois de religar, os níveis escolhidos aparecerem no estado do sensor e a memória terminar igual ao backup. O deslocamento em DPI e a altura do LOD não são medidos.

**Se parar no meio.** O script diz o motivo e se ficou gravação pela metade; o rastro fica em `erros.log`, na pasta privada. As fases concluídas são puladas ao rodar de novo.

- **Antes de qualquer envio** (carga baixa, outro programa aberto, mouse em modo temporário): resolver a causa e repetir o mesmo comando. O diário da tentativa fica guardado.
- **Depois de um envio:** o ensaio fica bloqueado, sem reenvio. A recuperação é um comando à parte, só pelo cabo e com autorização própria. Só o envio gasta a tentativa: se ela parar antes, pode ser repetida. Ela não grava se a memória já for a original nem se outro setor tiver mudado.

```
python3 niveis.py <pasta do backup D41> --restaurar --confirmacao niveis-restaurar
```

**Ensaio simulado em 25/12/2026.** O executor inteiro rodou com um mouse simulado, com nós, permissões, trava e terminal reais do Linux: percurso completo, cortes em cada gravação e na escolha ao vivo, carga baixa, enlace lento, leituras perdidas e ciclo curto do interruptor. A simulação não prova o comportamento do firmware, principalmente o estado da memória após um envio interrompido.

**Se a restauração cair durante o envio,** o script não envia de novo. Manter o mouse no cabo, não abrir outro programa de mouse e guardar a pasta privada do ensaio. O próximo passo é só leitura: duas leituras dos seis setores, para comparar com o backup D41. Memória igual ao backup encerra o caso. Se só o setor 1 estiver diferente, com leituras iguais entre si, uma nova gravação do backup pede análise do diário e outra autorização. Leituras instáveis, CRC inválido persistente ou outro setor alterado impedem gravar. O backup não garante recuperação se o mouse deixar de responder.
