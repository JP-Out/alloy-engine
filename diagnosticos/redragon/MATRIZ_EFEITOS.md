# Matriz de efeitos · VATA PRO K580RGB-PRO ABNT2

Unidade SONiX `0c45:5004`, revisão USB `1.05`, coleção `ff1c:0092`. Nomes e IDs decimais vêm de `[MODE]` no `Lang0416.ini` do pacote brasileiro. A coluna de controles descreve o que a interface oficial expõe pela análise de seus ramos de seleção. Valores lidos e escritos no hardware aparecem nas colunas de bancada. Procedência · [Protocolo](PROTOCOL.md)

## Domínios

| Parâmetro | Configurador oficial | Confirmado nesta unidade |
| --- | --- | --- |
| Brilho (B) | `+1`, 0–25, degrau bruto 1. A interface usa 26 posições discretas. | Modo 4: 5 → 0 → 5 por Linux, apagamento confirmado. 0, 1 e 5 escritos, relidos e vistos nos 19 efeitos: apagado, fraco e forte. |
| Velocidade (V) | `+2`, 0–25, degrau bruto 1 nos modos com o slider. | 0 e 5 escritos, relidos e vistos: 0 é a mais rápida nos modos 2 a 5 e 7 a 15. Os valores acima de 5 e o tempo por ciclo dos modos além do Spectrum continuam em validação. |
| Direção (D) | `+3`, opções discretas dependentes do efeito. Os handlers de Corrida das Sombras e Vulto do Spectro usam o par `0xff` e `0x00`. | `0x00` e `0xff` escritos, relidos e vistos nos modos 2, 3, 12 e 18 em 24/12/2026. Em 3 e 18, o sentido é o contrário do rótulo do configurador (25/12/2026). |
| Cor global (C) | Tripla RGB em `+5..+7`, representação de 8 bits por canal (0–255). Algumas rotinas escrevem também a flag de cor variável `+4`, normalmente 0/1 no configurador. | Sólido aceitou #FF0000 e #0000FF. Mudança confirmada nas teclas, com as faixas laterais constantes. Vermelho e azul, com flag 0, também foram vistos nos modos 1, 2, 3, 5, 7 a 10 e 13 a 16. |
| Paleta (P) | Quatro posições, 0–3, em `+0x11` no modo 17. Botões de vermelho, amarelo, verde e azul no pacote. | 0 a 3 escritos, relidos e vistos em 25/12/2026, na ordem dos botões. |
| Cor por tecla | Tripla RGB na paleta do modo 20, consultada por `10` e escrita por `11`. | As 106 teclas e a permanência após reconexão foram confirmadas por HID e visualmente (REF-082, 26/12/2026). |
| Lateral (L) | Nenhum controle ou campo de zona independente foi comprovado no fluxo principal deste configurador. | Laterais acompanharam a seleção de Sólido. Mantiveram a cor quando as teclas mudaram de vermelho para azul. Endereçamento separado permanece inconclusivo. |

Os limites de 0–25 vêm dos handlers de brilho e velocidade. Eles definem o domínio do aplicativo e não comprovam que o firmware distingue todos os 26 níveis. A faixa, os incrementos efetivos e a resposta visual devem ser avaliados em um modo por vez. `V`, `D` e `C` em linha de efeito significam controle apresentado ou sustentado pela análise, com as ressalvas anotadas.

## Matriz por efeito

