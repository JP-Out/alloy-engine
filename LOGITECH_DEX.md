# Alloy Engine · Logitech G PRO X SUPERLIGHT 2 DEX

[Protocolo](diagnosticos/logitech-dex/PROTOCOL.md) · [Ensaios](diagnosticos/logitech-dex/RESULTADOS.md) · [Gates](TESTING.md#gates-por-capacidade-física)

## Matriz de bancada · 18/12/2026

C = cabo c0a0 revisão 3703, MPM 37.03.0007, BL2 38.03.0007, onboard, slot 1. R = receptor c54d revisão 1404. Toda leitura de rádio via R ainda está pendente. P/N pendente. Nada liberado para produto. Todos os efeitos físicos e a persistência de alterações estão pendentes. Um erro seguido do valor original mantém o gate em leitura.

| Capacidade | Leitura e domínio | Comando de escrita identificado | Escrita confirmada por leitura | Persistência | Transporte e evidência | Gate | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Identidade e versões | WPID 40b8, modelo 40b8c0a00000 e versões acima | firmware excluído | — | dispositivo | C D01–D03 | leitura validada | P0 |
| Receptor e vínculo | USB presente, vínculo e firmware pendentes | pareamento excluído | — | vínculo pendente | R D01 | investigação | P0 |
| Bateria | 18%, em carga. Escala percentual, demais estados pendentes | — | — | sessão | C D03 | leitura validada | P0 |
| X e Y | 800/800 DPI, 957 valores por eixo | 2202.6 conjunto | não, erro 05 nos dois eixos | sessão ou slot a verificar | C D03–D06 | leitura validada | P0 |
| LOD | código 2, sem unidade física confirmada. 0/1/2 candidatos Solaar | 2202.6 conjunto | não, erro 05 | sessão ou slot a verificar | C D03–D04, D07 | leitura validada | P1 |
| Taxa configurada | 125/250/500/1000 Hz, atual 1000 | 8061.3 | não, erro 02 | sessão ou slot a verificar | C D03–D04, D08 | leitura validada | P0 |
| Taxa efetiva | intervalos em µs pendentes | — | — | sessão | C/R sem medição | investigação | P0 |
| Taxa sem fio | anúncio adicional 2000/4000/8000 Hz via cabo | 8061.3 candidato | pendente | slot 1 indica 8000 Hz | C D04, R pendente | investigação | P0 |
| Modo e slot | onboard 01, slot 1 de 5. Host pendente | excluída | — | após ciclo pendente | C D03–D04 | leitura validada | P2 |
| Perfis | 5 slots, 1 habilitado, 5 níveis por slot | excluída | — | memória formato 7, gravação não testada | C D04 | leitura validada | P2 |
| Botões | 5 registros primários e 5 alternativos por perfil, cliques pendentes | remapeamento excluído | — | slot | C D04 | leitura validada | P2 |
| LED físico e RGB | nenhum controle público identificado | desconhecido | — | desconhecida | C D03 | investigação | P2 |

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

As faixas compartilham os extremos. A independência de escrita dos eixos continua em investigação. Os níveis salvos são um subconjunto do domínio.

## Recorte para o Figma

| Prototipar agora | Depende de validação | Fora |
| --- | --- | --- |
| Nenhuma tela aprovada. Há dados para planejar a apresentação de identidade, carga, DPI, taxa configurada e perfil em leitura | Aprovação do escopo, estados sem fio e offline, controles editáveis, LOD físico, taxa entregue e persistência | Firmware, flash, macros, remapeamento, pareamento e controle de LED sem evidência |
