# Ensaios no Redragon VATA PRO

## Leitura física · 1 de dezembro de 2026

A sonda `leitura_vata.py` validou o mesmo descritor HID do inventário. A consulta foi executada no host Linux via `lxsudo` com aprovação restrita. Somente `03` e `05` foram enviados. O filtro de respostas usa report ID, comprimento e eco do cabeçalho. Os números de `hidraw` são efêmeros.

| Operação | Resultado |
| --- | --- |
| `03`, comprimento 44, offset 0 | Resposta válida. Byte 10 do payload igual a `00` (slot ativo 0). Dois primeiros bytes diferentes de `aa 55`. |
| `05`, oito bytes em `0x0000` | `10 05 03 ff 00 00 ff ff` — modo 16, brilho 5, velocidade 3, direção 255, cor variável 0 e RGB bruto ciano. |
| `05`, oito bytes em `0x002a` | `01 05 03 00 ff ff ff ff` |
| `05`, oito bytes em `0x0054` | `01 05 03 00 ff ff ff ff` |

O modo 16 e o brilho 5 concordam com a última leitura da investigação anterior, quando o usuário manteve a escolha de efeito. Os slots 1 e 2 têm dados distintos do slot ativo. As leituras corroboram o stride de 42 bytes do configurador. Nenhum slot foi selecionado ou restaurado durante a leitura.

## Preparação offline da prova de brilho

`brilho_vata.py` verifica offline os quatro vetores de 64 bytes por padrão. A execução de bancada consultou o slot e os três registros completos, aplicou um único byte no slot 0 e leu de volta. Após 12 segundos, restaurou e conferiu os três registros novamente.

Os cinco vetores offline foram verificados. A lógica de ida, volta e restauração após timeout de leitura também foi exercitada com transporte simulado. [Protocolo e limites](../PROTOCOL.md)

## Escrita física de brilho · 1 de dezembro de 2026

Ensaio autorizado no Linux, na interface 01 da unidade USB `0c45:5004`, revisão `1.05`, redescoberta como `hidraw2`. O script verificou a identidade e o hash do descritor, leu o slot ativo por `03` e comparou os três registros completos de iluminação por `05` (42 bytes por slot) em cada etapa.

| Etapa | Slot | Cabeçalho do slot 0 | Conferência |
| --- | --- | --- | --- |
| Antes | 0 | `10 05 03 ff 00 00 ff ff` | Brilho 5. SHA-256 do registro: `3947eb1fc293f88d3803d6ce35b1e5668fe62250fd857f59e2e0742e6b63bd4f`. |
| Durante | 0 | `10 04 03 ff 00 00 ff ff` | Brilho 4. Única diferença nos 126 bytes consultados: byte 1 do slot 0. SHA-256 do registro: `0e07db32104ebfad54a0aef39cf7ba5ba1e6ea457be92c58ef214f2fb78b4585`. |
| Após os 12 s | 0 | `10 05 03 ff 00 00 ff ff` | Brilho 5. Os 126 bytes voltaram a coincidir com o estado original. |

Nos slots 1 e 2, o cabeçalho foi `01 05 03 00 ff ff ff ff` e o SHA-256 dos respectivos registros manteve-se em `9b52dc2641f9f086299cfc4e5227f39b47c0b3dd09ed9df0885057cb0e199fc8` nas três etapas. O efeito 16, a velocidade 3, a direção `ff` e o RGB bruto `#00FFFF` foram preservados. Foram executadas duas transações `01 → 06 → 02`, uma para aplicar e uma para restaurar, com status `00` e readback conferido.

**Comando** confirmado por análise estática e pela execução neste hardware. **Escrita** e **restauração** confirmadas por leitura HID. **Comportamento visual** pendente: o usuário informou que não conseguiu observar o teste. **Persistência da escrita Linux** pendente: o teclado permaneceu conectado durante o ensaio. A retenção observada anteriormente com o controle físico continua registrada separadamente.

## Escrita com confirmação visual · brilho 5 → 0 → 5

O usuário autorizou um nível de teste mais baixo para tornar a diferença visível. A primeira tentativa terminou, antes de escrever, porque o cabeçalho ativo passou a indicar efeito 4 em vez de 16. A sonda foi ajustada para guardar os registros do efeito ativo, mantendo a exigência de slot 0 e brilho inicial 5. O ensaio começou após uma contagem de 6 segundos.

