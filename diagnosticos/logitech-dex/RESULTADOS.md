# DEX · registro de bancada

## D00 · 18/12/2026 · preparação offline

Revisão de fontes no [protocolo](PROTOCOL.md). Simulação com `python -B -m unittest` nesta pasta passou nos três casos de correlação, bloqueio de setters e interrupção por modelo divergente. Sem validação física de comandos.

## D01 · 18/12/2026 · inventário passivo

Usuário comum. `lsusb -d 046d:`, sysfs via `sonda.py inventario`, propriedades de udev e ACL. Cabo c0a0 e receptor c54d presentes juntos. Interfaces e revisões no protocolo. P/N 810-010257 (etiqueta, informado depois pelo responsável). A enumeração confirma o modelo por cabo. Associação do receptor, WPID e Model ID pendentes.

Sem acesso efetivo de leitura e escrita nas duas interfaces 02. O envio de GET via hidraw requer ambos. Parada antes da abertura. Nenhuma alteração, restauração inaplicável. Triagem por nome de processo sem Solaar, ratbagd, Piper, PeriHub ou OpenRGB visíveis. Revalidar exclusividade antes de ensaiar.

Próximo ensaio depende de retirar o receptor, preservar o cabo e conceder ACL temporária apenas na 02 do c0a0. Reidentificar antes de abrir. Não capturar teclado ou movimento no inventário.

## D02 · 18/12/2026 · cabo isolado

Após a retirada do receptor pelo responsável, lsusb mostrou apenas o DEX entre os dispositivos Logitech. udev confirmou c0a0, revisão 3703 e interface 02. O hash do descritor permaneceu igual ao de D01. A ACL ainda permite leitura e escrita apenas ao proprietário e o usuário da sonda continua sem acesso. Parada antes de GET, sem alterar o dispositivo. Falta a ACL temporária.

## D03 · 18/12/2026 · GET pelo cabo

Após autorização para o agente administrar a ACL temporária, acesso rw apenas na interface 02 para o usuário da bancada. Sem processo visível no nó via fuser nem configuradores conhecidos na triagem. A visibilidade de processos de terceiros é limitada. Sonda como usuário comum. Identidade confirmada antes e depois. WPID 40b8, modelo 40b8c0a00000, máscara 0c, MPM 37.03.0007 e BL2 38.03.0007. P/N físico pendente. [32 entradas e formatos](PROTOCOL.md).

Primeira leitura de 18% em carga. X e Y atuais e padrão 800 DPI, LOD 2, índice de taxa 3 (1.000 Hz), onboard 01, slot 0001.

## D04 · 18/12/2026 · domínios e memória em leitura

Segunda sessão GET, mesmos valores do sensor, modo, slot e taxa. 957 valores por eixo, [faixas e passos](../../LOGITECH_DEX.md). Máscara do cabo 000f e indicação para rádio 007f consultada pelo cabo. CRC válido nos seis setores lidos. Perfil 1 habilitado, 2–5 desabilitados. Todos têm cinco níveis simétricos 800, 1200, 1600, 2400 e 3200, LOD 2 em cada, índices inicial e shift 0. Taxa cabeada 1 kHz em todos. Rádio com índice 6 no primeiro e 3 nos demais. Mapa primário 80010001, 80010002, 80010004, 80010008, 80010010 em ordem de registro, alternativos ffffffff. Não houve ensaio dos cliques.

## D05–D08 · 18/12/2026 · comandos ao vivo por cabo

MPM 37.03.0007, onboard, slot 1. Triagem de escritores repetida e trava consultiva. Original comum (X, Y, LOD, índice de taxa) = (800, 800, 2, 3). Cada linha começou com GET próprio, seguiu com um pedido e duas leituras separadas por pelo menos 350 ms, com conferência de identidade, modo e slot.

| Ensaio | Pedido e parâmetros hex | Resposta | GET imediato e posterior | Restauração | Efeito físico |
| --- | --- | --- | --- | --- | --- |
| D05 X 805 | 2202.6 00 0325 0320 02 | erro 05 | original em ambos | dispensada | pendente |
| D06 Y 805 | 2202.6 00 0320 0325 02 | erro 05 | original em ambos | dispensada | pendente |
| D07 LOD 1 | 2202.6 00 0320 0320 01 | erro 05 | original em ambos | dispensada | pendente |
| D08 500 Hz | 8061.3 02 | erro 02 | original em ambos | dispensada | pendente |

Setor 1 idêntico byte a byte antes e depois da série. Nenhuma escrita confirmada. Sem fallback, troca de modo ou gravação de perfil. ACL original restaurada e verificada. Não há valor alterado para provar persistência. Próximo passo físico com receptor isolado e mouse desligado. Cinco testes offline passaram, incluindo restauração simulada e interrupção ao perder leitura.

## D09 · 18/12/2026 · receptor isolado, mouse desligado

Responsável confirmou interruptor desligado e retirada do cabo. Apenas 046d:c54d, revisão 1404, 480 Mbit/s. Mesmas interfaces e hashes de D01. udev confirmou 02. Sem configurador conhecido visível nem processo identificado por fuser no nó. ACL temporária rw restrita à interface 02. GET no próprio receptor, sem solicitar dados ao mouse. Slot de enlace 1 com WPID 40b8. F1 retornou 0702, 0011 e 0211 nos subregistros 01, 02 e 04, respectivamente. Firmware 07.02.B0011 e bootloader 02.11. O vínculo continua consultável com o mouse desligado. Nenhum dado de bateria ou ajuste atual pode ser inferido desse vínculo. Pendente confirmar modelo e estado pelo rádio ligado.

## D10 · 18/12/2026 · LIGHTSPEED ativo

Responsável ligou e movimentou o DEX após D09. Duas sessões GET no slot de enlace 1 confirmaram WPID 40b8, Model ID 40b8c0a00000 e as mesmas versões de D03 e D09. Bateria 50% em descarga. Mesmos domínios de 957 valores por eixo, cinco perfis, seis CRCs válidos e mapas de D04. Modo onboard, slot 1, X/Y 800/800 e LOD 2 após a troca de transporte com ciclo de energia. Esse ciclo combinado confirma o estado de referência. Não havia ajuste novo para testar persistência.

8061.1 retornou 007f. O GET 8061.2 sem seletor explícito, preenchido com zeros, deu índice 3 mesmo pelo receptor. Na segunda sessão o seletor 01 deu índice 6, coerente com o slot 1. Comparar com [formatos](PROTOCOL.md). A leitura de 1 kHz pelo seletor 00 não mede a taxa do rádio.

## D11–D14 · 18/12/2026 · LIGHTSPEED onboard

Triagem sem escritor conhecido visível. Estado inicial em cada linha (800, 800, 2, 6), modo 01, slot 1. Mesmo procedimento de dupla leitura de D05–D08, com seletor 01 para a taxa. Nenhuma mudança a restaurar, perfil 1 idêntico ao final.

| Ensaio | Pedido | Resposta | GET imediato e após 350 ms | Efeito físico |
| --- | --- | --- | --- | --- |
| D11 X | 805 DPI | erro 05 | original em ambos | pendente |
| D12 Y | 805 DPI | erro 05 | original em ambos | pendente |
| D13 LOD | 1 | erro 05 | original em ambos | pendente |
| D14 taxa | índice 5, 4000 Hz | erro 02 | original em ambos | pendente |

## D15–D20 · 18/12/2026 · LIGHTSPEED host temporário

Autorização específica para mudar modo, testar passos mínimos e voltar ao onboard, sem selecionar perfil ou escrever memória. Mesma unidade e firmware de D10. Triagem repetida. GET do modo e da identidade entre operações. Estado de referência (800, 800, 2, 6) confirmado também ao entrar em host.

