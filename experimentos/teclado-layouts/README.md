# Layouts e formatos de teclado · REF-025

Geometrias do protótipo da prévia de teclado: ABNT2, ANSI e ISO em Full Size, TKL, 75%, 65% e 60%. O aplicativo gera as suas em `crates/alloy-core/src/keyboard.rs`; este diretório é a referência independente usada para conferi-las. O [protótipo no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=858-72005) tem as mesmas teclas, medidas e legendas.

```sh
python3 gerar_geometrias.py             # JSON na estrutura de KeyboardGeometry
python3 gerar_geometrias.py --conferir  # valida os 15 pares
```

`--conferir` verifica IDs únicos, ausência de sobreposição, dimensões e total de teclas, e exige que os 15 pares sejam iguais aos de `src/lib/contracts.ts`.

| Formato | Largura × altura das teclas | ABNT2 | ANSI | ISO |
| --- | --- | --- | --- | --- |
| Full Size | 824 × 220 | 107 | 104 | 105 |
| TKL | 662 × 220 | 89 | 87 | 88 |
| 75% | 572 × 212 | 85 | 84 | 85 |
| 65% | 572 × 176 | 68 | 67 | 68 |
| 60% | 536 × 176 | 63 | 61 | 62 |

Em 22/12/2026, posição e tamanho das teclas dos dez pares ANSI e ISO e do ABNT2 60% foram comparados com os [layouts padrão do QMK](https://github.com/qmk/qmk_firmware/tree/master/layouts/default) (`fullsize`, `tkl`, `75`, `65_*_blocker`, `60`) e coincidiram, descontado o afastamento entre blocos, que segue o do Alloy. O ABNT2 TKL tem o mesmo total de teclas do `LAYOUT_tkl_abnt2` do teclado `mechlovin/infinity875`. O QMK não tem layout padrão ABNT2 de 75% nem de 65%: esses dois usam o corpo ISO com legendas ABNT2.
