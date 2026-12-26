# Redragon VATA PRO K580RGB-PRO ABNT2 · EVision

Na unidade USB 1.05, o Linux confirmou escrita e restauração de efeito, brilho, velocidade, direção, cor global e cor individual do Esc nos modos ensaiados. A seleção de Sólido sobreviveu a uma desconexão USB e foi restaurada a Spectrum após a leitura. A persistência dos parâmetros individuais segue pendente. A [matriz de efeitos](MATRIZ_EFEITOS.md) registra os controles do configurador e a cobertura de bancada.

- Arquivo oficial, procedência e hashes
- Evidências estáticas com endereços e comparação com código aberto
- [Resultados de bancada e ensaio offline](testes/RESULTADOS.md)
- [Prévia RGB e limites da sincronização](../../RGB_EFFECT_PREVIEW.md#configuração-simulação-e-fase)
- [Plano dos próximos testes de iluminação](testes/PLANO_ILUMINACAO.md)
- [Procedimento de captura complementar](capturas/PROCEDIMENTO.md)

## Unidade e pacote

| Campo | Evidência |
| --- | --- |
| Modelo | Redragon VATA PRO `K580RGB-PRO` óptico com fio, ABNT2. Etiqueta da unidade e pacote oficial específico. |
| USB | SONiX `0c45:5004`, `bcdDevice 0105`, interface 01, HID `ff1c:0092`. O software valida a coleção pelo VID/PID e pelo uso. |
| Relatório | `04`, IN e OUT de 64 bytes contando o ID. O descritor da interface anuncia interrupt IN `0x82`. `hidraw` envia OUT por controle e conserva `usbhid`. |
| SHA-256 do descritor HID da interface 01 | `ea2e204fc946eb7e438460da1c3405768fe9cf83f94cc0592bb6dc6e843b0762` |
| Identificação de versão | `bcdDevice` é a revisão publicada pelo USB. O pacote traz um atualizador `0105`. O ensaio refere-se à unidade e ao descritor acima, cujo firmware interno não foi extraído nem identificado separadamente. |

Os indicadores Caps Lock, Num Lock e Scroll Lock usam a saída HID padrão na interface `00`. O Linux expõe seus estados binários em `/sys/class/leds`. O relato de piscada com tecla comum é observado separadamente do RGB EVision da interface `01`. [Resultados dos indicadores](testes/RESULTADOS.md#indicadores-caps-lock-num-lock-e-scroll-lock)

## Enquadramento

| Byte | Campo |
| --- | --- |
| 0 | Report ID `04` |
| 1–2 | Soma dos bytes 3–63, little-endian. Nas leituras validadas a resposta ecoa a soma do pedido. |
| 3 | Comando |
| 4 | Tamanho dos dados, até 56 bytes |
| 5–6 | Offset little-endian no espaço indicado pelo comando |
| 7 | Zero no pedido. Status na resposta. As leituras locais bem-sucedidas retornaram `00`. O configurador trata `fe` e `ff` como falhas. |
| 8–63 | Dados e preenchimento. O configurador zera a cauda no pedido. |

O primeiro report byte usa índice 0. Espaços de configuração, cores, teclas e macros dependem do comando. O mesmo offset pode significar coisas diferentes em comandos diferentes.

## Operações identificadas

| Comando | Uso no configurador oficial | Validação nesta unidade |
| --- | --- | --- |
| `03` | Lê 44 bytes do bloco de informações. Byte 10 do payload indica o slot ativo. | Leitura física. Slot 0. O bloco local divergiu da assinatura inicial genérica `aa 55` documentada para outra variante. |
| `05` | Lê configuração por offset. | Leitura física dos três registros de 42 bytes nos offsets `00`, `2a` e `54`. |
| `01 → 06 → 02` | Abre transação, grava parâmetro, encerra. O configurador espera 10 ms antes de `02`. | ACK e readback de efeito 4/6/12/20, brilho em 4/16, velocidade em 4, direção em 12 e cor em 6. Persistência confirmada para a seleção de 6 partindo de 4. |
| `04` | Reenvia bloco de informações de 44 bytes para ajustar o slot. | Estática. O fluxo mexe no bloco inteiro e fica fora do teste de brilho. |
| `10` / `11` | Lê/escreve cores personalizadas em `512 × slot + 3 × índice`. O app opera por tripla ou bloco conforme o fluxo. | Leitura dos 378 bytes do slot 0 e escrita de três bytes no índice 0. O Esc exibiu magenta e ciano em Customizável (20). Em Sólido (6), permaneceu na cor global. Em 26/12/2026, as 106 teclas, a escrita em bloco e a permanência após reconexão passaram no teclado (REF-082). |
| `0f` / `08` | Lê/escreve tabela de teclas organizada em registros de três bytes. | Estática. Conteúdo, leitura isolada, rollback e comportamento no hardware pendentes. |
| `09` / `0a` | Lê/escreve dados de macros no configurador. | Estática. Formato e limites do firmware incompletos. |
| Live RGB e zonas independentes | Outras variantes EVision implementam rotinas de tempo real e estruturas de zonas. | A seleção de Sólido deixou teclas e laterais em cor fixa. O ajuste posterior de RGB em Sólido mudou a cor das teclas, com laterais constantes. O comando independente de zona e o caminho de tempo real seguem inconclusivos. |

O fabricante usa registros de iluminação de 42 bytes por slot. Os primeiros oito bytes são efeito, brilho, velocidade, direção, flag de cor variável, R, G e B. Em `06` o brilho fica em `42 × slot + 1` e a velocidade em `42 × slot + 2`. O configurador possui 26 posições de 0 a 25 para ambos. Os valores físicos observados para brilho foram 0, 1, 4 e 5. Ainda é necessário medir se todas as posições produzem alterações distintas por efeito. Direção e flag aceitam representações adicionais, como `0xff`. A tabela de efeitos do pacote identifica os rótulos da UI. Tabelas genéricas com stride 64 ou escalas 0–4 não descrevem esta unidade.

### Vetores confirmados no ensaio de brilho

Cada ensaio preservou o efeito ativo do slot 0 e reduziu o brilho de 5 para 4 ou 0, restaurando 5. Os prefixos abaixo estão em hexadecimal, completados com zeros até 64 bytes. A leitura usou o comprimento de 42 bytes para comparar a configuração completa de cada slot.

| Operação | Prefixo |
| --- | --- |
| Abrir transação | `04 01 00 01 00 00 00 00` |
| Brilho 0 no slot 0 | `04 08 00 06 01 01 00 00 00` |
| Brilho 4 no slot 0 | `04 0c 00 06 01 01 00 00 04` |
| Encerrar transação | `04 02 00 02 00 00 00 00` |
| Brilho 5 no slot 0, na transação de restauração | `04 0d 00 06 01 01 00 00 05` |
| Consultar cabeçalho de oito bytes do slot 0 | `04 0d 00 05 08 00 00 00` |
| Consultar os 42 bytes do slot 0 | `04 2f 00 05 2a 00 00 00` |

### Cor individual

No slot 0, `esc_vata.py` leu a paleta por `10` em sete blocos de 54 bytes e escreveu a tripla RGB do Esc (índice 0, offset 0) em uma transação `01 → 11 → 02`. A leitura dos 378 bytes confirmou a mudança restrita a essa tripla e a restauração integral. O efeito ativo usa o campo `+0` do registro de iluminação, separado da paleta. Em Customizável (20, `0x14`), a observação visual confirmou a cor do Esc após a transação. O ensaio manteve o USB conectado. [Resultados de bancada](testes/RESULTADOS.md#cor-individual-do-esc-em-customizável--2-de-dezembro-de-2026)

A leitura do firmware 0105 indica que `11` grava na flash a cada relatório, sem esperar o `02`, e que o efeito 20 não acende G1 a G5 nem as laterais. O editor deve gravar tudo de uma vez, por pedido do usuário, e reler a paleta antes. Leitura do firmware

## Limites e decisão de produto

- **Aplicação e persistência.** A leitura posterior a `02` confirmou os valores testados sem confirmação ou salvamento adicional no host. O teste Linux de Spectrum → Sólido confirmou retenção do efeito após desconectar e reconectar, antes de reaplicar qualquer valor. A retenção de brilho após o controle físico foi observada em um teste anterior. Falta isolar a retenção de brilho, velocidade, direção e cor escritos via Linux e o papel de `02` na gravação. Tratar as operações como potencialmente persistentes e consolidar ajustes.
- **Escrita com escopo estreito.** Para integrar, restringir por SKU validado, revisão, coleção e fingerprint. Usar um escritor por unidade, evitar enviar a cada pixel de slider, verificar resposta e readback e sinalizar conflito ou desconexão. A prova exige o estado original observado e só restaura automaticamente se o estado atual corresponder ao teste. No ensaio, apenas o byte 1 mudou entre os 126 bytes lidos. Remoção USB ou falha de leitura pode impedir a restauração automática. Efeitos gravados dispensam serviço em segundo plano. RGB ao vivo exigiria um canal volátil comprovado e processo ativo.
- **Design.** Prototipar o seletor de efeitos, brilho, velocidade no Spectrum, cor global das teclas no Sólido, opções de direção em Corrida das Sombras e edição por tecla no modo Customizável. O mapa físico das teclas e a permanência das cores após reconexão estão confirmados (REF-082). Usar a [matriz](MATRIZ_EFEITOS.md) para decidir visibilidade e distinguir a resposta observada das opções oferecidas pelo configurador. Laterais editáveis, troca de slot, macros, animação ao vivo e polling aguardam evidência própria.
- **Captura.** A sequência usada para brilho foi confirmada no Linux sem captura USB. Usar USBPcap/usbmon para investigar outros caminhos quando os campos ou as operações do configurador não estiverem claros.