| Ensaio | Pedido | Retorno e GET | Restauração confirmada por GET | Efeito físico |
| --- | --- | --- | --- | --- |
| D15 modo | 01 → 02 | ACK, modo 02 | D20 | setters passaram a ser aceitos |
| D16 X | 800 → 805 DPI | ACK, duas vezes (805, 800, 2, 6) | ACK, referência | deslocamento pendente |
| D17 Y | 800 → 805 DPI | ACK, duas vezes (800, 805, 2, 6) | ACK, referência | deslocamento pendente |
| D18 LOD | 2 → 1 | ACK, duas vezes (800, 800, 1, 6) | ACK, referência | altura pendente |
| D19 taxa | 8000 → 4000 Hz | ACK, duas vezes (800, 800, 2, 5) | ACK, referência | frequência entregue pendente |
| D20 modo | 02 → 01 | ACK, modo 01 e slot 1 | referência e setor 1 idêntico | sem edição do perfil |

As duas leituras de D16–D19 foram separadas por pelo menos 350 ms. A restauração ocorreu antes do próximo ensaio. Não se comprovou persistência dos valores temporários.

## D21 · 18/12/2026 · movimento no kernel, primeira tentativa

Interface 00 do receptor isolado, acesso temporário de leitura ao nó evdev do mouse. Identidade HID++, modo onboard, slot 1 e índice 6 confirmados antes da janela. A espera de 60 s terminou sem movimento suficiente para formar uma amostra. Nenhuma estimativa de taxa, perdas ou CPU. Repetir com movimento sustentado coordenado com o responsável.

## D22 · 18/12/2026 · movimento coordenado pelo LIGHTSPEED

Repetição de D21 com o responsável pronto para o movimento. DEX via c54d, onboard, slot 1, taxa configurada 8000 Hz, identidade e estado conferidos antes e depois. Em 5 s de amostragem após o primeiro movimento, 23.534 intervalos entre quadros com X ou Y. Média 4.707 quadros/s. Percentis p10/p50/p90/p99 de 125/125/375/626 µs. Contagens acumuladas até 150/300/600/1200 µs de 13.769/20.134/23.192/23.465. Zero SYN_DROPPED, CPU do processo 0,1897 s (cerca de 3,8% de um núcleo na janela).

A mediana é compatível com o período nominal de 8 kHz. A média inclui os intervalos mais longos. O ensaio mede movimento visível no evdev, sem demonstrar 8 kHz sustentados, contar pacotes USB sem movimento ou determinar perdas de rádio. Nenhuma alteração de configuração durante a medição.

## D23 · 18/12/2026 · ciclo de energia sem trocar transporte

Responsável confirmou desligamento por cerca de 10 s e religamento, mantendo o receptor conectado. Sem configurador conhecido visível na triagem e sem outro processo visível no nó HID++ por fuser. Somente GET. Mesmo vínculo, modelo, firmwares, modo onboard 01, slot 1, 800/800 DPI, LOD 2 e 8000 Hz pelo seletor 01 de D10/D20. Bateria agora em 51% e descarga. Os seis CRCs passaram. Níveis, taxas, flags de habilitação e mapas lidos coincidiram com D10. A comparação entre ciclos é dos campos decodificados, não de setores completos.

O estado onboard de referência reapareceu após esse ciclo sem reaplicação pela sonda. Os ajustes host de D16–D19 já tinham sido restaurados antes de desligar. A sobrevivência de uma alteração temporária e a persistência de gravação em memória seguem pendentes.

## D24 · 18/12/2026 · retorno ao cabo com o mouse ligado

O responsável retirou o receptor e conectou o cabo. Os nós do receptor e suas ACLs temporárias desapareceram. Apenas c0a0 revisão 3703, mesmos descritores de D01. Sem configurador conhecido ou outro processo visível no hidraw. ACL temporária rw apenas na interface 02. O GET confirmou o modelo e as versões de D03. Bateria 51% agora em carga. Mesmos X/Y, LOD, modo e slot de D23. A máscara ativa passou de 007f para 000f e a taxa do transporte de 8000 para 1000 Hz, em acordo com os dois campos do perfil 1. Domínios, diretório e seis CRCs validados.

## D25–D30 · 18/12/2026 · host temporário pelo cabo

Ensaio autorizado com `ensaio.py cabo --host-temporario`. Triagem repetida. Referência (800, 800, 2, 3) confirmada no onboard e na entrada do host. Cada ajuste começou com GET, recebeu ACK e teve duas leituras separadas por pelo menos 350 ms. Cada restauração recebeu ACK e GET da referência antes de continuar.

| Ensaio | Pedido | Leituras | Restauração | Efeito físico |
| --- | --- | --- | --- | --- |
| D25 modo | 01 → 02 | ACK, modo 02 | D30 | ajustes aceitos |
| D26 X | 800 → 805 DPI | (805, 800, 2, 3) duas vezes | referência | deslocamento pendente |
| D27 Y | 800 → 805 DPI | (800, 805, 2, 3) duas vezes | referência | deslocamento pendente |
| D28 LOD | 2 → 1 | (800, 800, 1, 3) duas vezes | referência | altura pendente |
| D29 taxa | 1000 → 500 Hz | (800, 800, 2, 2) duas vezes | referência | medição a 500 Hz pendente |
| D30 modo | 02 → 01 | ACK, modo 01 e slot 1 | referência e setor 1 idêntico byte a byte | perfil preservado |

## D31 · 18/12/2026 · movimento pelo cabo

ACL de leitura temporária no nó evdev da interface 00. Comando `movimento.py cabo`. Onboard, slot 1, 1000 Hz, identidade e estado conferidos antes e depois. Em 5 s foram observados 4.967 intervalos, média 993 quadros/s. Percentis p10/p50/p90/p99 de 999/1000/1001/1007 µs. Contagens acumuladas até 150/300/600/1200 µs de 0/0/0/4934. Zero SYN_DROPPED. CPU do processo 0,0523 s, cerca de 1,05% de um núcleo na janela. As duas ACLs do cabo foram restauradas e verificadas pelo host.

## D32 · 18/12/2026 · marcador para inatividade e ciclo de energia

Receptor isolado c54d revisão 1404, ACL temporária na 02. Revalidados WPID 40b8, Model ID 40b8c0a00000 e versões de D10. Sem escritor conhecido visível na triagem. Bateria 51% em descarga. Perfil 1 com valores brutos 60 e 300 nos offsets 44 e 46. Diretório e perfis com CRC válido. Sem alteração de temporizador.

Em onboard, slot 1 e referência (800, 800, 2, 6) confirmados. Host aceito com ACK e GET 02, mesma referência. 2202.6 para X 805 recebeu ACK, seguido de duas leituras (805, 800, 2, 6). Iniciada janela de observação passiva.

A janela de 315 s terminou sem notificação curta 41 do slot 1 observada pela sonda. Não foram ativadas notificações. A ausência desse evento não determina se o DEX entrou em suspensão. Aguardar movimento confirmado antes do próximo GET.

## D33 · 18/12/2026 · leitura após movimento

Após confirmação do movimento pelo responsável, apenas GET. A assinatura local da identidade e do setor 1 coincidiu com D32. Modo 01 onboard, slot 1, duas leituras (800, 800, 2, 6). O marcador X 805 e o modo host deixaram de estar ativos. Estado original já presente, sem reaplicação pela sonda. Não há prova do instante ou da causa da transição, nem de suspensão efetiva. Não extrapolar para os demais campos, que não foram alterados neste teste.

