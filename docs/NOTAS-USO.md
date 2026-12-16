# Alloy Engine — Notas de uso e refinamento

Registro de observações durante o uso do Alloy Engine. As mudanças abaixo são propostas para a futura etapa de refinamento, não instruções de implementação imediata. Cada item deve ser revisado e validado antes de ser considerado concluído.

## Organização e fluxo de trabalho

O documento é único e organizado pelo tipo principal de trabalho, não pela tela afetada. Cada referência mantém seu identificador permanente, mesmo quando muda de categoria. O campo Área identifica onde a alteração se aplica; a categoria original detalha sua natureza.

- **Interface e consistência visual:** corrigir ou alinhar a implementação com o design existente.
- **Lógica e comportamento funcional:** corrigir regras, interações, estados e funcionamento dos componentes.
- **Prototipação e Design System (Figma):** definir ou revisar o design antes de implementar.

Quando uma referência envolve mais de um tipo de trabalho, mantê-la na categoria principal e explicitar as fases e dependências na própria entrada, sem duplicar identificadores. Não implementar itens dependentes de prototipação antes da aprovação visual. Preservar as funções existentes, a acessibilidade e as especificações de hardware. Evitar textos explicativos sobre o funcionamento interno da interface (tooltips e notas do tipo "como isso funciona"): manter apenas mensagens curtas que informem um fato ou um estado úteis ao usuário. Manter tudo padronizado: usar somente as cores, os tamanhos e os espaçamentos já definidos no Design System (quadro Foundations do Figma: https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65), sem inventar valores novos; se faltar um valor, defini-lo primeiro no Figma a partir dos tokens existentes. Durante o refinamento, revisar a situação atual de cada item, executar as mudanças aplicáveis, validar os critérios de aceite e atualizar o status. Não iniciar alterações apenas pelo registro de uma nova observação.

**Resumo:** 35 referências pendentes — 9 de interface, 15 de lógica e 11 de prototipação.

## Ordem de execução

Plano para executar as referências em ondas. Cada onda pode ser pedida de uma vez ("execute a Onda 1"); dentro dela, seguir a ordem da tabela. O detalhe de cada item está na própria referência, que é a fonte de verdade: este plano só define a sequência e os pontos de parada. Uma referência com mais de uma fase (protótipo, investigação, implementação) aparece em mais de uma onda; cada onda executa só a fase indicada.

**Como executar cada referência:**

1. Ler o AGENTS.md e a entrada da referência (incluindo as referências citadas na coluna "Depende de").
2. Conferir a situação atual no código: se o problema já não existir, registrar isso e seguir para a próxima.
3. Implementar o comportamento desejado, respeitando as diretrizes da entrada e os tokens do Foundations.
4. Validar os critérios de aceite, nos dois temas e nos dois idiomas quando aplicável.
5. Atualizar o Status da entrada com a fase alcançada, uma linha do que foi feito e a data; manter os commits separados por referência. Fases possíveis: prototipação (protótipo aprovado), investigação (concluída, com resultado), implementação (implementada), revisão (quando houver alterações de código) e validação (critérios de aceite verificados).
6. Quando houver alterações de código, após a implementação e os testes, registrar "Implementada — aguardando revisão DuoForge" e criar o commit correspondente, sem misturar outras referências. Na mesma sessão do Claude Code, o usuário pode executar `/codex-review` para iniciar a revisão independente pelo Codex. Tratar os achados conforme o fluxo e o orçamento do DuoForge, executar novamente os testes aplicáveis, registrar correções em commits da mesma referência e solicitar nova revisão quando cabível. Em caso de falha, limite atingido com pendências obrigatórias ou revisão ainda não executada, manter o status pendente, indicando o impedimento e o próximo passo; não reiniciar o orçamento para contornar limites.
7. Uma referência passa a "Concluída" e sai da contagem de pendências do Resumo no merge do seu PR, feito pelo usuário. Antes de pedir o merge, satisfazer todas as fases e todos os critérios de aceite aplicáveis, incluindo a revisão DuoForge da implementação final quando houver alterações de código; se a revisão terminar sem aprovação (limite ou dispensa pelo usuário), registrar o motivo no item. Quando o usuário autorizar o merge, incluir no próprio PR o commit documental com o status "Concluída" e o Resumo atualizado, para que a `main` receba a conclusão junto com o merge. Registrar no próprio item o resultado da revisão, o commit revisado, a data e eventuais pendências de validação manual. A revisão não substitui os testes, a aprovação visual ou a autorização de hardware, nem autoriza merge. Registrar o status final em commit documental, sem alterar o código aprovado. Ao retomar em outra sessão, consultar o Status, o histórico Git e os registros de revisão disponíveis antes de reimplementar ou solicitar outra revisão; continuar da fase pendente, sem repetir trabalho já validado.

**Pontos de parada obrigatórios:** parar e pedir ao usuário (a) a aprovação de todo protótipo no Figma antes de implementá-lo; (b) a autorização antes de qualquer teste ou gravação no dispositivo físico, seguindo DEVICE_CAPABILITIES.md e TESTING.md; (c) uma decisão quando a entrada tiver um ponto de decisão em aberto ou faltar um valor no Foundations. Nesses casos, terminar o restante da onda e listar no relatório final o que ficou aguardando.

### Onda 1 — Ajustes isolados (sem Figma novo e sem dispositivo físico)

Exceção: a REF-038 exige atualizar o Figma e a especificação e obter aprovação antes de remover os textos; só saem os textos citados pelo usuário, e os demais permanecem até a decisão correspondente.

| Ordem | REF | O que é | Depende de |
|---|---|---|---|
| 1 | REF-004 | Esc volta à Home | — |
| 2 | REF-008 | Esc não ativa o destaque de foco | REF-004 |
| 3 | REF-010 | Botões laterais do mouse navegam no histórico | REF-004 |
| 4 | REF-011 | Recarregar sem voltar à Home | — |
| 5 | REF-003 | Ícone azul em botão selecionado e destaque da lista aberta | — |
| 6 | REF-030 | Hover dos botões de confirmação dos diálogos | — |
| 7 | REF-005 | Menus suspensos no padrão do Noise Gate | — |
| 8 | REF-006, REF-007 | Barra de rolagem e seção ativa das Configurações | — |
| 9 | REF-001 | Remover tooltip redundante dos cartões | — |
| 10 | REF-038 | Remover o tooltip e os textos citados pelo usuário na iluminação | Atualizar o Figma e o DEVICE_UI_SPEC.md e obter aprovação antes de implementar |
| 11 | REF-033 | Remover "Gen 4 · PC/Xbox" do cabeçalho | — |
| 12 | REF-027 | Ícone USB igual ao do Figma | — |
| 13 | REF-028, REF-029 | Tamanho do Desfazer/Restaurar e Desfazer some após Restaurar | REF-028 antes da REF-029 |
| 14 | REF-031, REF-032 | Nome "Cópia de" e espaçamento do check do preset | — |
| 15 | REF-022 | Painéis do teclado lado a lado | — |
| 16 | REF-024 | Camada cinza no periférico desconectado | — |
| 17 | REF-021 | Ícone da bandeja um pouco menor | — |

### Onda 2 — Protótipos no Figma (parar para aprovação)

Prototipar com os componentes e tokens do Foundations, nos dois temas, e entregar todos juntos para aprovação. Nada desta onda é implementado antes do aceite do usuário.

| Ordem | REF | O que prototipar | Destrava |
|---|---|---|---|
| 1 | REF-035, REF-036 | Cabeçalho global (nome pequeno e azul + título da visão) em todas as visões | Implementação na Onda 4, após a REF-034 |
| 2 | REF-009 | Menu de contexto próprio | REF-013, REF-019 |
| 3 | REF-013, REF-017 | Ações dos slots em menu de contexto e inspeção de memória simplificada | — |
| 4 | REF-002 | Tooltip padrão do Alloy Engine | — |
| 5 | REF-014 | Ícone de Importar preset | — |
| 6 | REF-015 | Controle de medição do microfone | — |
| 7 | REF-026 | Notificações do sistema | — |
| 8 | REF-040 | Controle deslizante em escala percentual | — |
| 9 | REF-043 | Tecla pressionada na prévia e opção nas Preferências | — |
| 10 | REF-042 | Prévia animada (só o comportamento visual; a implementação fica na Onda 5) | — |

### Onda 3 — Investigações

**3a. Só software (sem dispositivo físico):**

| Ordem | REF | O que investigar | Destrava |
|---|---|---|---|
| 1 | REF-020 | Edição do nome dos periféricos e seletores travados do teclado | REF-034 (Onda 4) |
| 2 | REF-044 | Textos fixos vs. dados lidos nas telas de Identificação e Preferências | correções na Onda 4 |
| 3 | REF-023 | Opção "Sempre exibir" da decoração da janela | — |
| 4 | REF-025 | Quais layouts e formatos de teclado oferecer | implementação na Onda 5 |
| 5 | REF-045 | Imagem do teclado ausente em uma sessão | — |

**3b. Com dispositivo físico (parar para autorização antes de cada teste ou gravação):**

| Ordem | REF | O que investigar | Destrava |
|---|---|---|---|
| 1 | REF-012 | Carregar as memórias do headset ao abrir o equalizador | REF-016 |
| 2 | REF-016 | Conflito de memória ao ativar slots | — |
| 3 | REF-018 | Balanço Game/Chat | — |
| 4 | REF-039 | Brilho mínimo 1 e apagar pelo interruptor | REF-040 |
| 5 | REF-037 | Corrida das Sombras: estado desconhecido e controles bloqueados | REF-041 |

### Onda 4 — Implementar o que foi aprovado e investigado

| Ordem | REF | O que é | Depende de |
|---|---|---|---|
| 1 | REF-034 | Fonte compartilhada do nome de exibição dinâmico (definir e implementar) | REF-020 (Onda 3a) |
| 2 | REF-035, REF-036 | Cabeçalhos globais, consumindo o nome da REF-034 | REF-034, aprovação da Onda 2 |
| 3 | REF-044 | Corrigir os textos fixos encontrados | Onda 3a |
| 4 | REF-009, REF-019 | Menu de contexto e bloqueio do menu do navegador sobre imagens | Onda 2 |
| 5 | REF-013, REF-017 | Slots e inspeção de memória | REF-009 |
| 6 | REF-002, REF-014, REF-015 | Tooltip, ícone de importar e microfone | Onda 2 |
| 7 | REF-026 | Notificações do sistema | Onda 2 |
| 8 | REF-040 | Controle deslizante percentual | Onda 2, REF-039 |

### Onda 5 — Funcionalidades futuras (graduais)

| Ordem | REF | O que é | Depende de |
|---|---|---|---|
| 1 | REF-041 | Novos efeitos de iluminação, um efeito validado por vez | REF-037, bancada |
| 2 | REF-042 | Prévia animada, efeito por efeito | REF-041, Onda 2 |
| 3 | REF-043 | Tecla pressionada acende e esmaece na prévia | Onda 2 |
| 4 | REF-025 | Novos layouts e formatos de teclado | Onda 3a |

## Interface e consistência visual

Ajustes de aparência, layout e padronização de componentes com referência visual existente. Podem seguir para implementação após revisão da especificação vigente.

### REF-001 — Remover tooltips redundantes dos cartões de dispositivos