**Lido** significa que o ID apareceu em uma resposta `05` da unidade. **Estático** indica nome e fluxo no pacote oficial. **Ensaio de 24/12/2026** indica seleção e todos os controles da linha escritos, relidos e vistos no teclado ([TESTING.md](../../TESTING.md#resultado-do-catálogo-no-vata-pro-em-24122026-utc)). A escrita física de um parâmetro tem evidência separada da escrita do seletor de efeito.

| ID | Nome oficial | Controles no app | Comportamento e limitações | Leitura | Escrita Linux | Persistência |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | Corredor | B, C | Cor e flag variável no fluxo. O handler de seleção atualiza `+4` junto com o efeito. | Lido | Ensaio de 24/12/2026 | Pendente |
| 2 | A Nuvem | B, V, D, C | Opções discretas de direção. Seleção escreve também `+4`. | Lido | Ensaio de 24/12/2026 | Pendente |
| 3 | Lamina Veloz | B, V, D, C | O grupo de cor difere entre a entrada no painel e a seleção. O handler escreve `+4`. Com flag 0, a cor fixa foi vista. O efeito da flag 1 não foi ensaiado. | Lido | Ensaio de 24/12/2026 | Pendente |
| 4 | Spectrum | B, V | Brilho 0 apagou e 5 restaurou a iluminação. Velocidade 3 → 4 → 3 por HID. | Lido | Brilho, velocidade e seleção na restauração após Sólido. | Brilho 0 ajustado fisicamente sobreviveu à reconexão. Persistência da escrita Linux de brilho e velocidade pendente. |
| 5 | Respiração | B, V, C | Confirmar transição e duração do ciclo. | Lido | Ensaio de 24/12/2026 | Pendente |
| 6 | Sólido | B, C | A troca deixou teclas e laterais em cor fixa. As teclas seguiram a cor global, com as laterais constantes. O Esc permaneceu vermelho enquanto sua tripla na paleta personalizada estava em ciano. | Lido | Seleção e cor fixa confirmadas. | Seleção Linux sobreviveu a um ciclo USB. Persistência da mudança de cor pendente. |
| 7 | Reativo | B, V, C | Confirmar como acionamento e espera alteram a luz. | Lido | Ensaio de 24/12/2026 | Pendente |
| 8 | Ondular | B, V, C | Seleção inclui `+4`. Duração e propagação pendentes. | Lido | Ensaio de 24/12/2026 | Pendente |
| 9 | Reativo (Horizontal) | B, V, C | Seleção inclui `+4`. Movimento horizontal ainda não documentado em bancada. | Lido | Ensaio de 24/12/2026 | Pendente |
| 10 | Florescer Gélido | B, V, C | Forma e tempo do efeito pendentes. | Lido | Ensaio de 24/12/2026 | Pendente |
| 11 | Rainbow | B, V | Sem seletor de cor global no ramo analisado. | Lido | Ensaio de 24/12/2026 | Pendente |
| 12 | Corrida das Sombras | B, V, D | `0xff` → `0x00` → `0xff` confirmado por HID. Sentidos vistos em 24/12/2026, com brilho 0, 1 e 5 e velocidade 0 e 5. | Lido | Seleção, brilho, velocidade e direção confirmados por leitura. | Pendente |
| 13 | Tornado | B, V, C | Forma e direção interna do efeito pendentes. | Lido | Ensaio de 24/12/2026 | Pendente |
| 14 | Recarregar | B, V, C | Forma e tempo do efeito pendentes. | Lido | Ensaio de 24/12/2026 | Pendente |
| 15 | A Matrix | B, V, C | Caso presente no configurador brasileiro. | Lido | Ensaio de 24/12/2026 | Pendente |
| 16 | Passagem Dupla | B, C | Brilho 5 → 4 → 5 conferido por HID. 0, 1 e 5 vistos em 24/12/2026. | Lido | Ensaio de 24/12/2026 | Pendente |
| 17 | Surmount | B, P | Quatro escolhas de paleta em campo dedicado. Sem confirmação de cor RGB livre. | Lido | Ensaio de 24/12/2026 e paleta em 25/12/2026 | Pendente |
| 18 | Vulto do Spectro | B, D | Opções discretas de direção. Sem slider de velocidade no ramo analisado. | Lido | Ensaio de 24/12/2026 | Pendente |
| 20 | Customizável | B e editor personalizado | O Esc exibiu magenta e ciano nas rodadas de edição individual. A paleta e o efeito originais foram restaurados. | Efeito e paleta do slot 0 lidos | Seleção e cor das 106 teclas confirmadas por leitura e observação visual. | Cores mantidas após reconexão (26/12/2026). |

O ID 19 não tem nome em `[MODE]` e salta para a saída do seletor de efeitos sem um caso de configuração. Não oferecer esse ID. Códigos lidos sem rótulo reconhecido devem ser exibidos como desconhecidos e preservados.

A [estratégia de prévia](../../RGB_EFFECT_PREVIEW.md#plano-de-representação-dos-19-efeitos) relaciona cada ID a uma proposta de desenho e às medições que faltam.

## Aplicação, verificação e protótipo

- A interface do fabricante usa `01 → 06 → 02` nos handlers de seleção e de ajustes convencionais. Os valores testados ficaram disponíveis em `05` ao concluir a transação, sem passo separado de gravação no host. A evidência não isola quando o firmware grava. Um botão **Aplicar** no Alloy pode consolidar alterações do usuário em uma transação e evitar escrita a cada movimento do slider.
- Em Figma, associar controles ao ID conhecido, com estados de leitura, edição confirmada e pendência de validação. Os valores enviados pelo hardware devem permanecer visíveis para diagnóstico mesmo se estiverem fora do domínio do seletor. Habilitar brilho testado primeiro. Usar valores especiais de direção e flags de cor conforme o modo, evitando uma enumeração global.
- Exibir o editor de cor por tecla no modo **Customizável**. O mapa de LEDs das 106 teclas foi confirmado no teclado em 26/12/2026 (REF-082). [Resultados de bancada](testes/RESULTADOS.md)
- Manter **zonas laterais** fora dos controles editáveis até identificar um caminho independente sustentado por código ou captura e validá-lo. Responder de forma diferente ao mesmo efeito global pode revelar políticas do firmware sem demonstrar um setter de zona.

## Rótulos de direção no configurador oficial

O configurador mostra **Direção** com dois botões de imagem, que escrevem `0xff` ou `0x00` no campo `+3`. Os nomes abaixo descrevem os ícones e podem servir como rótulos acessíveis no Alloy.

| Modo ou ramo | `0xff` | `0x00` |
| --- | --- | --- |
| Corrida das Sombras (12) | Para cima (`updown.bmp`) | Para baixo (`downdown.bmp`) |
| Vulto do Spectro (18) | Espalhar (`kuosandown.bmp`) | Convergir (`julongdown.bmp`) |
| Ramo padrão dos efeitos com direção | Para a esquerda (`leftdown.bmp`) | Para a direita (`rightdown.bmp`) |

Em Vulto do Spectro, `julong` indica convergência e `kuosan` indica dispersão. Os rótulos seguem os recursos visuais oficiais. A leitura de bancada confirmou ambos os valores em Corrida das Sombras. A trajetória física foi vista nela em 24/12/2026; em Vulto do Spectro e na Lâmina Veloz, em 25/12/2026, com o sentido contrário ao dos ícones: `0xff` converge e vai para a direita. O Alloy usa os rótulos do que se vê no teclado.

Para ampliar a cobertura em bancada, escolher primeiro modos com seletor e restauração documentados. Amostrar limites e degraus adjacentes com mudanças discretas, evitando percorrer todos os valores automaticamente. Para persistência de outros parâmetros, gravar um valor conhecido, desconectar na mesma porta e ler de volta antes de qualquer reaplicação. Capturar a UI oficial se houver dúvida sobre um parâmetro associado ou sobre controle lateral.