## D34–D35 · 18/12/2026 · desligamento com X alterado

D34 partiu da mesma assinatura local e do estado original em onboard. Em host, 800/800, LOD 2 e índice 6 confirmados antes do pedido. Novo passo de X para 805 com ACK e duas leituras (805, 800, 2, 6). Sem espera programada, o responsável confirmou o ciclo de desligar por 10 s, religar e movimentar com receptor conectado.

D35 apenas GET. Mesma assinatura de unidade e setor 1. Retorno ao modo 01 onboard, slot 1 e duas leituras (800, 800, 2, 6). Nenhuma restauração necessária. O modo host e o ajuste de X não sobreviveram a esse ciclo. Não inferir a durabilidade separada de Y, LOD ou taxa nem a capacidade de gravar perfis.

## D36–D37 · 18/12/2026 · marcador do rádio para o cabo

D36 partiu do estado original de D35. Identidade e assinatura conferidas. Pelo LIGHTSPEED, transição 01 → 02 com ACK e GET. Após confirmar 800/800, LOD 2 e índice 6, o pedido de X 805 recebeu ACK e duas leituras (805, 800, 2, 6). O responsável confirmou a retirada do receptor e a conexão do cabo com o interruptor ligado.

D37 apenas GET pelo c0a0 revisão 3703, interface 02. Nenhum escritor conhecido visível na triagem. Assinatura da unidade e do setor 1 igual à obtida no rádio. Modo 01 onboard, slot 1, duas leituras (800, 800, 2, 3). O marcador de X e o modo host deixaram de estar ativos. A taxa de 1000 Hz corresponde ao campo cabeado do perfil. O teste inclui a perda do enlace durante a troca e não identifica em que instante o estado mudou. A taxa não foi alterada em host neste ensaio. Nenhum valor precisou ser reaplicado.

O nó do receptor desapareceu. ACL temporária do cabo removida e permissões originais verificadas. Sem regra persistente, alteração de perfil, pareamento ou gravação de setor.

## Validação offline

Na pasta desta sonda, `python -B -m unittest` executou 14 testes simulados, sem abrir interfaces físicas. Incluem separação dos seletores de taxa, lista de DPI dividida entre páginas, rejeição de identidade divergente, restauração e ausência de reaplicação após retorno espontâneo. As simulações não promovem gates físicos.

## D38 · preparação do monitor de suspensão