| Etapa | Slot | Cabeçalho do slot 0 | Conferência |
| --- | --- | --- | --- |
| Antes | 0 | `04 05 03 ff 00 ff 00 00` | Brilho 5. SHA-256 do registro: `9108d62fa206307e0cb53bddb0dbf0164470b76ca6907e5e47705869dd6e7761`. |
| Durante | 0 | `04 00 03 ff 00 ff 00 00` | Brilho 0. Apenas o byte 1 mudou nos 126 bytes consultados. SHA-256 do registro: `5a7d1cebdc1b18a17fe18cdacea0283fc369103c791006f2d1775eb4e8f22a27`. |
| Após os 12 s | 0 | `04 05 03 ff 00 ff 00 00` | Brilho 5. Os 126 bytes voltaram a coincidir com o estado original. |

O modo 4, a velocidade 3, a direção `ff`, a flag de cor variável 0 e o RGB bruto `#FF0000` permaneceram iguais, assim como os registros dos slots 1 e 2. Foram executadas duas transações `01 → 06 → 02`, uma para aplicar e outra para restaurar. **Confirmação visual:** o usuário viu a iluminação apagar e voltar. **Persistência da escrita Linux:** pendente de ensaio com desconexão USB enquanto o valor de teste estiver aplicado.

O usuário também relatou que a iluminação lateral, que estava apagada havia algum tempo, voltou a funcionar durante a sessão. Em contrapartida, as luzes de G1–G5 e REC ficaram apagadas. A sequência enviou apenas os ajustes do byte de brilho global. Os registros de iluminação foram restaurados, mas o estado visual desses LEDs não foi documentado em cada etapa. A causa das duas observações permanece indeterminada. A análise estática aponta um índice de cor compartilhado para G1–G5 no configurador, sem associação confirmada para REC. Mapa estático

## Indicadores Caps Lock, Num Lock e Scroll Lock