- **Data:** 11/12/2026
- **Status:** Concluída (16/12/2026, merge do PR #39). O usuário testou no WebKitGTK pelo `npm run preview` e autorizou o merge em 16/12/2026; a imagem do teclado que faltou numa das aberturas não tem relação com esta REF e foi registrada como REF-045. Revisão DuoForge 1/5 aprovou `fc64a63` sem achados (obrigatórias 0/2). Causa: o botão do cartão (`src/features/home/device-card.tsx`) recebia `title={device.displayName}`, que o WebKitGTK mostra como tooltip nativo; o atributo foi removido. O nome acessível continua vindo do título visível (`aria-labelledby`), a descrição do estado (`aria-describedby`), o hover, o foco, o arraste e o atalho de reordenação ficam como estavam, e os tooltips dos controles só com ícone da Home (Buscar dispositivos, Mostrar grade, Mostrar lista) permanecem. O nome não trunca (`overflow-wrap: anywhere` quebra a linha), então não há texto escondido que justifique outro tooltip. Teste: `tests/dom/home-card.test.mjs` (grade e lista, headset e teclado; falha com o atributo de volta) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado em 1024×768, nos dois temas: cartões sem `title` e com o fundo de hover.
- **Área:** Home
- **Categoria:** Interface e usabilidade
- **Comportamento atual:** Ao manter o cursor sobre o cartão de um dispositivo na Home, surge um tooltip com o nome do dispositivo, embora esse nome já esteja visível no título do cartão. O comportamento foi observado nos cartões do headset e do teclado.
- **Comportamento desejado:** Remover o tooltip redundante com o nome do dispositivo nos cartões da Home.
- **Justificativa:** A informação duplicada é desnecessária e gera distração durante a navegação.
- **Critérios de aceite:** Manter o cursor sobre os cartões não deve exibir o tooltip redundante. Preservar o nome visível, os estados visuais de hover, os nomes acessíveis e os tooltips úteis de controles específicos. Caso o nome esteja truncado, avaliar separadamente a necessidade de disponibilizar o nome completo.
- **Evidência:** Observação direta durante o uso; captura de tela não disponível.

### REF-003 — Padronizar a cor dos ícones em botões selecionados

- **Data:** 11/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #35). Validação manual no WebKitGTK aprovada pelo usuário em 15/12/2026, nos dois temas. Revisão 1/5 aprovou `7b37297` sem achados (obrigatórias 0/2). Revisão 2/5 (`589fdd5`, obrigatórias 1/2) pediu reverter a ampliação por estar fora do escopo escrito da entrada; o usuário decidiu manter o código e formalizar a ampliação em Abrangência, Comportamento desejado e Critérios de aceite desta entrada. Revisão 3/5 (`037613c`) parou no limite (obrigatórias 2/2) sem aprovação, repetindo o mesmo item: julga pela descrição da tarefa registrada na primeira revisão, que reservava a lista aberta à REF-005; não apontou defeito técnico. O usuário dispensou a revisão da ampliação e manteve o código (15/12/2026). Depois, o usuário incluiu nesta REF: o gatilho de lista aberta (`data-state="open"`: Noise Gate, seletor de efeito da VATA, menu de opções do preset) passa a ter ícones e texto em `--alloy-accent` enquanto aberto, sem depender do hover; e a opção escolhida das listas (`aria-selected`, como o Noise Gate) também tem o texto azul, não só o ícone. A navegação (barra lateral, categorias) mantém o texto normal. Também a pedido do usuário, a opção escolhida do seletor de efeito da VATA passou de `--astro-value` para `--alloy-accent`, igual à do Noise Gate (no tema escuro eram tons diferentes). Causa: a cor de destaque do botão selecionado (`--alloy-accent`) só existia na regra de hover do `.alloy-button`; sem o cursor, o ícone herdava a cor do texto, e nas categorias das Configurações ele ficava sempre `--alloy-muted`. Uma regra global em `src/styles/alloy.css` pinta o ícone (`svg`) com `--alloy-accent` nos estados de seleção persistente `aria-pressed`, `aria-current` (`page` e `location`) e `aria-selected`, independente do hover, preservando fundo, borda, foco e desabilitado. Alcança a barra lateral dos periféricos, o botão Configurações do cabeçalho enquanto aberto, a alternância grade/lista da Home, as categorias das Configurações e as opções do Noise Gate (ícone do modo e marca). Fora do escopo por decisão: os rádios `aria-checked` da VATA (direção e paleta) e as linhas de preset, que já colorem ícone e texto juntos com `--astro-value`; e as ações momentâneas, sem seleção. Regra registrada em DESIGN_SYSTEM.md (Estados interativos). Testes: `tests/dom/selection.test.mjs` (regra sem hover; Home, barra lateral, cabeçalho e categorias acompanham a troca; Noise Gate com gatilho aberto sem destaque) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado, nos dois temas em 1024×768: ícones selecionados em `#1196ff` (escuro) e `#006bb8` (claro) com o cursor fora, demais inalterados.
- **Área:** Toda a interface / botões selecionáveis
- **Categoria:** Interface e Design System
- **Abrangência:** Toda a interface do Alloy Engine, incluindo barras laterais globais e contextuais dos periféricos, botões de navegação, botões de submenus (submenu buttons), botões de configurações e quaisquer outros botões que combinem ícone e texto e possuam estado selecionado ou ativo persistente. Por ampliação aprovada pelo usuário em 15/12/2026, inclui também os gatilhos de listas e menus suspensos enquanto abertos (Noise Gate, seletor de efeito da VATA, menu de opções do preset) e as opções escolhidas dentro dessas listas.
- **Comportamento atual:** Um botão selecionado apresenta fundo e borda azuis (ou tonalidades de destaque), mas seu ícone permanece branco no tema escuro quando o cursor está fora dele. O ícone só adquire a cor azul ao passar o cursor sobre o botão.
- **Comportamento desejado:** O ícone deve manter a cor de destaque azul durante todo o período em que o botão estiver selecionado, independentemente da posição do cursor. Preservar o fundo e a borda do estado selecionado. Ao deixar de estar selecionado, o botão deve retornar ao estilo normal correspondente ao tema. Ampliação (decisão do usuário, 15/12/2026): o gatilho de uma lista aberta exibe ícones e texto na cor de destaque enquanto a lista estiver aberta, com ou sem o cursor, e volta ao normal ao fechar; a opção escolhida dentro da lista exibe ícone, texto e marca na cor de destaque; listas equivalentes usam o mesmo tom de destaque (`--alloy-accent`), de modo que o item escolhido do seletor de efeito da VATA e o do Noise Gate tenham a mesma cor nos dois temas. Nos itens de navegação (barra lateral, categorias), apenas o ícone muda de cor.
- **Diretrizes de implementação:** Revisar os estilos e componentes compartilhados para separar os estados normal, hover, selecionado, foco e desabilitado. Aplicar a mudança globalmente aos botões que possuem seleção persistente, incluindo explicitamente os botões de submenus e todos os botões com ícone e texto, não apenas os das barras laterais ou o botão de Áudio mostrado nas capturas. Utilizar os tokens do Design System e garantir contraste nos temas claro e escuro. Não atribuir um estado selecionado permanente a botões de ação momentânea.
- **Critérios de aceite:**
  - O ícone de um botão selecionado permanece azul mesmo após afastar o cursor.
  - Passar o cursor sobre um botão selecionado não é condição para que seu ícone fique azul.
  - Ao selecionar outro item de navegação, a cor de destaque acompanha o novo item e o anterior retorna ao estado normal.
  - O comportamento é consistente em todos os componentes com estado selecionado persistente, incluindo botões de submenus e demais botões com ícone e texto, nos dois temas, preservando os indicadores de foco e os estados desabilitados.
  - Com uma lista aberta (Noise Gate, seletor de efeito da VATA, menu de opções do preset), o gatilho exibe ícones e texto na cor de destaque sem depender do cursor e volta ao normal ao fechar.
  - A opção escolhida dentro de uma lista exibe ícone, texto e marca na cor de destaque, com o mesmo tom no Noise Gate e no seletor de efeito da VATA, nos dois temas.
- **Justificativa:** Tornar o estado selecionado visualmente inequívoco, independentemente do hover, e manter a consistência de toda a interface.
- **Evidência:** Duas capturas fornecidas durante o uso: `image(20261212-024320).png` mostra o resultado desejado (ícone de headset azul, borda azul e fundo escuro azulado); `image(20261212-024323).png` mostra o comportamento atual sem hover (ícone de headset branco, apesar da borda azul e do fundo escuro azulado). As capturas são anexos separados; a descrição acima permite compreender o problema sem elas.

### REF-005 — Padronizar os menus suspensos com o Design System

- **Data:** 11/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #37). Validação manual no WebKitGTK aprovada pelo usuário e revisão DuoForge 2/5 aprovada. Causa: as Configurações, as preferências do ASTRO e da VATA, o diálogo de importação e a memória do equalizador usavam `<select>` nativo, desenhado pelo GTK no WebKitGTK; o WebKit exibe o contorno de `:focus-visible` nesse controle ao clique. Foi extraído do Noise Gate o componente compartilhado `Select` (`src/components/ui/select.tsx`, Radix Popover com `role="listbox"`), e o Noise Gate passou a usá-lo. Ele substitui os oito `<select>` restantes: o `Choice` das Configurações (idioma, fechamento, tema, visualização, controles de janela, ordem, layout, formato, taxa da prévia, intervalo de registros) e das preferências do ASTRO e da VATA, os limiares de bateria (global e individual), a associação na importação (com as opções já usadas desabilitadas) e os seletores Inspecionar e Slot de destino do equalizador (estes ainda serão revistos pelas REF-013 e REF-017). Comportamento: o foco vai à opção escolhida ao abrir e volta ao gatilho ao fechar, sem contorno quando a interação foi pelo ponteiro (a guarda da REF-008 cobre Esc); setas, Home e End percorrem as opções e pulam as desabilitadas; Enter ou Espaço escolhem; Esc, Tab e clique externo fecham; as setas abrem a lista a partir do gatilho; num `<dialog>` modal, a lista abre dentro dele; a altura é limitada ao espaço disponível, com rolagem interna, e a lista vira para cima quando falta espaço. O nome acessível combina o rótulo visível e o valor atual. Escolher o valor atual não grava de novo nas Configurações (como o seletor nativo); o Noise Gate mantém o reenvio que já fazia. Medidas do `SelectControl` do Design System (40 px, mínimo de 96 px, valor 14/20, chevron de 18 px; o Noise Gate usava chevron de 14 px). Estados aberto e escolhido reutilizam as regras da REF-003. O seletor de efeito da VATA, já personalizado e com o mesmo padrão visual, ficou como estava (catálogo extenso com gatilho de 48 px, previsto no Design System). Regra de reutilização registrada em DESIGN_SYSTEM.md. O Figma não foi consultado: a entrada e o Design System já definem a referência (o Noise Gate e o `SelectControl`). Testes: `tests/dom/select.test.mjs` e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado, nos dois temas, em 1024×768 e 560×420 (lista limitada à janela, com rolagem). Revisão local `/code-review` (15/12/2026, sobre `853e58a`) apontou dois itens, corrigidos: clicar no rótulo da linha abria a lista (e, com ela aberta, fechava e reabria), e agora só foca o gatilho, como no seletor nativo; e, num diálogo, o Esc que fecha a lista poderia também fechar o diálogo, e agora o `SettingsDialog` ignora o `cancel` de um Esc já consumido por uma camada interna. Testes acrescentados em `tests/dom/select.test.mjs`. Revisão DuoForge 1/5 (`572d21d`, obrigatórias 1/2) pediu: (1) devolver `<label for>` a "Associar ao dispositivo", "Inspecionar" e "Slot de destino", que tinham virado texto sem associação e deixaram de focar o seletor ao clique, corrigido; (2) a validação no WebKitGTK real, que depende do usuário. Validação manual no WebKitGTK real (`npm run preview`, simulação) aprovada pelo usuário em 15/12/2026, nos dois temas: aparência igual à do Noise Gate, mouse sem contorno de foco (inclusive com Esc), clique no rótulo só foca, teclado com foco visível, janela pequena sem cortes, diálogo de importação (lista dentro do diálogo, opções usadas esmaecidas, Esc fecha só a lista), ASTRO e VATA. Revisão DuoForge 2/5 aprovou `fbf019f` (obrigatórias 1/2), sem achados.
- **Área:** Seletores e menus suspensos
- **Categoria:** Interface, usabilidade e Design System
- **Abrangência:** Todos os seletores e menus suspensos atuais e futuros do Alloy Engine, não apenas os de Configurações.
- **Comportamento atual:** Os seletores de idioma (sistema, português e inglês), tema, visualização da Home (grade ou lista) e controles de janela (automático ou ocultar) apresentam aparência semelhante à de controles nativos do GTK. O seletor Noise Gate, nos ajustes de microfone do headset, já utiliza o estilo personalizado desejado, com opções Transmissão, Noturno, Casa e Torneio. Além da diferença de aparência, clicar nos seletores de Configurações pode acionar um contorno visual de foco semelhante ao exibido pela navegação com Tab, destoando do comportamento do Noise Gate. A origem técnica dessas diferenças ainda deve ser confirmada.
- **Comportamento desejado:** Reutilizar o componente personalizado existente do Noise Gate, ou extrair dele um componente compartilhado, para padronizar todos os seletores equivalentes. Adotar esse padrão também nos novos menus suspensos, evitando regressões para o estilo nativo destoante. Reproduzir também o comportamento visual de foco do Noise Gate: clicar, abrir, selecionar uma opção e fechar o menu com o mouse não deve exibir o contorno de foco por teclado. Preservar o foco funcional, a seleção e os indicadores de foco na navegação intencional por teclado.
- **Diretrizes de implementação:** Conferir a referência visual existente no Figma e os tokens do Design System; preservar opções, valores, comportamento e acessibilidade. Garantir consistência de tipografia, espaçamento, cores, bordas, estados de seleção, hover, foco e desabilitado nos temas claro e escuro. Evitar cortes nas bordas da janela e manter a navegação por teclado. Distinguir foco funcional de destaque visual, observando `:focus-visible` e o gerenciamento de foco conforme a REF-008; não remover indiscriminadamente os indicadores de foco nem usar `blur()` para mascarar o problema. Validar o comportamento no WebKitGTK real. Documentar o componente compartilhado e a regra de reutilização no Design System para orientar futuras implementações. A cor de destaque do gatilho aberto e da opção escolhida já foi definida e implementada na REF-003 (ampliação de 15/12/2026); reutilizá-la no componente compartilhado, sem redefinir esses estados.
- **Critérios de aceite:**
  - Todos os seletores citados em Configurações usam o padrão visual do seletor Noise Gate.
  - Outros seletores equivalentes do sistema são revisados e padronizados, sem prejudicar funcionalidades existentes.
  - Novos seletores reutilizam o componente compartilhado, em vez de introduzir estilos nativos inconsistentes.
  - Clicar em um seletor, abrir o menu, selecionar uma opção e fechá-lo com o mouse não exibe indevidamente o contorno de foco associado ao Tab; o comportamento visual corresponde ao Noise Gate, sem perda do foco funcional.
  - Tab e Shift+Tab continuam exibindo o indicador de foco quando apropriado, e os seletores permanecem operáveis por teclado, incluindo abertura, seleção e fechamento.
  - Ambos os temas, navegação por teclado, comportamento de foco no WebKitGTK real e posicionamento dos menus em janelas pequenas são validados.
- **Justificativa:** Eliminar diferenças visuais entre controles equivalentes e evitar que elas reapareçam durante o desenvolvimento de novas telas.
- **Evidência:** Observação direta durante o uso, tendo como referência o seletor Noise Gate já existente.

### REF-006 — Reposicionar a barra de rolagem das Configurações

- **Data:** 11/12/2026
- **Status:** Concluída (16/12/2026, merge do PR #38). Conclusão: o usuário autorizou o merge do PR #38 em 16/12/2026, depois da revisão DuoForge 2/5 da nova tarefa e da correção `d2e190e`, sem pedir a revisão 3/5 (as rodadas com obrigatórias estavam no limite, 2/2) e sem validação manual registrada da versão final no `npm run preview`; as versões anteriores foram testadas pelo usuário no preview, e as observações dele motivaram as revisões. Implementação final em `40b076c`. Decisão revista pelo usuário em 16/12/2026, depois de testar a primeira versão no `npm run preview`: a barra deve ficar na borda da janela, como na Home e nas telas dos dispositivos, com o mesmo comportamento, e a roda deve rolar em qualquer ponto da tela, não só sobre os cards. O comportamento desejado e os critérios abaixo foram atualizados. Primeira versão (`0b2feb1`, aprovada na revisão DuoForge 1/5 sobre `e091942`): faixa de 24 px no painel central, com a barra junto à coluna. Causa da sobreposição original: no WebKitGTK 2.54 a barra é a sobreposta do tema Adwaita, com área de 21 px na borda final do contêiner, alça de 3 px em repouso e trilho e alça de 8 px no hover (a 5–15 px da borda); os cards encostavam nessa borda. Versão atual: o `<main>` das Configurações passa a ser o contêiner rolável (`settings-page.tsx` e `settings.css`); o título, com o aviso de erro, e a lateral ficam fixos (sticky) e os cards passam por baixo do título; a borda final tem pelo menos 24 px, para a barra não tocar os cards em janelas estreitas; o clique na lateral desconta a altura do título fixo; a lateral rola por dentro quando não cabe na altura visível (como antes). O Figma não foi consultado. Validação: Chromium isolado com IPC simulado, nos dois temas, em 1440×900, 1024×768, 1024×680 (janela padrão), 560×420 e 360×460: barra na borda da janela, roda sobre a lateral e sobre a margem rolando a página, título e lateral fixos, sem rolagem horizontal; WebKitGTK real (janela offscreen, hover sintético), nos dois temas: a barra expandida fica na borda da janela, separada dos cards. A validação manual no `npm run preview` continua pendente.
- **Área:** Configurações / layout e rolagem
- **Categoria:** Interface e usabilidade
- **Comportamento atual:** A barra de rolagem vertical das Configurações fica sobre a extremidade direita dos painéis. Quando o cursor passa sobre ela, a barra aumenta de largura, sobrepondo a borda dos cards e causando a impressão de que parte deles está cortada.
- **Comportamento desejado:** (revisto pelo usuário em 16/12/2026) Posicionar a barra de rolagem na borda direita da janela, como nas demais telas do Alloy Engine (Home e dispositivos), com o mesmo comportamento: a roda do mouse rola as Configurações em qualquer ponto da tela, inclusive sobre a navegação lateral e as margens, e não só sobre os cards. Manter o título e a navegação lateral visíveis durante a rolagem. Manter a expansão no hover e a possibilidade de arrastar a barra sem sobrepor ou cortar os cards. A proposta anterior (barra junto à coluna de painéis, longe da borda da janela) foi substituída por esta.
- **Diretrizes de implementação:** Separar o espaço de rolagem do espaçamento interno dos painéis. Definir o afastamento conforme os tokens de espaçamento do Design System e a largura máxima da barra expandida, sem fixar uma medida em pixels antes da validação visual. Manter a barra vinculada à coluna de conteúdo ao redimensionar a janela, ajustando as margens em resoluções pequenas. Garantir que a barra não invada o conteúdo, não provoque deslocamento horizontal dos cards ao expandir e permaneça dentro da janela. Preservar a rolagem por mouse e teclado. Revisar os temas claro e escuro e diferentes tamanhos de janela. Verificar se o mesmo problema ocorre em outras telas que reutilizam o contêiner de rolagem antes de aplicar uma correção compartilhada.
- **Critérios de aceite:**
  - A barra de rolagem das Configurações fica na borda direita da janela, como nas demais telas, com separação visível dos cards inclusive no hover.
  - A roda do mouse rola as Configurações em qualquer ponto da tela, inclusive sobre a navegação lateral e as margens; o título e a navegação lateral permanecem visíveis.
  - Os cards permanecem integralmente visíveis, com suas bordas preservadas, mesmo durante o hover e o arraste da barra.
  - A expansão da barra não altera a largura nem a posição dos painéis.
  - A rolagem continua funcional em janelas pequenas e nos dois temas.
- **Justificativa:** Evitar a impressão de recorte dos painéis e melhorar a organização visual da área de conteúdo.
- **Evidência:** Captura `image(20261212-025910).webp`, na qual a barra de rolagem atravessa a região da borda direita do painel Sobre, apesar do espaço existente até o limite da janela. A captura `image(20261212-030052).webp` complementa a evidência: a tela de Configurações é centralizada, com amplas margens laterais em janela larga, justificando manter a barra próxima à coluna de painéis, e não à borda externa da janela. A origem técnica da sobreposição ainda precisa ser investigada.

### REF-014 — Alinhar os ícones de Importar preset e Novo preset ao Figma

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Painel de presets
- **Categoria:** Interface e consistência visual (com uma fase de prototipação no Figma para o ícone de importação)
- **Comportamento atual:** Os ícones internos do botão de importação de presets, no cabeçalho do painel, e do botão de novo preset (`+`), ao lado de Meus presets, são pequenos em relação à área dos botões e têm pouca legibilidade; o primeiro é especialmente difícil de distinguir. Leitura inicial do código: o botão do cabeçalho tem o rótulo "Importar .astroeq" e usa o ícone `Download` da Lucide (seta para baixo, normalmente associada a baixar ou exportar, o que explica a confusão do usuário entre Importar e Exportar); o botão de novo preset usa `Plus`. Ambos estão hoje com tamanho 18. O usuário também se referiu ao primeiro como Exportar durante a observação; confirmar a ação e o rótulo existentes no código, sem alterar sua funcionalidade.
- **Comportamento desejado:**
  - **Tamanho:** seguir exatamente o tamanho dos ícones já prototipado no Figma para esses dois botões, que o usuário considera o tamanho correto. Não supor nem escolher um tamanho por conta própria; o valor de referência é o do Figma.
  - **Ícone de importação:** o ícone atual (seta para baixo) não corresponde à ação de importar. Primeiro atualizar o protótipo no Figma com um ícone que faça sentido para importar, coerente com a ação e distinto de exportar; depois de aprovado, atualizar o software para usar esse ícone. Se o Figma já usar um ícone diferente do código, seguir o do Figma.
  - Mantidas as dimensões externas dos botões.
- **Fluxo:** (1) Medir no Figma o tamanho e identificar os ícones usados nos dois botões; (2) atualizar o protótipo do botão de importação com um ícone adequado à ação e aprová-lo; (3) implementar no software o tamanho e os ícones do Figma; (4) validar nos dois temas e no WebKitGTK real. A troca do ícone de importação depende da atualização e da aprovação do protótipo; o ajuste de tamanho pode seguir o Figma existente.
- **Diretrizes de implementação:** Usar o tamanho do Figma, expresso pelo token correspondente do Design System quando houver, sem inventar valores. Manter a biblioteca Lucide quando o ícone aprovado existir nela; caso contrário, tratar como ícone personalizado do Design System. Preservar centralização, espessura visual coerente, espaçamentos, tooltips, acessibilidade e estados de interação. Não modificar as ações dos botões nem o layout do painel. Manter um nome acessível correspondente a Importar.
- **Critérios de aceite:**
  - Os dois ícones têm o tamanho exato prototipado no Figma, e são facilmente identificáveis nos temas claro e escuro.
  - O ícone do botão de importação comunica importar e não se confunde com exportar, e coincide com o do protótipo aprovado.
  - As dimensões externas dos botões, suas posições e funcionalidades permanecem inalteradas.
- **Justificativa:** Alinhar a implementação ao design aprovado, melhorar a legibilidade e evitar um ícone que sugere a ação oposta.
- **Evidência:** Captura `image(20261212-032553).webp`, mostrando o botão com ícone de importação no cabeçalho Presets e o botão de adição ao lado de Meus presets. Leitura do código em 13/12/2026 (ícones `Download` e `Plus`, tamanho 18). O tamanho e o ícone de referência no Figma ainda precisam ser levantados.

### REF-021 — Reduzir levemente o ícone do Alloy Engine na bandeja do sistema

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** Bandeja do sistema / ícone do Alloy Engine
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Em um teste com o aplicativo na bandeja do sistema, o ícone do Alloy Engine apareceu ligeiramente maior que os demais ícones da bandeja, que são um pouco menores. Na versão atual o aplicativo não aparece na bandeja; a observação vem do teste anterior.
- **Comportamento desejado:** Quando o ícone da bandeja estiver presente, reduzi-lo em cerca de 1 a 2 px para que fique alinhado ao tamanho dos outros ícones.
- **Diretrizes de implementação:** Verificar primeiro se o suporte à bandeja ainda existe no código ou se foi removido, e se a presença do ícone na bandeja faz parte da especificação vigente; não reintroduzir a bandeja apenas por esta observação. Comparar com os demais ícones da bandeja, considerando as dimensões e o escalonamento do ambiente Linux/Wayland e do host da bandeja. A redução de 1–2 px é uma estimativa a validar visualmente. Preservar a marca 03B original (proporções e identidade) e a legibilidade nos temas claro e escuro do painel.
- **Critérios de aceite:**
  - Se a bandeja fizer parte do produto, o ícone do Alloy Engine tem o mesmo tamanho visual dos demais ícones, sem perder nitidez.
  - Proporções da marca e alinhamento permanecem preservados.
  - Se a bandeja não fizer parte do produto, registrar a decisão e encerrar a referência sem alteração.
- **Justificativa:** Manter a consistência visual entre ícones da bandeja.
- **Evidência:** Observação direta durante um teste com a bandeja; sem captura. Funcionalidade ausente na versão atual.

### REF-022 — Dispor lado a lado os painéis da tela de configurações do teclado

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** Teclado / configurações do dispositivo (painéis Identificação e Preferências)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Na tela de configurações do dispositivo do teclado, os painéis de identificação e de preferências ficam um abaixo do outro, o que gera rolagem vertical na tela.
- **Comportamento desejado:** Dispor os dois painéis lado a lado, seguindo o padrão já existente na tela equivalente do headset, e reduzir ou eliminar a rolagem causada pelo empilhamento.
- **Diretrizes de implementação:** Reutilizar o layout, o contêiner e os tokens de espaçamento da tela de configurações do headset, em vez de criar um layout novo; confirmar no código se há componente compartilhado. Definir o comportamento em janelas estreitas (por exemplo, retorno ao empilhamento abaixo de uma largura mínima, incluindo 800 × 600), sem cortes nem rolagem horizontal. Preservar o conteúdo, as funções, a ordem de foco por teclado e a acessibilidade dos painéis. Verificar se outros periféricos têm a mesma tela antes de aplicar uma correção compartilhada.
- **Critérios de aceite:**
  - Identificação e Preferências aparecem lado a lado no teclado, com a mesma estrutura visual da tela do headset.
  - A rolagem vertical deixa de ser necessária em tamanhos de janela comuns; em janelas pequenas o layout se adapta sem cortes.
  - Conteúdo e funções dos painéis permanecem inalterados; navegação por teclado e foco continuam coerentes.
  - Validado nos temas claro e escuro e no WebKitGTK real.
- **Justificativa:** Aproveitar melhor o espaço horizontal e manter a consistência entre as telas de configurações dos periféricos.
- **Evidência:** Observação direta durante o uso; sem captura específica nesta referência.

### REF-024 — Indicar visualmente periféricos desconectados na Home com camada cinza na imagem

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Home / cartões de dispositivos desconectados
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Quando um periférico é desconectado e a opção de exibir dispositivos desconectados está ativa nas Configurações, o cartão permanece na Home sem que a imagem do dispositivo indique de forma direta que ele está desconectado.
- **Comportamento desejado:** Aplicar uma camada cinza sobre a imagem do periférico desconectado, de modo que o estado fique evidente à primeira vista. A camada deve ser aplicada por cima da imagem, independentemente de qual imagem o dispositivo use (inclusive imagens enviadas pelo usuário, prevista como funcionalidade futura de upload), sem depender de uma versão alternativa do arquivo. A imagem volta ao normal quando o dispositivo for reconectado.
- **Diretrizes de implementação:** Aplicar o efeito somente à imagem, como uma camada de sobreposição genérica (por exemplo, sobreposição neutra via tokens do Design System; a dessaturação é uma alternativa a avaliar), sem alterar o restante do cartão nem as dimensões. Aplicar somente quando a opção de exibir desconectados estiver ativa e o dispositivo estiver de fato desconectado; não depender apenas da cor, mantendo o texto ou indicador de estado existente e o nome acessível. Preservar o estado conectado, os estados de hover e foco e a interação normal do cartão. Garantir contraste e legibilidade nos temas claro e escuro, e que a camada acompanhe os cantos arredondados da imagem. O efeito vale também para a visualização em lista (confirmado pelo usuário), além da grade. Qualquer ajuste de intensidade deve ser confirmado visualmente ou, se alterar o padrão, no Figma.
- **Critérios de aceite:**
  - Com a opção de exibir desconectados ativa, a imagem de um periférico desconectado aparece com camada cinza na Home.
  - Ao reconectar, a imagem retorna ao aspecto normal sem recarregar a tela.
  - O efeito não afeta dispositivos conectados, o nome, o estado textual, o hover, o foco nem a acessibilidade do cartão.
  - Funciona nos dois temas e nas visualizações em grade e em lista.
- **Justificativa:** Facilitar a identificação imediata de quais dispositivos estão desconectados.
- **Evidência:** Observação direta durante o uso; sem captura específica nesta referência.

### REF-027 — Substituir o ícone USB pelo ícone usado no Figma

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Toda a interface / ícone USB (observado nos cartões da Home e na navegação das Configurações)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** O ícone USB usado pelo aplicativo não agrada ao usuário e não é idêntico ao ícone USB definido no Figma. Pela leitura inicial do código, o ícone vem da biblioteca Lucide (`Usb`) e é usado, por exemplo, para indicar conexão por cabo nos cartões de dispositivos da Home e no item Dispositivos da navegação das Configurações.
- **Comportamento desejado:** Usar o mesmo ícone USB do Figma em todos os pontos em que o ícone aparece, de forma que a implementação e o design coincidam.
- **Diretrizes de implementação:** O usuário confirmou que o ícone do Figma é de fato diferente do que o sistema usa, portanto a atualização é necessária; resta identificar qual é o ícone do Figma (outra variante da Lucide ou desenho próprio) e todos os pontos em que o ícone USB aparece, inclusive se há mais de um ícone USB em uso. Comparar o ícone do Figma com o da Lucide para identificar se o Figma usa outra variante ou outro nome da própria biblioteca (nesse caso, trocar a referência) ou um desenho próprio (nesse caso, adicionar como ícone personalizado do Design System). Levantar todos os usos do ícone USB para aplicar a mudança de forma consistente. Preservar tamanho, espessura de traço, alinhamento, cores por tema, estados e nomes acessíveis. Não alterar os demais ícones. A verificação deve confirmar no Figma qual é o ícone de referência antes de qualquer troca; se houver dúvida, registrar o conflito antes de decidir, pois o Figma define a referência visual.
- **Critérios de aceite:**
  - O ícone USB exibido em todos os pontos de uso é idêntico ao do Figma.
  - Tamanho, traço, alinhamento e cores permanecem coerentes com os demais ícones, nos temas claro e escuro.
  - Nenhum outro ícone é alterado; significado e acessibilidade permanecem.
- **Justificativa:** Alinhar a implementação ao design aprovado e melhorar a aparência do ícone.
- **Evidência:** Observação direta durante o uso; sem captura. A diferença exata em relação ao Figma ainda precisa ser verificada.

### REF-028 — Igualar o tamanho e o alinhamento dos botões Desfazer e Restaurar do equalizador

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Barra de ações do editor (modos Básico e Avançado)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Nos modos Básico e Avançado do equalizador, ao editar qualquer parâmetro aparece o botão Desfazer ao lado do botão Restaurar parâmetros do preset. O botão Desfazer não existe no Figma, mas o usuário considera que faz sentido mantê-lo. Visualmente, o Desfazer parece menor que o Restaurar, e a diferença destoa quando os dois ficam lado a lado. Leitura inicial do código: os dois botões usam o mesmo componente de botão de ícone e a mesma classe, mas o ícone do Restaurar (`RotateCcw`) tem tamanho 18 e o do Desfazer (`Undo2`) tem tamanho 16, o que provavelmente causa a diferença percebida. Além disso, o Desfazer só é renderizado quando há histórico, ou seja, surge dinamicamente ao lado do Restaurar.
- **Comportamento desejado:** Os dois botões devem ter o mesmo tamanho, com ícones de mesmo tamanho nominal, e ficar alinhados entre si, no mesmo eixo e com espaçamento regular, tanto com o Desfazer presente quanto ausente. O tamanho de referência é o do botão Restaurar já prototipado no Figma; não supor outro valor.
- **Diretrizes de implementação:** Usar o tamanho do ícone e do botão do Restaurar, conforme o Figma, também para o Desfazer, e confirmar se a diferença vem apenas do ícone (16 contra 18) ou também de estilo da classe do botão. Preservar a posição do Restaurar e evitar deslocamento do layout quando o Desfazer aparece ou some (avaliar reservar o espaço ou manter o botão visível desabilitado sem histórico, conforme a decisão visual). Preservar funções, tooltips, nomes acessíveis, estados de foco e desabilitado, navegação por teclado e o comportamento de Desfazer e Restaurar. Como o Desfazer não existe no Figma, registrar o botão no protótipo e no Design System (mesmo tamanho e estilo do Restaurar) para que a referência visual passe a incluí-lo; não remover o botão.
- **Critérios de aceite:**
  - Desfazer e Restaurar têm botões e ícones do mesmo tamanho e estão alinhados, nos modos Básico e Avançado.
  - Quando o Desfazer aparece ou desaparece, o Restaurar e o restante da barra não mudam de posição de forma perceptível.
  - Funções, tooltips, acessibilidade e estados continuam inalterados, nos temas claro e escuro.
  - O Figma e o Design System passam a incluir o botão Desfazer com o mesmo padrão.
- **Justificativa:** Consistência visual entre botões da mesma barra de ações e alinhamento do Figma com a funcionalidade existente.
- **Evidência:** Observação direta durante o uso e leitura do código em 13/12/2026 (ícones de 18 e 16). Sem captura específica nesta referência.

### REF-030 — Corrigir a cor dos botões de confirmação no hover (Excluir, Criar, Duplicar e Renomear preset)

- **Data:** 13/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #36; validação manual no WebKitGTK aprovada pelo usuário em 15/12/2026, nos dois temas, incluindo hover, pressionado, foco e desabilitado das confirmações do equalizador e o Restaurar das Configurações; implementação em `e31368e`, correção em `6cc0fc7`). Revisão 2/5 aprovou `b906650` sem achados (obrigatórias 1/2). Revisão 1/5 (`032f767`, obrigatórias 1/2) pediu um item: o rótulo azul da confirmação primária ficava abaixo de 4,5:1 sobre o fundo do hover (tema claro, 4,32:1) e do pressionado (3,63:1 no escuro e 3,32:1 no claro). Por decisão do usuário (15/12/2026), o rótulo primário usa `--alloy-text` no hover e no pressionado (6,4 a 14:1), com as camadas de fundo aprovadas; o quadro do Figma foi atualizado. Não impeditivo da mesma revisão, já atendido: o teste confere a ordem das camadas do pressionado primário. Protótipo: o Figma não previa hover para as confirmações; a matriz de estados (padrão, hover, pressionado, foco e desabilitado, nos dois temas) foi adicionada no quadro **REF-030 · Estados dos botões de confirmação** da página 03 — Home Dashboard, só com tokens de Alloy / Controles, e aprovada pelo usuário em 15/12/2026: hover primário Selected + Selected (azul mais intenso), pressionado primário Selected + Selected + Pressed; hover destrutivo Feedback / Destructive + Hover, pressionado destrutivo Feedback / Destructive + Pressed. No tema escuro, o hover do Excluir quase não muda (nenhum token existente intensifica o vermelho), opção aceita pela entrada. Causa confirmada: `.eq-dialog .eq-primary` e `.eq-dialog-form .eq-destructive` (especificidade 0,2,0) perdiam para `.alloy-button:hover:not(:disabled)` e `.alloy-button:active:not(:disabled)` (0,3,0), que trocavam o fundo pelo neutro. Correção: variantes compartilhadas `primary` e `destructive` no `Button`, com estados próprios em `src/styles/alloy.css` (classe dupla, 0,4,0) compostos por camadas dos tokens; as regras locais do equalizador saíram. Revisados: todos os diálogos do equalizador (Novo, Renomear, Duplicar, Excluir, Salvar cópia, Importar/Selecionar arquivo, Restaurar parâmetros e nova tentativa) usam as variantes; a confirmação Restaurar das Configurações mantém o tratamento destrutivo discreto do DESIGN_SYSTEM.md (texto e borda de erro, que o hover não altera); as confirmações neutras (memória do headset, nome do dispositivo, exportar/importar configurações) não são primárias nem destrutivas e ficaram como estão. Regra em DESIGN_SYSTEM.md. Testes: `tests/dom/confirm.test.mjs` (só tokens, especificidade acima do hover e do pressionado neutros, variante de cada diálogo) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado, 1024×768, nos dois temas: estilos calculados iguais à matriz e foco visível por teclado.
- **Área:** ASTRO A50 / Equalizador / Janelas modais Excluir preset, Novo preset, Duplicar preset e Renomear preset; botões de confirmação primários e destrutivos em geral
- **Categoria:** Interface e consistência visual (Design System)
- **Comportamento atual:** Na janela modal de confirmação ao excluir um preset, o botão Excluir é vermelho, mas ao passar o cursor sobre ele muda para cinza, o que destoa e enfraquece o sentido de ação destrutiva. Leitura inicial do código: o botão destrutivo do diálogo define apenas fundo e cor próprios, sem estado de hover, e o estilo de hover do botão padrão (`.alloy-button:hover:not(:disabled)`) tem especificidade maior e sobrescreve o fundo vermelho com o fundo neutro. O mesmo ocorre nos botões de confirmação das janelas modais Duplicar preset e Renomear preset, que também ficam cinza no hover, e no botão Criar preset da janela modal Novo preset, que é azul e também fica cinza no hover; o botão primário dos diálogos define fundo e cor próprios com especificidade menor que a do hover padrão, sofrendo a mesma sobrescrita. A mesma causa pode afetar outros botões destrutivos e primários (por exemplo, a confirmação de redefinição nas Configurações, que usa apenas cor e borda em vermelho).
- **Comportamento desejado:** No hover, o botão Excluir não deve ficar cinza: deve permanecer vermelho, com um vermelho ligeiramente mais intenso (ou, no mínimo, sem mudar de cor). A preferência do usuário é um hover um pouco mais vermelho; ambas as opções são aceitáveis, desde que o botão continue claramente destrutivo. No botão Criar preset, o hover também não deve ficar cinza: preferencialmente um azul ligeiramente mais intenso (ou, no mínimo, sem mudar de cor).
- **Diretrizes de implementação:** Definir estados explícitos (normal, hover, foco, ativo e desabilitado) para os botões primário e destrutivo dos diálogos, usando exclusivamente tokens já existentes da paleta do Design System (sem derivar nem criar cores novas) e não valores fixos; verificar se o Figma já prevê o hover do botão destrutivo e, se não, adicioná-lo antes de implementar. Referência de cores: quadro Foundations do Figma (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65). Os tokens ali definidos, nos dois temas, são a única fonte de cores: Primary (#1196FF), Error (#F54155 no escuro e #FF4564 no claro), as sobreposições de interação (Interaction/Hover, Pressed, Selected e Selected Text) e os demais da paleta. Não inventar uma cor nova nem uma versão mais escura de Primary ou Error para o hover; compor o estado a partir dos tokens existentes (por exemplo, a sobreposição de interação sobre o fundo Primary ou Error, ou outro token já definido) e documentar no Figma qual combinação é usada. Hoje a paleta não define explicitamente um hover para os botões primário e destrutivo; essa definição deve ser feita no Figma com tokens existentes, sem criar valores novos, antes da implementação. Tratar a causa (especificidade ou ordem das regras) e não apenas o sintoma, e avaliar criar variantes primária e destrutiva compartilhadas para os diálogos (exclusão, redefinição, novo preset e demais). Garantir contraste suficiente do texto sobre o fundo em todos os estados e nos dois temas, e preservar o indicador de foco e o estado desabilitado. Não alterar a ação nem o fluxo de confirmação.
- **Critérios de aceite:**
  - O botão Excluir do diálogo de exclusão de preset permanece vermelho no hover, com uma tonalidade igual ou mais intensa, e nunca cinza.
  - O botão Criar preset do diálogo Novo preset permanece azul no hover, igual ou mais intenso, e nunca cinza.
  - Os botões de confirmação dos diálogos Duplicar preset e Renomear preset recebem o mesmo tratamento, com cores só dos tokens existentes e nunca cinza no hover.
  - Todos os diálogos do equalizador com botão de confirmação foram revisados e seguem o mesmo padrão.
  - Foco, pressionado e desabilitado têm aparência coerente e contraste adequado nos temas claro e escuro.
  - Outros botões primários e destrutivos equivalentes dos diálogos foram revisados e seguem o mesmo padrão.
  - Nenhuma regressão nos botões neutros e primários.
- **Justificativa:** Manter a identidade visual das ações de confirmação (destrutiva e primária) e evitar um estado de hover que parece desabilitado ou incoerente.
- **Evidência:** Observação direta durante o uso e leitura do CSS em 13/12/2026; sem captura específica nesta referência.

### REF-032 — Afastar o indicador de preset aplicado do botão de três pontos

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Lista de presets (fábrica e personalizados)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Em um preset aplicado, o indicador de aplicado (a pequena marca de verificação, vista como uma setinha) fica muito próximo do botão de três pontos do menu de contexto do preset. Ao passar o cursor sobre a linha, o botão de três pontos aparece com seu fundo de hover e quase encosta no indicador, o que fica apertado. Isso ocorre com qualquer preset aplicado, não só os criados pelo usuário. Leitura inicial do código: a linha do preset usa um espaçamento interno pequeno à direita (cerca de 2 px), a marca de verificação e o botão de três pontos são vizinhos diretos, separados apenas por um intervalo de 4 px entre o nome e o indicador, e o botão só fica visível no hover ou no foco (por opacidade, sem ocupar espaço novo).
- **Comportamento desejado:** Aumentar ligeiramente a distância entre o indicador de aplicado e o botão de três pontos, de modo que não pareçam colados, inclusive no hover. Manter o tamanho de ambos os ícones e a posição do nome do preset.
- **Diretrizes de implementação:** Usar um valor da escala de espaçamento do Design System (quadro Foundations do Figma: 4, 8, 12, 16 px, etc.), sem inventar um valor novo; confirmar no Figma o espaçamento previsto entre o indicador e o botão e, se não estiver definido, defini-lo lá a partir da escala existente antes de implementar. O afastamento deve valer para os presets de fábrica e personalizados e para os dois estados (com e sem o botão visível), sem deslocar o indicador quando o botão aparece no hover. Preservar o truncamento do nome longo, a área clicável da linha e do botão, o foco por teclado, o hover em dispositivos sem ponteiro (em que o botão fica sempre visível) e o alinhamento com os demais elementos da lista.
- **Critérios de aceite:**
  - Em qualquer preset aplicado, o indicador e o botão de três pontos têm um espaçamento visível, sem parecer encostados, com ou sem hover.
  - O indicador não se desloca quando o botão aparece ou desaparece.
  - Nomes longos continuam truncados corretamente e a área clicável do botão e da linha permanece inalterada.
  - O espaçamento adotado pertence à escala do Design System e coincide com o Figma, nos dois temas.
- **Justificativa:** Dar respiro visual entre dois elementos vizinhos e evitar a impressão de que o indicador e o botão estão sobrepostos.
- **Evidência:** Captura enviada pelo usuário na conversa (preset "TT" aplicado, com a marca de verificação e o botão de três pontos em hover logo ao lado) e leitura do CSS em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-033 — Remover o texto "Gen 4 · PC/Xbox" do cabeçalho dos controles do periférico

- **Data:** 13/12/2026
- **Status:** Implementada e revisada — aguardando a validação manual no WebKitGTK (`npm run preview`) e o merge do PR #40. Revisão DuoForge 1/5 aprovou `72ff8ea` sem achados (obrigatórias 0/2), em 16/12/2026. Causa: a legenda `Gen 4 · PC/Xbox` estava escrita diretamente no cabeçalho de Controles (`src/features/astro/page.tsx`) e no componente `DeviceHeader` do Figma. A linha foi removida do código e das variantes Dark e Light do `DeviceHeader` (página 02 — Components); o bloco de identificação passou de três para duas linhas (nome de exibição e título da visão), sem espaço vazio, e o estado e a bateria continuam centralizados à direita. Conflito registrado: o DEVICE_UI_SPEC.md dizia que o `DeviceHeader` identifica modelo e variante; o trecho e a tabela de componentes passam a dizer que ele mostra o nome de exibição, o título e o estado, sem variante de hardware, que fica no bloco de identidade das Configurações. Fora do escopo: o bloco de identidade das Configurações ("ASTRO Gaming · Gen 4 · PC/Xbox") permanece, como a entrada permite; o subtítulo do equalizador ("ASTRO A50 Wireless · Gen 4") fica para a REF-036; o nome "ASTRO A50 Wireless" fixo acima do título, quando não há nome personalizado, é da REF-034; os avisos funcionais que citam Gen 4 continuam. A VATA não tem detalhe de variante no cabeçalho. Teste: `tests/dom/astro-heading.test.mjs` (falha com a legenda de volta) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado, nos dois temas em 1024×768 e no claro em 560×420: cabeçalho com 54 px, estado e bateria alinhados ao centro do bloco, sem rolagem horizontal. A validação manual no WebKitGTK (`npm run preview`) continua pendente.
- **Área:** Periféricos / Cabeçalho da visão Controles (observado no ASTRO A50); demais telas com a mesma informação
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** No cabeçalho da seção Controles do headset, abaixo do título da visão, aparece o texto "Gen 4 · PC/Xbox", uma informação específica do modelo ASTRO A50 do usuário. Leitura inicial do código: o texto está escrito diretamente na página do ASTRO. A mesma informação específica de modelo aparece também como "ASTRO A50 Wireless · Gen 4" no subtítulo do equalizador.
- **Comportamento desejado:** Remover o texto "Gen 4 · PC/Xbox" do cabeçalho de Controles. O sistema deve ser pensado de forma global, sem exibir no cabeçalho detalhes de modelo ou variante de hardware específicos de um periférico. O subtítulo do equalizador ("ASTRO A50 Wireless · Gen 4") é tratado na REF-036, junto com a padronização do cabeçalho dessa seção.
- **Diretrizes de implementação:** A especificação de interface (DEVICE_UI_SPEC.md) descreve que o cabeçalho do dispositivo identifica modelo e variante; esta mudança contradiz esse trecho. Pelas regras do projeto, registrar o conflito e atualizar a especificação e o Figma (que definem a referência visual) antes ou junto da implementação, em vez de decidir apenas no código. Remover o elemento sem deixar espaço vazio, ajustando o espaçamento vertical do cabeçalho, e verificar se a remoção afeta o alinhamento com o indicador de estado e a bateria à direita. Preservar as demais informações de identificação e de capacidade, que não devem desaparecer da aplicação: se a variante for útil ao usuário, ela pode permanecer em locais próprios (por exemplo, diagnóstico ou Sobre/dispositivos), mas não no cabeçalho. Textos de validação técnica que citam Gen 4 em avisos funcionais permanecem como estão, a menos que sejam revisados em outra referência.
- **Critérios de aceite:**
  - O cabeçalho de Controles do headset não exibe mais "Gen 4 · PC/Xbox", e o layout do cabeçalho permanece equilibrado nos dois temas.
  - Nenhum cabeçalho de periférico exibe detalhes de modelo ou variante específicos que não venham do nome de exibição do dispositivo (ver REF-034).
  - A especificação e o Figma estão coerentes com a mudança, e o conflito foi registrado.
- **Justificativa:** Manter o cabeçalho genérico e coerente com um sistema que não depende de um modelo de hardware específico.
- **Evidência:** Captura enviada pelo usuário na conversa (cabeçalho com "ASTRO A50 Wireless", o título "Controles" e abaixo "Gen 4 · PC/Xbox") e leitura do código em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-038 — Remover o tooltip explicativo da prévia do teclado e manter apenas o aviso de ausência de modelo visual

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Teclado / Iluminação / Prévia do teclado (ícone de ajuda abaixo da prévia)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Abaixo da prévia do teclado, ao lado da indicação de layout e formato, há um ícone de ajuda cujo texto varia conforme o estado da prévia: "Prévia calculada a partir dos parâmetros. Não mostra o estado instantâneo do teclado nem confirma o comportamento físico."; "Sem modelo visual para este efeito. O layout permanece neutro."; e, sem leitura, "Sem leitura do teclado nesta versão. O layout permanece neutro.". Leitura inicial do código: apenas os efeitos Spectrum, Sólido e Paleta têm modelo visual de prévia; os demais, entre eles o Corrida das Sombras, aparecem sem modelo visual, com o layout neutro. Além disso, em modo de leitura, a página exibe uma nota fixa que repete "Prévia calculada a partir da leitura. Não reproduz a animação nem o estado instantâneo do teclado" e outras explicações sobre gravação e somente leitura.
- **Comportamento desejado:** Remover o tooltip explicativo sobre como a prévia funciona: o usuário considera desnecessário e com aparência de texto genérico, gerado por IA, que acaba ficando no sistema. Manter uma mensagem somente quando ela for útil e informar um fato concreto, como no caso em que o efeito não tem modelo visual ("Sem modelo visual para este efeito"), de forma curta e discreta. Não manter avisos que apenas expliquem o funcionamento interno da prévia.
- **Diretrizes de implementação:** Remover o aviso "Prévia calculada a partir dos parâmetros..." e o ícone de ajuda correspondente quando a prévia é exibida normalmente; conservar apenas a mensagem de ausência de modelo visual (e, se necessário, a de ausência de leitura), em texto curto, com o estilo de mensagem do Design System, sem ícone de ajuda quando não houver o que explicar. Revisar a nota fixa em modo de leitura e os demais textos explicativos da tela de iluminação, propondo removê-los ou encurtá-los conforme o mesmo critério, e submeter a lista ao usuário antes de remover o que não foi citado. Preservar a acessibilidade: manter o nome acessível e a descrição curta da prévia para leitores de tela, sem depender do tooltip. A especificação de interface (DEVICE_UI_SPEC.md) prevê ajuda contextual sobre a natureza simulada da prévia; esta mudança contradiz esse trecho, então registrar o conflito e atualizar a especificação e o Figma antes ou junto da implementação. Usar somente textos e estilos do Design System.
- **Textos a remover (pedido do usuário, 13/12/2026, 01:05):** o usuário colou o bloco de textos que aparece hoje na tela de iluminação e pediu que seja removido nas versões futuras: "Alteração confirmada pela releitura do teclado." (mensagem de estado após gravar, em model.ts), "As alterações são gravadas no teclado e podem continuar valendo depois de desconectá-lo." e "Prévia calculada a partir da leitura. Não reproduz a animação nem o estado instantâneo do teclado." (nota fixa em modo de leitura, em page.tsx). Os três entram no escopo desta referência. Observação: o feedback de gravação continua sendo necessário em caso de falha ou recusa; remover o texto de confirmação não elimina a indicação de erro, que deve manter mensagem curta com fato útil.
- **Critérios de aceite:**
  - A prévia do teclado não exibe mais o tooltip nem o ícone de ajuda com o texto "Prévia calculada a partir dos parâmetros...".
  - Quando o efeito não tem modelo visual, uma mensagem curta e discreta informa isso; nos demais casos, nenhum texto explicativo adicional.
  - Os três textos colados pelo usuário (confirmação por releitura, gravação persistente e prévia calculada a partir da leitura) não aparecem mais; mensagens de falha ou recusa permanecem, curtas e com fato útil.
  - Os demais textos explicativos da tela foram revisados e o que for removido ou mantido foi validado com o usuário.
  - A acessibilidade da prévia permanece (nome e descrição curta), nos dois temas e nos dois idiomas.
  - Especificação e Figma coerentes com a mudança, com o conflito registrado.
- **Dependências e referências:** REF-037 (o Corrida das Sombras é um dos efeitos sem modelo visual e com controles bloqueados) e REF-035 (cabeçalho e prévia da iluminação, que previa preservar a ajuda contextual; esse trecho fica superado por esta referência). A criação de modelos visuais de prévia para os efeitos que não os têm exigiria protótipo no Figma e não faz parte desta referência.
- **Justificativa:** Reduzir textos explicativos desnecessários e deixar a interface mais limpa, mantendo apenas mensagens com informação útil.
- **Evidência:** Os dois textos foram colados pelo usuário na conversa, e o usuário declarou o tooltip desnecessário; leitura do código e da especificação em 13/12/2026. Sem captura específica.

## Lógica e comportamento funcional

Ajustes de regras, estados, navegação e interação. Inclui, futuramente, regras de funcionamento de controles, reset, volume e outros componentes; esses exemplos não são novas pendências.

### REF-004 — Voltar à Home com a tecla Escape

- **Data:** 11/12/2026
- **Status:** Concluída (15/12/2026). Esc executa a ação da seta nos menus de primeiro nível, pela regra central em `src/features/navigation/escape.ts`, e cede a menus, diálogos, campos de texto e ajustes em curso, que os sliders do ASTRO, do VATA e do EQ descartam pelo gesto único de `src/lib/range-gesture.ts`. O foco restaurado por Esc volta sem contorno (`src/lib/quiet-focus.ts`), e os títulos focados por código não exibem contorno. Revisão DuoForge aprovada na 5/5, commit `f2d47e6`, com orçamento ampliado por autorização do usuário. A correção de foco posterior (`5d616e8`), feita após a validação manual, foi dispensada de nova revisão por decisão do usuário. Validação manual no WebKitGTK (`npm run preview`) aprovada pelo usuário em 15/12/2026. O descarte por Esc no slider físico do VATA, ausente na simulação, fica coberto só pelos testes automatizados (`tests/dom/escape.test.mjs`).
- **Área:** Navegação global
- **Categoria:** Navegação e usabilidade
- **Comportamento atual:** Nas telas dos periféricos, pressionar Esc não retorna à Home e deixa o título da janela com aparência de foco por teclado. Nas Configurações, o retorno já funciona.
- **Comportamento desejado:** Em todos os menus atuais de primeiro nível, Esc deve executar a mesma ação da seta de retorno à Home. Não deve transferir o foco indevidamente para o título da janela.
- **Diretrizes:** Centralizar a regra de navegação. Preservar a navegação por Tab e os indicadores legítimos de foco. Se houver um menu suspenso, diálogo ou outro controle aberto que já trate Esc, priorizar seu fechamento; em futuros submenus, considerar o retorno ao nível anterior antes da Home.
- **Critérios de aceite:**
  - Esc retorna à Home a partir dos menus atuais de primeiro nível, incluindo todos os periféricos e Configurações.
  - O retorno equivale à ação da seta existente, sem destacar indevidamente o título.
  - A navegação por teclado continua funcional e Esc não fecha inadvertidamente a janela nem abandona um controle aberto.
- **Evidência:** Observação direta durante o uso.

### REF-007 — Antecipar a seleção da seção ativa durante a rolagem das Configurações

- **Data:** 11/12/2026
- **Status:** Concluída (16/12/2026, merge do PR #38). Conclusão: o usuário autorizou o merge do PR #38 em 16/12/2026, depois da revisão DuoForge 2/5 da nova tarefa e da correção `d2e190e`, sem pedir a revisão 3/5 (as rodadas com obrigatórias estavam no limite, 2/2) e sem validação manual registrada da versão final no `npm run preview`; as versões anteriores foram testadas pelo usuário no preview, e as observações dele motivaram as revisões. Implementação final em `d2e190e`. Decisão revista pelo usuário em 16/12/2026, depois de testar no `npm run preview`: o destaque deve mudar mais cedo que a metade do card anterior e nenhuma seção pode ser pulada pela roda do mouse. O comportamento desejado e os critérios abaixo foram atualizados. Histórico: a primeira versão (`4f59b04`, aprovada na revisão DuoForge 1/5) trocava quando metade do card anterior saía pelo topo, mas mudava tarde e pulava de Notificações para Sobre (a regra "fim da rolagem = última" vencia antes). A segunda (`1fd3aa0`) usava uma linha de leitura no meio da área visível, que descia até a borda inferior perto do fim; numa janela alta, Dados e diagnóstico ficava com cerca de 66 px, menos que um passo da roda (83 px medidos no WebKitGTK), e só era alcançada pela barra. A revisão DuoForge 2/5 (`88fcca8`, obrigatórias 1/2) avaliou contra a descrição original da tarefa e pediu a volta da regra da metade do card e do painel central; os pedidos não foram aplicados, por contrariarem a decisão do usuário, que pediu uma nova tarefa DuoForge com a descrição atual. A terceira (`0228392`) dava a cada seção um trecho mínimo de rolagem, antecipando as trocas; o usuário reprovou: com Notificações no centro da tela, o destaque já estava em Dados e diagnóstico. O usuário corrigiu o DuoForge, que não reconhecia a autorização de `--nova-tarefa` dada nesta sessão. Versão atual (`1eaedfe`, `src/features/settings/scroll.ts`), conforme pedido do usuário: o trecho mínimo foi desfeito; cada seção fica ativa quando o topo do card chega a uma linha de leitura no meio da área visível abaixo do título fixo (`READING_LINE = 0.5`), limitada à menor distância entre cards; Sobre só vale quando o seu card está inteiro na área visível, o que, por ser o último, acontece no fim da rolagem (32 px antes do fim, a margem final); até lá continua Dados e diagnóstico. Só em janelas muito altas, em que o topo de uma seção intermediária não chegaria à linha antes disso, as que sobram dividem por igual o trecho até Sobre, sem ativar um card ainda fora da área visível. O clique leva o card para logo abaixo do título ou, se ali já valesse outra seção, para o meio do trecho da seção clicada, que continua ativa. A seleção depende só da posição: é a mesma nos dois sentidos e não oscila. Testes em `tests/settings.test.mjs` (meio da área visível, Notificações até Dados chegar ao meio, Sobre só inteiro e no fim, passos de 83 e 100 px sem pular seção, janela muito alta, ordem nos dois sentidos, card visível ao ativar, clique, janelas normal, alta e baixa). No Chromium isolado com IPC simulado e passos de 83 px, em 1024×680 e 1920×1080, a seção destacada é sempre a do card no centro da tela; Sobre acende com o card inteiro, no fim (1024×680) ou a 8 px do fim (1920×1080); o clique mantém cada seção, mesmo após 1 px de rolagem. Nova tarefa DuoForge criada com autorização do usuário (`--nova-tarefa`), com a descrição revista. A revisão 1/5 dela (`befe144`, obrigatórias 1/2) pediu três correções, aplicadas em `1681997`: (1) em área visível de 980 px, Dados e diagnóstico tinha 42 px e a roda a pulava; agora as seções do fim que ficariam mais curtas que `MIN_SPAN_PX = 120` px (mais que um passo de 83 px) têm a troca antecipada só o necessário, e o destaque não vai para um card com o topo abaixo do meio, salvo em áreas acima de 1180 px, em que sobra pouca rolagem (menos de 120 px abaixo do meio); (2) o clique escolhe uma rolagem inteira dentro do trecho da seção, pois o arredondamento do meio podia cair na seção seguinte; (3) a margem final (`endSpace`, até 32 px) se ajusta para Sobre caber inteiro no fim quando cabe na área visível, e, se o card for maior que ela, Sobre vale quando o topo chega logo abaixo do título, onde o clique o deixa. Testes varrem áreas visíveis de 250 a 1400 px, inclusive 980 e 1022. No Chromium com passos de 83 px, em 1024×680, 1920×1139 (área de 980 px), 560×520 e 360×460, o destaque acompanha o card do centro, Sobre fica inteiro no fim (ou com o topo junto ao título, se não couber) e o clique em Dados e em Sobre mantém a seção. Um teste complementar (`0700e84`) confere as duas bordas de Sobre após o clique. A revisão 2/5 (`0700e84`, obrigatórias 2/2) confirmou as três correções e apontou que o trecho mínimo de 120 px ativava Dados com Notificações ainda no centro em área de 1280 px; corrigido em `d2e190e`: a antecipação para no ponto em que o card anterior sai do centro, desde que reste um passo da roda (`WHEEL_STEP_PX = 84`) até a seção seguinte (em 1280 px, Dados começa em 1097). Só acima de 1305 px de área visível, quando não resta esse passo, a troca vem antes (até 48 px) para a roda não pular a seção. Limitação: o trecho garantido é de um passo de 83 px (WebKitGTK); em ambientes com passo maior (100 px), uma seção pode ser pulada em áreas muito altas. A validação manual no `npm run preview` continua pendente.
- **Área:** Configurações / navegação lateral
- **Categoria:** Navegação e usabilidade
- **Comportamento atual:** A navegação lateral das Configurações acompanha a rolagem entre as sete seções (Geral, Aparência, Dispositivos, Teclados, Notificações, Dados e diagnóstico e Sobre). Entretanto, ao rolar para baixo, a seção seguinte só recebe o destaque de seleção quando o painel anterior está completamente fora da área visível. Assim, a seção destacada pode não corresponder ao conteúdo predominante na tela.
- **Comportamento desejado:** (revisto pelo usuário em 16/12/2026) Antecipar a atualização do item ativo: a seção passa a ser destacada quando seu card chega a uma linha de leitura por volta do meio da área visível, mais cedo que a metade do card anterior proposta inicialmente. O destaque acompanha o card no centro da tela e não se adianta a ele. A última seção (Sobre) só recebe o destaque quando a página está rolada até o fim, ou quase, com o card Sobre inteiro visível; até lá, permanece em Dados e diagnóstico. Toda seção deve ser alcançável pela roda do mouse, sem precisar da barra. A proposta anterior (40–50% do card anterior) foi substituída por esta.
- **Diretrizes de implementação:** Avaliar o mecanismo de detecção da seção ativa (scrollspy) existente e ajustar seu limiar. Utilizar inicialmente 50% da altura do painel anterior como referência, ajustável durante a validação visual. Considerar a rolagem nos dois sentidos, painéis de alturas diferentes, redimensionamento da janela e início/fim da área rolável. Evitar oscilações do destaque nas transições e preservar a navegação por clique nos itens laterais, sem conflitos com eventual rolagem animada. O ajuste deve alterar a indicação da seção ativa, não provocar saltos automáticos no conteúdo durante a rolagem manual.
- **Critérios de aceite:**
  - Ao rolar de Geral para Aparência, o item Aparência recebe o destaque quando o card Aparência chega por volta do meio da área visível, antes de metade do painel Geral sair pelo topo.
  - Rolando com a roda do mouse, cada uma das sete seções, inclusive Dados e diagnóstico, recebe o destaque sem precisar da barra de rolagem; o destaque não passa para a seção seguinte enquanto o card atual ocupa o centro da tela.
  - Sobre só recebe o destaque com o card inteiro visível, no fim da rolagem ou muito perto dele.
  - O comportamento é consistente entre as sete seções e nos dois sentidos de rolagem.
  - A seleção lateral acompanha o conteúdo sem oscilações, sem deslocar a página e sem prejudicar a navegação por clique.
  - A primeira e a última seção são corretamente selecionadas nos respectivos extremos da rolagem, inclusive em janelas pequenas.
- **Justificativa:** Fazer o destaque lateral acompanhar de forma mais natural o conteúdo que o usuário está consultando.
- **Evidência:** Capturas `image(20261212-030236).webp` e `image(20261212-030324).webp`. Na segunda, Geral permanece selecionado em azul, embora apenas uma pequena parte do painel Geral esteja visível e o painel Aparência ocupe a maior parte da área de conteúdo. A primeira mostra os itens da navegação lateral. A implementação atual e seu limiar exato ainda devem ser conferidos no código durante o refinamento.

### REF-008 — Impedir que Escape acione o destaque visual de foco indevidamente

- **Data:** 11/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #30 em `ab01216`). Esc não revela o foco deixado pelo ponteiro: a guarda global `guardSilentKeys` (`src/lib/quiet-focus.ts`), instalada no App, deixa sem contorno o controle clicado e o foco que Esc restaurar, até a próxima tecla de navegação; o foco obtido pelo teclado e os campos de texto não mudam (`3f0b6c6`). Ajuste pedido pelo usuário: os modais abrem sem o botão X focado; o `SettingsDialog` foca o campo marcado com `data-autofocus` ou o próprio diálogo, o que também faz funcionar o foco inicial dos campos de nome (`3dc5376`). Coberto por `tests/dom/escape.test.mjs`; CI aprovado. Validação manual no WebKitGTK (`npm run preview`) aprovada pelo usuário em 15/12/2026. Revisão DuoForge sem aprovação: 1/5 (`dd57682`) e 2/5 (`03179fa`) sem achados no código, 3/5 (`e11b34b`) no limite de obrigatórios, com pendência só documental (resultados por tema no WebKitGTK); concluída pelo merge do usuário, sem ampliar o orçamento.
- **Área:** Toda a interface / foco e teclado
- **Categoria:** Interface, acessibilidade e Design System
- **Abrangência:** Toda a interface do Alloy Engine, incluindo botões globais, menus, controles de periféricos e Configurações.
- **Comportamento atual:** Após clicar em um botão com o mouse, pressionar Esc faz o último controle acessado exibir um indicador visual de foco semelhante ao da navegação por Tab. O comportamento não se limita ao título da janela ou à navegação de retorno descrita na REF-004.
- **Comportamento desejado:** Esc não deve, por si só, ativar o destaque visual de foco por teclado no último botão clicado. A navegação intencional por Tab e Shift+Tab deve continuar exibindo o indicador de foco normalmente.
- **Diretrizes de implementação:** Investigar globalmente o gerenciamento de foco, os estilos de `:focus` e `:focus-visible` e a interação com os manipuladores de Escape. Distinguir o foco funcional do destaque visual e a seleção persistente do controle. Não remover indiscriminadamente os indicadores de foco, não executar `blur()` globalmente e não prejudicar a restauração legítima de foco ao fechar menus ou diálogos por teclado. Preservar o comportamento de retorno à Home definido na REF-004 e os estados de seleção da REF-003.
- **Critérios de aceite:**
  - Clicar em um botão com o mouse e depois pressionar Esc não faz surgir indevidamente o contorno de foco por teclado, em nenhuma tela.
  - Tab e Shift+Tab mantêm indicadores de foco visíveis; controles continuam operáveis por teclado.
  - Esc mantém suas ações contextuais de fechar menus ou diálogos e retornar à Home quando aplicável, sem quebrar o gerenciamento acessível de foco.
  - O comportamento é consistente nos temas claro e escuro, nos componentes atuais e futuros.
- **Justificativa:** Evitar destaques visuais inesperados ao pressionar Esc, mantendo a acessibilidade e a distinção entre navegação por teclado e interação por mouse.
- **Evidência:** Observação direta durante o uso; causa técnica ainda não confirmada.

### REF-010 — Navegar com os botões laterais do mouse (Voltar e Avançar)

- **Data:** 12/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #33). Histórico central de telas (`src/features/navigation/history.ts`): cada rota de periférico, tela interna da barra lateral e abertura das Configurações globais é uma entrada; um destino novo descarta o avanço (limite de 50 telas). A seta e o Esc usam o mesmo histórico: voltam à entrada anterior quando ela já é o destino, preservando o avanço, e senão entram como acesso novo. Voltar e Avançar pulam telas de periféricos que deixaram de existir; sem destino, nada acontece. Diálogos, menus e listas abertos têm prioridade: o botão não navega. Eventos verificados no Linux/Wayland (WebKitGTK 2.54.4, wry 0.58.2): o WebKitGTK sozinho entrega os botões 8 e 9 ao DOM como `button = 0`, sem distinguir Voltar de Avançar; no app, o wry os consome e despacha no ponto do cursor `mousedown` e `mouseup` sintéticos com `button` 3 e 4, chamando `history.back()`/`forward()` do documento se o `mouseup` não for cancelado. `src/features/navigation/history-buttons.ts` intercepta esses eventos na captura da janela, cancela-os (os controles da página não os recebem) e navega só na soltura, uma vez por acionamento. O histórico é percorrido no frontend, sem comando IPC ou permissão nova; a rota da sessão continua salva pelo `save_session_route` existente, sem escrita física. Limitações: só os botões que o GTK numera como 8 e 9 (`BTN_SIDE` e `BTN_EXTRA`) são reconhecidos; o menu de contexto da REF-009 ainda não existe e deve chamar o mesmo histórico. Coberto por `tests/navigation.test.mjs` e `tests/dom/history.test.mjs` (ambiente compartilhado em `tests/dom/support.mjs`). Revisão DuoForge 1/5 (`f9a5edc`): um obrigatório corrigido — Voltar até a Home de recuperação mantinha selecionada a rota de um periférico ausente, que reaparecia sozinho ao voltar ao inventário. Revisão DuoForge aprovada na 2/5 (`35fdf91`, 15/12/2026), sem regressões. Validação manual com o mouse físico no WebKitGTK (`npm run preview`), nos dois temas, aprovada pelo usuário em 15/12/2026.
- **Área:** Toda a interface / navegação
- **Categoria:** Lógica e comportamento funcional
- **Comportamento desejado:** Permitir que os botões laterais convencionais de navegação do mouse (Voltar e Avançar) percorram o histórico de telas do Alloy Engine, de maneira semelhante à navegação em um navegador. Voltar deve retornar à tela anterior; Avançar deve restaurar a tela da qual o usuário retrocedeu.
- **Diretrizes de implementação:** Centralizar a navegação e o histórico, integrando-os à seta de retorno existente, à tecla Escape (REF-004) e à ação Voltar do menu de contexto (REF-009), respeitando as regras contextuais de cada controle. Considerar os eventos de navegação disponíveis no ambiente Tauri/WebKitGTK e evitar processamento duplicado ou navegação externa. Não exigir acesso HID direto, permissões adicionais ou captura global do mouse. Preservar as interações de controles, menus e diálogos.
- **Critérios de aceite:**
  - Da Home, acessar a tela de um periférico ou as Configurações; pressionar Voltar no mouse retorna à Home; pressionar Avançar restaura a tela anterior ao retorno.
  - O histórico permanece coerente ao alternar entre os botões do mouse, a seta, Escape e o menu de contexto, quando disponível.
  - Em futuras telas aninhadas, respeitar o histórico de navegação e as regras contextuais de retorno.
  - Sem histórico na direção solicitada, a ação não provoca navegação indevida. Ao acessar um novo destino depois de voltar, descartar o histórico de avanço anterior, conforme a convenção de navegação.
  - Não executar duas navegações para um único acionamento nem disparar ações de escrita física, recarga ou reaplicação de configurações ao navegar.
  - Validar os eventos efetivamente recebidos no ambiente Linux/Wayland utilizado pelo aplicativo e documentar eventuais limitações.
- **Justificativa:** Tornar a navegação mais natural e consistente com as convenções dos aplicativos que oferecem histórico de telas.
- **Evidência:** Solicitação durante o uso; suporte atual e detalhes dos eventos ainda não verificados.

### REF-011 — Recarregar a tela atual sem retornar à Home

- **Data:** 12/12/2026
- **Status:** Concluída (15/12/2026, merge do PR #34). Investigação: o item Recarregar é o menu de contexto nativo do WebKitGTK e recarrega o documento inteiro sem passar pelo JavaScript (o WebKitGTK e o wry 0.58 não têm atalho de recarga, que é recurso do navegador que embute o WebKitGTK; o F5 foi adicionado depois, a pedido do usuário); o backend não percebe a recarga, e a nova montagem só restaurava a rota com a preferência "Restaurar a última visualização", perdendo as Configurações abertas, o histórico e a rolagem. Escolhida a recarga com restauração (`src/features/navigation/reload.ts`): no `pagehide`, o App guarda no `sessionStorage` da janela a tela selecionada, as Configurações abertas, o histórico da REF-010, a rolagem da rota e do painel das Configurações (a seção ativa acompanha a rolagem), o contexto de retorno da Home, o modo e a banda do equalizador e a aparência efetiva (tema, idioma e animações); o estado só é usado quando a navegação do novo documento é `reload` e passa por validação completa, e uma abertura nova do aplicativo segue a preferência de sempre. A restauração não grava rota nem cria entradas no histórico. As telas reconsultam os dados pela própria montagem (configurações, presets, estado do ASTRO e leitura de consulta do VATA, como ao abrir a tela) e a recarga enumera de novo o inventário, como o botão Atualizar da Home; nenhuma escrita física. Falhas seguem os estados de erro de cada tela; um periférico ausente após a recarga deixa a Home como recuperação, sem foco nem rolagem forçados, e a tela restaurada reaparece quando ele chega. Verificado no WebKitGTK 2.54.4 com esquema próprio, como o do Tauri: a recarga marca a navegação como `reload` e preserva o `sessionStorage` gravado no `pagehide`. Limitações: rascunhos mantidos só em memória (edição do equalizador não salva, inclusive "Guardar rascunho", nome em edição, cor do VATA) e a leitura da memória do headset não sobrevivem à recarga completa, como antes; o preset selecionado no equalizador volta ao primeiro. Preservá-los exige a ação localizada do menu personalizado da REF-009, que deve reaproveitar este mecanismo. Coberto por `tests/navigation.test.mjs` e `tests/dom/reload.test.mjs` (`d201e9a`). Revisão DuoForge 1/5 (`83df68c`): dois obrigatórios corrigidos em `405edbf` — fechar as Configurações restauradas antes da resposta do inventário trocava o periférico pela Home de espera, e uma nova recarga com as Configurações ainda carregando gravava rolagem zero; até o inventário responder, a tela atual segue a rota selecionada, e a rolagem restaurada não aplicada continua sendo a guardada. Revisão DuoForge 2/5 (`e8cfeb0`): correções aceitas e um obrigatório novo corrigido em `b9bb737` — antes da resposta do inventário, Avançar aceitava um periférico não confirmado e movia o histórico; Voltar e Avançar voltam a exigir o periférico no inventário. Revisão DuoForge aprovada na 3/5 (`70cfaaf`, 15/12/2026), sem regressões. Validação manual (15/12/2026): a recarga mantinha a tela, mas a Home piscava antes da tela certa e, no tema claro, o pisque vinha no tema escuro (o `index.html` nasce escuro e o React usava o tema do sistema até `get_settings` responder). Correção: `public/boot.js`, script clássico no `<head>` permitido pela CSP, aplica a aparência guardada antes da primeira pintura, e o App a mantém até as configurações responderem; um periférico restaurado à espera do inventário já exibe o próprio layout, vazio, em vez da Home. Revisão DuoForge 4/5 (`873f79f`) no limite de obrigatórios (2/2), sem aprovação: pendente obrigatório — com o inventário pendente, a barra lateral do layout de espera troca a tela sem gravar a rota; não impeditivo — `public/boot.js` valida os campos da aparência separadamente, e o App, o conjunto. A pedido do usuário, F5 passou a recarregar pelo mesmo caminho do menu de contexto (`ee689fa`; `location.reload()` também marca a navegação como `reload` no WebKitGTK 2.54.4). Por decisão do usuário, os dois itens da 4/5 foram corrigidos em `dc3e867` (a troca de tela na espera é ignorada até a confirmação; o `boot.js` valida a aparência como conjunto) e o orçamento DuoForge foi ampliado para 3 obrigatórias e 6 chamadas. Revisão DuoForge aprovada na 5/5 (`2a6d415`, 15/12/2026), com orçamento ampliado por autorização do usuário (obrigatórias 2/3). Não impeditivos registrados: no layout de espera, os botões de tela não indicam que estão temporariamente indisponíveis; o `boot.js` aplica a aparência sem validar a tela e o histórico guardados, o que só diverge do App com estado corrompido. A pedido do usuário, os dois não impeditivos foram corrigidos em `016d367`: os botões de tela da espera ficam `aria-disabled` (padrão dos controles ocupados, sem estilo novo), e a aparência é lida à parte da tela, pelo mesmo critério do `boot.js`. A revisão dessa correção não pôde ser feita (limite interno de 5 revisões do DuoForge atingido) e foi dispensada por decisão do usuário em 15/12/2026; a última versão revisada e aprovada é `2a6d415`. Validação manual no WebKitGTK (`npm run preview`), nos dois temas e com o F5, aprovada pelo usuário em 15/12/2026.
- **Área:** Toda a interface / menu de contexto
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** A ação Recarregar do menu de contexto reinicializa a interface e retorna à Home, mesmo quando o usuário está consultando uma tela específica. Isso impede atualizar uma informação sem sair da tela em questão.
- **Comportamento desejado:** Recarregar o conteúdo da tela atual e consultar novamente os dados aplicáveis, mantendo o usuário na mesma tela, no mesmo periférico e na mesma seção ou aba, quando ainda disponíveis. Na Home, recarregar a própria Home.
- **Diretrizes de implementação:** Investigar a origem do recarregamento atual antes de escolher entre atualização localizada e recarga com restauração de rota. Preservar o histórico da REF-010, sem criar entradas artificiais. Preservar a posição de rolagem quando possível e respeitar rascunhos, operações pendentes e os mecanismos existentes de segurança física. Não reaplicar configurações nem disparar escritas no hardware automaticamente. Utilizar apenas as consultas autorizadas e informar falhas ou indisponibilidade sem inventar dados. Vincular a ação ao menu personalizado da REF-009 quando este for implementado.
- **Critérios de aceite:**
  - Recarregar nas Configurações mantém a tela e a seção atual, atualizando os dados pertinentes.
  - Recarregar no menu de um periférico mantém o dispositivo e a tela interna selecionados, atualizando as informações consultáveis.
  - Recarregar na Home mantém a Home e atualiza as informações disponíveis.
  - A ação não reinicia indevidamente a navegação, não modifica o histórico nem executa escritas físicas automáticas.
  - Falhas de atualização são tratadas na própria tela; se o dispositivo ou destino deixar de estar disponível, apresentar o estado correspondente ou aplicar a recuperação de navegação prevista pelo sistema.
- **Justificativa:** Permitir atualizar informações sem interromper a navegação ou obrigar o usuário a acessar novamente a tela desejada.
- **Evidência:** Observação direta durante o uso; mecanismo técnico atual ainda não verificado.

### REF-012 — Carregar automaticamente as memórias do headset ao abrir o equalizador

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Ao acessar o equalizador, as memórias físicas do headset não são apresentadas até que o usuário pressione o botão `Ler memória`.
- **Comportamento desejado:** Consultar automaticamente todas as memórias físicas do headset ao acessar o equalizador, sem exigir uma ação manual para o carregamento inicial. Avaliar a remoção do botão `Ler memória` caso sua função possa ser substituída com segurança pelo fluxo automático.
- **Diretrizes de implementação:** Investigar a razão da leitura manual existente e validar se as consultas podem ser iniciadas automaticamente com a infraestrutura de acesso e segurança já aprovada. Distinguir carregamento, leitura confirmada, indisponibilidade e falha; não apresentar dados simulados ou antigos como atuais. Evitar consultas redundantes ou concorrentes e preservar presets locais e rascunhos não salvos. A abertura do equalizador deve apenas consultar o hardware, sem gravar, reaplicar ou modificar memórias. Prever recuperação de falhas e nova tentativa explícita quando necessário; considerar a ação Recarregar da REF-011 como mecanismo de atualização manual, se apropriado.
- **Critérios de aceite:**
  - Ao abrir o equalizador com o headset conectado e acesso autorizado, todas as memórias físicas disponíveis são consultadas e apresentadas automaticamente, sem clicar em `Ler memória`.
  - A interface informa o carregamento e eventuais falhas ou indisponibilidade, sem confundir uma memória ainda não lida com uma memória vazia.
  - Reabrir o equalizador apresenta dados coerentes com o estado físico, evitando consultas duplicadas durante a mesma operação.
  - Nenhuma escrita física ou perda de presets locais ou alterações não salvas ocorre em decorrência da leitura automática.
  - O botão `Ler memória` é removido se a validação confirmar que não é mais necessário; caso contrário, documentar a limitação e manter um mecanismo adequado de leitura ou recuperação.
- **Justificativa:** Reduzir etapas manuais desnecessárias e disponibilizar as memórias no momento em que o usuário acessa o equalizador.
- **Evidência:** Observação direta durante o uso; motivo técnico da leitura manual e viabilidade da automação ainda não verificados.

### REF-016 — Investigar conflito de memória ao ativar slots do headset

- **Data:** 12/12/2026
- **Status:** Pendente — investigação de falha
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Durante o uso das memórias físicas do headset, especialmente ao acionar `Ativar slot`, o aplicativo apresenta o aviso: “A memória mudou durante a leitura. Atualize para comparar.” Ainda não foi confirmado se a ativação física é concluída, bloqueada ou se o aviso é indevido.
- **Comportamento desejado:** A ativação de um slot deve funcionar quando o estado físico e as condições de segurança permitirem, sem avisos indevidos de conflito. Quando existir uma alteração concorrente real, informar a situação e permitir uma atualização segura do estado antes de uma nova ação explícita.
- **Diretrizes de investigação:** Reproduzir a ocorrência, comparar os snapshots antes e depois da operação, verificar a distinção entre slot ativo, conteúdo gravado e alterações temporárias, e identificar se a própria ativação ou uma leitura concorrente dispara a validação. Essas são hipóteses, não causas confirmadas. Revisar serialização, revisão de estado e tratamento de conflitos; preservar as validações de segurança, sem suprimir o aviso indiscriminadamente, repetir escritas automaticamente ou sobrescrever memórias. Considerar as interações com REF-012 (leitura automática) e REF-013 (ações por slot). Qualquer ensaio físico deve respeitar os procedimentos e autorizações vigentes.
- **Critérios de aceite:** Ativação de slot em condições válidas não gera aviso indevido; mudanças concorrentes reais continuam detectadas e tratadas; a interface distingue operação confirmada, conflito e estado desconhecido; nenhuma alteração não solicitada de memória ocorre. Registrar a causa comprovada e os testes de regressão.
- **Evidência:** Relato direto do usuário durante o uso e transcrição literal do aviso. Frequência, gatilho exato e causa técnica ainda não confirmados.

### REF-018 — Investigar e validar o controle de balanço Game/Chat do headset

- **Data:** 12/12/2026
- **Status:** Pendente — investigação de capacidade e funcionamento
- **Área:** ASTRO A50 / Áudio / Balanço Game/Chat
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Na versão utilizada, o controle Balanço Game/Chat permanece indisponível, sem valor confirmado (traço no campo numérico), com a mensagem “A operação ainda aguarda validação.” A interface também apresenta a indicação “Balanço do sistema — Experimental”. O usuário esperava que essa função estivesse operacional após o encerramento da etapa do headset.
- **Investigação prévia:** Conferir IMPLEMENTATION_PLAN.md, PROGRESS.md, DEVICE_CAPABILITIES.md, documentação e evidências de bancada do ASTRO A50, além do código responsável pela disponibilidade do controle. Identificar se o recurso ficou intencionalmente bloqueado por um gate de validação, se existe uma limitação do hardware/protocolo ou do ambiente Linux, ou se há uma regressão. Distinguir o balanço físico Game/Chat do headset de um eventual balanço por software entre os fluxos de áudio do sistema; não tratá-los como equivalentes sem evidência. Confirmar separadamente as capacidades de leitura, ajuste e sincronização com os botões físicos, quando pertinentes.
- **Comportamento desejado:** Tornar o controle funcional quando a capacidade e os requisitos de segurança estiverem comprovados. Exibir valores reais confirmados e indicar de forma clara qualquer limitação restante, incluindo a razão concreta da indisponibilidade, em vez de uma mensagem genérica de validação pendente. Manter a interface coerente com a especificação aprovada.
- **Diretrizes:** Não liberar operações não validadas, inventar valores, alterar o volume ou reaplicar configurações automaticamente. Qualquer ensaio físico deve seguir os gates e autorizações vigentes. Se uma solução por software for considerada, documentar suas diferenças em relação ao balanço físico e obter aprovação antes de tratá-la como substituta.
- **Critérios de aceite:** Identificar e documentar a causa comprovada do bloqueio; revisar o estado real da etapa do ASTRO; validar o controle nos caminhos suportados e a apresentação de estados indisponíveis; quando houver capacidade comprovada, demonstrar o funcionamento do balanço sem efeitos indevidos nos demais controles. Se permanecer indisponível, justificar tecnicamente a limitação e registrar o próximo passo necessário.
- **Evidência:** Captura `image(20261212-033441).webp`, mostrando o slider indisponível, a mensagem de validação pendente e a indicação experimental do balanço do sistema. A causa técnica e o estado de conclusão dessa capacidade ainda não foram verificados.

### REF-019 — Impedir menus de navegador sobre imagens dos periféricos

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** Home / imagens dos dispositivos; demais imagens da interface
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Ao clicar com o botão direito sobre a imagem de um periférico na Home, aparecem opções típicas de navegador, como abrir imagem em nova guia, salvar imagem, copiar imagem e copiar endereço da imagem. Essas ações não fazem parte da experiência esperada do aplicativo desktop.
- **Investigação prévia:** Verificar a origem do menu (possivelmente o menu padrão do WebView/WebKitGTK) e revisar se o mesmo comportamento ocorre em outras imagens do aplicativo. A causa técnica ainda não foi confirmada.
- **Comportamento desejado:** Impedir a exibição dessas ações genéricas de navegador sobre imagens decorativas ou de dispositivos, sem prejudicar a interação normal com os cartões. Quando aplicável, utilizar o menu de contexto próprio do Alloy Engine definido na REF-009, conforme o contexto da tela; caso não exista ação pertinente, avaliar não exibir menu.
- **Diretrizes:** Não bloquear indiscriminadamente todos os menus de contexto, nem impedir a cópia de texto selecionado ou ações legítimas dos menus personalizados existentes. Preservar acessibilidade, navegação por teclado e clique primário nos cartões. Não remover funções explícitas de importação/exportação ou outras ações do aplicativo.
- **Critérios de aceite:** Clicar com o botão direito nas imagens dos periféricos não oferece abrir em nova guia, salvar, copiar imagem ou copiar endereço da imagem por meio do menu padrão do navegador; o comportamento é consistente nas demais imagens equivalentes; os menus de contexto próprios e a opção Copiar para texto selecionado continuam funcionando. Validar no WebKitGTK real.
- **Justificativa:** Manter a experiência de aplicativo desktop e evitar ações de navegador sem finalidade no contexto do Alloy Engine.
- **Evidência:** Observação direta relatada durante o uso; sem captura específica nesta referência.

### REF-020 — Investigar e habilitar a edição do nome dos periféricos

- **Data:** 12/12/2026
- **Status:** Pendente — investigação funcional
- **Área:** Gerenciamento de dispositivos / nome personalizado (observado no ASTRO A50 e no teclado); teclado / Preferências (Representação do teclado, Layout e Formato)
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Na versão compilada em uso, o ícone de lápis para editar o nome do headset está visível, mas o controle permanece desabilitado; ao passar o cursor sobre ele ou tentar acioná-lo, a edição não fica disponível. O mesmo ocorre no teclado: o lápis também permanece desabilitado. Ainda no teclado, no painel Preferências da tela de configurações do dispositivo, os controles Representação do teclado (botão de submenu), Layout e Formato aparecem como opções, mas estão desabilitados e seus valores não podem ser alterados. Em um teste, o usuário desativou nas Configurações do sistema a opção relacionada à edição de layout e formato (nome exato da opção a confirmar) e, mesmo assim, os controles continuaram sem permitir edição; a configuração, portanto, não parece ser a causa do bloqueio, ou não está sendo aplicada.
- **Investigação prévia:** Identificar a condição que desabilita o botão e confirmar se se trata de uma limitação prevista, implementação incompleta, requisito de identificação do dispositivo ou regressão. Confirmado em dois periféricos (headset e teclado), o que sugere uma causa comum e não específica de um dispositivo; verificar se afeta também os demais periféricos. Hipótese a verificar: Layout e Formato têm hoje uma única opção cada (ABNT2 e Full Size), o que pode explicar o estado desabilitado (ver REF-025). Investigar também por que Representação do teclado, Layout e Formato estão desabilitados e se compartilham a mesma causa do lápis de edição (por exemplo, um gate de capacidade ou de validação), ou se cada um tem uma razão distinta; verificar o que a opção das Configurações do sistema controla, se ela é lida pelo código dos controles e se o estado desativado deveria liberar a edição ou bloqueá-la (recurso não implementado, valor somente leitura ou limitação do modelo). Não habilitar os controles nem contornar proteções sem essa confirmação. A causa ainda não foi confirmada.
- **Comportamento desejado:** Permitir editar o nome de exibição personalizado do periférico quando suportado. Manter o nome consistente na Home e nas demais telas em que aparece e preservar a preferência após reiniciar o aplicativo, conforme a política de identidade e persistência existente.
- **Diretrizes:** Tratar a alteração como preferência local de apresentação, sem modificar a identidade física, o modelo original, o firmware ou as configurações do hardware. Preservar as regras de identificação e validação existentes. Caso haja impedimento legítimo, informar a razão concreta da indisponibilidade; não contornar proteções apenas para habilitar o controle.
- **Critérios de aceite:** Identificar e documentar a causa do bloqueio; permitir editar, confirmar e cancelar o nome nos cenários suportados; para Representação do teclado, Layout e Formato, documentar a causa de cada bloqueio e, se forem somente leitura por decisão, informar o motivo na interface em vez de exibi-los como opções aparentemente editáveis; verificar consistência entre telas e persistência da preferência; confirmar que o nome personalizado não interfere na identificação do dispositivo. Se houver cenários em que a edição não é possível, o motivo deve ser compreensível.
- **Evidência:** Observação direta relatada durante o uso da versão compilada: o lápis de edição aparece no headset, mas o botão permanece desabilitado; o teclado apresenta o mesmo comportamento no lápis e nos controles Representação do teclado, Layout e Formato (relatos adicionais em 12/12/2026); teste com a opção de edição de layout e formato desativada nas Configurações do sistema não alterou o resultado. Sem captura específica nesta referência.

### REF-023 — Investigar e implementar a opção "Sempre exibir" do controle de janela

- **Data:** 13/12/2026
- **Status:** Pendente — investigação funcional
- **Área:** Configurações / Aparência / Controle de janela
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Em Aparência, a opção Controle de janela oferece Automático, Sempre exibir e Ocultar, e informa que a decoração padrão da janela foi mantida para preservar o acesso a ela (provavelmente os botões de fechar, minimizar e maximizar do sistema). Ao selecionar Sempre exibir, nenhuma decoração aparece na janela. O usuário avalia que a opção não está implementada.
- **Comportamento desejado:** Ao escolher Sempre exibir, a decoração da janela (barra de título e botões do sistema) deve ser exibida de forma efetiva e persistente. Automático e Ocultar devem manter comportamento coerente e documentado. Quando o ambiente não permitir a exibição, a interface deve informar o motivo concreto em vez de aceitar a opção sem efeito.
- **Investigação prévia:** Já existe lógica de decoração por perfil de sessão no código da plataforma (Tauri), que considera o valor escolhido e o perfil da sessão (por exemplo, tiling ou convencional); portanto a opção não é apenas um seletor sem ligação, e a causa deve ser verificada, não presumida. Confirmar: se o valor é persistido e chega ao código da plataforma; qual perfil de sessão é detectado no ambiente do usuário (Linux/Wayland) e qual decoração a regra resolve para Sempre exibir nesse perfil; se há falha silenciosa ao aplicar a decoração; se o compositor, ou a decoração do lado do cliente (CSD), impede a exibição; e se a opção precisa de reinicialização ou de reaplicação imediata. Verificar também o efeito de Ocultar e Automático nos mesmos perfis. Segundo a especificação (APP_SETTINGS.md), em Hyprland Automático e Ocultar delegam ao compositor e Sempre exibir solicita a decoração nativa e informa o fallback quando não pode confirmá-la; o comportamento observado pode ser, em parte, esperado nesse ambiente, e nesse caso a interface deveria ao menos informar o fallback ao usuário.
- **Diretrizes:** Preservar o acesso à janela em todos os modos; Ocultar não deve deixar a janela sem forma de fechá-la ou movê-la. Não reaplicar configurações físicas nem alterar outras preferências ao mudar a opção. Validar no WebKitGTK real e nos perfis de sessão suportados. Se a limitação for do ambiente, documentá-la e refletir isso no texto da opção. Relaciona-se com a REF-005 (aparência do seletor) apenas quanto ao componente, não quanto ao comportamento.
- **Critérios de aceite:**
  - Selecionar Sempre exibir faz a decoração da janela aparecer no ambiente de teste, e a escolha persiste após reiniciar o aplicativo.
  - Automático e Ocultar têm efeito documentado e verificável, sem deixar a janela inacessível.
  - Se alguma opção não puder ser aplicada em um perfil de sessão, a interface explica o motivo concreto e não aparenta ter efeito.
  - Causa comprovada documentada e teste de regressão para a resolução da decoração por perfil.
- **Justificativa:** Uma opção exposta na interface deve ter efeito real ou informar claramente sua limitação.
- **Evidência:** Observação direta durante o uso: com Sempre exibir selecionado, nenhuma decoração aparece. Sem captura. Existe lógica relacionada no código; a causa do efeito ausente não foi verificada.

### REF-025 — Ampliar as opções de layout e formato padrão de teclado

- **Data:** 13/12/2026
- **Status:** Pendente — investigação e avaliação de escopo
- **Área:** Configurações / Teclados / Layout padrão e Formato padrão
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Na seção Teclados das Configurações, o seletor Layout padrão oferece apenas ABNT2 e o seletor Formato padrão oferece apenas Full Size. Pela leitura inicial do código, cada conjunto de opções tem um único valor (`Abnt2` e `FullSize`), o que torna os seletores efetivamente sem alternativa.
- **Comportamento desejado:** Avaliar e adicionar outros layouts (por exemplo, ANSI, ISO e outros comuns) e outros formatos físicos (por exemplo, TKL, 75%, 65%, 60%, conforme a pertinência) aos seletores, mantendo coerência com o que o aplicativo consegue representar. A lista final de opções deve ser definida na investigação, não presumida.
- **Investigação prévia:** A especificação de interface (DEVICE_UI_SPEC.md) descreve que o card Preferências mostra a representação herdada e permite personalizar o par compatível de layout e formato, que o modo individual prevalece sobre a detecção e sobre os padrões globais (APP_SETTINGS.md, seção de teclados), e que se devem mostrar apenas os pares presentes no renderer; a alteração se limita à representação visual. Portanto, cada novo layout ou formato exige geometria, legendas e associação de teclas correspondentes no renderer, e as combinações precisam ser compatíveis entre si. Verificar quais pares existem hoje, o custo de adicionar cada um e como os padrões globais se relacionam com as preferências por dispositivo. Esta referência provavelmente está ligada à REF-020: se o desabilitar dos controles de Layout e Formato decorre de existir uma única opção, ampliar a lista é parte da solução; confirmar antes.
- **Diretrizes:** Não alterar a identificação nem o hardware do teclado: a escolha é apenas de representação visual. Não listar opções que o renderer não consiga desenhar. Novos desenhos de teclado ou novos rótulos de seletor não prototipados dependem de aprovação visual no Figma antes da implementação, conforme as regras do projeto. Preservar as preferências já salvas, o valor padrão atual (ABNT2, Full Size) e a possibilidade de voltar a Usar padrão global. Manter textos e nomes acessíveis e localizados.
- **Critérios de aceite:**
  - Os seletores Layout padrão e Formato padrão oferecem mais de uma opção válida, definidas e justificadas na investigação.
  - Apenas combinações que o renderer representa são selecionáveis; combinações incompatíveis são tratadas de forma clara.
  - A seleção persiste, afeta somente a representação visual e respeita a hierarquia entre padrão global e preferência individual.
  - A relação com a REF-020 é documentada (causa do estado desabilitado) e os valores existentes continuam funcionando.
  - Validado nos dois temas e no WebKitGTK real.
- **Justificativa:** Permitir que usuários com outros tipos de teclado escolham a representação adequada, e tornar os seletores úteis em vez de exibirem uma única opção.
- **Evidência:** Observação direta durante o uso e leitura inicial do código e da especificação; sem captura específica. O conjunto ideal de opções ainda não foi definido.

### REF-029 — Ocultar o botão Desfazer depois de Restaurar os parâmetros do preset

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Histórico de edição (Desfazer e Restaurar)
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Depois de editar o equalizador, o botão Desfazer aparece. Ao acionar Restaurar, que devolve os parâmetros do preset ao estado original e, portanto, reverte todas as modificações, o botão Desfazer continua visível. Para o usuário, isso é incoerente: após restaurar, não haveria mais nada a desfazer. Leitura inicial do código: Restaurar é executado como uma nova edição e registra o estado anterior ao restauro no histórico (o mesmo mecanismo das edições comuns), e o Desfazer é exibido sempre que o histórico não está vazio; por isso o botão permanece e, ao ser acionado, desfaz o restauro e traz as alterações de volta.
- **Comportamento desejado:** Após Restaurar, o botão Desfazer deve desaparecer, pois os parâmetros voltaram ao estado do preset e não há alterações pendentes para desfazer.
- **Ponto de decisão:** Como hoje o Desfazer também permite reverter um restauro, a mudança pedida tira essa possibilidade (restaurar passa a ser definitivo para o histórico da sessão). Registrar essa consequência; a alternativa é manter o histórico e esconder o botão apenas se o usuário confirmar que não quer reverter restauros. Para presets personalizados, o Restaurar já abre uma confirmação, e isso pode ser considerado ao decidir. O comportamento desejado pelo usuário prevalece, salvo decisão em contrário na etapa de refinamento.
- **Diretrizes de implementação:** Definir com clareza as regras de visibilidade do Desfazer (por exemplo, existe histórico de edições posteriores ao último estado de referência) e aplicá-las de forma centralizada, sem duplicar condições. Ao restaurar, limpar ou invalidar o histórico anterior; tratar também outras ações que redefinem a base (selecionar outro preset, salvar, aplicar) para que o botão apareça apenas quando houver algo a desfazer. Após restaurar e voltar a editar, o Desfazer deve reaparecer e desfazer apenas as novas edições. Preservar a gravação, as salvaguardas e o comportamento do Restaurar e do Desfazer nos demais casos, nos modos Básico e Avançado. Considerar a interação com a REF-028 (o botão aparece e some ao lado do Restaurar, sem deslocar o layout) e não reaplicar nem gravar configurações físicas por causa dessa mudança.
- **Critérios de aceite:**
  - Editar o equalizador faz o Desfazer aparecer; acionar Restaurar faz o Desfazer desaparecer, nos modos Básico e Avançado.
  - Depois de Restaurar, uma nova edição faz o Desfazer reaparecer e desfazer apenas essa edição.
  - O Desfazer não restaura o estado anterior ao restauro, a menos que o ponto de decisão determine o contrário.
  - Sem regressão no Restaurar (inclusive a confirmação de presets personalizados), no Desfazer e na persistência dos dados.
  - A mudança não dispara escritas físicas no headset.
- **Justificativa:** Coerência da interface: um botão de desfazer só deve aparecer quando há algo a desfazer.
- **Evidência:** Observação direta durante o uso e leitura do código em 13/12/2026; sem captura.

### REF-031 — Sugerir nome diferenciado ao duplicar um preset

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Duplicar preset
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Ao duplicar um preset, o original e a cópia ficam com exatamente o mesmo nome, e o usuário não consegue saber qual é a cópia. Leitura inicial do código: a janela modal Duplicar preset abre com o campo de nome já preenchido com o nome do preset original, e a confirmação cria a cópia com esse mesmo nome, a menos que o usuário o altere manualmente.
- **Comportamento desejado:** Ao duplicar, sugerir automaticamente um nome que identifique a cópia, adicionando um texto antes do nome original (por exemplo, "Cópia de" seguido do nome do preset). O usuário prefere o texto antes do nome. O campo continua editável: o usuário pode aceitar, alterar ou substituir o nome sugerido antes de confirmar.
- **Diretrizes de implementação:** Gerar o nome sugerido no momento de abrir a janela de duplicação, seguindo o idioma da interface (por exemplo, "Cópia de" em português e "Copy of" em inglês). Definir o comportamento ao duplicar uma cópia ou duplicar várias vezes (por exemplo, evitar "Cópia de Cópia de ..." e diferenciar cópias sucessivas com um número), de forma que cada cópia tenha um nome distinto dos existentes. Respeitar as regras de nome já definidas (aparar espaços, não vazio, limite de 64 caracteres visíveis); se o texto acrescentado ultrapassar o limite, truncar o nome original de forma segura ou orientar a correção no campo, sem perder a legibilidade. Aplicar apenas a presets duplicados; não alterar renomear, criar nem importar. Preservar o conteúdo do preset duplicado, a origem, as validações e a gravação existentes. Texto e padrão de nomenclatura devem estar definidos no Design System/Figma ou aprovados antes de implementar, para não fugir da padronização.
- **Critérios de aceite:**
  - Ao abrir Duplicar preset, o campo traz um nome sugerido com o prefixo de cópia, distinto do original, no idioma da interface.
  - O usuário pode editar o nome antes de confirmar; confirmar sem editar cria a cópia com o nome sugerido.
  - Duplicar repetidamente não gera nomes idênticos nem prefixos acumulados.
  - Nomes longos respeitam o limite e as regras de validação existentes.
  - O original permanece inalterado e as demais ações (criar, renomear, importar) não mudam.
- **Justificativa:** Permitir identificar imediatamente qual preset é a cópia e evitar nomes idênticos na lista.
- **Evidência:** Observação direta durante o uso e leitura do código em 13/12/2026; sem captura específica nesta referência.

### REF-034 — Usar o nome de exibição global do periférico como título no cabeçalho dos controles

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Periféricos / Cabeçalho da visão Controles e demais telas do dispositivo; nome de exibição global
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** O título do periférico exibido acima do nome da visão em Controles (observado no ASTRO A50, "ASTRO A50 Wireless") não é tratado como um título global modular. Leitura inicial do código: a página do ASTRO mostra o nome personalizado quando ele existe nas preferências e, caso contrário, usa um texto fixo "ASTRO A50 Wireless" escrito na própria página; o subtítulo do equalizador também tem o nome do modelo fixo no código. A edição do nome existe como componente nas Configurações do dispositivo, mas está desabilitada hoje (ver REF-020).
- **Comportamento desejado:** O título do periférico no cabeçalho deve ser o mesmo nome de exibição usado em todo o sistema (Home, Configurações e demais telas), fornecido por uma única fonte global e reutilizado por um componente modular, e não um texto escrito em cada tela. Quando o usuário altera o nome, o cabeçalho deve refletir a mudança imediatamente. Quando um novo dispositivo é adicionado, o cabeçalho deve exibir o nome desse novo dispositivo, seja o nome original ou o personalizado, sem exigir código específico do modelo.
- **Diretrizes de implementação:** Centralizar a resolução do nome de exibição (nome personalizado, quando existir, senão o nome original do dispositivo) em um único ponto e consumi-la no cabeçalho de todos os periféricos, no equalizador e onde mais o título aparecer; remover textos de modelo fixos dos componentes compartilhados de cabeçalho. A atualização deve ser reativa, sem reiniciar o aplicativo e sem recarregar a tela. O nome é uma preferência local de apresentação: não altera a identidade física, o modelo original, o firmware nem as configurações do hardware; preservar as regras de validação e persistência de nome já especificadas (aparar espaços, não vazio, limite de 64 caracteres, nomes iguais permitidos para unidades diferentes). Truncamento (pedido do usuário): quando o nome for muito grande, ele deve ser truncado com reticências para não ficar feio, sem quebrar o layout, sem passar por cima do título nem do indicador de estado e da bateria. O limite deve ser responsivo e não um valor fixo: o título da visão ("Controles") muda de tamanho conforme o idioma (hoje português e inglês, com outros possíveis no futuro), então o limite não pode depender da largura de uma palavra específica nem de um número fixo de caracteres; deve acompanhar a largura disponível do bloco do cabeçalho e se adaptar ao tamanho do título em cada idioma e da janela. Confirmar o comportamento no Figma e validar com os idiomas disponíveis. O nome completo deve continuar acessível (por exemplo, nome acessível e visível nas Configurações). Considerar também dispositivo desconectado e dispositivos de categorias diferentes (headset, teclado e demais), mantendo o componente independente de categoria, conforme a arquitetura do projeto. Depende da REF-020 para que o nome possa ser editado de fato, e se relaciona com a REF-033 (remoção da variante do cabeçalho) e com a REF-035 (cabeçalho unificado, que também deve usar este nome no teclado, hoje escrito como constante na página de iluminação).
- **Critérios de aceite:**
  - O título no cabeçalho de Controles é o nome de exibição global do periférico, idêntico ao exibido na Home e nas Configurações.
  - Ao editar o nome, o cabeçalho (e as demais telas) é atualizado imediatamente e a preferência persiste após reiniciar o aplicativo.
  - Ao adicionar um novo dispositivo, o cabeçalho exibe o nome desse dispositivo sem alteração de código específica do modelo.
  - Não restam nomes de modelo fixos nos cabeçalhos e subtítulos compartilhados.
  - Um nome longo é truncado com reticências de forma responsiva, sem quebrar o layout nem ocultar o título, o estado ou a bateria, e o comportamento se mantém ao trocar de idioma (título maior ou menor) e ao redimensionar a janela; o nome completo permanece acessível.
  - Dispositivo desconectado e diferentes categorias são tratados sem quebra de layout, e a identidade do dispositivo não é afetada.
- **Justificativa:** Ter um título único, editável e consistente em todo o sistema, e um cabeçalho que funcione para qualquer periférico atual ou futuro.
- **Evidência:** Captura enviada pelo usuário na conversa e leitura do código em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-037 — Investigar o estado de iluminação desconhecido e os controles bloqueados no efeito Corrida das Sombras

- **Data:** 13/12/2026
- **Status:** Pendente — investigação de comportamento
- **Área:** Teclado / Iluminação / Interruptor de iluminação
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Em vários momentos, na tela de Iluminação do teclado, o interruptor de ligar e desligar a iluminação é substituído pela mensagem "Estado da iluminação desconhecido", que o usuário percebe como um erro. Segundo o usuário, enquanto a mensagem aparece, a interface não permite desligar a iluminação, mudar a velocidade do efeito nem o brilho, e também não permite alterar a direção do efeito (para cima ou para baixo). O problema ocorre especificamente com um único efeito, atualmente o Corrida das Sombras; os demais efeitos não apresentam o comportamento. Isso reduz o escopo da investigação a esse efeito. Leitura inicial do código e da documentação de testes: a mensagem é exibida quando a interface não consegue afirmar se a iluminação está ligada ou desligada, por pelo menos duas razões previstas: (1) a leitura do teclado não está disponível (por exemplo, teclado desconectado ou fora do modo em que há leitura); (2) o teclado informa brilho zero no efeito Sólido, caso em que, pelas regras atuais, aceso ou apagado permanece desconhecido até a validação da escrita de brilho nesse efeito (etapa 07.5 da bancada). Nesse segundo caso, a regra deliberadamente evita afirmar ligado ou desligado sem evidência. Leitura inicial da documentação do teclado (REDRAGON_VATA_PRO.md e DEVICE_CAPABILITIES.md): para o Corrida das Sombras estão liberadas a seleção do efeito e a escrita da direção (valores ff e 00), mas a documentação registra que o sentido físico da direção é inconclusivo e que a direção é condicional (o ensaio visual do sentido está pendente), o que pode explicar o bloqueio dela; já o brilho validado cobre Spectrum e Sólido (e valores específicos na Passagem Dupla) e a velocidade validada cobre o Spectrum; portanto, para o Corrida das Sombras o brilho, a velocidade e o desligamento podem estar bloqueados por falta de validação, e não por falha. Esta é uma hipótese a confirmar, não uma causa comprovada.
- **Comportamento desejado:** Fazer o Corrida das Sombras funcionar de fato: desligar e ligar a iluminação, alterar velocidade, brilho e direção (para cima e para baixo), com o estado de iluminação conhecido quando houver evidência. O objetivo do usuário é a funcionalidade completa e não uma mensagem explicando que o recurso está em validação. Se o bloqueio for apenas falta de validação, o caminho é concluir a validação em bancada desses controles e liberá-los em seguida, em vez de apenas documentar o motivo. A explicação na interface só deve ser o recurso final para o que comprovadamente não puder funcionar (limitação do teclado ou do protocolo), com a razão concreta e visual de informação, não de erro. Quando houver evidência suficiente para afirmar o estado, o interruptor deve ser exibido; quando não houver, a mensagem deve dizer a razão concreta (por exemplo, teclado desconectado, leitura indisponível, brilho em zero no efeito atual) em vez de um aviso genérico, com visual de informação e não de erro.
- **Diretrizes de investigação:** Começar pelo Corrida das Sombras: reproduzir com esse efeito e comparar com os demais efeitos, verificando o que a leitura retorna (brilho, velocidade, estado aceso ou apagado), quais domínios estão liberados para ele e se o bloqueio dos controles decorre de falta de validação ou de uma falha. Reproduzir as ocorrências e identificar, para cada uma, qual condição disparou a mensagem (teclado desconectado, ausência de leitura, brilho zero no Sólido, brilho fora do domínio ou outra); levantar com o usuário quando ela aparece com mais frequência (por exemplo, ao apagar a iluminação pelo teclado, ao conectar ou ao abrir a tela). Confirmar se a mensagem aparece também em situações em que a leitura é suficiente para afirmar o estado, o que indicaria uma regressão. Distinguir estado desconhecido, desconectado e iluminação apagada com evidência. Não afirmar ligado ou desligado sem evidência, não liberar escrita ou controles que dependam de validação física pendente (a liberação de brilho, velocidade, direção ou desligamento no Corrida das Sombras depende de validação em bancada e de autorização; o refinamento deve planejar e propor essa validação como parte do trabalho para que a funcionalidade seja liberada, sem executar ensaios físicos automaticamente), não reaplicar nem gravar configurações no teclado, e respeitar os gates de bancada vigentes (DEVICE_CAPABILITIES.md e TESTING.md).
- **Critérios de aceite:**
  - A causa do bloqueio no Corrida das Sombras foi identificada e documentada (falta de validação, limitação do protocolo ou falha), assim como qualquer outra situação em que a mensagem aparece.
  - Com o Corrida das Sombras ativo, é possível desligar e ligar a iluminação e alterar velocidade, brilho e direção (para cima e para baixo), sem efeitos indevidos nos demais controles, após a validação em bancada autorizada.
  - Apenas para algo que comprovadamente não possa funcionar, a interface informa a razão concreta e o próximo passo, e a limitação é documentada.
  - Quando o estado for realmente desconhecido, a mensagem informa a razão concreta, em linguagem simples, e não é apresentada como erro; porém a prioridade é eliminar a causa para que ela deixe de aparecer no Corrida das Sombras.
  - Quando o estado puder ser afirmado com evidência, o interruptor é exibido e funciona conforme as regras existentes; sem evidência, nenhum estado é afirmado.
  - Nenhuma escrita física ou liberação de controle não validado ocorre em decorrência da mudança; textos localizados e acessíveis nos dois idiomas.
  - Se a ocorrência decorrer de uma limitação ainda não validada (por exemplo, o brilho zero no Sólido), a limitação é documentada e o próximo passo de validação, registrado.
- **Justificativa:** Reduzir a percepção de falha e dar ao usuário informação clara sobre o estado da iluminação, mantendo a regra de não afirmar o que não é comprovado.
- **Evidência:** Observação direta durante o uso (mensagem "Estado da iluminação desconhecido" exibida em vários momentos, com brilho, velocidade, direção e desligamento bloqueados, no efeito Corrida das Sombras) e leitura do código e do TESTING.md em 13/12/2026. Sem captura específica; as duas capturas enviadas junto com essa mensagem eram dos cabeçalhos de Controles e do Equalizador, já tratados na REF-035 e na REF-036.

### REF-039 — Evitar que o brilho em zero apague a iluminação e trave a edição

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Teclado / Iluminação / Controle de brilho e interruptor de iluminação
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Ao mover o controle de brilho até zero, a iluminação é desativada e os controles ficam bloqueados, sem permitir editar novamente na própria tela. Leitura inicial do código: nos efeitos Spectrum e Sólido, onde isso foi observado no teclado, o brilho zero apaga a iluminação (regra do catálogo do núcleo, `zeroTurnsOff`); a tela passa a tratar a iluminação como apagada, mostra o interruptor desligado e bloqueia os demais controles. Para religar, é preciso usar o interruptor, que restaura o último brilho positivo. Nos demais efeitos, o zero é só um nível.
- **Comportamento desejado:** Resolver de uma das duas formas, com a primeira como preferida pelo usuário:
  1. **Opção preferida:** remover o zero do controle de brilho, de modo que o mínimo seja 1; para apagar a iluminação, o usuário usa apenas o interruptor de iluminação. O brilho nunca chega a zero pelo controle, e portanto o controle nunca trava.
  2. **Alternativa:** permitir mover o brilho até zero e manter o interruptor de iluminação ativo, com os controles editáveis. Ressalva: nos efeitos em que o zero comprovadamente apaga o teclado, essa opção faria a interface mostrar a iluminação como ligada com o teclado apagado, contrariando a regra de não afirmar o que não é comprovado; só seria viável com validação em bancada.
- **Diretrizes de implementação:** Decidir pela opção 1 salvo evidência em contrário. O domínio do controle (de 1 ao máximo) deve ser definido a partir da validação existente de cada efeito, sem inventar valores, e o desligar pelo interruptor deve continuar funcionando, preservando o último brilho para a restauração ao religar. Tratar os valores de brilho zero que cheguem da leitura do teclado (por exemplo, o teclado apagado pelos controles físicos ou o Sólido com brilho 0, ver REF-037) sem quebrar a interface: exibir o estado de forma coerente e permitir religar. Preservar a gravação e as salvaguardas existentes; não gravar nem reaplicar configurações físicas por causa dessa mudança, e qualquer ensaio físico depende dos gates e da autorização vigentes. Avaliar o comportamento nos efeitos em que o zero é apenas um nível. Verificar a coerência com a prévia (apagada ou acesa) e com os rótulos do controle, e se o Figma define o intervalo do controle de brilho.
- **Critérios de aceite:**
  - Pelo controle de brilho não é possível chegar a um estado que apague a iluminação e trave a edição; o mínimo selecionável é 1 (opção 1), ou o controle permanece editável em zero com o interruptor ativo (opção 2, se validada).
  - O interruptor de iluminação desliga e liga a iluminação, restaurando o último brilho positivo ao religar.
  - Quando a leitura do teclado trouxer brilho zero, a interface mostra um estado coerente e permite voltar a editar ou religar, sem ficar bloqueada.
  - A prévia e o interruptor permanecem coerentes com o estado, e nenhuma escrita física ou afirmação sem evidência ocorre em decorrência da mudança.
  - Validado nos efeitos com brilho liberado, nos dois temas e nos dois idiomas.
- **Justificativa:** Evitar que um gesto comum no controle de brilho deixe a tela bloqueada e dar uma regra simples: o brilho regula a intensidade e o interruptor liga ou desliga.
- **Evidência:** Observação direta durante o uso e leitura do código em 13/12/2026; sem captura específica nesta referência.

### REF-041 — Ampliar o catálogo de efeitos de iluminação do teclado e validar seus controles

- **Data:** 13/12/2026
- **Status:** Pendente — investigação e validação em bancada
- **Área:** Teclado / Iluminação / Catálogo de efeitos (seletor de efeito e controles de cada efeito)
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** O seletor de efeitos do teclado oferece apenas quatro efeitos (Spectrum, Sólido, Corrida das Sombras e Customizável), e, segundo o usuário, dois deles ainda não estão totalmente corretos (ver REF-037 para o Corrida das Sombras e o editor do Customizável, com edição individual de teclas ainda restrita). A documentação do teclado (diagnosticos/redragon/MATRIZ_EFEITOS.md e REDRAGON_VATA_PRO.md) registra que o configurador oficial expõe 19 efeitos (identificadores 1 a 18 e 20; o 19 não existe e não deve ser oferecido), com controles diferentes por efeito: brilho (B), velocidade (V), direção (D), cor global (C) e paleta (P). Grande parte desses efeitos aparece na matriz como estática (nome e fluxo extraídos do pacote oficial) e com escrita no Linux e persistência ainda pendentes de validação.
- **Comportamento desejado:** Disponibilizar no sistema os efeitos de iluminação do teclado que o configurador oficial oferece, com todos os controles de cada um funcionando e validados: direção, cor, velocidade, brilho, paleta e demais, conforme o efeito. Os efeitos devem ser adicionados de forma gradual, cada um só depois de ter seus controles validados em bancada, garantindo que o que a interface oferece realmente funcione, em vez de listar efeitos incompletos.
- **Documentação existente no repositório (verificada em 13/12/2026):** a matriz de efeitos (diagnosticos/redragon/MATRIZ_EFEITOS.md) cobre os 19 efeitos oficiais, com controles, domínios e lacunas por efeito; o plano de validação de iluminação (diagnosticos/redragon/testes/PLANO_ILUMINACAO.md) define a ordem de ensaio (brilho, seleção de efeitos, velocidade, direção, cor, paleta, cor por tecla); o plano de representação visual (RGB_EFFECT_PREVIEW.md, seção "Plano de representação dos 19 efeitos") relaciona cada efeito a uma proposta de prévia e às medições que faltam; e o procedimento de captura USB (diagnosticos/redragon/capturas/PROCEDIMENTO.md) descreve como capturar e isolar eventos. Os arquivos de captura em si não estão no repositório (a pasta de capturas é ignorada pelo Git, por serem privados). Situação por efeito conforme a matriz: 10 efeitos já tiveram o identificador lido na própria unidade (1, 4, 5, 6, 8, 11, 12, 13, 16 e 20) e 9 constam apenas como estáticos (extraídos do pacote oficial: 2, 3, 7, 9, 10, 14, 15, 17 e 18); a escrita no Linux está confirmada somente para Spectrum (4), Sólido (6), Corrida das Sombras (12) e Customizável (20), mais o brilho na Passagem Dupla (16), e a persistência está pendente na maioria. É possível que a contagem de "mais de 10 efeitos" mencionada pelo usuário corresponda aos 10 já lidos na unidade.
- **Diretrizes de investigação e implementação:** Usar a matriz de efeitos como base (controles por efeito, domínios, evidências e lacunas) e priorizar os efeitos por facilidade e relevância de validação. Validar um efeito por vez: seleção, cada parâmetro aplicável (brilho, velocidade, direção, cor, paleta), leitura de volta, resposta visual e persistência, mantendo os gates de bancada, a autorização do usuário para qualquer ensaio físico e as salvaguardas vigentes (DEVICE_CAPABILITIES.md, TESTING.md e RELEASE_POLICY.md); não rodar diagnósticos físicos automaticamente, não oferecer o identificador 19 e preservar códigos lidos sem rótulo reconhecido como desconhecidos. Tratar os domínios oficiais dos parâmetros (a matriz indica brilho e velocidade de 0 a 25 no configurador, enquanto o firmware pode distinguir menos níveis) de modo coerente com a REF-040, que padroniza os controles de nível em escala percentual normalizada, e com a REF-039 (brilho mínimo e apagar pelo interruptor). Tratar a representação visual (prévia) de cada efeito conforme a estratégia de prévia (RGB_EFFECT_PREVIEW.md) e a REF-038, sem textos explicativos desnecessários. Para a interface do seletor com muitos efeitos (organização, rolagem, agrupamento, destaque do selecionado), definir o design no Figma antes de implementar, com o Foundations. Cada efeito liberado deve entrar no catálogo do núcleo com seus domínios e regras (por exemplo, se o brilho zero apaga), sem lógica específica espalhada na interface.
- **Critérios de aceite:**
  - A lista de efeitos a liberar e a ordem de validação estão definidas, com o estado de validação de cada um registrado.
  - Cada efeito oferecido no seletor tem todos os seus controles aplicáveis (brilho, velocidade, direção, cor e paleta) funcionando e validados em bancada, com leitura de volta e resposta visual confirmadas, e sem efeitos indevidos nos demais controles.
  - Nenhum efeito é liberado sem validação; o identificador 19 não é oferecido e códigos desconhecidos são preservados.
  - Os dois efeitos atuais ainda incorretos são corrigidos (ver REF-037) ou têm o motivo documentado.
  - O seletor com mais efeitos segue um design aprovado no Figma, nos dois temas e nos dois idiomas, e a documentação do teclado e os testes de regressão são atualizados.
- **Dependências e referências:** REF-037 (Corrida das Sombras), REF-038 (avisos da prévia), REF-039 (brilho e interruptor), REF-040 (controles de nível em percentual) e, para o design do seletor, uma etapa de prototipação no Figma.
- **Justificativa:** Entregar a variedade de efeitos já levantada e documentada, com a garantia de que tudo o que for oferecido funciona.
- **Evidência:** Relato do usuário durante o uso (quatro efeitos disponíveis, dois deles incompletos; vários efeitos já capturados) e leitura da documentação do teclado em 13/12/2026, que lista 19 efeitos oficiais (10 lidos na unidade e 9 apenas estáticos). A validação de cada efeito deve ser levantada e atualizada na investigação.

### REF-044 — Auditar textos das Preferências e Identificação dos dispositivos: texto fixo ou dado dinâmico

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Telas de Configurações dos dispositivos (Identificação e Preferências) do headset e do teclado; futuros periféricos (mouse etc.)
- **Categoria:** Lógica e comportamento funcional (com impacto em interface)
- **Comportamento atual:** Leitura inicial do código (não confirmada como defeito): na tela do headset (src/features/astro/page.tsx) parte das informações vem do estado lido do dispositivo (firmware do headset e da base, porta USB), mas outras estão escritas como texto fixo no código: "ASTRO Gaming · Gen 4 · PC/Xbox", "Headset A00085 · Base A00087", "USB na base · Rádio no headset" e o ID USB "9886:002c"; o número de série aparece como indisponível. No equalizador há texto fixo semelhante ("ASTRO A50 Wireless · Gen 4"). No teclado, as linhas de Identificação vêm de uma função (identificationRows) e o texto de resumo de identitySummary; em Preferências, o layout e o formato dependem de opções em lista fixa (ABNT2, Full Size). A tela de dados do app tem "ABNT2 · Full Size" fixo. A distinção entre o que é fixo e o que é lido não está documentada.
- **Comportamento desejado:** Todo texto que descreva uma propriedade do dispositivo na área de Preferências e Identificação deve ser modular e derivado do estado real do dispositivo, e não uma string escrita à mão. Por exemplo: versão de firmware, porta USB (que muda ao trocar o cabo de porta), ID USB, tipo de conexão, geração, plataforma e número de série devem refletir o que foi lido e acompanhar mudanças (atualização de firmware, troca de porta, troca de unidade). Quando o dado não estiver disponível, mostrar o estado de indisponibilidade padrão, sem valor presumido. A mesma regra vale para o headset, o teclado e os periféricos futuros (mouse etc.).
- **Fluxo:** (1) Levantar todos os textos das telas de Identificação e Preferências de cada dispositivo e classificar cada um como fixo (rótulo da interface), derivado de dados lidos ou constante de modelo; (2) listar os textos que descrevem o dispositivo mas estão fixos e definir a origem de cada dado (leitura do dispositivo, catálogo de modelo ou capacidade); (3) registrar o resultado e propor as correções, sem implementar antes da aprovação; (4) implementar de forma que um novo periférico use o mesmo mecanismo, sem textos específicos por modelo dentro da tela.
- **Diretrizes:** Rótulos de interface continuam como texto traduzível (i18n); valores que descrevem o dispositivo vêm do dado lido e são formatados na tela, com unidade e idioma. Não inventar nem presumir valor quando o dado estiver indisponível. Atualizar a tela quando o dado mudar (por exemplo, ao reconectar em outra porta ou após atualizar o firmware), sem exigir reiniciar o app. Está ligada à REF-034 e à REF-035 (título dinâmico) e à REF-033 (texto "Gen 4 · PC/Xbox" no cabeçalho); manter a coerência com os critérios de nome dinâmico dessas referências. Usar somente cores, tamanhos e espaçamentos do Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65) caso algum ajuste visual seja necessário.
- **Critérios de aceite:**
  - Existe um levantamento, por dispositivo, que classifica cada texto das telas de Identificação e Preferências como rótulo fixo ou dado dinâmico, e a revisão foi validada com o usuário.
  - Nenhum valor que descreva o dispositivo (firmware, porta USB, ID USB, conexão, geração, plataforma, número de série) fica escrito à mão na tela; todos vêm do estado lido ou do catálogo do modelo.
  - Trocar a porta USB ou atualizar o firmware muda o valor exibido, sem reiniciar o app.
  - Dado indisponível mostra o estado de indisponibilidade padrão.
  - Um periférico novo reaproveita o mesmo mecanismo sem texto específico por modelo.
  - Funciona nos dois idiomas e nos dois temas.
- **Justificativa:** Garantir que a interface mostre sempre a realidade do dispositivo e funcione para qualquer periférico atual ou futuro, sem valores desatualizados escritos no código.
- **Evidência:** Pedido do usuário durante o uso e leitura inicial do código em 13/12/2026; sem captura específica.

### REF-045 — Investigar a imagem do teclado ausente em uma sessão do aplicativo

- **Data:** 16/12/2026
- **Status:** Pendente — investigação de falha intermitente
- **Área:** Home / Configurações do dispositivo / Imagens dos periféricos
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Na primeira abertura do `npm run preview` depois de uma nova compilação (branch da REF-001, canal Dev, demonstração), o cartão do Redragon VATA PRO na Home mostrou o nome e o estado, mas a área da imagem ficou vazia, com o espaço reservado. A imagem também faltou nas Configurações do teclado e não voltou com hover, troca entre grade e lista ou redimensionamento da janela. Em cerca de dez aberturas seguintes não se repetiu, e o usuário nunca a tinha visto na `main`.
- **Comportamento desejado:** A imagem do periférico aparece em todas as telas que a usam, em qualquer abertura do aplicativo. Se o recurso não puder ser carregado, a interface não fica com uma área vazia sem explicação.
- **Diretrizes de investigação:** O arquivo estava na build (`dist/assets/keyboard-demo-*.webp`) e a REF-001 não alterou a imagem, o cartão nem as Configurações. Como a falha atingiu duas telas na mesma sessão, a suspeita é uma falha de carga ou de decodificação do recurso que o WebKit manteve para aquela URL, e não um erro de pintura de um cartão; o protocolo de recursos do Tauri na primeira abertura após a compilação, a decodificação de WebP com a renderização acelerada do WebKitGTK 2.54 e o atributo `decoding="async"` são hipóteses, não causas confirmadas. O WebKitGTK por software (offscreen) carregou e pintou a imagem em cinco aberturas. Registrar o erro do elemento (`error`, `naturalWidth`) quando ocorrer, para distinguir falha de carga de falha de pintura, sem depender de reprodução no hardware.
- **Critérios de aceite:** Causa identificada ou, se não reproduzível, instrumentação mínima que registre a falha de carga da imagem; nenhuma regressão no carregamento das imagens do headset e do teclado nas duas visões da Home e nas Configurações, nos dois temas.
- **Evidência:** Captura do usuário em 16/12/2026 (cartão do teclado sem imagem, com foco visível); journal do usuário sem registros do preview; não reproduzida depois.

## Prototipação e Design System (Figma)

Mudanças que requerem definição ou revisão visual no Figma antes da implementação. Após aprovação do protótipo, executar as alterações de código vinculadas à mesma referência.

### REF-002 — Padronizar os tooltips com a identidade visual do Alloy Engine

- **Data:** 11/12/2026
- **Status:** Pendente
- **Área:** Componentes compartilhados / barras laterais
- **Categoria:** Interface, usabilidade e Design System
- **Comportamento atual:** Os tooltips dos controles e menus, como os botões da barra lateral de periféricos (Áudio, Microfone, Equalização e Iluminação), são úteis, mas apresentam uma aparência pouco integrada à interface do Alloy Engine, semelhante à de um tooltip nativo do GTK. A origem técnica desse estilo ainda precisa ser confirmada.
- **Comportamento desejado:** Prototipar no Figma um componente de tooltip personalizado e reutilizável, alinhado ao Design System do Alloy Engine. Após a aprovação visual, implementá-lo de maneira consistente nos locais em que os tooltips são úteis, especialmente nas barras laterais contextuais dos periféricos.
- **Fluxo:** (1) Prototipar o tooltip reutilizável no Figma; (2) aprovar o design; (3) implementar o componente e suas regras de posicionamento e acessibilidade; (4) validar a interface. A implementação depende da aprovação do protótipo.
- **Diretrizes visuais:** Respeitar a tipografia, as cores, o contraste, os espaçamentos e os arredondamentos do Design System nos temas claro e escuro. Definir posicionamento e comportamento de aparecimento e desaparecimento no protótipo.
- **Posicionamento:** Manter o tooltip integralmente dentro da área visível da janela. Quando não houver espaço suficiente no lado preferencial, reposicioná-lo para outro lado ou ajustar sua posição. Considerar bordas, cantos, redimensionamento e janelas pequenas, evitando cortes por contêineres internos.
- **Acessibilidade:** Preservar os nomes acessíveis dos controles e permitir que a informação útil também esteja disponível durante a navegação por teclado. O tooltip não deve bloquear cliques ou deslocar os elementos da interface.
- **Critérios de aceite:**
  - O componente foi prototipado no Figma e aprovado antes da implementação.
  - Os tooltips úteis seguem uma aparência consistente nos dois temas.
  - Os botões das barras laterais dos periféricos continuam apresentando seus rótulos ao passar o cursor.
  - Os tooltips permanecem legíveis e não são cortados nas bordas ou nos cantos da janela, inclusive em 800 × 600.
  - Os tooltips redundantes dos cartões da Home continuam removidos, conforme REF-001; não reintroduzi-los com o novo componente.
- **Justificativa:** Preservar as informações contextuais úteis, melhorar a consistência visual e evitar problemas de posicionamento.
- **Evidência:** Observação direta durante o uso; origem técnica do tooltip atual não verificada.

### REF-009 — Prototipar o menu de contexto personalizado do Alloy Engine

- **Data:** 11/12/2026
- **Status:** Pendente
- **Área:** Componentes compartilhados / toda a interface
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** Ao clicar com o botão direito na interface, aparece um menu de contexto cuja aparência é semelhante à do GTK padrão. A origem técnica desse menu ainda precisa ser confirmada.
- **Comportamento desejado:** Criar no Figma um componente de menu de contexto próprio, reutilizável e coerente com a identidade visual do Alloy Engine, com variantes para os temas claro e escuro. Após aprovação visual e definição das regras funcionais, utilizá-lo nos contextos apropriados da interface, em substituição ao menu padrão onde aplicável.
- **Diretrizes visuais:** Utilizar os tokens de cor, tipografia, espaçamento, bordas e arredondamentos do Design System. Prever estados normal, hover, foco e desabilitado e separadores quando pertinentes. Todas as ações das duas variantes devem incluir ícones da biblioteca Lucide, já utilizada pelo Alloy Engine, à esquerda dos respectivos rótulos. Manter dimensões, espessura dos traços, alinhamento, espaçamento e cores coerentes com os demais ícones do Design System nos dois temas. Referências iniciais: `ArrowLeft` (Voltar), `RefreshCw` (Recarregar) e `Copy` (Copiar), reutilizando o ícone existente da seta de retorno quando aplicável. Prototipar as duas variantes de menu de contexto descritas abaixo; nenhuma delas é um submenu.
- **Diretrizes de interação:** Prever posicionamento junto ao cursor, ajuste de posição nas bordas e cantos da janela, fechamento ao clicar fora ou pressionar Escape e navegação por teclado, preservando a acessibilidade.
- **Variantes e ações:**
  - **Menu de contexto geral:** apresentar `Voltar`, que reutiliza a ação da seta de retorno existente e navega para a tela anterior, e `Recarregar`, que recarrega a tela atual. A ação Voltar deve respeitar a disponibilidade real de retorno, sem inventar um destino quando não houver tela anterior.
  - **Menu de contexto de texto selecionado:** ao clicar com o botão direito sobre um texto selecionado, apresentar exclusivamente `Copiar`, copiando a seleção para a área de transferência. Trata-se de um menu de contexto independente, não de um submenu do menu geral.
- **Fluxo:** (1) Prototipar ambas as variantes no Figma nos dois temas; (2) obter aprovação visual; (3) implementar as ações e validar as regras de disponibilidade.
- **Critérios de aceite da prototipação:** O componente possui variantes clara e escura, estados visuais coerentes com o restante da interface e especificação de posicionamento e interação básica. As duas variantes apresentam as ações especificadas, cada uma acompanhada de um ícone Lucide consistente com o sistema, e o design é aprovado antes de qualquer implementação. Na implementação posterior, validar o retorno equivalente à seta, o recarregamento e a cópia exclusiva do texto selecionado.
- **Limites:** Registrar a prototipação e as ações acordadas para implementação posterior. Não definir outras ações ou contextos sem aprovação. A correção funcional do recarregamento é tratada separadamente na REF-011; o comportamento de Voltar sem histórico deve ser validado durante o refinamento. Não alterar código ou Figma no momento do registro.
- **Justificativa:** Evitar a aparência de um componente externo ao Alloy Engine e estabelecer um padrão visual reutilizável para menus de contexto atuais e futuros.
- **Evidência:** Observação direta durante o uso; origem técnica não verificada.

### REF-013 — Reorganizar as ações dos slots de memória do headset em um menu de contexto

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** Os botões `Ativar slot`, `Aplicar bandas temporariamente` e `Renomear slot temporariamente` ficam em uma barra abaixo dos três cartões de memória física, ao lado do seletor `Slot de destino`. Essa organização ocupa espaço adicional e separa as ações dos slots aos quais se referem.
- **Comportamento desejado:** Prototipar no Figma um menu de contexto associado a cada cartão de memória do headset, com acionador de três pontos (`...`) em cada cartão, seguindo o menu de contexto dos presets de fábrica já existente na mesma tela, contendo as três ações existentes. Avaliar também o acesso por botão direito de forma consistente com os presets. Após aprovação visual, mover essas ações para o menu e remover a barra de ações redundante, sem perder funcionalidades.
- **Diretrizes visuais:** Utilizar como referência visual e de interação prioritária o menu de contexto dos presets de fábrica já prototipado e presente no equalizador (acionador de três pontos, menu ancorado ao botão, ícones à esquerda dos rótulos, bordas e estados de foco). Reutilizar o componente existente se compatível; não depender da criação do menu geral da REF-009 nem exigir que ambos sejam idênticos. Avaliar compartilhamento de estilos apenas quando preservar o padrão existente. Manter ícones Lucide, variantes clara e escura, estados normal, hover, foco e desabilitado, posicionamento sem cortes e acesso por teclado.
- **Diretrizes funcionais:** A ação deve operar sobre o slot associado ao menu, com identificação inequívoca do destino. Validar a relação com o seletor `Slot de destino`, a inspeção de memória e a seleção atual antes de remover ou reorganizar outros controles. Diferenciar o slot selecionado, o slot ativo e o destino de escrita. Preservar as restrições existentes, inclusive a indisponibilidade de renomeação quando não for segura, e explicar a razão da indisponibilidade. Abrir ou fechar o menu não deve alterar o hardware. Não confundir operações temporárias com gravação persistente; manter as confirmações, validações e salvaguardas vigentes. As ações `Ler memória` (REF-012) e `Gravar no headset` não fazem parte desta mudança.
- **Fluxo:** (1) Prototipar a organização no Figma; (2) obter aprovação visual; (3) implementar a reorganização; (4) validar a correspondência entre ações, slots e estados físicos.
- **Critérios de aceite:**
  - Cada um dos três cartões possui um acionador de três pontos e um menu de contexto com `Ativar slot`, `Aplicar bandas temporariamente` e `Renomear slot temporariamente`, respeitando a disponibilidade real de cada ação.
  - A barra inferior deixa de conter esses três botões, sem perda de informação ou de funcionalidades necessárias.
  - Nenhuma ação é aplicada ao slot errado; seleção visual e slot em uso continuam distinguíveis.
  - O menu segue o padrão visual e de interação do menu de contexto dos presets de fábrica, nos dois temas; a REF-009 não é uma dependência obrigatória.
  - As operações mantêm suas garantias de segurança e sua natureza temporária ou persistente conforme as especificações existentes.
- **Justificativa:** Reduzir a poluição visual e aproximar as ações do respectivo slot de memória.
- **Evidência:** Captura `image(20261212-032201).webp`, mostrando os três cartões de memória e a barra de ações inferior. Captura complementar `image(20261212-032402).webp`: menu existente dos presets de fábrica, acionado pelos três pontos, com as ações Duplicar e Exportar; esta é a referência visual prioritária, não uma indicação de que essas ações devam ser copiadas para os slots. A necessidade de manter ou adaptar o seletor de destino deve ser avaliada no refinamento.

### REF-015 — Redesenhar o controle de ativação da medição do microfone

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Microfone / Nível de entrada
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** O botão `Ativar medição` do nível de entrada do microfone é visualmente discreto, tornando difícil perceber que a medição pode ser ativada por esse controle.
- **Comportamento desejado:** Prototipar no Figma um controle mais evidente e intuitivo para ativar e desativar a medição do nível de entrada. Avaliar um toggle alinhado ao Design System ou outra solução que comunique claramente a ação e seu estado. A escolha visual permanece aberta até aprovação do protótipo.
- **Diretrizes visuais e funcionais:** Distinguir claramente os estados ativo e inativo, com rótulo legível e posicionamento associado ao medidor. Manter consistência nos temas claro e escuro e prever foco, navegação por teclado e indisponibilidade. Preservar o funcionamento e as permissões atuais da medição; não confundir ativação do medidor com ativação, mute ou ajuste de ganho do microfone, nem introduzir captura automática de áudio.
- **Fluxo:** (1) Revisar o controle existente e prototipar a alternativa no Figma; (2) obter aprovação visual; (3) implementar; (4) validar estados e comportamento nos dois temas.
- **Critérios de aceite:** O controle é facilmente identificável sem depender de hover; é possível reconhecer se a medição está ativa ou inativa e acioná-la de modo acessível; a aparência segue o Design System e as regras existentes de medição são preservadas. O protótipo deve ser aprovado antes da implementação.
- **Justificativa:** Melhorar a descoberta da função e a clareza do estado de medição.
- **Evidência:** Observação direta relatada durante o uso; sem captura específica nesta referência.

### REF-017 — Simplificar a inspeção de memória (Gravado e Ativo)

- **Data:** 12/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** A seção Memória do headset apresenta um seletor `Inspecionar` com as opções `Gravado` e `Ativo`. A diferença entre as opções e o efeito da seleção sobre os dados exibidos não são claros para o usuário.
- **Investigação prévia:** Consultar a implementação e as especificações do adaptador ASTRO para confirmar o significado de ambos os estados, as diferenças entre os dados persistidos e os efetivamente aplicados (se essa for a distinção real), e a relação com cada slot, a ativação e as operações temporárias. Não presumir a semântica apenas pelos rótulos. Verificar se a escolha manual é realmente necessária.
- **Comportamento desejado:** Simplificar a apresentação da memória para que o usuário compreenda o que está visualizando sem precisar conhecer detalhes internos do protocolo. Avaliar a remoção do seletor se a distinção puder ser apresentada de forma inequívoca por outro meio; caso seja indispensável, propor rótulos mais claros e/ou indicação contextual dos estados.
- **Diretrizes visuais e funcionais:** Prototipar a solução no Figma, nos temas claro e escuro, considerando a reorganização dos slots (REF-013) e o carregamento automático das memórias (REF-012). Não ocultar diferenças relevantes entre dados confirmados, alterações temporárias e dados persistentes. Preservar a capacidade de inspeção e as salvaguardas de leitura e escrita; a mudança de apresentação não deve ativar slots, aplicar bandas ou gravar configurações automaticamente.
- **Fluxo:** (1) Confirmar a semântica e a necessidade do seletor; (2) prototipar a simplificação; (3) obter aprovação visual e funcional; (4) implementar e testar.
- **Critérios de aceite:** O usuário consegue identificar quais dados está visualizando e, quando relevante, distinguir o estado ativo do gravado sem ambiguidade. Se o seletor permanecer, sua finalidade é clara; se for removido, não há perda de informação ou funcionalidade necessária. A solução é consistente nos dois temas e preserva as restrições de segurança.
- **Justificativa:** Reduzir a complexidade da interface do equalizador e evitar confusão entre os estados de memória.
- **Evidência:** Capturas `image(20261212-033236).webp` e `image(20261212-033243).webp`, mostrando as opções Gravado e Ativo do seletor Inspecionar. O significado técnico das opções ainda não foi confirmado.

### REF-026 — Prototipar e ligar as notificações do sistema às configurações de Notificações

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Notificações do sistema (fora da janela) / Configurações / Notificações
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** Nas Configurações, a seção Notificações já oferece as preferências Notificar bateria baixa, Conexão e desconexão e Erros de comunicação, e a especificação (APP_SETTINGS.md) define suas regras. Porém, pela própria documentação do projeto, a emissão das notificações do sistema e a persistência dos episódios com telemetria real ainda aguardam integração, e os cenários simulados não notificam a sessão. Não há protótipo no Figma de como essas notificações aparecem para o usuário fora do aplicativo; o que foi observado é que avisos como bateria acabando, dispositivo desconectado ou erro não surgem como pop-up do sistema quando o usuário não está usando o aplicativo.
- **Comportamento desejado:** Que as notificações apareçam como pop-ups do sistema mesmo com o aplicativo fora de uso (janela oculta ou em segundo plano), com um design definido para elas, cada tipo ligado ao seu interruptor:
  - **Conexão e desconexão:** notificar quando o dispositivo conectar ou desconectar, somente com o interruptor ativado.
  - **Erros de comunicação:** notificar falhas relevantes, somente com o interruptor ativado.
  - **Bateria baixa:** notificar conforme a chave global Notificar bateria baixa, o limiar padrão e a política individual por dispositivo (Usar padrão global, Personalizar, Desativar).
  Ativar ou desativar cada preferência deve ligar ou suspender imediatamente o respectivo tipo de notificação.
- **Fluxo:** (1) Confirmar a documentação existente e prototipar no Figma o conteúdo e a apresentação de cada tipo de notificação, nos casos de bateria baixa, conexão, desconexão e erro de comunicação; (2) aprovar o design; (3) implementar a emissão e ligar cada tipo à sua preferência; (4) validar com telemetria e eventos reais. A implementação depende da aprovação do protótipo e da integração de telemetria real prevista.
- **Diretrizes de design:** Definir título, texto, ícone e identificação do dispositivo para cada tipo, com diferenciação clara entre bateria, conexão, desconexão e erro, em português e inglês, e comportamento de urgência coerente com a gravidade. Observação importante: as notificações do desktop são desenhadas pelo serviço de notificações da sessão (conforme a especificação, que adota as notificações do desktop do freedesktop), de modo que o protótipo deve definir conteúdo, ícones, textos e ações dentro do que esse serviço permite; a aparência do pop-up em si pode variar conforme o ambiente (por exemplo, Hyprland). Uma janela de aviso própria, desenhada pelo Alloy, seria uma mudança de escopo e exige decisão e aprovação explícitas. Considerar o ícone do aplicativo (ver REF-021 para o tamanho) e a possibilidade de uma ação para abrir o Alloy a partir da notificação, se suportada.
- **Diretrizes funcionais:** Respeitar as regras já especificadas: sem notificações em lote na primeira enumeração, deduplicação de reenumerações breves, uma notificação por episódio de bateria baixa com rearme definido, supressão de erros transitórios e preferência por feedback local quando a janela está em uso. Não notificar a partir de dados simulados. Tratar indisponibilidade ou rejeição do serviço de notificações sem indicar entrega que não ocorreu. Notificar com o aplicativo fora da janela exige que o processo continue ativo (por exemplo, na bandeja, por escolha explícita), conforme a especificação; a relação com a bandeja está ligada à REF-021 e deve ser considerada. Não reaplicar configurações físicas por causa de notificações.
- **Critérios de aceite:**
  - O protótipo no Figma cobre bateria baixa, conexão, desconexão e erro de comunicação e foi aprovado antes da implementação.
  - Cada tipo de notificação só aparece quando a respectiva preferência está ativada e é suspenso quando está desativada; bateria baixa respeita a chave global e a política individual.
  - As notificações aparecem como pop-ups do sistema com o aplicativo fora de uso, nas condições suportadas, e a falha do serviço é tratada com clareza.
  - As regras de deduplicação, episódio e supressão especificadas são cumpridas e validadas com eventos reais, sem notificações de dados simulados.
  - Textos localizados e acessíveis, validados no ambiente de referência.
- **Justificativa:** Avisar o usuário sobre eventos importantes do periférico mesmo quando ele não está olhando o aplicativo, e dar a cada preferência de Notificações um efeito real e verificável.
- **Evidência:** Observação direta durante o uso e leitura da documentação do projeto (APP_SETTINGS.md, DEVICE_CAPABILITIES.md, ASTRO_A50.md), que descreve as regras e registra a emissão como pendente de integração. Sem captura.

### REF-035 — Unificar o cabeçalho da iluminação do teclado com o dos controles do headset

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Periféricos / Cabeçalho das visões (Iluminação do teclado e Controles do headset); componente de cabeçalho compartilhado
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** Os cabeçalhos dos periféricos são diferentes. No headset, em Controles, o nome do dispositivo aparece em cima, em azul e pequeno, acima do título da visão. No teclado, em Iluminação, o título da visão aparece no topo e o nome do dispositivo aparece centralizado, grande, acima da prévia do teclado, o que destoa do padrão do headset. Isso ocorre tanto no design (Figma) quanto na implementação. Leitura inicial do código: o nome exibido no teclado é uma constante escrita na página de iluminação (nome do produto), e a especificação de interface (DEVICE_UI_SPEC.md) prevê explicitamente centralizar o nome do dispositivo acima da prévia do teclado e mostrar apenas layout e formato abaixo; portanto esta mudança contradiz a especificação.
- **Comportamento desejado:** Globalizar o cabeçalho e deixá-lo igual em todos os periféricos: o nome do dispositivo aparece em cima, pequeno e em azul, como no headset, acima do título da visão (por exemplo, "Iluminação"). O nome é o nome de exibição do teclado (o nome do dispositivo, que pode ser editado), e não um texto fixo de modelo ou de marca. Remover o nome grande e centralizado de cima da prévia do teclado, mantendo a prévia e a indicação de layout e formato abaixo dela.
- **Fluxo:** (1) Atualizar o Figma: definir o cabeçalho global compartilhado (nome do dispositivo pequeno e azul em cima, título da visão abaixo) e aplicá-lo à Iluminação do teclado, retirando o nome centralizado da prévia; (2) aprovar o protótipo e atualizar a especificação (DEVICE_UI_SPEC.md), registrando o conflito com o trecho atual; (3) implementar usando o mesmo componente de cabeçalho em todos os periféricos; (4) validar nos dois temas, nos idiomas disponíveis e no WebKitGTK real. A implementação depende da aprovação do protótipo.
- **Dependências:** REF-034 (nome de exibição global, que fornece o texto do cabeçalho, com truncamento responsivo) e REF-033 (remoção do texto de variante do cabeçalho). O cabeçalho unificado deve nascer como componente compartilhado independente de categoria, reutilizando o estilo do cabeçalho do headset (cor, tamanho e posição do nome), sem criar valores novos.
- **Diretrizes de design:** Usar somente as cores, tamanhos e espaçamentos já definidos no Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65), sem inventar valores. Garantir que o espaço liberado acima da prévia seja redistribuído sem deixar vazio, mantendo a prévia centralizada. Preservar a indicação de layout e formato e a acessibilidade (a ajuda contextual sobre a natureza simulada da prévia deixa de ser exigida, conforme a REF-038) (hierarquia de títulos, nome acessível do dispositivo). Verificar outros periféricos e telas que repitam o padrão antigo.
- **Critérios de aceite:**
  - O protótipo no Figma mostra o mesmo cabeçalho para headset e teclado e foi aprovado antes da implementação; a especificação foi atualizada.
  - Na Iluminação do teclado, o nome do dispositivo aparece pequeno e em azul acima do título da visão, igual ao do headset, e o nome grande centralizado sobre a prévia deixa de existir.
  - O nome exibido é um texto dinâmico, obtido do nome de exibição do dispositivo (editável), e não um texto fixo de modelo ou de marca: não resta nenhuma constante com o nome do produto no cabeçalho e, ao editar o nome ou ao conectar outro teclado, o cabeçalho acompanha a mudança.
  - Todos os periféricos usam o mesmo componente de cabeçalho, nos dois temas e nos idiomas disponíveis.
  - A prévia do teclado e o layout e o formato exibidos abaixo permanecem inalterados (o tooltip explicativo da prévia é tratado na REF-038).
- **Justificativa:** Dar consistência visual entre periféricos e tratar o cabeçalho como um padrão global, independente de modelo ou categoria.
- **Evidência:** Captura enviada pelo usuário na conversa (tela Iluminação com o nome do teclado grande e centralizado acima da prévia, e "ABNT2 Full Size" abaixo) e leitura do código e da especificação em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-036 — Aplicar o cabeçalho global à seção Equalizador

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** ASTRO A50 / Equalizador / Cabeçalho da visão; demais seções de periféricos com cabeçalho próprio
- **Categoria:** Prototipação e Design System
- **Comportamento atual:** O cabeçalho da seção Equalizador segue um estilo diferente do de Controles e do da Iluminação do teclado: o título da visão ("Equalizador") aparece em destaque no topo e, abaixo dele, em cinza, aparece o texto "ASTRO A50 Wireless · Gen 4", sem nada escrito em cima. Leitura inicial do código: o texto abaixo do título está escrito diretamente na página do equalizador, com nome de modelo e variante fixos, e não vem do nome de exibição do dispositivo. Com isso, há hoje pelo menos três padrões de cabeçalho distintos entre as seções.
- **Comportamento desejado:** Padronizar o cabeçalho do Equalizador com o cabeçalho global definido na REF-035: o nome de exibição do dispositivo, pequeno e em azul, acima do título da visão ("Equalizador"), e nada de nome de modelo ou de variante abaixo do título. O nome vem do nome de exibição global e dinâmico (REF-034), com truncamento responsivo.
- **Fluxo:** (1) Incluir o Equalizador no protótipo do cabeçalho global do Figma (junto com o definido na REF-035) e confirmar que todas as visões de periféricos (Áudio, Microfone, Equalização, Iluminação e outras) usam o mesmo padrão; (2) aprovar o protótipo e atualizar a especificação; (3) implementar usando o componente compartilhado; (4) validar nos dois temas e nos idiomas disponíveis. A implementação depende da aprovação do protótipo da REF-035.
- **Dependências:** REF-035 (cabeçalho global unificado), REF-034 (nome de exibição dinâmico global) e REF-033 (remoção da variante "Gen 4"; esta referência cobre o subtítulo do equalizador mencionado nela).
- **Diretrizes:** Reutilizar o mesmo componente de cabeçalho, sem criar estilos paralelos, e usar somente as cores, os tamanhos e os espaçamentos do Foundations. Revisar todas as seções de cada periférico para identificar outros cabeçalhos com padrão próprio e incluí-los na padronização. Preservar a hierarquia de títulos e a acessibilidade (título principal da visão, nome acessível do dispositivo) e o título do editor (nome do preset) mostrado dentro da seção do equalizador, que não faz parte desta mudança.
- **Critérios de aceite:**
  - O cabeçalho do Equalizador é idêntico, em estrutura e estilo, ao de Controles e ao da Iluminação do teclado: nome do dispositivo pequeno e em azul acima do título da visão.
  - Nenhum texto de modelo ou de variante fixo permanece abaixo do título; o nome mostrado é dinâmico e vem do nome de exibição do dispositivo.
  - Todas as seções de periféricos usam o mesmo componente de cabeçalho, nos dois temas e nos idiomas disponíveis, e o protótipo no Figma foi aprovado antes da implementação.
  - O título do editor e o restante do equalizador permanecem inalterados.
- **Justificativa:** Eliminar a variação de cabeçalhos entre seções e tratar o cabeçalho como um padrão global.
- **Evidência:** Captura enviada pelo usuário na conversa (título "Equalizador" com "ASTRO A50 Wireless · Gen 4" em cinza abaixo) e leitura do código em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-040 — Padronizar os controles deslizantes de nível em escala percentual normalizada

- **Data:** 13/12/2026
- **Status:** Pendente
- **Área:** Componentes compartilhados / Controle deslizante (SliderControl) / Brilho e velocidade do teclado; demais controles de nível de periféricos
- **Categoria:** Prototipação e Design System (com mudança de lógica de apresentação e de mapeamento)
- **Comportamento atual:** Os controles deslizantes de brilho e de velocidade do teclado funcionam em pontos nativos do dispositivo, hoje de 1 a 5 (e, em alguns casos, de 0 a 5), com posições discretas definidas pelo domínio do teclado. Leitura inicial do código e da especificação: o controle recebe o máximo e a lista de níveis permitidos do teclado e ajusta o gesto ao nível legal mais próximo; a especificação (DEVICE_UI_SPEC.md) define a variante Stepped, com posições legais explícitas e marcas conforme o domínio, e valores exibidos na unidade do domínio.
- **Comportamento desejado:** Pensando em uma interface global, que atenda periféricos com domínios muito diferentes (por exemplo, de 1 a 5, de 1 a 20, de 1 a 50 ou apenas dois pontos), padronizar os controles deslizantes de nível em uma escala percentual normalizada. O mínimo do dispositivo é sempre o mínimo do controle e o máximo do dispositivo é sempre o máximo, qualquer que seja a unidade nativa. O trajeto entre eles é proporcional e igual para todos: o ponto médio do controle corresponde à metade do domínio, tanto em um dispositivo de 1 a 5 quanto em um de 1 a 25. O controle responde de forma uniforme, e a conversão para o valor nativo do periférico fica por conta de uma camada de mapeamento, que usa o nível legal mais próximo da posição escolhida.
- **Pontos de decisão (a definir no refinamento e no Figma):**
  - Como exibir o valor ao usuário: em porcentagem (por exemplo, 0–100%) para controles abstratos de nível, como brilho e velocidade; e se o valor nativo continua visível quando for relevante.
  - Mínimo do controle (orientação do usuário, a confirmar no Figma): o mínimo depende do contexto do controle. 0% do controle corresponde ao menor nível que o controle oferece naquele contexto, e não necessariamente ao ponto nativo zero, porque 0% não é o mesmo que "zero ponto", que significa apagado. No brilho, com a REF-039, o mínimo do controle é o nível 1 (que passa a ser 0% da escala) e o estado apagado (ponto nativo zero) fica a cargo do interruptor de iluminação, fora da faixa do controle; em um controle cujo domínio legal inclua o zero como nível comum, o zero nativo é o mínimo. A conversão e o arredondamento entre posição e nível legal devem seguir essa definição de mínimo por contexto.
  - Como tratar domínios com poucas posições (por exemplo, apenas dois pontos): manter as posições discretas e o encaixe, sem oferecer valores intermediários inexistentes.
  - Escopo: aplicar a níveis sem unidade física própria (brilho, velocidade e semelhantes); grandezas com unidade física significativa (DPI, Hz, dB e outras) devem manter a unidade, conforme a especificação atual, salvo decisão em contrário.
- **Fluxo:** (1) Definir no Figma e no Design System o comportamento e a apresentação do controle normalizado (posição, marcas, valor exibido, estados) e atualizar a especificação, registrando o conflito com o trecho atual sobre unidades e a variante Stepped; (2) aprovar o protótipo; (3) implementar a camada de mapeamento entre a escala normalizada e o domínio nativo de cada capacidade, usando o componente compartilhado; (4) validar com os domínios existentes e com domínios simulados diferentes. A implementação depende da aprovação do protótipo.
- **Diretrizes:** A conversão não pode gravar valores fora do domínio nem inventar níveis intermediários inexistentes no hardware; escritas continuam limitadas aos níveis legais liberados e às salvaguardas vigentes. Preservar a leitura do valor real confirmado pelo dispositivo, a navegação por teclado (passos coerentes), o rótulo acessível e os valores falados por leitores de tela. A mesma lógica deve valer para brilho, velocidade e futuros controles de nível, no mesmo componente, sem regras específicas por modelo. Usar somente tamanhos, cores e espaçamentos do Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65). Considerar a interação com a REF-039 (mínimo de brilho em 1) e com a REF-037 (efeitos em que brilho e velocidade ainda não estão liberados).
- **Critérios de aceite:**
  - O protótipo e a especificação definem o controle normalizado e foram aprovados antes da implementação.
  - Em controles de nível, o mínimo e o máximo do controle correspondem sempre ao mínimo e ao máximo do domínio oferecido pelo controle naquele contexto (por exemplo, no brilho do teclado, o nível 1 e o nível máximo, com o apagado tratado pelo interruptor), e o ponto médio corresponde à metade do domínio, para domínios de tamanhos diferentes (por exemplo, 1–5, 1–25 e dois pontos).
  - O valor é exibido na escala definida, e a conversão para o valor nativo usa apenas níveis legais, sem gravar valores fora do domínio.
  - Brilho e velocidade do teclado usam o novo comportamento sem perder a leitura do valor real, a acessibilidade nem as salvaguardas de escrita.
  - O comportamento é verificado nos dois temas e com domínios simulados distintos, sem regras específicas por modelo.
- **Justificativa:** Tornar o controle deslizante independente do modelo e da unidade do periférico, para que a interface funcione para qualquer dispositivo atual ou futuro com a mesma resposta visual.
- **Evidência:** Descrição do usuário durante o uso e leitura do código e da especificação em 13/12/2026; sem captura específica. Os domínios de outros periféricos citados (20, 25, 50 ou dois pontos) são exemplos hipotéticos dados pelo usuário.

### REF-042 — Prévia do teclado dinâmica, acompanhando efeitos e mudanças de estado (funcionalidade futura)

- **Data:** 13/12/2026
- **Status:** Pendente — funcionalidade futura
- **Área:** Teclado / Iluminação / Prévia do teclado
- **Categoria:** Prototipação e Design System (com implementação posterior)
- **Comportamento atual:** A prévia do teclado é estática: ela não acompanha os efeitos de iluminação do teclado e não tem animação nem transição quando a cor muda ou quando a iluminação é apagada ou ligada; o resultado simplesmente troca de estado. O interruptor de iluminação já funciona na prévia (ao desligar, ela passa a mostrar o teclado apagado, e ao ligar volta a mostrar o estado aceso), mas a troca é instantânea; o que falta é o comportamento durante um efeito: apagar ou ligar os LEDs com um efeito em andamento deveria interromper e retomar o efeito de forma visível na prévia, com transição suave. Leitura inicial do código e da documentação: a prévia só tem modelo visual para Spectrum, Sólido e Paleta, e os demais efeitos aparecem sem modelo visual; a arquitetura da prévia dinâmica já está especificada em RGB_EFFECT_PREVIEW.md, mas a parte animada ainda não foi implementada.
- **Comportamento desejado:** Fazer a prévia seguir o comportamento do teclado: animar os efeitos que se movem ou variam no tempo (por exemplo, Spectrum, ondas, respiração e frentes direcionais), refletir em tempo real as mudanças de cor, de brilho, de velocidade e de direção e fazer transições suaves ao ligar ou apagar a iluminação, inclusive durante um efeito em andamento: ao apagar os LEDs, a animação do efeito esmaece e para; ao ligar, o efeito é retomado. A prévia continua sendo uma representação calculada a partir dos parâmetros, e não uma imagem do estado instantâneo físico do teclado.
- **Fluxo:** (1) Prototipar no Figma o comportamento animado da prévia (estados ligada e apagada, transições de cor, brilho e ligar/apagar, e a representação dos efeitos animados), com os tokens do Foundations, nos dois temas; (2) obter aprovação visual e definir a lista de efeitos que receberão animação, na ordem de validação da REF-041; (3) calibrar cada efeito com medições e gravações da unidade, conforme o plano de implementação do RGB_EFFECT_PREVIEW.md (primeira animação com o Spectrum, depois grupos de efeitos e cobertura); (4) implementar e validar desempenho e fidelidade. A implementação depende da aprovação do protótipo e das medições, e acontece de forma gradual, efeito por efeito.
- **Dependências e referências:** REF-041 (catálogo de efeitos e validação de cada um; a prévia de um efeito só é animada após o efeito ter comportamento medido), REF-038 (sem textos explicativos sobre a prévia; mantém apenas a mensagem de ausência de modelo visual), REF-037 (efeito Corrida das Sombras sem modelo visual e com controles bloqueados) e REF-040 (domínios dos controles de nível, que alimentam a calibração).
- **Diretrizes:** Seguir a arquitetura já especificada (prévia universal orientada por dados, renderização por tempo local independente da taxa de quadros, calibração por efeito) e o teto de fluidez configurável em APP_SETTINGS.md. Respeitar a preferência de movimento reduzido do sistema e oferecer pausa, suspender a animação quando a tela não estiver visível e cancelar a renderização ao sair da rota, para não consumir recursos. Não afirmar o estado físico do teclado nem inventar animação de efeito sem medição: efeitos sem modelo medido continuam sem modelo visual. A prévia não deve gravar nem reaplicar configurações no teclado. Usar somente cores, tamanhos e espaçamentos do Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65).
- **Critérios de aceite:**
  - O protótipo com o comportamento animado foi aprovado e a lista de efeitos animados definida antes da implementação.
  - A prévia reflete mudanças de cor, brilho, velocidade e direção e faz transição ao ligar ou apagar a iluminação, nos efeitos com modelo medido, inclusive com um efeito animado em andamento (apagar interrompe a animação e ligar a retoma).
  - Efeitos animados seguem o comportamento medido do teclado, sem animação inventada; os demais continuam sem modelo visual.
  - A animação respeita o movimento reduzido, a pausa e o teto de fluidez, e é suspensa fora de vista, com desempenho aceitável no WebKitGTK real.
  - Funciona nos dois temas e não altera o estado do teclado.
- **Justificativa:** Dar ao usuário um retorno visual imediato do que cada ajuste faz, acompanhando os efeitos do teclado.
- **Evidência:** Observação do usuário durante o uso (a prévia é estática e não anima mudanças de cor nem de ligar ou apagar) e leitura do código e da documentação em 13/12/2026.

### REF-043 — Feedback de tecla pressionada na prévia do teclado (acende e esmaece), com opção para ligar ou desligar

- **Data:** 13/12/2026
- **Status:** Pendente — funcionalidade futura (detalhe de refinamento)
- **Área:** Teclado / Iluminação / Prévia do teclado; Teclado / Preferências
- **Categoria:** Prototipação e Design System (nova função e novo controle ainda não prototipados; exige aprovação no Figma antes de implementar)
- **Comportamento atual:** A prévia do teclado não reage ao uso do teclado: ao pressionar uma tecla, nada muda na prévia. Leitura inicial da documentação e do código: RGB_EFFECT_PREVIEW.md prevê apenas que efeitos reativos sejam demonstrados com cliques ou teclas direcionados à prévia enquanto ela tem foco, usando eventos locais da interface; não há tratamento de teclas pressionadas nas telas do teclado em src/features/vata.
- **Comportamento desejado:** Quando uma tecla for pressionada, a tecla correspondente na prévia acende e permanece visível por cerca de 2 segundos, indicando que foi pressionada, e então vai se apagando aos poucos, com um efeito de esmaecimento gradual (fade out), até voltar ao estado normal da prévia. Há uma única função, sem modo de manter a tecla acesa: o usuário descartou esse modo, e a prévia não acumula teclas acesas nem precisa de limpeza manual. Deve existir uma configuração na área do teclado apenas para habilitar ou desabilitar a função. Se a mesma tecla for pressionada de novo durante o esmaecimento, a contagem recomeça.
- **Pontos de decisão (a definir com o usuário e no Figma):**
  - Valor padrão da configuração (ligada ou desligada).
  - Duração exata (cerca de 2 segundos, segundo o usuário) e curva do esmaecimento.
  - Aparência do acendimento e se a cor segue a do efeito atual.
  - Onde a configuração aparece (Preferências do teclado) e se vale também para outros periféricos.
- **Diretrizes:** Funciona apenas com a janela do app em foco, com eventos locais da interface; sem captura global de teclado, acesso direto ao HID nem permissões extras (mesmos limites da REF-010). Não armazenar, registrar nem transmitir as teclas digitadas (evitar comportamento de keylogger). Não interferir em Esc, Tab, atalhos e navegação por teclado (REF-004, REF-008), nem acionar a função enquanto o foco estiver em um campo de texto. Mapear a tecla física pelo layout do teclado (ABNT2, por `KeyboardEvent.code`). Respeitar a preferência de movimento reduzido (sem esmaecimento animado; a tecla apenas acende e apaga). A prévia não grava nem reaplica nada no teclado. Sem textos explicativos sobre o funcionamento (REF-038); o controle de habilitar usa rótulo curto. Usar somente cores, tamanhos e espaçamentos do Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65). Relaciona-se com a REF-042 (prévia dinâmica), a REF-041 (efeitos reativos) e a REF-038.
- **Critérios de aceite:**
  - O protótipo, o valor padrão e a duração foram definidos e aprovados antes da implementação.
  - Com a função habilitada e a janela em foco, pressionar uma tecla acende a tecla correspondente na prévia, que permanece cerca de 2 segundos e esmaece até apagar; desabilitada, nada acontece.
  - A configuração persiste e fica na área do teclado.
  - Nenhuma tecla é registrada ou armazenada, e atalhos, Esc, Tab e campos de texto continuam funcionando normalmente.
  - Funciona nos dois temas e respeita o movimento reduzido.
- **Justificativa:** Dar retorno visual do uso do teclado na prévia, como um detalhe de refinamento, deixando ao usuário a escolha de manter ou não.
- **Evidência:** Observação do usuário durante o uso (relato por voz em 13/12/2026), leitura de RGB_EFFECT_PREVIEW.md e do código; sem captura específica.