O monitor complementa D32–D33 com contagem de inatividade desde o último evento do mouse, avisos de desktop e resumo local. O serviço SwayNotificationCenter respondeu à consulta de disponibilidade. Passaram 22 testes offline no diretório, sendo oito do monitor. Cobertura simulada de reinício do prazo, perda e retorno, vínculo divergente, interrupção da entrada, ausência de retorno, resumo e formato do registro. [Procedimento](PROTOCOL.md#monitor-de-suspensão-e-retorno). Validação em LIGHTSPEED isolado em D39.

## D39 · 18/12/2026 · monitor no LIGHTSPEED

A primeira execução parou antes de GET por falta de acesso à interface 02 após a reconexão. Confirmado c54d isolado. ACLs temporárias para 02 (HID++ rw) e o nó evdev da 00 (leitura), sem acesso à 01. Monitor executado como usuário comum. Identidade 40b8 / 40b8c0a00000 confirmada nas duas pontas.

- Aviso de prazo após 330,45 s sem atividade, zero reinícios do contador. Nenhuma notificação 41 de perda do enlace.
- Aos 342,71 s sem atividade, duas notificações 1d4b de pedido de reconfiguração, observadas cerca de 10 ms antes da entrada evdev. A sonda não reaplicou configurações.
- Movimento após 342,72 s. GET confirmou o mesmo estado inicial e final, onboard, slot 1, 800/800 DPI, LOD 2, 8000 Hz configurados e 50% de bateria.

Os pedidos próximos ao movimento são compatíveis com retomada. Não demonstram o instante de entrada em sono ou a causa da reconfiguração. Resumo local conferido. ACLs originais restauradas e verificadas.

## D40 · 18/12/2026 · série de inatividade com marcador X

Mesmo DEX do D39 pelo receptor c54d. Estado inicial onboard, perfil 1, X/Y 800, LOD 2, taxa configurada 8000 Hz e bateria 50%. A seleção automática indicou somente HID++ 02 e evdev 00. Na execução assistida os comandos de ACL receberam aprovações separadas. Cada etapa partiu da referência e confirmou modo host e X 805 com ACK e duas leituras. O tempo até o primeiro movimento inclui a reação ao aviso.

A primeira etapa de 30 s foi válida. Ao abrir a espera de 60 s, uma perda na fila evdev invalidou aquela tentativa. A série parou. Por GET separado, identidade e setor conferidos, modo 02 e X 805 ainda ativos. Restauração de X 800 e onboard, slot 1 confirmado. Correção para abrir uma fila de atividade nova em cada janela e retomada em 60 s.

| Prazo | Inatividade até o movimento | GET após movimento | Pedido de reconfiguração 1d4b | Estado final |
| --- | --- | --- | --- | --- |
| 30 s | 34,18 s | host, X 805 | nenhum observado | X 800 e onboard restaurados |
| 60 s | 64,64 s | host, X 805 | nenhum observado | X 800 e onboard restaurados |
| 120 s | 133,85 s | host, X 805 | nenhum observado | X 800 e onboard restaurados |
| 300 s | 342,07 s | onboard, X 800 | um, cerca de 2 ms antes do movimento observado | já original, sem reaplicação |

Nenhum reinício do contador nas quatro amostras válidas. Nenhuma notificação 41 de queda do enlace. Os prazos são momentos de aviso. A verificação só ocorreu após a reação do responsável. Os dados são compatíveis com a perda do estado host em repouso prolongado, sem provar o instante de entrada em sono ou um limiar exato de 300 s. Não inferir que um pedido 1d4b autoriza reaplicar ajustes.

Identidade, slot 1, setor 1, X/Y 800, LOD 2 e taxa 8000 Hz conferidos ao fim. Bateria 50%. As ACLs voltaram ao estado inicial. A seleção dos nós e os comandos de concessão e remoção foram validados no host em etapas separadas. A execução integrada dos dois diálogos pelo próprio monitor foi simulada. Total de 31 testes offline da bancada, incluindo cancelamento, ACL alterada por terceiros, reenumeração, retorno espontâneo e resumo por etapa.

## D41 · backup nativo do diretório e dos cinco perfis

18/12/2026, [Gate 6B.1](PERFIL.md). Receptor c54d revisão 1404, firmware 07.02.B0011, bootloader 02.11. Slot de enlace 1, WPID 40b8, modelo 40b8c0a00000, MPM 37.03.0007 e BL2 38.03.0007. ACL temporária autorizada somente na 02. Nenhum configurador conhecido ou outro processo visível no nó. Sonda como usuário comum, exclusivamente GET, sem mudanças de modo, perfil ou memória. A ACL voltou ao estado original e a leitura do nó pelo usuário voltou a ser negada.

Duas leituras completas idênticas. Cada passagem cobriu o diretório e cinco setores de perfil de 255 bytes com sobreposição e CRC conferidos. Modo onboard, slot 1, X/Y 800/800, LOD 2, rádio 8000 Hz. Slot 1 habilitado, 2–5 desabilitados. Backup privado relido e validado contra o manifesto. Nenhum conteúdo nativo, nome de perfil ou identificador unitário versionado.

| Escopo em ordem de setor | Bytes | SHA-256 |
| --- | ---: | --- |
| Arquivo integral 0–5 | 1530 | `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97` |
| Somente perfis 1–5 | 1275 | `3523809072e3d3a2724fbe084225b2ea21e64bf7fefc9a3d969b491e72669918` |

## D42 · simulação offline da proposta 6B.2

19/12/2026. Reabertura privada de D41, confirmação do SHA-256 integral, hashes por setor, seis CRCs e igualdade byte a byte dos perfis 2–5. Na cópia em RAM, alterar X inicial do perfil 2 de 800 para 805 modificou apenas os offsets 514, 763 e 764 do arquivo, um byte de dados e dois de CRC. Reposição integral do setor 2 reproduziu exatamente os 1530 bytes. Nenhum pacote enviado. **Gravação física, retenção e restauração no mouse pendentes de autorização e ensaio.**

## D43 · 19/12/2026 · preparação offline da fase física

Ensaio de ida e restauração autorizado pelo responsável. D41 passou pela verificação offline. Os 46 testes simulados da bancada passaram, incluindo ciclo completo com armazenamento fictício, validação dos 18 relatórios de cada direção, bloqueio de repetição e falhas em cada posição (timeout, erro HID++, resposta curta e correlação inválida). A preparação física encontrou c0a0 e c54d simultaneamente. Aguardando isolamento do cabo. Nesta preparação não houve abertura HID, alteração de ACL ou gravação física.

## D44 · 19/12/2026 · preparação pelo cabo, carga insuficiente para iniciar

Cabo c0a0 revisão 3703 isolado. Interface 02 confirmada e ACL temporária autorizada. Antes de abrir a fase de ida, GET confirmou identidade de D41, 8100 no índice 13, onboard e slot 1, X/Y 800, LOD 2 e índice 3. Bateria indicada em 11%, estado 01. O monitor independente fez 11 consultas de carga entre 22h59 e 23h19 (horário local), todas com 11% e 01. Sem segunda leitura disponível em power_supply para esta conexão. O percentual pode estar desatualizado. Não há evidência suficiente para concluir defeito de carga.

O mínimo de 30% é uma margem de bancada definida no executor, não uma especificação do fabricante. Monitor encerrado antes de solicitar nova enumeração para conferir a carga. Nenhuma transação de setor iniciada, nenhum relatório modificador enviado. Autorização da ida ainda não consumida.

## D45 · 19/12/2026 · reconexão do cabo

A primeira ACL expirou com a desconexão. Reenumerado o mesmo c0a0 na interface 02, receptor ausente e nova ACL temporária autorizada. Identidade e contexto de D41 no cabo confirmados. Duas consultas de bateria ainda indicaram 11%, estado 01. GET 1004.0 iniciou com 0f 0f 02 e 1004.1 com 0b 01 01 01. O USB estava ativo. Os 500 mA do descritor não medem corrente real de carga. A ida permanece bloqueada antes do primeiro envio. Solicitado um ciclo completo do interruptor.

## D46 · 19–20/12/2026 · comparação de portas, exclusivamente GET

O responsável mudou a ponta do computador, mantendo o DEX ligado pelo mesmo cabo e sem receptor. A última amostra na porta 3-3 (AMD Matisse) às 23h52min56s ainda mostrava 11% em carga. A instância da porta 1-2 (AMD A320) apareceu com o mesmo modelo e revisão e sem a ACL anterior. Nova autorização temporária somente para GET de bateria na interface 02. Identidade conferida contra D41 em cada abertura.

| Porta e controlador | Série de 20 minutos, uma amostra a cada 2 min | Estado |
| --- | --- | --- |
| 3-3 · AMD Matisse, D44 | 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11% | 01 em todas |
| 1-2 · AMD A320, D46 | 53, 59, 63, 66, 69, 72, 75, 78, 81, 83, 85% | 01 em todas |

D46 começou às 23h54min27s e terminou às 00h14min27s (São Paulo). O indicador avançou 32 pontos percentuais. O salto de 11 para 53 entre leituras separadas por 91 segundos sugere indicação anterior desatualizada. A troca também reenumerou o aparelho. Não foi possível isolar a causa ou medir corrente, tensão ou potência. Os contadores de sobrecorrente consultados eram zero. Nenhum comando de gravação. ACL temporária removida e acesso de leitura novamente negado.

## D47 · 20/12/2026 · ida física do setor 2

Com autorização específica, cabo isolado na porta 1-2, carga 87% em estado 01, ACL temporária na interface 02 e suspensão do computador inibida. Duas leituras integrais pelo cabo reproduziram D41, obtido pelo receptor. Uma transação 8100.6/7/8 para o setor 2 desabilitado, com 18 respostas correlacionadas e nenhuma repetição. Diário da ida confirmado.

Duas leituras integrais imediatas coincidiram com o candidato de D42, SHA-256 `6ce68ae0c2350067c67a1a1a46afdfd2ec640359389b664e4b90df8f56db7925`. Na imagem de 1530 bytes mudaram somente os offsets 514 (primeiro X, 800 → 805 DPI) e 763–764 (CRC). Diretório e demais setores intactos. Perfil 1 ativo em onboard, 800/800 DPI, LOD 2 e 1000 Hz pelo cabo. Escrita confirmada por leitura imediata. O setor 2 permaneceu desabilitado, sem ensaio do efeito no sensor. Retenção e restauração dependem das etapas seguintes.

## D48 · 20/12/2026 · retenção após ciclo e restauração

O responsável confirmou o primeiro ciclo com interrupção da alimentação USB e do interruptor. Nova instância na mesma porta, receptor ausente, ACL anterior expirada. Acesso temporário renovado na interface 02. Duas leituras dos seis setores reproduziram integralmente o candidato D47 antes de qualquer restauração. O X de 805 DPI permaneceu no setor 2 sem reaplicação pelo app.

Uma única transação de volta com os 255 bytes originais do setor 2 de D41. Todas as 18 respostas correlacionadas, sem repetição. Duas leituras integrais imediatas idênticas a D41, incluindo diretório, CRCs e campos desconhecidos. Contexto ativo preservado. Diário da volta confirmado. Nenhuma ativação do perfil 2.

O indicador passou de 87% em D47 para 61% em D48, estado 01 em ambas as etapas. Ambos atenderam ao critério de carga do executor. A oscilação também ocorreu na porta 1-2 e não quantifica a descarga física nem identifica a causa.

## D49 · 20/12/2026 · restauração após segundo ciclo

O responsável confirmou o segundo ciclo físico. Mesmo DEX em nova instância na porta 1-2, cabo isolado, carga indicada de 60% em estado 01. ACL da volta expirada. Nova ACL apenas para a conferência GET. As duas leituras integrais reproduziram D41 byte a byte, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. Diretório, cinco perfis e contexto ativo originais. Diário final confirmado, sem transação modificadora nesta fase. ACL removida e permissões originais conferidas nas três interfaces. Usuário comum novamente sem acesso rw à interface 02.

**Resultado 6B.2** — persistência e restauração validadas para o primeiro X armazenado no setor 2 desabilitado, por cabo, nesta unidade e firmware. Dez leituras integrais em cinco pares, duas transações no total, sem repetição. Não houve teste de ativação, inatividade do perfil modificado, gravação por rádio, alteração de Y, LOD ou taxas, escrita no setor 1 ou interrupção durante gravação. Ensaio encerrado e autorização consumida.

## D50 · 20/12/2026 · DEX-PERFIL-2, mapa e backup de Y

Cabo c0a0 isolado, mesma unidade e firmware de D41, interface 02 com ACL temporária. Duas passagens GET por diretório e cinco perfis concordantes, seis CRCs válidos. Novo backup privado de 1530 bytes, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. O mapa abaixo vale para os cinco perfis. Offsets decimais dentro de cada setor, eixos u16 little-endian, LOD bruto.

| Índice | X · bytes | Y · bytes | LOD · byte | DPI X/Y | LOD |
| --- | --- | --- | --- | --- | --- |
| 0 | 4–5 | 6–7 | 8 | 800/800 | 2 |
| 1 | 9–10 | 11–12 | 13 | 1200/1200 | 2 |
| 2 | 14–15 | 16–17 | 18 | 1600/1600 | 2 |
| 3 | 19–20 | 21–22 | 23 | 2400/2400 | 2 |
| 4 | 24–25 | 26–27 | 28 | 3200/3200 | 2 |

Byte 0 rádio (6 no perfil 1, 3 nos demais), byte 1 cabo (3 em todos), byte 2 inicial e 3 shift (ambos 0). No slot ativo 1 em onboard, 2202.5 atual em big-endian (X 1–2, Y 5–6, LOD 9) deu 800/800 e 2. 8061.2 seletor 00 deu 3, 1000 Hz. D35 no rádio e D49 no cabo após ciclo coincidem com o nível 0. D34 tinha X 805 temporário. Os níveis distintos identificam o par de partida. Igualdade entre eixos, índices e LOD impede demonstrar por leitura isolada a função causal de cada byte. Em particular, byte 1 não foi usado como índice de DPI.

## D51 · 20/12/2026 · Y do nível 0, setor 2 desabilitado

Autorização individual após D50. Simulação e 48 testes Python aprovados. Nova dupla integral igual ao backup antes da ida, bateria 79% em carga. Uma transação pelo cabo, duas leituras imediatas idênticas à imagem proposta, SHA-256 `dab68c18c5d32594701874c929458ff945b61cd18ff1b4485a4e1ab50be23f5f`. Y 800 → 805 DPI. Somente offsets globais 516, 763 e 764 (byte 6 e CRC). Byte 1 preservado em 3, taxa ativa 1000 Hz, perfil 1 ativo 800/800 LOD 2. Sem ativação do perfil 2.

## D52 · 20/12/2026 · retenção e volta de Y

Primeiro ciclo físico confirmado, nova instância c0a0 sem receptor, ACL renovada. Carga 60%. Duas leituras completas idênticas a D51 antes da restauração. Y armazenado em 805. Restauração única com os 255 bytes originais de D50, seguida por duas leituras idênticas aos 1530 bytes de D50. Ida e volta com 18 respostas correlacionadas cada, sem repetição. Taxa do perfil 2 inalterada e perfil 1 ativo em 1000 Hz em todas as conferências.

## D53 · 20/12/2026 · Y restaurado e referência independente de LOD

Segundo ciclo confirmado pelo responsável. Nova instância no cabo, ACL anterior expirada e nova ACL para a interface 02. Carga 60%. Duas leituras GET reproduziram D50 integralmente. Retenção e restauração do campo de Y confirmadas no perfil 2 inativo. Em sessão GET separada, backup novo para LOD com duas leituras idênticas, seis CRCs válidos, mesmo SHA-256 de D50. 2202.5 em 800/800, LOD 2, 8061.2 em 3.

## D54 · 20/12/2026 · LOD do nível 0, setor 2 desabilitado

Após autorização individual, 62% em carga, duas leituras prévias iguais à referência de D53. Uma ida no cabo. Duas leituras imediatas reproduziram a imagem proposta, SHA-256 `da1d83846092786b68c03fb46beb5df7358c5d25917d8088cee32cfaf3aab0ba`. Código 2 → 1, offsets globais 518, 763 e 764. Byte 1 em 3, eixos 800/800 preservados e 1000 Hz ativos. Sem medição física de altura.

## D55 · 20/12/2026 · retenção e volta de LOD

Ciclo confirmado, nova instância no cabo e ACL renovada. Carga 60%. Duas leituras completas reproduziram D54, com LOD 1 no primeiro nível do perfil 2. Uma restauração pelo backup de D53. Duas leituras imediatas reproduziram os 1530 bytes originais. 18 respostas correlacionadas por transação, nenhuma repetição. Taxa cabeada armazenada e ativa em 1000 Hz. Perfil 1 inalterado.

## D56 · 20/12/2026 · LOD restaurado e referência da taxa

Segundo ciclo confirmado. Nova instância, ACL renovada, carga 60%. Dupla GET igual a D53 em todos os bytes. LOD restaurado em 2. Novo backup independente da taxa confirmado em duas leituras, seis CRCs válidos e SHA-256 igual a D50. Slot 1 ativo e setor 2 com índice de cabo 3.

## D57 · 20/12/2026 · taxa cabeada do setor 2 desabilitado

Após autorização individual e duas leituras iguais ao backup de D56, carga 61%. Uma ida pelo cabo. Duas leituras completas iguais à imagem proposta, SHA-256 `93de2001dc01f592dffc6cef37687ee65e9ce1305a817b09317024e3e8800f23`. Byte 1 do setor 2 passou de 3 para 2 (índice nominal de 500 Hz). Apenas os offsets globais 511, 763 e 764 mudaram. Rádio, índice inicial e cinco níveis intactos. 8061.2 ativo continuou em 3 (1000 Hz), slot 1.

## D58 · 20/12/2026 · retenção e volta da taxa

Ciclo confirmado, c0a0 reenumerado e ACL renovada. Carga 60%. Dupla integral idêntica a D57, byte 1 do setor 2 em 2 e taxa ativa do perfil 1 em 1000 Hz. Uma restauração dos 255 bytes originais. Dupla integral igual ao backup D56 e taxa armazenada de volta ao índice 3. 18 respostas por transação, sem repetição.

## D59 · 20/12/2026 · taxa restaurada e referência do slot ativo

Segundo ciclo físico, instância nova e ACL renovada. Bateria 60%. Duas leituras finais idênticas aos 1530 bytes de D56. Índice de cabo 3 em todos os perfis. Sem medir o efeito físico do índice 2 inativo. Autorização da taxa consumida. Uma nova dupla GET em sessão independente confirmou os seis CRCs e o SHA-256 de D50 para o backup privado do perfil ativo, com 2202.5 em 800/800, LOD 2, cabo 1000 Hz.

## D60 · 20/12/2026 · X do nível inicial do perfil 1 ativo

Autorização individual para uma ida e restauração pelo cabo, incluindo verificação no receptor e marcador host temporário. 50 testes Python aprovados antes do envio. Carga 62%. Duas leituras de referência idênticas a D59. Uma transação no setor 1. Dupla imediata igual à proposta, SHA-256 `4e9861299c917a9bf153f65b2e1254b12c904fe8d2e7bf884386cbed8459b41a`. Somente offsets 259, 508 e 509. 2202.5 mudou X atual e padrão de 800 para 805 sem selecionar perfil nem reaplicar. Y atual e padrão 800, LOD 2 e 1000 Hz inalterados. Efeito confirmado na telemetria. Deslocamento físico não medido.

## D61 · 20/12/2026 · partida do perfil 1

Primeiro ciclo confirmado com interruptor desligado e cabo removido por 10 s, mesma porta e receptor ausente. Nova instância, ACL renovada para GET, carga 60%. Dupla integral igual a D60. Slot 1 onboard, X atual e padrão 805, Y atual e padrão 800, LOD 2, 1000 Hz. A alteração isolada no primeiro X aparece em 2202.5 ao ligar. Nenhuma reaplicação.

## D62 · 20/12/2026 · leitura de retenção pelo receptor

Com o mouse ligado, retirada do cabo e conexão do c54d isolado. ACL temporária na interface 02 e leitura do evento do mouse, sem registro de trajetórias. Vínculo 1 WPID 40b8, modelo, assinatura de unidade, firmware de mouse e receptor conferidos. Duas leituras nativas dos seis setores pelo rádio idênticas ao candidato D60, CRCs válidos. Onboard, perfil 1 ativo, X atual e padrão 805, Y 800, LOD 2, 8000 Hz. A imagem gravada no cabo foi lida pelo receptor sem reaplicar o ajuste. Nenhum comando de escrita de setor via LIGHTSPEED.

## D63 · 20/12/2026 · inatividade com perfil 1 alterado

Pelo receptor de D62, X original de 805 DPI no modo host. Marcador de um passo para 810 confirmado em duas consultas. Janela passiva sem GET nem atividade até o aviso aos 342,55 s. Primeiro movimento aos 412,93 s, sem reinícios do contador. Dois pedidos de reconfiguração próximos ao movimento. Antes de qualquer restauração explícita, GET confirmou modo 01 onboard, perfil 1, X 805, Y 800, LOD 2 e taxa de 8000 Hz. Não foi necessário reenviar modo ou DPI. Duas leituras integrais idênticas a D60. O ajuste temporário de X deixou de valer e a imagem gravada permaneceu intacta. O tempo exato da transição e o sono interno continuam indeterminados.

O comando de remoção das duas ACLs terminou com sucesso. O limite de uso da revisão automática interrompeu a conferência local. Na retomada, o receptor já havia reenumerado. HID++ e evento do mouse estavam sem ACLs adicionais. Não houve outro envio de setor durante a pausa.

## D64 · 20/12/2026 · retorno ao cabo e restauração do perfil ativo

Após a pausa, receptor retirado, cabo c0a0 isolado e nova autorização de ACL. Carga 60%. Identidade de D59, dois GET integrais iguais a D60 e X atual/padrão 805. Uma transação de restauração dos 255 bytes originais do setor 1 pelo backup D59. Ida e volta com 18 respostas correlacionadas cada. Dupla imediata igual aos 1530 bytes de D59. X atual/padrão voltou a 800, Y 800, LOD 2 e taxa 1000 Hz. Sem seleção de perfil ou reaplicação.

## D65 · 20/12/2026 · perfil ativo restaurado após segundo ciclo

O responsável confirmou a mesma sequência de D61, interruptor desligado, cabo fora por 10 s, mesma porta e receptor ausente. Nova instância e ACL temporária apenas para GET. Bateria 60%. Duas leituras integrais idênticas a D59, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. Diretório, cinco perfis, seis CRCs e campos opacos originais. Perfil 1 ativo em onboard, X e Y atuais e padrões 800, LOD 2 e cabo em 1000 Hz. ACL removida e permissões originais conferidas nas três interfaces.

Ensaios encerrados. Quatro autorizações individuais consumidas em D50–D65, uma ida e uma restauração por campo. Não houve escrita de memória pelo receptor. A persistência de Y, LOD e taxa cabeada foi verificada apenas nos bytes do perfil 2 inativo. Não houve medição de distância física nem ensaio de recuperação após interrupção de energia durante uma transação.

## D66 · 20/12/2026 · DEX-PERFIL-3, níveis e referência de Y

Cabo c0a0 isolado, revisão 3703 e mesma identidade e firmware de D41. GET duplo após ACL específica. Novo backup privado de 1530 bytes, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`, seis CRCs válidos. Perfil ativo 1, índice inicial 0, shift 0. Níveis 0–4 em 800, 1200, 1600, 2400 e 3200 DPI nos dois eixos, LOD 2 em todos. 2202.5 confirmou o primeiro par. Taxa 8061.2 índice 3 e byte 1 igual a 3.

## D67 · 20/12/2026 · Y ativo, ida

Autorização específica após D66. 53 testes Python aprovados. Carga 73%. Antes, dupla integral idêntica a D66. Depois, duas leituras iguais ao candidato `71225874c205e73c14f8e1a85a5f092e384a1562d76b22db33bbd6e6e196970b`. Apenas offsets 261, 508 e 509 (byte 6 do setor 1 e CRC). 2202.5 registrou Y atual e padrão 800 → 805 imediatamente. X 800, LOD 2, byte 1 e 8061.2 em 3 (1000 Hz).

## D68 · 20/12/2026 · partida e volta de Y

Ciclo físico confirmado, nova instância e ACL na interface 02. Carga 61%. Dupla igual a D67. 2202.5 manteve X 800 e Y 805 atuais e padrões, LOD 2. Restauração única do setor 1 pelo backup D66. Dupla imediata reproduziu os 1530 bytes de D66 e X/Y 800. Taxa armazenada e 8061.2 em 3 antes e depois.

## D69 · 20/12/2026 · Y restaurado e referência de LOD

Segundo ciclo confirmado, ACL renovada. Dupla GET igual a D66 e Y 800 atual e padrão. Novo backup independente de LOD com duas leituras integrais concordantes, seis CRCs válidos, mesmo hash de D66. O indicador de carga passou de 61% a 100% entre enumerações. Não estimar energia por essa variação.

## D70 · 20/12/2026 · LOD ativo, ida

Autorização individual após D69. Indicador 100%. Uma ida precedida por dupla igual a D69. Dupla posterior idêntica ao candidato `6dc53c49e74ef77f4b2962a6f3095293e4afbcb276739c9a620262fdf600eebd`. Apenas offsets 263, 508 e 509. Estado 2202.5 byte 9 passou de 2 para 1. Ambos os eixos em 800 e taxa 1000 Hz mantidos. A leitura confirma o código em uso, sem medir distância de corte.

## D71 · 20/12/2026 · partida e volta de LOD

Nova instância após ciclo confirmado e ACL renovada, indicador 60%. Dupla igual a D70 com LOD 1 em 2202.5. Uma restauração pelo backup D69. Duas leituras completas idênticas a D69 com LOD 2, 800/800 DPI e 1000 Hz. O indicador variou de 100 para 60% entre instâncias. O critério de bateria do rádio será avaliado no próprio receptor.

## D72 · 20/12/2026 · LOD restaurado e referência de taxa

Segundo ciclo confirmado. Carga 60%. Duas leituras idênticas a D69, com LOD 2 em 2202.5. Backup novo e separado da taxa confirmado por duas passagens independentes, SHA-256 de D66 e seis CRCs válidos. Taxa cabeada ativa 1000 Hz.

## D73 · 20/12/2026 · taxa cabeada ativa, ida

Autorização individual após D72. Carga 61%. Dupla prévia igual a D72. Dupla posterior igual ao candidato `3078e067c44e80fa4e7c627ba60f8757b883bbca61829a97ad422327c75e3773`. Apenas offsets 256, 508 e 509. Byte 1 do perfil 1 e 8061.2 seletor 00 passaram de 3 para 2 (1000 → 500 Hz). 2202.5 manteve 800/800 e LOD 2. O byte 0 de rádio, índice inicial e cinco níveis ficaram intactos. A verificação é da configuração efetiva, sem contagem de pacotes de movimento.

## D74 · 20/12/2026 · partida e volta da taxa

Primeiro ciclo confirmado, nova instância e ACL renovada. Indicador 60%. Duas leituras integrais iguais a D73 com 8061.2 ativo em 2 (500 Hz). Uma restauração pelo backup D72. Dupla imediata igual a D72 com índice 3 (1000 Hz), 800/800 DPI e LOD 2.

## D75 · 20/12/2026 · taxa restaurada e referência do nível 1

Segundo ciclo confirmado, indicador 60%. Duas leituras integrais iguais a D72 com taxa ativa 1000 Hz. Backup independente do nível 1 confirmado por duas passagens, seis CRCs válidos e mesmo hash de D66. Índice inicial 0. Segundo nível em X/Y 1200, LOD 2, passo anunciado de 10 DPI.

## D76 · 20/12/2026 · X do nível 1 no perfil 1

Autorização individual após D75. Carga 61%. Dupla inicial igual a D75. Uma ida, duas leituras iguais ao candidato `f6b0ae9b42af28947c6846165dafc340768a762bb385eca16b43ecf1d894c17a`. X 1200 → 1210 no segundo nível. Apenas offsets 264, 508 e 509. Índice inicial 0 e shift 0 intactos. 2202.5 continuou em 800/800 atuais e padrões, LOD 2, taxa armazenada e 8061.2 em 3.

## D77 · 20/12/2026 · retenção e volta do nível 1

Após ciclo confirmado, nova instância e ACL, indicador 60%. Dupla idêntica a D76, inclusive X 1210 no nível 1. 2202.5 permaneceu em 800/800 atuais e padrões no nível inicial 0. Não houve seleção do nível editado. Uma restauração pelo backup D75, dupla integral idêntica ao original, sem mudança do sensor ou da taxa.

## D78 · 20/12/2026 · nível restaurado e referência do índice

No segundo ciclo, o primeiro inventário passivo encontrou o cabo ausente. Nenhum HID foi aberto nessa condição. Após reencaixe confirmado pelo responsável, c0a0 isolado novamente na mesma porta e ACL renovada. Carga 60%. Dupla integral igual a D75, X do nível 1 novamente 1200. Novo backup duplo do índice inicial com hash de D66, níveis intactos e seis CRCs válidos.

## D79 · 20/12/2026 · índice inicial 0 → 1

Autorização individual após D78, carga 61%. Dupla inicial idêntica a D78. Uma ida com diferença exclusiva nos offsets 257, 508 e 509 (byte 2 do setor 1 e CRC). Duas leituras integrais iguais ao candidato `a238f13f34f168bda2a0e53dd55c4a5b3b30ed0c873c749729170fb84446ef90`. 2202.5 repetiu X/Y atuais em 800/800 e padrões em 1200/1200. O índice mudou os padrões sem efeito imediato nos eixos em uso. Ambos os retratos permaneceram estáveis. LOD 2, 1000 Hz, cinco níveis e shift 0 preservados.

## D80 · 20/12/2026 · índice após ciclo e restauração

Ciclo confirmado, nova instância e ACL, carga 60%. Dupla integral igual a D79. Índice 1 persistiu. 2202.5 mostrou novamente X/Y atuais 800/800 e padrões 1200/1200. A partida não adotou o par de 1200 neste ensaio. A causa e o papel de outros estados internos não foram determinados. Restauração única pelo backup D78. Dupla idêntica ao original, 800/800 tanto atuais quanto padrões, LOD 2 e 1000 Hz. Isto limita a inferência de D50 e D61 sobre a partida.

## D81 · 20/12/2026 · índice restaurado e backup para LIGHTSPEED

Segundo ciclo físico confirmado. ACL renovada para GET. Carga indicada no cabo 60%. Dupla integral idêntica a D78, índice 0, X/Y 800/800 atuais e padrões. Novo backup privado em sessão independente por duas passagens concordantes sobre os seis setores, SHA-256 de D66. A recuperação do perfil 1 pelo cabo foi demonstrada em D64–D65 e repetida por campo em D68–D81. Simulação do candidato de rádio idêntica a D60, exceto o destino HID++ 1 nos relatórios de envio. Validação offline com 55 testes Python, incluindo interrupções nas 18 posições do envio pelo rádio.

## D82 · 20/12/2026 · referência pelo LIGHTSPEED

Após troca confirmada, receptor c54d isolado, ACL temporária somente na interface 02, WPID 40b8 no enlace 1. Modelo, assinatura da unidade e firmware do mouse e receptor conferidos. Duas leituras completas e independentes pelo rádio reproduziram o backup cabeado D81, seis CRCs válidos. Estado onboard 1, X/Y 800 atuais e padrões, LOD 2, seletor de rádio em 6 (8000 Hz). Duas consultas 1004.1 concordantes em 100%, nível 8 e estado de descarga. O critério do ensaio é a indicação estável do aparelho. Não há medição de energia disponível. Sem gravação nesta fase.

## D83 · 20/12/2026 · primeira ida de setor pelo LIGHTSPEED

Autorização específica de uma ida pelo receptor e uma restauração pelo cabo. Nova dupla integral pelo enlace 1 idêntica a D81. Bateria 100% em duas consultas. O receptor c54d foi o único transporte USB. Uma transação 8100.6/7/8, destino 01, setor 1 e 18 respostas correlacionadas sem repetição. Dupla imediata igual ao candidato D60, SHA-256 `4e9861299c917a9bf153f65b2e1254b12c904fe8d2e7bf884386cbed8459b41a`. Apenas offsets 259, 508 e 509, X 800 → 805 e CRC. 2202.5 passou a X atual e padrão 805, Y 800 e LOD 2. 8061.2 seletor 01 permaneceu em 6 (8000 Hz), byte 1 do setor em 3.

## D84 · 20/12/2026 · retenção da escrita pelo rádio

Receptor ainda conectado, cabo sem alimentação. O responsável confirmou um ciclo de 10 s do interruptor. A ACL da ida foi removida e conferida durante a pausa. Após nova autorização de ACL, consulta exclusivamente GET. Vínculo 1, unidade e firmware confirmados. Dupla integral após o ciclo idêntica a D83. X atual e padrão 805 em 2202.5, Y 800, LOD 2 e 8000 Hz. O perfil 1 foi gravado, reteve e aplicou o X pelo LIGHTSPEED. Sem envio de restauração pelo receptor.

## D85 · 20/12/2026 · restauração pelo cabo após gravação via LIGHTSPEED

Receptor removido. Nova instância c0a0 na mesma porta, sem ACL remanescente. Nova autorização de acesso à interface 02. Carga indicada 100%. Duas leituras pelo cabo confirmaram os mesmos 1530 bytes de D83, X atual e padrão 805, Y 800, LOD 2 e taxa do cabo 1000 Hz. Uma transação de restauração com os 255 bytes originais do setor 1 de D81. Duas leituras imediatas reproduziram D81 com 800/800 atuais e padrões, LOD 2 e 1000 Hz. Não houve restauração via LIGHTSPEED.

## D86 · 20/12/2026 · restauração final após ciclo

O responsável confirmou desligamento com interrupção de alimentação pela ponta do computador, preservando a conexão USB-C no mouse. Nova instância do cabo, sem receptor, ACL renovada para GET. Bateria indicada 60%. Duas leituras completas iguais a D81, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. Diretório, cinco perfis, campos desconhecidos e seis CRCs íntegros. Perfil 1 ativo em onboard, 800/800 DPI atuais e padrões, LOD 2 e taxa 1000 Hz. ACL removida, três interfaces com permissões originais e HID++ sem acesso do usuário comum.

Em D66–D86, seis ensaios individuais, uma ida e uma volta cada, 18 respostas correlacionadas por transação, sem repetição. O ensaio sem fio confirmou apenas X no nível 0. A restauração cabeada foi comprovada a partir de imagem íntegra. Nenhum teste de corrupção ou recuperação de transação interrompida. Autorizações consumidas.

## D87 · 20/12/2026 · lote A, referências

O responsável autorizou a sequência em dois lotes descrita antes da execução, com uma autorização para os campos enumerados e as respectivas restaurações pelo cabo. Mantido o controle de ACL por conexão e a confirmação de cada ação física. Novo backup privado por duas leituras no c0a0, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. Seis CRCs válidos. Receptor c54d isolado, vínculo 1 WPID 40b8, modelo, unidade e firmware confirmados. Dupla independente pelo rádio idêntica ao cabo e bateria 100% em duas consultas. X/Y atuais e padrões 800, LOD 2, rádio 8000 Hz e índice de cabo 3.

## D88 · 20/12/2026 · lote A, três gravações pelo rádio

57 testes Python aprovados. Após nova dupla de referência, três transações 8100.6/7/8 sobre o setor 1 ativo. Bateria 100% estável antes de cada envio, 54 respostas correlacionadas sem reenvio. Após cada campo, duas passagens completas reproduziram a respectiva imagem cumulativa. Em cada linha, além do offset indicado, mudaram apenas 508–509 (CRC). X atual e padrão 800 e 8061.2 ativo 8000 Hz em todas.

| Campo | Offset global e mudança | 2202.5 Y atual/padrão e LOD | SHA-256 da imagem integral |
| --- | --- | --- | --- |
| Y | 261, 800 → 805 | 805/805, 2 | `71225874c205e73c14f8e1a85a5f092e384a1562d76b22db33bbd6e6e196970b` |
| LOD | 263, 2 → 1 | 805/805, 1 | `19f5c4da950af80187f883f115e3e6f40d023b5c2b9fd4157ce4bb1866b4f9a2` |
| Taxa do cabo | 256, índice 3 → 2 | 805/805, 1 | `42e8d9face1b3ac5485fbec8ecffd9f23bff4ea29d12299e8f93c24d14151c72` |

O índice do cabo só mudou na terceira etapa. Aplicação de 500 Hz requer conferir 8061.2 no cabo antes da restauração.

## D89 · 20/12/2026 · retenção conjunta do lote A

O responsável confirmou desligamento por 10 s pelo interruptor, cabo sem alimentação e receptor mantido. Vínculo e identidade revalidados. Dupla integral igual à última linha de D88. Y 805 atual e padrão, LOD 1, rádio 8000 Hz e índice cabeado 2 preservados. A retenção dos três campos foi observada em conjunto. A janela não isola a retenção das imagens intermediárias.

## D90 · 20/12/2026 · aplicação dos 500 Hz no cabo e volta do lote A

Com o mouse ligado, retirada do receptor e retorno ao c0a0. ACL da instância anterior expirada e acesso renovado somente na interface 02. Duas leituras iguais à última imagem de D88, 2202.5 em X 800, Y 805 e LOD 1, 8061.2 seletor 00 em 2 (500 Hz). A configuração do cabo gravada pelo receptor foi aplicada quando esse transporte ficou ativo. Uma restauração do setor 1 pelo backup D87 com 18 respostas. Dupla imediata reproduziu D87 integralmente com 800/800, LOD 2 e 1000 Hz.

## D91 · 20/12/2026 · referência independente do lote B

Nova sessão GET no cabo antes de trocar para o rádio. Duas leituras integrais idênticas à referência D87, seis CRCs válidos e 1530 bytes originais. Índice do rádio 6 e cabo 3. Não houve ciclo isolado da restauração de A.

## D92 · 20/12/2026 · taxa sem fio pelo LIGHTSPEED, lote B

Receptor c54d isolado, vínculo 1 WPID 40b8, unidade e firmware conferidos. Dupla inicial e nova dupla antes da escrita reproduziram D91, 8061.2 seletor 01 em 6 (8000 Hz) e bateria estável em 100%. Uma transação de 18 respostas, sem repetição. A dupla posterior coincidiu com a imagem prevista, SHA-256 `bda71bed5756239767a759ced0b2a085e1d1b523d25c71f968af844240761648`. Apenas offsets 255, 508 e 509 mudaram. O byte 0 do perfil 1 e o índice ativo em 8061.2 passaram de 6 para 5 (4000 Hz). O byte 1 do cabo permaneceu em 3. X/Y 800 e LOD 2 preservados.

## D93 · 20/12/2026 · retenção da taxa sem fio

O responsável confirmou o segundo ciclo dos lotes, pelo interruptor por 10 s e sem alimentação pelo cabo, mantendo o receptor. Após religar, dupla integral pelo enlace 1 igual a D92. 8061.2 seletor 01 em 5 (4000 Hz), X/Y 800 e LOD 2. O byte 0 do perfil ativo controla a taxa configurada do rádio no passo ensaiado. Sem medição de quadros por segundo em movimento.

## D94 · 20/12/2026 · restauração do lote B

Receptor retirado, DEX ligado pelo cabo c0a0 isolado, acesso específico na interface 02. Duas leituras integrais antes da volta reproduziram D92. No cabo, a taxa ativa continuava em 1000 Hz. Uma restauração pelo backup de D91, 18 respostas correlacionadas. Dupla imediata após a volta idêntica aos 1530 bytes originais, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. X/Y atuais e padrões 800, LOD 2, byte 0 em 6 (8000 Hz de rádio armazenados), byte 1 em 3 (1000 Hz no cabo). ACL temporária removida e permissões das três interfaces conferidas.

O diário e as imagens privadas das duas sequências foram auditados. Foram quatro transações de ida pelo rádio e duas de restauração pelo cabo, 108 respostas correlacionadas e nenhum reenvio. Os dois ciclos físicos confirmaram a retenção dos ajustes de teste. As restaurações tiveram conferência imediata. A confirmação do estado final após um próximo ciclo natural e a leitura de 8000 Hz novamente ativos pelo receptor ficam pendentes. As autorizações de escrita foram consumidas.

## D95 · 20/12/2026 · conferência final após ciclo

Retomada no Claude Code após a interrupção da sessão anterior. Novo `conferencia_final.py`, somente GET pelas funções de consulta com lista fechada, sem caminho de envio ao setor. Cabo mantido no mouse e sem alimentação, receptor c54d conectado ao computador. O responsável confirmou um ciclo de 10 s pelo interruptor. ACL temporária apenas na interface 02 do receptor. Vínculo 1 WPID 40b8, modelo, unidade e firmware confirmados. Dupla integral idêntica aos 1530 bytes originais, SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`. X/Y atuais e padrões 800, LOD 2, 8061.2 seletor 01 em 6 (8000 Hz) e bateria 100%. A restauração do lote B foi retida e aplicada. ACL removida e permissões das três interfaces conferidas. Sem pendência de ciclo para os lotes.

## D96 · 26/12/2026 · ensaio dos níveis pelos dois transportes

`niveis.py` do `f438dda`, entre 11:32 e 11:37 (horário de Brasília), logo depois do [ajuste ao vivo pelo Alloy](../../TESTING.md#ajuste-ao-vivo-no-aparelho--26122026), com autorização específica. [Roteiro](PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050) completo, até a última fase. Quatro gravações do setor 1: duas pelo cabo, uma pelo receptor e a última, pelo cabo, devolvendo o original. 72 respostas correlacionadas, sem reenvio.

X, Y e LOD dos níveis 2 a 5 (contados como na tela) foram relidos iguais e mantidos depois de religar, inclusive os gravados pelo receptor. Escolher os cinco níveis ao vivo não alterou a memória. Leitura final com SHA-256 `af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97`, igual ao D41. Regra temporária retirada.

A carga indicada foi de 65%, 50% e 36% em cerca de dois minutos e meio, em conexões diferentes. O número é o que o mouse responde em 1004.1. A mesma oscilação apareceu em D44–D48, e a causa segue desconhecida.
