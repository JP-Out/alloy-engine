# Alloy Engine · Logitech G PRO X SUPERLIGHT 2 DEX

[Protocolo](diagnosticos/logitech-dex/PROTOCOL.md) · [Ensaios](diagnosticos/logitech-dex/RESULTADOS.md) · [Gates](TESTING.md#gates-por-capacidade-física)

## Matriz de bancada · 18/12/2026

C = cabo c0a0 revisão 3703, MPM 37.03.0007, BL2 38.03.0007, onboard, slot 1. R = receptor c54d revisão 1404. R com firmware 07.02.B0011, slot de enlace 1. Mesmo DEX em ambos. P/N 810-010257 (etiqueta, informado pelo responsável). Nada liberado para produto. Escrita reversível indica retorno positivo, dupla leitura e restauração confirmada. O deslocamento físico e a altura de corte não foram medidos. Um erro seguido do valor original mantém o gate em leitura. As linhas “em host” descrevem o ajuste temporário de sessão por 2202.6 e 8061.3, que nunca persiste. A persistência no mouse vem só da gravação do perfil por 8100.6/7/8, nas linhas de perfil abaixo (D47–D95).

| Capacidade | Leitura e domínio | Comando de escrita identificado | Escrita confirmada por leitura | Persistência | Transporte e evidência | Gate | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Identidade e versões | WPID 40b8, modelo 40b8c0a00000 e versões acima | firmware excluído | — | dispositivo | C D01–D03, R D10 | leitura validada | P0 |
| Receptor e vínculo | Slot 1 WPID 40b8, firmware 07.02.B0011, bootloader 02.11 | pareamento excluído | — | vínculo legível com mouse desligado | R D09 | leitura validada | P0 |
| Bateria | 18% e 51% em carga por C, 50% e 51% em descarga por R | — | — | sessão | C D03/D24, R D10/D23 | leitura validada | P0 |
| X e Y onboard | 800/800 DPI, 957 valores por eixo | 2202.6 conjunto | não, erro 05 nos dois eixos | sessão ou slot a verificar | C D03–D06, R D10–D12 | leitura validada | P0 |
| LOD onboard | código 2, sem unidade física confirmada. 0/1/2 candidatos Solaar | 2202.6 conjunto | não, erro 05 | sessão ou slot a verificar | C D03–D04, D07, R D10/D13 | leitura validada | P1 |
| Taxa onboard por cabo | 125/250/500/1000 Hz, atual 1000 | 8061.3 | não, erro 02 | sessão ou slot a verificar | C D03–D04, D08 | leitura validada | P0 |
| Movimento no kernel | C 1000 Hz, mediana 1000 µs e média 993 quadros/s. R 8000 Hz, mediana 125 µs e média 4707 quadros/s | — | — | sessão | R D22, C D31 | leitura validada | P0 |
| Taxa onboard por rádio | 125/250/500/1000/2000/4000/8000 Hz, atual 8000 | 8061.3 | não, erro 02 | slot 1 indica 8000 Hz | R D10/D14 | leitura validada | P0 |
| Modo temporário | 01 onboard e 02 host | 8100.1 | sim, ida e volta | sessão, volta ao onboard em D33/D35/D37 | R D15/D20, C D25/D30 | escrita reversível validada | P0 |
| X e Y em host (temporário) | mesmos domínios, eixo independente no passo testado | 2202.6 | sim, 800 → 805 → 800 DPI em cada eixo | não persiste: ao voltar ao onboard, X retomou o valor gravado em D33/D35/D37/D63. Retorno de Y não observado. Gravado: ver X/Y ativos | R D16–D17/D63, C D26–D27 | escrita reversível validada | P0 |
| LOD em host (temporário) | códigos 1 e 2, 0 pendente | 2202.6 | sim, 2 → 1 → 2 | não persiste, ajuste de sessão. Gravado: ver LOD ativo (C D69–D72, R D87–D89) | R D18, C D28 | escrita reversível validada | P1 |
| Taxa em host (temporário) | opções por transporte | 8061.3 | C 1000 → 500 → 1000 Hz, R 8000 → 4000 → 8000 Hz | não persiste, ajuste de sessão. Gravado: ver taxa ativa (C D72–D75, R D88–D93) | R D19, C D29 | escrita reversível validada | P0 |
| Slot ativo | 1 de 5 | seleção excluída | — | slot 1 após troca e após ciclo isolado | C D03–D04, R D10/D23 | leitura validada | P2 |
| Perfis | 5 slots, 1 habilitado, 5 níveis por slot | edição geral bloqueada | ensaio específico abaixo | memória formato 7 | C D04, R D10 | leitura validada | P2 |
| Primeiro X do perfil 2 desabilitado | 800 e 805 DPI testados | 8100.6/7/8, setor inteiro | 800 → 805 → 800, leitura dupla por etapa | 805 e depois 800 restaurado, cada qual após ciclo, sem ativação | C D47–D49 | persistência validada apenas nos bytes do ensaio | P2 |
| Primeiro Y do perfil 2 desabilitado | 800 e 805 DPI | 8100.6/7/8 | 800 → 805 → 800, byte 1 intacto | ambas as imagens após ciclo | C D50–D53 | persistência validada nos bytes | P2 |
| LOD do perfil 2 desabilitado | byte 8, códigos 1 e 2 | 8100.6/7/8 | 2 → 1 → 2, taxa intacta | ambas as imagens após ciclo | C D53–D56 | persistência validada nos bytes | P2 |
| Taxa cabeada do perfil 2 desabilitado | byte 1, índices 3 e 2 | 8100.6/7/8 | 1000 → 500 → 1000 Hz nominais | ambas as imagens após ciclo | C D56–D59 | persistência validada nos bytes | P2 |
| Perfil 1 ativo, nível inicial | índice 0, Y 800, LOD 2 | 8100.6/7/8 via cabo | X 800 → 805 → 800 em 2202.5 atual e padrão | 805 após ciclo, troca para rádio e inatividade | C D59–D61/D64–D65, R D62–D63 | persistência validada para X | P0 |
| Y ativo no nível 0 | 800 e 805 DPI | 8100.6/7/8 cabo | 800 → 805 → 800 em 2202.5 atual e padrão | aplicado ao ligar, byte 1 intacto | C D66–D69 | persistência validada | P0 |
| LOD ativo no nível 0 | códigos 2 e 1 | 8100.6/7/8 cabo | 2 → 1 → 2 em 2202.5 | aplicado ao ligar | C D69–D72 | persistência validada | P1 |
| Taxa ativa do perfil 1 | índices 3 e 2 | 8100.6/7/8 cabo | 1000 → 500 → 1000 Hz em 8061.2 | aplicada ao ligar | C D72–D75 | persistência validada | P0 |
| Nível 1, X no perfil ativo | 1200 e 1210 DPI | 8100.6/7/8 cabo | 1200 → 1210 → 1200 | persistiu sem selecionar o nível | C D75–D78 | persistência validada nos bytes | P1 |
| Índice de DPI padrão | 0 e 1 testados | 8100.6/7/8 cabo | índice 0 → 1 → 0, padrões 800 → 1200 → 800 | padrão persistiu, atuais em 800 após ciclo | C D78–D81 | persistência validada para o padrão | P1 |
| X do perfil 1 pelo receptor | 800 e 805 DPI | 8100.6/7/8, destino 01 | X atual e padrão 805, imagem integral confirmada | aplicado após ciclo do interruptor | R D82–D84 | persistência validada | P0 |
| Y e LOD ativos via receptor | 805 DPI e código 1 | 8100.6/7/8, destino 01 | 2202.5 após cada escrita | aplicados após ciclo conjunto e no cabo | R D87–D89, C D90 | persistência validada | P0 |
| Taxa do cabo gravada pelo receptor | 1000 → 500 Hz | 8100.6/7/8, destino 01 | índice 2 persistiu, 8061.2 confirmou 500 Hz no cabo | aplicada ao trocar para cabo | R D88–D89, C D90 | persistência validada | P0 |
| Taxa sem fio do perfil 1 pelo receptor | 8000 e 4000 Hz | 8100.6/7/8, destino 01 | byte 0 e 8061.2 seletor 01 de 6 para 5 | 4000 Hz ao ligar, byte 1 intacto | R D91–D93 | persistência validada | P0 |
| Botões | 5 registros primários e 5 alternativos por perfil, cliques pendentes | remapeamento excluído | — | slot | C D04, R D10 | leitura validada | P2 |
| LED físico e RGB | nenhum controle público identificado | desconhecido | — | desconhecida | C D03, R D10 | investigação | P2 |

Em D23, após desligar e religar sem trocar o receptor, voltaram os valores onboard de referência (slot 1, 800/800 DPI, LOD 2, 8000 Hz). Os ajustes host já estavam restaurados. Em D32–D33, após 315 s sem consultas e movimento confirmado, o DEX voltou de host para onboard e X de 805 para 800 DPI. A suspensão não foi confirmada diretamente. O setor 1 permaneceu intacto. Em D34–D35, um novo marcador de 805 DPI também deixou de estar ativo após desligar e religar. O DEX voltou ao onboard com 800 DPI. Em D36–D37, o mesmo ocorreu ao retirar o receptor e conectar o cabo com o interruptor ligado. Nenhuma dessas observações comprova gravação persistente.

## Inatividade em host pelo LIGHTSPEED

Em [D40](diagnosticos/logitech-dex/RESULTADOS.md#d40--18122026--série-de-inatividade-com-marcador-x), o marcador X 805 permaneceu ativo após 34,18, 64,64 e 133,85 s. Após 342,07 s, o primeiro movimento coincidiu com um pedido de reconfiguração e a leitura indicou onboard, X 800. Sem confirmação direta de sono nem limiar exato. Para o futuro protótipo, distinguir os valores atuais de ajustes anteriores. Não presumir que o modo host continua ativo após o retorno.

## Comando, leitura e efeito

| Ajuste em host | O que o GET comprovou | Efeito observado ou pendente |
| --- | --- | --- |
| Modo | 01 → 02 → 01 nos dois transportes | Os mesmos pedidos antes rejeitados passaram a funcionar em host. O setor 1 permaneceu intacto |
| DPI | Um eixo passou de 800 para 805 sem alterar o outro nem o LOD | Deslocamento por distância física pendente |
| LOD | 2 → 1 com X/Y preservados | Altura de corte em milímetros e significado dos códigos pendentes |
| Taxa | Um passo e retorno por transporte | D22 e D31 mediram movimento em onboard nas taxas originais. Não mediram os passos temporários de 4000 e 500 Hz |

## Domínio anunciado nos dois eixos

| Faixa em DPI | Passo em DPI |
| --- | --- |
| 100–200 | 1 |
| 200–500 | 2 |
| 500–1.000 | 5 |
| 1.000–2.000 | 10 |
| 2.000–5.000 | 20 |
| 5.000–10.000 | 50 |
| 10.000–20.000 | 100 |
| 20.000–32.000 | 125 |
| 32.000–44.000 | 200 |

As faixas compartilham os extremos. A medição de movimento não comprova 8.000 Hz sustentados. A independência foi confirmada por leitura nos dois transportes em host. Os níveis salvos são um subconjunto do domínio.

## Persistência no mouse · DEX-PERFIL

[Mapa dos cinco níveis em D50](diagnosticos/logitech-dex/RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y). D79–D80 isolaram o byte 2 do perfil 1. A mudança 0 → 1 persistiu e selecionou o segundo par como padrão em 2202.5. O DPI atual permaneceu em 800/800 imediatamente e ao ligar. Distinguir nível padrão do nível em uso. O byte 3 permaneceu em 0. Os ensaios no setor 2 avaliam bytes armazenados, sem ativar o perfil.

[Gate 6A e plano 6B.2](diagnosticos/logitech-dex/PERFIL.md) · [D41 e D42](diagnosticos/logitech-dex/RESULTADOS.md#d41--backup-nativo-do-diretório-e-dos-cinco-perfis). Backup do diretório e dos cinco perfis validado por duas leituras. Em D47, duas leituras imediatas confirmaram X 800 → 805 DPI no setor 2 desabilitado, com mudança apenas no campo e CRC. O perfil 1 ativo ficou intacto. D48 confirmou a retenção após o ciclo e o retorno imediato ao backup. D49 confirmou a restauração integral após o segundo ciclo. D60–D62 demonstraram mudança imediata do X atual e padrão no perfil ativo, partida e troca de transporte. D63 confirmou o retorno automático de 810 em host para 805 gravados após 412,93 s sem atividade. O aviso aos 342,55 s não determina o instante da mudança. D64–D65 confirmaram a restauração dos 1530 bytes e a partida em 800 DPI. A edição geral de perfis permanece em **investigação**. Manter perfis somente em leitura e ajustes host como temporários. Não oferecer “Gravar no mouse” ou prometer retenção sem reaplicação.

### Evidência para planejar “Gravar no mouse”

Cada coluna identifica o transporte usado para gravar o setor 1 ativo. “Aplicado” significa confirmado no relatório de estado após desligar e ligar. A medição física de deslocamento e altura continua pendente.

| Capacidade | Cabo | LIGHTSPEED |
| --- | --- | --- |
| X do nível 0, 800 → 805 DPI | Grava, persiste e aplica | Grava, persiste e aplica |
| Y do nível 0, 800 → 805 DPI | Grava, persiste e aplica | Grava, persiste e aplica |
| LOD do nível 0, 2 → 1 | Grava, persiste e aplica | Grava, persiste e aplica |
| Taxa cabeada, 1000 → 500 Hz | Grava, persiste e aplica | Grava, persiste e aplica no cabo |
| Taxa do rádio, 8000 → 4000 Hz | Não testado | Grava, persiste e aplica |
| Níveis 1–4, X, Y e LOD ([D96](diagnosticos/logitech-dex/RESULTADOS.md#d96--26122026--ensaio-dos-níveis-pelos-dois-transportes)) | Grava e persiste, com os dois LODs | Grava e persiste |
| Índice padrão 0 → 1 | Grava e persiste, sem aplicar 1200 como DPI atual | Não testado |
| Firmware, macros, remapeamento, pareamento e reset de memória | Proibido | Proibido |

O setor 2 desabilitado reteve X, Y, LOD e taxa cabeada em ensaios separados pelo cabo. A alteração de X em host é temporária e deixou de valer em D63. Uma leitura bem-sucedida via LIGHTSPEED não demonstra escrita por esse transporte. D83–D84 demonstraram escrita de X pelo rádio. D87–D90 demonstraram Y, LOD e taxa cabeada, com retenção em um ciclo conjunto. D91–D93 confirmaram a taxa sem fio em ciclo separado. D94 confirmou o retorno dos 1530 bytes originais pelo cabo, com 8000 Hz armazenados. D95 confirmou, por GET pelo receptor após novo ciclo do interruptor, os 1530 bytes originais e 8000 Hz ativos. Cada resultado vale para o perfil e o passo testados.

### O que a tela libera · 23/12/2026

O mouse real é [lido](#leitura-pelo-app--23122026) e aceita o [ajuste ao vivo](#ajuste-ao-vivo-pelo-app--25122026); a [gravação](#gravação-pelo-app--26122026) fica desligada. Depois do [ensaio dos níveis](diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050), a gravação cobre X, Y e LOD dos cinco níveis e a taxa do transporte em uso, pelos dois transportes. Na tela, os níveis são contados de 1 a 5.

### Leitura pelo app · 23/12/2026

O protocolo fica em `crates/alloy-core/src/dex/hidpp.rs` e a abertura do nó em `src-tauri/src/platform/linux/discovery/dex.rs`. **Testada com um mouse em memória e [aprovada no aparelho](TESTING.md#resultado-no-aparelho--25122026) em 25/12/2026.**

- **Só consultas.** Os pedidos são os GET da tabela de `sonda.py` e `receptor.py`. A leitura não envia pedido de modo ou ajuste: o que a sessão tentar mudar é recusado antes do envio.
- **Identidade.** Interface 02, revisões 3703 (cabo) e 1404 (receptor), o descritor conhecido e o modelo `40b8c0a00000`. O receptor só é reconhecido depois de informar o WPID `40b8`: o mesmo c54d acompanha outros mouses. Sem permissão de acesso ele não pode informar, e aparece como dispositivo USB não identificado.
- **O que é lido.** Versões, carga e, com o perfil 1 em uso, o único habilitado, e a memória no formato conhecido, os cinco níveis e a taxa. O setor é lido duas vezes e o CRC conferido. Fora disso, os níveis ficam indisponíveis. O número único da unidade não é guardado nem mostrado.
- **Quando.** Ao conectar, ao abrir a tela e ao voltar o foco. Com a tela aberta, a cada 30 s; fora dela ou com a janela oculta, a cada 5 min. Sem resposta, tenta de novo a cada 1 s nos 20 s depois de conectar, porque o mouse demora alguns segundos para voltar ao receptor. Depois disso, a cada 5 s com a Home ou a tela do mouse à vista, ou 1 min fora delas. Voltar à Home lê na hora o mouse que não respondeu, e **Recarregar**, F5 ou **Buscar dispositivos**, no aviso de falha da Home, leem todos. O nó fica aberto só durante cada leitura, com a mesma trava de segurança do A50.
- **Sem resposta** é o mouse dormindo, desligado ou fora de alcance. Os últimos valores não ficam na tela.
- **Acesso.** [Regra udev](packaging/logitech-dex/72-alloy-engine-dex.rules) só para o nó da interface 02, sem o nó que o kernel pode criar para o mouse pareado. O [pacote](RELEASE_POLICY.md#regra-do-mouse-dex-no-pacote) a instala; o Dev sem o pacote precisa dela à parte.
- **Liberação.** Na Stable, sem variável. No Dev, com `ALLOY_DEX_READ=read-only`.

### Ajuste ao vivo pelo app · 25/12/2026

**[Passou no aparelho](TESTING.md#ajuste-ao-vivo-no-aparelho--26122026) em 26/12/2026, pelos dois transportes.** Liberado na Stable. No Dev, desligado sem `ALLOY_DEX_ADJUST=enabled` junto com `ALLOY_DEX_READ=read-only`.

- **Pedidos.** Só os três confirmados na bancada: 8100.1 (modo host), 2202.6 (X, Y e LOD juntos) e 8061.3 (taxa da conexão em uso). Cada um é enviado uma vez, só se o valor for diferente, e conferido por leitura. Depois da troca de modo, o app espera 300 ms, como na bancada.
- **Antes de cada gesto.** O nó e o modelo são conferidos, com o perfil 1 como único habilitado no diretório e a memória no formato conhecido. Um valor fora das faixas, um nível que não é o mostrado ou uma tela desatualizada não envia nada ao sensor.
- **Perfil em uso.** 8100.4 só é consultado em onboard. Em host, o DEX responde perfil 0, medido em 26/12/2026, como outros dois mouses Logitech ([G502 X LIGHTSPEED](https://github.com/AprilNEA/OpenLogi/pull/459), [G403](https://github.com/AprilNEA/OpenLogi/pull/1892)). Exigir 0001 ali fazia o segundo ajuste falhar. A prova passa a ser o diretório (setor 0), lido nos dois modos.
- **Resposta inesperada.** Vai para a saída de erro do Alloy com os bytes de formato, diretório, modo, perfil, sensor e taxa, sem a identidade nem o conteúdo do perfil.
- **Falha.** "A alteração não foi aplicada.", e a leitura feita em seguida mostra o que está em uso. Nada é repetido nem desfeito sozinho.
- **O que a tela mostra.** Em modo host, o sensor e a taxa lidos do mouse valem sobre o que estava pendente e aparecem como "Não gravado" quando diferem da memória. O mouse não informa o nível: se os valores não são os de nenhum nível, são do nível mostrado; com o Alloy recém-aberto, são do nível de DPI mais próximo. Um valor que o Alloy não oferece, posto por outro programa, deixa os ajustes indisponíveis até o mouse voltar ao onboard. A leitura nunca envia uma mudança.
- **Volta ao onboard.** O mouse sai do modo host sozinho, depois de minutos parado, ao religar ou ao trocar de conexão. Os ajustes ficam na tela como "Não gravado" enquanto o Alloy estiver aberto, e só voltam a valer com o próximo gesto. Fechar o Alloy não devolve o mouse ao onboard: o ajuste vale até ele voltar sozinho.
- **Gravar no mouse**, no Dev, fica desabilitado sem `ALLOY_DEX_SAVE=enabled`, com a dica "Operação em validação.".

### Gravação pelo app · 26/12/2026

**[Passou no aparelho](TESTING.md#gravação-no-aparelho--26122026) em 26/12/2026, pelos dois transportes.** Liberada na Stable. No Dev, desligada sem `ALLOY_DEX_SAVE=enabled` junto com as variáveis da leitura e do ajuste. Um ensaio no mouse real exige autorização.

- **Quando.** Só pelo botão **Gravar no mouse**, uma vez por clique. Nada é gravado sozinho, repetido nem restaurado.
- **Antes.** O mouse volta ao onboard e o setor é lido duas vezes. São conferidos a unidade, as versões da bancada (mouse e receptor), o perfil 1 como único habilitado, o CRC, a memória igual à da última leitura e a carga: 30% com o cabo carregando, 50% pelo receptor, em duas leituras. O que faltar recusa a gravação, com "Falha na gravação", e nada é escrito. Quando o que falta é carga, a tela diz esse motivo e o ajuste segue como "Não gravado" (REF-092).
- **Backup.** O setor original e o novo vão para o disco, e a conexão USB fica bloqueada, antes do primeiro byte ([registros](DATA_MODEL.md)).
- **Envio.** O setor 1 inteiro, com a transação dos ensaios (8100.6, 16 × 8100.7 e 8100.8). Um pedido por vez, até 5 s por resposta. Fechar o Alloy espera a gravação terminar.
- **Depois.** Duas leituras iguais ao que foi pedido. Só então aparece "Gravado", o bloqueio sai e o nível escolhido volta a valer ao vivo.
- **Interrupção.** Se faltar a resposta da abertura ou de um bloco, o Alloy para sem enviar nem leituras, porque o mouse pode estar com a gravação aberta. Só a resposta do fechamento, perdida ou recusada, leva à releitura. Sem prova do resultado, a tela mostra "Gravação não confirmada" e o Alloy não envia mais nada ao mouse, nem depois de reaberto, até o cabo ou o receptor ser reconectado. Matar o processo no meio deixa a conexão bloqueada do mesmo jeito.
- **Sem prova no aparelho.** A recusa por carga baixa, o estado da memória depois de um envio cortado, e se uma gravação nova logo depois dele é segura. Se o mouse aplicasse os blocos aos poucos, o setor ficaria com CRC inválido: o Alloy deixaria os níveis indisponíveis e não teria como recuperar sozinho. O caminho seria o de `niveis.py --restaurar`, a partir do backup, com autorização própria.

## Recorte para o Figma

A evidência sustenta prototipar “Gravar no mouse” no perfil 1 ativo, pelo cabo e pelo LIGHTSPEED. A implementação no app (rota, adapter e comandos de produto) continua dependendo de aprovação de escopo.

| Prototipar agora | Depende de validação | Fora |
| --- | --- | --- |
| Identidade, transporte (cabo ou receptor), bateria, carga, firmware e estado sem acesso | Distinguir receptor conectado, mouse respondendo e última leitura. Confirmar sono e despertar | Tratar presença do receptor como presença do DEX |
| “Gravar no mouse” para DPI X e Y independentes, LOD e taxa por transporte (cabo e rádio), pelos dois transportes. O valor salvo é aplicado na hora e mantido ao religar (D60–D95) | Valores além do passo ensaiado em cada campo (805 DPI, LOD 1, 500 Hz e 4000 Hz). Taxa do rádio gravada pelo cabo. Recuperação de falha durante a gravação. Efeito físico do ajuste ao vivo, aplicado pelo app sem expor o modo ao usuário | Edição direta em onboard por 2202.6, troca implícita de modo, fallback para flash e edição de perfis 2–5 |
| Separar DPI atual de DPI padrão e taxa configurada de movimento medido | Efeito físico dos níveis 1–4 gravados, sem medição de deslocamento | Controle de DPI padrão como DPI de partida (D78–D81: o índice persistiu sem aplicar; o DPI ao ligar é o do nível 0). Prometer que mudar o padrão muda o DPI ao ligar |
| — | Validar demais taxas, código 0 e rótulos de LOD. Medir deslocamento físico e altura de corte | Promessa de 8 kHz sustentados, controle de LED sem evidência, firmware, macros, remapeamento e pareamento |
