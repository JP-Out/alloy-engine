# Alloy Engine · Logitech G PRO X SUPERLIGHT 2 DEX

[Protocolo](diagnosticos/logitech-dex/PROTOCOL.md) · [Ensaios](diagnosticos/logitech-dex/RESULTADOS.md) · [Gates](TESTING.md#gates-por-capacidade-física)

## Matriz de bancada · 18/12/2026

C = cabo c0a0 revisão 3703, MPM 37.03.0007, BL2 38.03.0007, onboard, slot 1. R = receptor c54d revisão 1404. R com firmware 07.02.B0011, slot de enlace 1. Mesmo DEX em ambos. P/N pendente. Nada liberado para produto. Escrita reversível indica retorno positivo, dupla leitura e restauração confirmada. Efeitos físicos de sensor e persistência de ajustes continuam pendentes. Um erro seguido do valor original mantém o gate em leitura.

| Capacidade | Leitura e domínio | Comando de escrita identificado | Escrita confirmada por leitura | Persistência | Transporte e evidência | Gate | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Identidade e versões | WPID 40b8, modelo 40b8c0a00000 e versões acima | firmware excluído | — | dispositivo | C D01–D03, R D10 | leitura validada | P0 |
| Receptor e vínculo | Slot 1 WPID 40b8, firmware 07.02.B0011, bootloader 02.11 | pareamento excluído | — | vínculo legível com mouse desligado | R D09 | leitura validada | P0 |
| Bateria | 18% em carga por C e 50% em descarga por R | — | — | sessão | C D03, R D10 | leitura validada | P0 |
| X e Y onboard | 800/800 DPI, 957 valores por eixo | 2202.6 conjunto | não, erro 05 nos dois eixos | sessão ou slot a verificar | C D03–D06, R D10–D12 | leitura validada | P0 |
| LOD onboard | código 2, sem unidade física confirmada. 0/1/2 candidatos Solaar | 2202.6 conjunto | não, erro 05 | sessão ou slot a verificar | C D03–D04, D07, R D10/D13 | leitura validada | P1 |
| Taxa onboard por cabo | 125/250/500/1000 Hz, atual 1000 | 8061.3 | não, erro 02 | sessão ou slot a verificar | C D03–D04, D08 | leitura validada | P0 |
| Movimento no kernel | mediana 125 µs, média 4.707 quadros/s em 5 s com 8.000 Hz configurados | — | — | sessão | R D22, cabo pendente | leitura validada | P0 |
| Taxa onboard por rádio | 125/250/500/1000/2000/4000/8000 Hz, atual 8000 | 8061.3 | não, erro 02 | slot 1 indica 8000 Hz | R D10/D14 | leitura validada | P0 |
| Modo temporário | 01 onboard e 02 host | 8100.1 | sim, ida e volta | sessão, ciclo pendente | R D15/D20 | escrita reversível validada | P0 |
| X e Y em host | mesmos domínios, eixo independente no passo testado | 2202.6 | sim, 800 → 805 → 800 DPI em cada eixo | sessão, persistência pendente | R D16–D17 | escrita reversível validada | P0 |
| LOD em host | códigos 1 e 2, 0 pendente | 2202.6 | sim, 2 → 1 → 2 | sessão, persistência pendente | R D18 | escrita reversível validada | P1 |
| Taxa em host | opções do rádio | 8061.3 | sim, 8000 → 4000 → 8000 Hz | sessão, persistência pendente | R D19 | escrita reversível validada | P0 |
| Slot ativo | 1 de 5 | seleção excluída | — | slot 1 após troca e após ciclo isolado | C D03–D04, R D10/D23 | leitura validada | P2 |
| Perfis | 5 slots, 1 habilitado, 5 níveis por slot | excluída | — | memória formato 7, gravação não testada | C D04, R D10 | leitura validada | P2 |
| Botões | 5 registros primários e 5 alternativos por perfil, cliques pendentes | remapeamento excluído | — | slot | C D04, R D10 | leitura validada | P2 |
| LED físico e RGB | nenhum controle público identificado | desconhecido | — | desconhecida | C D03, R D10 | investigação | P2 |

Em D23, após desligar e religar sem trocar o receptor, voltaram os valores onboard de referência (slot 1, 800/800 DPI, LOD 2, 8000 Hz). Os ajustes host já estavam restaurados. A persistência de alterações continua pendente.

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

As faixas compartilham os extremos. A medição de movimento não comprova 8.000 Hz sustentados. A independência foi confirmada por leitura no rádio em host. Os níveis salvos são um subconjunto do domínio.

## Recorte para o Figma

| Prototipar agora | Depende de validação | Fora |
| --- | --- | --- |
| Nenhuma tela aprovada. Há dados para planejar a apresentação de identidade, carga, DPI, taxa configurada e perfil em leitura | Aprovação do escopo e da troca explícita de modo, ajustes host, estados offline, LOD físico, taxa entregue e persistência | Firmware, flash, macros, remapeamento, pareamento e controle de LED sem evidência |
