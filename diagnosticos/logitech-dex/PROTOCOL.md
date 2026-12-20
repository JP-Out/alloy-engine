# DEX · identificação e protocolo de bancada

[Ensaios](RESULTADOS.md) · [Matriz](../../LOGITECH_DEX.md)

## USB observado em 18/12/2026

| Transporte | VID:PID e produto | bcdDevice bruto | Barramento |
| --- | --- | --- | --- |
| Cabo | 046d:c0a0 PRO X 2 DEX | 3703 | 12 Mbit/s |
| Receptor candidato | 046d:c54d USB Receiver | 1404 | 480 Mbit/s |

Nos dois, endpoints IN de 64 bytes, bInterval 1. Isso descreve o barramento. A taxa entregue pelo sensor exige medição independente.

| Interface / endpoint | Coleção e relatórios (IDs hex, tamanhos em bytes incluindo ID se presente) |
| --- | --- |
| 00 / 81 | Mouse 0001:02, IN sem ID de 13 |
| 01 / 82 | Teclado 0001:06 ID 01 IN 9 no cabo e 17 no receptor, OUT 2. Consumer 000c:01 ID 03 IN 5. Sistema 0001:80 ID 04 IN 2 |
| 02 / 83 | ff00:01 ID 10 IN/OUT 7 e ff00:02 ID 11 IN/OUT 20 |

SHA-256 do descritor 02 em ambos `d0eeed76ea11ef958a199263e9be1a5399e7365c45d5c2726d1e6778140912ee`. Redescobrir o nó a cada conexão. O descritor compartilhado não identifica o mouse. Exigir WPID 40b8 e Model ID 40b8c0a00000. Nenhuma feature local consultada até D02.

## Roteiro GET · referência externa

`python -B sonda.py inventario` usa sysfs. Com cabo isolado, permissão e autorização, `python -B sonda.py cabo` envia relatório longo 11, destino ff, índice, função no nibble alto e software ID b, 16 bytes de parâmetros com zeros. Uma solicitação por vez. Aceitar somente resposta correlacionada. Erro ff, timeout, mudança de identidade ou resposta truncada interrompem a sequência. Manter saídas privadas fora do repositório. Não imprimir o identificador unitário.

| Recurso candidato | Função e interpretação a verificar |
| --- | --- |
| 0000, 0001 | Raiz 0 com ID big-endian, depois contagem 0 e índice 1 da tabela. Preservar flags e versões |
| 0003 | 0 conta entidades e informa máscara no byte 6 e modelo em 7–12. 1 por entidade, tipo no nibble baixo, prefixo e versão |
| 1004 | 0 capacidades, 1 percentual, nível e carga |
| 2202 | 0 sensores, 1 flags Y/LOD, 2 lista por sensor/eixo/página. Após 3 bytes, palavras big-endian, e000 mascara o marcador de passo, zero termina. 5 lê X em 1–2, Y em 5–6, LOD em 9. Setter 6 candidato com sensor, X e Y de 16 bits e LOD de 8 bits |
| 8061 | 1 máscara big-endian, 2 índice atual. Setter 3 candidato. Bit i de 0 a 6 corresponde a 8000/2^i µs se anunciado |
| 8100 | 0 metadados, 2 modo, 4 perfil, 5 leitura por setor e deslocamento. Sem mudança de modo ou de memória |