O usuário relatou que os três indicadores só acendem ao pressionar uma tecla e confirmou que, com Caps Lock ativo, Shift faz o indicador piscar brevemente. No Linux, os três aparecem na interface HID padrão `00` da unidade como `input3::*lock` em `/sys/class/leds`, cada um com faixa binária `0–1`. Os gatilhos ativos no momento foram `kbd-capslock`, `kbd-numlock` e `kbd-scrolllock`. A leitura de `brightness` reflete o estado da saída no kernel. A confirmação de que o LED físico está aceso depende de observação. [Código do kernel Linux](https://github.com/torvalds/linux/blob/master/drivers/input/input-leds.c)

As janelas passivas observaram transições de Caps Lock e Num Lock, inclusive mudanças conjuntas. Scroll Lock permaneceu em 0 nas amostras. As transições do kernel não foram correlacionadas individualmente com cada piscada. Para isolar, comparar o estado lógico da trava, o valor do sysfs e a luz visível no mesmo intervalo. Se o valor do kernel mantiver 1 enquanto o indicador apagar, investigar o envio USB e a resposta do teclado. Se o valor acompanhar a piscada, investigar a origem da mudança no estado do host. A sondagem leu apenas os três valores do sysfs.

## Seleção de efeito, observação e persistência USB

No slot 0, a sonda `efeito_vata.py` executou Spectrum (4) → Sólido (6) → Spectrum (4) escrevendo apenas o byte 0 com `01 → 06 → 02`. Comparou os três registros completos em cada etapa. O usuário observou cor fixa nas teclas e nas laterais em Sólido.

| Etapa | Cabeçalho do slot 0 | Resultado |
| --- | --- | --- |
| Antes | `04 05 03 ff 00 ff 00 00` | Spectrum na enumeração USB `4`. |
| Após aplicar | `06 05 03 ff 00 ff 00 00` | Sólido lido ao concluir a transação. Apenas o byte 0 mudou. |
| Após desconectar e reconectar na mesma porta | `06 05 03 ff 00 ff 00 00` | Nova enumeração USB `5`. O efeito e os 126 bytes coincidiram com o estado de teste antes de qualquer escrita do script na nova enumeração. |
| Após restaurar | `04 05 03 ff 00 ff 00 00` | Spectrum e os 126 bytes originais restaurados. |

Foram duas transações de escrita no total. A persistência está confirmada para **seleção Sólido (6) partindo de Spectrum (4)** em um ciclo. O ensaio não informa em qual ponto da transação o firmware grava o efeito. A resposta conjunta de teclas e laterais comprova que o modo global pode reger ambas. O controle independente das laterais permanece inconclusivo.

## Ajustes de velocidade e cor

A sonda `parametros_vata.py` conferiu o slot 0 e os 126 bytes antes, durante e após cada mudança. Os demais slots permaneceram iguais. O estado final foi o Spectrum inicial `04 05 03 ff 00 ff 00 00`.

| Parâmetro | Sequência nos cabeçalhos | Validação |
| --- | --- | --- |
| Velocidade no Spectrum | `04 05 03 ff 00 ff 00 00` → `04 05 04 ff 00 ff 00 00` → cabeçalho inicial | Leitura confirma incremento 3 → 4 e volta. O ritmo visual e a escala até 25 continuam pendentes. |
| Cor fixa no Sólido | `06 05 03 ff 00 ff 00 00` → `06 05 03 ff 00 00 00 ff` → cabeçalho inicial de Sólido | As teclas mudaram de cor e as laterais mantiveram a cor, segundo o usuário. A transação reproduziu o flag 0 em `+4`, seguido da tripla `+5..+7`. O flag permaneceu em 0. |

A escrita e a restauração foram confirmadas por leitura em ambos. O teste terminou com o efeito 4 original e sem uma nova desconexão. Persistência de velocidade e cor segue pendente. O conjunto de observações distingue seleção do modo global, que alterou a aparência das duas áreas, e alteração da tripla RGB em Sólido, que mudou as teclas.

## Seleção e direção de Corrida das Sombras

A sonda selecionou Corrida das Sombras (12), escreveu `0x00` em `+3`, restaurou `0xff` e voltou a Spectrum. Em cada etapa, o readback confirmou a alteração de somente um byte e preservou os dois slots inativos.

| Etapa | Cabeçalho do slot 0 |
| --- | --- |
| Spectrum inicial | `04 05 03 ff 00 ff 00 00` |
| Corrida das Sombras, direção herdada | `0c 05 03 ff 00 ff 00 00` |
| Direção de teste | `0c 05 03 00 00 ff 00 00` |
| Direção restaurada | `0c 05 03 ff 00 ff 00 00` |
| Spectrum restaurado | `04 05 03 ff 00 ff 00 00` |

O usuário esclareceu que não conseguiu perceber a diferença de direção. O significado visual de cada valor e a persistência de direção continuam em aberto. Os 126 bytes originais foram confirmados ao retornar a Spectrum. O teste não exerceu as outras opções de direção de outros efeitos.

## Cor individual do Esc em Sólido · 2 de dezembro de 2026

O ensaio `esc_vata.py` leu 378 bytes da paleta do slot 0 via `0x10`, em sete blocos de 54 bytes. Partiu de Spectrum (4) e selecionou Sólido (6) com o RGB global já configurado em vermelho `#FF0000`. Em seguida, escreveu somente a tripla RGB do índice 0, offset 0, via `01 → 11 → 02`. O índice corresponde ao Esc no mapa estático do configurador.

| Etapa | Tripla do índice 0 | SHA-256 da paleta de 378 bytes |
| --- | --- | --- |
| Antes | `#000000` | `05e721621125e115941edcfb4411798aee21b37bb4a69c9143b34bc34795ca3f` |
| Durante, por 15 segundos | `#00FFFF` | `c8353917d97772f96afcdbadcf13830f1bd43b0e574c6c8b844761411a520ed3` |
| Após restaurar | `#000000` | `05e721621125e115941edcfb4411798aee21b37bb4a69c9143b34bc34795ca3f` |

Por leitura, todos os bytes fora da tripla permaneceram iguais. O usuário confirmou que o Esc permaneceu vermelho durante o ensaio. Sólido usou a cor global mesmo com o índice 0 alterado na paleta personalizada. Ao final, os 378 bytes da paleta e os 126 bytes dos três registros de iluminação coincidiram com o estado anterior. A permanência do RGB individual após reconectar o USB segue pendente.

## Cor individual do Esc em Customizável · 2 de dezembro de 2026

Em duas rodadas, `esc_vata.py` mudou temporariamente de Spectrum (4) para Customizável (20, `0x14`), com brilho 5. Cada rodada escreveu uma cor por 15 segundos via `01 → 11 → 02`. A comparação dos 378 bytes confirmou que a alteração ficou restrita à tripla do índice 0.

| Cor enviada e lida no Esc | SHA-256 da paleta durante o teste | Observação visual do usuário |
| --- | --- | --- |
| Magenta `#FF00FF` | `8899f013fe2c7bdc0160210077d199964c91ca864acc0b6b5e41fd84ad5e9c82` | Só o Esc ficou magenta. |
| Ciano `#00FFFF` | `c8353917d97772f96afcdbadcf13830f1bd43b0e574c6c8b844761411a520ed3` | O Esc ficou ciano. |

Ao final de cada rodada, a leitura confirmou o retorno a Spectrum e a restauração integral dos 126 bytes dos registros de iluminação e dos 378 bytes da paleta do slot 0, incluindo `#000000` no Esc. O USB permaneceu conectado nas duas rodadas. A persistência da paleta após reconectar segue pendente.
