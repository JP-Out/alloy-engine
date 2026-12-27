# Plano de validação · iluminação do VATA PRO

Ordem de validação para a unidade USB `0c45:5004` revisão `1.05`, interface 01, coleção `ff1c:0092`. Os valores confirmados e as pendências por modo estão na [matriz de efeitos](../MATRIZ_EFEITOS.md). A ampliação da bancada depende de autorização para novas escritas e de participação do usuário nas etapas visuais ou físicas.

## Roteiro automático

[`efeitos_vata.py`](efeitos_vata.py) executa os itens 1 a 5 em um efeito por vez, relê os três registros depois de cada escrita, faz uma ou duas perguntas por efeito e devolve o estado original ao sair. Começa pela Corrida das Sombras (`--executar corrida`) e segue pelo restante da matriz (`--executar catalogo`), em partes se for preciso. Sem argumentos, confere tudo com um teclado falso. Instruções e critérios em [TESTING.md](../../../TESTING.md#ref-037-e-ref-041--efeitos-do-vata-pro).

[`conferencia_vata.py`](conferencia_vata.py) cobre o que tinha ficado em aberto: a paleta do Surmount, o sentido de Lâmina Veloz e Vulto do Espectro e o ritmo de dois efeitos. Executado em 25/12/2026 (UTC); cada nova execução pede autorização própria. Resultado, partes e contagem no [TESTING.md](../../../TESTING.md#conferência-curta-paleta-sentido-e-ritmo-ref-042).

## Procedimento comum

Antes de cada ensaio, redescobrir e conferir o fingerprint da interface. Fechar outros configuradores, ler o slot ativo e os três registros completos de 42 bytes e registrar a aparência. Identificar o comando, o offset e o valor de origem, bem como os bytes que devem permanecer iguais. Fazer uma alteração e uma restauração por ensaio. Conferir ACK e leitura durante e depois da mudança. Se houver divergência de slot, de equipamento ou de campos fora do previsto, interromper a sequência automática e verificar o estado por leitura para decidir a restauração. Evitar ajustes contínuos e tentativas automáticas de regravação.

Para a confirmação visual, combinar antes o momento do teste e iniciar o intervalo somente depois de o usuário confirmar que está olhando para o teclado. Registrar separadamente **comando identificado**, **escrita confirmada por leitura**, **efeito visual observado** e **persistência após perda de alimentação**.

| Prioridade | Ensaio individual | Critério e condição |
| --- | --- | --- |
| 1 | **Brilho** · `01 → 06 → 02`, offset `42 × slot + 1` | `5 → 4 → 5` confirmado por HID no efeito 16. `5 → 0 → 5` confirmado por HID no efeito 4 e visualmente, com iluminação apagando e voltando. Caracterizar níveis intermediários por efeito quando necessário para a escala do controle. |
| 2 | **Seleção de efeitos** · `06`, campo `+0` do slot | Spectrum (4), Sólido (6) e Corrida das Sombras (12) confirmados por leitura. Para ampliar, escolher efeitos com escrita documentada e separar os que exigem atualizar `+4` junto com o modo. |
| 3 | **Velocidade** · `06`, campo `+2` | Spectrum aceitou 3 → 4 → 3. Usar comparação de tempo por ciclo entre posições representativas para caracterizar sentido e faixa efetiva, com poucas escritas e restauração. |
| 4 | **Direção** · `06`, campo `+3` | Corrida das Sombras aceitou o par `0xff/0x00`. Registrar em vídeo ou observação concentrada a direção de cada valor antes de nomear as opções. |
| 5 | **Cor global** · `06`, campos `+5..+7` | Sólido aceitou vermelho e azul e a mudança apareceu nas teclas. A análise do seletor oficial indica flag de cor fixa em `+4`. Estender por modo quando necessário. |
| 6 | **Persistência após desconexão/reconexão** | A seleção de Sólido persistiu em um ciclo USB. Para ampliar a cobertura, escolher um campo já validado, registrar estado inicial e novo, desconectar a alimentação e reconectar na mesma porta. Ler antes de qualquer reaplicação e restaurar. |
| 7 | **Iluminação individual por tecla** · `10`/`11` | Esc confirmado por leitura e visualmente em Customizável (20). Paleta e efeito originais restaurados. Em 26/12/2026, as 106 teclas, a escrita em bloco e a permanência após reconexão também passaram (REF-082). |
| 8 | **Iluminação lateral** | As laterais responderam à seleção de Sólido e mantiveram a cor quando a tripla RGB das teclas mudou. Procurar ação de zona no configurador oficial ou captura específica do SKU. Só avançar para escrita por zona com endereço e valor original verificados. |

O protocolo deve refletir a classificação de cada ensaio no [registro de resultados](RESULTADOS.md). Macro, remapeamento e escrita de estruturas desconhecidas ficam fora deste plano. Para opções inconclusivas, ver o [procedimento de captura](../capturas/PROCEDIMENTO.md).
