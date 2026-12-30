# Animações do Alloy

Catálogo do movimento da interface e regra para o que vier depois. Desenho aprovado pelo usuário em 26/12/2026: [prancha REF-070](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=985-98948). Esta página e a prancha dizem a mesma coisa: ao mudar uma, mude a outra.

## Regra

1. **Função nova já nasce animada.** Card, tela, lista, menu, chave ou janela nova usa o movimento da tabela abaixo, no desenho e no código, sem o usuário precisar pedir.
2. **Primeiro reaproveite.** Os componentes da tabela já trazem o movimento. Um movimento que não está aqui passa pelo Figma e pela aprovação do usuário, e depois entra nesta página.
3. **Respeite a opção "Animações da interface".** Desligada, ou com o movimento reduzido do sistema, nada anima e nenhum temporizador, medida ou cópia existe por causa da animação. O resultado final aparece na hora.
4. **Só `transform` e `opacity`** no que se desloca ou aparece. Cor e contorno podem mudar em 120 ms. Não anime largura, altura, margem, sombra ou desfoque.
5. **Começa por uma ação e termina sozinho.** Nada em laço, exceto o ícone de espera durante uma operação.
6. **Não atrasa ninguém.** O clique, o teclado e o foco valem na hora; nenhuma informação depende só do movimento.

## Durações e curvas

| Nome   | CSS             | Tempo  | Uso                                                 |
| ------ | --------------- | ------ | --------------------------------------------------- |
| Rápida | `--motion-fast` | 120 ms | Cor, contorno, pressionar e saídas                  |
| Padrão | `--motion-base` | 200 ms | Card sob o cursor, chaves, setas e janelas          |
| Ampla  | `--motion-wide` | 320 ms | Cards, telas, grade e lista, marca da barra         |
| Listas | —               | 160 ms | Abertura de lista e menu, entre a rápida e a padrão |

- **Entrada:** `--motion-in`, `cubic-bezier(0.2, 0.8, 0.2, 1)`.
- **Saída:** `cubic-bezier(0.4, 0, 1, 1)`.
- **Cor e opacidade simples:** `linear`.
- **Sequência:** 50 ms entre um item e o seguinte, até 100 ms. A foto do card entra 80 ms depois dele.

## Catálogo

| Quando                               | Movimento                                                                                                    | Tempo e curva                   | O que reaproveitar                                                                    |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------ | ------------------------------- | ------------------------------------------------------------------------------------- |
| Cards aparecem na Home               | Sobem 16 px e aparecem, em sequência; a foto vem depois                                                      | 320 ms, entrada                 | `DeviceCard` dentro de `CardMotion`                                                   |
| Cursor no card                       | Sobe 4 px (2 px na lista), a foto cresce 4% (só na grade) e a sombra aparece                                 | 200 ms, entrada                 | `.device-entry` com `.device-card-action`                                             |
| Card pressionado                     | Encolhe 1,5%                                                                                                 | 120 ms, entrada                 | O mesmo                                                                               |
| Aparelho chega, sai ou muda de ordem | Os outros cards deslizam até o novo lugar; o que chegou sobe                                                 | 320 ms, entrada                 | `CardMotion`, pela propriedade `layout`                                               |
| Grade e lista                        | Fundo, foto e texto de cada card deslizam até o novo lugar                                                   | 320 ms, entrada                 | `CardMotion`, pela propriedade `layout`                                               |
| Abrir um aparelho                    | A tela avança 24 px da direita, de 30% a 100% de opacidade; a barra lateral entra 16 px                      | 320 ms, entrada                 | Automático: `useRouteMotion` no App                                                   |
| Voltar, ou fechar as Configurações   | A tela recua 24 px da esquerda, de 30% a 100%                                                                | 320 ms, entrada                 | Automático: `useRouteMotion` no App                                                   |
| Trocar de tela no aparelho           | Os blocos da tela sobem 16 px em sequência                                                                   | 320 ms, entrada                 | Automático para os filhos diretos da página (`.vata-page`, `.astro-page`, `.eq-page`) |
| Marca da barra lateral               | Desliza até a tela escolhida                                                                                 | 320 ms, entrada                 | `DeviceLayout`; botão novo recebe `mark` quando é a tela atual                        |
| Abrir as Configurações               | A página clareia de 30%; os três primeiros cards sobem; as categorias entram 16 px                           | 200 ms linear e 320 ms, entrada | `SettingsPage`; card novo entra em `card()`                                           |
| Lista de opções e menus              | Abre do canto do botão, de 96% a 100%; some em 120 ms                                                        | 160 ms, entrada; saída          | `Select`, `ItemMenu`, `ContextMenu`, painel de atualização; outros: `.alloy-popover` e `useLeaveRef`         |
| Seta do seletor                      | Gira meia volta                                                                                              | 200 ms, entrada                 | `Select`, `.vata-chevron`                                                             |
| Chave de ligar e desligar            | A bolinha desliza e o fundo muda de cor                                                                      | 200 ms, entrada; cor linear     | `Switch`                                                                              |
| Janela de confirmação                | Surge do centro, de 96% a 100%, e o fundo escurece; some em 120 ms                                           | 200 ms, entrada; saída          | `SettingsDialog`                                                                      |
| Botões                               | Fundo, contorno e texto mudam de cor                                                                         | 120 ms, linear                  | `Button` ou `.alloy-button`                                                           |
| Espera                               | O ícone gira enquanto a operação está em curso                                                               | 1 s por volta, linear           | `.eq-saving`                                                                          |
| Valor lido do aparelho               | O valor que mudou clareia no lugar, de 0 a 100%; o painel não se move                                        | 200 ms, linear                  | `PageMotion`, pela propriedade `waiting`                                              |
| Barra que o aparelho move            | A alça e o preenchimento deslizam juntos até o novo lugar; o número clareia. Arrastada, a barra não anima   | 320 ms, entrada; 200 ms, linear | `BalanceControl`, por `follow`                                                        |
| Aviso entra ou sai acima dos painéis | O aviso clareia e os blocos abaixo deslizam até o novo lugar                                                 | 200 ms linear e 320 ms, entrada | `PageMotion`, pela propriedade `notices`                                              |
| Aviso de leitura                     | Roda e texto clareiam no topo, sem empurrar nada: na hora ao recarregar, depois de 0,4 s nas outras leituras | 200 ms, linear                  | `WaitNotice`; pedido do usuário: `signalReload()`                                     |
| Prévia do teclado                    | As cores passam de uma à outra; a tecla pressionada esmaece                                                  | 300, 200 e 600 ms, linear       | `VataPreview`; segue também **Animações da prévia RGB**                               |
| Dicas ao passar o cursor             | Sem animação, por decisão do usuário                                                                         | —                               | `data-tooltip`                                                                        |