Fontes consultadas em 18/12/2026. [Solaar](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp20.py) e [validadores](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/settings_templates.py) para os formatos. [Falha de LOD](https://github.com/pwr-Solaar/Solaar/issues/2836) e [correção](https://github.com/pwr-Solaar/Solaar/pull/2840) exigem preservar os três campos. [PeriHub](https://github.com/hex-dump/perihub/issues/32) leu formato 7 no DEX. [logi-cli](https://github.com/meech-io/logi-cli) relata rejeição do ajuste ao vivo. Proibido recorrer ao setor. [Solaar #2904](https://github.com/pwr-Solaar/Solaar/issues/2904) distingue configuração de taxa e medição.

## Tabela real · cabo D03

32 entradas após a raiz. Cada linha segue a ordem de índice decimal indicada. Tuplas em hexadecimal `ID/flags/versão`. Não extrapolar semântica de entradas privadas. A unidade anuncia 00c3 na posição 15, onde o relato PeriHub traz 1500.

```text
01–08  0001/00/02 0003/00/07 0005/00/05 1d4b/00/00 0020/00/00 1004/00/05 2250/00/01 2251/00/00
09–16  2202/00/00 8090/00/03 80e0/00/00 8061/00/00 8100/00/00 8110/00/00 00c3/00/01 1801/70/00
17–24  1802/70/00 1803/70/01 1806/70/08 1817/70/00 1805/60/00 1830/70/00 1875/70/00 1861/70/01
25–32  1890/68/09 18a1/70/00 1e00/40/00 1e02/60/00 1e22/70/01 1602/00/00 1eb0/70/00 18b1/70/00
```

Sem 1300, 8070, 8071 ou 1b04. Sem evidência de LED programável. A ausência não exclui sinalização autônoma.

## Formatos conferidos · D03–D04

- 0003.0 máscara 0c, WPID 40b8 e USB c0a0. Em 0003.1 entidades 0 e 1, bytes após prefixo e versão permanecem opacos (00 ab 36 f2 08 98 f7 00 e 01 c0 a0 f2 08 98 f7 00).
- 1004.0 começa em `0f 0f 02`. Em 1004.1, primeira amostra `12 02 01 01`. 2202.0 indica um sensor. 2202.1 começa em `00 05 0f`. O sensor 0 aceita consultas de ambos os eixos. 2202.2 ecoa sensor/eixo/página e retorna 13 bytes por página, inclusive palavras partidas. Concatenar antes de decodificar. Em 2202.5, bytes 3–4 e 7–8 registram os padrões X e Y.
- 8061.0 com seletor 00/01 retornou 000f/007f, respectivamente. 8061.1 retornou 000f no cabo. 8061.2 retornou índice 3.
- 8100.0 começa em `01 07 01 05 01 05 10 00 ff 0a 04`. 8100.5 recebe setor e deslocamento de 16 bits big-endian. Ler 16 bytes por vez, último bloco em 239, conferir sobreposição e CRC-16/CCITT inicial ffff nos primeiros 253 bytes contra sufixo big-endian. Diretório no setor 0, registros de 4 bytes com setor e habilitação. [Layout 7 do PeriHub](https://github.com/hex-dump/perihub/blob/b03e825ea879c365713d19bc9943790c49446224/crates/perihub-core/src/hidpp/profile.rs) conferido nos setores 1–5. Bytes 0–3 indicam índices rádio, cabo, padrão e shift. A partir de 4 há cinco triplas X/Y little-endian e LOD de um byte. Mapas primário e alternativo em 48 e 112, quatro bytes por botão. Não publicar nomes ou setores completos.
- `ensaio.py` restringe os pedidos ao estado D03, com uma solicitação por vez. Resposta de erro longa contém destino, ff, índice, função com software ID e código. Validar sempre pelo GET. Preservar código sem deduzir a causa. Nos ensaios onboard D05–D08 não houve comando de alteração 8100.

## Receptor isolado · D09

O script `receptor.py` usa apenas GET HID++ 1.0 no destino ff. Pedido curto 10 ff 83 b5 20 00 00, resposta longa 11 com eco e WPID nos bytes 3–4 do payload que começa no seletor 20. O seletor corresponde ao slot de enlace 1, independente do perfil onboard. Registro curto 10 ff 81 f1 com subregistro 01 (versão), 02 (build) ou 04 (bootloader) e dois zeros. Exigir eco do seletor e tamanho previsto. Referências [registro de vínculo](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/receiver.py) e [firmware](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp10.py) do Solaar. Não enviar comandos de pareamento ou ativação de notificações.

## DEX via LIGHTSPEED · D10–D20

Com `receptor.py --mouse`, consultar primeiro o vínculo e depois endereçar o relatório longo ao slot 01. Mesmas 32 entradas da tabela de cabo, salvo índice 15 que passa a 1500/00/00. O sufixo da entidade MPM é 01 40 b8 f2 08 98 f7 00. 1004.1 começa em 32 04 00 00.

Em 8061.2 o primeiro parâmetro escolhe 00 cabo ou 01 rádio inclusive com o receptor ativo. Em 8061.3 enviar apenas o índice para a conexão atual. Ver [formato do OpenLogi](https://openlogi.org/hidpp/features/x8061-extended-report-rate) e D10/D19. O intervalo nominal não constitui uma medição.

O ensaio manual `ensaio.py radio` assume onboard. O argumento opcional `--host-temporario` requer autorização específica. Nesse script, somente essa variante permite a mudança de modo 8100.1 com 02 e retorno com 01. Confirmar com 8100.2, conferir slot por 8100.4 em onboard e comparar o setor 1 antes/depois. Não usar 8100.3 nem qualquer gravação de setor. Nenhuma alternância implícita em caso de rejeição.

## Medição de movimento

`movimento.py radio` ou `movimento.py cabo` exige a interface 00 do mesmo USB, nó evdev com X/Y relativos e HID++ na interface 02. Em onboard no slot 1, conferir identidade e índice configurado antes e após a amostra. Aguardar até 60 s pelo primeiro movimento e agregar 5 s de intervalos entre SYN_REPORT com REL_X ou REL_Y. Sem grab, sem gravação de eventos individuais. Relatar percentis em µs, média, SYN_DROPPED e tempo de CPU do processo. Lacunas de movimento reduzem a média. SYN_DROPPED indica perdas na fila evdev e não mede perdas no rádio.

## Persistência experimental pelo rádio

`persistencia.py` separa as fases manuais `marcar`, `ler` e `restaurar`. Cada fase recebe o mesmo diretório privado criado por `mktemp -d` em /tmp. A primeira cria ali apenas um resumo SHA-256 da identidade e do setor 1 para comparação local. Nunca versionar esse arquivo. Confirmar ausência de outros escritores antes de cada fase. O ensaio requer a autorização de mudança temporária de modo e retorno ao onboard.

1. Partir do perfil 1 em onboard e confirmar 800/800, LOD 2 e taxa 6. Entrar em host, verificar a referência e mudar somente X para 805. Confirmar duas vezes. Os campos de 16 bits little-endian nos offsets 44 e 46 do perfil 1 orientam a janela. Sem GET por 315 s, observar passivamente eventuais relatórios curtos 41 do slot 1, sem ativar notificações. O tempo transcorrido sozinho não prova sono.
2. Após ação física confirmada, `ler` reconfirma vínculo, firmware, identidade e setor antes de comparar modo e valores. Nenhuma alteração nesta fase. Ausência de resposta não autoriza nova escrita.
3. `restaurar` só desfaz o passo de X se o marcador ainda estiver em host e o restante coincidir. Se a referência já voltou, não reaplicar. Voltar ao onboard se necessário, conferir slot e estado original e repetir a comparação do setor. Nunca selecionar slot ou escrever memória.

Para isolar um ciclo físico de energia, a ação `marcar-ciclo` exige a mesma assinatura privada do ensaio anterior e o estado original confirmado. Faz um novo passo de X em host e encerra após a verificação, sem a espera de 315 s. Aguardar confirmação da ação física antes de `ler`.

Para separar troca de transporte de desligamento, iniciar outro `marcar-ciclo` no rádio. Com o interruptor ligado e o receptor retirado, redescobrir o USB direto. `ler-cabo` exige a mesma assinatura local de unidade e perfil, mas usa o seletor da taxa cabeada (índice esperado 3). `restaurar-cabo` só desfaz o marcador se presente nas condições previstas. Qualquer divergência bloqueia o ensaio.

## Monitor de suspensão e retorno

O ponto de entrada é `python -B suspensao.py monitorar` nesta pasta. Execução única em primeiro plano, usuário comum, sem serviço ou inicialização automática. Para consultar depois, `python -B suspensao.py resumo` lê o registro local mais recente sem abrir o dispositivo.

1. Usar o receptor sozinho e o DEX ligado. Isolar escritores, verificar a interface 02 HID++ do c54d (rw para as solicitações GET) e o nó evdev de mouse da interface 00 (somente leitura). Não dar acesso ao teclado. O monitor prepara as ACLs temporárias conforme descrito abaixo.
2. O monitor confere vínculo, WPID, modelo, descritor e nó de movimento. Após o primeiro aviso do desktop, deixar o mouse parado. Movimento, roda ou botão reinicia a contagem. O padrão é 330 s desde a última atividade observada. O argumento opcional `--espera` aceita 30 a 3600 segundos. O tempo de relógio do computador suspenso invalida a amostra.
3. Durante a espera não enviar GET nem ativar flags no receptor. Observar passivamente o relatório curto 41 do slot 1, com WPID b8 40 no fio e bit 6 no byte 4. O bit indica indisponibilidade do enlace, que pode ter outras causas além do sono. Acompanhar também o evento 0 de 1d4b, sem atender pedidos de reconfiguração. Referência de interpretação em [Solaar, notifications.py](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/notifications.py).
4. Ao receber o aviso de perda de enlace ou de prazo sem confirmação, movimentar o DEX em até três minutos. A retomada de atividade dispara novo GET e comparação de identidade e estado. Sem movimento o processo encerra inconclusivo. O limite para obter uma janela de inatividade é o prazo configurado mais 15 minutos. Ctrl+C interrompe. Se o desktop não aceitar o aviso, consultar o terminal.
5. A pasta privada `~/.local/state/alloy-engine/diagnosticos/dex/` recebe um arquivo JSONL por execução, modo 0600. Guarda tempo UTC, segundos monotônicos, leituras sem identificadores individuais, avisos de enlace e duração de inatividade. Não guarda eventos de entrada individuais, coordenadas, teclas, relatórios brutos ou números de série. Não versionar esses registros. O resumo indica mudanças, perda sinalizada ou ausência de confirmação. Mesmo a combinação de perda e retorno não determina a causa da desconexão.

## Permissões e série de inatividade

Executar no diretório deste diagnóstico, como usuário comum. As opções são independentes.

| Comando | Finalidade |
| --- | --- |
| `python -B suspensao.py monitorar` | Observar o estado atual sem mudar modo nem DPI. Para outro prazo, acrescentar por exemplo `--espera 120` |
| `python -B suspensao.py serie` | Com autorização específica para host temporário, observar X a 805 DPI após 30, 60, 120 e 300 s de inatividade, restaurando cada etapa |
| `python -B suspensao.py serie --a-partir 60` | Iniciar uma nova execução a partir de 60 s, exigindo o estado original. Também aceita 30, 120 e 300 |
| `python -B suspensao.py resumo` | Consultar a última execução sem abrir o mouse nem solicitar privilégios |

Com o receptor c54d isolado, `acesso.py` confere revisão, descritor, associação sysfs, tipo, proprietário e números dos nós. Se faltar acesso em nós com ACL simples, pede pelo lxsudo um único setfacl com entrada do UID atual para cada nó necessário. Permissão rw para a interface 02 e r para o mouse da 00. Não inclui a interface 01. No término, inclusive cancelamento normal, outra chamada ao lxsudo remove as entradas criadas e a máscara correspondente. Confere a ACL anterior. Permissões já suficientes permanecem intocadas. Não se instala regra udev.

Se o nó for substituído ou terceiros modificarem a ACL, não remover permissões às cegas. Cancelar a senha de limpeza, encerrar à força ou perder a sessão pode deixar uma ACL até a desconexão. Verificar permissões e estado do DEX antes de reiniciar. Uma interrupção de leitura HID++, identidade ou acesso exige parar e investigar. Não tentar reaplicar o estado sem confirmação.

Na série, o aviso de início pede repouso. Ao aviso de prazo, fazer um movimento breve e parar. Cada janela usa uma nova abertura evdev para não herdar a fila da etapa anterior. A duração registrada inclui a reação ao aviso. O script só compara o marcador após a atividade, sem consultar o sensor durante a janela. A etapa verifica o setor 1, modo, slot e estado completo antes e depois. Uma perda de fila invalida a janela. Se o canal HID++ independente continuar íntegro, o script confere a unidade e restaura o marcador antes de interromper. Os resultados não datam a entrada em suspensão.

## Perfis onboard · investigação de memória

[Formato 7, comparação das fontes e proposta 6B.2](PERFIL.md). A sonda de backup usa somente GET. [D41 e D42](RESULTADOS.md#d41--backup-nativo-do-diretório-e-dos-cinco-perfis) distinguem backup físico e simulação offline. D47–D49 confirmaram a sequência 8100.6/7/8 e a restauração no setor 2 desabilitado pelo cabo. A autorização individual foi consumida.

### DEX-PERFIL-2

Para o mapa e as ressalvas sobre índices, ver [D50](RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y). O byte 1 de cada perfil é tratado como índice de taxa cabeada e preservado em edição de DPI. Não usar como seletor de estágio. No perfil 1, D60–D62 correlacionaram a alteração exclusiva do primeiro X (bytes 4–5, little-endian) com a mudança dos dois campos X de 2202.5 (atual e padrão, big-endian). O índice 0 corresponde ao nível observado na partida. Não houve escrita no índice.

- `mapa_perfil.py` cria uma referência privada de duas leituras do cabo por campo. A imagem inteira deve reproduzir D41 antes de cada ensaio.
- `campo_perfil.py` seleciona Y, LOD ou taxa do setor 2. `ativo.py` restringe a edição ao X do setor 1. Ambos usam transações 6/7/8, sem reenvio. O ensaio do setor 1 separa a conferência de partida da volta para permitir leitura por rádio entre elas.
- `radio_ativo.py` confere as imagens de memória exclusivamente por GET. As únicas mudanças permitidas pelo rádio nesse ensaio são a transição reversível host/onboard e um passo de X em host. A janela passiva reutiliza o monitor de inatividade. Duração medida até o primeiro movimento após aviso. O retorno é lido antes de qualquer restauração explícita de modo.

### DEX-PERFIL-3

Em D66–D81, comparações isoladas no setor 1 mostraram correspondência do byte 6 com Y, 8 com LOD e 1 com o índice da taxa cabeada. O byte 2 alterou o padrão de 2202.5 sem alterar o DPI corrente mesmo após um ciclo. O nível 1 começa em 9 e aceitou X 1210 sem trocar o nível em uso. A leitura dos níveis seguintes não prova a aplicação desses níveis.

D82–D84 usaram o c54d, enlace 1 confirmado. O [executor de rádio](setor_radio.py) utiliza relatório longo 11, destino 01, índice de 8100 redescoberto e conferido em 0d, software ID b. A abertura 6 envia setor 1, offset 0 e comprimento 255 em u16 big-endian. Seguem 16 relatórios da função 7, último com 15 bytes úteis e um zero de preenchimento, e a função 8. Mesma imagem X 805 de D60, CRC incluído. Resposta, dupla leitura integral, 2202.5 e ciclo confirmados separadamente. Restauração pelo cabo com destino ff em D85. [Critérios de parada e recuperação](PERFIL.md#critérios-para-lightspeed-definidos-antes-do-envio).

### Gravação em lotes via receptor

D87–D93 ampliam a evidência de escrita via 8100 no enlace 1. No formato 7 deste DEX, byte 0 é o índice do rádio e byte 1 é o índice do cabo. As alterações pelo receptor foram independentes. No lote A, 8061.2 com seletor 01 manteve 8000 Hz após gravar índice 2 no byte 1. Ao conectar o cabo, o seletor 00 mostrou 500 Hz. No B, mudar só o byte 0 de 6 para 5 e corrigir o CRC resultou em 4000 Hz no rádio, imediatamente e após ciclo, com o byte 1 em 3. Não se testou alterar o byte 0 por cabo. Não deduzir que o transporte-alvo precisa estar ativo para toda gravação.

O [roteiro de lotes](PERFIL.md#dex--dois-lotes-pelo-lightspeed) compara o perfil inteiro e o estado do transporte ativo. A conferência da taxa pelo protocolo é independente de medir a cadência física sob movimento.