### Leitura e recarga (REF-086)

Desenho aprovado pelo usuário em 27/12/2026: [prancha REF-086](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=991-140013). Vale também com as animações desligadas, sem o movimento:

- **Nada pula.** O painel já nasce no tamanho final, com "—", e não diz "Indisponível" enquanto espera. Na releitura, os últimos valores continuam à vista, com os controles travados até a resposta. No VATA, a forma vem do último efeito lido, guardado entre aberturas; sem ele, a espera mostra só efeito e brilho, e o resto entra depois (REF-093).
- **Recarga pedida** (F5, **Recarregar**, **Ler memória**, **Ler novamente**, e **Buscar dispositivos** no aviso de falha da Home): a roda e o texto aparecem na hora e ficam ao menos 0,6 s, para mostrar que a recarga aconteceu.
- **Leitura automática** (abrir uma tela, voltar à janela): o aviso só aparece se passar de 0,4 s. Esse tempo decide o que aparece, não como se move, por isso existe com a opção desligada.

A rolagem até uma categoria das Configurações também é suave, e imediata com a opção desligada.

## Como fazer no código

- **O que depende só de estado** (cursor, aberto, ligado) fica em [`src/styles/motion.css`](../src/styles/motion.css), dentro do bloco `:root[data-motion="on"]`. Fora dele, a animação escaparia da opção.
- **O que mede posição ou acompanha uma troca** usa [`src/lib/motion.ts`](../src/lib/motion.ts), que não faz nada com a opção desligada ou a janela escondida:

  | Função                | Uso                                                                   |
  | --------------------- | --------------------------------------------------------------------- |
  | `rise(elementos)`     | Blocos que aparecem em sequência                                      |
  | `slide(elemento, px)` | Entrada lateral: positivo avança, negativo recua                      |
  | `soften(elemento)`    | Página que clareia                                                    |
  | `appear(elementos)`   | Valor ou aviso que clareia no lugar                                   |
  | `glide(elemento, px)` | Marca que desliza na vertical                                         |
  | `follow(alça, …)`     | Barra que muda sem ninguém arrastar                                   |
  | `useLeaveRef(ref)`    | Saída de lista ou menu: uma cópia inerte some, o original sai na hora |
  | `leave(elemento)`     | A mesma saída, chamada antes de fechar um `<dialog>`                  |
  | `stopMotion()`        | Leva ao fim o que ainda se move, antes de medir uma posição           |

- Chame essas funções num `useLayoutEffect`, para o primeiro quadro já sair na posição inicial.
- Não use `element.animate`, `animate-*` ou `transition-*` do Tailwind nos componentes. `tests/motion.test.mjs` recusa.
- Um temporizador que só existe por causa de uma animação verifica `data-motion` e não é criado com ela desligada, como em `usePressedKeys`.

## Conferir antes de entregar

1. Os dois temas, com a opção ligada e desligada.
2. `tests/motion.test.mjs` e `tests/dom/motion.test.mjs`; movimento novo ganha um caso no segundo.
3. WebKitGTK real, com a [medição de CPU](../TESTING.md#ref-070--animações-da-interface): desligada, o gasto não passa do que era sem a animação; parada, a interface não gasta.
