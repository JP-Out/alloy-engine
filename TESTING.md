# Alloy Engine — Testes e liberação de funcionalidades

Plano de testes com validação inicial registrada abaixo. A evidência física disponível está em DEVICE_CAPABILITIES e nos diagnósticos. Separar teste de software simulado, integração no sistema e ensaio físico; aprovação de um nível não comprova o seguinte.

## Estratégia

| Nível            | Casos mínimos                                                                                                                        | Ambiente                                                                                           |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| Unidade          | Domínios, conversões RGB/HSV, Q12, ordenação, precedência, deduplicação, identidade, parsing e bounds de protocolo                   | Sem hardware, fixtures próprias sanitizadas                                                        |
| Contrato         | Serialização Rust/TS, versão, resultado parcial, gerações, revisão, descarte de ACK antigo, resposta malformada                      | Transportes falsos determinísticos                                                                 |
| Persistência     | Migrações, rollback, concorrência, importação inválida, backup, disco cheio, reset                                                   | Banco temporário, sem tocar dados do usuário                                                       |
| UI               | Hover, pressed, foco, selected, disabled/open, navegação, rascunho e falhas; ambos os temas, 1440×900, 1024×768, 800×600 e zoom 200% | Integração em DOM simulado (`tests/dom/`, happy-dom) com fixtures; WebKitGTK real e revisão manual |
| Integração Linux | Permissões, hotplug, reenumeração, PipeWire, bandeja, autostart, notificações e ausência de serviço                                  | Arch/Hyprland alvo, sessão de teste                                                                |
| Hardware         | Leitura, escrita reversível, readback, persistência separada                                                                         | Modelo, firmware e transporte registrados; autorização explícita por ensaio                        |

Automatizar regressões sem dispositivos no CI, usando relógio controlado e injeção de falhas. Não rodar testes físicos automaticamente. Não usar fixtures de protótipo como prova de capacidade. A escolha das ferramentas de teste e do pipeline fica para o bootstrap; fixar dependências e incluir comandos reproduzíveis no README quando existirem.

### Integração da interface em DOM simulado

Os testes de integração do frontend usam o **happy-dom** (versão fixa no `package.json`) com o executor `node:test` já adotado. Não adicione outro ambiente de DOM ou executor para o mesmo fim (jsdom, Testing Library, Vitest, Jest etc.): estenda `tests/dom/`.

- **Quando usar:** comportamentos que dependem da montagem real dos componentes React e de eventos do DOM, como navegação, precedência de teclado e foco, gestos de controles e a interação entre um controle e as regras globais. Regras puras continuam em testes de unidade (`tests/*.test.mjs`) sobre `model.ts` e módulos equivalentes.
- **Execução:** `npm test` roda `tests/*.test.mjs` com `--test-isolation=none` e, em seguida, `tests/dom/*.test.mjs` em processos próprios, porque esses arquivos registram globais de DOM. Para rodar só a integração: `node --test tests/dom/*.test.mjs`.
- **Montagem:** cada arquivo cria uma `Window` do happy-dom, expõe seus globais e carrega o código TSX pelo Vite em modo SSR (`createServer` + `ssrLoadModule`, sem arquivo de configuração e com os `.css` trocados por um módulo vazio). O IPC do Tauri é simulado com `mockIPC` de `@tauri-apps/api/mocks`, que responde com fixtures no formato de `src/lib/contracts.ts`. O ambiente comum (globais do happy-dom, fixtures e servidor Vite) fica em `tests/dom/support.mjs`, importado antes de qualquer módulo que use o DOM. A referência é `tests/dom/escape.test.mjs`, que monta tanto o `App` inteiro quanto um componente isolado; `tests/dom/history.test.mjs` simula os botões Voltar e Avançar do mouse como o wry os despacha. `tests/dom/reload.test.mjs` reproduz uma recarga do documento (`pagehide`, nova montagem e entrada de navegação `reload`). `tests/dom/selection.test.mjs` lê as regras de destaque da seleção e da lista aberta em `alloy.css` e confere, no DOM dos componentes, quais ícones e textos elas alcançam: o happy-dom não calcula estilos, e a cor efetiva continua sendo validada no WebKitGTK. `tests/dom/confirm.test.mjs` confere, pelas regras de `alloy.css`, que o hover e o pressionado das confirmações primária e destrutiva vencem o fundo neutro e usam só tokens, e que os diálogos do equalizador usam essas variantes. `tests/dom/select.test.mjs` confere que as Configurações não têm `<select>` nativo e exercita o seletor compartilhado (REF-005): nome acessível com rótulo e valor, abertura pelo ponteiro e pelas setas, foco na opção escolhida, Home/End, Esc e Tab devolvendo o foco ao gatilho, foco silencioso após o ponteiro, opções desabilitadas, estado ocupado e a lista dentro de um `<dialog>` modal. `tests/dom/home-card.test.mjs` confere que os cartões da Home, na grade e na lista, não têm tooltip (`title`) com o nome já visível (REF-001), que o nome acessível continua vindo do título do cartão e que os controles só com ícone mantêm o tooltip. `tests/dom/device-identity.test.mjs` confere que as Configurações do ASTRO e do VATA usam o mesmo topo (título com o foco da navegação, imagem e nome, sem título nem regra própria por periférico, e a tela genérica usa o mesmo componente), que só o tamanho da imagem varia pela categoria visual do modelo e que o bloco, o intervalo da página e a margem das telas de periférico vêm de regras únicas, sem vão abaixo do nome (REF-046). `tests/dom/astro-heading.test.mjs` confere que o cabeçalho de Controles do ASTRO mostra só o título da visão, sem a variante de hardware (REF-033) nem o nome do dispositivo (REF-034), e que o bloco abaixo da imagem nas Configurações não tem texto fixo de fabricante, geração, variante ou números de peça (REF-044). `tests/dom/device-title.test.mjs` confere que os cabeçalhos de Controles do ASTRO e do equalizador mostram só o título, sem nome do dispositivo, de modelo ou de variante, que o nome sobre a prévia da Iluminação do VATA vem do nome de exibição (sem constante de modelo), que renomear o teclado nas Configurações muda esse nome e o cartão da Home sem recarregar e, pelas regras de `alloy.css`, que ele trunca numa linha sem limite fixo (REF-034); a medida real continua sendo validada no WebKitGTK. `tests/dom/usb-icon.test.mjs` confere que a conexão por cabo dos cartões da Home (grade e lista) e a categoria Dispositivos das Configurações usam o tridente USB do Figma (REF-027), com o tamanho e o traço de antes, e que o `usb` diagonal da Lucide não aparece. `tests/dom/undo.test.mjs` confere, nos modos Básico e Avançado do equalizador, que Desfazer e Restaurar têm o mesmo botão e ícones de 20 px, que o lugar do Desfazer fica reservado logo antes do Restaurar, que o ganho das cinco bandas do modo Básico pode ser digitado, com validação (REF-028), e que Restaurar esconde o Desfazer até uma nova edição e Ctrl+Z aciona o Desfazer, inclusive nos campos do editor, sem agir em outros campos de texto (REF-029).
- **Simulação explícita:** as fixtures declaram inventário, configurações e estados lidos. O teste registra os comandos IPC recebidos e, quando aplicável, verifica a ausência de comandos de escrita física (por exemplo, `apply_vata`). Nenhum teste de `tests/dom/` acessa hardware.
- **Convenções:** compare somente valores primitivos nas asserções (texto, booleanos, `defaultPrevented`, listas de comandos). Quando uma asserção com um nó do DOM falha, o relatório do `node:test` o inspeciona por inteiro e pode esgotar a memória do processo. Envolva a renderização e os eventos em `act`. Confirme que cada teste novo falha com uma mutação temporária do código coberto.
- **Limites:** o happy-dom não tem layout, CSS aplicado, `:focus-visible` real, widgets nativos (como o popup de `<select>`), WebKitGTK nem compositor. Passar em `tests/dom/` não substitui a validação de mudanças de interface no WebKitGTK real, nos dois temas (por exemplo, com `npm run preview`, em simulação).

## Verificação da fundação

- `cargo test --locked -p alloy-core` verifica identidade e representação JSON sem dependências de desktop.
- `cargo test --locked --workspace` cobre cenários simulados, dados inválidos no IPC, início e rollback da migração, reabertura do SQLite, revisão concorrente e recusa de banco mais novo.
- `npm run contracts:check` verifica o arquivo gerado. Os comandos de lint, formatação e build estão no [README](README.md).

Os 11 testes Rust passaram, incluindo 3 do núcleo isolado. Também passaram Clippy com warnings tratados como erro, formatação Rust e frontend, comparação de contratos, typecheck, ESLint e builds de desenvolvimento e release. `npm ci --offline` reinstalou as dependências a partir do lockfile.

Na sessão Arch/Hyprland Wayland, os binários abriram como usuário comum. A janela foi movida, redimensionada e fechada pelo compositor. Conferi os dois temas em 1024 × 680 e a composição compacta em 800 × 600. O símbolo permaneceu na mesma posição. A troca para tema claro foi gravada por IPC, restaurada em outro processo e substituída por escuro após nova escolha. O release também exerceu Configurações e os estados de presença, ausência, indisponibilidade e falha. Usei perfis XDG temporários. Também confirmei o fluxo completo de `tauri dev --no-watch` com identificadores de desktop ausentes dentro do Hyprland. O shell abriu, criou a preferência inicial e saiu pelo compositor. A decoração externa permaneceu sob decisão do compositor. As capturas ficam em armazenamento local fora do Git. No Chromium, uma ponte falsa isolada permitiu verificar o retorno de foco do popover, o inventário em 420 px e ausência de erros na sequência exercitada.

### Medição inicial

Uma amostra por build, cerca de 8 s após estabilizar a janela clara em 1024 × 680 com inventário simulado ocioso. CPU é a fração média de um núcleo lógico. RSS e PSS são medianas do processo do aplicativo e seus filhos somados. O build de desenvolvimento foi compilado sem informações de depuração e usou um Vite separado, excluído da medição.

| Build           | CPU   | RSS        | PSS        |
| --------------- | ----- | ---------- | ---------- |
| Desenvolvimento | 0,37% | 681,77 MiB | 372,83 MiB |
| Release         | 0,12% | 623,24 MiB | 318,79 MiB |

É uma linha de base local para o shell ocioso. GPU, wakeups, uso prolongado e integrações futuras exigem medições próprias.

## Verificação da Home e navegação

- Os 13 testes Rust e quatro testes do frontend verificam os contratos v2, a migração de uma base existente, revisões independentes, ordenação estável, disponibilidade e escolha de destino por modelo. Builds frontend, debug e release, Clippy, formatação, typecheck, ESLint e reprodução dos contratos passaram.
- Os testes em Chromium com ponte simulada verificaram carregamento, ausência, falha e recuperação, leitura indisponível, nome longo, estados de ponteiro, foco por teclado e retorno com a rolagem anterior. Cabeçalho e cards mantiveram coordenadas ao trocar de tema. As miniaturas foram verificadas dentro de seus espaços.
- No WebKitGTK real com Hyprland e perfis XDG temporários, grade e lista foram capturadas nos dois temas a 1440 × 900. Também foram inspecionadas as composições de 1024 × 768 e 800 × 600. A marca manteve os mesmos limites de 24 × 24 px nas seis capturas. Teclado, abertura das duas rotas iniciais, retorno com foco no card e reabertura com lista e tema claro foram verificados. Os cenários de ausência, indisponibilidade e falha podem ser reproduzidos com `ALLOY_SIMULATION_SCENARIO`, conforme o [README](README.md). A aparência das fotos oficiais continua condicionada à autorização dos recursos.

### Medição da Home

Mesma metodologia da fundação, no Arch/Hyprland com WebKitGTK 2.54.3, janela clara de 1024 × 680 estabilizada e inventário simulado. Cada amostra cobre cerca de 8 s e três processos da aplicação. A CPU é média em relação a um núcleo lógico. RSS e PSS são medianas e o Vite fica fora do conjunto.

| Build e condição                                 | CPU   | RSS        | PSS        |
| ------------------------------------------------ | ----- | ---------- | ---------- |
| Release da fundação · ocioso                     | 0,12% | 623,24 MiB | 318,79 MiB |
| Release da Home · ocioso                         | 0,12% | 628,95 MiB | 319,57 MiB |
| Release da Home · após 20 trocas de visualização | 0,12% | 640,11 MiB | 330,97 MiB |
| Desenvolvimento · ocioso                         | 0,12% | 682,98 MiB | 369,67 MiB |
| Desenvolvimento · após 20 trocas de visualização | 0,12% | 706,26 MiB | 392,33 MiB |

A PSS ociosa do release ficou 0,78 MiB acima da fundação. As vinte alternâncias acrescentaram 11,40 MiB de PSS à amostra ociosa do release. Cache de imagens ou superfícies do WebKit é uma hipótese. A janela de medição não identifica a causa nem estabelece tendência de crescimento. Tema, redimensionamento e proporção das imagens foram inspecionados visualmente. Latência de cada interação e GPU ainda não foram instrumentadas.

## Verificação das Configurações globais · Etapa 03

- O núcleo isolado executa sete testes. O workspace executa 22 testes, incluindo migração das bases anteriores, revisão concorrente, Unicode, restauração, intercâmbio parcial, rollback e retenção de logs. Os oito testes de frontend cobrem também idioma, Scroll Spy, renomeação, rota e ordem. A verificação automatizada inclui Clippy, formatação, ESLint, TypeScript, contratos gerados e builds.
- Chromium com IPC simulado verificou 1440 × 900, 1024 × 768, 800 × 600 e 517 × 540, sem transbordamento horizontal ou erros na sequência exercitada. Verificou também navegação por teclado, relação entre seção e menu, atualização do idioma, estado de desconectados, recuperação de falha de gravação e confirmação/cancelamento.
- O release com WebKitGTK 2.54.3 e Wayland nativo foi exercitado com perfis XDG temporários no Hyprland. As capturas ficam fora de Git. A política Automático delegou ao compositor e o tema alterado pelo cabeçalho reapareceu após reabrir o aplicativo. O compositor ocultou a janela com a bandeja registrada, Abrir recuperou a janela e Sair encerrou o processo. Com um barramento de sessão indisponível no perfil de teste, o mesmo pedido encerrou o aplicativo e preservou a preferência. Inicialização automática e início minimizado ainda aguardam integração com o pacote e uma sessão XDG ativa.

- Nas três resoluções de referência, o WebKitGTK exibiu os dois temas e as sete categorias. A renomeação gravou um apelido com acento e emoji, aparou os espaços externos e manteve o nome centralizado abaixo da imagem.
- O seletor GTK recebeu arquivos de uma área temporária. Uma versão incompatível preservou a revisão e gerou um registro sanitizado. A importação válida só gravou após a confirmação e a exportação produziu um JSON v1 com tema e idioma importados. Cancelar a restauração preservou os valores. Confirmar restaurou os padrões.

### Regressões da revisão do PR de Configurações

- Verificar restauração do nome no rascunho, cancelamento, Escape, gravação de `NULL` após confirmar, edição posterior à restauração, composição, falha de gravação e retorno de foco.
- Exercitar fechamento logo após alteração direta, importação e restauração. A preferência confirmada prevalece com um ícone antigo ainda registrado. Manter o fechamento seguro quando o host não estiver pronto.
- Criar prévia de importação, gravar outra revisão e tentar confirmar a prévia anterior. O conflito preserva os dados concorrentes, invalida somente o rascunho obsoleto e exige nova seleção, prévia e confirmação.

O workspace passou em 26 testes, incluindo os sete do núcleo. O frontend passou em nove. No Chromium com IPC simulado, foram verificados cancelamento, Escape, composição de texto, falha de gravação, confirmação e retorno de foco. No release WebKitGTK com perfis XDG temporários, Escape preservou o nome personalizado, a confirmação persistiu o nome original e o pedido de fechamento do compositor encerrou o aplicativo logo após restaurar a preferência. Na importação nativa, a revisão concorrente permaneceu intacta e a gravação ocorreu após selecionar o arquivo e confirmar a nova prévia. O aviso ficou visível junto ao botão Importar, que recuperou o foco.

Em um barramento de sessão isolado, um host de bandeja que já havia registrado o ícone passou a atrasar respostas em 400 ms. Entre o pedido de fechamento pelo compositor e a saída do processo, **Encerrar** levou 25 ms sem consultar o host. **Minimizar para a bandeja** fez uma consulta e encerrou com segurança em 223 ms. Os tempos incluem compositor e saída do processo e representam uma execução por política.

### Medição local

Release em 1024 × 680 com tema claro, três processos somados, 11 amostras espaçadas em 0,8 s e janela estabilizada. CPU é a fração de um núcleo lógico. RSS e PSS são medianas. O ensaio alternou vinte vezes entre Home e Configurações, gravando a preferência de tema em cada ciclo.

| Condição                                      | CPU   | RSS        | PSS        |
| --------------------------------------------- | ----- | ---------- | ---------- |
| Fundação histórica ociosa                     | 0,12% | 623,24 MiB | 318,79 MiB |
| Home histórica ociosa                         | 0,12% | 628,95 MiB | 319,57 MiB |
| Home histórica após 20 trocas de visualização | 0,12% | 640,11 MiB | 330,97 MiB |
| Home ociosa na Etapa 03                       | 0,12% | 641,70 MiB | 367,06 MiB |
| Configurações ociosas                         | 0,12% | 640,12 MiB | 361,56 MiB |
| Configurações após 20 ciclos                  | 0,00% | 658,06 MiB | 379,46 MiB |

A Home da Etapa 03 ficou 47,49 MiB acima da PSS histórica. As Configurações aumentaram 17,90 MiB após vinte ciclos em relação à abertura estabilizada. A medição inicial a 1440 × 900 registrou 4,32% de CPU em Configurações, valor que não se repetiu na janela comparável após estabilização. São amostras do ambiente local e de cargas diferentes. Uma série mais longa é necessária para caracterizar a tendência de memória e o custo das transições.

### Acompanhamento após a revisão

Ensaio adicional no release, em 1024 × 680, com tema claro, perfil XDG temporário e os mesmos 11 pontos por amostra. O cenário atravessou 60 ciclos Home e Configurações e alternou o tema em cada ciclo.

| Condição                                   | CPU   | PSS        |
| ------------------------------------------ | ----- | ---------- |
| Home ociosa na abertura                    | 0,00% | 357,73 MiB |
| Configurações ociosas na primeira abertura | 4,32% | 365,98 MiB |
| Configurações após 20 ciclos               | 3,33% | 403,62 MiB |
| Configurações após 60 ciclos               | 3,56% | 430,72 MiB |
| Home após voltar e aguardar 12 s           | 0,00% | 430,27 MiB |

A PSS inicial da Home ficou 38,16 MiB acima da referência da Etapa 02. Nesta série, o aumento entre a primeira abertura de Configurações e o ciclo 60 foi de 64,74 MiB. Da abertura da Home à amostra final estabilizada, foram 72,54 MiB. No controle que alternou apenas o tema na Home, a PSS foi de 355,39 MiB na abertura, 365,23 MiB após 20 trocas, 383,06 MiB após 60 e 383,01 MiB após estabilizar, um aumento de 27,62 MiB. Cada cenário foi executado uma vez. Para atribuir o aumento, são necessárias repetições e instrumentação de caches e superfícies do WebKitGTK e da memória do frontend. A rota ficou montada para preservar foco e rolagem.

## Casos transversais de aceite

- Inventário inicial e vazio, inclusão automática desligada, busca manual, duas unidades iguais, remoção durante edição e permissão revogada; nenhum comando enviado ao alvo errado.
- Evento externo durante gesto, geração antiga, fila cheia, timeout antes/depois do envio, confirmação divergente e escrita parcial. Nunca reenviar intenção antiga; leitura posterior é autoridade.
- Fechar/reabrir, minimizar, bandeja ausente, restauração de rota inválida, preferência local sem conexão e importação/reset. Zero escrita física não solicitada.
- Bateria: percentual válido/antigo, fone off, carga desconhecida, limiar global e individual, master off, rearme +5 pontos, reinício e falha de serviço. Sem duplicação de episódio. Aviso só com três leituras baixas em cinco minutos: a oscilação medida no DEX não avisa, uma carga baixa que oscila avisa uma vez, e a mesma leitura publicada de novo não conta.
- UI: testar controle por ponteiro e teclado, feedback durante o clique, hover em seleção ativa, foco contrastante, disabled sem ação, Escape e retorno de foco, nomes longos e componentes sem deslocamento. Capturar telas principais, não só biblioteca.
- RGB: geometria ABNT2 Full Size, moldura adaptada sem cortar teclas, iluminação ligada/apagada, tema, fallback para efeito sem modelo, layout incompatível, suspensão em janela oculta, movimento reduzido e zero IPC/HID por quadro. Comparar tetos de 24/30/60 e redução adaptativa, registrar taxa efetiva.

## Decoração e ciclo de vida da janela

- Validar a decoração da janela em Hyprland, em uma sessão Linux convencional e em sessão desconhecida ou aninhada. Incluir X11 e Wayland com perfis de janela diferentes, além de XWayland em sessão tiling. Simular identificadores XDG ausentes, herdados e contraditórios e confirmar o fallback sem depender de comandos do compositor. Em Windows e macOS, executar a matriz quando cada plataforma entrar no escopo de suporte.
- Simular e ensaiar decoração nativa presente, ausente, imposta pelo compositor e de estado desconhecido. Confirmar que há no máximo um conjunto de botões e que as ações exibidas funcionam. Testar alteração em tempo real, aplicação adiada para a próxima abertura, falha durante a mudança e recuperação da janela. Verificar arraste, redimensionamento, minimizar, maximizar/restaurar ou tela cheia conforme as convenções de cada plataforma suportada.
- Capturar a Home, as telas dos dispositivos e as Configurações globais com os botões personalizados presentes e ausentes nos dois temas. Conferir altura de 60 px e o mesmo eixo da marca dentro da área cliente, região de controles nativos quando aplicável, disponibilidade de Tema e Configurações e ordem de foco sem alvos invisíveis.
- Exercitar fechamento pelo botão nativo, atalho ou comando normal do compositor e botão Alloy. Para **Encerrar**, confirmar saída limpa. Para **Minimizar para a bandeja**, confirmar interceptação, janela ocultada e retorno por **Abrir** com bandeja funcional. Sem host, verificar encerramento com a preferência preservada. Simular falha de ocultação. Na perda do host com a janela oculta, conferir que ela continua oculta, que o ícone volta com a barra e que o lançador a abre. Verificar que **Sair** e o fim normal da sessão encerram de fato e que eventos repetidos não iniciam duas transições.
- Confirmar persistência da escolha solicitada, reavaliação ao mudar de sessão, exportação/importação para outro ambiente, importação parcial sem o campo e restauração para **Automático**. Registrar versão do SO, compositor, backend, decoração efetiva e qualquer limitação de aplicação. [Política de janelas](ARCHITECTURE.md#decoração-e-controles-de-janela) · [Configuração de Aparência](APP_SETTINGS.md#aparência)

## REF-026 · Notificações com a janela oculta

Em 22/12/2026, no Arch/Hyprland com o Alloy Dev do PR #76 (`cbde2f3`), o usuário escolheu **Minimizar para a bandeja**. O processo permaneceu ativo, o ícone foi registrado no serviço de bandeja e a janela saiu da lista de janelas visíveis.

- **Eventos simulados, entrega real.** O teste separado `approved_samples_on_the_current_session` enviou oito exemplos ao serviço da sessão, em português e inglês. O serviço aceitou os oito e o usuário confirmou a exibição. Os exemplos cobriram bateria baixa e falha de comunicação do A50 e conexão e desconexão do VATA.
- **Automação.** Passaram 11 testes do núcleo e 13 do aplicativo com D-Bus privado e `XDG_DATA_DIRS` apontando para um diretório vazio. O sandbox impediu a abertura do barramento privado. Fora dele, o teste de serviço ausente falhou com o diretório padrão, que permite ativação automática do SwayNC. Isolar a descoberta de serviços resolveu o ensaio.
- **Decisão aprovada.** Com a janela oculta e ao menos um dos avisos de bateria baixa ou erro de comunicação habilitado, consultar o estado do A50 a cada 30 s e a bateria a cada 45 s. Suspender essas consultas quando ambos estiverem desligados.
- **Pendente.** Validar o fluxo completo desde os eventos físicos até os avisos com a janela oculta. O envio dos exemplos não exercitou os gatilhos de telemetria nem mediu os intervalos.

## Renomeação de dispositivos

- Validar Unicode com acentos combinados e emoji, espaços internos, aparo externo, vazio e limites de 64 e 65 grafemas. Testar composição por IME, Enter, Escape, cancelamento ao perder contexto e restauração explícita do original.
- Usar duas unidades com nomes iguais e IDs distintos. Confirmar atualização sem reinício na grade e na lista, nos títulos, seletores e novas notificações. Verificar ordenação localizada e estável, truncamento acessível, nomes extensos nos dois temas e retorno de foco.
- Simular falha de commit e revisão concorrente, preservando nome confirmado e rascunho. Reabrir e reconectar usando a identidade estável. Exercitar unidade reconhecida desconectada e identidade ambígua. Assegurar que a operação não chama transportes físicos ou APIs de renomeação do SO.
- Testar exportação/importação com associação explícita, nomes duplicados, ausência e valor `null`, validação sem gravação parcial e prévia do reset. Verificar que restauração confirmada remove somente a exceção e mantém identidade e metadados. [Contrato de dados](DATA_MODEL.md#nome-de-exibição-do-dispositivo)

## Gates por capacidade física

Registrar por operação e combinação de SKU/revisão/firmware/transporte/modo: fonte de evidência, identidade, pré-condições, leitura original, domínio, comando semântico, readback, observação física quando pertinente, restauração, resultado após reconexão/ciclo de energia quando requerido, falhas e aprovação. Status sugeridos: investigação, leitura validada, escrita reversível validada, persistência validada, liberada para produto. Gates de leitura, escrita e persistência são independentes. Evidência local existente não autoriza ampliar faixas ou modos. Proibição de escrita permanece no backend mesmo se a UI falhar.

| Dispositivo | Testes a concluir antes de liberar                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A50         | Volume/mute e mic do sistema por rota correta; balanço Game/Chat e conflitos externos; sidetone e gate; medidor sem captura indevida; alertas ativos vs persistentes; ativação/edição de EQ e gravação SAVE_VALUES com escopo total; estado vazio inequívoco antes de expor Vazio. Ver ASTRO_A50.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| VATA PRO    | Verificar fingerprint antes de abrir escrita; validar efeito/campo/domínio, direção física, brilho 0/restauração por modo e regiões, persistência por campo, flags de cor e paleta Surmount. Preservar Customizável sem editor. Ver REDRAGON_VATA_PRO e plano de iluminação.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| DEX         | [Gates por operação](LOGITECH_DEX.md) e [ensaios](diagnosticos/logitech-dex/RESULTADOS.md). Cabo onboard com leitura validada de identidade, bateria, DPI, LOD bruto, taxa configurada, modo, slot e perfis. Rádio com as mesmas leituras. D05–D08 e D11–D14 rejeitados em onboard. D15–D20 validaram escrita reversível em host por rádio, retorno ao onboard e integridade do perfil 1. D22 mediu movimento no rádio a 8 kHz configurados, com mediana 125 µs e média 4.707 quadros/s. D23 confirmou o estado onboard de referência após ciclo de energia no rádio. D24–D30 confirmaram troca de transporte e escrita reversível também em host pelo cabo. D31 mediu 993 quadros/s com 1 kHz configurado. D32–D37 confirmaram retorno de X a 800 DPI e do modo onboard após inatividade, desligamento e troca do rádio para o cabo. D39–D40 registraram pedidos de reconfiguração sem sinal de perda do enlace. D40 manteve host após 34,18, 64,64 e 133,85 s e encontrou onboard após 342,07 s. Sono efetivo, efeito físico e persistência dos outros ajustes pendentes. A exceção de AGENTS.md cobre apenas a bancada autorizada. Produto e UI suspensos. |

**DEX-PERFIL.** [6A e 6B.1](diagnosticos/logitech-dex/PERFIL.md) documentam formato e backup GET concordante de 0–5. [D42](diagnosticos/logitech-dex/RESULTADOS.md#d42--simulação-offline-da-proposta-6b2) é simulação. 6B.2 autorizado apenas para uma ida e uma restauração do setor 2 desabilitado. D43 cobre o executor em simulação. D47 confirmou a escrita imediata por duas leituras. D48 confirmou retenção e restauração imediata. D49 confirmou a restauração após segundo ciclo. **Persistência validada** para o primeiro X armazenado no setor 2 desabilitado via c0a0 MPM 37.03.0007, 800 → 805 → 800 DPI. Autorização consumida. A continuação DEX-PERFIL-2 detalha os demais campos abaixo. Qualquer divergência interrompe o ensaio e exige quarentena sem repetição. O resultado do ASTRO não libera gravação no DEX.

**DEX-PERFIL-2.** [D50–D65](diagnosticos/logitech-dex/RESULTADOS.md#d50--20122026--dex-perfil-2-mapa-e-backup-de-y) validaram persistência por cabo para Y, LOD e taxa cabeada nos bytes do setor 2 desabilitado. No setor 1 ativo, X 800 → 805 apareceu no sensor imediatamente, após ciclo e no receptor. D63 confirmou retorno de host 810 ao onboard 805 após 412,93 s sem atividade. Restauração integral após cada ensaio e segundo ciclo. Autorizações consumidas. Sem liberação para produto, gravação pelo rádio ou extrapolação para outros campos ativos.

**DEX-PERFIL-3.** [D66–D86](diagnosticos/logitech-dex/RESULTADOS.md#d66--20122026--dex-perfil-3-níveis-e-referência-de-y) validaram aplicação e persistência de Y 805, LOD 1 e 500 Hz no perfil ativo pelo cabo e de X 805 pelo receptor. X 1210 no nível 1 confirmado em memória. O índice 1 persistiu como padrão, mas a partida manteve 800 DPI atuais. Seis restaurações pelo cabo, cada uma verificada após ciclo. Autorizações consumidas. Ativação do nível editado e recuperação de falha durante gravação seguem pendentes. Sem liberação de produto.

**DEX · lotes LIGHTSPEED.** [D87–D94](diagnosticos/logitech-dex/RESULTADOS.md#d87--20122026--lote-a-referências) validaram persistência via c54d no perfil 1 de Y 805 DPI, LOD 1 e taxa cabeada 500 Hz em um ciclo conjunto, e rádio 4000 Hz em outro. Aplicação conferida em 2202.5 e 8061.2 no transporte correspondente. Restaurações imediatas integrais pelo cabo. D95 conferiu a restauração final após ciclo, somente GET pelo receptor. O teste não mede cadência física nem autoriza outros campos ou produto.

No ensaio físico, isolar outros escritores, registrar originais e interromper ao perder identidade, permissão ou leitura confiável. Fazer alteração mínima e reversível, observar, reler e restaurar quando seguro. Gravação persistente exige autorização separada, backup verificável e procedimento de recuperação. Não testar firmware. Preservar evidência histórica sem inventar resultado.

## Desempenho e lançamento

Medir build de desenvolvimento e release no alvo, com Home ociosa, controles ativos, preview visível/oculto, HiDPI e reenumeração. Registrar CPU/GPU/RSS, latência p50/p95, tempo de desenho, FPS efetivo, fila e erros. Baseline e orçamento numérico ficam pendentes de medição. Critérios invariantes: nenhuma animação oculta, nenhuma escrita por quadro, nenhum crescimento contínuo de fila ou memória, interface responsiva ao falhar um serviço. Documentar ambiente e resultados; não aprovar release com capacidade física sem gate ou pendência crítica de segurança. Validar instalação/remoção, regras de acesso mínimas, assets autorizados e licenças antes de distribuição.

## Integração Linux · Etapa 04

- CI e workspace executam fixtures sem acesso ao hardware. Cobrem cenário vazio e falha, revisão e fingerprint incompatíveis, consolidação de interfaces, unidades simultâneas, geração após reconexão/permissão, detecção automática desativada, eventos atrasados e perda de continuidade. A fila em transporte falso cobre limite, cancelamento, timeout, resposta inválida, falha parcial e remoção entre envio e resposta. O SQLite preserva as preferências simuladas em exportação e restauração do modo real.
- O teste abaixo é ignorado pelo CI. Em Arch/Hyprland, reconheceu as duas unidades conectadas sem serial USB, com acesso de configuração negado em ambos os nós. O estado do headset permaneceu desconhecido. PipeWire 1.6.12 e WirePlumber 0.5.19 expuseram os três destinos, associados às rotas ativas Game, Chat e microfone. A disponibilidade dos conectores publicada pelo SPA era desconhecida. O ensaio independente de indisponibilidade usa um nome de socket inexistente.
- WebKitGTK 2.54.3, release como usuário comum, perfil XDG temporário e escala 1. Home real verificada em ambos os temas em 1440×900, 1024×768 e 800×600. A busca manual e a abertura por teclado foram exercitadas com detecção automática desativada. Os cinco cenários de demonstração também foram capturados. Chromium isolado verificou candidato inconclusivo, nome longo, foco no retorno, evento anterior ao snapshot inicial, revisão atrasada, recuperação de falha e alternância grade/lista. Sem a ponte Tauri, a Home mostrou a falha recuperável de inventário e permitiu nova tentativa sem erro de execução não tratado. As capturas permanecem locais.

```sh
cargo test --locked -p alloy-engine passive_linux_bench -- --ignored --nocapture
PIPEWIRE_REMOTE=alloy-test-no-audio cargo test --locked -p alloy-engine passive_linux_without_pipewire -- --ignored
```

Ensaios que exigem autorização separada: repetir a reconexão de uma única unidade em sessão descartável sem aplicativos em uso, comparar gerações antes/depois e verificar falha de acesso em perfil isolado. O teclado pode ser o único meio de entrada e remover a base pode redirecionar áudio do sistema. Uma eventual autorização para ACL deve tratar a interface de teclado compartilhada do VATA. Interromper serviços, aplicar regras udev ou transmitir relatórios exige autorização adicional. Os ensaios observacionais desta etapa usam sysfs, udev e o grafo de áudio, sem essas intervenções.

### Medição no release

Janela de 1024×680 em tema claro, perfis XDG descartáveis, três processos no agregado. Cada ponto tem 11 amostras a intervalos de 0,8 s. CPU representa a fração de um núcleo lógico no intervalo de amostragem. As linhas de repouso e interação agregam três execuções independentes, com 60 ciclos por interação. Os pontos de estabilização começam 8 s após a primeira série de amostras pós-interação. A sessão prolongada é uma execução de 95 s antes das amostras finais. A série foi coletada durante a estabilização do release da etapa.

| Cenário                                            |   CPU | RSS (MiB) | PSS (MiB) | Threads | Descritores |
| -------------------------------------------------- | ----: | --------: | --------: | ------: | ----------: |
| Home simulada, ociosa                              | 0,00% |    634,93 |    285,75 |     101 |          94 |
| Home real, ociosa                                  | 0,12% |    637,72 |    287,17 |     104 |         110 |
| Após 60 ciclos de Configurações, sem troca de tema | 0,25% |    697,32 |    344,46 |     103 |         111 |
| Configurações, após estabilização                  | 0,12% |    666,33 |    314,53 |      90 |         111 |
| Após 60 trocas de tema                             | 0,00% |    664,02 |    313,28 |     100 |         110 |
| Tema, após estabilização                           | 0,00% |    660,25 |    308,45 |      87 |         110 |
| Home real após 95 s de descoberta ativa            | 0,00% |    632,09 |    281,75 |      84 |         110 |

A mediana ociosa de PSS da Home real ficou 1,42 MiB acima da simulada, 32,40 MiB abaixo da referência da Home da Etapa 02 e 70,56 MiB abaixo da Etapa 03 revisada. As linhas de interação isolam ações diferentes do ensaio combinado da Etapa 03. No modo real ocioso, as medianas por processo foram 91,71 MiB no Alloy, 164,13 MiB no WebKitWebProcess e 31,41 MiB no WebKitNetworkProcess. O aumento após Configurações concentrou-se no WebKitWebProcess. A diferença intraexecução após estabilizar foi de 25,92 MiB para Configurações e 20,75 MiB para tema, pelas medianas das diferenças pareadas. O ensaio prolongado permaneceu com 110 descritores. As referências são históricas e a série não determina a causa do crescimento de memória.

A busca manual na bancada gerou duas revisões (busca e conclusão), sem alterar IDs ou gerações. No Chromium, 20 transições de presença/ausência exercitadas individualmente renderizaram em 2–25 ms, incluindo a latência da automação local. Doze idas a Configurações não criaram novas assinaturas de inventário. Esse ensaio usa IPC simulado e não mede latência do udev ou de hotplug físico.

### Correções da revisão do PR #3

- Fixtures integradas do supervisor e do grafo cobrem ACL negada → permitida → negada, reenumeração HID, perda e recuperação do monitor com detecção automática desligada, retorno das três rotas sem recriar o grafo, ausência confirmada, evidência inconclusiva e candidatos novos. A reutilização de índice ALSA, porta USB e ID de objeto foi simulada, incluindo evento tardio de um nó antigo. O teste da publicação confirma que resultados de áudio da geração anterior ficam indisponíveis durante a transição e só voltam com a geração verificada.
- Os ensaios de metadados em diretórios temporários verificam a distinção entre instâncias do filesystem. As correções foram validadas com fixtures e modo simulado, com os ensaios físicos opt-in ainda excluídos. No Chromium isolado, a Home exibiu **Conexão desconhecida** e busca manual acionável por teclado nos temas claro e escuro, preservando o cabeçalho e o layout.
- No WebKitGTK, o release simulado foi medido em três perfis descartáveis, com 11 amostras por execução em 1024×680, tema claro e intervalos de 0,8 s. A mediana foi de 286,35 MiB de PSS, 635,70 MiB de RSS, 0,25% de um núcleo, 102 threads e 94 descritores no conjunto de processos. A referência simulada anterior foi de 285,75 MiB de PSS. A medição desta revisão não estima o custo dos observadores em modo real. O acompanhamento por processo e o ensaio controlado de hotplug seguem indicados.

### Primeiro vínculo de áudio · Segunda revisão do PR #3

Os oito testes novos cobrem enriquecimento e conflito de metadados, evidência ALSA incompleta na primeira observação, diretório ALSA inicialmente ausente com instância USB comprovável, indisponibilidade quando faltam referências, inscrição única nas rotas após recuperar o vínculo, nó anterior ao cartão, reutilização de identificadores durante a espera e sincronização inicial do registro PipeWire. Permanecem os testes de ACL HID, falha de monitor, troca de geração, substituição de unidade e descarte de evento atrasado.

A revalidação de bancada em Arch Linux com Hyprland executa os mesmos ensaios `passive_linux_bench` e `passive_linux_without_pipewire`. O segundo usa um socket de teste inexistente. A coleta observa sysfs, udev e o registro PipeWire como usuário comum. Escritas físicas permanecem bloqueadas.

A primeira série do release em modo real usou três perfis XDG temporários, tema claro e janela de 1024×680, com 11 amostras a intervalos de 0,8 s por ponto. As medianas foram 291,38 MiB de PSS, 637,96 MiB de RSS, 0,12% de um núcleo e 114 descritores no conjunto de processos. Um ensaio adicional fez 12 buscas manuais e aguardou 65 s após a série de amostras pós-busca. O PSS passou de 293,11 para 301,33 MiB e recuou a 295,92 MiB. O total de descritores passou de 114 para 119 e estabilizou nesse valor na janela medida. Os quatro descritores `O_PATH` de sysfs do backend ficaram estáveis. A diferença no total fica em acompanhamento.

## Etapa 05 · ASTRO A50 Gen 4

### Ensaios sem efeitos físicos

O contrato ASTRO só recebe operações semânticas. A demonstração usa `ALLOY_SIMULATION_SCENARIO=present` e, opcionalmente, `ALLOY_ASTRO_DEMO`. Os casos são `on`, `off`, `disconnected`, `low_battery`, `charging`, `stale`, `permission_denied`, `no_game`, `no_chat`, `no_microphone`, `balance` (REF-088), `write_failure`, `external`, `conflict` e `timeout`, além de `connecting`, da [REF-064](#ref-064--aviso-de-espera-da-base), `blocked`, da [REF-068](#ref-068--aviso-de-base-bloqueada), e dos cinco da [REF-058](#ref-058--gravar-os-ajustes-do-headset-sozinho). No modo normal, a escolha de uma fixture não modifica o inventário nem concede acesso. O núcleo testa decodificação, ecos, faixas, geração, falhas de acesso, silêncio, validade de amostra, escala linear e restauração simulada. O shell testa associação e revisão das instâncias, independência do mute, comportamento de falha e balanço simulado.

```sh
cargo test --locked -p alloy-engine passive_astro_node_props -- --ignored --nocapture
```

O teste acima requer A50 e PipeWire ativos e apenas assina parâmetros do grafo. Os valores dos níveis do usuário ficam fora do relatório. Registre apenas as rotas verificadas, quantidade de canais, disponibilidade de mute, versão do ambiente e bloqueio dos controles reais.

### Plano de bancada a autorizar

Usar conta comum, perfil XDG descartável e alvo PC/Xbox modo PC reconhecido pelo fingerprint. Registrar data, adaptação efetiva, geração, capacidades e o que foi confirmado. Antes de cada escrita, excluir escritores concorrentes conhecidos e coletar os valores atuais no transporte correto. Nos primeiros ajustes de ganho, verificar que não há streams relevantes em uso. Parar em perda de identidade, permissão, leitura confiável ou alterações concorrentes. Restaurar apenas alterações próprias cuja instância e revisão ainda confiram, e repetir a leitura após a restauração. Uma confirmação de transporte não é confirmação de estado.

| Gate                    | Pré-condição, efeito mínimo, confirmação e limite                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A · ACL                 | Identificar a interface 06 por metadados e descritor. Conferir a ACL anterior, validar a sintaxe e a ordenação da regra proposta e confirmar sessão local ativa. Instalar só após aprovação do comando específico e reaplicar somente ao nó identificado. Conferir a ACL do ASTRO e comparar com a anterior do VATA. Remover a regra, recarregar e verificar revogação da ACL da interface alvo; uma reconexão controlada pode ser necessária e fica em gate próprio. Processos da conta no assento podem obter acesso à interface enquanto a ACL estiver em vigor. |
| B · HID                 | Confirmar fingerprint, geração HID, exclusão de concorrência e acesso. Consultar identificação e estados sem SET, em lote pequeno. Comparar versões, percentual, headset ligado/desligado e informações não conclusivas. Evitar GET do ID interno expirado. Nada a restaurar; fechar o transporte e invalidar em timeout.                                                                                                                                                                                                                                           |
| C · Game/Chat           | Verificar os dois sinks e guardar ganhos lineares por canal e mute. Testar uma saída por vez com variação de 1 ponto percentual a partir de valor seguro. Confirmar leitura via evento e releitura, preservar proporções, conferir que mute e outra saída ficaram intactos e restaurar o vetor original sem sobrescrever dado externo.                                                                                                                                                                                                                              |
| D · Microfone           | Confirmar exclusivamente o nó de captura físico, sem alterar fonte padrão ou abrir stream. Registrar ganho e mute, testar ganho em 1 ponto e mute separadamente. Verificar ambos por releitura e restaurar. O braço do headset e o estado de mute do host são independentes.                                                                                                                                                                                                                                                                                        |
| E · Balanço             | Com Game/Chat identificados e valores originais guardados, testar primeiro ±1 e centro; validar lote de 500 ms e limites com fixtures antes de ampliar o ensaio real. Confirmar ganhos por canal, independência de mute, mudança externa, centralização e restauração condicional. Queda de rota invalida a operação; não atuar em outro nó.                                                                                                                                                                                                                        |
| F · Sidetone            | Em sessão HID verificada, registrar GET ativo/salvo, mover 1 ponto para dentro do domínio ao concluir o gesto, confirmar ativo/salvo e restaurar o ativo. Exigir observação física independente se for usada para liberar a capacidade.                                                                                                                                                                                                                                                                                                                             |
| G · Noise Gate          | Registrar ambos os presets com GET, selecionar uma opção adjacente autorizada, reler ativo/salvo, verificar o estado e restaurar o preset ativo. Não inferir limiar acústico pelo enum.                                                                                                                                                                                                                                                                                                                                                                             |
| H · Alertas             | Registrar ativo/salvo, reduzir 1 ponto se possível, reler e restaurar o ativo original. Sem som de teste automático ou gravação. Divergência do salvo encerra o ensaio.                                                                                                                                                                                                                                                                                                                                                                                             |
| I · Nível               | Confirmar fonte, ganho, mute, visibilidade e ativação explícita; medir primeiro silêncio e depois um sinal autorizado, sem manter amostras. Verificar encerramento ao sair, ocultar, perder fonte ou foco sustentado, silenciar, revogar e encerrar. Nenhum arquivo, loopback, transmissão ou alteração da fonte padrão.                                                                                                                                                                                                                                            |
| J · Notificação/hotplug | Para alerta real, validar identidade/deduplicação e aceitação do serviço antes de cruzar o limiar. Medir uma emissão por episódio e rearme, sem usar telemetria fictícia. Hotplug é ensaio separado, com áudio e meios de entrada conferidos antes de desconectar; confirmar gerações novas e ausência de reaplicação.                                                                                                                                                                                                                                              |

Proposta de regra restrita, a validar no host antes de qualquer instalação. No alvo Arch, a regra de hidraw em `60-persistent-hidraw.rules` importa as propriedades USB e `73-seat-late.rules` processa a tag `uaccess`. O arquivo proposto `69-alloy-astro-a50.rules` fica entre ambos. Usar `udevadm verify` no arquivo em diretório temporário e consultar no nó exato apenas as propriedades esperadas, sem acionar a regra; conservar o fingerprint e a geração na checagem do Alloy.

```udev
ACTION!="remove", SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ENV{ID_BUS}=="usb", ENV{ID_VENDOR_ID}=="9886", ENV{ID_MODEL_ID}=="002c", ENV{ID_REVISION}=="0000", ATTRS{bInterfaceNumber}=="06", TAG+="uaccess"
```

No Gate A autorizado, instalar esse arquivo com modo 0644 no diretório de regras local e recarregar com `udevadm control --reload`; aplicar apenas ao nó confirmado em ensaio controlado. Para remover, apagar somente a regra instalada e recarregar novamente, depois confirmar a ACL revogada antes de encerrar. As operações privilegiadas seguem a aprovação individual do ambiente e o aplicativo continua como usuário comum. A ACL de sessão não autentica o processo Alloy. [Regras udev](https://www.freedesktop.org/software/systemd/man/latest/udev.html)

### Registro dos Gates A e B

Na sessão local Arch/Hyprland, `udevadm verify` aceitou a regra e os metadados identificaram uma única interface `9886:002c`, revisão `0000`, interface `06`. A regra temporária acrescentou somente à interface do A50 a ACL de leitura/escrita da conta ativa no assento. As duas interfaces do VATA mantiveram a ACL de origem. A rodada GET em Rust, executada como usuário comum, confirmou firmware da base **40372.43** e estado do headset **desligado**. O teste condiciona as consultas seguintes a estado válido do fone; firmware do headset, bateria, retorno de voz, Noise Gate e alertas ficaram sem nova verificação nesse ensaio. A máscara da ACL temporária foi removida junto com a entrada do usuário depois da remoção da regra e do recarregamento seletivo. Confirmou-se a ausência da tag ativa, ACL original idêntica nos três nós e acesso novamente negado ao usuário comum. Nenhum SET, mudança de áudio ou captura ocorreu.

No teste passivo de metadados, a API nativa retornou ganho linear e mute de Game (2 canais), Chat (2 canais) e microfone (1 canal). O array SPA mono exigiu leitura do corpo sem presumir o preenchimento externo do POD; o caso recebeu um teste de regressão com vetores mono e estéreo. O resultado confirma leitura observacional. Escrita PipeWire requer seus gates próprios.

### Validação visual e medição inicial

Controles e Configurações abriram nos dois temas no WebKitGTK real em 1440×900, 1024×768 e 800×600. O teste Chromium usou IPC de demonstração, exercitou ajuste por teclado, menu ancorado, mute, medidor inativo, descarte de revisão atrasada, configuração de limiar e retorno de foco à Home. Em 800×600 com zoom de 200%, a área principal manteve 336 px de largura útil e de rolagem horizontal, inclusive com tooltip em foco. As capturas ficam fora do Git.

O release foi amostrado em janela 1024×680, tema claro e perfis XDG descartáveis, com 11 amostras por execução a intervalos de 0,8 s. CPU é a fração percentual de um núcleo lógico nos processos do Alloy e do WebKit. Medianas de três execuções independentes por cenário principal; cenários de falha com uma execução cada.

| Cenário                                |   CPU | PSS (MiB) | RSS (MiB) | Threads | Descritores |
| -------------------------------------- | ----: | --------: | --------: | ------: | ----------: |
| Home real                              | 0,12% |    290,17 |    641,90 |     105 |         114 |
| Controles simulados                    | 3,19% |    296,32 |    647,71 |     106 |          95 |
| Configurações simuladas                | 3,07% |    295,14 |    646,83 |     104 |          95 |
| Fone desligado, controles simulados    | 3,69% |    295,97 |    647,58 |     107 |          95 |
| HID indisponível, controles simulados  | 4,06% |    293,64 |    645,11 |     105 |          95 |
| PipeWire indisponível, socket de teste | 0,25% |    288,46 |    639,33 |     103 |         102 |

A referência histórica da Home (291,64 MiB de PSS e 114 descritores inicialmente) usa o mesmo tamanho e tema. As telas simuladas consomem cerca de seis MiB de PSS a mais que esta Home real, em cargas diferentes. A atividade de CPU das telas está em acompanhamento durante sessões e navegação mais longas. A sessão curta não determina a causa nem prova presença ou ausência de vazamento. Captura ativa e latência de operações físicas não foram medidas.

No ensaio prolongado, 20 ciclos por teclado alternaram Controles e Configurações e confirmaram a rota persistida em cada navegação. O PSS agregado passou de 303,24 a 339,01 MiB após os ciclos e caiu para 321,04 MiB depois de estabilizar. O processo WebKit da página respondeu pela maior parte da variação (178,91 → 214,84 → 196,84 MiB). O Alloy ficou entre 92,65–92,80 MiB de PSS, e o conjunto conservou 95 descritores. O controle inicial estabilizado registrou 0% de CPU na janela de oito segundos. Após a navegação, o total de 3,25% caiu para 0,25% depois de 20 s. Esses dados servem de acompanhamento, com uma execução prolongada.

No WebKitGTK em modo real, após a restauração da ACL, Controles apresentou os ganhos de Game, Chat e microfone em leitura. A ausência de permissão apareceu nos ajustes nativos e Configurações não apresentou valores HID fictícios. Uma execução de Controles em 1024×680, após oito segundos de estabilização, mediu 0,12% de CPU, 307,34 MiB de PSS, 655,03 MiB de RSS, 105 threads e 115 descritores.

A fila dos sliders recebeu regressões determinísticas para o intervalo de 50 ms, uma operação em voo, preservação da última intenção e descarte após falha ou cancelamento. No Chromium com IPC simulado, mantendo a primeira confirmação em espera, oito ajustes rápidos produziram um único envio adicional com o valor final. No ensaio, os dois envios ficaram separados por 55,5 ms. Uma revisão externa durante a espera descartou o ajuste obsoleto, e a desconexão simulada retornou à Home sem reenviar a intenção pendente. A tela em inglês com nome longo, zoom de 200%, tooltip pelo teclado e Escape manteve a largura de conteúdo dentro da janela.

### Primeira revisão do PR #4

- Com relógio controlado e IPC atrasado, os testes de frontend verificam um envio em voo, a última intenção de cada slider e 50 ms de intervalo mínimo entre ajustes contínuos de controles distintos. Verificam também descarte do temporizador ao trocar de visualização, cancelamento ao abrir as Configurações globais, rejeição de envios com o documento oculto e retorno sem reaproveitar intenções anteriores.
- No Chromium com IPC simulado, eventos de teclado alternaram Game e Chat sob uma resposta atrasada. Os intervalos entre envios foram de 50,5 e 50,3 ms, e cada pedido usou a revisão confirmada anterior. Abrir Configurações globais com outro ajuste em espera cancelou esse ajuste. O IPC já enviado confirmou Game. Ao voltar, foco e rolagem foram restaurados e Chat reapareceu com o último valor confirmado. O retorno também descartou a repetição automática de uma tecla mantida pressionada, um gesto de sidetone ainda sem `keyup` e a abertura anterior do menu Noise Gate. No WebKitGTK, Controles e Configurações foram conferidos novamente nos dois temas a 1440×900, 1024×768 e 800×600.
- Os testes determinísticos do grafo entregam `Props` da instância antiga depois de ativar a nova, antes da leitura fresca. Exercitam mudança de perfil, perda e recuperação de rota dentro da mesma rodada, geração USB após perda do monitor e reaproveitamento de ID de nó. Os níveis antigos ficam ausentes e só a leitura da nova instância avança a revisão. O PipeWire entrega a leitura inicial ao assinar `Props` e libera o ID local do proxy pelo evento `remove_id`. A arquitetura usa um proxy por instância ativa, com verificação adicional dessa instância ao publicar. [Assinatura de parâmetros](https://github.com/PipeWire/pipewire/blob/1.6.12/src/pipewire/impl-node.c#L544-L587) · [Eventos de remoção no cliente](https://github.com/PipeWire/pipewire/blob/1.6.12/src/pipewire/core.c#L66-L76)
- O ensaio passivo real confirmou novamente ganho linear e mute em Game e Chat, com dois canais cada, e no microfone, com um canal. As trocas de perfil, rota e geração foram injetadas nos testes. Serviços pessoais e estado físico permaneceram intactos.
- No release, a Home real mediu mediana de **289,23 MiB de PSS, 114 descritores e 0,12% de CPU** nas mesmas condições de janela e amostragem anteriores, com três execuções. Em Controles real, uma execução estabilizada mediu **301,63 MiB de PSS e 115 descritores**. O acompanhamento de alocação do WebKit após navegação permanece aberto.

Na repetição de 20 ciclos no head de revisão, a PSS agregada foi **294,62 → 334,94 → 316,80 MiB** e os 95 descritores permaneceram estáveis. A CPU voltou a 0,37% do conjunto após estabilização. O WebKit da página mediu 172,86 → 213,00 → 194,86 MiB. O Alloy ficou entre 90,10 e 90,28 MiB e o WebKit de rede ficou em 31,66 MiB.

## Etapa 05.1 · Integração física do ASTRO

A nova rodada temporária dos Gates A e B verificou a interface 06 com o fone ligado. Em uma única execução de 0,63 s, a sonda isolada leu firmware **40372.43** da base, **39964.43** do fone, bateria **73%** sem carga, sidetone **0/0**, Noise Gate **Casa/Casa** e alertas **35/35**. O ensaio não abrangeu SET, carga na base ou a janela do produto. Retirar a regra e reaplicar udev removeu a tag, mas conservou a ACL do assento. A restauração explícita pelo arquivo original voltou a negar acesso e a comparação conferiu as três ACLs originais byte a byte.

O leitor de produção é autorizado separadamente com `ALLOY_ASTRO_HID_READ=read-only` no lançamento Linux. O opt-in vale apenas para o processo, exige a ACL apropriada e não autoriza escrita. A bancada opt-in continua fora do binário normal. O worker testa via fixture visibilidade, suspensão de consultas, expiração monotônica da bateria, troca de geração e perda de acesso. O mesmo contexto USB fica em quarentena após uma resposta inconclusiva. Reiniciar o Alloy ou reabrir o descritor não é um procedimento de recuperação autorizado. Se a unidade ficar em estado desconhecido, confirme uma nova conexão USB da base antes da próxima execução de leitura autorizada.

Para uma instalação persistente da regra, obtenha uma autorização distinta e use o mesmo arquivo estrito e a mesma verificação de interface do Gate A. Registre a ACL anterior antes de instalar. Na remoção, confira o inode, a unidade e a tag, desinstale apenas a regra do Alloy e recarregue udev. Se a ACL persistir, restaure o registro original apenas no nó cuja identidade ainda coincida e confira a diferença de permissões. O bloqueio consultivo do leitor é por inode e limita concorrência entre processos Alloy. Outros programas da mesma conta com acesso podem ignorá-lo.

### Leitura no aplicativo normal

Em uma segunda janela temporária autorizada, o release normal no WebKitGTK/Hyprland abriu a interface 06 e a Home em perfil descartável exibiu **72%**. A verificação acompanhou o descritor do próprio processo e inspecionou a captura local da Home. O roteiro de navegação perdeu o foco antes de completar Controles e Configurações. Essa execução comprova telemetria real no aplicativo na Home. A apresentação das duas telas com dados físicos permanece pendente. Regra, tag e as três ACLs originais foram novamente conferidas após o ensaio.

A falha na assinatura inicial de `Props` usa tentativas limitadas com espera crescente. Cada reinstalação recaptura `Props` pelo proxy próprio e preserva a verificação de instância observacional. Os testes com relógio controlado cobrem falha de bind, primeira leitura ausente, retorno antes do limite e indisponibilidade após esgotar tentativas.

### Escritor PipeWire · evidência e restauração

O primeiro Gate C parou na pré-verificação porque Game estava em uso. Nas primeiras rodadas de D, a transição para 0,99 chegou à fonte, mas o escritor perdeu a associação antes de confirmar. Os ensaios pararam antes do mute. A leitura independente verificou o ganho original de 1,0 após as restaurações autorizadas.

Os testes offline garantem que uma leitura inicial atrasada pode esperar até o mesmo prazo, que uma mudança de instância ou valor externo não pode ser substituída e que atualizações parciais de `Props` só reutilizam outros campos dentro da mesma observação. Esses testes não substituem uma nova confirmação física autorizada. O escritor usa propriedades SPA por canal e o mute real da fonte. A política WirePlumber de volume da rota pode reter alterações do sistema. A restauração em bancada exige uma leitura positiva da instância e dos valores originais. Não há alteração de perfil, rota, padrão ou configuração do gerenciador da sessão.

A restauração condicionada via `wpctl` aceitou a solicitação sem restaurar o ganho por canal observado. O escritor nativo voltou a 1,0 sob nova autorização, confirmado com mute desligado e zero links. A correção consulta propriedades de Node e Device somente quando a máscara indica que elas foram atualizadas. As rotas são associadas ao destino SPA, independentemente da ordem de enumeração. [Máscaras de eventos do protocolo PipeWire](https://github.com/PipeWire/pipewire/blob/master/doc/dox/internals/protocol.dox)

Com as três rotas ociosas, a bancada nativa confirmou e restaurou 100 → 99 → 100% em Game, Chat e microfone. O mute do microfone completou desligado → ligado → desligado. O balanço Experimental completou −1 → 0 → +1 → 0 com atenuação da rota prevista e sem mudança de mute. As confirmações levaram 1–2 ms por intenção. A leitura independente do grafo confirmou as mesmas instâncias, os ganhos e os mutes originais e ausência de links.

No release WebKitGTK/Hyprland com perfil descartável, repetimos as três sequências de ganho, o mute e as quatro posições do balanço pela interface. A confirmação visual junto ao readback independente levou 49–72 ms por gesto. Os valores iniciais foram restaurados entre operações e ao final. Nenhuma seleção de rota, perfil ou fonte padrão foi enviada. A liberação posterior de C, D e E foi aprovada separadamente e requer `ALLOY_ASTRO_AUDIO_WRITE=enabled`.

### Sidetone e Noise Gate · Gates F e G

Com a interface 06 sob ACL temporária, a bancada nativa confirmou Sidetone **0/0 → 1/0 → 0/0** e Noise Gate **Casa/Casa → Torneio/Casa → Casa/Casa**. As confirmações da mudança levaram 6 ms e 10 ms, respectivamente. Após cada restauração, o teste releu os três ajustes ativos e salvos. A fonte de microfone correlacionada estava ociosa e foi revalidada durante o ensaio. A evidência cobre o valor efetivo no protocolo e a restauração.

O release normal confirmou as duas sequências na interface real, cada uma em execução separada autorizada. A mudança ficou visível após 64 ms para Sidetone e 61 ms para Noise Gate, incluindo o gesto e a atualização do renderer. As restaurações apareceram nos mesmos controles com os valores ativo e salvo novamente iguais. Regra removida, tag revogada, três ACLs originais idênticas e acesso HID novamente negado. A liberação posterior foi aprovada separadamente e exige opt-in de execução. O ensaio confirmou mudanças por releitura, sem medir diferença acústica ou persistência física. Transmissão e Noturno ficaram fora da rodada física. A regressão de transporte cobre desligamento após um snapshot válido e verifica ausência de SET. A confirmação posterior ao SET continua coberta pelo teste de releitura divergente.

### Alertas nativos · Gate H

A sonda e a tela Configurações do ASTRO confirmaram a sequência **35/35 → 34/35 → 35/35** dos bancos ativo e salvo. A sonda confirmou a mudança em 14 ms. No Alloy, mudança e restauração ficaram visíveis em 63 e 70 ms, respectivamente. O release mostrou os firmwares 40372.43 e 39964.43 na tela real. O grafo permaneceu igual e o microfone ocioso. A regra temporária foi removida, a tag revogada e as três ACLs comparadas byte a byte com as originais. A liberação posterior aprovou a escrita volátil por opt-in. O ensaio avaliou valores e restauração, sem som de teste nem gravação de estado.

### Medidor · Gate I

O Chromium com IPC controlado mostrou que a medição exige ativação e aceita teclado. As seis combinações de tema e dimensão produziram uma ativação e uma parada, 14 de 20 segmentos a −20 dBFS e largura dentro da área útil. Os primeiros ensaios físicos pararam antes de comprovar todas as fases da captura. O grafo ficou sem links residuais ao final.

O ensaio final autorizado no WebKitGTK/Hyprland confirmou o link exclusivo à fonte ASTRO verificada em 98 ms. O formato esperado foi negociado e o primeiro nível apareceu em 116 ms. Abrir as Configurações globais encerrou o stream em 39 ms. O grafo confirmou a mesma fonte padrão e nenhum link remanescente. O registro contém somente fases, latências e recursos. A liberação normal foi aprovada separadamente. Ela exige opt-in e novo clique para cada sessão. Os testes de controle cobrem reativação no mesmo processo e rejeição de uma parada atrasada de outro canal.

Nesta observação única, o processo Alloy passou de 103,59 MiB de PSS e 60 descritores antes da captura para 116,51 MiB e 72 em captura. Após abrir Configurações, registrou 110,85 MiB e 65 descritores. O WebKit da página registrou, nas mesmas amostras, 214,94 → 210,70 → 216,78 MiB de PSS e 32 → 32 → 33 descritores. A captura durou menos de um segundo, incluiu automação de acessibilidade e a transição final trocou de tela. Os dados servem como observação inicial, sem isolar o custo sustentado da captura.

O teste opt-in `isolated_virtual_meter_disconnects_after_revocation` passou no PipeWire nativo com uma fonte exclusivamente sintética. Ele confirma ganho e mute com restauração dos valores via escritor e releitura independente. No mesmo processo, ativa o medidor duas vezes, confirma nível e verifica a remoção do link após cada parada. Para reproduzir, use runtime e barramento D-Bus descartáveis, servidor com nome `alloy-test`, fonte mono `alloy-test-mic` com `support.null-audio-sink` e classe `Audio/Source/Virtual`, e WirePlumber com perfil `policy`. Verifique que apenas a fonte sintética está presente antes de executar. [Perfis sem monitores de hardware](https://pipewire.pages.freedesktop.org/wireplumber/daemon/multi_instance.html)

### Validação visual e desempenho

As vistas Controles e Configurações foram capturadas no WebKitGTK/Hyprland em 1440×900, 1024×768 e 800×600, nos temas claro e escuro. Em modo real, essas capturas mostram áudio observacional e ausência de acesso HID. Em modo simulado, incluem os valores de demonstração. A 800×600, a rolagem mantém disponíveis os controles abaixo da dobra. Os registros visuais ficam fora do repositório.

O release da Etapa 05.1 mediu 330,29 MiB de PSS na primeira série de Home real, ante 289,23 MiB no histórico da Etapa 05. A comparação pareada recompilou as duas versões com o mesmo comando Tauri e alternou os binários no mesmo host, com perfis novos e ausência de acesso HID. As duas Homes foram conferidas no WebKitGTK. Cada mediana agrega três arranques em 1024×680 no tema claro, com 11 amostras de 0,8 s após cinco segundos de estabilização.

| Home real            | CPU em um núcleo | RSS (MiB) | PSS (MiB) | Threads | Descritores | PSS do Alloy / WebKit da página / rede (MiB) |
| -------------------- | ---------------: | --------: | --------: | ------: | ----------: | -------------------------------------------- |
| Etapa 05 recompilada |            0,12% |    633,69 |    332,19 |     106 |         114 | 111,01 / 189,54 / 31,60                      |
| Etapa 05.1           |            0,00% |    632,16 |    330,54 |     105 |         116 | 111,25 / 187,34 / 31,64                      |

A diferença de memória da primeira série em relação ao histórico não se repetiu na comparação pareada. Uma repetição pareada com a correção do observador PipeWire mediu 335,00 → 335,18 MiB de PSS, 632,93 → 633,82 MiB de RSS, 0,12% → 0,25% de um núcleo e 114 → 116 descritores. O acréscimo de dois descritores está em acompanhamento junto aos canais de despertar do escritor e do medidor. A Home ociosa sem ACL não mede o custo da telemetria ativa, da captura física ou de escritas confirmadas.

Em uma série de 20 ciclos Controles ↔ Configurações por modo, com acessibilidade do WebKit habilitada para dirigir a navegação e o mesmo tamanho de janela, a PSS do modo real passou de 344,28 para 373,31 MiB e recuou a 364,24 MiB após 20 s. Os descritores foram 122 → 126 → 125. No modo simulado, a PSS foi 344,09 → 377,86 → 370,28 MiB e os descritores permaneceram em 100. O WebKit da página concentrou a maior parte da variação. Ao estabilizar a CPU foi 0,12% real e 0,00% em simulação na janela amostrada. A série é única por modo e sustenta acompanhamento, sem diagnóstico de vazamento.

## Etapa 06 · Gates da memória ASTRO

Esta preparação usa os contratos de ASTRO_A50 e as regras de identificação e ACL da Etapa 05.1. Nos gates físicos, usar uma única unidade A50 Gen 4 PC/Xbox em modo PC, fone ligado, nenhum outro configurador ativo e o Alloy como usuário comum. Usar perfil XDG descartável, sem opt-ins de áudio ou escrita nativa. Uma resposta perdida, mudança de invólucro USB/HID, perda de ACL ou divergência inconclusiva interrompe o ensaio. Não reiniciar o Alloy para recuperar uma sessão ambígua. Uma nova execução de leitura exige uma nova conexão USB testemunhada. Capturas, dados dos slots e logs de bancada ficam privados.

| Gate                               | Execução depois da autorização específica                                                                                                                                                                                                                                                                                                                                                       | Resultado esperado e restauração                                                                                                                                                                                                                                                                                          |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Identidade e acesso             | Reutilizar a regra específica da interface 06 e a conferência de fingerprint, testemunhas e ACL descritas na Etapa 05.1. Registrar a ACL original. Iniciar com `ALLOY_ASTRO_HID_READ=read-only ALLOY_ASTRO_EQ_READ=validation ./target/release/alloy-engine` sob perfil descartável.                                                                                                            | O processo reconhece apenas a unidade confirmada. Em erro de identidade ou permissão, encerrar e restaurar a ACL antes de seguir.                                                                                                                                                                                         |
| 2. Leitura dos três slots          | Na visão Equalizador, acionar **Ler memória**. Comparar slot em uso, nomes ASCII sem normalização, ganhos, centros e Q12 de ambos os bancos. Repetir uma vez e inspecionar outro slot. Conferir o indicador e horário da última leitura confirmada. Usar a referência histórica do slot 02 apenas como comparação, pois seu conteúdo pode ter mudado.                                           | Os relatórios de memória são GET, com status do headset e slot em uso consistentes nas duas rodadas. Inspecionar outro slot preserva o indicador em uso e dispensa restauração do headset. Exportar localmente o preset copiado se for preciso comparar parâmetros.                                                       |
| 3. Ativação e 4. aplicação volátil | Ensaiar separadamente somente após o Gate 2. Preparar um destino autorizado e cópia completa dos valores e do slot em uso. Para ativação, escolher outro slot com configuração conhecida. Para aplicação, escolher mudança pequena e uma operação de cada vez. Os vetores `wire_vectors_and_permissions_cover_all_eq_operations` e o lote `verify_volatile` são a base do adaptador de bancada. | Confirmar por GET depois de cada alteração, com banco gravado intacto. Reler a memória completa antes de restaurar. Durante os gates originais, o binário normal bloqueava esses comandos. O executor abaixo existe no binário de teste ignorado e revalida o contexto e cada leitura antes de modificar o campo do gate. |
| 5. Recuperação                     | Usar testes offline e evidências físicas existentes. Simular conflito externo, falha de leitura e interrupção do lote. [Aceite do Gate 5](#gate-5--recuperação-de-falhas-e-alterações-externas)                                                                                                                                                                                                 | O eco exige confirmação por leitura. A restauração exige releitura integral igual ao último estado próprio confirmado, banco gravado intacto e dados opacos iguais ao backup. Distinguir falha anterior à escrita, progresso confirmado e envio pendente. Uma operação ambígua exige inspeção antes de nova ação.         |
| 6. Gravação e ciclo de energia     | Somente em destino autorizado, com backup dos três slots, opções nativas e slot em uso. Comprovar proteção contra persistência de alterações adicionais antes de enviar `61`. Depois de aplicar e reler, autorizar a gravação como operação à parte. Com nova autorização para o ciclo de energia, comparar os bancos após reenumerar.                                                          | O simulador bloqueia gravação se outro slot estiver pendente ou houver mudança nativa fora do destino. O backend físico rejeita `61`. Falta evidência de que todas as configurações que o firmware persiste possam ser enumeradas e comparadas. Enquanto faltar, a gravação fica bloqueada.                               |
| 7. Restauração final               | Comparar cada estado com o backup e restaurar somente alterações próprias confirmadas com identidade/revisão válidas. Se o banco salvo mudou, restauração nativa exige um gate de gravação separado. Encerrar o perfil, remover regra temporária, revogar tag e conferir as ACLs conforme 05.1.                                                                                                 | Confirmar por nova leitura o slot em uso, bancos e ACLs finais. Registrar divergências e interromper se não houver restauração segura.                                                                                                                                                                                    |

Interoperabilidade Command Center Gen 4: em instalação de teste, abrir exportações Alloy dos cinco presets de fábrica e um preset local com extremos Q12 409 e 12288. Reexportar a partir do Command Center e analisar ambos no Alloy. Comparar nomes, centros, ganhos e inteiros Q12, incluindo 6963 e um valor que não coincide com duas casas decimais. Se houver quantização, documentar o número original e o retornado. Fazer a prova sem enviar configurações ao headset. Validação local GTK e leitura INI em ambas as direções pelo Alloy não substituem esse ensaio. [Resultado](#interoperabilidade-astroeq-com-o-command-center)

Sonda de leitura do Gate 2, já compilável e mantida como teste ignorado. Depois de obter autorização específica e ACL, encerrar o Alloy, rodar como usuário comum e guardar o JSON apenas em diretório privado. O gate duplo verifica acesso e tipo de comando. A sonda compara duas leituras dos dois bancos dos três slots e lê Sidetone, Noise Gate e Alertas ativos e salvos como parte do backup conhecido.

```sh
ALLOY_ASTRO_EQ_BENCH=approved-eq-get-only cargo test --locked -p alloy-engine authorized_astro_eq_memory_read -- --ignored --nocapture
```

Executor de Gates 3 e 4, mantido em teste ignorado. Após o Gate 2 e a autorização do destino e do slot original, exigir sessão ociosa, reaplicar a ACL específica se necessário e encerrar outros clientes. A sonda verifica o slot original autorizado e exige concordância integral dos bancos, incluindo bytes adicionais dos nomes, antes de qualquer envio modificador. Selecionar **um** modo específico por ensaio: `approved-eq-activate`, `approved-eq-gain`, `approved-eq-frequency`, `approved-eq-q12` ou `approved-eq-name`. Para alterações de parâmetros, selecionar um slot diferente do que está em uso. A sonda rejeita divergência entre os bancos na pré-condição, registra e descarrega o backup antes da alteração. Ela confirma também Sidetone, Noise Gate e Alertas ativos e salvos antes do ensaio e após cada alteração confirmada. O ensaio de parâmetros modifica apenas a banda 3 em um incremento ou troca apenas o nome por um rótulo de ensaio. Redirecionar a saída para arquivo privado. Após o comando, mesmo em falha, aplicar o Gate 7 para as permissões. Uma falha após transmissão exige inspeção antes de tentar restaurar além da reversão já prevista no executor.

```sh
ALLOY_ASTRO_EQ_BENCH=approved-eq-activate ALLOY_ASTRO_EQ_ORIGINAL_SLOT=3 ALLOY_ASTRO_EQ_SLOT=2 \
  cargo test --locked -p alloy-engine authorized_astro_eq_reversible_trial -- --ignored --nocapture
```

A regressão de perda de continuidade após um GET ambíguo é `ambiguous_eq_read_retires_usb_for_both_reads_and_edits`. A preservação dos nomes e o diagnóstico de lote interrompido são cobertos por `physical_names_keep_ascii_spaces_and_reject_unknown_padding` e `interruption_before_second_write_preserves_own_confirmed_snapshot`.

### Primeira bancada dos Gates 1 e 2

A interface de configuração 06 correspondeu ao descritor esperado. A regra temporária concedeu a ACL somente para o ensaio. A sonda GET em `7957c3d` encerrou na primeira leitura completa com `Malformed`. O erro agregado não identificou qual consulta ou campo foi rejeitado. A leitura no aplicativo e o backup dos três slots ficaram pendentes. O ensaio enviou somente GETs e parou sem repetir.

Após a remoção da regra, a tag ativa `uaccess` desapareceu, mas o nó reteve a ACL. A restauração explícita do backup de permissões devolveu a ACL original byte a byte. O acesso voltou a ser negado e a regra ficou ausente. A sonda agora registra a última consulta GET e, quando o decodificador rejeita uma resposta, identifica o ID do relatório, o status e o comprimento declarado. O registro de falha não imprime o payload. Uma nova rodada exige nova conexão USB testemunhada e autorização própria.

Na rodada seguinte, a nova conexão USB foi testemunhada. A sonda aceitou `GET 54` e `GET 6C`, mas rejeitou o primeiro nome ativo, `GET 6E` do slot 1. O relatório tinha ID `02`, status `02` e comprimento declarado de 52 bytes no corpo. O cabeçalho por si só não identifica a condição rejeitada dentro do corpo. A sonda parou sem repetir, o backup integral continua pendente e a ACL voltou exatamente ao estado original. A mesma rodada não usou SET.

Para isolar o formato sem repetir a leitura completa, a sonda abaixo exige outra autorização e outra conexão USB testemunhada. Ela consulta apenas o estado do fone e o nome ativo do slot 1. Se o decode rejeitar a resposta de nome, grava apenas esse relatório em um arquivo novo com modo 0600, no diretório privado autorizado, sem imprimi-lo. Em caso de falha, não repetir a consulta nem tentar interpretar bytes desconhecidos como preenchimento.

```sh
ALLOY_ASTRO_EQ_BENCH=approved-eq-name-frame ALLOY_ASTRO_EQ_REJECTED_NAME_FILE=/diretorio/privado/relatorio-rejeitado.bin \
  cargo test --locked -p alloy-engine authorized_astro_eq_slot_one_name_frame -- --ignored --nocapture
```

A captura autorizada da consulta isolada confirmou o eco correto e o nome ASCII terminado em NUL, seguido de quatro bytes não nulos no corpo declarado de 52 bytes. A regra foi removida e a ACL original conferida. A regressão `extended_name_reply_preserves_opaque_bytes_in_each_bank_without_allowing_rename` usa bytes sintéticos com a mesma estrutura. A leitura conserva o payload integral na comparação e na sonda de backup, enquanto o IPC recebe apenas o texto. A restauração exata dos bytes adicionais por SET é desconhecida. Qualquer tentativa de renomear um slot com essa extensão em algum banco é rejeitada. Validar novamente a leitura integral em nova conexão autorizada.

A rodada integral em nova conexão confirmou 64 consultas GET, dois snapshots coincidentes dos três slots, cinco bandas por banco, valores nativos conhecidos e slot 03 em uso. Os bancos ativo e gravado coincidiam em todos os slots. Os quatro payloads de nome com bytes adicionais coincidiam entre os bancos dos slots 01 e 03 e ficaram no backup privado. No release WebKitGTK, a árvore de acessibilidade confirmou os três nomes do banco gravado e o marcador histórico do slot 03. A automação parou antes das capturas e da inspeção do outro slot. O teste de ambos os temas permanece comprovado em simulação. Nenhum SET foi enviado. A regra ficou ausente, a tag temporária inativa e a ACL final idêntica à original.

### Primeira ativação do Gate 3

Com as três rotas suspensas, o backup foi reconfirmado antes de transmitir a ativação 03→02. O eco foi aceito, mas o slot mudou durante a leitura integral que deveria confirmar a alteração. O lote retornou `Stale` com uma escrita pendente e zero escritas confirmadas pelo readback. A sonda parou sem reenviar SET. O visor passou a 02, segundo confirmação do usuário, e voltou a 03 pelo botão físico. A ACL final coincidiu com a original. A equivalência integral dos bancos após a restauração física ainda não foi verificada.

A regressão `waits_for_slot_transition_without_retrying_or_accepting_external_changes` cobre a confirmação após o eco. A sonda limita-se a oito GETs espaçados em 100 ms e exige o destino em duas observações consecutivas antes de iniciar a comparação integral. Um terceiro slot, um retorno ao anterior após observar o destino ou uma falha de transporte interrompe o lote. Uma nova rodada física depende de autorização.

### Repetição autorizada do Gate 3

Em nova conexão USB, os três nós de áudio estavam suspensos e sem links. A releitura anterior ao ensaio confirmou o slot 03 e o backup dos dois bancos e dos ajustes nativos conhecidos. A sonda com espera observacional confirmou 03→02→03. Os seis bancos, incluindo os dados adicionais dos nomes, e os ajustes nativos permaneceram iguais ao backup. O usuário confirmou o slot 03 no visor. A sessão da sonda levou 3,35 s, incluindo o backup e as releituras. A regra foi removida, a tag ficou inativa, a ACL coincidiu byte a byte com a original e o acesso voltou a ser negado. A evidência é da sonda restrita. O uso da ativação no Alloy normal ainda depende de validação própria.

### Gate 4 · Ganho de uma banda

Em 7 de dezembro de 2026, a sonda `approved-eq-gain` do commit `e9ed5a6` executou o ensaio autorizado no slot 01 com o 03 em uso. A nova instância USB correspondeu ao ASTRO A50 Gen 4 PC/Xbox em modo PC (`9886:002c`, revisão `0000`, HID 06). Os firmwares de referência da unidade são `40372.43` na base e `39964.43` no fone, registrados em bancada anterior. Os três nós de áudio estavam suspensos e sem links.

Após duas leituras iniciais concordantes, a sonda confirmou por GET a banda 3 no banco ativo em **0 → 1 → 0 dB**. O banco gravado manteve **0 dB** na banda e o slot 03 permaneceu em uso. As leituras integrais confirmaram que o ganho alvo foi a única diferença na aplicação e que os seis bancos voltaram a coincidir com o backup, incluindo os bytes adicionais dos nomes. Sidetone, Noise Gate e Alertas ativos e salvos também coincidiram. A sonda levou 1,64 s. O backup integral e o log ficaram no diretório privado de evidências.

A remoção da regra e a atualização seletiva do udev desativaram a tag `uaccess`, mas o nó reteve a ACL temporária. A restauração a partir do backup devolveu a ACL original byte a byte. A abertura HID voltou a ser negada ao usuário comum e as ACLs das duas interfaces VATA coincidiram com as originais. A evidência de escrita cobre o ganho volátil na sonda restrita.

### Gate 4 · Frequência de uma banda

Em 7 de dezembro de 2026, a sonda restrita `approved-eq-frequency` executou o ensaio no ASTRO A50 Gen 4 PC/Xbox em modo PC (`9886:002c`, revisão `0000`, HID 06). A base foi reconectada e a nova instância USB foi verificada. O usuário confirmou o slot 03 no visor. As três rotas de áudio estavam suspensas e sem links. O ensaio usou o mesmo binário verificado por SHA-256 do ensaio de ganho, na base documental `3e2fdad`.

Após duas leituras iniciais concordantes, o banco ativo da banda 3 do slot 01 confirmou por GET **783 → 784 → 783 Hz**. O ganho ficou em **0 dB** e a largura em **Q12 bruto 8192**. A comparação intermediária confirmou que a frequência alvo foi a única diferença e que o banco gravado manteve **783 Hz**. O slot 03 permaneceu em uso. A releitura final confirmou igualdade dos seis bancos com o backup, incluindo os bytes adicionais dos nomes, e preservação de Sidetone, Noise Gate e Alertas ativos e gravados. A sonda levou 1,60 s. O backup e o log ficaram em evidências privadas.

A regra temporária foi removida e a atualização seletiva do udev retirou a tag ativa `uaccess`. A ACL temporária residual foi restaurada a partir do backup. A ACL original do ASTRO e as ACLs das duas interfaces VATA coincidiram byte a byte, e a abertura HID do ASTRO voltou a ser negada ao usuário comum. A evidência limita-se à frequência volátil de uma banda na sonda. O ensaio não enviou ativação, alteração de ganho ou Q12 como operação independente, nem `SAVE_VALUES`.

### Gate 4C · Q12 de uma banda

Em 9 de dezembro de 2026, a sonda `approved-eq-q12` foi executada como usuário comum no ASTRO A50 Gen 4 PC/Xbox em modo PC (`9886:002c`, revisão `0000`, HID 06), em instância USB diferente da bancada anterior, com descritor correspondente e as três rotas de áudio suspensas e sem links. O binário existente coincidiu por SHA-256 com o usado no ensaio de frequência. A leitura de pré-condição e o backup inicial da sonda concordaram, com o slot 03 em uso e Q12 8192 nos dois bancos da banda 3 do slot 01.

A releitura confirmou **Q12 8192 → 8193 → 8192** no banco ativo, com **0 dB** e **783 Hz** preservados. Apenas Q12 diferiu no estado intermediário. O banco gravado manteve Q12 8192 e o slot 03 permaneceu em uso. Ao final, os dois bancos dos três slots, incluindo os bytes adicionais dos nomes, e Sidetone, Noise Gate e Alertas ativos e gravados coincidiram com o backup. O ensaio durou 1,69 s e não enviou `SAVE_VALUES`. Os logs e o backup integral ficaram privados.

A regra temporária foi removida. O udev retirou a tag ativa `uaccess` e a ACL residual do ASTRO foi restaurada a partir do backup. As ACLs do ASTRO e das duas interfaces VATA coincidiram byte a byte com as originais. A abertura HID voltou a ser negada ao usuário comum. A evidência de escrita cobre essa mudança volátil de Q12 na sonda.

### Gate 4 · Nome de um slot

Em 9 de dezembro de 2026, a revisão dos backups concordantes do Gate 4C confirmou bytes não nulos após o terminador dos nomes nos bancos ativo e gravado dos slots 01 e 03. Esses slots são inelegíveis para o ensaio. O planejador rejeita `SET_NAME` se qualquer banco do destino contiver bytes adicionais sem semântica verificada. A codificação disponível transmite o texto ASCII e o terminador, sem um caminho estabelecido para restaurar a extensão.

O slot 02 foi o único candidato sem essa extensão nos dois bancos dos backups consultados. A codificação do nome original é representável pela sonda, mas a restauração fiel por `SET_NAME` ainda carece de evidência física para esse slot e firmware. A ativação reversível do slot 02 comprovou a troca do slot em uso, sem alterar seu nome. Como o ensaio exige comprovação prévia da restauração fiel, nenhum destino foi aprovado. A sonda de escrita não foi executada, nenhum comando de alteração ou `SAVE_VALUES` foi enviado e nenhuma regra ou ACL foi modificada.

Para reabrir o gate, exigir evidência independente de restauração fiel no slot e firmware autorizados. Antes de qualquer envio em uma futura bancada, reconfirmar em nova conexão o destino fora de uso, os dois bancos concordantes e a ausência de bytes adicionais em ambos. Na execução, confirmar por releitura que só o nome ativo mudou e que a restauração devolveu os dois bancos de todos os slots e os ajustes nativos conhecidos ao backup.

### Gate 4D.1 · Reenvio do nome original do slot 02

Este ensaio foi reaberto exclusivamente para reenviar o nome original do slot 02 com o 03 em uso. `SET_NAME` (`0x6D`) tem o mesmo corpo nas três implementações para nomes ASCII imprimíveis de 1 a 11 bytes: slot, comprimento do nome incluindo o NUL, bytes do nome e NUL. `eh-fifty` codifica com o padrão UTF-8 do Python e confere o eco do comando e slot. `astro-a50-linux` restringe a entrada a ASCII imprimível. O Alloy preserva espaços e aplica sua própria verificação do eco. As duas referências externas encerram a leitura do texto no primeiro NUL. A sonda do Alloy compara também os corpos declarados, incluindo o que vem após o NUL. [eh-fifty](https://github.com/tdryer/eh-fifty/blob/master/eh_fifty.py#L160-L181) · [astro-a50-linux](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/protocol.js#L120-L138)

O teste ignorado `authorized_astro_eq_replay_original_name` tem fase somente GET (`approved-eq-name-replay-read`) e fase de envio (`approved-eq-name-replay-send`). O backup privado em `ALLOY_ASTRO_EQ_NAME_BASELINE` contém a memória dos seis bancos, os seis corpos de nome e os ajustes nativos conhecidos. A fase de envio exige autorização específica posterior à fase GET. Ela reconfirma o backup duas vezes, exige NUL e apenas zeros depois dele nos dois nomes do slot 02 e admite um único comando com o texto extraído do relatório, sem normalizar espaços. Confere o eco e exige duas releituras integrais iguais ao backup. O planejador de produção continua omitindo alterações sem diferença. A sonda não admite ativação, gravação persistente ou escrita nos slots 01 e 03.

Em 9 de dezembro de 2026, após reconexão testemunhada e com as rotas de áudio suspensas e sem links, os GETs confirmaram o slot 03 em uso. Ambos os bancos do slot 02 tinham o mesmo nome terminado em NUL e sem bytes não nulos depois do terminador. O teste offline de preservação de espaços ASCII passou. Após autorização específica, a sonda reconfirmou o backup na mesma instância USB, transmitiu uma única vez `0x6D` com o nome original do slot 02 e recebeu o eco esperado. Duas releituras compararam os seis bancos, os seis corpos de nome completos e Sidetone, Noise Gate e Alertas ativos e gravados. Todos coincidiram com o backup, inclusive o slot 03 em uso. A fase de envio durou 0,94 s. Nenhuma mudança efetiva de nome, ativação ou `SAVE_VALUES` ocorreu.

O acesso foi concedido por ACL temporária somente ao nó HID 06 verificado, sem instalar regra udev. A ACL do ASTRO e das duas interfaces VATA voltou a coincidir byte a byte com o registro original, e a abertura HID voltou a ser negada. Os dados brutos permanecem privados. O resultado comprova o reenvio idêntico nessas condições e fundamenta o ensaio reversível do Gate 4D.2 no slot 02.

### Gate 4D.2 · Alteração reversível do nome do slot 02

Em 9 de dezembro de 2026, após reconexão testemunhada, a interface HID 06 do ASTRO A50 Gen 4 PC/Xbox em modo PC correspondeu ao descritor do Gate 4D.1. A dupla leitura GET confirmou o slot 03 em uso, os dois bancos do slot 02 sem bytes não nulos após o terminador e o backup completo idêntico ao do Gate 4D.1. O binário foi reutilizado após conferência de SHA-256. Uma rota de áudio ativa impediu a execução antes de qualquer envio até as três rotas ficarem suspensas e sem links.

Com autorização específica, a sonda `approved-eq-name` confirmou por releitura **nome original → ALLOY TEST → nome original** no banco ativo do slot 02. O nome ativo foi a única diferença intermediária. O banco gravado, os outros cinco bancos, os dados adicionais dos nomes dos slots 01 e 03 e Sidetone, Noise Gate e Alertas ativos e gravados permaneceram iguais. O slot 03 continuou em uso. A sonda encerrou em 1,56 s, após confirmar ambas as escritas, sem ativação, escrita nos slots 01 ou 03, repetição de comando ou `SAVE_VALUES`.

Uma dupla releitura final somente GET comparou os seis bancos, os seis corpos completos de nome e os ajustes nativos com o backup anterior, byte a byte no registro de comparação. Todos coincidiram. A ACL temporária do ASTRO foi revogada e as ACLs das três interfaces conferidas voltaram a coincidir com as originais. A abertura HID voltou a ser negada ao usuário comum, com a regra udev ausente. Os dados brutos permaneceram privados. A evidência cobre apenas a escrita volátil e a reversão do nome no slot 02 sob essas condições. A restrição para slots com extensão desconhecida permanece.

### Gate 5 · Recuperação de falhas e alterações externas

Aceite concluído para a recuperação offline e o procedimento de bancada. Foram reutilizados os registros físicos dos Gates 1 a 4D. Na primeira ativação do Gate 3, o eco foi aceito, mas a releitura não confirmou a alteração. A sonda interrompeu o lote com zero escritas confirmadas e um envio pendente. A recuperação física do visor e das ACLs naquela rodada teve evidência própria. A comparação integral dos bancos veio na rodada posterior, em nova conexão. Nos ensaios reversíveis bem-sucedidos, a conferência final dos bancos e dos ajustes nativos foi feita contra o backup. A auditoria local dos artefatos privados confirmou a igualdade do backup bruto e da releitura final do Gate 4D.2, bem como as ACLs originais e finais dos Gates 4D.1 e 4D.2.

| Critério de aceite                                                 | Validação                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Preservar backup e impedir restauração sobre alteração externa     | Os testes existentes recusam a escrita se a memória divergir antes da transmissão e só planejam restauração volátil com releitura igual ao último estado próprio confirmado. O planejador agora exige também que os dados opacos de ambos os bancos continuem iguais ao backup. `rollback_rejects_opaque_backup_differences_even_when_readback_matches` cobre a nova proteção e confirma que o plano válido continua disponível.  |
| Distinguir progresso confirmado de envio pendente                  | Os testes existentes cobrem timeout no primeiro envio e perda de permissão antes da segunda escrita. `external_saved_change_after_second_echo_keeps_last_own_state_and_backup` cobre conflito em outro banco gravado após o segundo eco. Mantém um envio confirmado, um pendente, o backup intacto e o primeiro estado próprio confirmado. A simulação verifica que nenhum envio adicional ocorre e que a restauração é recusada. |
| Preservar o rascunho durante alteração externa ou falha de leitura | O teste `an external slot revision can be inspected without rewriting an earlier draft` preserva a seleção e o rascunho anteriores ao inspecionar a nova revisão. A validação sintética já registrada na revisão do PR #6 confirmou a preservação após releitura malsucedida. O horário e o marcador exibidos continuam vinculados à última observação confirmada.                                                                |
| Manter a quarentena HID da conexão observada                       | `ambiguous_eq_read_retires_usb_for_both_reads_and_edits` distingue timeout, resposta parcial ou malformada de divergência coerente e confirma que uma nova instância USB tem uma identidade distinta. A verificação da mesma quarentena precede as rotas de memória, telemetria e ajustes nativos no worker. Reiniciar o aplicativo não é um procedimento de recuperação.                                                         |

Os 12 testes direcionados do módulo de memória passaram. Nenhum novo ensaio físico foi executado e nenhum comando de gravação persistente foi transmitido. O aceite do Gate 5 encerrou os ensaios isolados. A [integração das ações voláteis](#integração-dos-gates-1-a-5-no-alloy) ocorreu em seguida.

### Integração dos Gates 1 a 5 no Alloy

Em 9 de dezembro de 2026, o release Tauri com WebKitGTK 2.54.3 foi exercitado no Arch/Hyprland, em perfil XDG descartável. A autorização cobriu as ações voláteis, a restauração e uma ACL temporária no HID 06. A impressão digital correspondeu à do catálogo e as três rotas ASTRO estavam suspensas e sem links. A automação privada via AT-SPI navegou pelos controles da aplicação e conferiu destino, estado habilitado e confirmação. Os testes de bancada ignorados ficaram fora dessa rodada.

| Fluxo na interface           | Resultado                                                                                                                                                                                                     |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ativar o slot 02 e restaurar | O indicador acompanhou 03 → 02 → 03 após as confirmações por releitura.                                                                                                                                       |
| Aplicar as bandas no slot 01 | Um único lote na banda 3 confirmou ganho 0 → +1 → 0 dB, frequência 783 → 784 → 783 Hz e Q12 8192 → 8602 → 8192. O rascunho de 784 Hz, +1 dB e largura exibida de 2,10 continuou no editor após a restauração. |
| Renomear o slot 02           | O banco ativo confirmou o nome temporário e voltou ao original. O nome do slot 01 ficou protegido pelos dados adicionais e suas bandas puderam ser alteradas.                                                 |
| Botão físico                 | Um toque no botão do headset mudou 03 → 01 e atualizou o marcador sem acionar Ler memória. O rascunho continuou visível. A ativação explícita devolveu o slot 03 e a leitura final confirmou o retorno.       |
| Recuperar os backups         | Cada restauração confirmou o estado original dos seis bancos, do slot em uso e dos ajustes nativos conhecidos. O botão de gravação permaneceu desabilitado durante a rodada.                                  |

Os 124 testes Rust e os 25 testes de frontend passaram. Os 14 testes Rust opt-in ficaram ignorados. Também passaram a geração de contratos, Clippy, formatação Rust e frontend, ESLint, TypeScript e o release Tauri sem bundle.

A ACL do ASTRO e as ACLs das duas interfaces VATA coincidiram com os registros originais. A abertura do HID 06 pelo usuário comum voltou a ser negada.

As capturas privadas da janela real cobrem os temas claro e escuro em 938 × 1008 e 800 × 600, o diálogo de ativação e o marcador do slot 01 após o botão físico. A etapa sintética adicional em Chromium ficou limitada pela aprovação do conector.

### Gate 6A · Investigação e preparação da gravação persistente

**Decisão.** Manter o transporte físico bloqueado para `SAVE_VALUES`. A evidência do Alloy cobre a base `40372.43` e o fone `39964.43` em modo PC. A biblioteca `eh-fifty` e o cliente Astro A50 Linux, derivado dela, descrevem `0x61` como gravação da configuração ativa. Ambos enviam o comando sem payload ou seletor de slot e esperam resposta com `61 00`. O cliente JavaScript observa latência superior a dois segundos e usa 3 s. O timeout atual do Alloy de 1,2 s vale para as operações existentes e não serve como limite para um ensaio de gravação. O eco, mesmo que válido, só pode ser aceito como resposta do comando. Persistência exige releitura e ciclo de energia. [eh-fifty, protocolo](https://github.com/tdryer/eh-fifty#saved-values) · [Implementação do cliente](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/device.js#L174-L176) · [Timeout de referência](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/protocol.js#L9)

| Abrangência                                                                     | Evidência reutilizada e limite                                                                                                                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| EQ dos três slots                                                               | Gates 2 a 5 e integração leram os dois bancos e o slot em uso, inclusive extensões opacas de nome. Os SETs ensaiados foram voláteis. Os registros não demonstram o efeito de `0x61` nos seis bancos ou na seleção.                                                                                                                                                                                    |
| Sidetone, Noise Gate e alertas                                                  | Os backups dos Gates 2 a 5 e as restaurações integradas incluíram ativo/gravado. As mudanças voláteis confirmadas na etapa anterior mantiveram o gravado.                                                                                                                                                                                                                                             |
| Ganho HID do microfone, quatro sliders Stream, EQ do microfone e balanço padrão | Os GETs com bancos ativo/gravado constam da investigação inicial e da sonda histórica. Esses valores não fizeram parte do backup integrado do equalizador. Balanço corrente, ganhos e mute do PipeWire são estados separados dos pares de configuração nativa. [Matriz do dispositivo](DEVICE_CAPABILITIES.md#3-astro-a50-wireless-gen-4--pcxbox) · [Sonda histórica](diagnosticos/hid_probe.py)      |
| Brilho, desligamento automático e outras preferências                           | A referência cita GETs de brilho e timeout (`0x79` e `0x78`) e descreve os setters correspondentes como ineficazes. Escopo em flash, disponibilidade de ambos os bancos, configuração Dolby e demais campos do firmware seguem indeterminados. Ausência de um campo no cliente de referência não prova exclusão da gravação. [Tabela da referência](https://github.com/tdryer/eh-fifty#request-types) |

A checagem offline compara duas leituras concordantes de referência e duas do candidato. Exige bancos inicialmente iguais, inclusive dados opacos, e pares nativos conhecidos completos, válidos e sem alterações pendentes. Só admite o delta de ganho de 1 dB explicitamente previsto na banda e no slot inativo autorizados. Alteração de seleção, nome, frequência, Q12, banco salvo, outro slot ou qualquer par nativo invalida a checagem. Um resultado que coincide nos campos conhecidos continua bloqueado por escopo indeterminado. A checagem não chama transporte, não cria autorização de envio e não altera a simulação existente.

O worker do aplicativo grava um registro privado antes da releitura final que precede a primeira escrita volátil ou restauração. O registro preserva o estado original e o estado imediatamente anterior ao lote, incluindo os seis bancos, a seleção, os dados opacos e os três ajustes nativos monitorados pelo EQ. O arquivo versionado é sincronizado junto ao diretório e publicado sem substituir backups anteriores. Falha na gravação impede o envio. O registro sobrevive à desconexão e à saída do aplicativo e serve à inspeção manual. A identidade disponível é de sessão USB/HID, portanto o arquivo não é associado automaticamente a um dispositivo reconectado nem reaplica alterações. Esses registros já preservam o necessário para reconstruir a referência do EQ. Antes de qualquer ensaio persistente, o registro também terá de incluir o estado nativo completo do escopo comprovado, o candidato autorizado e o estado do envio.

#### Condições para um ensaio reversível posterior

1. Delimitar os campos observáveis para a combinação de firmware da base e do fone. Preparar a restauração da mudança planejada e conter os riscos de campos com cobertura incompleta. A persistência em si será medida no ensaio. O escopo comprovado e as medidas para efeitos colaterais são requisitos para uma eventual liberação no aplicativo. [Decisão de bancada do Gate 6B.1](#gate-6b1--backup-nativo-exclusivamente-get)
2. Autorizar separadamente o dispositivo, a mudança única, o ciclo de energia e a restauração persistente. Confirmar a unidade na mesma instância antes de transmitir e por testemunho físico após reenumerar. A unidade sem serial não pode ser vinculada por modelo, porta ou ID efêmero. Usar perfil descartável, ACL restrita à interface 06, alimentação estável, rotas ociosas, fila exclusiva e nenhum outro cliente configurando o dispositivo.
3. Registrar e sincronizar o backup integral antes de alterar qualquer campo. Partir de dois snapshots concordantes com ativo/gravado iguais. Aplicar a única diferença já reversível em modo volátil e verificar duas releituras concordantes do candidato após gravar o registro em disco. Imediatamente antes do envio, revalidar a mesma identidade, a autorização, a disponibilidade, a revisão e a exclusividade. Registrar duravelmente a intenção pendente antes de uma transmissão. Um mutex do Alloy não exclui clientes externos nem o botão físico.
4. Para um ensaio que venha a ser autorizado, exigir uma transmissão única com timeout próprio. Comparar todos os estados após a resposta e novamente após o ciclo de energia autorizado. Somente o ganho escolhido pode aparecer como persistido. A restauração exigiria reaplicar o valor original, conferir a leitura integral e obter uma segunda autorização de gravação. Após novo ciclo de energia, comparar os bancos e o estado do dispositivo com o backup original.
5. Em timeout, desconexão, conflito ou energia interrompida, preservar os registros e classificar o resultado como indeterminado. Quarentenar a instância ambígua, proibir repetição automática e obter uma nova observação autorizada antes de qualquer decisão de recuperação. Restaurar o acesso do sistema e confirmar a ACL original.

Os três testes offline novos passaram. Eles cobrem a recusa de mudanças externas, leituras incompletas ou instáveis, a reabertura dos backups com os nomes opacos intactos e a rejeição de um diretório inseguro. O Gate 6A foi exclusivamente documental e offline. Nenhuma operação física foi executada. O bloqueio do Gate 6 permanece no transporte e na interface.

### Gate 6B.1 · Backup nativo exclusivamente GET

A sonda [`hid_probe.py astro-native-backup`](diagnosticos/hid_probe.py) completou **35 GETs** no A50 Gen 4 em modo PC. A base informou **40372.43** e o fone ligado **39964.43**. O descritor coincidiu com o catálogo e a sonda verificou a continuidade da mesma instância USB/HID 06 antes e depois de cada consulta. Os três nós de áudio estavam suspensos e sem links. O backup JSON privado contém as duas observações, os pares para o preflight e os identificadores da instância. O arquivo foi sincronizado e recebeu uma soma SHA-256.

| Configuração nativa      |    Ativo |  Gravado |
| ------------------------ | -------: | -------: |
| Ganho HID do microfone   |      77% |      77% |
| Stream Mic               |     100% |     100% |
| Stream Chat              |      69% |      69% |
| Stream Game              |      64% |      64% |
| Stream Aux               |      11% |      11% |
| Sidetone                 |       0% |       0% |
| Noise Gate               | Casa (2) | Casa (2) |
| Alertas                  |      35% |      35% |
| EQ do microfone          |        2 |        2 |
| Balanço padrão Game/Chat |      126 |      126 |

Os **dez pares** coincidiram entre os bancos e entre as duas leituras. O preflight Rust do Gate 6A classificou o backup real como `ScopeUnverified`. Isso registra uma linha de base nativa limpa e estável, com a abrangência de `0x61` ainda aberta. Os seis bancos do EQ vêm da evidência anterior dos Gates 2 a 5. Não foram relidos nesta rodada nem combinados com a leitura nativa como se fossem um snapshot contemporâneo.

| Categoria                             | Implicação para um ensaio controlado                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Diferenças conhecidas                 | Nenhuma das dez configurações nativas observadas impede o ensaio por divergência. Uma diferença futura em qualquer par nativo, nos bancos de EQ, nos bytes opacos ou no slot em uso bloqueia o envio até que seja explicada. A única exceção é o ganho ativo aprovado, após aplicar a mudança do ensaio.                                                                                                                                                                                        |
| Riscos ainda desconhecidos            | Brilho, timeout de desligamento, Dolby e outros campos não enumerados não têm comparação ativo/gravado ou restauração estabelecida nesta bancada. Também permanece aberto se a seleção e os dados opacos dos nomes são afetados por `0x61`. Esses pontos exigem registrar o alcance da observação e decidir como conter o risco residual, incluindo o uso de uma unidade de bancada se a configuração atual não puder ser arriscada.                                                            |
| Condições de isolamento e autorização | Antes de um envio futuro, obter um baseline contemporâneo e concordante do EQ e dos pares nativos, com backup durável. Usar uma instância identificada, outro slot fora de uso para o ganho escolhido, alimentação estável, interface exclusiva, nenhum configurador concorrente e nenhum acionamento do headset durante o lote. Vincular a autorização ao destino, à restauração e aos ciclos de energia. Definir como interromper e inspecionar um resultado ambíguo, sem repetir a gravação. |

O ensaio é que deve medir o efeito de `0x61` nos bancos e a retenção após o ciclo de energia. A pré-condição é ter uma referência comparável, um caminho para reverter a mudança intencional e uma decisão explícita sobre o risco residual dos campos fora da observação. Isso permite avaliar um ensaio isolado sem presumir que o resultado já foi provado, enquanto a gravação pelo produto continua bloqueada.

A bancada do Gate 6B.1 terminou sem SET, `SAVE_VALUES` ou ciclo de energia comandado. O nó original saiu após a coleta e foi reenumerado durante a limpeza. A ACL temporária tinha sido aplicada à instância original. Comparei as ACLs do novo nó e dos dois nós VATA com os registros iniciais. Todas coincidiram, e a abertura do novo HID 06 pelo usuário comum foi negada.

### Gate 6B.2 · Ensaio controlado de SAVE_VALUES

Ensaio restrito a uma unidade A50 Gen 4 PC/Xbox em modo PC, com base `40372.43` e fone `39964.43`. O usuário aceitou o risco residual antes da preparação volátil. Brilho, desligamento automático, Dolby e preferências não enumeradas podem sofrer efeitos fora da observação. A seleção e os bytes opacos dos nomes foram comparados, mas não têm recuperação comprovada em caso de efeito colateral. O ensaio distingue a persistência medida nessa unidade da eventual liberação do comando no aplicativo.

O backup contemporâneo e sincronizado registra duas leituras dos seis bancos do EQ e dos dez pares nativos, com o slot 03 em uso. A bancada reutilizou a sonda HID restrita ao descritor validado e o decodificador, o planejador e o preflight do Alloy. O log privado registra a instância e um marcador pendente sincronizado antes de cada envio modificador. O procedimento interrompe em resposta ambígua ou diferença inesperada. A operação de gravação teve timeout de 3,5 s no roteiro privado. O caminho GET mantém o timeout de 1,2 s.

| Etapa                     | Ganho ativo/gravado da banda 3 do slot 01 | Resultado                                                                                                                                                                                                                                        |
| ------------------------- | ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Backup                    | 0 / 0 dB                                  | Duas leituras concordantes do EQ e dos campos nativos.                                                                                                                                                                                           |
| Preparação volátil        | +1 / 0 dB                                 | O preflight e a comparação dos relatórios confirmaram que apenas o ganho autorizado mudou.                                                                                                                                                       |
| Gravação de ida           | +1 / +1 dB                                | Um `0x61`, com autorização própria. Eco em 1,944 s e duas releituras integrais.                                                                                                                                                                  |
| Primeiro ciclo de energia | +1 / +1 dB                                | O usuário desligou o fone e desconectou a base. A nova instância reapareceu na porta 1-4, e o usuário atestou a mesma base e o mesmo fone. A releitura confirmou a retenção.                                                                     |
| Preparação da restauração | 0 / +1 dB                                 | O preflight confirmou o retorno volátil ao ganho original e preservou os demais campos.                                                                                                                                                          |
| Gravação de restauração   | 0 / 0 dB                                  | Um `0x61`, com autorização separada. Eco em 1,967 s e duas releituras integrais confirmaram o estado do backup antes do segundo ciclo.                                                                                                           |
| Segundo ciclo de energia  | 0 / 0 dB                                  | A nova instância na porta 1-4 confirmou a persistência da restauração. As duas leituras finais coincidiram integralmente com as do backup, inclusive os corpos brutos do EQ, os dados opacos dos nomes, o slot 03 em uso e os dez pares nativos. |

O ensaio enviou dois relatórios `0x61` ao todo, um por autorização. Em cada gravação, a matriz observada mudou somente no ganho da banda 3 do slot 01. As duas releituras posteriores a cada ciclo confirmaram a retenção pelo firmware ensaiado. O resultado não delimita o efeito em campos sem cobertura. A interface e o transporte de produção continuam bloqueando `SAVE_VALUES`. As capturas, os marcadores de envio e as somas SHA-256 ficam em evidência privada.

As ACLs temporárias das duas primeiras instâncias expiraram com a reenumeração. A ACL da última instância foi restaurada explicitamente e coincidiu com a original, assim como as ACLs das duas interfaces VATA. A abertura do HID 06 voltou a ser negada ao usuário comum.

### Bancada das REFs 013 e 017 (18/12/2026)

Ensaio autorizado pelo usuário para decidir o fluxo da memória antes da validação visual dos protótipos. A gravação persistente teve autorização própria, com o slot em uso como destino e o mesmo risco residual aceito no Gate 6B.2. Unidade A50 Gen 4 PC/Xbox em modo PC, base `40372.43`, fone `39964.43`, slot 03 (Bass++) em uso, Alloy fechado, regra udev do pacote e usuário comum. Executor `authorized_astro_ref_013_017`, teste ignorado com um modo por etapa. Cada modo lê duas vezes os seis bancos do EQ e os dez pares nativos antes de agir, confere cada escrita por releitura, não repete envios e só libera os relatórios da própria etapa. Backups, candidatos, marcadores de envio e gravações de áudio ficam no diretório privado de evidências, fora do Git.

Estado inicial: EQ dos três slots com ativo igual ao gravado. Sidetone (ativo 100%, gravado 0%) e alertas (ativo 30%, gravado 35%) estavam alterados sem gravar, como o Alloy faz ao ajustar esses controles.

| Etapa                            | Operação                                                                                                                                                                            | Resultado                                                                                                                                                                                                                                                                                                                       |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A · Escrita no slot em uso       | Banda 1 do slot 03 (_low shelf_ de 95 Hz) de +3 para −3 dB e de volta, duas vezes, 12 s cada                                                                                        | Eco e releitura confirmaram o banco ativo alterado, o gravado intacto e o slot 03 em uso. Estado final igual ao inicial. O usuário não percebeu diferença (ver canais).                                                                                                                                                         |
| Escuta com reativação            | Todas as bandas do slot 03 em −7 dB; ativar o 02 e voltar; escrever os originais; reativar                                                                                          | Confirmado por releitura. Percepção inconclusiva pelo mesmo motivo.                                                                                                                                                                                                                                                             |
| Medição acústica                 | As mesmas fases, com ruído rosa no canal **Jogo** e captação pelo microfone do headset junto à concha. O sidetone fica em 0% durante as fases e volta ao valor ativo                | Tabela abaixo. Estado final igual ao inicial.                                                                                                                                                                                                                                                                                   |
| B · Ativação com edição pendente | Banda 1 do slot 01 de −1 para −7 dB sem gravar; ativar o 01; voltar ao 03; restaurar                                                                                                | A edição continuou no banco ativo do 01 depois de ativá-lo e depois de voltar ao 03, com o gravado intacto. Estado final igual ao inicial.                                                                                                                                                                                      |
| C · Gravação                     | Banda 3 do slot 03 em uso de −1 para 0 dB; sidetone e alertas pendentes mantidos como sonda; um `0x61`                                                                              | Eco em 1,936 s. O slot em uso foi gravado. O sidetone (gravado 0 → 100%) e os alertas (35 → 30%) também. Nenhum outro campo legível mudou.                                                                                                                                                                                      |
| Ciclo de energia 1               | O usuário desligou o fone, reconectou a base e atestou a mesma base e o mesmo fone                                                                                                  | Estado idêntico ao registrado após a gravação.                                                                                                                                                                                                                                                                                  |
| E · Restauração                  | Banda 3 de volta a −1 dB; sidetone e alertas ativos nos valores gravados originais; um `0x61`; ativos de volta a 100% e 30%                                                         | Eco em 1,938 s. Estado idêntico ao backup.                                                                                                                                                                                                                                                                                      |
| Ciclo de energia 2               | Mesmo procedimento                                                                                                                                                                  | Bancos gravados, slot em uso e pares nativos gravados iguais ao backup. Sidetone e alertas ativos voltaram ao gravado (0% e 35%).                                                                                                                                                                                               |
| Escuta do usuário                | Script temporário de alternância de perfis no slot em uso, sem gravar, e perfil "telefone" (−7, −7, +7, +7, −7 dB) escrito sem gravar no slot 01, comparado pelo botão físico de EQ | Com a música no canal Bate-papo, o usuário não percebeu nenhuma troca. Com a música movida para o canal Jogo, percebeu na hora as trocas do script e o perfil telefone ao chegar ao slot 01 pelo botão. O slot 01 foi restaurado e os três slots foram conferidos contra o backup. Os modos temporários foram removidos depois. |

Medição acústica: ruído rosa a −20 dBFS RMS no canal Jogo, captação mono de 16 kHz, nível por oitava relativo à fase original, com a mediana dos quadros, que descarta um ruído de manuseio isolado na fase 3.

| Fase                              | Total | 63 Hz | 125 Hz | 250 Hz | 500 Hz | 1 kHz | 2 kHz | 4 kHz |
| --------------------------------- | ----: | ----: | -----: | -----: | -----: | ----: | ----: | ----: |
| Original (Bass++)                 |   0,0 |   0,0 |    0,0 |    0,0 |    0,0 |   0,0 |   0,0 |   0,0 |
| −7 dB em todas, sem reativar      | −10,9 |  −2,7 |   −8,8 |  −13,4 |  −18,1 | −13,4 |  −8,4 |  −1,4 |
| Slot 02 ativo (controle positivo) |  +1,4 |  +3,6 |   +3,0 |   +0,4 |   −1,1 |  +0,8 |  +3,5 |  +7,0 |
| De volta ao 03 editado            | −10,5 |  −3,2 |   −8,3 |  −12,8 |  −17,4 | −13,3 |  −8,0 |  −1,1 |
| Originais escritos, sem reativar  |  −0,4 |  +1,8 |   −0,9 |   −0,2 |   −0,3 |  −0,1 |  −0,2 |  −0,4 |
| Slot 03 reativado                 |  +0,6 |  +3,3 |   +0,1 |   +0,8 |   +0,7 |  +1,0 |  +0,9 |  +2,1 |

Comprovado nesta unidade e firmware:

1. A escrita volátil de ganhos no slot em uso é aceita e muda o som na hora, sem reativar. Escrever os valores originais desfaz a mudança na hora.
2. Ativar um slot preserva as edições não gravadas do banco ativo, pelo comando do Alloy (releitura) e pelo botão físico (escuta).
3. `SAVE_VALUES` grava o slot em uso, e a gravação persiste após o ciclo de energia.
4. `SAVE_VALUES` é global também na prática: grava os ajustes nativos pendentes (sidetone e alertas) junto com o EQ.
5. Ajustes nativos não gravados voltam ao valor gravado num ciclo de energia que inclui desligar o fone e reconectar a base. Desligar só o fone não bastou no [ensaio de 23/12/2026](#ensaio-da-gravação-automática-no-a50).
6. O EQ atua no canal Jogo.

Não comprovado:

- Que o EQ não atua no canal Bate-papo. A evidência é a percepção do usuário, sem medição acústica nesse canal.
- O efeito de `SAVE_VALUES` sobre edições pendentes de outro slot. O preflight do Alloy e esta bancada nunca enviaram o comando com outro slot pendente. Pelo comportamento global, é provável que também sejam gravadas.
- O efeito em campos sem leitura: Dolby, brilho e desligamento automático.
- Se edições do EQ não gravadas sobrevivem a um ciclo de energia que inclui a base. A desligar só o fone, sobreviveram no [teste de 23/12/2026](#retomada-da-gravação-quando-o-headset-volta).
- A latência e a taxa de escrita aceitáveis durante o arrasto contínuo de uma banda.

O ensaio enviou dois `0x61`, um por autorização, e não altera as travas do aplicativo. O produto continua recusando escrita e gravação no slot em uso e gravação com ajuste nativo pendente até a implementação aprovada das REFs 013 e 017.

Reprodução, cada modo com autorização própria, sem outro configurador ativo e com o Alloy fechado:

```sh
# Comum: ALLOY_ASTRO_EQ_ORIGINAL_SLOT=<slot em uso>; ALLOY_ASTRO_REF_RECORD=<diretório privado> nas etapas C a E.
ALLOY_ASTRO_REF_BENCH=approved-inuse-gain ALLOY_ASTRO_EQ_ORIGINAL_SLOT=3 \
  cargo test --locked -p alloy-engine authorized_astro_ref_013_017 -- --ignored --nocapture
# Outros modos: approved-inuse-listen (ALLOY_ASTRO_REF_LISTEN=write|reactivate e ALLOY_ASTRO_EQ_SLOT de passagem),
# approved-activate-edited (ALLOY_ASTRO_EQ_SLOT fora de uso), approved-save-scope, approved-save-check
# (ALLOY_ASTRO_REF_CHECK_LABEL) e approved-save-restore.
diagnosticos/astro_eq_acustica/medir.sh <diretório privado> 3 2 game   # canal: game ou chat
```

### Integração da gravação persistente no Alloy

**Gravar no headset** usa o worker HID existente, o preflight do Gate 6A, os registros duráveis e a combinação de firmware do Gate 6B.2. O transporte só aceita `SAVE_VALUES` com o gate `eq_save`, ativado por `ALLOY_ASTRO_EQ_SAVE=enabled` junto de `ALLOY_ASTRO_EQ_WRITE=enabled`. O relatório recebe prazo próprio de 3,5 s, e os demais continuam com 1,2 s. Não há nova investigação de firmware: campos sem leitura continuam fora da cobertura e aparecem como risco residual na confirmação.

| Requisito                       | Implementação e verificação                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Habilitação restrita            | A ação só fica disponível com o opt-in e com base `40372.43` e fone `39964.43` lidos na mesma instância USB/HID. O firmware é lido após uma leitura com o headset disponível e novamente antes do envio. Testes: firmware divergente e opt-in ausente não transmitem. Com o fone desligado, nenhum GET de firmware é enviado.                                          |
| Opt-in e confirmação            | O diálogo lista a abrangência global, a checagem prévia, os campos sem cobertura, a combinação validada e a transmissão única. **Confirmar** só é liberado após marcar o aceite dos riscos residuais.                                                                                                                                                                  |
| Seis bancos e dez pares nativos | Duas leituras completas e iguais do EQ e dos pares nativos: Stream Mic, Chat, Game e Aux, ganho HID do microfone, Sidetone, Noise Gate, alertas, EQ do microfone e balanço padrão. A primeira deve coincidir com a revisão exibida. Pares nativos com ativo diferente do gravado bloqueiam o envio.                                                                    |
| Pendências fora do destino      | `check_save` recusa slot em uso, outro slot com ativo diferente do gravado, nome protegido por bytes opacos e destino sem alteração. O motivo aparece junto da ação, sem transmissão nem registro. A simulação de inventário usa a mesma regra.                                                                                                                        |
| Backup e intenção               | O registro `pending`, com as duas leituras, o estado esperado e o firmware, é sincronizado antes de uma última releitura integral. Falha ao gravar o registro impede o envio. O resultado `confirmed` ou `indeterminate` fica em outro arquivo, vinculado ao primeiro.                                                                                                 |
| Transmissão e confirmação       | Um único `0x61`. O eco `61 00` é exigido, mas a conclusão depende de duas releituras iguais ao estado esperado: banco gravado do destino igual ao ativo, demais bancos, dados opacos e pares nativos intactos.                                                                                                                                                         |
| Falhas                          | Timeout, resposta inválida, perda de acesso ou releitura divergente deixam o resultado indeterminado. A instância ambígua entra em quarentena e a sessão bloqueia nova gravação, escrita volátil e restauração volátil. Testes: timeout seguido de nova leitura não gera segundo envio. Um efeito colateral persistido em par nativo interrompe após a gravação única. |
| Nomes com bytes opacos          | Bytes opacos diferentes entre bancos, ou novo nome em slot com extensão, bloqueiam a gravação. A renomeação temporária mantém a restrição anterior.                                                                                                                                                                                                                    |

Seis testes do worker exercitam a sessão real contra um A50 simulado: gravação confirmada com registro gravado antes do envio, cinco recusas prévias, firmware ou opt-in ausente, fone desligado, timeout e efeito colateral persistido. O núcleo cobre os novos layouts GET, o prazo do `0x61`, o gate do transporte e a checagem de prontidão. No inventário simulado, o release WebKitGTK confirmou pela automação AT-SPI a recusa do slot em uso, a marcação de alteração volátil e a gravação simulada, nos temas escuro e claro em 938 × 1008. A largura de 800 px não foi capturada, para não alterar o layout em mosaico da sessão, e a checagem em Chromium ficou fora, sem o MCP `playwright`.

#### Validação física pela interface

Em 9 de dezembro de 2026, o release da branch foi exercitado no Arch/Hyprland com perfil XDG descartável e automação AT-SPI. A unidade foi o A50 Gen 4 PC/Xbox em modo PC, porta 1-5, com descritor igual ao do catálogo. Cada gravação e cada ciclo de energia tiveram autorização própria. As ACLs temporárias ficaram restritas ao HID 06.

A primeira abertura parou na leitura da memória, sem SET ou gravação. A sessão consultava o firmware do fone antes do estado do headset. Com o fone fora de alcance, o GET ficou sem resposta e a instância entrou em quarentena. A consulta passou a seguir a leitura com o headset disponível, com teste de regressão. A rodada recomeçou após a reconexão da base, confirmada pelo kernel como nova instância.

| Etapa                     | Banda 3 do slot 01, ativo/gravado | Resultado na interface                                                                                                                                     |
| ------------------------- | --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Leitura inicial           | 0 / 0 dB                          | Slot 03 em uso, nenhum slot pendente e gravação desabilitada.                                                                                              |
| Aplicação temporária      | +1 / 0 dB                         | Releitura confirmou a alteração. **Gravar no headset** habilitado após validação do firmware.                                                              |
| Gravação de ida           | +1 / +1 dB                        | Um `0x61` após o aceite. Registros `pending` e `confirmed`. Slot 01 sem pendência e slot 03 em uso.                                                        |
| Primeiro ciclo de energia | +1 / +1 dB                        | Nova instância USB. Banco gravado do slot 01 com +1 dB, 783 Hz e largura 2,00, sem pendências.                                                             |
| Restauração temporária    | 0 / +1 dB                         | Releitura confirmou o valor original no banco ativo.                                                                                                       |
| Gravação de restauração   | 0 / 0 dB                          | Um `0x61` com autorização separada. A releitura registrada coincidiu com o backup original nos seis bancos, dados opacos, slot em uso e dez pares nativos. |
| Segundo ciclo de energia  | 0 / 0 dB                          | Nova instância USB. Banco gravado com 0 dB, 783 Hz e largura 2,00, nenhum slot pendente e slot 03 em uso.                                                  |

Foram enviados dois relatórios `0x61`, um por autorização, sem repetição. A comparação integral com o backup usou a releitura registrada pela gravação de restauração. Depois do segundo ciclo, a interface conferiu os bancos exibidos e a ausência de pendências, sem comparar novamente os pares nativos. O registro `pending` da primeira gravação usou um binário anterior à correção do nome do campo `expectedAfter`, sem diferença de conteúdo. Ao final, a ACL do HID 06 voltou a ser idêntica à original e a abertura pelo usuário comum foi negada. As interfaces VATA não foram alteradas. Capturas, registros e somas SHA-256 ficam em evidência privada.

Passaram 136 testes Rust, com 14 opt-in ignorados, e 25 testes frontend. Também passaram contratos, Clippy, formatação Rust e frontend, ESLint, TypeScript e o release Tauri sem bundle.

### Gate 7 · Validação e consolidação final

Em 9 de dezembro de 2026, o Gate 7 reaproveitou as evidências físicas e automatizadas dos Gates 1 a 6 e da integração da gravação. Nenhuma gravação, ciclo de energia ou ensaio aprovado foi repetido. A bancada desta rodada foi exclusivamente GET.

#### Comparação final com o backup original

A sonda privada reaproveitou a captura do Gate 6B.2 e o filtro de consultas de [`hid_probe.py`](diagnosticos/hid_probe.py). Ela não importa nenhum caminho de SET e restringe as consultas aos códigos de leitura do backup. A unidade estava na mesma instância USB que surgiu após o segundo ciclo de energia da integração. O descritor coincidiu com o catálogo, os três nós ASTRO estavam suspensos e sem links, e nenhum outro cliente usava o HID. A ACL temporária foi aplicada somente ao HID 06, sem regra udev.

| Comparação             | Resultado                                                                                                                                                                                                                  |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Firmware e identidade  | Base `40372.43` e fone `39964.43`. Continuidade da instância verificada antes e depois de cada consulta.                                                                                                                   |
| Seis bancos do EQ      | Duas leituras concordantes, com 26 relatórios brutos cada: estado do headset, slot em uso, ganhos, centros e Q12 dos três slots nos dois bancos. Todos iguais byte a byte ao `baseline.json` do Gate 6B.2. Slot 03 em uso. |
| Bytes opacos dos nomes | Os seis corpos completos de nome, inclusive os bytes após o terminador nos slots 01 e 03, coincidiram com o backup.                                                                                                        |
| Dez pares nativos      | Stream Mic, Chat, Game e Aux, ganho HID do microfone, Sidetone, Noise Gate, alertas, EQ do microfone e balanço padrão, ativo e gravado, iguais ao backup.                                                                  |

A sonda fez 87 GETs. A soma SHA-256 do backup original continuou igual à registrada no Gate 6B.2. As ACLs dos sete nós hidraw coincidiram com o registro inicial após a revogação, e a abertura do HID 06 pelo usuário comum voltou a ser negada. Leituras, comparação e somas ficam em evidência privada. Esta comparação fecha a pendência da integração, em que os pares nativos não tinham sido relidos depois do segundo ciclo.

#### Falhas na persistência dos registros

A revisão de `a50_memory.rs` e `a50_backup.rs` confirmou que `write` sincroniza o arquivo e o diretório e propaga qualquer erro. Falhas no backup volátil e no registro `pending` já impediam o envio, mas apareciam como falta de autorização. As quatro gravações do resultado `confirmed` ou `indeterminate` ignoravam o erro. Depois do `0x61`, uma falha de disco deixava o `pending` sem resultado e a interface podia mostrar a gravação confirmada sem aviso.

| Falha                       | Comportamento após a correção                                                                                                                                                                                                                                                                                                  |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Backup volátil ou `pending` | Nada é transmitido. O snapshot publica `recordFailure: "backup"` e a interface informa que nenhum comando foi enviado ao headset. Uma nova tentativa com o diretório utilizável segue normalmente.                                                                                                                             |
| Resultado após `0x61`       | O estado observado continua publicado, inclusive quando a gravação foi confirmada. O snapshot publica `recordFailure: "outcome"`, o registro `pending` permanece e a sessão desabilita e recusa novas escritas voláteis, restaurações e gravações até uma nova conexão. Não há nova tentativa automática de gravar o registro. |

Testes: `an_unwritable_pending_record_blocks_the_save_and_is_reported`, `an_unwritable_volatile_backup_blocks_the_write_and_is_reported` e `an_unrecorded_save_outcome_is_reported_and_blocks_further_writes`. Os nove testes do worker com o A50 simulado passaram.

#### Interface em 800 × 600

O release WebKitGTK rodou no Arch/Hyprland com perfis XDG descartáveis e inventário simulado. A janela flutuante tinha exatamente 800 × 600. A automação AT-SPI cobriu os dois temas.

| Fluxo ou estado                       | Resultado                                                                                                                                                                                                                                          |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Leitura da memória                    | Três slots, slot 02 marcado como em uso simulado e nenhum alerta de registro.                                                                                                                                                                      |
| Confirmação de gravação               | O diálogo coube inteiro na janela. **Confirmar** permaneceu desabilitado até o aceite dos riscos. Esc fechou o diálogo sem alterar o estado. O aceite e a confirmação funcionaram pelo teclado.                                                    |
| Slot em uso                           | Recusa com "Escolha um slot fora de uso. Nada foi gravado.", sem alterar a memória.                                                                                                                                                                |
| Aplicação volátil e gravação simulada | O slot 01 ficou pendente e deixou de ficar após a gravação simulada. A mensagem de rascunho preservado acompanhou a mudança do banco inspecionado, como na rodada anterior.                                                                        |
| Falha de registro                     | Um build temporário e não versionado forçou cada valor de `recordFailure` no snapshot simulado. Os dois alertas quebraram em até três linhas sem transbordar, nos dois temas. O AT-SPI expôs cada alerta como `notification` com o texto completo. |

O anel de foco ficou visível nos botões em ambos os temas. Capturas e árvores de acessibilidade ficam em evidência privada. O Chromium não foi usado nesta rodada.

#### Interoperabilidade e riscos residuais

Na rodada do Gate 7, o host não tinha ambiente com o ASTRO Command Center. O ensaio de interoperabilidade foi feito depois pelo usuário e está registrado na [revisão independente](#interoperabilidade-astroeq-com-o-command-center). Permanecem as restrições do Gate 6B.2 e da integração: `SAVE_VALUES` exige opt-in e a combinação de firmware validada. Brilho, desligamento automático, Dolby e campos não enumerados seguem sem cobertura. A seleção e os bytes opacos não têm recuperação comprovada em caso de efeito colateral, e a renomeação de slots com extensão continua bloqueada.

Passaram 139 testes Rust, com 14 opt-in ignorados, e 25 testes frontend. Também passaram contratos, Clippy, formatação Rust e frontend, ESLint, TypeScript e o release Tauri sem bundle.

### Revisão independente do PR #6

A revisão analisou o PR inteiro em relação à main no commit `2c81e7f`. As correções reutilizaram o A50 simulado do worker e as evidências dos Gates 1 a 7. Não houve ensaio físico nem gravação no headset.

| Achado                                              | Correção e regressão                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Navegar ou minimizar interrompia a confirmação      | A mudança de atividade continua invalidando `view_epoch` e cancelando trabalhos não iniciados. Quando um relatório modificador é autorizado, a operação passa a `transmitted`: as consultas GET de confirmação seguem permitidas fora da visão, mas nenhuma nova escrita é aceita sem o contexto original. Alvo, geração USB/HID e encerramento continuam conferidos a cada consulta. O resultado chega à interface mesmo depois da troca de tela, e a sessão o preserva para a próxima leitura. Um lote interrompido após uma escrita confirmada continua registrado como parcial. Testes: `leaving_the_view_before_sending_refuses_the_write_and_its_reads` e `leaving_the_view_after_sending_keeps_confirmation_reads_only`. |
| Gravação após trocar o slot em uso                  | `check_save` recebe o slot em uso da referência autorizada, que é o backup da operação não resolvida ou a observação confirmada. A divergência retorna `ActiveSlotChanged` antes de qualquer registro ou envio, e o backup da ativação permanece. A simulação usa a mesma regra e renova a referência no ciclo de energia. Teste: `an_unresolved_activation_blocks_the_save_and_keeps_its_backup`.                                                                                                                                                                                                                                                                                                                              |
| `pending` sem desfecho                              | Se a última releitura após o `pending` falhar ou divergir, o registro é fechado com `aborted_before_send` e a causa `final_reread_failed` ou `final_reread_changed`. Se esse desfecho não puder ser gravado, o snapshot publica `recordFailure: "abort"`, sem bloquear novas tentativas, pois nada foi enviado. Testes: `a_change_on_the_final_reread_closes_the_pending_record_as_aborted` e `an_unstored_abort_is_reported_without_blocking_later_saves`.                                                                                                                                                                                                                                                                     |
| Recusa anterior ao envio tratada como indeterminada | Recusas do adaptador por autorização, permissão ou contexto obsoleto passam a ser registradas como `aborted_before_send` com `rejected_before_send`. A sessão não fica em recuperação persistente e a interface informa que nenhum comando foi enviado. Teste: `a_proven_pre_send_rejection_is_aborted_not_indeterminate`.                                                                                                                                                                                                                                                                                                                                                                                                      |
| Reiniciar o aplicativo contornava os bloqueios      | A quarentena HID e os estados de recuperação existiam apenas no processo. O token USB não muda sem reconexão física. O worker passa a gravar em `astro-usb-blocked/` cada conexão em quarentena, com operação EQ interrompida ou com resultado de gravação não registrado, junto com o `boot_id`. Ao iniciar, carrega os bloqueios do boot atual. Uma nova conexão física gera outro token e não herda o bloqueio. Nada é reaplicado. Teste: `blocked_connections_survive_a_restart_only_for_the_same_boot`.                                                                                                                                                                                                                    |
| Crescimento de `astro-eq-recovery/`                 | Os registros continuam imutáveis e sem exclusão automática. A estratégia está em [DATA_MODEL.md](DATA_MODEL.md#retenção-dos-registros-do-eq).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Cobertura de `memory.tsx`                           | A lógica de aceite dos riscos, desfecho da gravação, alertas `recordFailure` e bloqueio de recuperação foi para `memory-state.ts`. `tests/memory.test.mjs` cobre o aceite obrigatório, os desfechos confirmado, bloqueado, abortado e indeterminado, os alertas e os bloqueios. A preservação do rascunho continua coberta pelos testes existentes.                                                                                                                                                                                                                                                                                                                                                                             |

#### Interoperabilidade `.astroeq` com o Command Center

O usuário fez o ensaio no ASTRO Command Center depois da revisão. Foram usados cinco arquivos exportados pelo Alloy: ASTRO, PRO, MEDIA, A50 MOD KIT e o preset local "Alloy Teste Q12", com larguras 0,10, 1,70 e 3,00. Os originais do Alloy ficaram idênticos byte a byte depois do ensaio. Os cinco arquivos foram importados e reexportados pelo Command Center. Nomes, ganhos, frequências e larguras voltaram aos mesmos valores internos no Alloy.

O Command Center escreveu a largura `1.699951171875` como `1.7` em A50 MOD KIT, MEDIA e Alloy Teste Q12. As duas representações voltam ao Q12 6963. O Alloy mantém a exportação com precisão suficiente para recuperar cada inteiro Q12. Duas casas decimais poderiam colapsar inteiros vizinhos. Larguras sem representação exata em duas casas podem ser quantizadas pelo Command Center e devem ser comparadas pelo Q12 após a reimportação. O preset STUDIO não foi ensaiado individualmente, e o ensaio não enviou configuração ao headset. A pendência de interoperabilidade fica encerrada nesse escopo.

#### Validação

No release WebKitGTK com inventário simulado e perfis descartáveis, em 800 × 600 nos dois temas, a ativação simulada 02 → 01 seguida da tentativa de gravar o slot 03 exibiu a recusa por slot alterado, sem gravar. Os textos dos demais desfechos usam a mesma marcação já capturada no Gate 7.

Passaram 146 testes Rust, com 14 opt-in ignorados, e 29 testes frontend. Também passaram contratos, Clippy, formatação Rust e frontend, ESLint, TypeScript e o release Tauri sem bundle.

#### Correções complementares em `a580dbb`

Três pontos restantes foram confirmados com o A50 simulado e corrigidos sem ensaio físico.

| Problema confirmado                                                                                                                                                                                                                 | Correção e regressão                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Uma ativação seguida de outra alteração volátil substituía o backup em memória. O novo `original` já tinha o slot ativado, e `check_save` aceitava o `SAVE_VALUES`. Sem a correção, o teste chegou ao envio com `save_block` vazio. | Enquanto houver um backup volátil não resolvido, as alterações seguintes mantêm o `original` dele. Se o estado voltar ao original, o backup é descartado. A restauração continua retornando ao estado anterior à primeira alteração. Os registros em disco já eram imutáveis. O simulador passou a aceitar `SetGains`. Teste: `a_later_volatile_change_keeps_the_original_active_slot_and_still_blocks_the_save`.                                                                                                                                                                                                                                                          |
| O IPC repetia a checagem de janela visível depois de receber o resultado. Minimizar a janela após o envio trocava o resultado por `Stale`.                                                                                          | `physical_memory` exige janela visível só para iniciar a operação. Depois do `recv`, confere apenas a identidade e as gerações USB/HID no inventário. O worker continua decidindo se o resultado é atual: sem transmissão, a mudança de atividade ainda o descarta. Testes: `a_result_reaches_the_interface_without_a_visible_window_on_the_same_generation` e `a_new_connection_or_a_lost_device_still_discards_the_result`.                                                                                                                                                                                                                                              |
| Uma falha ao ler `astro-usb-blocked/` iniciava o worker sem bloqueios. Uma falha ao gravar um bloqueio ia apenas para o stderr, e um reinício liberava a conexão.                                                                   | `UsbBlocks` falha fechado. Com a lista ilegível, todas as conexões ficam em quarentena até uma nova leitura bem-sucedida. Com um bloqueio não gravado, a conexão segue bloqueada no processo, a gravação é tentada de novo a cada ciclo e escritas físicas do EQ e dos bancos nativos são recusadas. O snapshot publica `recordFailure: "usb_block"` com `writable` e `savable` falsos, e a interface pede para verificar a pasta e reconectar a base antes de reiniciar. `outcome` continua prevalecendo quando também ocorre. Testes: `unreadable_blocks_quarantine_every_connection_until_they_are_read` e `an_unstored_block_is_reported_kept_in_process_and_retried`. |

Passaram 151 testes Rust, com 14 opt-in ignorados, e 29 testes frontend, que agora também cobrem `usb_block`. Contratos, Clippy, formatação, ESLint e TypeScript também passaram. O alerta `usb_block` usa a mesma marcação dos alertas capturados no Gate 7 e não foi capturado de novo no WebKitGTK.

#### Registro preventivo dos bloqueios USB em `f289ca2`

A última revisão apontou uma brecha. Com `astro-usb-blocked/` legível mas sem permissão de escrita, um bloqueio gerado durante uma operação não era gravado. Se o processo terminasse antes de uma nova tentativa, o reinício lia a pasta sem erro, não encontrava o bloqueio e liberava a mesma conexão física sem alerta. Um teste temporário no A50 simulado reproduziu o cenário.

Agora o bloqueio é gravado antes de cada escrita física. Antes de uma operação do EQ ou de um ajuste nativo, o worker grava e sincroniza o bloqueio da conexão no disco. Se essa gravação falhar, a escrita não começa, o snapshot do EQ publica `recordFailure: "usb_block"` e a edição nativa é recusada. O bloqueio só é removido quando a operação termina sem quarentena e sem interrupção. Encerramento, falha ou queda do processo durante a operação mantêm a conexão bloqueada após o reinício. Se a remoção falhar, a conexão também continua bloqueada. A proteção não depende de alertas, de novas tentativas nem de um encerramento normal. A quarentena causada só por leituras continua dependendo da gravação posterior. Com a pasta sem escrita, porém, nenhuma escrita física pode começar.

Na revisão final, `block_usb_in` passou a sincronizar o arquivo e o diretório também quando o bloqueio já existe. Antes, `AlreadyExists` retornava sucesso direto. Se uma chamada anterior tivesse criado o arquivo e falhado no `fsync` do diretório, uma nova tentativa do registro preventivo liberava a escrita sem garantir que a entrada fosse durável. Teste: `an_existing_block_is_reported_durable_only_after_its_directory_syncs`. Ele falha sem a correção.

A quarentena causada só por leituras não bloqueia a entrega. O worker grava o bloqueio no mesmo ciclo em que ocorre a quarentena: no início de cada iteração, depois das leituras e antes de qualquer espera. A janela fica limitada a uma queda do processo dentro desse ciclo ou a uma pasta sem escrita. Na pasta sem escrita, o alerta `usb_block` orienta a reconectar a base antes de reiniciar, e nenhuma escrita física começa enquanto o registro preventivo falhar. Mesmo que o bloqueio de leitura se perca, a escrita seguinte ainda exige o registro preventivo, a leitura do firmware e a dupla leitura concordante. Passaram 154 testes Rust, com 14 opt-in ignorados, além de Clippy, formatação e do release sem bundle.

| Teste                                                                     | Cobertura                                                                                                                                                                                                                                                      |
| ------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `a_read_only_block_directory_never_lets_a_restart_release_the_connection` | Com a pasta sem escrita, o registro preventivo falha e a escrita é recusada com `usb_block`. Um bloqueio registrado antes de a pasta perder a escrita continua valendo depois de uma falha de persistência e de um reinício. Outras conexões não são afetadas. |
| `an_armed_block_is_lifted_only_after_a_clean_write`                       | O bloqueio é removido depois de uma escrita sem problemas. Ele continua valendo após uma operação interrompida ou se a remoção falhar.                                                                                                                         |

Também foi validado no WebKitGTK um build release temporário, não versionado, em que a simulação publicava `recordFailure: "usb_block"`. O alerta apareceu nos dois temas em 800 × 600, em três linhas e sem transbordar, e o AT-SPI o expôs como `notification`. Depois de reverter o build temporário, o release sem bundle foi refeito e o fluxo simulado completo do EQ passou nele. Passaram 153 testes Rust, com 14 opt-in ignorados, incluindo os testes dos controles nativos e do equalizador. Também passaram 29 testes frontend, contratos, Clippy, formatação, ESLint e TypeScript. Não houve ensaio físico.

## Pacote Arch · 06.6.6

Origem candidata (não é release): commit `147b359031a6e806b87eadc7134b73e20f0e2d5a`, arquivo `git archive` pelo `packaging/arch/make-source.sh`. Ambiente: Arch x86_64, `devtools` (chroot limpo por `makechrootpkg -c`), Rust 1.100.1 via rustup, Node 26.15.0. Sem credenciais, sem perfil pessoal, sem hardware.

| Verificação                                                                    | Resultado                                                                                                                                                                                                                                                                         |
| ------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Duas compilações do mesmo commit em chroot limpo                               | Ambas concluídas. Os 49 itens listados e os arquivos instalados, incluindo `/usr/bin/alloy-engine`, são idênticos. Diferem `.PKGINFO` (`builddate`), `.BUILDINFO` e `.MTREE`, por data da compilação; os `.pkg.tar.zst` têm SHA256 distintos. Não investigado além disso          |
| Primeira origem (`85c7620`, antes do ajuste de dependências), duas compilações | Mesmo resultado: binário idêntico                                                                                                                                                                                                                                                 |
| `namcap` no PKGBUILD                                                           | Sem avisos                                                                                                                                                                                                                                                                        |
| `namcap` no pacote                                                             | Três avisos aceitos: `ld-linux` não usado, `hicolor-icon-theme` implícito via gtk3 e `libayatana-appindicator` "talvez desnecessária" (é carregada por `dlopen`, o `namcap` não a vê). Os de `gcc-libs`, `pango`, `libgcc` e `dbus` foram corrigidos na receita                   |
| `ldd` no binário                                                               | Nenhuma biblioteca ausente; resolve `libudev`, `libpipewire-0.3`, `libsqlite3`, `libwebkit2gtk-4.1`, `libgtk-3`, `libsoup-3.0`                                                                                                                                                    |
| `.desktop`, ícones, SVG                                                        | `desktop-file-validate` sem avisos; 9 PNGs e SVG; SVG idêntico à matriz 03B; PNG de 192 px idêntico ao `icon.png`                                                                                                                                                                 |
| Conteúdo                                                                       | Binário, `.desktop`, ícones hicolor, documentação, exemplo udev inativo e `NOTICE`. Sem `.git`, `diagnosticos/`, `experimentos/`, evidências, credenciais, perfis ou caminhos privados (busca por `/home/`, `alloy-engine-private` e `.cargo/registry` no binário e nos arquivos) |
| Commit no binário                                                              | `147b359` presente                                                                                                                                                                                                                                                                |

O pacote não foi instalado no perfil pessoal. A validação definitiva a partir da tag, a instalação e o aceite na sessão Hyprland pertencem a 06.6.7/06.6.8 e à preparação da release.

## Gate da regra udev · 06.6.7

Gate físico autorizado em 11/12/2026, no Arch/Hyprland com a base do ASTRO A50 Gen 4 PC/Xbox (`9886:002c`) conectada, headset ligado e o VATA PRO presente. Regra testada: `packaging/arch/70-alloy-engine.rules` (a mesma que o pacote instala). Binário: o Stable do pacote candidato da 06.6.6 (commit `147b359`), **sem** variáveis `ALLOY_*`, com `XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` descartáveis e a raiz de segurança real. Evidências no arquivo privado do projeto, em `empacotamento/06.6.7-udev/`.

**Diagnóstico.** A regra de exemplo da 06.6.6 combinava `ATTRS{idVendor}`/`ATTRS{idProduct}` (dispositivo USB `1-5`) com `ATTRS{bInterfaceNumber}` (interface `1-5:1.6`). O udev exige todas as chaves `ATTRS` no mesmo ancestral, então ela nunca casaria. A regra validada usa as propriedades `ID_BUS`, `ID_VENDOR_ID`, `ID_MODEL_ID` e `ID_USB_INTERFACE_NUM`, gravadas no hidraw por `usb_id` (importado por `60-persistent-hidraw.rules`). `udevadm verify`: sem falhas.

| Momento                                       | hidraw da interface 06                                          | Demais hidraw (0 a 5: VATA, SR4, receptor) |
| --------------------------------------------- | --------------------------------------------------------------- | ------------------------------------------ |
| Antes                                         | `root:root 600`, sem ACL; tags `:seat:`                         | `root:root 600`, sem ACL                   |
| Com a regra (recarga + `trigger` só no nó)    | `root:root 660`, ACL `user:<sessão>:rw-`; tags `:uaccess:seat:` | Inalterados                                |
| Após reconexão física, regra ativa            | Novo nó com a mesma ACL, aplicada sozinha                       | Inalterados                                |
| Regra removida (recarga + `trigger` só no nó) | `CURRENT_TAGS=:seat:`, mas a ACL do nó atual **persiste**       | Inalterados                                |
| Após nova reconexão, sem regra                | `root:root 600`, sem ACL, tags `:seat:`                         | Inalterados                                |

As interfaces de áudio `00` a `05` (`snd-usb-audio`) não geram hidraw. A única interface HID do ASTRO é a `06`.

**Leitura na Stable.** Com a regra, a Stable abriu o hidraw da interface 06 e exibiu o ASTRO A50 com bateria **85%**, antes e depois da reconexão, sem variável de ambiente e sem ACL manual. O VATA PRO continuou "Sem permissão de acesso", como antes. Sem a regra, a Stable não abre nenhum hidraw e mostra o ASTRO com "Sem permissão de acesso" e bateria indisponível, sem erro. Não houve escrita física, `SAVE_VALUES`, alteração de preset, firmware, `chmod` global, root nem remoção de trava. `astro-usb-blocked/` e `astro-eq-recovery/` permaneceram vazios; nenhum registro pending. Na raiz de segurança só mudou o `import-marker.json` (reescrito pela verificação normal da Stable: `channel: stable`, `result: ok`) e surgiram os locks em `/run/user`.

**Pacote.** O pacote da `v0.1.0` instala a regra em `/usr/lib/udev/rules.d/`, sem script de instalação e sem `udevadm trigger` (hook padrão do pacman só recarrega). Comportamentos de instalação, atualização, remoção e reversão em [RELEASE_POLICY.md](RELEASE_POLICY.md#4-capacidades-físicas-na-stable). Observação: o aceite do pacote candidato da 06.6.6 acima descreve a versão anterior da receita, com a regra apenas como exemplo. O pacote definitivo é compilado a partir da tag na 06.6.8. A regra temporária não ficou ativa após a bancada: `/etc/udev/rules.d/` está vazio.

## Aceite da release Stable · Etapa 06.6

Os critérios de aptidão de uma Stable estão em [RELEASE_POLICY.md](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable). Cada release registra aqui a versão, o commit da tag, o checksum do pacote, o ambiente e o resultado de cada critério. Ensaios físicos anteriores são citados quando a release não altera o caminho envolvido.

Verificações específicas dos canais, preparadas sem hardware:

- **Raiz de segurança.** A raiz não muda com `XDG_STATE_HOME`, `XDG_DATA_HOME` ou `HOME` alterados. Dono diferente, bits de grupo ou outros, link simbólico em qualquer componente, diretório pessoal ausente, erro de E/S e disco cheio recusam as operações físicas e publicam `physicalSafety` com motivo tipado, sem tentativa em laço e sem alternativa para outro diretório.
- **Segurança compartilhada.** Com transporte falso, a quarentena criada por um canal bloqueia escritas no outro, um `pending` sem desfecho bloqueia a gravação nos dois e uma fonte ilegível coloca tudo em quarentena. Repetir com os diretórios legados. A importação copia e compara byte a byte, não sobrescreve conflitos, deixa os originais intactos e bloqueia as operações físicas em falha.
- **Transição.** Nenhuma capacidade física fica disponível antes da importação concluída e do marcador sincronizado. Um registro gravado no legado depois da importação, simulando um binário antigo, é importado e respeitado antes da próxima autorização. Uma quarentena criada pelo binário novo aparece no legado espelhado, e falha no espelhamento recusa a operação.
- **Coordenação.** A segunda instância recebe dispositivo em uso para sessão HID, memória do EQ, escritas PipeWire e medidor, com o canal da dona na mensagem. Bloqueio ou `pending` criado entre a verificação inicial e a aquisição da trava é encontrado na releitura e impede a autorização. O arquivo da trava não é apagado nem substituído em nenhum caminho, e o arquivo informativo da dona não interfere na posse. Depois de encerramento forçado, a trava é liberada e os bloqueios persistentes continuam valendo. `XDG_RUNTIME_DIR` alterado não separa as travas. Diretório de execução ausente ou inseguro recusa as operações físicas.
- **Canais simultâneos.** O comportamento da [tabela da política](RELEASE_POLICY.md#stable-e-development-abertas-ao-mesmo-tempo) é verificado: perfis independentes, mudança feita pela dona tratada como externa na outra instância e Dev em simulação sem disputar a trava.
- **Isolamento.** Alterar tema, ordem e presets em um canal não altera o outro. O Dev não cria nem lê arquivos no perfil da Stable.
- **Capacidades e simulação.** A Stable instalada ignora variáveis de validação, bancada e simulação de dispositivos e não habilita capacidade fora do perfil da release. A prévia RGB e a curva do EQ aparecem identificadas como calculadas e não abrem transporte. Capacidades elegíveis ficam disponíveis sem aviso ou consentimento inicial. Escritas comuns exigem ação explícita; a gravação persistente mantém confirmação e aceite por operação. A perda de elegibilidade impede novos envios e encerra sessões e capturas afetadas com segurança, sem reaplicar ou desfazer estado físico.
- **Dados entre versões.** Backup antes da migração, recusa da migração quando o backup falha, banco mais novo preservado com aviso, registro físico desconhecido tratado como quarentena e retorno declarado no changelog exercitado com perfil descartável.
- **Pacote.** Gerado do checkout da tag, sem credenciais e com o conteúdo conferido. Instalação, atualização, reinstalação e remoção pelo pacman. Dados pessoais e raiz de segurança preservados depois da remoção. Abertura pelo Rofi, classe de janela esperada no Hyprland, bandeja no Waybar e encerramento correto.

### Segurança física compartilhada · 06.6.2

Regressões automatizadas, sem hardware e sem registros pessoais, com diretório pessoal, diretório de execução e diretórios legados temporários injetados em `test_safety`. Processos filhos reais exercitam o ambiente alterado e o encerramento forçado.

| Critério                                                               | Regressão                                                                                                                                                      |
| ---------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Quarentena de um canal bloqueia o outro                                | `safety::a_quarantine_of_one_channel_blocks_the_other`                                                                                                         |
| `pending` de um canal bloqueia a gravação no outro                     | `safety::a_pending_save_of_one_channel_blocks_saving_in_the_other`, `a50_read::writes_stay_closed_before_the_root_is_ready_and_with_a_pending_save`            |
| `HOME` e `XDG_*` alterados não mudam a raiz nem o diretório das travas | `safety::home_and_xdg_variables_never_change_the_root` (processo filho com `HOME`, `XDG_STATE_HOME`, `XDG_DATA_HOME` e `XDG_RUNTIME_DIR` desviados)            |
| Dono, permissão e links simbólicos recusados                           | `safety::wrong_owner_permissions_and_links_are_refused`                                                                                                        |
| Falhas de E/S fecham as operações físicas e chegam à interface         | `safety::storage_failures_close_physical_operations_until_an_explicit_retry`, `inventory::physical_controls_follow_the_shared_safety_state`, `memory.test.mjs` |
| Segunda instância recebe dispositivo em uso                            | `safety::a_second_instance_gets_the_device_in_use`, `inventory::physical_controls_follow_the_shared_safety_state`                                              |
| Trava liberada após encerramento forçado                               | `safety::the_lock_is_released_after_a_forced_termination` (processo filho encerrado com `SIGKILL`)                                                             |
| Conflito de importação coloca tudo em quarentena sem sobrescrever      | `safety::an_import_conflict_quarantines_everything_without_overwriting`                                                                                        |
| Nenhuma capacidade física antes da importação                          | `safety::no_physical_capability_is_released_before_the_import`, `inventory::physical_controls_follow_the_shared_safety_state`                                  |
| Registro legado gravado depois da importação encontrado após a trava   | `safety::a_legacy_record_written_after_the_import_is_found_after_the_lock`                                                                                     |
| A trava nunca é apagada nem substituída                                | `safety::the_lock_file_is_never_removed_or_replaced`                                                                                                           |
| Simulação não toca a raiz                                              | `inventory::simulation_never_touches_the_shared_root`                                                                                                          |
| Espelhamento legado e falha no espelho                                 | `a50_read::shared_blocks_are_mirrored_for_old_binaries_and_lifted_from_both`                                                                                   |
| Regressões das Etapas 05.1 e 06                                        | Suíte completa sem alteração de asserções, exceto o novo parâmetro de estado em `UsbBlocks::report`                                                            |

Resultado inicial em 10/12/2026: `cargo test --locked --workspace` com 59 testes no núcleo e 113 no shell (14 ignorados de bancada), `npm test` com 30 testes, além de `cargo fmt`, `cargo clippy -D warnings`, `contracts:check`, `lint`, `typecheck` e `format:check` sem apontamentos.

#### Revisão corretiva do PR #9

Achados da revisão independente sobre `59cb30b`. As reproduções em `safety::tests::review` falharam no commit revisado (achados 2 a 4) ou demonstraram o mecanismo (achado 1) antes da correção.

| Achado                                                      | Procedência                                                                                                                                         | Regressão                                                                                                                                            | Correção                                                                                                   |
| ----------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| 1 · Ajuste nativo armava o bloqueio antes da trava          | Procedente: o próprio bloqueio voltava como quarentena na releitura, e uma aquisição recusada levava `disarm` a remover o bloqueio armado pelo dono | `a50_read::a_native_write_takes_the_lock_before_arming_its_block`, `review::finding_1_*`                                                             | `begin_native_write` obtém a trava e a releitura antes de armar                                            |
| 2 · Importação concorrendo com bloqueios de outra instância | Procedente: um bloqueio listado no espelho e removido pelo dono voltava à raiz                                                                      | `review::finding_2_an_import_without_the_lock_never_resurrects_a_lifted_block` e variante com processo filho segurando a trava                       | Bloqueios da inicialização atual só são importados sob a trava do dispositivo. Os demais casos são adiados |
| 3 · Legados e espelho dependentes de `XDG_DATA_HOME`        | Procedente: com dados desviados, `~/.local/share/com.alloyengine.desktop` não era lido nem espelhado                                                | `review::finding_3_*`, `layouts_of_both_channels_read_the_same_explicit_sources`, `shared_blocks_are_mirrored_for_old_binaries_and_lifted_from_both` | Legados nas duas bases e espelho na convencional e na desviada                                             |
| 4 · Cópia idêntica aceita sem `fsync`                       | Procedente: depois de falha de `fsync` do diretório, a importação seguinte aceitava a cópia                                                         | `review::finding_4_an_identical_copy_is_synced_before_it_counts`                                                                                     | `fsync` do arquivo e do diretório antes de contar, uma vez por processo                                    |
| Trava até a persistência de operação inconclusiva           | Procedente: a sessão liberava a trava ao fechar, antes do `sync` gravar o bloqueio de uma troca ambígua sem bloqueio armado (leituras)              | `a50_read::the_lock_outlives_an_inconclusive_session_until_its_block_is_durable`                                                                     | A sessão guarda a trava até `release_idle` confirmar todos os bloqueios gravados                           |

Durante a validação, execuções paralelas mostraram uma falha intermitente: um filho criado por outro teste herdava a descrição da trava até o `exec`, e o próprio processo recebia **Em uso**. A aquisição passou a esperar até 200 ms quando o arquivo informativo indica o próprio PID. A suíte `safety` passou 15 vezes seguidas depois disso.

Resultado após a revisão: 59 testes no núcleo e 120 no shell (14 ignorados de bancada), `npm test` com 30, além de `cargo fmt`, `cargo clippy -D warnings`, `contracts:check`, `lint`, `typecheck` e `format:check` sem apontamentos.

#### Segunda revisão do PR #9

A revisão independente de `d2b0345` reprovou a etapa. Todos os achados, inclusive os opcionais, foram corrigidos com regressões que falham sem a correção.

| Achado                                                                                                                                         | Correção                                                                                                                                                                                                     | Regressão                                                                                                                                                                                                                              |
| ---------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A1 · Autoquarentena: uma escrita PipeWire ou o medidor, durante uma operação do EQ armada, liam o bloqueio do próprio processo como quarentena | Cadeado de registros do processo: `arm` grava o bloqueio e o registra como armado. A releitura ignora tokens armados aqui, e `settle` remove o token antes de levantar o bloqueio                            | `second_review::a1_an_armed_block_of_this_process_is_not_read_as_a_quarantine`, `a1_concurrent_clean_operations_never_quarantine_their_own_connection`, `a50_read::a_concurrent_pipewire_write_during_an_eq_write_quarantines_nothing` |
| A1 · Bloqueio mantido continua valendo                                                                                                         | Bloqueio mantido por troca ambígua deixa de ser armado ao terminar a operação e passa a valer para todos                                                                                                     | `a1_a_kept_block_quarantines_once_its_operation_settles`, `a50_read::a_kept_eq_block_still_quarantines_pipewire_and_the_other_channel`                                                                                                 |
| A1 · Variante: importação concorrente ressuscitava um bloqueio removido pelo próprio processo                                                  | A importação lê sob o mesmo cadeado e adia tokens armados (`deferred`, `armed_here`)                                                                                                                         | `a1_a_concurrent_import_never_resurrects_a_block_lifted_by_this_process` (Barrier entre as threads)                                                                                                                                    |
| A2 · O procedimento documentado de conflito não liberava                                                                                       | A liberação passa a ser renomear a cópia `.conflict-*` inspecionada para `.resolved-*`. Os legados e as duas cópias ficam preservados, e a cópia resolvida com os mesmos bytes não volta a gerar conflito    | `a2_a_resolved_conflict_releases_the_root_and_keeps_every_record`                                                                                                                                                                      |
| A3 · `stop_astro_meter` soltava a trava de outra captura, e uma captura terminada sozinha a retinha                                            | A trava pertence à demanda do medidor e vive exatamente o tempo da captura                                                                                                                                   | `meter::the_device_lock_lives_exactly_as_long_as_its_capture`                                                                                                                                                                          |
| TOCTOU entre validação e uso de caminhos                                                                                                       | `RecordDir`: cada diretório é validado uma vez por descritor (`fstat`) e todas as leituras, criações, importações e publicações usam `openat`, `mkdirat`, `renameat` e `unlinkat` relativos com `O_NOFOLLOW` | `record_dir::a_directory_swapped_after_validation_is_never_used`, `links_foreign_owners_open_permissions_and_large_records_are_refused`                                                                                                |
| Desempenho da aquisição                                                                                                                        | Importação reaproveita os descritores, não sincroniza cópias já confirmadas e regrava o marcador só quando algo além do horário muda                                                                         | `perf_probe_acquire_latency` (ignorado, sob demanda)                                                                                                                                                                                   |
| Marcador sem arquivos e `ok` com adiamentos                                                                                                    | Marcador versão 2 com `summary` e `files` (`copied`, `identical`, `conflicts`, `resolved`, `deferred` com motivo) e `result` `ok`, `deferred`, `conflict` ou `failed`, gravado também em falha               | `the_marker_names_files_and_outcomes_and_is_rewritten_only_on_change`                                                                                                                                                                  |
| Marcador idêntico aceito sem `fsync` depois de publicação que falhou ao sincronizar                                                            | Conteúdo idêntico só dispensa a regravação depois de `fsync` do arquivo e do diretório neste processo                                                                                                        | `review::an_identical_marker_is_synced_before_it_counts` (falha sem a correção)                                                                                                                                                        |
| Nova tentativa explícita durante o recuo de uma sessão recusada                                                                                | **Tentar novamente** zera o recuo da sessão HID                                                                                                                                                              | `a50_read::an_explicit_retry_ends_the_backoff_of_a_refused_session`                                                                                                                                                                    |

Desempenho medido com 48 registros legados em ext4: `acquire` passou de p50 2,51 ms para 1,69 ms em debug e 0,84 ms em release (máximo 0,90 ms). Sem mudanças, nenhuma aquisição executa `fsync` e o marcador mantém o mesmo mtime. A espera de até 200 ms na janela do `fork` foi mantida, porque só ocorre quando o arquivo informativo indica o próprio PID.

Achados da validação visual, também corrigidos:

| Problema                                                                                                                                                  | Correção                                                                      | Regressão                                                                                                   |
| --------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| **Tentar novamente** nunca chegava ao backend: `retry_astro_hardware` não estava no manifesto nem na capability, e o Tauri recusava a chamada em silêncio | Comando declarado em `build.rs` e `capabilities/main.json`                    | `ipc-permissions.test.mjs`, que compara comandos registrados, manifesto e capability (falha sem a correção) |
| **Tentar novamente** em **Em uso** não reavaliava o dono, e o estado só mudava na próxima operação                                                        | `probe_busy` tenta cada dispositivo em uso uma vez e solta a trava em seguida | Trecho novo de `inventory::physical_controls_follow_the_shared_safety_state`                                |
| O estado **Preparação** nunca aparecia, porque a preparação rodava antes da janela                                                                        | Preparação em thread própria, depois de `begin_preparation`                   | Validação visual com atraso injetado                                                                        |
| Os controles bloqueados diziam "aguarda validação"                                                                                                        | Texto **Bloqueado pela segurança física.** em cada controle bloqueado         | Validação visual                                                                                            |
| Slider desabilitado parecia ativo                                                                                                                         | Trilho e alça com opacidade reduzida                                          | Validação visual                                                                                            |

Resultado após a segunda revisão: ver [verificações finais](#verificações-finais-da-segunda-revisão).

#### Validação visual no WebKitGTK real

Build release com injeção temporária, nunca versionada, que desvia o diretório pessoal e o de execução para um perfil descartável e atrasa a preparação. Depois de cada build, o arquivo limpo foi restaurado e conferido sem marcas temporárias; o binário final não contém as variáveis injetadas. Perfis XDG descartáveis, `ALLOY_ASTRO_HID_READ=read-only` e `ALLOY_ASTRO_AUDIO_WRITE=enabled`, acionados por AT-SPI, com capturas `grim` nos temas claro e escuro em 1440×900, 1024×768 e 800×600. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0662-visual/`.

| Estado                                      | Provocado por                                  | Verificado                                                                                                  |
| ------------------------------------------- | ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Preparação                                  | Atraso injetado                                | Aviso no topo, controles desabilitados com **Bloqueado pela segurança física.**                             |
| Falha de permissões                         | `alloy-engine/` em `0750`                      | Aviso com o motivo, **Tentar novamente**, foco visível no botão                                             |
| Falha por link                              | Link simbólico em `astro-eq-recovery`          | Motivo de link; o alvo do link continuou vazio                                                              |
| Recuperação da falha                        | `chmod 700` e **Tentar novamente**             | Aviso some, sliders e silenciar habilitados, raiz e marcador criados                                        |
| Em uso pelo Alloy Engine Dev / Alloy Engine | `flock` externo e arquivo informativo do canal | Texto do dono, controles desabilitados, "Medição indisponível", nenhuma abertura da trava em 15 s (inotify) |
| Tentar novamente com a trava retida         | Clique com o dono ativo                        | Estado mantido                                                                                              |
| Recuperação após liberação                  | Fim do processo externo e **Tentar novamente** | Controles habilitados; nenhuma abertura da trava antes do clique; trava livre depois da sonda               |

Sem transbordamento, corte de texto ou sobreposição nas três resoluções. Rolagem normal em 800×600, leitura correta dos estados desabilitados pela árvore de acessibilidade e contraste adequado nos dois temas. O painel de memória do EQ não foi capturado nesses estados, porque o acesso HID sem ACL é recusado antes da segurança física.

#### I6 · Exclusão entre instâncias com o A50 Gen 4

Ensaio com o binário release limpo, raiz e diretório de execução reais, duas instâncias Stable com perfis XDG descartáveis e `ALLOY_ASTRO_METER=enabled` com `ALLOY_ASTRO_HID_READ=read-only`. Nenhuma escrita física, ACL ou regra udev foi alterada. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0662-i6/`.

| Verificação                           | Resultado                                                                                                            |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Identidade                            | `9886:002c` no barramento 1, porta 1-5, `hidraw6` sem ACL de usuário                                                 |
| Primeira instância adquire            | O medidor de A obtém a trava; arquivo informativo com canal e PID de A                                               |
| Segunda instância                     | B mostra os controles físicos bloqueados e não obtém o medidor; nenhuma abertura da trava em 15 s                    |
| Transferência por encerramento normal | Com A fora de foco, a trava fica livre e B a obtém por **Ativar medição**; fechar B libera a trava                   |
| Liberação após encerramento forçado   | `SIGKILL` de A com o medidor ativo, fora de operação física: trava livre em seguida; B a obtém só por ação explícita |
| PipeWire                              | Nenhum link do Alloy remanescente; volumes, mudo e padrões idênticos à referência                                    |
| Raiz real                             | Criada vazia, `0700`, marcador versão 2 com `result: ok` e nenhum arquivo                                            |
| Quarentenas                           | Nenhuma criada                                                                                                       |

Parte HID, com autorização do responsável: ACL temporária `user:<usuário local>:rw` em `/dev/hidraw6` (Astro Gaming Astro A50, `0003:9886:002C`), aplicada e removida com `lxsudo setfacl`, e duas instâncias com `ALLOY_ASTRO_HID_READ=read-only` e `ALLOY_ASTRO_EQ_READ=validation`, sem opt-in de escrita.

| Verificação              | Resultado                                                                                                                                                        |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Sessão HID               | A abre a sessão ao mostrar o dispositivo e obtém a trava: ligado, fora da base, bateria 98%, retorno de voz 0%, Noise Gate Casa                                  |
| Segunda instância        | B mostra **Em uso pelo Alloy Engine**, controles bloqueados, nenhuma abertura da trava em 20 s                                                                   |
| Leitura da memória do EQ | Confirmada na dona: 01 Sharp+, 02 REFERENCE+, 03 Bass++ (slot em uso); **Gravar no headset** desabilitado                                                        |
| Encerramento normal      | Fechar A libera a trava; B continua em **Em uso**, sem tentativa em 10 s, e só assume a sessão por **Tentar novamente**                                          |
| Encerramento forçado     | `SIGKILL` de B com a sessão ociosa, sem leitura em curso: trava livre; nova instância assume e relê a mesma memória                                              |
| Registros e quarentenas  | Nenhum bloqueio nem registro de recuperação; marcador `ok` sem arquivos                                                                                          |
| Restauração              | ACL removida com `setfacl -b` (`user::rw- group::--- other::---`); raiz e diretório de travas criados pelo ensaio removidos; referência final idêntica à inicial |

Nenhuma escrita física, gravação de preset, `SAVE_VALUES`, alteração de firmware, regra udev ou permissão permanente.

**Limitações residuais da 06.6.2.**

- **Binários antigos.** Um binário compilado antes da integração, com opt-in físico, não respeita a trava, as quarentenas da raiz nem o cadeado de registros. O espelhamento no legado da Stable reduz o risco, mas não o elimina, e nada no binário novo pode impedir esse uso. A regra operacional da [RELEASE_POLICY.md](RELEASE_POLICY.md#transição-dos-binários-antigos) continua sendo a mitigação: binários antigos só rodam sem opt-ins físicos ou em simulação. Esta etapa não ensaiou um binário antigo concorrente.
- **Escritas PipeWire concorrentes.** Não houve ensaio físico específico de duas instâncias escrevendo volume ao mesmo tempo. A cobertura é automatizada (`a50_read::a_concurrent_pipewire_write_during_an_eq_write_quarantines_nothing`, `a_kept_eq_block_still_quarantines_pipewire_and_the_other_channel`, `second_review::a1_concurrent_clean_operations_never_quarantine_their_own_connection`) e atende ao critério da etapa. No I6 o PipeWire só foi observado, sem escrita.

#### Verificações finais da segunda revisão

Em 10/12/2026: `cargo fmt --check`, `cargo clippy --locked --workspace --all-targets -D warnings`, `cargo test --locked --workspace` com 59 testes no núcleo e 132 no shell (15 ignorados de bancada e sondagem), `contracts:check`, `npm test` com 31, `lint`, `typecheck`, `format:check` e `npm run tauri build -- --no-bundle` sem apontamentos. As suítes `safety`, `a50_read` e `meter` passaram 20 vezes seguidas. As regressões das Etapas 05.1 e 06 continuam na suíte sem alteração de asserções.

Limitações: o painel de memória do EQ não foi capturado nos estados de segurança provocados por injeção, porque esses perfis não tinham ACL; no I6 ele foi exercitado com a trava real. A medição de desempenho é local (ext4, 48 registros), sem `strace` disponível.

O gate da regra udev continua sujeito aos [gates por capacidade física](#gates-por-capacidade-física).

### Canais e isolamento · 06.6.1

Regressões automatizadas, sem hardware. A instância única usa um `dbus-daemon` privado por teste e nunca toca a sessão do usuário.

| Critério                                                                                                                                            | Regressão                                                                        |
| --------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| Configurações base e Dev resolvem as identidades aprovadas; sobreposição só muda identifier e nome                                                  | `channel::configurations_resolve_to_the_approved_identities`, `channel.test.mjs` |
| Identifier e nome misturados ou desconhecidos impedem a abertura                                                                                    | `channel::mixed_or_unknown_configurations_are_refused`                           |
| Identifier, bandeja, item StatusNotifier e nome de instância distintos                                                                              | `channel::channels_never_share_an_identity_resource`                             |
| Segunda execução do mesmo canal revela a primeira com o token de ativação                                                                           | `instance::a_second_launch_of_the_same_channel_reveals_the_first`                |
| Stable e Dev simultâneos, cada um revelando só a própria janela                                                                                     | `instance::stable_and_development_run_side_by_side`                              |
| Outro barramento de sessão não abre segunda instância do canal                                                                                      | `instance::another_session_bus_never_yields_a_second_instance_of_the_channel`    |
| Diretório de execução inseguro impede a abertura                                                                                                    | `instance::an_unsafe_runtime_directory_refuses_to_start`                         |
| Ativação durante a abertura é guardada até a janela ficar pronta                                                                                    | `instance::activations_during_startup_are_kept_until_the_window_is_ready`        |
| Trava e nome liberados quando a dona encerra (equivale ao encerramento forçado)                                                                     | `instance::the_instance_returns_when_the_owner_exits`                            |
| Dona sem resposta não gera segunda instância                                                                                                        | `instance::an_unresponsive_owner_never_yields_a_second_instance`                 |
| Corrida de quatro execuções elege exatamente uma                                                                                                    | `instance::concurrent_launches_elect_exactly_one_primary`                        |
| Identidades da 06.6.1 mantêm raiz, legados, diretório de travas e canal da dona                                                                     | `safety::channel_identities_keep_the_shared_root_legacy_paths_and_lock_owner`    |
| `tauri dev` abre o Dev; execuções e builds Stable e Dev em diretórios de saída distintos, também com `CARGO_TARGET_DIR`; `--config` avulso recusado | `channel.test.mjs`                                                               |
| Distintivo só no Dev; canal pendente ou indisponível aparece como não identificado, nunca como Stable; script injetado                              | `channel.test.mjs`, `channel::channels_never_share_an_identity_resource`         |

#### Validação no Hyprland e no WebKitGTK real

Builds release `npm run build:stable` (`target/release/alloy-engine`) e `npm run build:dev` (`target/channel-dev/release/alloy-engine`), abertos ao mesmo tempo com perfis XDG descartáveis, `ALLOY_SIMULATION_SCENARIO=present` e nenhum opt-in físico. Driver AT-SPI por PID, `hyprctl`, `busctl` e capturas `grim`. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0661-canais/`. Hyprland 0.57.2, WebKitGTK 2.54.3.

| Verificação                                                                                           | Stable                                            | Dev                                                       |
| ----------------------------------------------------------------------------------------------------- | ------------------------------------------------- | --------------------------------------------------------- |
| Classe e `initialClass` no Hyprland (`app_id`)                                                        | `com.alloyengine.desktop`                         | `com.alloyengine.desktop.dev`                             |
| Título da janela e do documento                                                                       | Alloy Engine                                      | Alloy Engine Dev                                          |
| Nome D-Bus de instância                                                                               | `com.alloyengine.desktop.Instance`                | `com.alloyengine.desktop.dev.Instance`                    |
| Item da bandeja e `Title`                                                                             | `…/tray_icon_tray_app_alloy_engine`, Alloy Engine | `…/tray_icon_tray_app_alloy_engine_dev`, Alloy Engine Dev |
| Diretório de dados, SQLite e WebKit (`WebKitCache`, `CacheStorage`, `storage`, `hsts-storage.sqlite`) | `$XDG_DATA_HOME/com.alloyengine.desktop/`         | `$XDG_DATA_HOME/com.alloyengine.desktop.dev/`             |

- **Medição do `app_id`.** Com `app.enableGTKAppId: true`, a classe continuou `alloy-engine` nos dois canais: no GTK 3 o `app_id` do `xdg_toplevel` vem do nome do programa, e o `GtkApplication` só registrou o nome D-Bus do identifier. O nome do programa passou a ser o identifier, e `enableGTKAppId` ficou desligado, porque uma ativação do `GtkApplication` faz o Tauri repetir o `setup`.
- **Instância única.** Segunda Stable e segundo Dev, com os dois canais abertos, saíram com código 0 em cerca de 40 ms, sem criar nada nos perfis próprios (nenhum banco, WebKit ou diretório). Três Stable disparadas juntas após `kill -9` da anterior: uma janela, duas saídas com código 0. O `kill -9` liberou o nome de imediato.
- **Bandeja.** Com **Minimizar para a bandeja** em cada canal, os dois itens coexistiram. Fechar o Dev ocultou só o Dev; a Stable seguiu mapeada. Uma nova execução do Dev restaurou a janela e recebeu o foco, e o mesmo valeu para a Stable. Com a janela visível sem foco, a nova execução também moveu o foco (`misc:focus_on_activate = true` nesta sessão).
- **Isolamento.** No Dev: tema claro, Home em lista, rota do ASTRO, fechamento para a bandeja e o preset **Canal Dev 0661**. A Stable manteve tema do sistema, grade, nenhuma rota e nenhum preset. Reabrir o Dev restaurou tema e rota. Em `XDG_CACHE_HOME` só apareceram caches genéricos do GTK e do Mesa. Renomeação e ordem da Home ficam nas tabelas do mesmo SQLite por canal.
- **Encerramento.** Encerrar ou matar um canal não alterou o outro.
- **Distintivo.** `DEV` após a marca, com borda e texto em `--alloy-accent`, nos temas claro e escuro em 1440×900, 1024×768 e 800×600, sem transbordamento nem mudança de layout. A Stable não exibe distintivo. Capturas feitas com o outro canal oculto na bandeja, para evitar sobreposição de janelas flutuantes.

**Segurança física.** A identidade nova só altera o canal gravado nos registros e exibido na mensagem de dispositivo em uso. Raiz, legados, espelho, diretório e nome das travas não dependem dela, e as 142 regressões do shell continuam passando (15 de bancada e sondagem ignoradas), inclusive as da 06.6.2 sem alteração de asserções. O I6 não foi repetido: nenhum caminho de trava, leitura HID, medidor ou importação mudou.

#### Revisão corretiva do PR #10

Achados confirmados por regressão antes da correção, a partir de `69b99f0`:

| Achado                                                                               | Confirmação                                                                 | Correção                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------ | --------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Dois barramentos D-Bus davam duas instâncias do mesmo canal e perfil              | Teste temporário com dois `dbus-daemon`: as duas Stable primárias           | Trava `flock` por canal em `/run/user/<UID>/alloy-engine/instance-<identifier>.lock`, validada como as travas da 06.6.2 e nunca removida. O D-Bus só leva a ativação; dona inalcançável no barramento resulta em recusa |
| 2. Diretório exclusivo do Dev só no `build`; `CARGO_TARGET_DIR` do ambiente ignorado | Regressão em `channel.test.mjs` falhou no script anterior                   | Stable usa a base (`CARGO_TARGET_DIR` ou `target/`), e o Dev usa `<base>/channel-dev`, em `dev` e `build`. Base dentro de `channel-dev` é recusada                                                                      |
| 3. Ativação antes de `APP` ou da janela era descartada                               | Leitura do código: `APP` só existia dentro do `setup`, e a janela só depois | `ActivationGate` guarda a última ativação e a aplica logo após o `show()`                                                                                                                                               |
| 4. Falha do IPC fazia o Dev se apresentar como Stable                                | O estado inicial `null` era tratado como Stable                             | O backend injeta o canal por script de inicialização somente leitura; o IPC fica como alternativa. Pendente ou indisponível mostra `?` neutro, **Canal não identificado**, e o título correspondente                    |

Validação repetida só no que mudou, com os builds release dos dois canais, perfis descartáveis novos e simulação:

- Segunda Stable disparada 150 ms após a primeira, durante a abertura: encaminhada (código 0), uma janela.
- Segunda Stable com `DBUS_SESSION_BUS_ADDRESS` de um `dbus-daemon` privado: recusada em 2 s (código 1, “já está aberto em outra sessão”), sem criar nada no perfil.
- Travas `instance-com.alloyengine.desktop.lock` e `instance-com.alloyengine.desktop.dev.lock` criadas com `0600`.
- Distintivo `DEV` pelo script injetado, anunciado como **Canal de desenvolvimento**; a Stable sem distintivo. Estado não identificado verificado no Chromium (Playwright), com o frontend sem Tauri e o IPC falhando, nos dois temas em 800×600: `?` em `--alloy-muted` e título **Alloy Engine · canal não identificado**. Esse estado não ocorre no app real.
- **Renomeação e ordem da Home.** No Dev, o ASTRO foi renomeado para **A50 Dev 0661**, a ordem passou a **Ordem personalizada** e o card foi movido com `Alt+Seta para baixo` (VATA antes do A50). O banco Dev registrou nome, ordem e preferência; o da Stable continuou sem nome personalizado, sem ordem e com a ordem original na Home.
- `npm run tauri dev` abriu o Dev a partir de `target/channel-dev/debug/`.

Evidências em `evidencias-0661-canais/` (`r-*`, `revisao/`).

**Limitações.** O foco ao reabrir depende da política do compositor; o token `XDG_ACTIVATION_TOKEN` é repassado quando o lançador o fornece, mas não foi ensaiado com `focus_on_activate` desligado. Sem barramento de sessão ou com o diretório de execução do usuário ausente ou inseguro, o aplicativo não abre. Uma dona sem resposta por 5 s, ou aberta em outra sessão, faz a nova execução sair com erro, sem abrir uma segunda instância. Autostart continua não implementado. A geometria da janela ainda não é persistida.

### Capacidades sem variáveis · 06.6.3

Regressões automatizadas, sem hardware. As 154 regressões do shell e as 59 do núcleo passam (15 de bancada e sondagem ignoradas), sem alterar asserções das Etapas 05.1, 06, 06.6.1 e 06.6.2.

| Critério                                                                                                                           | Regressão                                                                                     |
| ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| Stable concede o perfil sem variável, aviso ou consentimento                                                                       | `capabilities::stable_grants_released_capabilities_without_variables`                         |
| Variáveis (inclusive de simulação e valores de desligamento) não ampliam nem reduzem a Stable; só os nomes são registrados         | `capabilities::variables_never_change_the_stable_grants`                                      |
| Dev mantém os opt-ins e modos `validation*`, com as dependências explícitas                                                        | `capabilities::development_keeps_the_opt_ins_and_their_dependencies`                          |
| Perfil fechado nas dependências; toda escrita exige o firmware validado                                                            | `capabilities::the_profile_is_closed_under_its_dependencies`                                  |
| Só o par `40372.43`/`39964.43` é validado                                                                                          | `capabilities::only_the_evidence_firmware_is_validated`                                       |
| Nada concedido antes da resolução do canal                                                                                         | `capabilities::nothing_is_granted_before_install`                                             |
| Ganhos, mute e, desde a REF-018, balanço dentro da Stable                                                                          | `audio_control::the_stable_profile_grants_every_released_control`                             |
| SET nativo recusado no worker com firmware diferente, ausente ou leitura do fone desatualizada                                     | `a50_read::firmware_lock_tests::stable_native_writes_need_the_validated_and_current_firmware` |
| Escrita volátil do EQ recusada sem o par validado, sem relatório modificador nem backup; Dev inalterado e sem consulta de firmware | `a50_memory::the_stable_lock_keeps_volatile_writes_to_the_validated_firmware`                 |
| Gravação persistente: confirmação, aceite, firmware relido, `pending`, quarentena e nenhuma retransmissão                          | Regressões existentes de `a50_memory::save_tests` e do frontend, sem alteração                |
| Solicitações obsoletas, perda de visibilidade, geração, trava, raiz e quarentena no momento do envio                               | Regressões existentes das Etapas 05.1, 06 e 06.6.2 (o worker reavalia antes de cada envio)    |

Simulação: na Stable, `ALLOY_SIMULATION_SCENARIO` e `ALLOY_ASTRO_DEMO` não são lidos para o inventário, e `simulate_eq_memory` é recusado pelo canal antes de qualquer outra verificação. No Dev, a simulação continua sem resolver a raiz compartilhada e sem obter travas.

#### Validação no WebKitGTK real

Builds release `npm run build:stable` e `npm run build:dev`, perfis XDG descartáveis, driver AT-SPI e `grim`. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0663-capacidades/`. Hyprland, WebKitGTK 2.54.3.

- **Stable, inventário passivo.** A50 e VATA conectados, hidraw `0600` de root sem ACL. Aberta com as nove variáveis do Dev definidas, inclusive opt-ins, `validation*`, demonstração e cenário: o `stderr` e o `diagnostic_log` registraram as nove como ignoradas, só pelo nome, e o inventário continuou real. Em **Controles**: volumes Game e Chat, sensibilidade e mute disponíveis sem opt-in; **Ativar medição** disponível sem iniciar captura; **Balanço Game/Chat** bloqueado com **A operação ainda aguarda validação.**; Retorno de voz e Noise Gate bloqueados com **Sem permissão para acessar o dispositivo.** No **Equalizador**, a memória aparece como não disponível, **Ler memória** fica disponível e **Gravar no headset** desabilitado. Nenhum controle físico foi acionado. Temas claro e escuro em 1440×900, 1024×768 e 800×600, sem sobreposição nem truncamento.
- **Dev, simulação.** `ALLOY_SIMULATION_SCENARIO=present`: dados de demonstração, distintivo `DEV`, balanço habilitado na demonstração e `XDG_STATE_HOME` vazio. Mesmas resoluções e temas.

#### Revalidação física · I7

A 06.6.3 muda a origem das concessões, não o transporte, os relatórios, os caminhos de escrita, as condições de firmware da gravação nem a coordenação. Continuam válidos os Gates A a I, 1 a 7 e o I6 quanto ao comportamento de cada operação. Por mudar o gate efetivo da Stable, foi executado o ensaio integrado **I7 · Stable sem variáveis**, com autorização específica do responsável: leituras, Sidetone e Volume Game voláteis, sem `SAVE_VALUES`, alteração da memória do EQ, firmware, ciclo de energia ou permissão permanente. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0663-i7/` (`evidence.sha256`).

Build `npm run build:stable` do commit `88faa06`, perfis XDG descartáveis, raiz e diretório de execução reais, nenhuma variável `ALLOY_*` no ambiente do processo (conferido em `/proc/<pid>/environ`). Sem configuradores externos abertos.

| Etapa                         | Resultado                                                                                                                                                                                                                                                                                              |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Identidade                    | `9886:002c` no barramento 1, porta 1-5, interface 06 em `hidraw6` (`0003:9886:002C`). Base `40372.43`, fone `39964.43`, modo PC, fone ligado fora da base, bateria 88% descarregando                                                                                                                   |
| ACL                           | Original `user::rw- group::--- other::---`, sem entradas de usuário. Temporária `user:<usuário local>:rw` só em `hidraw6` (`lxsudo setfacl -m`), removida com `setfacl -b` e conferida idêntica à original                                                                                             |
| Disponibilidade sem variáveis | Retorno de voz, Noise Gate e alertas habilitados (firmware validado), volumes e mute do microfone habilitados, balanço bloqueado com **A operação ainda aguarda validação.**                                                                                                                           |
| Valores originais             | Retorno de voz 0% sem diferença entre ativo e salvo, Noise Gate Casa, alertas 35%, Game e Chat 100% (`channelVolumes` 1,0), sensibilidade 68,7%, slot em uso 03                                                                                                                                        |
| Memória do EQ                 | **Ler memória**: dupla leitura concordante, slots 01 Sharp+, 02 REFERENCE+ e 03 Bass++ (em uso). Ativar, aplicar e renomear ficaram disponíveis e não foram acionados; **Gravar no headset** desabilitado                                                                                              |
| Medidor                       | **Ativar medição** abriu a captura `alloy-astro-level`, mostrada como **Microfone em uso pelo medidor**; ao sair da tela, nenhuma captura restou                                                                                                                                                       |
| Retorno de voz                | Pré-condição 0/0 confirmada. Um passo: 1% ativo, **Valor salvo · 0%** por releitura; um passo de volta: 0/0                                                                                                                                                                                            |
| Volume Game                   | Pré-condição 100% no Alloy e `channelVolumes` [1,0, 1,0]. Um passo: 99% no Alloy e `channelVolumes` [0,99, 0,99] (`softVolumes` 1,0, Chat intacto); um passo de volta: [1,0, 1,0]                                                                                                                      |
| Balanço                       | Controle desabilitado, foco e clique recusados, sem posição publicada; `channelVolumes` inalterado                                                                                                                                                                                                     |
| Reconexão                     | Sair para a Home fecha a sessão HID e voltar a reabre: Retorno de voz 0/0, Noise Gate Casa, alertas 35%, volumes 100%. Nada reaplicado                                                                                                                                                                 |
| Abertura                      | Nova instância Stable (perfil novo) depois das alterações: mesmos valores originais, `channelVolumes` 1,0 em Game e Chat                                                                                                                                                                               |
| Sem ACL                       | Com a ACL removida e a sessão reaberta: estado transitório **A identidade da conexão ainda não foi confirmada.** e, em seguida, **Sem permissão para acessar o dispositivo.**; memória não disponível; nenhuma reaplicação                                                                             |
| Registros de segurança        | `astro-usb-blocked` e `astro-eq-recovery` vazios antes e depois: nenhuma quarentena, `pending` ou backup. Marcador reescrito a cada abertura com `result: ok` e nenhum conflito. Trava do dispositivo e arquivo informativo da dona criados em `/run/user/<UID>/alloy-engine/`, mantidos como previsto |

Observação: `pactl` continuou exibindo 100% durante o 99% do Alloy, porque mostra o volume do sink e não o `channelVolumes` do nó escrito; a confirmação usou `pw-dump` e a releitura do Alloy. Sem `strace` e com `ptrace_scope=1`, a ausência de escritas automáticas foi verificada pela comparação dos estados nativo, da memória e do PipeWire, não por captura de relatórios. A raiz compartilhada real existe desde a validação visual da Stable desta etapa, que a criou pela importação normal (sem registros); antes da etapa ela não existia.

**Limitações registradas no I7**, tratadas na revisão corretiva final abaixo: **Ler memória** disponível sem ACL, firmware das escritas voláteis do EQ reaproveitado da sessão de memória e firmware incompatível sem motivo próprio.

#### Revisão corretiva final

Partiu do commit `3ecb75a`, sem repetir a bancada: o I7 e suas evidências continuam válidos, porque a revisão não muda transporte, relatórios nem caminhos de escrita aprovados; só acrescenta GETs de firmware já validados (Gates A e B e gravação) antes da escrita volátil do EQ na Stable e fecha autorizações. As 162 regressões do shell (15 de bancada e sondagem ignoradas), as 60 do núcleo e as 40 do frontend passam, sem alterar asserções anteriores; o teste de segurança física do inventário passou a declarar o firmware validado na telemetria, porque o bloqueio agora falha fechado.

| Achado                                                                                                                                   | Situação                                 | Regressão                                                                                                                                                                                                                                                                                                                                                |
| ---------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| O firmware da memória sobrevivia a perda de comunicação, reabertura da sessão e troca do fone na mesma base (só era lido quando ausente) | Procedente, corrigido                    | `a50_memory::a_lost_link_or_reopened_session_drops_the_firmware_but_keeps_the_backup`, `another_headset_on_the_same_base_is_refused_before_any_write`, `an_unreachable_headset_at_write_time_is_refused_without_a_report`, `a50_read::memory_lifecycle_tests::an_unreachable_headset_ends_the_authority_of_the_memory_reading`                           |
| Interface aceitava leitura desatualizada do fone para os controles nativos; o worker não                                                 | Procedente, corrigido (julgamento único) | `capabilities::the_interface_and_the_worker_share_one_firmware_judgment`, `inventory::physical_controls_follow_the_shared_safety_state`                                                                                                                                                                                                                  |
| Bloqueio de firmware desligado numa sessão criada antes da resolução do canal                                                            | Procedente, corrigido (falha fechado)    | `capabilities::only_a_resolved_development_process_lifts_the_firmware_lock`, `nothing_is_granted_before_install`                                                                                                                                                                                                                                         |
| Ausência de relatórios modificadores na abertura, reconexão e observação passiva provada só por igualdade de estados                     | Regressões acrescentadas                 | `telemetry::opening_reconnecting_and_observing_send_only_queries` (transporte falso no nível `ReportIo`, inspeção dos bytes de cada relatório e todos os gates de escrita abertos), `a50_memory::reading_and_passive_observation_never_send_a_modifying_report`, `a50_read::view_tests::without_an_explicit_operation_every_modifying_report_is_refused` |
| **Ler memória** habilitado com negação de acesso já conhecida                                                                            | Procedente, corrigido                    | `memory.test.mjs`: `Ler memória is disabled only for a denial already known`                                                                                                                                                                                                                                                                             |
| Firmware incompatível sem motivo específico                                                                                              | Procedente, corrigido                    | `memory.test.mjs`: `an unvalidated firmware has its own reason…`; `firmware_unvalidated` nas regressões acima                                                                                                                                                                                                                                            |
| Contornos por IPC, variáveis, solicitações obsoletas ou simulação                                                                        | Revisados, nenhum outro contorno         | Regressões existentes de `capabilities`, `delivery_tests`, `view_tests` e `simulate_eq_memory` ([revisão](RELEASE_POLICY.md#detalhes-da-implementação-0663))                                                                                                                                                                                             |

**Validação no WebKitGTK real.** Build `npm run build:stable` desta revisão, perfil XDG descartável, nenhuma variável `ALLOY_*`, A50 conectado com `hidraw6` na ACL original (sem acesso do usuário). No **Equalizador**, **Ler memória** e **Gravar no headset** desabilitados, slots **Não disponível** e **Acesso HID negado.** no painel, sem tentativa de leitura. Temas escuro e claro em 1440×900, 1024×768 e 800×600, com o painel rolado nas duas menores, sem sobreposição nem truncamento. `astro-usb-blocked` e `astro-eq-recovery` continuaram vazios. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0663-revisao/`. Os motivos de firmware incompatível não têm cenário físico nem de demonstração (o A50 da bancada tem o par validado e a etapa não cria cenários novos): ficam cobertos pelas regressões e pendentes de inspeção visual.

#### Encerramento: firmware nas escritas nativas

Retorno de voz, Noise Gate e alertas autorizavam a escrita pela telemetria em memória, que podia preceder um handle reaberto ou outro fone na mesma base dentro do intervalo de leitura. Na Stable, `firmware_at_write` relê o status e o par de firmware pelo mesmo handle, depois do `connect` e antes do primeiro GET/SET da operação. Fone inalcançável ou par diferente de `40372.43`/`39964.43` recusa a escrita sem nenhum relatório modificador. O Dev mantém a regra de opt-in, sem consultas extras. Regressão: `a50_read::firmware_lock_tests::a_native_write_reads_the_firmware_again_and_sends_only_queries_first`. Sem nova bancada: só GETs dos Gates A e B foram acrescentados, e o I7 continua válido.

### Dados entre versões e metadados · 06.6.4 e 06.6.5

Todos os ensaios usam diretórios temporários (`tempfile`) como perfis descartáveis. Nenhuma migração nova foi criada, e os perfis pessoais não foram abertos.

| Cenário                                                                                                                             | Teste (`persistence::tests`)                                                                                   |
| ----------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| Banco novo, sem cópia                                                                                                               | `a_new_database_needs_no_backup`                                                                               |
| Banco do schema anterior (3) copiado antes de migrar, nome `preferences-v3-<UTC>.sqlite3`, cópia no schema 3 e sem cópia ao reabrir | `a_previous_schema_is_copied_before_it_migrates`                                                               |
| Commit ainda no WAL presente na cópia                                                                                               | `the_backup_includes_commits_still_in_the_wal`                                                                 |
| Falha da cópia recusa a migração e deixa o banco byte a byte igual                                                                  | `a_failed_backup_refuses_the_migration`                                                                        |
| Banco de versão superior preservado, sem cópia                                                                                      | `keeps_a_newer_database_intact`                                                                                |
| Backup existente nunca sobrescrito                                                                                                  | `an_existing_backup_is_never_replaced`                                                                         |
| Retorno: cópia restaurada devolve o estado anterior e migra de novo com outra cópia                                                 | `restoring_a_backup_returns_the_previous_state`                                                                |
| Preferências e presets preservados ao reabrir                                                                                       | `preferences_and_presets_survive_reopening`, `eq_migration_upgrades_schema_three_without_touching_preferences` |
| Isolamento Stable e Dev                                                                                                             | `a_migration_touches_only_its_own_channel`                                                                     |
| Transação desfeita em falha de migração                                                                                             | `rolls_back_failed_initial_migration`                                                                          |
| Carimbo UTC                                                                                                                         | `the_backup_stamp_is_utc_and_sortable`                                                                         |
| Registro físico desconhecido recusa operações                                                                                       | `safety::tests` (`UnreadableRecord`), sem alteração                                                            |

Versionamento (`tests/version.test.mjs`): manifestos consistentes, cada manifesto divergente, versão ausente ou fora de SemVer, tag diferente da versão, tag sem seção no changelog, origem da tag e o texto de **Sobre** na Stable, no Dev, com canal desconhecido e sem commit.

**Validação no WebKitGTK real.** Build `npm run build:stable` do commit `767d894`, perfis XDG descartáveis, nenhuma variável `ALLOY_*`, sem operação física e com o A50 na ACL original. Em **Configurações › Sobre**, a linha _Versão do Alloy Engine_ mostra `0.1.0 · 767d894`, sem canal na Stable, nos dois temas e em 1440 × 900, 1024 × 768 e 800 × 600, sem truncamento nem sobreposição. Com um banco `user_version` 9 no perfil, **Configurações** mostra a mensagem de banco mais novo no bloco de erro existente, com **Tentar novamente**, em 1440 × 900 e 800 × 600; o banco ficou byte a byte igual (sha256) e nenhum `backups/` foi criado. Nesse estado o tema não pode ser trocado, porque a própria preferência é ilegível, e `GTK_THEME` não mudou o tema; a mensagem no tema claro fica sem captura, embora use o mesmo componente de erro. Logs vazios, `astro-usb-blocked` e `astro-eq-recovery` vazios. O texto do Dev (`· Dev`) e a falta de commit têm cobertura em `tests/version.test.mjs`. Evidências no arquivo privado do projeto, em `desenvolvimento/evidencias-0664-0665/`.

## Aceite da Release Stable · Etapa 06.6

Registro da 06.6.8, atualizado a cada checkpoint. Valores só de nomes, datas, tamanhos e hashes.

### Pendências resolvidas (11/12/2026)

- **I8 · `~/.local/share/alloy-stable/`.** Origem identificada por inspeção somente leitura: `XDG_DATA_HOME` alternativo usado em 07/12/2026 (três execuções às 11:11, 13:27 e 13:42, conforme o histórico do shell) para abrir manualmente um binário release copiado para `~/.local/opt/alloy-engine/`, antes de existir pacote. Contém `com.alloyengine.desktop/preferences.sqlite3` (13:44), cache WebKit, `gvfs-metadata` e `recently-used.xbel` (referência a `~/temp/alloy-settings.json`). Sem `astro-eq-recovery/` nem `astro-usb-blocked/`. Preservado intacto, não migrado, não importado.
- **I10.** Apresentação atual de versão e commit na linha existente de **Sobre** aprovada pelo responsável. Sem alteração de layout, controles ou Figma.
- **I4.** `autostart` é `ServiceStatus::NotImplemented`, o pacote não instala entrada XDG, `~/.config/autostart` não existe e `xdg-desktop-autostart.target` está inativo na sessão Hyprland (que usa `modules/autostart.lua` próprio). Limitação registrada, nenhum mecanismo novo.

### I9 · Inventário das fontes de registros de segurança

| Fonte                                                                                                                 | Conteúdo                                                                                                                                                                                                 |
| --------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Perfil Stable `~/.local/share/com.alloyengine.desktop/`                                                               | `astro-usb-blocked/` vazio (22:48 de 10/12). Sem `astro-eq-recovery/`                                                                                                                                    |
| Perfil Dev `~/.local/share/com.alloyengine.desktop.dev/`                                                              | Não existe                                                                                                                                                                                               |
| Backup D6 `~/.local/share/com.alloyengine.desktop.pre-v0.1.0/`                                                        | Ainda não criado                                                                                                                                                                                         |
| Raiz compartilhada `~/.local/state/alloy-engine/hardware/`                                                            | `astro-eq-recovery/` e `astro-usb-blocked/` vazios, `import-marker.json` com resultado `ok` e zero arquivos                                                                                              |
| `alloy-stable/`                                                                                                       | Sem registros (I8)                                                                                                                                                                                       |
| Evidências do ensaio de gravação `evidencias-06-gravacao.VZRtZI/real/data/com.alloyengine.desktop/astro-eq-recovery/` | **6 arquivos** `.json`, 9/12/2026: dois `version 1` (cópia do estado original) e quatro `version 2` `save_values` (dois `pending`, cada um com o `confirmed` correspondente), de duas sessões `live-…-1` |
| Demais `astro-*` em `evidencias-*`                                                                                    | Vazios, fixtures de teste ou de simulação                                                                                                                                                                |

Os hashes SHA-256 dos seis arquivos estão no arquivo privado do projeto, em `empacotamento/inventario-i9-sha256.txt`. A importação definitiva aguarda a confirmação da lista.

### Pacote definitivo e instalação (11/12/2026)

- **Origem.** Tag anotada `v0.1.0` no commit `52e2a155b87b465bc472623ab4735dd021f2a8fa`, clone limpo (`git status` vazio), `make-source.sh v0.1.0` (SHA256 da origem `da8f37c66701979b5ead3dfb7edb50a142aae90333822945b6dcf57ed9011a5e`).
- **Compilações.** Duas em chroot limpo (`makechrootpkg -c`), ambas com saída 0 e payload idêntico, incluindo o binário. Diferem `.PKGINFO`, `.BUILDINFO` e `.MTREE`, o que já era entendido (I7). Pacote da primeira: `alloy-engine-0.1.0-1-x86_64.pkg.tar.zst`, 4.053.023 bytes, SHA256 `6df195a06450b87c6464577fdf3bf821cbe6ec4c999faba66fc56d87728f77f2`. Artefatos candidatos anteriores preservados.
- **Verificações.** `namcap` do PKGBUILD sem avisos e do pacote com os três avisos já aceitos. `ldd` sem bibliotecas ausentes. A regra `70-alloy-engine.rules` do pacote é idêntica à da tag. `.desktop` validado, SVG idêntico à 03B, commit `52e2a15` no binário, nenhuma ocorrência de `/home/`, nome de usuário, caminhos privados ou credenciais. Os caminhos `/cargo/registry/...` do binário são remapeados.
- **Perfil.** Manifesto SHA-256 de 80 arquivos de `~/.local/share/com.alloyengine.desktop/` gerado antes da renomeação para `…pre-v0.1.0/` (`mv -nT`) e conferido no destino e novamente ao final. Perfil Dev, `alloy-stable/` e demais dados inalterados.
- **Registros de segurança.** Os 6 `.json` reais de `evidencias-06-gravacao.VZRtZI/real/data/com.alloyengine.desktop/astro-eq-recovery/` foram copiados (`install`, `700`/`600`, `sync`, `cmp` e hashes conferidos) para `…pre-v0.1.0/astro-eq-recovery/`. Na primeira abertura a Stable os importou para a raiz compartilhada pelo mecanismo existente: marcador `result: ok`, 0 conflitos, 6 arquivos, hashes e permissões `600` conferem. Os pares `8f40407f → b43dffc4` e `e494447d → c5b85add` (`confirmed` → `pending`, mesmo dispositivo) foram revalidados. Nenhum bloqueio de quarentena foi criado. Originais preservados.
- **Instalação.** `lxsudo /usr/bin/pacman -U` sem concorrência de gerenciador e sem `db.lck`. `pacman -Q` mostra `alloy-engine 0.1.0-1`, `pacman -Qkk` 51 arquivos e 0 alterados. Presentes `/usr/bin/alloy-engine`, `.desktop`, ícones 16 a 512 px e SVG e a regra udev. O hook do pacman recarregou a configuração do udev, sem `udevadm trigger`.

### Aceite no Arch Linux e Hyprland

Executado como usuário comum, sem escritas físicas, sem `SAVE_VALUES` e sem alteração de firmware.

| Critério                    | Resultado                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Reconhecimento pelo pacman  | Aprovado                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Abertura                    | `gtk-launch com.alloyengine.desktop.desktop` abre o aplicativo. Abertura pelo Rofi (`drun`) confirmada pelo responsável: nome "Alloy Engine" e ícone corretos, com o processo e a janela `com.alloyengine.desktop` ativos como usuário comum                                                                                                                                                                                                              |
| Classe e título da janela   | `com.alloyengine.desktop` e `Alloy Engine`; o Dev aparece como `com.alloyengine.desktop.dev` e `Alloy Engine Dev`                                                                                                                                                                                                                                                                                                                                         |
| Bandeja                     | O ícone `tray_icon_tray_app_alloy_engine` só existe com **Ao fechar › Minimizar para a bandeja** (padrão Encerrar, por projeto). Com a opção ligada, fechar a janela a ocultou com o processo vivo, o ícone ficou registrado e o launcher reabriu a mesma instância. Não foi clicado o menu da bandeja                                                                                                                                                    |
| Encerramento e reabertura   | Aprovados por `SIGTERM` e novo lançamento. A tela anterior foi restaurada                                                                                                                                                                                                                                                                                                                                                                                 |
| Versão e commit             | **Configurações › Sobre** mostra `0.1.0 · 52e2a15`                                                                                                                                                                                                                                                                                                                                                                                                        |
| Temas                       | Escuro (tema do sistema) e Claro verificados no WebKitGTK real na Home, em Configurações e nos Controles do ASTRO. O tema Claro persistiu após reabrir                                                                                                                                                                                                                                                                                                    |
| Preferências                | Tema, `closeAction` e `restoreView` foram gravados e relidos do SQLite. Os valores de teste foram restaurados ao padrão. Presets locais do EQ não foram exercitados (biblioteca vazia)                                                                                                                                                                                                                                                                    |
| Detecção e leitura do ASTRO | A Home mostra o ASTRO sem aviso de permissão, ao contrário do VATA (`Sem permissão de acesso`, esperado). **Firmware da base `40372.43`**, conexão, porta `1-5` e ID `9886:002c` lidos por HID sem ACL manual. Fone desligado: bateria, firmware do headset, Retorno de voz, Noise Gate e volume de alertas aparecem como indisponíveis nesta sessão                                                                                                      |
| Capacidades aprovadas       | Disponíveis na interface: Volume Game e Chat, microfone, silenciar e medidor. Nenhum controle foi acionado                                                                                                                                                                                                                                                                                                                                                |
| Capacidades experimentais   | O balanço Game/Chat aparece como **Experimental**, bloqueado, com o motivo exibido                                                                                                                                                                                                                                                                                                                                                                        |
| Regra udev                  | `hidraw6` (ASTRO) com tag `uaccess` e ACL do usuário, demais `hidraw` `root:root 600`. Após o responsável reconectar a base (`Device 006` → `007`, `hidraw …000D` → `…000E`), o `hidraw6` da interface 06 (`1-5:1.6`) voltou com `uaccess` e ACL do usuário, os outros seis `hidraw` seguiram `root:root 600` e `/etc/udev/rules.d/` está vazio: a regra do pacote em `/usr/lib/udev/rules.d/` concedeu o acesso, sem ACL manual. Nenhuma quarentena nova |
| Isolamento Stable e Dev     | O binário Dev (`XDG_DATA_HOME` descartável) rodou junto da Stable: classes, títulos, nomes D-Bus `…Instance` e bandejas distintos, banco da Stable com o mesmo hash, nenhum perfil Dev real criado                                                                                                                                                                                                                                                        |
| Segurança física            | 6 registros importados, 0 quarentenas, 0 registros novos, `diagnostic_log` vazio. Nenhuma reaplicação na abertura                                                                                                                                                                                                                                                                                                                                         |
| Autostart (I4)              | **Iniciar com o sistema** e **Iniciar minimizado** aparecem desabilitados, com a explicação "Autostart indisponível nesta sessão"                                                                                                                                                                                                                                                                                                                         |

**Aceite completo.** Reconexão da base e abertura pelo Rofi confirmadas em 11/12/2026. Os ensaios físicos de escrita não foram repetidos (RELEASE_POLICY §9, decisão).

## VATA PRO · Iluminação e Configurações (07.1/07.2)

Sem hardware: nenhum relatório HID, ACL, udev, captura de digitação ou escrita no teclado. Os dados vêm do núcleo Rust e a demonstração só existe com `source === "simulation"`.

**Automatizados.** `cargo test -p alloy-core` (catálogo, campos por modo, geometria com 107 teclas, moldura 864 × 258, Enter em L), `cargo test -p alloy-engine` (preferência individual do teclado usa a revisão existente e sobrevive à reabertura), `tests/vata.test.mjs` (catálogo, campos condicionais, desconhecidos, seleção, emissão, HSV/HEX, geometria, `effectiveKeyboard` e isolamento da simulação; a revisão corretiva abaixo substituiu o teste de brilho) e `tests/ipc-permissions.test.mjs` (novo comando alinhado entre `main.rs`, `build.rs` e a capability).

**WebKitGTK real.** Canal Dev compilado (`npm run build:dev`) com `ALLOY_SIMULATION_SCENARIO=present` e perfil XDG descartável, Hyprland, driver AT-SPI e `grim`. Tema escuro e claro em 1440 × 900, 1024 × 768 e 800 × 600 para Iluminação (Spectrum) e Configurações. Em 1440 × 900 também: catálogo aberto (abre para cima quando falta espaço, navegação por teclado), Sólido, editor de cor (HEX digitado e aplicado com Enter), Surmount com paleta, Customizável, direção contextual, toggle desligado e **Personalizar** na representação do teclado. As capturas estão no arquivo privado do projeto, em `desenvolvimento/evidencias-07-vata/`.

**Divergências e pendências.**

- O catálogo aberto não tem quadro no Figma; usa o padrão de listas contextuais do Design System.
- A ajuda contextual da prévia ("Sobre a prévia do teclado") junto à legenda "ABNT2 Full Size" foi pedida e não existe no Figma.
- Os ícones de Espalhar e Convergir (Lucide) não constam no protótipo; a imagem de Configurações é o desenho Alloy Core (REF-065); o nome vem do inventário (`Redragon VATA PRO K580RGB-PRO ABNT2` na simulação) e não o curto do protótipo.
- A prévia de efeitos sem modelo visual fica neutra e só descreve isso no rótulo acessível.
- O título recebe anel de foco após a navegação, o mesmo padrão já usado no ASTRO.
- Não verificado: estado indisponível com inventário real (sem VATA real nesta máquina; coberto por teste de unidade), toque e Stable.

### Revisão corretiva do PR #17

Partiu do HEAD `6092bab`, sem hardware e sem alterar o Figma ou a Stable.

**Automatizados** (`tests/vata.test.mjs`, `tests/preview.test.mjs`; 72 testes no total). A lógica de decisão da interface vive em funções puras de `model.ts` (`lightingView`, `toggleLighting`, `withBrightness`, `keyboardView`, `identificationRows`) e em `catalog-keys.ts`, e é exercida com os dados reais gerados do Rust, sem montar React:

- Spectrum com brilho 0 apaga a prévia, reconcilia o interruptor e o religar restaura o último brilho positivo; nos demais efeitos o zero não apaga (só o brilho com escrita `validated`), e não há curva de intensidade.
- Inventário real sem leitura (e dispositivo desconectado): interruptor `unknown`, emissão `unknown`, nenhum campo físico, controles bloqueados.
- A identificação não contém VID/PID nem revisão da bancada; ID e revisão USB constam como indisponíveis.
- A geometria desenhada é a que a legenda nomeia; um par ainda não suportado é preservado e declarado como limitado.
- Teclas da lista de efeitos (setas, Home, End, Enter, Espaço, Escape, Tab) e contrato de acessibilidade dos controles (nomes com valor, sem `aria-pressed` nem `aria-description`, descrição do HEX).
- Script de preview: perfil sempre `<cache>/alloy-engine-preview`, `--fresh` recusa diretório sem marcador ou link, `ALLOY_*` herdado descartado com cenário fixo, `--no-build` só com registro do mesmo estado.

Verificações obrigatórias: `cargo fmt`, `cargo clippy -D warnings`, `cargo test --locked --workspace`, `contracts:check`, `npm test`, `lint`, `typecheck` e `format:check`, sem falhas.

**WebKitGTK real** (canal Dev compilado, perfil XDG descartável, Hyprland, driver AT-SPI e `grim`; tema escuro e claro em 1440 × 900, 1024 × 768 e 800 × 600):

- Spectrum com brilho 0 (prévia apagada, interruptor desligado, sliders ativos), restauração pelo interruptor (brilho 5, prévia acesa) e desligamento (controles bloqueados).
- Catálogo por teclado: setas abrem e navegam; Tab leva ao Brilho, Shift+Tab ao interruptor, Escape e Enter devolvem o foco ao seletor, cujo nome acessível inclui o efeito (`Efeito Sólido`); o campo de cor expõe `Cor das teclas #1F8EFF`.
- HEX: valor incompleto sem alerta, alerta único ao sair do campo, correção, Enter aplica e fecha.
- Configurações: identificação (ID e revisão USB indisponíveis), **Personalizar** e seletores do par.
- Estado indisponível: cenário `unavailable` com **Exibir desconectados** (VATA desconectado, mesma ramificação sem leitura). Prévia "Estado desconhecido", sem interruptor e sem campos físicos.

As capturas ficam no arquivo privado do projeto, em `desenvolvimento/evidencias-07-vata/evid-correcao/`.

**Não verificado.** Inventário `system` com um VATA real conectado (não há VATA nesta máquina; coberto pela função pura e pelo caso desconectado), toque, e `npm run preview` completo com compilação (o binário foi gerado por `build:dev`; só a recusa de `--no-build` sem registro foi exercitada).

## VATA PRO · Identidade e leitura (07.3/07.4)

Partiu da `main` com o PR #17 integrado (`733262d`). Nenhum relatório HID foi enviado, nenhum hidraw do VATA foi aberto e nenhuma permissão, ACL ou regra udev foi alterada. A arquitetura está em [REDRAGON_VATA_PRO.md](REDRAGON_VATA_PRO.md#identidade-acesso-e-leitura-073-e-074).

**Inspeção passiva autorizada.** Unidade em `3-4`: `0c45:5004`, `bcdDevice 0105`, `SONiX` / `USB DEVICE`, sem número de série. Interface `1.0` `03/01/01` → `hidraw0` e interface `1.1` `03/01/02` → `hidraw1`, ambas com `usbhid`. Descritor da interface 01 com 113 bytes e SHA-256 `ea2e204f…843b0762`, igual ao documentado. Coleções de topo: teclado NKRO (report 1), system control (2), consumer (3) e fabricante `ff1c:0092` (4, entrada e saída de 63 bytes). Os dois nós são `root:root 0600`, sem ACL. O udev marca `TAGS=:seat:`, sem `uaccess`. `ID_PATH` do dispositivo USB: `pci-0000:0b:00.3-usb-0:4`.

**Automatizados.**

- `alloy-core` (`vata::identity`, `vata::protocol`, `vata::reading`): veredito compatível com o descritor real e incompatível com revisão, interface, fingerprint ou coleção divergentes; nó ausente, nó duplicado e descritor malformado inconclusivos; desconexão, acesso indisponível e unidades indistinguíveis. Vetores exatos de `03` e `05` nos três slots, somente esses comandos codificáveis. Respostas truncadas, report errado, eco divergente e status `fe`/`ff` recusados. Slot ativo fora de 0–2, efeito desconhecido, níveis acima de 25 e direção sem par preservados em bruto. Timeout e desconexão no meio da sequência não produzem leitura parcial.
- `alloy-engine`: identidade e leitura por unidade (`inventory::vata`), snapshots obsoletos após reconexão ou troca do nó, falhas e recusas, origem `bench_fixture` rotulada, transporte falso que só responde a leituras, abertura de caminho inválido recusada, leitura sem segurança física recusada sem abrir o nó e unidade travada pela Stable recusada no Dev como **em uso** antes da abertura. A leitura é opt-in só do Dev.
- `tests/vata-read.test.mjs`: valores somente leitura e prévia a partir do snapshot, estado aceso só quando determinável, cor só no Sólido lida, fora do domínio e desconhecidos sem valores inventados, mensagem e **Ler novamente** por estado, linhas de identificação observadas e separação entre demonstração e estado físico. O cliente IPC usa somente `watch_vata`, `unwatch_vata` e `refresh_vata`, sem bytes HID.

Verificações obrigatórias sem falhas: `cargo fmt`, `cargo clippy -D warnings`, `cargo test --locked --workspace` (89 + 184), `contracts:check`, `npm test` (81), `lint`, `typecheck` e `format:check`.

**WebKitGTK real.** Canal Dev compilado, inventário real com o VATA conectado, perfil XDG descartável, Hyprland, driver AT-SPI e `grim`. Temas escuro e claro em 1440 × 900, 1024 × 768 e 800 × 600:

- Leitura desativada (sem variável): Iluminação sem valores, com "Leitura da iluminação não habilitada nesta versão." e estado desconhecido. Configurações com ID USB `0c45:5004`, Revisão USB `1.05`, Porta USB `pci-0000:0b:00.3-usb-0:4` e o resumo da verificação.
- `ALLOY_VATA_READ=bench-fixture`: Spectrum, brilho 5 e velocidade 3 somente leitura, interruptor e seletor desabilitados, aviso de leitura simulada, **Ler novamente** relendo e notas de somente leitura e de prévia calculada. Nenhum descritor hidraw aberto no processo.
- Correção aplicada durante a validação: **Ler novamente** passou a usar o botão secundário existente do ASTRO.

As capturas ficam no arquivo privado do projeto, em `desenvolvimento/evidencias-0734-vata/`.

**Ensaio de leitura real · autorizado em 11/12/2026.** Canal Dev com `ALLOY_VATA_READ=read-only`, perfil descartável e inventário real. Registros no arquivo privado do projeto, em `desenvolvimento/evidencias-0734-vata/fisico/` e capturas em `real/`.

1. Permissões originais registradas: `hidraw0` e `hidraw1` `crw------- root:root`, sem ACL.
2. Um único comando elevado (`lxsudo /usr/bin/sh -c …`, com a conferência embutida no próprio texto do comando; o `check.sh` editável só rodou como usuário comum) conferiu pelo sysfs que `/dev/hidraw1` era a interface `3-4:1.1` do `0c45:5004` revisão `0105`, com o mesmo número de nó, e só então aplicou `setfacl -m u:usuario:rw`. A senha foi digitada antes da existência da ACL. A conferência foi repetida logo depois: entrada `user:usuario:rw-` apenas no `hidraw1`.
3. Leitura: **Sólido (6), brilho 0, cor `#FFFFFF`**, estado de iluminação desconhecido (brilho 0 no Sólido sem equivalência validada), controles somente leitura. Difere do último estado da bancada anterior (Spectrum, brilho 5), o que indica ajuste pelo próprio teclado desde então. O responsável confirmou o teclado apagado, coerente com brilho 0. Essa confirmação cobre só o brilho: com o teclado apagado, efeito (Sólido) e cor (`#FFFFFF`) não são visíveis e vêm apenas da leitura. A observação não altera a regra da interface: aceso/apagado no Sólido continua desconhecido até a validação da escrita de brilho nesse efeito (07.5). Somente `03` e `05` × 3 por leitura, repetidos a cada foco da janela durante as capturas. Nenhum processo mantinha o nó aberto entre leituras.
4. Interface capturada nos dois temas em 1440 × 900, 1024 × 768 e 800 × 600.
5. Revogação por reconexão do cabo (sem `setfacl` e sem digitar senha com a ACL ativa): o nó voltou `crw------- root:root` sem ACL, permissões idênticas às originais, acesso negado ao usuário. O app descartou a leitura anterior, voltou à Home pela nova geração e, ao reabrir Iluminação, mostrou **acesso indisponível** sem valores.
6. App encerrado.

**Ressalvas da revisão.**

- Exceção registrada: o `sh -c` sob `lxsudo` é uma shell root, que o AGENTS.md evita sem pedido explícito. Foi aprovado por comando para conferir o nó e aplicar a ACL na mesma operação, sem janela entre os dois passos. Nas próximas bancadas, preferir comandos elevados diretos ou registrar a exceção antes.
- No tema escuro, a amostra `#FFFFFF` aparece cinza pela opacidade de controle desativado (`.vata-grid[data-locked="true"]`); no claro, aparece branca. Ajuste de design pendente de decisão.
- **Ler novamente** não aparece com a leitura real confirmada; a releitura nesse estado vem do foco da janela. O texto foi ajustado; exibir o botão depende do Figma.
- Sugestão para a 07.5: em nova janela autorizada com ACL temporária, mudar o brilho pela tecla Fn do próprio teclado e reler, com efeito e cor visíveis e sem nenhuma escrita do Alloy. Nenhuma regra udev instalada, nenhum comando modificador enviado, nenhuma digitação capturada ou registrada. O teclado continuou operando (a sessão seguiu sendo usada com ele).

## VATA PRO · Escritas e acesso definitivo (07.5)

Partiu da `main` com o PR #19 integrado (`d05fadd`). Nenhum relatório HID foi enviado ao teclado, nenhum hidraw do VATA foi aberto, e nenhuma permissão, ACL, grupo ou regra udev foi alterada. O auxiliar não foi instalado. A arquitetura está em [REDRAGON_VATA_PRO.md](REDRAGON_VATA_PRO.md#escritas-e-auxiliar-075).

**Automatizados (transporte falso).**

- `alloy-core` (`vata::writing`, `vata::link`, `vata::wire`, `vata::control`, `vata::fixture`): vetores exatos de `01`, `06` e `02` documentados, inclusive a cor em dois `06` (flag `0` e tripla); planos só nos domínios com evidência; só os bytes planejados mudam e os outros 125 bytes dos três registros são preservados; estado divergente do digest ou ilegível não envia nada; timeout, status de erro, eco inválido, desconexão, comando ignorado e registro sobrescrito durante a transação terminam como não confirmados, sem nova tentativa; `02` sempre depois de um `01` aceito; pausa de 10 ms; relatórios de digitação (report diferente de `04`) zerados e descartados; só `01/02/03/05/06` permitidos; resposta JSON do auxiliar com versão, tamanhos e digest validados; interruptor do Spectrum com restauração do último brilho positivo, recusa sem referência e não generalização a outros efeitos.
- `alloy-hid-helper`: gramática estrita (números canônicos, digest minúsculo, token restrito), sessão local ativa pelo `logind`, armazenamento com dono, grupo, modo, `nlink` e trava verificados, histórico malformado ou no futuro recusado, limites por intervalo, minuto e hora, diário limitado e só ASCII imprimível, descoberta por sysfs falso com unidade ausente, ambígua e incompatível. Invocação direta do binário real sem `setgid`: toda chamada (leitura, escrita, argumentos inválidos, sem argumentos), também com `RLIMIT_CPU` hostil e descritor 0 fechado, termina com `{"version":1,"result":"refused","reason":"environment"}`, código 1 e `stderr` vazio, antes de qualquer acesso.
- `alloy-engine`: capacidade de escrita só no Dev, com `helper` ou `bench-fixture` e `ALLOY_VATA_WRITE=enabled` exato, nunca com `read-only`; intenção recusada com revisão, geração ou conexão obsoletas, valor fora do domínio ou outra intenção pendente; sem leituras durante a transação; recusa por estado alterado relê sem reescrever; não confirmado coloca a conexão em quarentena até a reconexão, que só lê; referência do interruptor sobrevive à reconexão da mesma unidade; transação durável com registros `pending` e desfecho em `vata-recovery/`, bloqueio removido só após confirmação ou recusa e mantido após falha, interrupção ou confirmação de outra unidade; nada executa sem segurança física, token da unidade ou com a trava da Stable; auxiliar fora do caminho fixo, sem `setgid` ou sob diretório gravável recusado; execução com ambiente vazio, prazo e saída malformada recusada; token conferido com a porta USB observada.
- `tests/vata-write.test.mjs` e `tests/vata-read.test.mjs`: controles liberados por efeito, arraste preso aos níveis no sentido do gesto, rascunho/pendente/confirmado/recusado/não confirmado, mensagens de auxiliar ausente e quarentena, intenções só ao fim do gesto ou no **Aplicar**, direção e paleta sem escrita, IPC só com `apply_vata` semântico além das leituras, sem bytes HID.

Verificações obrigatórias sem falhas: `cargo fmt`, `cargo clippy -D warnings`, `cargo test --locked --workspace` (107 + 199 + 15), `contracts:check`, `npm test` (87), `lint`, `typecheck` e `format:check`. Regra udev conferida com `udevadm verify` (a única recusa é o grupo ainda inexistente; com um grupo existente, passa).

**WebKitGTK real.** Canal Dev compilado, inventário real com o VATA conectado, perfil XDG descartável, Hyprland, driver AT-SPI preso ao PID do Dev e `grim`. Capturas no arquivo privado do projeto, em `desenvolvimento/evidencias-075-vata/`.

- `ALLOY_VATA_READ=bench-fixture ALLOY_VATA_WRITE=enabled` (simulação rotulada): brilho 5 → 4 pela seta do teclado com confirmação simulada; interruptor desligou (prévia **Apagada**, efeito, brilho e velocidade desabilitados com a referência 5) e religou em 5; catálogo só com Spectrum, Sólido, Corrida das Sombras e Customizável; troca para Sólido com brilho somente leitura e cor editável; cor `#0000FF` aplicada só no **Aplicar**. Dois temas em 1440 × 900, 1024 × 768 e 800 × 600. Nenhum descritor hidraw aberto no processo.
- `ALLOY_VATA_READ=helper ALLOY_VATA_WRITE=enabled` sem o auxiliar instalado: falha fechada com "O auxiliar de acesso ao teclado não está instalado.", sem valores, seletor indisponível e nenhum hidraw aberto. Dois temas nas três resoluções.
- Correção aplicada durante a validação: a nota de níveis liberados passou a ficar no mesmo campo do slider.
- Ocorrência: antes de restringir o driver ao PID, três comandos de navegação (voltar à Home e abrir o VATA) atingiram a Stable v0.1.0 aberta pelo usuário. Só navegação, sem gravação nem operação física.

### Gate 6 breve na porta nova (12/12/2026)

Autorizado pelo responsável depois da troca de porta: um gate curto só com o essencial, mais o auxiliar corrigido.

**Preparação.**

- Auxiliar reinstalado com o bloqueio próprio da conexão (`lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install …`). SHA-256 `df0ab0eb…`, `-rwxr-sr-x root:alloy-hid`.
- Porta `1-4` (chipset A320), token `b1d11:1-4:243:1`. `hidraw0` `root:root 0600`, `hidraw1` `root:alloy-hid 0660`, e o usuário fora do grupo.
- Partida diferente do gate 6: Rainbow (11), brilho 5, velocidade 3, direção `00`, cor `00FF00`, digest `77ec98a5`. A mudança veio das teclas do próprio teclado durante a troca de porta e alterou também bytes que o Alloy nunca escreve (`+3`, `+8` e `+19..21`). Leitura idêntica antes e depois da instalação.

**Roteiro.** Dev no perfil `gate6`, com notificação 8 s antes de cada alteração. Cada passo foi conferido pela leitura direta do auxiliar: só os bytes planejados mudaram no registro 0, e os registros 1 e 2 e o bloco `03` ficaram iguais.

- Sólido verde e depois branco no brilho 5.
- Descida rápida até o brilho 1, com 20 s de branco no brilho 1 e 20 s no brilho 5.
- No brilho 5: vermelho, verde, azul, amarelo, ciano, magenta e laranja `#FF8000`, depois o verde inicial.
- Spectrum com velocidade 3 → 4 → 3, 25 s cada.
- Interruptor: desligou (seletor bloqueado) e religou no brilho 5.

**Resultado.** 30 intenções, todas `confirmed`, nenhuma sem desfecho. Vinte foram do roteiro. Dez foram feitas pelo responsável na interface durante o Spectrum:

- velocidade 3/4 duas vezes;
- interruptor duas vezes;
- Corrida das Sombras (12) e volta ao Spectrum.

O estado final (Spectrum, brilho 5, velocidade 3) difere da partida só no byte do efeito, porque a seleção do Rainbow não está liberada no Alloy. O efeito pode voltar ao Rainbow pela tecla do teclado. Evidências em `fisico/gate6r-*` e capturas em `gate6r/`.

**Relato visual do responsável:**

- Todas as cores corretas, inclusive o branco, as misturas e o laranja. Isso confirma, com escrita do Alloy, a causa identificada na troca de porta.
- Interruptor correto.
- **Brilho:** de 1 a 3 a mudança é visível; de 3 a 5 parece igual. Isso é coerente com a tabela do firmware 0105 (`[0, 32, 64, 128, 190, 255]`). Cada passo de 1 a 3 dobra o nível (×2), enquanto 3 → 4 multiplica por 1,48 e 4 → 5 por 1,34, diferenças menores para a percepção. Os bytes foram confirmados pela releitura, então não há defeito de escrita.
- **Velocidade:** 3 e 4 continuam indistinguíveis. Cada mudança faz os LEDs piscarem por cerca de meio segundo, sinal de que o firmware reinicia o efeito com o registro novo, mas o ritmo não muda de forma perceptível. A confirmação visual exige comparar valores mais distantes, fora do domínio `{3, 4}`, o que depende de evidência e autorização próprias.

### Velocidade 0–5 do Spectrum

**Base.** Firmware 0105: o ciclo avança a cada `40 × (byte + 1)` tiques; byte maior é mais lento, e de 6 em diante o contador de 8 bits nunca atinge o limite e o ciclo congela. O núcleo libera os bytes 0–5 e a tela mostra o nível invertido (`5 − byte`), com a direita mais rápida, por decisão do responsável.

**Cobertura automática.** Conversão de ida e volta, leitura dos bytes 0–5 como níveis 5–0 e dos bytes 6+ em bruto, contrato publicando 0–5, intenções convertidas antes do plano, recusa de níveis sem byte e alcançabilidade do estado original com os seis níveis.

**Bancada curta · autorizada e executada em 12/12/2026.**

- Auxiliar do Dev reinstalado com o domínio novo (`51962293…`, `-rwxr-sr-x root:alloy-hid`, `lxsudo`, código 0); regra udev e permissões dos nós inalteradas.
- Partida (leitura direta pelo auxiliar): unidade `b1d14:1-4:243:1`, Spectrum, brilho 5, byte de velocidade 3 (nível 2 na tela), cor `00FF00`, digest `d0f1c943`.
- Roteiro com notificação 8 s antes de cada mudança, gesto pelo slider (End, Home, →, →) e releitura direta exigindo só `+2` alterado e a tela mostrando o nível: referência no nível 2 (15 s), **nível 5 / byte 0** (20 s, `f50b4a63`), **nível 0 / byte 5** (25 s, `74d3964c`), nível 1 / byte 4 e volta ao nível 2 / byte 3.
- Quatro intenções, cada uma `pending` → `confirmed` em `vata-recovery/`, com o nível pedido convertido no byte esperado (5 → 0, 0 → 5, 1 → 4, 2 → 3). Nenhuma escrita sem desfecho.
- Estado final idêntico à partida byte a byte (`d0f1c943`; os três registros e o bloco `03` iguais). App fechado. Evidências em `fisico/gate7v-*` e `gate7v/`.

**Relato visual do responsável (12/12/2026).** A diferença de velocidade passou a ser perceptível. Com isso, a velocidade 0–5 do Spectrum passa a ser validada, encerrando a pendência de confirmação visual.

### Bloqueio da conexão no próprio auxiliar (07.5, revisão de segurança)

**Achado do responsável.** A quarentena após uma escrita não confirmada existia só no aplicativo, nos registros `vata-recovery/` do usuário. O auxiliar gravava a intenção e o desfecho no diário, mas não os consultava. Executado diretamente, ele aceitaria outra escrita depois de um desfecho não confirmado ou de uma invocação interrompida no meio da transação.

**Correção.**

- O auxiliar grava a conexão USB em `/run/alloy-hid/vata.state`, sob a mesma trava, **antes** de registrar a intenção e de enviar qualquer relatório. O arquivo é `root:alloy-hid 0660`, e o usuário não o altera.
- O bloqueio só sai num desfecho confirmado ou recusado (a recusa do núcleo acontece antes do primeiro envio).
- Ficam bloqueados: desfecho não confirmado, invocação interrompida, falha ao gravar a liberação e qualquer outra falha.
- Enquanto a conexão está bloqueada, `vata apply` é recusado com `quarantined` sem abrir a transação, e a recusa vai para o diário. A leitura continua permitida.
- O bloqueio sai ao reconectar, porque o endereço USB muda, ou no boot, porque `/run` é apagado. É a mesma regra da quarentena do aplicativo, sem caminho de liberação manual.
- O aplicativo agora entra em quarentena quando o auxiliar recusa com `quarantined`, mesmo que o bloqueio venha de outra invocação.
- Formato: no máximo uma linha `q <conexão>`, com os mesmos caracteres do token da gramática. Duplicada ou inválida, o arquivo é tratado como corrompido e tudo é recusado. Um auxiliar antigo que leia o formato novo também recusa.

**Testes de regressão (transporte falso, sem hardware):**

- Escritas confirmadas e recusadas liberam a conexão, e o bloqueio já está no disco quando o primeiro relatório sai.
- Um desfecho não confirmado bloqueia a invocação direta seguinte sem nenhum relatório modificador, e outro token não herda o bloqueio.
- Uma invocação interrompida no meio mantém o bloqueio, com intenção e sem resultado no diário.
- O formato do estado aceita só uma linha válida.
- O aplicativo reflete a recusa do auxiliar como quarentena.

O auxiliar corrigido foi instalado no Dev e usado no gate 6 breve, sem desfecho não confirmado. O caminho de bloqueio só tem cobertura nos testes, porque provocar uma falha real de escrita não foi autorizado.

**Revisão antes da integração (12/12/2026).** Dois defeitos confirmados e corrigidos:

- **Liberação sem desfecho registrado.** O registro do desfecho no diário ignorava falhas (`let _`), e a liberação vinha logo depois. Uma falha ao gravar o desfecho liberava a quarentena sem deixar prova do fim da transação. Agora o bloqueio só sai se o desfecho for registrado; sem registro, a conexão continua bloqueada, mesmo com a escrita confirmada.
- **Reenumeração do hidraw.** O bloqueio usava o token completo, `b<bus>d<dev>:<porta>:<major>:<minor>`. Uma reenumeração do hidraw sem desconexão física (driver religado ou nova sondagem do `usbhid`) pode dar outro minor ao nó, e então o bloqueio deixava de corresponder. A chave agora é a conexão USB, `b<bus>d<dev>:<porta>`, que só muda na reconexão física. Um bloqueio no formato anterior continua valendo para a mesma conexão. O aplicativo já usava a identidade do dispositivo USB (`bus:endereço:inode do sysfs`), que não depende do hidraw.

Testes de regressão novos (offline): o diário passa do limite entre o envio e o desfecho, a escrita é confirmada, a conexão continua bloqueada e a invocação seguinte é recusada sem relatório modificador; nós hidraw recriados com outros minors mantêm a mesma conexão, e um endereço novo a muda; um bloqueio no formato anterior cobre a própria conexão e nenhuma outra. O teste do desfecho falha com o código anterior. Sem novos gates físicos; o auxiliar instalado no Dev (`51962293…`) é anterior a esta correção.

### Plano de bancada a autorizar (07.5)

Cada passo exige autorização específica. Antes de tudo: Stable sem tela do VATA aberta, nenhum outro programa RGB, perfil XDG descartável, estado original lido e registrado. Parar em perda de identidade, recusa inesperada, desfecho não confirmado ou divergência visual.

1. **Instalação.** `cargo build --release --locked -p alloy-hid-helper` como usuário; `lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install target/release/alloy-hid-helper` (exceção de shell root registrada aqui; alternativa: os mesmos comandos elevados um a um); conferir com `status` binário `-rwxr-sr-x root:alloy-hid`, grupo sem membros, `/run/alloy-hid` e arquivos. Reaplicar a regra só ao nó da interface 01, por `lxsudo /usr/bin/udevadm trigger --action=change /sys/class/hidraw/hidrawN` após conferir o nó no sysfs, ou por reconexão do cabo, se autorizada. Conferir `crw-rw---- root:alloy-hid` sem ACL no hidraw da interface 01 e permissões inalteradas na interface 00 e no ASTRO.
2. **Isolamento e leitura.** Usuário comum sem acesso direto ao nó (`open` negado). Invocar `alloy-hid-helper vata read` diretamente: leitura válida, sem descritor nem relatórios na saída; segunda invocação imediata limitada pelo intervalo. Sem sessão ativa (por exemplo via `ssh` local, se disponível) a recusa é `no_session`. Dev com `ALLOY_VATA_READ=helper`: mesmos valores do estado original.
3. **Gate 1 · seleção de efeito.** A partir do estado original, selecionar um efeito liberado diferente e confirmar visualmente; restaurar o efeito original pela mesma interface, se liberado, e conferir os três registros iguais aos originais (exceto se o original não for selecionável: nesse caso, partir de Spectrum lido e voltar a ele).
4. **Gate 2 · brilho.** Spectrum: 5 → 4 → 5 com releitura e confirmação visual.
5. **Gate 3 · velocidade.** Spectrum: 3 → 4 → 3.
6. **Gate 4 · cor do Sólido.** Sólido com flag `0`: cor original → azul → cor original.
7. **Gate 5 · interruptor.** Spectrum: desligar (brilho 0, LEDs apagados) e religar no último brilho positivo, com os demais campos preservados.
8. **Encerramento.** Estado original restaurado e conferido; diário do auxiliar e registros `vata-recovery` revisados; decidir manter ou remover a instalação (`lxsudo /usr/bin/bash scripts/vata-helper-dev.sh uninstall`, depois reaplicar ao nó ou reconectar para voltar a `root:root 0600`). Nenhum ciclo de energia sem autorização.

**Passos 1 e 2 · autorizados e executados em 12/12/2026.** Escritas não autorizadas.

- Estado original: `hidraw0` (interface 00) e `hidraw1` (interface 01, `3-4:1.1`, descritor `ea2e204f…`) `crw------- root:root` sem ACL; `hidraw8` (ASTRO, interface 06) com ACL `user:usuario:rw-`. Alterações mostradas e confirmadas antes do comando elevado.
- `lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install target/release/alloy-hid-helper` (commit `cfec068`, SHA-256 `8e1b2ef9…b6a23c`, igual ao instalado): grupo `alloy-hid` GID 958 sem membros, `/usr/local/lib/alloy-engine/alloy-hid-helper` `-rwxr-sr-x root:alloy-hid`, `/run/alloy-hid` `0770` e arquivos `0660 root:alloy-hid`, regra em `/etc/udev/rules.d/`. Código 0.
- Identidade do `hidraw1` reconferida pelo sysfs e `lxsudo /usr/bin/udevadm trigger --action=change /sys/class/hidraw/hidraw1`. Resultado: `hidraw1` `crw-rw---- root:alloy-hid`, ACL só `group::rw-`; `hidraw0` e `hidraw8` idênticos ao original.
- Isolamento: usuário comum fora do grupo; abertura de `hidraw0` e `hidraw1` para leitura e escrita recusada (`Permission denied`), sem leitura de dados; diário e estado do auxiliar ilegíveis para o usuário.
- Leitura única pelo auxiliar (`env -i … vata read`, só `03` e `05`): código 0, `stderr` vazio, saída com versão, resultado, unidade `b3d7:3-4:243:1`, digest e registros brutos, sem descritor nem relatórios de digitação. Slot 0: **Sólido (6), brilho 0, velocidade 3, cor `#FFFFFF`, flag 0**, igual à leitura da 07.4. Nenhum processo do auxiliar ficou ativo. Evidências em `evidencias-075-vata/fisico/`.
  **Gate 1 · seleção de efeito · autorizado e executado em 12/12/2026.** Demais gates não autorizados.

- Antes: leitura direta pelo auxiliar igual à verificação (digest `bc5b1ffc…`): slot 0, Sólido (6), brilho 0, velocidade 3, `#FFFFFF`, flag 0.
- Caminho completo: Dev com `ALLOY_VATA_READ=helper ALLOY_VATA_WRITE=enabled`, perfil descartável, driver AT-SPI preso ao PID. A tela leu Sólido, brilho 0, `#FFFFFF`. O catálogo ofereceu só Spectrum, Sólido, Corrida das Sombras e Customizável.
- Escrita 1: Sólido → Spectrum, uma intenção, "Alteração confirmada pela releitura do teclado.". Leitura direta: apenas o byte `+0` do registro 0 mudou (6 → 4); registros 1 e 2 e bloco `03` iguais. Com brilho 0, a prévia mostrou **Apagada** e o interruptor ficou indisponível (sem brilho positivo de referência), como especificado. Sem confirmação visual possível: o teclado permaneceu apagado.
- Escrita 2 (restauração): Spectrum → Sólido, confirmada. Leitura direta: três registros e bloco `03` idênticos ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: dois pares `pending` → `confirmed` (canal `development`, token USB `3:7:24:55096`); o bloqueio da conexão do VATA foi removido após cada confirmação. O único bloqueio existente é anterior, do ASTRO (`1-4-24-49990`, 11/12), sem relação com o ensaio.
- Diário do auxiliar (leitura elevada só de `cat`): leituras e, para cada escrita, `phase=intent` antes do envio e `phase=result confirmed`, encadeando os digests `bc5b1ffc → d0e46048 → bc5b1ffc`; só UID, operação e digests, sem dados de teclas. Estado de frequência com 4 leituras e 2 escritas na janela.
- Evidências em `evidencias-075-vata/fisico/gate1-*` e capturas em `gate1/`.

**Gate 2 · brilho · autorizado e executado em 12/12/2026.** Demais gates não autorizados.

- Antes: leitura direta igual ao original do gate 1 (digest `bc5b1ffc…`, Sólido, brilho 0). Mesmo caminho completo (Dev, auxiliar, perfil descartável, driver preso ao PID), com leitura direta pelo auxiliar após cada passo.
- Preparação: Sólido → Spectrum confirmado (só `+0`: 6 → 4).
- Ensaio pelo slider (teclas End, ←, →, Home; o controle só para em níveis liberados e envia uma intenção por gesto): brilho 0 → 5 → 4 → 5 → 0, cada passo com "Alteração confirmada pela releitura do teclado." e leitura direta com só `+1` alterado além do efeito; registros 1 e 2 e bloco `03` sempre iguais. Prévia **Ligada** com brilho positivo e **Apagada** em 0.
- Restauração: com o Spectrum apagado e a referência de brilho na memória, a tela desabilitou o seletor de efeito (regra do estado desligado). O app foi reaberto (a referência é só em memória), releu Spectrum/brilho 0 com o seletor disponível e restaurou Sólido, confirmado. Leitura final idêntica ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: seis pares `pending` → `confirmed` (efeito 4, brilho 5, 4, 5, 0, efeito 6); nenhum bloqueio do VATA restante.
- Diário do auxiliar: intenção antes de cada envio e resultado `confirmed`, digests `bc5b1ffc → d0e46048 → 7b2ec83f → 8f392abe → 7b2ec83f → d0e46048 → bc5b1ffc`; sem dados de teclas.
- Confirmação visual: o responsável confirmou que o teclado respondeu às alterações de brilho.
- Achado para decisão: depois de apagar pelo brilho, o efeito só pode ser trocado religando (gate 5) ou reabrindo o app, porque a desabilitação depende da referência em memória.

**Gate 3 · velocidade · autorizado e executado em 12/12/2026.**

- Antes: leitura direta igual ao original (digest `bc5b1ffc…`). Mesmo caminho completo, com leitura direta após cada passo.
- Preparação: Sólido → Spectrum e brilho 0 → 5 (para a velocidade ficar visível), ambos confirmados.
- Ensaio pelo slider (→, ←): velocidade 3 → 4 → 3, cada passo confirmado pela releitura; na leitura direta só `+2` mudou além dos campos da preparação; registros 1 e 2 e bloco `03` iguais.
- Restauração: brilho 5 → 0 confirmado; app reaberto pela mesma inconsistência do seletor do gate 2; Sólido confirmado. Leitura final idêntica ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: seis pares `pending` → `confirmed` (efeito 4, brilho 5, velocidade 4 e 3, brilho 0, efeito 6); nenhum bloqueio do VATA restante.
- Diário do auxiliar: intenção antes de cada envio e `confirmed`, digests `bc5b1ffc → d0e46048 → 7b2ec83f → 859b4f92 → 7b2ec83f → d0e46048 → bc5b1ffc`; sem dados de teclas.
- Confirmação visual da velocidade pendente do relato do responsável.

**Gate 4 · cor do Sólido · autorizado e executado em 12/12/2026.**

- Antes: leitura direta igual ao original (digest `bc5b1ffc…`, Sólido, brilho 0, `#FFFFFF`, flag 0). Mesmo caminho completo, com leitura direta após cada passo.
- Preparação para a cor ficar visível (o brilho do Sólido não é editável): Sólido → Spectrum, brilho 0 → 5 e Spectrum → Sólido, os três confirmados. A troca de efeito preserva o brilho: Sólido com brilho 5 e `#FFFFFF` (digest `697af004…`).
- Ensaio pelo editor: HEX `#0000FF` digitado no rascunho, sem envio (leitura direta inalterada), e aplicado com Enter: uma intenção, confirmada pela releitura; só `+5` e `+6` mudaram (255 → 0), flag `+4` em 0 e `+7` em 255 (digest `c81ee50e…`). Azul mantido por cerca de 15 s. Volta: rascunho `#FFFFFF` sem envio, depois aplicado e confirmado (digest `697af004…`).
- Restauração: Sólido → Spectrum e brilho 5 → 0 confirmados; app reaberto pela inconsistência do seletor já registrada; Sólido confirmado. Leitura final idêntica ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: oito pares `pending` → `confirmed` (efeito 4, brilho 5, efeito 6, cor `0000FF`, cor `FFFFFF`, efeito 4, brilho 0, efeito 6); nenhum bloqueio do VATA restante.
- Diário do auxiliar: intenção antes de cada envio e `confirmed`, digests `bc5b1ffc → d0e46048 → 7b2ec83f → 697af004 → c81ee50e → 697af004 → 7b2ec83f → d0e46048 → bc5b1ffc`; sem dados de teclas.
- Driver: o foco AT-SPI no campo HEX não entrega o teclado ao WebKitGTK; o campo foi alcançado por Tab a partir do controle de matiz. Sem efeito no produto.
- Observação visual do responsável (inconsistência aberta): com `#FFFFFF` lido, o teclado físico e a prévia do Alloy ficaram **vermelhos**; com `#0000FF`, o teclado ficou azul, porém com baixa intensidade; ao voltar a `#FFFFFF`, ambos voltaram ao vermelho. A releitura dos bytes não valida a fidelidade da cor.
- Causa da prévia (código, `emissionTones` em `src/features/vata/color.ts`): cor acromática tem saturação 0 e matiz 0; o cálculo força saturação mínima de 0,35 e, com matiz 0, pinta o branco de vermelho. A causa no teclado físico não foi determinada. Hipóteses a verificar com autorização: a tripla `+5..+7` não é RGB direto quando a flag `+4` é 0 (índice, HSV ou outra codificação), o firmware usa outra fonte para a cor do Sólido, ou a escala de brilho no Sólido difere da do Spectrum.

**Gate 5 · interruptor · autorizado e executado em 12/12/2026.**

- O sistema foi reiniciado entre os gates 4 e 5 (boot às 12:39; diário em `/run` reiniciado, token USB `3:7:24:51039`). A regra continuou aplicada só à interface 01: `hidraw1` `root:alloy-hid 0660`, `hidraw0` `root:root 0600` sem ACL, ASTRO inalterado.
- Antes: leitura direta igual ao original (digest `bc5b1ffc…`). Mesmo caminho completo, com leitura direta após cada passo.
- Preparação: Sólido → Spectrum e brilho 0 → 5, confirmados.
- Ensaio pelo interruptor (espaço): desligar gravou brilho 0, confirmado; prévia **Apagada**, efeito, brilho e velocidade desabilitados e brilho de referência 5. Religar, cerca de 14 s depois, gravou brilho 5, confirmado; registros idênticos aos da preparação. Só `+1` mudou nos dois passos.
- Restauração: brilho 5 → 0 pelo slider, confirmado; app reaberto pela inconsistência do seletor; Sólido confirmado. Leitura final idêntica ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: seis pares `pending` → `confirmed` (efeito 4, brilho 5, iluminação desligada, iluminação ligada, brilho 0, efeito 6); nenhum bloqueio do VATA restante.
- Diário do auxiliar: o interruptor aparece como as escritas de brilho correspondentes; intenção antes de cada envio e `confirmed`, digests `bc5b1ffc → d0e46048 → 7b2ec83f → d0e46048 → 7b2ec83f → d0e46048 → bc5b1ffc`; sem dados de teclas.
- Confirmação visual do interruptor pendente do relato do responsável.

**Correções e ensaios de cor · autorizados e executados em 12/12/2026** (commit `71399fe`).

- Código: prévia sem saturação forçada em cores neutras (`emissionTones`), referência do interruptor persistida por efeito em `vata-restore.json`, brilho do Spectrum ampliado para 0–5 e nota de níveis só com lacunas. Testes novos em Rust (`the_restore_reference_survives_a_restart…`) e Node (prévia neutra, nota de níveis). Suíte completa verde.
- Auxiliar reinstalado com o domínio novo pelo mesmo `scripts/vata-helper-dev.sh install` (`lxsudo`): SHA-256 `a10cd735…f5a126`, `-rwxr-sr-x root:alloy-hid`; `hidraw0` `root:root 0600`, `hidraw1` `root:alloy-hid 0660`, inalterados.
- Antes: leitura direta igual ao original (digest `bc5b1ffc…`). Dev com o auxiliar, perfil descartável novo, notificação na área de trabalho a cada passo visível.
- Brilho 1–3: Sólido → Spectrum, brilho 0 → 5 e, pelo slider, 5 → 4 → 3 → 2 → 1 → 5, cada passo confirmado, só `+1` alterado e cerca de 8 s em cada nível (digests `c74ddb46`, `0f1109d1`, `3c317228` para 3, 2, 1). A referência gravada acompanhou o último brilho positivo (`[[4,1]]`, depois `[[4,5]]`). A nota de níveis sumiu do brilho e continua na velocidade (`3, 4`). Confirmação visual pendente.
- Bloqueio do estado apagado: brilho 5 → 0, app reaberto no mesmo perfil. Após o reinício, a tela continuou com efeito, brilho e velocidade desabilitados, brilho de referência 5 e interruptor disponível; religar gravou 5, confirmado. O comportamento não depende mais do processo.
- Cores no Sólido com brilho 5 (cerca de 15 s cada): `#FFFFFF`, `#FF0000`, `#00FF00`, `#0000FF`, `#808080` e `#FFFFFF`, cada uma pelo editor (rascunho sem envio, Enter), confirmada pela releitura com só a tripla `+5..+7` alterada e flag `0`. Prévia neutra conferida em branco e cinza nos dois temas e nos três tamanhos. A releitura confirma os bytes, não a cor emitida: a fidelidade física depende do relato do responsável.
- Restauração: Sólido → Spectrum e brilho 5 → 0 confirmados; com a referência persistida, o seletor ficou bloqueado, como esperado. O Sólido foi restaurado num perfil descartável novo, sem referência (interruptor indisponível e seletor livre). Leitura final idêntica ao original, digest `bc5b1ffc…`.
- Registros `vata-recovery/`: 18 pares `pending` → `confirmed`; nenhum bloqueio do VATA restante. Diário do auxiliar: 18 intenções e 18 `confirmed`, terminando em `bc5b1ffc`; sem dados de teclas.
- `npm run preview` abre o canal Dev só em simulação, remove toda variável `ALLOY_*` e nunca escreve no teclado: não serve para testar a cor física.

- Instalação mantida para os gates seguintes. Remoção: `scripts/vata-helper-dev.sh uninstall` e novo `udevadm trigger` no nó.

**Relato visual do responsável (12/12/2026).** O Spectrum, inclusive nos níveis 1–5, funcionou corretamente. Vermelho e verde apareceram corretos e o azul com intensidade muito baixa. Branco e cinza aparecem corretos na prévia e continuam vermelhos no teclado. A velocidade e o interruptor seguem sem confirmação visual.

**Revisão do bloqueio e investigação de cor · 12/12/2026, sem escrita física.**

- Achado: a correção anterior persistiu a referência por efeito, mas manteve o brilho do Sólido sem escrita e o bloqueio só na interface. Do Spectrum apagado e religável não havia caminho até o estado original (Sólido apagado): era preciso trocar de perfil. A causa era a regra espalhada em três lugares (leitura, escrita e prévia) e uma referência por efeito, enquanto o firmware guarda um brilho por slot.
- Arquitetura nova: `zero_turns_off` único no catálogo (Spectrum e Sólido), brilho 0–5 no Sólido, referência por slot em `vata-restore.json` v2 com migração da v1, `locked` no contrato `access` e recusa `lighting_off` em `resolve`. A interface só consome o contrato. [Detalhes](REDRAGON_VATA_PRO.md#escritas-e-auxiliar-075)
- Regressão: `the_lock_exists_only_when_the_switch_can_turn_the_lighting_on` varre efeitos, brilhos e referências. `the_original_dark_state_is_reachable_from_every_released_state` percorre só intenções liberadas a partir de nove estados iniciais, incluindo o Spectrum apagado com e sem referência. `the_original_state_is_restored_in_the_same_session_even_from_the_dark_lock` usa o `VataBoard` do app com arquivo de referência real e exige o original byte a byte, com o mesmo digest, sem reinício. Também há testes de migração, de versão desconhecida e da interface (contrato `locked`, catálogo `zeroTurnsOff`).
- WebKitGTK real em simulação de bancada (transporte falso, nenhum nó aberto): Sólido aceso com interruptor e brilho liberados. Ao desligar, a prévia mostrou **Apagada**; efeito, brilho (5) e cor ficaram desabilitados e `vata-restore.json` ficou `{"version":2,"level":5}`. Religar reabilitou tudo. Capturas nos dois temas e em 1440 × 900, 1024 × 768 e 800 × 600.
- Cor: análise estática do configurador e do firmware 0105 extraído do atualizador oficial. A flag, os bytes e o software oficial estão descartados como causa. Hipótese por carga ainda não comprovada.

**Gate 6 · autorizado e executado em 12/12/2026.**

**Preparação.** Auxiliar reinstalado com o brilho do Sólido (`lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install …`, saída 0). SHA-256 `ab1cbba3…1b6a24`, `-rwxr-sr-x root:alloy-hid`. As permissões ficaram iguais: `hidraw0` `root:root 0600` e `hidraw1` `root:alloy-hid 0660`. O usuário não está no grupo. Leitura antes e depois da instalação idêntica ao original (`bc5b1ffc`).

**Roteiro.** O Dev rodou com o auxiliar no perfil `gate6`. Antes de cada alteração havia uma notificação 8 s antes; depois, a observação durava de 6 a 30 s. Cada passo foi conferido pela tela e por uma leitura direta do auxiliar: só os bytes planejados mudaram no registro 0, e os registros 1 e 2 e o bloco `03` ficaram iguais.

**Parte 1** (14:13–14:20), Sólido:

- Branco nos brilhos 1–5 (digests `ad6a2f91`, `bbd690f4`, `466dd393`, `723388e1` e `697af004`).
- `#FFFF00`, `#00FFFF` e `#FF00FF` no brilho 5, depois o branco de volta.
- Descida pelos brilhos 4, 3 e 2.

Às 14:19:59 o responsável levou o brilho a 1 pelo app. O passo seguinte do roteiro desceu a 0 e o Sólido apagou. O passo de cor parou porque o editor estava desabilitado pelo bloqueio. A conferência do roteiro tinha detectado a divergência, mas não interrompeu, porque o código de erro se perdia num `| tee`. O roteiro foi corrigido. Vermelho, verde e azul no brilho 1 ficaram de fora por decisão do responsável.

**Parte 2** (14:24–14:30). O app foi reaberto no mesmo perfil e já começou com o Sólido apagado, bloqueado e com a referência 1 guardada. Nessa sessão, sem reiniciar:

1. Interruptor religou no brilho 1 e o brilho foi levado a 5.
2. Interruptor desligou o Sólido (bloqueado) e religou em 5.
3. Spectrum com velocidade 3 → 4 → 3, 30 s cada.
4. Interruptor desligou o Spectrum (`d0e46048`), com efeito, brilho e velocidade desabilitados.
5. Aceitação: religar em 5, escolher Sólido e desligar pelo interruptor.

A leitura final ficou idêntica ao original byte a byte (`bc5b1ffc`), sem trocar de perfil nem editar arquivos.

**Registros.**

- `vata-recovery`: 25 `pending` e 25 `confirmed`, nenhum sem desfecho. Sem bloqueio do VATA restante; o bloqueio antigo do ASTRO segue intocado.
- Diário do auxiliar: intenções e `confirmed` coerentes, terminando em `bc5b1ffc`.
- Evidências em `fisico/gate6-*` e capturas em `gate6/`.

**Relato visual do responsável:**

- Branco no brilho 1 com aspecto dourado, no 2 alaranjado e do 3 ao 5 totalmente vermelho. Na descida, voltou de vermelho a quase dourado.
- No brilho 5, amarelo vermelho, ciano totalmente verde e magenta vermelho. O branco continuou vermelho.

Leitura dos fatos:

- Com dois ou três canais acesos, o azul some primeiro e depois o verde. O vermelho sempre fica.
- Quanto maior o brilho, maior a perda, e ela é reversível.
- Uma cor primária sozinha aparece, com o azul fraco.

O padrão era coerente com um limite de alimentação dos LEDs, mas não comprovava a hipótese. Também não descarta um limite de corrente no próprio circuito de acionamento. Para separar essas causas seria preciso medir a tensão ou testar com outra porta ou com um hub alimentado, o que exige reconexão e autorização própria. Relato visual da parte 2:

- **Interruptor:** confirmado no Spectrum e no Sólido. Desligar apaga a iluminação e religar a restaura, independentemente da cor.
- **Velocidade:** 3 e 4 não se distinguem a olho. A diferença é pequena e o Spectrum não mostra transições contínuas: fica um tempo no vermelho, depois um tempo no verde, sem passar por tons intermediários. A velocidade segue validada só por releitura.

O Spectrum observado era coerente com a perda das misturas no Sólido: os tons intermediários do ciclo (amarelo, ciano, rosa) precisam de dois canais e apareciam como a primária que sobrava.

**Troca de porta (12/12/2026, feita pelo responsável).** O responsável trocou o teclado de porta: ele saiu da `3-3`, no controlador do processador (AMD Matisse, `0b:00.3`), e foi para a `1-4`, no controlador do chipset (AMD A320, `02:00.0`). Na porta nova, o Spectrum mostrou todo o espectro com todos os LEDs acesos: ciano, vermelho, magenta, amarelo e laranja. Teclado, firmware, configuração e cabo eram os mesmos, então a perda das misturas depende da porta, ou seja, da alimentação que ela entrega. Isso descarta desgaste dos LEDs e um limite de corrente do próprio circuito. O mecanismo exato da porta antiga não foi medido (tensão, limite do controlador ou ligação do painel). Na porta nova, a regra udev valeu do mesmo jeito: `hidraw1` `root:alloy-hid 0660` e `hidraw0` `root:root 0600`. Nenhuma escrita foi feita pelo Alloy na porta nova. O ensaio das cores do Sólido e da velocidade nessa porta, agora com transições contínuas, continua opcional e depende de autorização. Se 3 e 4 ainda forem indistinguíveis, será preciso comparar valores mais distantes, fora do domínio atual `{3, 4}`, o que também exige autorização.

## VATA PRO · Fechamento e pacote (07.6)

**Sem hardware (12/12/2026).** Os testes offline cobrem:

- **Perfil Stable.** Leitura `Helper` e escrita do VATA sem variáveis. `ALLOY_VATA_READ`/`ALLOY_VATA_WRITE` ficam ignoradas e nunca escolhem o acesso direto nem a simulação. As entradas do VATA cobrem só a revisão `0105`, e as do A50 nunca a usam.
- **Protocolo 2.** O auxiliar aceita só `vata --protocol 2 read|apply …`. Linhas sem protocolo (gramática da 07.5), com outra versão, `02` ou fora de ordem são recusadas com `usage`, antes de sessão, estado ou dispositivo. O aplicativo recusa respostas `version: 1`. Leitura e escrita montadas pelo núcleo voltam pela gramática do auxiliar. Sem `setgid`, toda invocação, nova ou antiga, recebe a recusa fixa `environment` da versão 2.
- **Sondagem sem acesso.** `env -i <auxiliar>` sem argumentos devolve só a recusa `usage`, com a versão. Medido no auxiliar instalado no Dev: **protocolo 1** (`51962293…`, anterior ao `d0dd38f`). No build desta branch: **protocolo 2**. `vata-helper-dev.sh status` mostra o protocolo de cada auxiliar instalado.
- **Versão.** `npm run version:check` confere `0.2.0` em todos os manifestos, inclusive o `alloy-hid-helper` no `Cargo.lock`.

**Pacote candidato sem root (12/12/2026).** `make-source.sh` do commit `13d792a` (origem `56a11d6b…`) e `makepkg --nodeps --cleanbuild` como usuário, fora do chroot, sem instalar nada. Saída 0. `alloy-engine-0.2.0-1-x86_64.pkg.tar.zst` tem 4.367.740 bytes, SHA256 `84dc0960…7998e` (só para verificação, não é o pacote da release).

- Conteúdo: auxiliar `usr/lib/alloy-engine/alloy-hid-helper` `-rwxr-xr-x root root`, sem `setgid`; `sysusers.d/alloy-hid.conf`, `tmpfiles.d/alloy-hid.conf`, `71-alloy-engine-vata.rules` e `REDRAGON_VATA_PRO.md`. O `.INSTALL` é idêntico a `packaging/arch/alloy-engine.install`.
- O binário traz o commit `13d792a`. O auxiliar do pacote, sem `setgid`, responde `{"version":2,"result":"refused","reason":"environment"}`. Seu `ldd` mostra só `libgcc_s` e `libc`.
- Nenhuma ocorrência de `/home/`, do nome de usuário ou de caminhos privados nos dois binários. Só o `.BUILDINFO` registra o diretório de build, o que é esperado fora do chroot.
- `namcap`: os avisos da 0.1.0 (`ld-linux`, `hicolor-icon-theme`, `libayatana-appindicator`), mais um novo e justificado: o `.INSTALL` executa `systemd-sysusers`. O hook do pacman só criaria o grupo depois do `post_install`, e o `chgrp` precisa dele antes.

### Plano de validação a autorizar (07.6)

Cada passo exige autorização específica. Antes de cada transação: uma verificação de concorrência do pacman (`pgrep` e `db.lck`), Stable encerrada pela bandeja e nenhum programa RGB. Nenhuma escrita no VATA ou no ASTRO: os gates da 07.5 e da 06 continuam valendo (RELEASE_POLICY §9), porque transporte, domínios e caminho de escrita não mudaram. Só a gramática ganhou o protocolo.

**Revisão do script antes da bancada.** A sondagem do protocolo roda sem privilégio: `setpriv --no-new-privs`, e como root ainda `nobody` sem grupos. O auxiliar recusa com `environment` antes de ler argumentos, sessão, estado ou dispositivo. `install` e `adopt` recusam um grupo `alloy-hid` com membros ou usado como grupo primário. `uninstall` mantém o grupo enquanto ele pertencer ao pacote, existir `/run/alloy-hid` ou houver um `hidraw` com esse grupo.

1. **Auxiliar do Dev.** `cargo build --release --locked -p alloy-hid-helper` no commit da branch, depois `lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install target/release/alloy-hid-helper`. Conferir: protocolo 2, `-rwxr-sr-x root:alloy-hid`, GID 958 sem membros, e `vata.state`/`vata.journal` com o mesmo inode antes e depois (`status` como root). Nenhum nó muda.
2. **Candidato `0.2.0-1`.** `make-source.sh <commit> <dir>` e `makechrootpkg -c` no chroot da 0.1.0. Depois: `namcap`, `ldd`, conteúdo (auxiliar `0755 root:root`, `sysusers`, `tmpfiles`, regra 71, `.INSTALL`) e nenhum caminho privado.
3. **Atualização 0.1.0 → 0.2.0.** `lxsudo /usr/bin/pacman -U` do candidato. Conferir: auxiliar `root:alloy-hid 2755`, grupo com o mesmo GID 958, `/run/alloy-hid` com os mesmos inodes, `hidraw0` `0600`, `hidraw1` `root:alloy-hid 0660`, ASTRO com a ACL de antes, e as cópias de `/etc` acusadas pelo `status`.
4. **Transição.** `lxsudo /usr/bin/bash scripts/vata-helper-dev.sh adopt`: as cópias de `/etc` idênticas saem, a regra continua uma só (`/usr/lib`), os nós não mudam e `/run/alloy-hid` fica intacto.
5. **Aceite da Stable 0.2.0.** Abrir pelo Rofi. Conferir **Sobre** `0.2.0 · <commit>`, preferências e presets iguais aos da 0.1.0 (hash do banco antes e depois da abertura), ASTRO lido como antes e os dois temas no WebKitGTK real. Uma **leitura** do VATA pelo auxiliar do pacote, sem escrita, se autorizada. Com o Dev aberto junto, a trava é compartilhada.
6. **Retorno para a 0.1.0.** `pacman -U` do pacote 0.1.0 do cache. Saem o auxiliar, `sysusers`, `tmpfiles` e a regra 71. Ficam o grupo e `/run/alloy-hid`. A 0.1.0 abre com as mesmas preferências e não acessa o VATA. O auxiliar do Dev sem regra falha fechado depois da próxima reconexão.
7. **Nova atualização e remoção.** `pacman -U` do candidato de novo (passo 3 resumido), `pacman -R alloy-engine` (dados pessoais, raiz de segurança, grupo e `/run/alloy-hid` preservados) e reinstalação do candidato.
8. **Release.** Depois da revisão e do merge: tag anotada `v0.2.0` criada pelo responsável, duas compilações da tag em chroot limpo (I7), `pacman -U` do pacote da tag e publicação no GitHub Releases com `SHA256SUMS`.

### Validação autorizada (12/12/2026, passos 1 a 7)

Autorização do responsável para os passos 1 a 7 do plano, só com leituras físicas. Nenhuma escrita no VATA ou no ASTRO e nenhum gate repetido. Cada transação do pacman foi precedida de uma verificação de concorrência, sem gerenciador ativo nem `db.lck`. Evidências em `evidencias-076-release/` (privado) e `empacotamento/0.2.0-1-candidato/`.

**Linha de base.** Perfil Stable com 7 arquivos e raiz de segurança com 218 (210 em `vata-recovery/`), ambos com manifestos SHA-256. Nenhum perfil Dev real. `hidraw0` (VATA 00) `0600`, `hidraw1` (VATA 01) `root:alloy-hid 0660`, `hidraw8` (ASTRO 06) com ACL do usuário, e os demais nós e ACLs registrados. Grupo `alloy-hid` com GID 958, sem membros nem usuários com ele como primário. `vata.state` inode 3019, `vata.journal` inode 3020.

| Passo                                        | Resultado                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1 · Auxiliar do Dev                          | `vata-helper-dev.sh install` com o build de `e3b7693` (`2d647da8…`). Na primeira tentativa, o diálogo de senha expirou sem nenhuma alteração. Na repetição, pedida pelo responsável, a saída foi 0. Protocolo **1 → 2**, `-rwxr-sr-x root:alloy-hid`. `vata.state` e `vata.journal` com o mesmo inode, tamanho e data, e grupo sem membros. Nós inalterados                                                                                                                                                                                                                          |
| 2 · Candidato em chroot                      | `makechrootpkg -c` no chroot da 0.1.0, saída 0. `alloy-engine-0.2.0-1-x86_64.pkg.tar.zst`, 4.354.689 bytes, SHA256 `027ded3897db7a227c5be902fcaa2e1cf281a9da899593c001b20e910af0b6f1`, 59 arquivos. Auxiliar `0755 root:root`, `.INSTALL` idêntico, commit `e3b7693` no binário, auxiliar com protocolo 2. Nenhum caminho pessoal em nenhum arquivo, inclusive `.BUILDINFO`. `namcap` só com os avisos esperados. `sysusers`, `tmpfiles` e regra 71 idênticos às cópias de `/etc`                                                                                                    |
| 3 · Atualização 0.1.0 → 0.2.0                | `pacman -U`, saída 0. O `post_upgrade` avisou para reconectar o VATA, e os hooks rodaram sysusers, tmpfiles e reload do udev. Auxiliar `-rwxr-sr-x root:alloy-hid`, com o **mesmo GID 958**. `hidraw*` idênticos à linha de base. Perfil Stable e raiz de segurança byte a byte iguais. `pacman -Qkk`: 60 arquivos, só GID e permissão do auxiliar divergentes, como previsto. O `status` acusou as três cópias de `/etc`                                                                                                                                                            |
| 4 · `adopt`                                  | Saída 0. As três cópias de `/etc` foram removidas e só valem os arquivos do pacote. Inodes, tamanhos e datas de `/run/alloy-hid` iguais antes e depois. Nós inalterados                                                                                                                                                                                                                                                                                                                                                                                                              |
| 5 · Aceite da Stable 0.2.0                   | Aberta pelo lançador do sistema (`/usr/bin/alloy-engine`, classe `com.alloyengine.desktop`). **Sobre** mostra `0.2.0 · e3b7693`. A Iluminação do VATA leu pelo auxiliar do pacote, sem variáveis: Spectrum, brilho 5, velocidade 2, ligada, controles habilitados e nenhum acionado. ASTRO na base com bateria 100%, controles aprovados disponíveis e balanço Experimental bloqueado. O EQ mostrou os cinco presets de fábrica e a biblioteca local vazia, como no aceite da 0.1.0                                                                                                  |
| 5 · Canais simultâneos                       | Dev de `e3b7693` com perfil XDG descartável e `ALLOY_VATA_READ=helper`, sem `ALLOY_VATA_WRITE`, aberto junto da Stable. Classes, títulos e nomes D-Bus `…Instance` distintos. Os dois leram os mesmos valores do VATA, cada um pelo seu auxiliar e com a serialização de `/run/alloy-hid`. O Dev ficou somente leitura. Tema claro validado no Dev descartável, e o tema real da Stable não foi alterado. Encerramento por `SIGTERM`                                                                                                                                                 |
| Dados após o aceite                          | Preferências e banco iguais. Arquivo novo `vata-restore.json` `{"version":2,"level":5}`, a referência de brilho criada pela leitura (07.5). `import-marker.json` foi reescrito pela verificação normal dos legados (0 cópias, 0 conflitos). Registros, quarentenas e `vata-recovery/` iguais. Nós iguais                                                                                                                                                                                                                                                                             |
| 6 · Retorno para a 0.1.0                     | O pacote não estava no cache do pacman, porque o `-U` de arquivo local não o guarda, e a primeira chamada falhou sem alterações. Usado o artefato publicado (`SHA256SUMS` conferido), com `pacman -U` e aviso de downgrade, saída 0. Saíram o auxiliar, `sysusers`, `tmpfiles` e a regra 71. Ficaram o grupo (958, sem membros) e `/run/alloy-hid`. `pacman -Qkk`: 51 arquivos, 0 alterados. A 0.1.0 abriu com o perfil real sem `newer_database`, **Sobre** `0.1.0 · 52e2a15`, VATA "Esta visão ainda não foi implementada" e nenhum acesso. Perfil idêntico depois do encerramento |
| 7 · Nova atualização, remoção e reinstalação | `pacman -U` do candidato, saída 0, sem cópias em `/etc` e com o grupo reaproveitado. `pacman -R alloy-engine`, saída 0: saíram binário, regras 70 e 71, auxiliar e configuração. Ficaram os dados pessoais (8 arquivos), 210 `vata-recovery`, o grupo e `/run/alloy-hid`. Nós inalterados, com a ACL do ASTRO valendo até a reconexão. Reinstalação com `pacman -U`, saída 0: estado igual ao do passo 3                                                                                                                                                                             |
| `/run/alloy-hid` no fim                      | Inodes 3019 e 3020 mantidos. Tamanho e data mudaram às 21:17:40, nas leituras simultâneas dos dois canais: o auxiliar registra frequência e diário antes de abrir o nó. Nenhuma das quatro transações seguintes do pacman alterou os arquivos                                                                                                                                                                                                                                                                                                                                        |

**Não verificado.** A reconexão física do teclado e da base depois das transações não foi pedida. Sem a reconexão, a regra 71 do pacote vale para os nós atuais só porque a regra anterior era idêntica. Também ficam para depois da autorização: a tag, o pacote da tag (I7) e a publicação.

### Reboot real (12/12/2026)

Reboot depois da validação, sem escrita nos periféricos. O boot substituiu a reconexão física: cada nó foi reavaliado pelas regras do pacote. Evidências em `evidencias-076-release/simulacoes/` (privado), com o resumo em `pos-reboot.txt`.

| Verificação        | Resultado                                                                                                                                                                                                                                                                                                                             |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Regra 71 do pacote | Única em uso, sem cópias em `/etc/udev/rules.d`. Com a numeração nova, só `hidraw4` (VATA, interface 01, revisão `0105`) recebeu `root:alloy-hid 0660`. `hidraw3` (interface 00, digitação) ficou `root:root 0600`, e `hidraw5` (ASTRO, interface 06) só com a ACL de `uaccess`. O `udevadm test` já tinha simulado o mesmo resultado |
| `/run/alloy-hid`   | `systemd-tmpfiles-setup` rodou depois de `systemd-sysusers` e recriou a pasta (`0770`) e os dois arquivos (`0660`, vazios), todos `root:alloy-hid` e com inodes novos (3308, 3309 e 3310). O auxiliar lê um estado vazio como histórico sem bloqueio (`History::parse("")`, em `store.rs`). Log do boot sem erros do Alloy            |
| Estado preservado  | Auxiliares do pacote e do Dev `2755 root:alloy-hid`, com protocolo 2 na sondagem sem privilégio. Grupo 958 sem membros. Os 210 registros de `vata-recovery` no lugar. O boot zerou os bloqueios em memória do auxiliar, como previsto; nenhum estava pendente                                                                         |

### Release v0.2.0 (12/12/2026)

Autorizada pelo responsável depois do merge do PR #23 (merge `8d4ed4f`, CI verde no HEAD `b21c06d` e na `main`). Artefatos em `empacotamento/0.2.0-1/` (privado).

| Passo           | Resultado                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tag             | Anotada `v0.2.0` (objeto `8e5be22`) no commit de merge `8d4ed4f3d176bfe2a225093fd6e3f3180540939b`, enviada ao GitHub                                                                                                                                                                                                                                                                                                                                                                                |
| Origem          | Clone limpo da tag (`git status` vazio) e `make-source.sh v0.2.0`. Origem com SHA256 `559e80116c7e8b97cd4a80943fb0dac884a3dc02bb153576f906da0c330aa10a`                                                                                                                                                                                                                                                                                                                                             |
| Compilações     | Duas com `makechrootpkg -c` no chroot da 0.1.0, ambas com saída 0. Os 63 itens têm modo e dono iguais e o payload é idêntico, binário incluído. Diferem `.PKGINFO` (`builddate`), `.BUILDINFO` e `.MTREE`, como na 0.1.0. Pacote da primeira: 4.354.654 bytes, SHA256 `6da397c9201b60d62a1fe8989ffc4d5bc7e171123c924979edd9bae091e6c79b`                                                                                                                                                            |
| Tag × candidato | Em relação ao candidato `027ded38…` da bancada, só muda `/usr/bin/alloy-engine`: mesmo tamanho e 35 bytes diferentes, com `e3b7693` trocado por `8d4ed4f`. Auxiliar, regras, `sysusers`, `tmpfiles`, `.INSTALL` e demais arquivos byte a byte iguais. `namcap` com os mesmos avisos do candidato. Nenhum caminho pessoal                                                                                                                                                                            |
| Instalação      | Verificação de concorrência sem gerenciador ativo nem `db.lck`, com a Stable fechada. `pacman -U` (reinstalação da 0.2.0-1), saída 0, com os hooks de sysusers, tmpfiles e udev. Binário instalado igual ao do pacote, com `8d4ed4f`. Auxiliar `-rwxr-sr-x root:alloy-hid`, com protocolo 2. `pacman -Qkk`: 60 arquivos, só GID e permissão do auxiliar divergentes, como previsto. Grupo 958 sem membros, `/run/alloy-hid` com o mesmo inode 3308, permissões dos nós inalteradas e nada em `/etc` |
| Publicação      | GitHub Releases `v0.2.0` (repositório privado, Latest), com o pacote e o `SHA256SUMS`. Os arquivos baixados da release conferem com o `SHA256SUMS`                                                                                                                                                                                                                                                                                                                                                  |

**Sobre (13/12/2026).** Em **Configurações › Sobre**, a Stable instalada mostra `0.2.0 · 8d4ed4f` na linha _Versão do Alloy Engine_, conferida pelo responsável por captura de tela. O commit também foi conferido no binário instalado. O aceite funcional vale pelo candidato, cujo payload só difere no commit embutido.

## REF-039 e REF-040

Verificado com dados simulados: `tests/level-scale.test.mjs` cobre a conversão com domínios 1–5, 0–5, 1–25, 0–50, [4, 5], [1, 4, 5] e de um só nível; `tests/dom/level-slider.test.mjs`, o controle e a tela; `vata::control`, o contrato do núcleo. A tela também foi exercitada no WebKitGTK fora de tela, com ponteiro e teclas reais e IPC simulado, nos dois temas. Nada foi enviado a um teclado.

### Validação no teclado

Exige a unidade no perfil 1 e a escrita habilitada. Anote efeito, brilho e velocidade antes de começar e restaure ao final.

| Passo                                                     | Resultado esperado                                                                              |
| --------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Spectrum: levar o brilho até 0%                           | O teclado fica no nível mais fraco, aceso, e os controles seguem editáveis                      |
| Brilho em 0%, 25%, 50%, 75% e 100%                        | Cinco intensidades crescentes; as de 50% a 100% diferem menos entre si                          |
| Velocidade de 0% a 100%                                   | O ciclo acelera para a direita                                                                  |
| Desligar e ligar pelo interruptor                         | Apaga, mostra o brilho anterior desabilitado e volta a ele                                      |
| Sólido: repetir brilho e interruptor                      | Mesmo comportamento, com a cor preservada                                                       |
| Apagar pelos atalhos do próprio teclado e voltar à janela | Interruptor desligado e possibilidade de religar pela tela                                      |
| Ajustar com as setas, uma após a outra                    | Cada seta anda um nível e o foco continua no controle                                           |
| Corrida das Sombras                                       | Mesmo comportamento de brilho, velocidade e interruptor do Spectrum; direção editável (REF-037) |

### Resultado no VATA PRO em 22/12/2026

No Alloy Dev do PR #75 (`4136f6a`), o usuário confirmou no teclado, perfil 1, que o brilho em 0% manteve a iluminação acesa em Sólido e Spectrum. Nos dois efeitos, o interruptor apagou e restaurou a iluminação no mínimo. Em Sólido o usuário retornou manualmente a 100% antes da releitura. Em Spectrum confirmou a aceleração do ciclo ao aumentar a velocidade.

A leitura final pelo auxiliar confirmou o perfil, o efeito Sólido, o brilho e a cor originais. O comportamento no mínimo foi observado visualmente. Esta rodada não aferiu cada degrau de brilho, atalhos físicos, foco das setas ou Corrida das Sombras.

## REF-037 e REF-041 · Efeitos do VATA PRO

### Causa do bloqueio na Corrida das Sombras (23/12/2026)

Leitura do código e dos registros, sem teclado. A leitura do efeito 12 funciona. O que a tela bloqueava vinha de quatro pontos do Alloy:

| Na tela                               | Causa                                                                                                                                              |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| "Sem leitura" no lugar do interruptor | `zero_turns_off` só inclui Spectrum e Sólido; nos demais efeitos o estado aceso ou apagado fica desconhecido. O texto estava errado: havia leitura |
| Brilho desabilitado                   | `level_domain(12, Brightness)` vazio. O brilho nunca foi escrito com esse efeito ativo                                                             |
| Velocidade desabilitada               | `level_domain(12, Speed)` vazio, pelo mesmo motivo. O sentido da escala também não é conhecido                                                     |
| Direção desabilitada                  | Não existia operação de direção no núcleo nem no auxiliar, embora `ff → 00 → ff` já estivesse escrito, relido e restaurado em bancada              |

O Customizável tem o mesmo bloqueio de brilho e interruptor, pela mesma causa. Correção sem teclado: direção liberada e "Em validação" quando houve leitura. Brilho, velocidade e interruptor foram liberados depois do ensaio abaixo.

### Resultado da Corrida das Sombras no VATA PRO em 24/12/2026 (UTC)

Roteiro automático, versão `f9d5322`, perfil 1, com autorização do usuário.

| Campo               | Resultado                                            |
| ------------------- | ---------------------------------------------------- |
| Brilho 0, 1 e 5     | Apagado, fraco e forte                               |
| Velocidade 0 e 5    | 0 é a mais rápida, como no Spectrum                  |
| Direção `ff` e `00` | Para cima e para baixo, como a tela do roteiro disse |

Todos os valores foram relidos. O original (Sólido, `#5B380A`, brilho 100%) voltou idêntico, conferido também por uma leitura à parte. A primeira passada foi rápida demais para o usuário julgar, e a resposta registrada parece ser a da repetição. O número exato de escritas não ficou no arquivo.

Liberado: brilho 1 a 5, interruptor e velocidade 0 a 5. Os níveis intermediários não foram ensaiados neste efeito.

**Pela tela do Alloy, no mesmo dia, versão `13f9bd4`:** o usuário confirmou no teclado o efeito, o brilho em 0%, a velocidade em 0%, a direção para cima, desligar, ligar e a volta ao Sólido. As leituras bateram com cada passo. Em "desligar", a primeira leitura do roteiro trouxe a iluminação ligada: pelos registros do Alloy, ela cabe no intervalo em que o usuário já tinha religado, antes de desligar de novo. O registro do perfil 1 era `06 05 00 00 00 5b 38 0a` antes e depois, e os três registros continuavam iguais à cópia após reiniciar o computador. Foram uma gravação do roteiro e 14 pela tela, todas confirmadas pela releitura em 60 a 63 ms. A lista de efeitos em colunas, que veio depois da main, não foi vista nesse teste.

### Resultado do catálogo no VATA PRO em 24/12/2026 (UTC)

Roteiro automático, versão `3ce8b57`, perfil 1, com autorização do usuário. Uma execução, das 13:43 às 13:53, com 122 escritas. Os 16 efeitos foram respondidos e todos os valores, relidos.

| Campo               | Resultado                                                                       |
| ------------------- | ------------------------------------------------------------------------------- |
| Brilho 0, 1 e 5     | Apagado, fraco e forte nos 16                                                   |
| Velocidade 0 e 5    | 0 é a mais rápida em 2, 3, 5, 7, 8, 9, 10, 11, 13, 14 e 15 (2 e 7 na repetição) |
| Direção `ff` e `00` | Como a tela do roteiro disse em 2, 3 e 18                                       |
| Cor vermelha e azul | Vistas em 1, 2, 3, 5, 7, 8, 9, 10, 13, 14, 15 e 16                              |

O registro do perfil 1 era `06 05 00 00 00 5b 38 0a` antes e depois, e os três registros voltaram iguais à cópia.

**Repetição de A Nuvem (2) e Reativo (7), 14:00 a 14:02:** na primeira execução, o usuário respondeu 5 como a mais rápida em A Nuvem e "iguais" em Reativo, e pediu para refazer os dois. Na repetição, com 27 escritas, 0 foi a mais rápida nos dois, e brilho, cor e a direção de A Nuvem passaram de novo. O original voltou, conferido pela releitura.

Liberado: os 19 efeitos no seletor, com brilho 1 a 5, interruptor, velocidade 0 a 5, direção e cor onde cada um tem o controle. Os níveis intermediários não foram ensaiados nesses efeitos. Os controles novos ainda não foram usados pela tela do Alloy no teclado real.

### Conferência curta: paleta, sentido e ritmo (REF-042)

**Executada em 25/12/2026 (UTC)**, na versão `c5e603e`, com autorização: 12 gravações e, para repetir só o Corredor, mais 2. Nas duas vezes o teclado foi devolvido e relido. A paleta seguiu a ordem prevista, os dois sentidos deram o contrário dos rótulos do configurador e o ritmo bateu com a estimativa: Corredor, mediana de 3,21 s contra 3,24 s; Respiração, última volta de 7,38 s, igual à estimativa, com as outras entre 6,06 e 8,14 s.

`diagnosticos/redragon/testes/conferencia_vata.py` escreve no teclado e cada execução exige nova autorização. Com o Alloy fechado e o perfil 1 ativo:

```sh
sudo -g alloy-hid python3 diagnosticos/redragon/testes/conferencia_vata.py --executar
```

São três partes, da mais importante para a menos. Cada uma começa com um Enter, `p` pula e `q` para tudo. Para fazer só algumas, passe os nomes depois de `--executar`. As perguntas não dizem o resultado esperado: no catálogo, a tela anunciava o sentido antes de o usuário responder.

| Parte     | Gravações | Duração   | O que decide                                                                                                                     |
| --------- | --------- | --------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `paleta`  | até 5     | uns 2 min | Se `+0x11` escolhe as quatro cores do Surmount.                                                                                  |
| `sentido` | 4         | 1 min     | Para onde vão Lâmina Veloz e Vulto do Espectro com `ff` e `00`. O cálculo do firmware dá o contrário dos rótulos do configurador |
| `ritmo`   | 2         | uns 2 min | A volta de Respiração e de Corredor na velocidade mais lenta, contra 7,38 s e 3,24 s estimados. Corrige os tempos da prévia      |

Soma-se 1 gravação no fim, a da devolução: até 12 ao todo, que é também o teto do roteiro. No ritmo, um Enter a menos de 1 s do anterior não conta. As respostas são salvas uma a uma. As cópias, a trava e a devolução em qualquer saída são as do [roteiro automático](#roteiro-automático). Se o ensaio for cortado, devolva com `conferencia_vata.py --restaurar`: o `--restaurar` do outro roteiro não conhece a paleta e recusa a cópia, sem escrever, se ela tiver mudado.

**Risco de escrever em `+0x11`.** É baixo, e as escritas de 25/12/2026 confirmaram. Antes delas, três caminhos do pacote oficial já concordavam: o configurador grava um byte em `42 × slot + 0x11`, pela mesma transação dos outros campos; o firmware lê esse byte só no Surmount; e o próprio teclado o muda, de 0 a 3, no caminho interno que alterna a cor. Valores de 4 em diante viram 0. O roteiro mostra o registro lido antes de escrever, recusa a parte se o byte não estiver entre 0 e 3, só escreve de 0 a 3 e para se qualquer outro byte mudar.

### Roteiro automático

`diagnosticos/redragon/testes/efeitos_vata.py`. Exige autorização: escreve no teclado e a seleção de efeito fica na memória do aparelho. Com o Alloy fechado e o perfil 1 ativo:

```sh
sudo -g alloy-hid python3 diagnosticos/redragon/testes/efeitos_vata.py --executar corrida
sudo -g alloy-hid python3 diagnosticos/redragon/testes/efeitos_vata.py --executar catalogo
```

O grupo é o do auxiliar, sem root. O roteiro guarda os três registros em `~/.local/share/alloy-engine/ensaio-iluminacao/`, usa a trava do auxiliar para o Alloy não escrever ao mesmo tempo e recusa uma conexão que o auxiliar tenha bloqueado. Para na primeira resposta ou releitura diferente do pedido e devolve o estado original em qualquer saída: fim, `q`, Ctrl+C, erro ou terminal fechado. Se a devolução não for confirmada, por exemplo porque o cabo saiu, reconecte o cabo do teclado antes de abrir o Alloy.

Se faltar energia, o cabo sair ou o processo for morto, a cópia, gravada em disco antes da primeira escrita, continua com `"devolvido": false`. Um novo ensaio é recusado até a devolução por ela:

```sh
sudo -g alloy-hid python3 diagnosticos/redragon/testes/efeitos_vata.py --restaurar
```

O comando confere a cópia, para se algo fora dos campos do ensaio tiver mudado, escreve só o que difere, numa transação, relê e só então marca a cópia como devolvida.

Cada efeito só começa depois de um Enter, porque na Corrida das Sombras a primeira passada foi rápida demais para julgar; `q` nesse ponto para o ensaio e devolve o original. Usa só amostras: brilho 0, 1 e 5, velocidade 0 e 5, os dois sentidos e duas cores. São até 9 transações na corrida e até 117 no catálogo, contando a devolução; repetir um efeito com `r` soma até 10 (A Nuvem e Lâmina Veloz, que têm todos os controles). Segue os limites do auxiliar, com 500 ms entre escritas e no máximo 20 por minuto, e para em 180 por execução. O catálogo leva cerca de 6 minutos, sem contar as respostas.

| O que libera               | Critério                                                                                                                                     |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Brilho 1 a 5 e interruptor | 0, 1 e 5 relidos, com apagado, fraco e forte vistos a olho. Os níveis 2 a 4 seguem a tabela única do firmware, já usada em Spectrum e Sólido |
| Velocidade                 | Os dois extremos relidos e o mais rápido identificado. "Iguais" mantém o controle fechado                                                    |
| Direção                    | Os dois sentidos vistos como a tela do roteiro disse                                                                                         |
| Cor                        | Vermelho e azul vistos                                                                                                                       |
| Efeito no seletor          | Todos os controles dele aprovados                                                                                                            |

Conferido sem teclado em 23/12/2026: vetores documentados, recusa de relatórios fora do escopo, falha em cada escrita, byte alheio alterado, terminal fechado com a pergunta aberta (pty real, com e sem SIGHUP), falha ao escrever na tela, processo morto com SIGKILL e recuperação por `--restaurar`, cópia inválida ou já devolvida, conexão bloqueada, limites de frequência, interrupção e retomada.

## REF-042 · Transições da prévia

Primeira parte: ligar, apagar, cor e brilho no Spectrum e no Sólido.

| Situação                                                    | Resultado esperado                                      |
| ----------------------------------------------------------- | ------------------------------------------------------- |
| Apagar e ligar                                              | A luz esmaece e volta em 300 ms                         |
| Trocar a cor do Sólido ou o brilho                          | Transição de 200 ms                                     |
| Brilho de 0% a 100%                                         | Cinco intensidades crescentes; a de 0% continua visível |
| Voltar o foco à janela                                      | A prévia não pisca durante a releitura                  |
| **Animações da prévia RGB** desligada ou movimento reduzido | As mudanças são imediatas                               |

A intensidade usa a tabela de brilho do firmware 0105 com uma raiz de 2,2, que é escolha visual e não medição do teclado.

Conferido em 23/12/2026 no WebKitGTK 2.52.6, com IPC simulado, nos temas escuro e claro: quadros parados no meio de cada transição, os cinco níveis de brilho e a releitura. Não conferido no computador do usuário nem medido o custo de CPU.

### Movimento do Spectrum

A prévia segue o ciclo lido no firmware 0105: o teclado inteiro numa cor só, no sentido do byte de direção lido: `00` vai de vermelho a magenta, azul, ciano, verde, amarelo e de volta; `ff` faz o contrário. As faixas do protótipo ficam só como quadro parado, sem animação.

| Velocidade     | Uma volta completa | Origem                            |
| -------------- | ------------------ | --------------------------------- |
| 0% (nível 0)   | 40,9 s             | Proporção do firmware, não medida |
| 40% (nível 2)  | 27,3 s             | Proporção do firmware, não medida |
| 100% (nível 5) | 6,8 s              | Cronometrada no teclado           |

**Conferido no teclado real em 24/12/2026 (UTC), versão `e492ad1`, sem escrita do ensaio:** o teclado inteiro fica numa cor por vez. A ordem saiu ao contrário da prévia e a volta levou 6,8 s, não 4,6 s; as duas coisas foram corrigidas depois. **Comparado de novo no mesmo dia com a versão corrigida, `bf8cc61`:** mesma ordem no teclado e na prévia; em três voltas marcadas à mão, média de 6,96 s no teclado e 6,77 s na prévia. A fase não coincide: o teclado não informa em que cor está.

| Situação                                                             | Resultado esperado                                |
| -------------------------------------------------------------------- | ------------------------------------------------- |
| Mudar a velocidade                                                   | O ritmo muda na hora, sem salto de cor            |
| Apagar e ligar                                                       | Esmaece a partir da cor atual e retoma dela       |
| Abrir as Configurações, rolar a prévia para fora ou ocultar a janela | O movimento para e depois continua do mesmo ponto |
| **Animações da prévia RGB** desligada ou movimento reduzido          | Faixas paradas                                    |
| **Fluidez da prévia**                                                | Teto de 24, 30 ou 60 atualizações por segundo     |

Conferido no WebKitGTK 2.52, com IPC simulado, nos dois temas: ordem e volta de 6,78 a 6,83 s no nível 5, apagar, religar e parar.

CPU no computador do usuário (12 núcleos), em porcentagem de um núcleo, na versão `e492ad1`: 36,6% na velocidade 100%, 12,5% a 40% e cerca de 1% parada. A versão corrigida troca de cor menos vezes por segundo; o custo dela não foi medido.

Limite: o sentido com o byte `ff` vem do firmware e não foi conferido a olho.

### Movimento dos outros efeitos

A prévia anima mais 15 efeitos, conforme a leitura do firmware 0105. O ritmo é estimado pela volta cronometrada do Spectrum.

| Situação                                                                   | Resultado esperado                                                                                                                                     |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Escolher qualquer efeito, menos **Surmount** e **Customizável**            | A prévia se move. O Customizável mostra as [cores de cada tecla](#ref-082--cor-por-tecla-no-customizável), paradas; o Surmount só muda com a digitação |
| Mudar cor, brilho, velocidade ou direção                                   | A mudança aparece sem recomeçar o movimento                                                                                                            |
| Apertar uma tecla com **Reativo**, **Ondular** ou **Reativo (horizontal)** | O efeito parte da tecla apertada, mesmo com **Destacar teclas pressionadas** desligada                                                                 |
| Segurar a tecla ou digitar num campo de texto                              | Segurar conta uma vez; o campo de texto não aciona a prévia                                                                                            |
| Não digitar num efeito reativo                                             | A tecla H acende a cada 2 s, como exemplo                                                                                                              |
| **Animações da prévia RGB** desligada ou movimento reduzido                | Um quadro parado que representa o efeito                                                                                                               |

Conferido em 24/12/2026 no WebKitGTK do contêiner, com IPC simulado, nos temas escuro e claro: os 15 efeitos, comparados com o firmware executado num simulador. Não conferido no teclado. A CPU ali, com a velocidade no máximo, ficou entre 101% e 170% de um núcleo, contra 106% a 127% do Spectrum; em outra medição, a 60%, os efeitos tecla a tecla usaram de 47% a 55%, contra 16% do Spectrum. As medidas no computador do usuário estão [abaixo](#prévia-com-a-janela-fora-de-vista).

Ritmo comparado com o teclado em 25/12/2026 (UTC), na velocidade mais lenta, com voltas marcadas à mão: Corredor, mediana de 3,21 s contra 3,24 s estimados (2,91 a 3,59 s, na segunda tentativa; a primeira foi descartada pelo usuário). Respiração, voltas de 6,06, 6,23, 8,14 e 7,38 s contra 7,38 s estimados; o usuário considerou as duas últimas marcações as mais certas, e o intervalo entre elas é o de 7,38 s. O ritmo da prévia não mudou. Os outros efeitos não foram cronometrados.

### Sentido de Lâmina Veloz e Vulto do Espectro

Conferido no teclado real em 25/12/2026 (UTC), com o roteiro `c5e603e` do PR #114, que pergunta sem dizer o esperado. O teclado foi devolvido e relido no fim.

| Efeito            | `ff`     | `00`     | Rótulo antigo do Alloy para `ff` |
| ----------------- | -------- | -------- | -------------------------------- |
| Lâmina Veloz      | Direita  | Esquerda | Para a esquerda                  |
| Vulto do Espectro | Converge | Espalha  | Espalhar                         |

O catálogo de 24/12/2026 tinha aprovado os rótulos antigos, mas a tela anunciava o sentido antes da resposta. O Alloy agora mostra o que se vê no teclado, e os botões continuam na mesma posição. Nenhum byte enviado ao teclado muda de significado: só o rótulo e a prévia.

Na prévia de Lâmina Veloz, as três fileiras de cima vão para o lado escolhido e as três de baixo, para o outro, como no firmware executado no simulador. Conferido no teclado em 25/12/2026 (UTC) com `00`: as de cima foram para a esquerda e as de baixo, para a direita. Com `ff`, as fileiras de baixo não foram vistas em separado.

### Paleta do Surmount

Conferida no teclado real em 25/12/2026 (UTC), com o roteiro `c5e603e` do PR #114: posições 0 a 3 de `+0x11` escritas e relidas, e o teclado devolvido.

| Posição | Visto no teclado parado       | Nome no Alloy |
| ------- | ----------------------------- | ------------- |
| 0       | Vermelho, mais para o rosa    | Vermelho      |
| 1       | Amarelo                       | Amarelo       |
| 2       | Verde                         | Verde         |
| 3       | Azul-claro, mais para o ciano | Azul          |

Ao digitar, a cor fica mais forte. As cores intermediárias e o tempo até voltar vêm do firmware e não foram conferidos.

| Situação                            | Resultado esperado                                                       |
| ----------------------------------- | ------------------------------------------------------------------------ |
| Surmount ativo no teclado           | A paleta mostra a posição lida e a prévia, a cor de repouso              |
| Escolher outra posição              | Uma gravação; o teclado e a prévia mudam juntos                          |
| Digitar rápido com a janela em foco | A prévia vai à cor forte e volta sozinha em uns 3 a 4,5 s                |
| Auxiliar anterior a esta versão     | **Pedido inválido para o auxiliar de acesso.** Nada é enviado ao teclado |

**Pela tela do Alloy, em 25/12/2026 (UTC), versão `4786401`:** passou no teclado real, com autorização do usuário e o roteiro abaixo. Foram sete gravações, todas confirmadas pela releitura e já com a devolução. Os três registros, relidos no fim, estavam iguais aos do começo.

| Pergunta                                            | Resposta do usuário                             |
| --------------------------------------------------- | ----------------------------------------------- |
| A paleta marcada na tela é a do teclado?            | Sim                                             |
| O teclado mudou para Azul junto com a tela?         | Sim                                             |
| A prévia reagiu à digitação como o teclado?         | Sim                                             |
| A cor voltou depois do Azul? E a de sempre, no fim? | Sim, nas duas                                   |
| Lâmina Veloz a 0%, direção `00`                     | Em cima para a esquerda, embaixo para a direita |

Pela tela, só Vermelho e Azul foram usados; Amarelo e Verde foram vistos na bancada.

#### Roteiro pela tela

Grava no teclado: cada execução exige autorização própria, com o número de gravações. São sete, já com a devolução: quatro da paleta (passos 1 a 3 e 7) e três das fileiras de Lâmina Veloz (passos 4 a 6), que podem ser pulados. Uns 3 minutos.

**Antes**

1. Compilar nesta versão o Alloy Dev e o auxiliar, e instalar o auxiliar com `lxsudo /usr/bin/bash scripts/vata-helper-dev.sh install <caminho do alloy-hid-helper compilado>`, que pede a senha. O anterior não conhece a paleta e recusa o passo 2 sem enviar nada.
2. Fechar todo Alloy aberto e deixar o perfil 1 ativo.
3. Ler e guardar os três registros. O roteiro conta com Sólido, brilho acima de zero, velocidade `00` e paleta `00`, como na última leitura. Se algum for diferente, parar e refazer os passos e a conta. Anotar também a direção (`+0x03`), usada no passo 5.
4. Abrir o Alloy Dev em Iluminação com `ALLOY_VATA_READ=helper ALLOY_VATA_WRITE=enabled`.

**Na tela**, um gesto por vez, esperando a confirmação:

| Passo | Gesto                                                                                                     | Grava          | O que responder                                                                                |
| ----- | --------------------------------------------------------------------------------------------------------- | -------------- | ---------------------------------------------------------------------------------------------- |
| 1     | Escolher **Surmount**                                                                                     | `+0x00` = `11` | A paleta marcada na tela é a cor do teclado?                                                   |
| 2     | Escolher a paleta **Azul** e digitar rápido por uns 5 segundos, só letras e com a janela do Alloy em foco | `+0x11` = `03` | O teclado mudou junto com a tela? A prévia reagiu à digitação como o teclado?                  |
| 3     | Escolher a paleta **Vermelho**                                                                            | `+0x11` = `00` | A cor voltou?                                                                                  |
| 4     | Escolher **Lâmina Veloz**                                                                                 | `+0x00` = `03` | Nada: rápido demais para julgar                                                                |
| 5     | Levar a velocidade a 0% e soltar uma vez só                                                               | `+0x02` = `05` | Para que lado vão as três fileiras de cima? E as três de baixo? "Não deu para ver" também vale |
| 6     | Levar a velocidade a 100% e soltar uma vez só                                                             | `+0x02` = `00` | Nada: é a devolução                                                                            |
| 7     | Escolher **Sólido**                                                                                       | `+0x00` = `06` | A cor de sempre voltou?                                                                        |

No passo 5, perguntar cada grupo de fileiras em separado, sem dizer o esperado e com a prévia fora da vista: ela já mostra a resposta. A cor é a do Sólido, `#5B380A`, mais escura que o azul da conferência anterior. Para quem conduz: com `+0x03` em `ff`, o esperado é em cima para a direita e embaixo para a esquerda; com `00`, o inverso.

No passo 2, Tab, Espaço e Enter ficam de fora: podem acionar outro controle da tela e gravar.

**Depois:** fechar o Alloy, reler e comparar os três registros com a cópia. Amarelo e Verde não são repetidos pela tela: os bytes já foram vistos no teclado e o caminho é o mesmo.

**Se parar no meio:** na tela, escolher Surmount e Vermelho, depois Lâmina Veloz e 100%, depois Sólido, pulando o que não tiver mudado. Parar depois de qualquer passo e devolver assim nunca passa de sete gravações no total.

**Se uma gravação ficar sem confirmação:** o Alloy e o auxiliar recusam novas gravações até o cabo ser reconectado. Não repetir o gesto.

1. Fechar o Alloy, reconectar o cabo do teclado e reler os três registros.
2. Comparar com a cópia. Se forem iguais, acabou.
3. Se só efeito, velocidade ou paleta mudaram, pedir nova autorização, com o número de gravações, e devolver pela tela, na ordem de "Se parar no meio".
4. Se qualquer outro byte mudou, não gravar mais nada e levar as duas leituras para análise.

O `--restaurar` de `conferencia_vata.py` não serve aqui: ele só devolve a cópia que o próprio roteiro guarda ao começar.

### Prévia com a janela fora de vista

Na `99593e4`, com a placa de vídeo do usuário e o Hyprland, a prévia continuava a desenhar em outra área de trabalho, com a mesma CPU: 27,0% à vista e 28,0% escondida no Spectrum. O GTK 3 só espera o compositor quando pinta por memória compartilhada; com GL, ele não pede o aviso de quadro (`wl_surface.frame`), e o WebKitGTK não percebe que ninguém vê a janela. O Alloy agora pede esse aviso uma vez por segundo, só com a prévia em movimento, e para quando ele não chega em 0,7 s.

| Situação                            | Resultado esperado                                      |
| ----------------------------------- | ------------------------------------------------------- |
| Ir para outra área de trabalho      | A prévia para em até 2 s e a CPU cai para perto de zero |
| Voltar                              | A prévia continua do mesmo ponto                        |
| Fechar para a bandeja e reabrir     | Para e continua                                         |
| Janela visível, com o foco em outra | A prévia continua                                       |

Para repetir sem placa de vídeo: sway em Xvfb, como na REF-023, e o app com `GDK_GL=always`, que faz o GTK pintar por GL. Conferido assim em 24/12/2026, com o app compilado em demonstração, em porcentagem de um núcleo do processo web:

| Situação               | Antes      | Depois      |
| ---------------------- | ---------- | ----------- |
| À vista                | 124%       | 126% a 150% |
| Outra área de trabalho | 126%       | 0%          |
| Bandeja                | não medida | 0,2%        |

Ao esconder a janela, o WebKitGTK ainda pode desenhar por uns 3 s o sumiço da barra de rolagem, também em telas sem prévia. Janela marcada com `render_unfocused` no Hyprland continua a receber quadros e, por isso, a prévia não para.

**Conferido na tela do usuário em 25/12/2026 (UTC)**, versão `49e716d`, Hyprland com a placa de vídeo, monitor de 165 Hz e janela de 1100 × 760, em porcentagem de um núcleo:

| Efeito à vista | Velocidade 60% | Velocidade 100% |
| -------------- | -------------- | --------------- |
| Spectrum       | 12,3%          | 36,0%           |
| Lâmina Veloz   | 43,4%          | 55,4%           |
| Ondular        | 19,0%          | 23,0%           |
| Rainbow        | 42,3%          | 51,9%           |

Em outra área de trabalho, Spectrum e Lâmina Veloz caem para 0,1% e 0,2% e, na volta, retomam com 36,7% e 57,6%. Sem o foco por 30 s, a prévia não para (média de 56,2%, mínimo de 55,2%). Com as Configurações abertas, 0,8%. A 100%, o custo ficou acima do medido fora da tela, a 60 Hz; a taxa do monitor é a explicação provável, não comprovada.

## REF-055

### Conferência da build

1. Na raiz da worktree, confira `git branch --show-current`, `git rev-parse --short HEAD` e `git status --short`. Para o PR #70, use `feat/ref-055-estados`. O último ajuste visual está em `6e5e5b5`.
2. Feche a instância Dev anterior antes de executar `npm run preview`. A instância única pode trazer uma janela antiga para frente. Confira a versão em **Configurações › Sobre** e o perfil de demonstração.
3. Alterne grade e lista, tema claro e escuro, pt-BR e inglês. Compare com o [Design System](DESIGN_SYSTEM.md#grade-e-lista-da-home). Verifique se os textos continuam juntos e se a bateria pode passar à linha seguinte em largura reduzida.

### Cenários de regressão

O preview usa dados fixos. Rode `npm test` para cobrir também as transições com dados simulados. O roteiro não exige conectar periféricos.

| Cenário                                           | Resultado esperado                                                                                                               |
| ------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| Home com A50 e VATA PRO                           | Ícone azul antes do estado, tipo próximo ao estado e bateria apenas no A50. Conferir “Sem Fio” e “USB”                           |
| A50 durante a abertura de Controles e Equalizador | Antes do detalhe, o cabeçalho acompanha o inventário. Com o detalhe, só energia atual em carga confirma “Carregando”             |
| A50 na base sem carregar ou carregando fora dela  | Verificar posição e carregamento separadamente nas Configurações. O encaixe por si só não determina o estado                     |
| Base presente e fone desligado ou sem resposta    | Distinguir os dois estados e excluir o fone da contagem de conectados                                                            |
| Amostra vencida, ausente ou com erro              | Não indicar carga atual. Diferenciar histórico, ausência e falha de leitura                                                      |
| Desconectado e desconhecido                       | Sem tipo de conexão em ambos. Ativar a preferência de desconectados e verificar foto a 38% e ausência de bateria no desconectado |
| VATA PRO em Iluminação e Configurações            | Sucesso silencioso. Diferenciar recusa de aplicação e resultado incerto nos dois idiomas                                         |

Para alterações no contrato, execute também `npm run contracts:check`. Para a interface, execute `npm run typecheck`, `npm run lint` e `npm run format:check`. Registre separadamente o que foi verificado por simulação e em bancada.

## REF-013/017 · Slots e memória do A50

**Bancada de origem (18/12/2026).** A50 Gen 4, base `40372.43`, fone `39964.43`, executor da branch `bench/astro-ref-013-017`, registros privados fora do Git. A escrita volátil no slot em uso foi confirmada por releitura, mudou o som na hora e não alterou o banco gravado. A ativação preservou as edições não gravadas. O `SAVE_VALUES` gravou o slot em uso e, no mesmo envio, os pares nativos pendentes. [Medições e decisões](docs/NOTAS-USO.md#ref-013--reorganizar-as-ações-dos-slots-de-memória-do-headset-em-um-menu-de-contexto).

**Automatizado, sempre com headset simulado.** `save_preflight.rs`, `memory.rs` e `a50_memory.rs` cobrem o aceite exato dos pendentes, o slot em uso, a releitura e a gravação que não persistiu. `tests/slot-session.test.mjs` cobre a fila de escritas, o conflito com o botão do headset, a falha sem reenvio e a gravação. `tests/dom/slot-memory.test.mjs` cobre cartões, menus, diálogo e bloqueio do editor.

### Roteiro de validação no aparelho

Registrar os ajustes originais antes do ensaio. Os passos 5 a 7 incluem gravações permanentes e exigem autorização específica.

| Passo                                                                             | Resultado esperado                                                                                                   |
| --------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| 1. **Ler memória** e selecionar o slot em uso                                     | Cartão com borda azul e "Em uso"; o editor mostra as bandas atuais                                                   |
| 2. Arrastar um ganho com um jogo ou música no canal Jogo                          | O som muda durante o arraste, sem falhas nem atraso incômodo; ao soltar, vale o último valor; aparece "Não gravado"  |
| 3. **Restaurar**                                                                  | O som volta e "Não gravado" some                                                                                     |
| 4. Editar um slot, **Ativar slot** em outro e trocar também pelo botão do headset | "Em uso" acompanha a troca em cerca de dois segundos e a edição não se perde                                         |
| 5. Editar e usar **Gravar slot NN** sem outros pendentes                          | Grava sem diálogo; "Gravando…", "Gravado" e depois nada                                                              |
| 6. Ativar um slot pelo Alloy, editar e gravar                                     | O slot em uso continua o mesmo depois da gravação.                                                                   |
| 7. Mudar o Retorno de voz, deixar outro slot "Não gravado" e gravar               | O diálogo lista os dois; **Cancelar** não grava; **Gravar tudo** grava. Verificar se o outro slot também foi gravado |
| 8. Desligar e religar o headset, reconectar a base e ler a memória                | O que foi gravado continua. Anotar se uma edição não gravada sobrevive, efeito não medido                            |
| 9. Renomear um slot e reabrir o Alloy                                             | O nome do Alloy continua no cartão; o headset mantém o original                                                      |

### Resultado no A50 Gen 4 em 22/12/2026

Nove passos executados no Alloy Dev do PR #77. O usuário conferiu a interface e o som. A sonda somente GET comparou duas leituras por verificação. Backup e registros privados fora do Git.

- **1 a 4.** Ativar um slot preservou o preset aberto no editor. Após selecionar o cartão do slot 03 em uso, o usuário ouviu a mudança da banda 3 e confirmou “Não gravado” e a restauração. As trocas pelo Alloy e pelo botão físico preservaram a edição. Dificuldade de descoberta registrada na REF-056.
- **5 e 6.** A gravação isolada persistiu a edição. Após ativar 01 e depois 03 pelo Alloy, gravar o ganho original manteve 03 em uso. A releitura coincidiu com o backup.
- **7.** Cancelar preservou as edições ativas e os valores gravados anteriores. Com 03 em uso, “Gravar tudo” persistiu a banda 3 dos slots 03 e 01 e o Retorno de voz. O slot 01 foi gravado mesmo fora de uso. A leitura voltou a funcionar após o fone sair da suspensão.
- **8.** Após desligar e religar o headset e reconectar a base, os três ajustes persistiram e 03 continuou em uso. Não havia edição pendente nesse ciclo, portanto a sobrevivência de uma edição não gravada permanece sem validação. Após a restauração autorizada, os bancos ativos e gravados dos três slots, o slot em uso, o Retorno de voz, o Noise Gate e os Alertas coincidiram com o backup.
- **9.** O usuário confirmou o nome local no cartão 01 após reabrir o mesmo perfil e ler a memória. O nome físico permaneceu igual ao original nos dois bancos. A comparação final com o backup não encontrou diferenças nos dados verificados.

## REF-052 e REF-061 · Equalizador estreito e altura dos painéis

**Automatizado.** `tests/dom/equalizer-layout.test.mjs` cobre os textos visíveis e acessíveis das bandas, o limite de 440 px, a ausência de teto fixo na lista, as ações fora da área que rola e o recuo do foco. O happy-dom não calcula layout.

**WebKitGTK 2.52.6, com headset simulado (22/12/2026).** Página real do Equalizador com IPC simulado, sem o aplicativo Tauri. Medições e capturas fora do Git.

| Cenário                                                                                                                   | Resultado                                                                                                                                                 |
| ------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 360, 420, 544 e 560 px, Básico e Avançado, dois temas e idiomas                                                           | Nenhum texto ou controle sobreposto ou fora do cartão; sem rolagem horizontal                                                                             |
| 360 px, Avançado, frequência "15000"                                                                                      | Número e unidade inteiros no campo                                                                                                                        |
| 545, 560 e 800 px, antes e depois                                                                                         | Básico com as mesmas alturas e posições dos cartões; Avançado 16 px mais alto, pelo intervalo recuperado entre o gráfico e os campos                      |
| 1920 × 1080, zero, um, três, cinco e oito presets pessoais, Básico e Avançado, tema escuro em português e claro em inglês | Painéis de 524 px alinhados; editor com 742 px de largura; três presets pessoais inteiros; memória sempre no mesmo lugar e visível; sem rolagem da página |
| 1920 × 1080, estado anterior                                                                                              | Editor com 982 × 374 px; Presets com 448 e 616 px; memória 168 px mais baixa com a lista cheia, como nas capturas do usuário                              |
| 1024 × 768, 1280 × 720 e 1366 × 768, cinco presets                                                                        | Painéis de 524 px alinhados; a página rola                                                                                                                |
| Oito presets, foco no último item e menu aberto pelo teclado                                                              | Contorno e menu inteiros                                                                                                                                  |

### Conferência na janela real

O usuário aprovou o tamanho pelas capturas em 22/12/2026. Este roteiro ainda não foi executado.

| Passo                                                       | Resultado esperado                                              |
| ----------------------------------------------------------- | --------------------------------------------------------------- |
| Estreitar a janela até o mínimo, em Básico e Avançado       | Cinco bandas legíveis; Desfazer, Restaurar e seletor ao alcance |
| Editar um ganho pelo campo e pelo trilho na janela estreita | O valor muda e continua legível                                 |
| Maximizar a janela e criar ou excluir presets               | Os painéis e a memória não se movem                             |
| Avaliar o tamanho do equalizador com a janela maximizada    | Altura e largura agradam                                        |

## REF-025 · Layouts e formatos de teclado

**Automatizado.** `crates/alloy-core/src/keyboard.rs` cobre total de teclas, dimensões, IDs únicos e ausência de sobreposição nos 15 pares, e as diferenças em torno do Enter e do Shift. `tests/vata.test.mjs` exige um desenho para cada combinação dos seletores e confere a precedência da detecção sobre o padrão global. `tests/dom/identity.test.mjs` cobre as opções e a troca de um campo sem alterar o outro. `experimentos/teclado-layouts/gerar_geometrias.py --conferir` compara os 15 pares com o protótipo.

**WebKitGTK 2.52.6, com teclado simulado (22/12/2026).** Página real com IPC simulado, sem o aplicativo Tauri. Capturas fora do Git.

| Cenário                             | Resultado                                                                                   |
| ----------------------------------- | ------------------------------------------------------------------------------------------- |
| 15 pares em Iluminação, 1440 × 900  | Prévia de 864, 702, 612, 612 e 576 px, centralizada; nenhuma legenda mais larga que a tecla |
| 15 pares em Iluminação, 360 px      | Prévia inteira, reduzida na proporção; sem rolagem horizontal                               |
| Preferências do teclado, dois temas | Listas com três layouts e cinco formatos; ISO 65% escolhido aparece em Iluminação           |
| Configurações globais, dois temas   | Textos de ajuda nos dois padrões, sem cortes                                                |

### Conferência na janela real

Executada em 22/12/2026 no computador do usuário, com o commit `76f64e7` e teclado simulado.

- **Aprovado.** As 15 combinações nos dois temas, sem legenda cortada ou sobreposta, e todos os passos do roteiro abaixo.
- **Limites.** Conferida só com o efeito Spectrum e em português. A 360 px, as legendas do ABNT2 Full Size ficam muito pequenas.

| Passo                                                  | Resultado esperado                                               |
| ------------------------------------------------------ | ---------------------------------------------------------------- |
| Personalizar a representação e trocar layout e formato | A prévia de Iluminação muda; o teclado não recebe nenhum comando |
| Fechar e reabrir o Alloy                               | A escolha continua                                               |
| Voltar a Usar padrão global com a detecção ligada      | A prévia volta a ABNT2 Full Size                                 |
| Desligar a detecção e trocar os padrões globais        | A prévia segue os padrões escolhidos                             |

## REF-023 · Sempre exibir

> Substituída pela [REF-073](#ref-073--janela-segue-o-ambiente): a opção e a barra própria saíram. O registro abaixo é histórico.

**Automatizado.** O teste da política em `src-tauri/src/platform/mod.rs` cobre as nove combinações de sessão e preferência, além do Hyprland sem barra própria. `tests/dom/window-controls.test.mjs` cobre a aplicação imediata, a releitura ao mudar o tema e o texto de cada motivo.

**Alloy Dev real, com dispositivos simulados (22/12/2026).** WebKitGTK 2.52.6 no Wayland, com `XDG_CURRENT_DESKTOP=Hyprland`. O Hyprland não rodou no contêiner. O Sway 1.9 sem bordas reproduziu o defeito, porque também promete a decoração e não a desenha; o labwc 0.7.1 serviu para maximizar.

| Cenário                                                  | Resultado                                                                  |
| -------------------------------------------------------- | -------------------------------------------------------------------------- |
| Automático e Ocultar                                     | Sem barra; “O compositor gerencia a janela.”                               |
| Sempre exibir                                            | A barra aparece na hora e continua após reiniciar                          |
| Trocar o tema com a barra visível                        | A barra acompanha                                                          |
| Arrastar pela barra; Fechar                              | Funcionam                                                                  |
| Alternar Ocultar e Sempre exibir com a janela maximizada | A barra some e volta; o Hyprland trata toda janela Wayland como maximizada |
| Janela de 360 × 460 px                                   | Barra inteira, com o botão Fechar                                          |
| Compositor que desenha a própria barra (labwc)           | Uma barra só                                                               |
| Sessão não reconhecida, Sempre exibir e Ocultar          | Sem barra própria; a tela informa o motivo                                 |

Com a barra visível, arrastar a borda da janela não a redimensionou no Sway. No Hyprland o redimensionamento é do compositor.

### Ensaio no Hyprland em 22/12/2026

Hyprland 0.57.2 do computador do usuário, com o commit `9f4254c`, dispositivos simulados e perfil novo.

- **Aprovado.** A barra aparece na hora e após reiniciar, e acompanha os dois temas. Automático e Ocultar ficam sem barra. Fechar e arrastar funcionam.
- **Reprovado.** Maximizar não teve efeito, em janela flutuante ou lado a lado, e o ícone ficou em “restaurar”. Com `WAYLAND_DEBUG`, cada clique enviou `unset_maximized`. A configuração tem `suppress_event = maximize` para todas as janelas, regra que também vem no arquivo de exemplo do Hyprland. O botão foi removido em seguida.
- **Versão final, `e95f897`.** A barra aparece na hora, só com Fechar. Fechar e arrastar funcionam, e os dois temas estão corretos. Ocultar e Sempre exibir se mantêm após reiniciar.
- **Limites.** Automático só foi ensaiado no `9f4254c`. A convivência com um plugin que desenha barras segue sem ensaio, por falta de plugin.

## REF-062 · Texto de Meus presets vazio

**Automatizado.** `tests/dom/equalizer-layout.test.mjs` cobre o texto nos dois idiomas, a troca ao criar o primeiro preset e excluir o último, e a ausência do texto durante o carregamento e na falha.

**WebKitGTK, com IPC simulado (22/12/2026).** Página real do Equalizador, sem o aplicativo Tauri. Capturas fora do Git.

| Cenário                                          | Resultado                                                              |
| ------------------------------------------------ | ---------------------------------------------------------------------- |
| 1440 × 900, zero, um e cinco presets pessoais    | Painéis de 524 px e lista de 136 px em todos; texto no centro da lista |
| 700 px, zero e um preset pessoal                 | Painel de Presets com 436 px nos dois                                  |
| 360 px, português no Básico e inglês no Avançado | Texto inteiro e centralizado, sem rolagem horizontal                   |

## REF-045 · Foto do periférico que não carrega

**Automatizado.** `tests/dom/device-image.test.mjs` cobre `load` com dados incompletos, quadro em branco aceito por `decode()`, pintura só depois do `load`, erro, falta de resposta, todos os modelos com foto nas duas telas, periférico desconhecido ou sem foto, limite de tentativas, reaproveitamento do endereço que funcionou, saída da tela durante a decodificação e independência entre os periféricos. O happy-dom não busca imagens: a carga, a decodificação e os pixels são simulados. O teste `device_image_records_name_the_model_and_refuse_an_unknown_one` cobre os registros.

**WebKitGTK 2.52.6, em 22/12/2026.** Build web real com IPC simulado e falha injetada só na foto do teclado; Home em grade e em lista e Configurações. Capturas fora do Git.

| Cenário                                                       | Resultado                                                                                           |
| ------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `main`, primeira carga incompleta                             | Teclado vazio nas três telas, uma só carga, nenhum erro; headset normal                             |
| Correção, primeira carga incompleta, com erro ou sem resposta | Imagem recuperada na segunda carga (após 5 s, sem resposta) e presente nas três telas               |
| Correção, toda carga incompleta, nos dois temas e a 360 px    | "Imagem indisponível" nas três telas, sem mudar o tamanho dos cartões                               |
| Correção, imagem íntegra, nos dois temas                      | Uma carga, nenhum registro                                                                          |
| Aplicativo Dev compilado com a foto cortada ao meio           | "Image unavailable" na Home; `decode_failed` e `unavailable` no banco                               |
| Correção, nenhuma foto carrega, mais um aparelho sem suporte  | Substituto com o ícone de cada tipo, na grade, na lista e nas Configurações do teclado e do headset |

**Falha original, sem nada injetado (22/12/2026).** Aplicativo Dev compilado, demonstração, perfil novo a cada abertura, três aberturas simultâneas, `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

| Versão                                                  | Resultado                                                                                                                              |
| ------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Antes da correção de origem (primeira versão do PR #83) | Teclado vazio em 4 de 42 aberturas, sem registro                                                                                       |
| Só com a detecção de quadro em branco (build de ensaio) | 3 quadros em branco em 60 aberturas (dois do headset, um do teclado), todos recuperados, com `frame_incomplete` e `recovered` no banco |
| Correção completa                                       | 102 aberturas com o teclado presente e nenhum registro                                                                                 |

### Conferência no computador do usuário em 22/12/2026

WebKitGTK 2.54.4, dispositivos simulados e perfil novo em cada abertura. Medida só na Home em grade, cerca de 1 s depois de a janela aparecer.

| Versão             | Aberturas normais | Com `WEBKIT_DISABLE_DMABUF_RENDERER=1` |
| ------------------ | ----------------- | -------------------------------------- |
| `main` (`ca55bd4`) | 0 falhas em 50    | 0 falhas em 50                         |
| PR #83 (`56c0545`) | 0 falhas em 50    | 0 falhas em 50                         |

- **Aprovado.** Com a correção, teclado e headset apareceram em todas as aberturas, sem nenhum registro. Num build de ensaio, "Imagem indisponível" apareceu certo em grade e em lista, nos dois temas, para aparelho desconhecido, headset sem foto e teclado com endereço inexistente.
- **Limites.** A falha não se repetiu nesse computador nem antes nem depois da correção: o resultado indica ausência de regressão, e a prova da correção é a do WebKitGTK 2.52.6, acima. As Configurações do dispositivo não foram conferidas lá. O commit `c07e6ff`, que traz a `main`, não foi aberto lá.

Se a imagem sumir, abrir **Configurações → Registros do aplicativo** e procurar `image_vata_pro` ou `image_astro_a50`.

## REF-043 · Teclas pressionadas na prévia

**Automatizado.** `tests/dom/pressed-keys.test.mjs` confere, nos 15 pares, que cada tecla desenhada responde a um único `code` (só a Fn fica de fora), os tempos (2,0 s e 600 ms), o recomeço da contagem, a tecla mantida, os campos de texto, o evento não consumido, a ausência de ouvinte com a opção desligada e a opção nas Preferências. No Rust, `highlighting_pressed_keys_…` cobre o padrão, a revisão, a exportação, a importação e a restauração, e `migration_to_highlight_keys_…`, a passagem do schema 7 ao 8.

**Alloy Dev compilado, WebKitGTK 2.52.6 em X11, teclado simulado, em 22/12/2026.** Cada tecla, menos o Esc, foi injetada pelo código físico (evdev), e a tecla acesa foi conferida pelos pixels da prévia. Capturas fora do Git.

| Cenário                                                                  | Resultado                                                    |
| ------------------------------------------------------------------------ | ------------------------------------------------------------ |
| ABNT2 Full Size (escuro) e ISO TKL (claro), 106 códigos em cada          | 105 conferidos; F5 recarrega a interface                     |
| ANSI 60% (escuro), 106 códigos                                           | 106 conferidos; as teclas sem desenho não acendem nada       |
| Linha do tempo nos dois temas, com efeito e com a iluminação apagada     | Acesa, a meio do esmaecimento em 2,3 s e normal em 2,9 s     |
| Animações da interface desligadas                                        | Acesa em 1,75 s e apagada em 2,2 s, sem esmaecer             |
| Preferências do teclado a 360 px, em português (escuro) e inglês (claro) | O interruptor fica à direita, como os seletores              |
| Ligar a opção e abrir o aplicativo com ela já gravada                    | Valor gravado no banco; o destaque funciona desde a abertura |

O Esc ficou fora da varredura: na Iluminação ele volta à Home na hora, e o destaque dele não chega a ser visto. A revisão confirmou esse retorno. O ensaio achou que o WebKitGTK envia `OSLeft` e `OSRight` para o Super, já corrigido.

**Bloco numérico do VATA, 23/12/2026.** O usuário achou a diferença no VATA real: "0" largo e só a tecla ".", enquanto o desenho tinha "." e ",". Testes no Rust (`vata_has_a_double_zero_…`) e no DOM cobrem o desenho próprio, a tecla acesa e os 15 pares genéricos. No Alloy Dev em WebKitGTK/X11, teclado simulado, nos dois temas, o código físico da `NumpadDecimal` acendeu o ".", o do "0" acendeu a tecla larga e o da `NumpadComma` não acendeu nada. Falta repetir no VATA real.

### Conferência da REF-043 no Hyprland do usuário em 22/12/2026

Commit `b5699d9`, Wayland, dispositivos simulados, perfil novo e teclado virtual ABNT2.

| Cenário                                                                                                                          | Resultado                                                     |
| -------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| Opção nas Preferências                                                                                                           | Vem desligada, funciona e continua ligada depois de reiniciar |
| Letras, Ç, acentos e pontuação, setas, Ctrl, Shift, Alt, AltGr, Print Screen e, no bloco numérico, dígitos, "." "," e operadores | Só a tecla certa acende e depois apaga                        |
| Super, dos dois lados                                                                                                            | Acende; o Hyprland não o retém sozinho                        |
| Tempo, medido na tecla A                                                                                                         | Acesa por inteiro até 2,01 s; some em cerca de 2,65 s         |
| Outra janela em foco, ou Configurações por cima                                                                                  | Nada acende                                                   |

- **Aprovado.** Sem falha no que foi verificado.
- **Não verificado lá.** Teclado físico e VATA real, ANSI e ISO, fileira de números, F1 a F12, Esc, Tab, Enter, Espaço, Backspace, travas, bloco de navegação, Enter numérico, Super em combinação, movimento reduzido e o interruptor na janela estreita.

## REF-057 · Lista única em Gravar no headset

**Automatizado.** `tests/dom/slot-memory.test.mjs` cobre a introdução, a ordem e o texto de cada item, o marcador em todos, o caso só com outros slots nos dois idiomas, Cancelar e Gravar tudo. `tests/memory.test.mjs` cobre os valores dos ajustes. O happy-dom não calcula layout.

**WebKitGTK 2.52.6, com headset simulado (22/12/2026).** Aplicativo web completo com IPC simulado, sem o aplicativo Tauri. Capturas fora do Git.

| Cenário                                                         | Resultado                                                                                 |
| --------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| 1100 × 800, Retorno de voz e slot 01, nos dois temas e idiomas  | Diálogo de 296 px de altura, como antes; os dois itens com o mesmo marcador e alinhamento |
| 1100 × 800, só os slots 01 e 02, nos dois temas                 | Dois itens, sem ajustes                                                                   |
| 1100 × 800, três ajustes e dois slots, nos dois temas e idiomas | Lista de 176 px com rolagem; diálogo de 380 px, botões à vista                            |
| 360 × 640, Retorno de voz e slot 01, nos dois temas             | Texto inteiro, sem rolagem                                                                |
| 360 × 460 (janela mínima), dez ajustes e dois slots             | Só a lista rola, até o último item; botões à vista                                        |
| 700 × 300, abaixo do mínimo, doze itens                         | A lista encolhe para 48 px; botões à vista                                                |
| 1600 × 1200, dois itens                                         | Diálogo de 296 px, sem esticar                                                            |
| Teclado, com a lista maior que o espaço                         | Tab chega à lista com contorno, as setas rolam, e o foco inicial continua em **Cancelar** |
| Gravar tudo, em todos os cenários                               | O pedido leva exatamente a lista mostrada                                                 |

A revisão repetiu o fluxo no aplicativo Tauri compilado, com o A50 simulado: slots 01 e 02 pendentes ao gravar o 03. Textos, foco inicial, Esc e Gravar tudo corretos. A simulação não produz ajustes nativos pendentes.

### Conferência da REF-057 no Hyprland do usuário em 22/12/2026

Commit `f81d581`, A50 simulado.

| Cenário                                                                 | Resultado                                           |
| ----------------------------------------------------------------------- | --------------------------------------------------- |
| Gravar o slot 03 com 01 e 02 pendentes                                  | Slot 01 e Slot 02 na lista                          |
| Tela cheia e 420 × 900, nos dois temas; 360 × 640 e 800 × 460, no claro | Diálogo sem esticar; Cancelar e Gravar tudo à vista |
| Esc e Cancelar                                                          | Não gravam                                          |
| Gravar tudo                                                             | Conclui a gravação                                  |

- **Aprovado.** Sem falha no que foi verificado.
- **Não verificado lá.** Retorno de voz, lista rolando, inglês, modo Avançado e o A50 real.
- **Pendência da simulação, fora da REF-057.** No simulado, Gravar tudo grava só o slot pedido. Na bancada do PR #77, o headset gravou também o slot 01.

## REF-056 · Ativar e editar o slot com um clique

**Automatizado, sempre com headset simulado.** `tests/slot-session.test.mjs` cobre o clique que ativa e abre, a edição que chega ao slot certo antes da troca, o botão do headset durante uma edição, um ajuste em andamento e um preset aberto, a troca sem confirmação, com erro ou confirmada só pela releitura, e o bloqueio quando nem a releitura responde. `tests/dom/slot-memory.test.mjs` cobre "Ativando…", o foco no cartão, os avisos, o menu e "Aplicar ao slot" com um preset aberto.

**Aplicativo Dev compilado, WebKitGTK 2.52.6, em 22/12/2026.** Demonstração, sem aparelho. Capturas fora do Git.

| Cenário                                      | Resultado                                                                        |
| -------------------------------------------- | -------------------------------------------------------------------------------- |
| Clicar no slot 01, com o preset ASTRO aberto | "Em uso" e a borda no 01; editor com as bandas dele                              |
| Mudar um ganho e clicar no slot 02           | 01 "Não gravado"; 02 em uso e aberto, no Avançado                                |
| Abrir o preset PRO e aplicar MEDIA pelo menu | "Aplicar ao slot 02"; bandas levadas ao 02, que abre com **Desfazer** disponível |
| Menu do slot em uso                          | **Ativar slot** desabilitado                                                     |

**Chromium, com IPC simulado.** Troca em andamento, falha com e sem releitura, edição desabilitada e troca pelo botão do headset conferidas nos estados da prancha; troca em andamento e falhas nos dois temas, falha também em inglês e a 360 px.

### Conferência da REF-056 no Hyprland do usuário em 22/12/2026

Commit `5b09055`, A50 simulado e perfil novo. Feita pela revisão.

| Cenário                                                               | Resultado                                  |
| --------------------------------------------------------------------- | ------------------------------------------ |
| Clicar em cada cartão, com clique real no 02 e cinco cliques seguidos | Ativa e abre o slot clicado                |
| Editar o 01, ir ao 03 e voltar                                        | A edição do 01 continua                    |
| Menus dos slots e **Aplicar ao slot** com um preset aberto            | Corretos; **Desfazer** reverte a aplicação |
| Básico e Avançado, nos dois temas, em tela cheia e a 420 px           | Sem falha                                  |
| 360 px, só os cartões, no escuro                                      | Sem falha nos cartões                      |

- **Não verificado lá.** Falha na troca, botão do headset, "Ativando…", inglês e o A50 real.
- **Observação anterior à REF-056.** A 360 px, "Simulação" aparece cortado no título da memória. O texto só existe na demonstração.

### Roteiro para o A50

Nenhum passo grava na memória permanente. Substitui os passos 1 e 4 do [roteiro da REF-013/017](#roteiro-de-validação-no-aparelho).

| Passo                                                                                 | Resultado esperado                                                                    |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| 1. Esperar os slots aparecerem e clicar em um slot fora de uso, com som no canal Jogo | "Ativando…", depois "Em uso" no cartão clicado; o som e o editor passam a ser os dele |
| 2. Mudar um ganho e clicar em outro slot                                              | O primeiro fica "Não gravado"; ao voltar a ele, a edição está no editor e no som      |
| 3. Trocar pelo botão do headset, com um slot aberto                                   | Em cerca de dois segundos, "Em uso" e o editor vão para o novo slot                   |
| 4. Repetir com um preset aberto                                                       | Só "Em uso" muda de cartão                                                            |
| 5. Com um preset aberto, **Aplicar ao slot NN**                                       | NN é o slot em uso; o som muda e o slot abre no editor                                |
| 6. Abrir o menu do slot em uso e o de outro                                           | **Ativar slot** desabilitado no primeiro; no outro, faz o mesmo que o clique          |

## REF-060 · Ouvir o preset com um clique

**Automatizado, sempre com headset simulado.**

- **Backend** (`a50_memory.rs`, `a50_read.rs`): devolução com edição não gravada, troca de preset, "Aplicar ao slot", gravação e outros comandos recusados durante a prévia, botão do headset antes e no meio da escrita e da devolução, resposta perdida em cada relatório, registro sem permissão de escrita, encerramento forçado, outro headset, alteração por fora, e a devolução antes de qualquer outra operação ao sair da tela ou fechar.
- **Tela** (`tests/preset-preview.test.mjs`): cliques seguidos, edição durante a prévia, edição do slot ainda a caminho, encerrar no meio da primeira escrita, aplicar e desfazer, clique em cartões, botão do headset, falha ao começar, queda ao encerrar, aplicar ou trocar de slot, headset desligado, recarga e demonstração. `tests/dom/slot-memory.test.mjs` cobre rótulos, botões, aviso, **Restaurar slot** e inglês.

**Aplicativo Dev compilado, WebKitGTK 2.52.6, em 22/12/2026.** Demonstração, sem aparelho. Capturas fora do Git.

| Cenário                                              | Resultado                                            |
| ---------------------------------------------------- | ---------------------------------------------------- |
| Abrir o Equalizador e esperar os slots               | "Lendo a memória…" some; nenhuma prévia começa       |
| Clicar em PRO e em MEDIA                             | "Em prévia" no editor e no slot 02; botões da prévia |
| **Encerrar prévia**                                  | O slot 02 abre com as bandas de antes                |
| **Aplicar ao slot 02**                               | "Não gravado" e **Desfazer** disponível              |
| Prévia sobre essa edição, sair da tela, voltar e ler | A edição não gravada continua no slot 02             |
| Clicar em outro slot durante a prévia                | O slot 02 mantém a edição; o 01 fica em uso          |
| Abrir as Configurações durante a prévia e voltar     | O slot volta ao que era                              |
| Fechar a janela durante a prévia                     | O aplicativo encerra em cerca de 0,1 s               |

**Chromium, com IPC simulado.** Em prévia, interrompida e indisponível; prévia e interrompida nos dois temas, em inglês e a 360 px.

**Tempo das trocas.** Iniciar ou encerrar uma prévia faz 171 consultas ao headset na bancada simulada, contadas pela revisão. O tempo real só pode ser medido no A50, e o ensaio pede para anotá-lo.

**Não simulado.** USB e HID reais, som, suspensão do computador, tempo real de cada troca e o worker completo com um A50. O contêiner não oferece `/dev/uhid`. A devolução ao fechar foi testada nas funções que o worker usa, não com o aparelho.

### Ensaio da prévia no A50

Nenhum passo grava na memória permanente. Antes de começar, anotar as bandas dos três slots. Usar som no canal Jogo.

| Passo                                                             | Resultado esperado                                                                        |
| ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| 1. **Ler memória**, mudar um ganho no slot em uso e clicar em PRO | O som muda; "Em prévia" no editor e no cartão                                             |
| 2. Clicar em MEDIA, em um preset personalizado e mudar um ganho   | O som acompanha cada mudança. Anotar o tempo do primeiro clique e de cada troca           |
| 3. **Encerrar prévia**                                            | Voltam o som e o ganho mudado no passo 1; o cartão mostra "Não gravado". Anotar o tempo   |
| 4. Clicar em PRO e em **Aplicar ao slot NN**; depois **Desfazer** | O slot fica com PRO, "Não gravado"; **Desfazer** traz as bandas do passo 1                |
| 5. Clicar em PRO e sair do Equalizador; voltar e ler              | O som volta ao sair; a leitura mostra o passo 1                                           |
| 6. Clicar em PRO e fechar o Alloy pela janela; abrir e ler        | O som volta ao fechar; nenhum aviso. Anotar o tempo até o aplicativo encerrar             |
| 7. Clicar em PRO e trocar de slot pelo botão do headset           | Em cerca de dois segundos, o editor abre o novo slot; o anterior tem as bandas do passo 1 |
| 8. Clicar em PRO e suspender o computador; retomar e ler          | O slot volta ao passo 1, ou aparece o aviso com **Restaurar slot NN**, que o devolve      |
| 9. Clicar em PRO e desconectar o USB da base; reconectar e ler    | Aviso e **Restaurar slot NN**; nada muda antes do clique                                  |
| 10. Clicar em PRO e encerrar à força (`kill -9`); abrir e ler     | Mesmo resultado do passo 9                                                                |
| 11. Desfazer o ganho do passo 1 e conferir os três slots          | Iguais aos anotados                                                                       |

### REF-060 · Troca pelo botão do headset

**Reprodução no A50, PR #87 em `3763218`, 22/12/2026.**

1. Ler a memória, clicar no cartão 02 (REFERENCE+) e conferir o nome no editor.
2. Ajustar a banda 4 para −7 dB e conferir “Não gravado” no slot 02.
3. Clicar em PRO, confirmar “Em prévia” e tirar o ponteiro da linha sem clicar fora.
4. Apertar uma vez o botão físico de equalização. A prévia terminou, o slot 03 ficou “Em uso” e o 02 manteve “Não gravado”. Nenhum preset estava selecionado. Os três pontos do PRO continuaram visíveis até um clique em uma área vazia.
5. Voltar ao slot 02. O usuário confirmou a banda 4 em −7 dB.

**Regressão visual com dados simulados.** O clique mantinha o foco no nome do preset. Em Chromium, retirar a seleção com esse foco preservado deixava a opacidade do botão em 1. Após a correção, o mesmo estado resulta em 0. O componente PresetMenu foi conferido em Chromium e WebKitGTK 2.54 nos dois temas. Em Chromium, conferir também o botão visível ao passar o ponteiro, navegar com Tab, abrir o menu ou usar uma tela sem hover. O teste de estilos fica em `tests/dom/preset-check.test.mjs`. Repetir no aplicativo recompilado com o botão físico para validar a integração.

### REF-060 · Bancada física da prévia

A50 Gen 4, canal Jogo, 22/12/2026. Passos 1 a 7 no Dev `3763218` e passos 8 a 11 em `2f656fc`. Gravação permanente desabilitada. Duas leituras GET iniciais coincidiram nos três slots, sem diferenças entre os bancos. Slot 02 em uso, banda 4 originalmente em +3 dB. Backup privado fora do Git.

- **1 a 3.** O usuário percebeu a mudança de som em PRO e MEDIA com “Em prévia” e leve atraso. O preset pessoal acompanhou os ganhos após um clique adicional. Ao repetir sem usar Restaurar, Encerrar prévia devolveu a banda 4 a −7 dB e manteve “Não gravado”. Houve relato de estalos nas mudanças maiores, inclusive ao arrastar a banda 3 no Avançado e ao encerrar. Causa indeterminada. Tempos não cronometrados.
- **4 e 5.** Aplicar ao slot 02 encerrou a prévia. Desfazer recuperou −7 dB. Um segundo Desfazer voltou ao padrão. Após refazer a edição e entrar em PRO, o som mudou ao sair para Controles. Ao voltar e ler a memória, o cartão 02 mostrava “Não gravado”, mas PRO permanecia selecionado. O cartão abriu as bandas editadas ao clique.
- **6.** O usuário percebeu mudança sonora ao fechar com PRO em prévia. A leitura posterior coincidiu com o backup inicial. O usuário esclareceu que alterou outra banda na última tentativa. Sem conferência imediatamente antes da prévia, a preservação da edição nesse passo ficou inconclusiva. Repetir com valor confirmado.
- **7.** Após a troca física descrita acima e o retorno ao slot 02, duas leituras confirmaram apenas a alteração temporária da banda 4 (−7 dB ativo e +3 dB gravado). Demais bandas e ajustes nativos verificados iguais ao backup.
- **8.** O sistema suspendeu por 16 segundos com PRO em prévia. Na retomada, apareceu o aviso de interrupção. Após **Restaurar slot 02**, o aviso desapareceu e o cartão 02 mostrou “Em uso” e “Não gravado”. O editor continuou em PRO, com o preset marcado em azul. Ao clicar no cartão 02, o usuário confirmou −7 dB. Recuperação confirmada, seleção visual pendente de revisão.
- **9, com o Alloy aberto: reprovado.** Ao reconectar a base durante PRO, o aplicativo mostrou “Sem resposta” e “Falha na leitura” da bateria, sem oferecer **Restaurar slot 02**. Ocorreu em outra porta e de novo na original. Nas duas vezes, o bloqueio da conexão foi criado 1 a 2 segundos após a enumeração USB. O registro da prévia foi preservado. O erro exato não foi registrado. Hipótese: a primeira consulta ocorre antes de a base inicializar, e uma falha nela bloqueia a conexão até a próxima reconexão. Essa regra de leitura é anterior ao PR #87.
- **9, com o Alloy fechado: aprovado.** Base reconectada na mesma porta e aplicativo aberto mais de 10 segundos depois. A bateria e o aviso apareceram. **Restaurar slot 02** devolveu −7 dB com “Não gravado”.
- **10.** `kill -9` com PRO em prévia. O registro foi preservado. Ao reabrir e ler, o aviso apareceu e o som não mudou antes do clique. **Restaurar slot 02** devolveu −7 dB com “Não gravado”.
- **11.** Com a edição desfeita e o aplicativo fechado, uma leitura GET coincidiu com o backup inicial nos três slots, ativos e gravados, e nos ajustes nativos verificados. Nenhum registro de prévia restante.
- **9, repetido com o Alloy aberto após a correção: aviso exibido.** A primeira consulta passou a esperar após a enumeração USB, inclusive em **Ler memória**. Com 5 segundos (`9706cc2`), a consulta terminou em `Timeout` e a conexão foi bloqueada. Com 20 segundos, a base reconectou sem falha nem bloqueio e **Restaurar slot 02** apareceu, sem reiniciar o aplicativo. O tempo mínimo entre 5 e 20 segundos não foi medido, nem se a demora é da base ou do enlace com o fone. O bloqueio por falha de comunicação não mudou, e o log passa a citar a consulta sem resposta.
  - **Slots iguais ao backup depois: confirmado.** A leitura feita logo após fechar o aplicativo é idêntica à inicial: slot em uso, três slots e ajustes nativos. Nenhum registro de prévia restante.
  - **Devolução dos −7 dB por Restaurar: não confirmada nesta repetição.** O registro da prévia foi apagado, o que sugere que a restauração terminou, mas o valor não foi anotado. Os −7 dB foram confirmados no passo 9 com o Alloy fechado e no passo 10.
- **Estalos sem a prévia, 23/12/2026.** O usuário testou no A50 a main `27ed460`, que não tem a prévia, com trocas de slot e uma edição ao vivo, e o estalo continuou. A prévia não é a causa única. O usuário acha que vem do próprio fone; não comprovado. Falta apertar o botão do headset com o Alloy fechado.
- **Repetição:** os pontos inconclusivos e as correções foram conferidos depois, na [repetição no A50](#ref-060--repetição-no-a50).

### REF-060 · Correções depois da bancada

Com headset simulado; o resultado no aparelho está na [repetição no A50](#ref-060--repetição-no-a50). `tests/preset-preview.test.mjs`: **Restaurar slot** abre o slot em uso e, se falhar, não troca o que está aberto; voltar à tela, ou encerrar a prévia com a janela oculta, abre o slot em uso; um preset que não tocava, ou escolhido depois, continua aberto; com a prévia interrompida, o editor espera a restauração. `tests/dom/slot-memory.test.mjs`: **Novo preset**, **Duplicar** e **Importar** tocam uma única vez, com ou sem outra prévia, e só selecionam quando o headset não aceita alterações. Sem cada correção, o teste correspondente falha.

No aplicativo Dev compilado, com WebKitGTK: voltar de Controles depois de uma prévia e ler a memória abre o slot 02; duplicar PRO deixa a cópia "Em prévia".

### REF-060 · Repetição no A50

A50 Gen 4, na noite de 22/12/2026, no Dev `0f6c98d`. Os seis passos foram feitos por um roteiro automático na tela do usuário, que só retirou e recolocou o USB. Gravação permanente desabilitada e backup dos slots feito às 21h55. Slot 02 em uso, banda 4 gravada em +3 dB.

| Passo                                                                                                 | Resultado                                                                                                                                                            |
| ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Mudar a banda 4 para −7 dB, conferir o valor, clicar em PRO, fechar o Alloy, abrir e ler           | **Aprovado.** Fechar durante a prévia levou 3,9 s. Os −7 dB foram lidos no headset com o Alloy fechado e apareceram na tela ao reabrir. Resolve o passo 6 da bancada |
| 2. Clicar em PRO, ir a Controles, voltar e ler                                                        | **Aprovado.** O editor abriu o slot 02 em −7 dB, sem outro clique. O registro da prévia levou cerca de 4 s para ser apagado                                          |
| 3. Duplicar PRO e mudar um ganho da cópia                                                             | **Aprovado na tela.** A cópia tocou ao ser criada e aceitou a edição. Os registros não provam que o ganho editado chegou ao headset                                  |
| 4. Clicar em PRO, desconectar o USB da base com o Alloy aberto, reconectar, esperar 20 segundos e ler | **Aprovado.** USB fora por 16 s, sem bloqueio da conexão. O aviso e **Restaurar slot 02** apareceram. O aplicativo voltou à Home ao reconectar                       |
| 5. **Restaurar slot 02** e, antes de desfazer a edição, ler os slots                                  | **Aprovado.** O editor abriu o slot em −7 dB, confirmados por nova leitura. Resolve o valor não confirmado no passo 9 da bancada                                     |
| 6. Desfazer a edição, fechar o Alloy e ler os slots                                                   | **Aprovado.** Três slots, ativos e gravados, e ajustes nativos iguais ao backup                                                                                      |

- **Som:** o usuário confirmou que mudou ao entrar a prévia e voltou ao normal no fim. Ele não comentou o ganho editado na cópia do passo 3.
- **Limite do passo 5:** o slot já estava em +3 dB antes de restaurar, provavelmente porque a base perdeu energia. Restaurar sobre PRO ainda ativo não foi repetido no `0f6c98d`. Na primeira bancada, o passo 10 (`kill -9`) devolveu os −7 dB, e o código Rust da prévia não mudou desde `4aab30b`.
- **Leitura durante a devolução:** `5287e9c` acrescenta só testes, com headset simulado: ler a memória antes de a devolução terminar, e ir a Controles e voltar, abrem o slot em uso.

## REF-058 · Gravar os ajustes do headset sozinho

**Automatizado, sempre com headset simulado.**

- **Regra da espera** (`settings_save.rs`): contagem, recomeço a cada mudança, volta ao valor gravado, slot ou prévia que surge durante a espera, pendência encontrada, headset desligado, falha, falta de confirmação e gravação desabilitada.
- **Gravação** (`a50_memory.rs`, `save_preflight.rs`): um único `SAVE_VALUES`, com os três slots como estavam; slot pendente antes; slot alterado depois do registro e logo antes do envio; uma edição em cada um dos mais de cem pedidos que antecedem o envio; prévia ativa, interrompida ou achada em disco; e cada forma de falhar.
- **Worker** (`a50_read.rs`): edições pedidas antes passam na frente, o pedido do usuário vale só para a mesma lista e conexão, nada além de `SAVE_VALUES` é autorizado, sair antes do envio cancela e sair depois conclui as leituras.
- **Tela** (`tests/dom/settings-save.test.mjs`): textos e botões de cada estado, lista de pendências, as duas telas, gesto em volume do sistema durante a gravação, gesto que adia a espera e inglês.

**O que mudou na simulação.** Os ajustes nativos simulados agora ficam pendentes até uma gravação, e a gravação simulada leva tudo o que estiver pendente, como a bancada mediu: antes, gravava só o slot pedido. Cenários novos em `ALLOY_ASTRO_DEMO`: `unsaved`, `save_failure`, `save_unconfirmed`, `save_disabled` e `save_firmware`. A gravação simulada leva 1,9 s.

**Aplicativo Dev compilado, WebKitGTK 2.52.6, em 22/12/2026.** Demonstração, sem aparelho. Capturas fora do Git.

| Cenário                                                              | Resultado                                                                 |
| -------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| Segurar o Retorno de voz por 7 segundos                              | Nada é gravado enquanto o botão do mouse está apertado                    |
| Soltar em 35%                                                        | "Não gravado"; depois de 5 segundos, "Gravando…" e "Gravado", que some    |
| Mudar o Retorno de voz e, antes dos 5 segundos, uma banda do slot 01 | Nada é gravado; Controles pede para gravar ou restaurar o slot 01         |
| Volume dos alertas com falha simulada                                | "Tentar novamente"; a nova tentativa mostra "Gravando…" e a falha de novo |

**Chromium, com IPC simulado.** Todos os estados nos dois temas, a lista de pendências e a janela de 360 px.

**Não simulado.** USB e HID reais, tempo real da gravação, desligamento do headset e o worker completo com um A50.

### Ensaio da gravação automática no A50

O usuário autorizou estas **cinco gravações** uma única vez, em 22/12/2026. Um roteiro automático conduz o ensaio na tela dele, só depois do ok dele, e ele apenas desliga e liga o headset nos passos 2, 6 e 8. Feito com uma versão de teste, antes do merge, na base `40372.43` e no fone `39964.43`. Cada gravação leva tudo de uma vez. O canal Dev exige `ALLOY_ASTRO_HID_READ=read-only`, `ALLOY_ASTRO_HID_NATIVE=enabled`, `ALLOY_ASTRO_EQ_READ=validation`, `ALLOY_ASTRO_EQ_WRITE=enabled` e `ALLOY_ASTRO_EQ_SAVE=enabled`.

**Antes:** fechar outros programas do headset e não mexer em Dolby, brilho e desligamento automático desde que ele foi ligado. Ler a memória, confirmar que não há pendência e anotar os três slots, o slot em uso e os três ajustes. O ensaio edita só o slot em uso e não troca de slot. Cada gravação deixa um par de registros `save_values` em `astro-eq-recovery/`, que serve para contá-las.

| Passo                                                                                                      | Resultado esperado                                                                                                                  | Gravação |
| ---------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | -------- |
| 1. Mudar só o Retorno de voz e esperar                                                                     | Uma única gravação, o valor gravado e os três slots iguais                                                                          | 1        |
| 2. Desligar e ligar o headset                                                                              | O valor ficou e os slots não mudaram                                                                                                |          |
| 3. Mudar Retorno de voz, Noise Gate e Volume dos alertas, com menos de 5 segundos entre eles               | Uma única gravação com os três                                                                                                      | 2        |
| 4. Alterar uma banda do slot em uso, mudar o Retorno de voz e esperar 15 segundos; depois restaurar o slot | Nada é gravado durante os 15 segundos; com o slot restaurado, o ajuste é gravado sozinho e o slot fica como antes                   | 3        |
| 5. Repetir a alteração do slot e do Retorno de voz e gravar pelo botão                                     | Os dois gravados e os outros dois slots iguais                                                                                      | 4        |
| 6. Mudar o Retorno de voz e desligar o headset antes de 5 segundos; ligar                                  | Nada foi gravado. Anotar o valor ativo: o anterior, com o aviso de que voltou, ou o novo, com "Não gravado" e **Gravar no headset** |          |
| 7. Devolver primeiro o slot em uso e depois os três ajustes aos valores anotados e gravar pelo botão       | Tudo como no início                                                                                                                 | 5        |
| 8. Desligar e ligar o headset e ler a memória                                                              | Slots, slot em uso e ajustes iguais aos anotados                                                                                    |          |

**O roteiro confere sozinho:** o par de registros de cada gravação, com o valor gravado e os três slots; a ausência de registro novo nos passos 4 e 6; a duração de "Gravando…"; e, no fim, slots, slot em uso e ajustes iguais aos anotados.

**Passo 6, para não gastar uma gravação a mais.** Se o headset ainda estiver ligado 3 segundos depois da mudança, o roteiro devolve o Retorno de voz ao valor gravado, o que cancela a espera, e só então repete o passo. Se mesmo assim houver gravação, parar: a quinta é a que devolve tudo no passo 7.

Parar, sem repetir, se uma gravação não for confirmada ou se um slot mudar sem ter sido pedido. O ensaio não mede o desgaste da memória nem confere Dolby, brilho e desligamento automático.

**Executado em 23/12/2026, no `8a02be2`.** A conferência simulada passou antes. O roteiro parou no passo 6; os passos 7 e 8 rodaram depois, com novo ok do usuário. Cinco gravações no total, todas confirmadas: a autorização está esgotada, e qualquer outra gravação pede uma nova.

| Passo | Resultado                                                                                                                                                                                                                                                                                 |
| ----- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 a 5 | **Aprovados.** Quatro gravações                                                                                                                                                                                                                                                           |
| 6     | **Não passou como estava escrito.** Retorno de voz de 4% para 5%, headset desligado pelo botão antes da gravação e religado cerca de 16 s depois. Nada foi gravado, como esperado. O valor ativo continuou em 5%, e não em 4%; o aplicativo mostrou "Não gravado" e **Gravar no headset** |
| 7 e 8 | **Aprovados.** Quinta gravação. Slots, slot em uso e ajustes iguais ao backup, gravados e ativos, também depois de desligar e ligar o headset                                                                                                                                             |

- **Tempos:** a gravação automática começou de 4,9 a 5,1 s depois da última mudança. "Gravando…" durou de 3,3 a 3,5 s nas cinco gravações.
- **Não verificado:** Dolby, brilho e desligamento automático, que o Alloy não lê, e o headset desligado bem no limite dos 5 segundos. No passo 6, o desligamento foi percebido 4,2 s depois da mudança.
- **Expectativa corrigida:** o passo 6 previa a volta do valor anterior, a partir da [bancada da REF-013/017](#bancada-das-refs-013-e-017-18122026). Naquele ciclo, porém, o fone foi desligado e a base reconectada, e os ajustes não gravados se perderam. Não há registro anterior de desligar só o fone com um ajuste pendente.
- **Hipótese, sem prova:** o valor não gravado ficaria na base e só se perderia quando ela perde energia. Os dois resultados são compatíveis com isso, mas falta reconectar só a base, com o fone ligado e um ajuste pendente.

### Retomada da gravação quando o headset volta

**Automatizado, sempre com headset simulado** (`settings_save.rs` e `a50_read.rs`):

- o headset volta com o mesmo valor pendente: uma espera inteira de 5 segundos, contada da volta, e uma única gravação;
- volta com outro valor, com outro ajuste pendente ou com uma pendência que já não era do Alloy: espera o botão;
- volta com um slot alterado: as leituras da tentativa o encontram e nada é gravado;
- volta depois de uma gravação que falhou: nada é repetido sozinho;
- duas tentativas seguidas sem alcançar o headset: não há uma terceira sem o usuário.

**Teste no A50.** Autorizado pelo usuário em 23/12/2026, só para esta vez. Usa **duas gravações**: a retomada e a devolução do valor original. Com backup antes, sem outro programa do headset aberto e com o roteiro automático; o usuário só desliga e liga o headset. Com a gravação, valem as [mesmas condições do ensaio](#ensaio-da-gravação-automática-no-a50).

| Passo                                                                                                                                     | Resultado esperado                                                                            | Gravação |
| ----------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | -------- |
| 1. Mudar o Retorno de voz em 1 ponto, desligar o headset antes de 5 segundos, contar até 10 e ligar                                       | "Não gravado" ao voltar e, 5 segundos depois, uma única gravação; os três slots iguais        | 1        |
| 2. Mudar uma banda do slot em uso e depois devolver o Retorno de voz ao valor do backup; desligar e ligar o headset e esperar 15 segundos | Nada é gravado enquanto o slot estiver alterado; o Alloy pede para gravar ou restaurar o slot |          |
| 3. Restaurar o slot e esperar                                                                                                             | Uma única gravação; slots e ajustes iguais ao backup                                          | 2        |

No passo 1, se o headset ainda estiver ligado 3 segundos depois da mudança, devolver o valor e repetir, como no passo 6 do ensaio. No passo 2, a ordem importa: com o slot já alterado, a mudança do Retorno de voz não inicia contagem. Se a edição do slot se perder ao desligar, o Alloy grava o valor do backup já nesse passo: anotar, conferir os slots e encerrar, sem uma terceira gravação. Parar se houver qualquer gravação a mais.

**Executado em 23/12/2026, no `231f288`: aprovado nos três passos.** Duas gravações no total, as duas autorizadas; qualquer outra pede nova autorização.

| Passo | Resultado                                                                                                                                                                                                                                                                          |
| ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | **Aprovado.** Retorno de voz de 0% para 1%. Desligamento percebido 3,4 s depois da mudança; o headset voltou 31 s depois, com "Não gravado". "Gravando…" começou 5,0 s depois da volta e durou 3,5 s. Uma gravação confirmada, sem outra nos 8 s seguintes, e os três slots iguais |
| 2     | **Aprovado.** Banda 4 do slot 02 de +3 para +2 dB, sem gravar, e Retorno de voz de volta a 0%. Depois de 30 s desligado e 15 s da volta, nada foi gravado; a tela mostrava "Grave ou restaure o slot 02 para gravar este ajuste."                                                  |
| 3     | **Aprovado.** Com o slot restaurado, "Gravando…" começou 5,0 s depois e durou 3,4 s. Uma gravação confirmada, sem outra nos 8 s seguintes. Valores gravados e ativos iguais ao backup: slot 02 em uso, Retorno de voz 0%, Noise Gate Casa e alertas 35%                            |

- **Edição de slot não gravada:** medido pela primeira vez que ela sobrevive a desligar e ligar só o fone, com a base ligada. Uma observação.
- **Não verificado:** Dolby, brilho, desligamento automático e a perda de energia da base com um ajuste pendente.
- **Condição do teste:** havia outra sessão de usuário aberta em segundo plano no computador. Não deu para ver se algum navegador dela usava o headset, mas nada mudou sem ter sido pedido.
- **Não testado no aparelho:** a volta depois de uma falha, com outro ajuste pendente ou com uma prévia pendente, coberta só com headset simulado.

## REF-063 · Estalos ao mudar a equalização

**Automatizado, sempre com headset simulado.** `memory.rs` cobre a ordem das escritas entre os cinco presets de fábrica e o REFERENCE+, o ajuste ao vivo de uma banda, a banda em 0 dB, a quantidade de leituras e a mudança externa no meio do lote. `a50_bench.rs` percorre a comparação abaixo inteira no headset simulado, sem `SAVE_VALUES`, a restauração depois de uma resposta perdida em três pontos e a recusa de restaurar sem o backup daquele headset.

Contagem pelo planejador real, nas 30 trocas entre esses seis conjuntos de bandas. "Audível" é o comando que muda a resposta calculada:

| Por troca                                             | Antes   | Depois  |
| ----------------------------------------------------- | ------- | ------- |
| Comandos audíveis, média e máximo                     | 4,6 e 6 | 2 e 2   |
| Comandos, média e máximo                              | 5,1 e 6 | 6,1 e 7 |
| Consultas entre a primeira e a última mudança, máximo | 325     | 198     |

### Comparação de ouvido no A50

Sem gravação na memória e sem microfone: João Pedro previu que medir pelo microfone do headset não funcionaria bem. Exige autorização, Alloy fechado e slots sem "Não gravado". O roteiro guarda um backup, compara tudo no fim e para na primeira dúvida.

```sh
python3 diagnosticos/astro_eq_acustica/estalo.py --preparar          # só compila, sem headset
python3 diagnosticos/astro_eq_acustica/estalo.py <diretório privado novo> <slot em uso>
python3 diagnosticos/astro_eq_acustica/estalo.py --botao             # à parte: botão do headset, sem HID
python3 diagnosticos/astro_eq_acustica/estalo.py --restaurar <diretório da comparação interrompida> <slot em uso>
```

1. **Comparação, cerca de 3 minutos.** São cinco rodadas com um tom contínuo. Em cada uma, o slot em uso vai do PRO a outro preset de fábrica e volta, em A e de novo em B: uma vez com a ordem antiga dos comandos e outra com a nova, em sorteio. A pergunta é uma só: em qual estalou menos. O sorteio só aparece no fim. Para usar uma música no lugar do tom, passar o arquivo depois do slot.
2. **Botão, com o Alloy fechado.** Apertar o botão de equalização até voltar ao slot inicial, com o tom e depois em silêncio, e dizer se estala.

| Resultado                                   | O que decide                                                                  |
| ------------------------------------------- | ----------------------------------------------------------------------------- |
| Ordem nova escolhida nas cinco rodadas      | A mudança reduz os estalos; por acaso, uma escolha unânime sairia 1 vez em 16 |
| Escolhas divididas, "igual" ou ordem antiga | A redução não fica comprovada; manter ou não a mudança é escolha do usuário   |
| Botão estala com o tom                      | O headset também estala sozinho, e o Alloy não alcança esse estalo            |
| Botão estala em silêncio                    | O estalo não vem só do som tocado; baixar o volume durante a troca não basta  |

Durante a comparação, não tocar outro som nem apertar o botão do headset, que a interrompe. Ctrl+C cancela: a bancada termina a troca em curso, devolve o slot e sai. O `--restaurar` só serve para uma comparação que não devolveu o slot: exige o diretório dela e não escreve nada se os slots gravados diferirem do backup.

**Limites.** A comparação não mede o tamanho do estalo, nem se ele cresce com o salto de ganho.

#### Resultado no A50 · 23/12/2026

Executado no `73faacd`, com autorização de João Pedro, que ouviu e respondeu. Nada foi gravado na memória, e os slots e ajustes terminaram iguais ao backup.

| Rodada | A      | B      | Estalou menos |
| ------ | ------ | ------ | ------------- |
| 1      | nova   | antiga | nova          |
| 2      | antiga | nova   | nova          |
| 3      | antiga | nova   | nova          |
| 4      | nova   | antiga | nova          |
| 5      | nova   | antiga | nova          |

- **Troca de preset:** a ordem nova estalou menos nas cinco rodadas. Por acaso, uma escolha unânime sairia 1 vez em 16. Entre o primeiro e o último comando de cada troca, ela levou cerca de 1,1 s, contra 1,9 s da antiga.
- **Botão do headset, com o Alloy fechado:** estalou com o tom e não estalou em silêncio. O headset também estala sozinho quando há som tocando, e o Alloy não alcança esse estalo.
- **Relato a confirmar:** a transcrição automática de uma ligação, sem conferência, registra que, com o tom, o botão só estalou do slot 2 para o 3, e não do 1 para o 2. Se for assim, o estalo depende de quais slots são trocados, talvez da diferença entre as bandas. É hipótese.
- **O que isso não prova:** que o estalo sumiu, nem a causa dele. A ordem nova foi a que estalou menos, não a que não estalou. Foram uma pessoa, um tom e um par de presets. A rodada 1 foi repetida uma vez, com o mesmo sorteio. Havia Spotify e mpv tocando antes do teste, e não se conferiu se foram pausados.

## REF-012 e REF-016 · Leitura automática e ativação de slots

**Automatizado, sempre com headset simulado.**

- **Leitura ao abrir** (`tests/dom/slot-memory.test.mjs`): uma única leitura, sem clique e só depois de o backend saber que o Equalizador está aberto; "Lendo…" e "—" enquanto não há resposta; **Ler memória** só depois de falha; nova tentativa a cada 10 segundos com o headset fora de alcance; nova leitura ao voltar à janela; nenhuma leitura com acesso negado.
- **Ativação** (`a50_memory.rs`): com a sessão reaberta e a memória igual, a troca segue com um único relatório; com um ganho ou o slot em uso alterados por fora, nada é enviado, nem na segunda tentativa; sem leitura anterior ou com o headset desligado, nada é enviado. Com a correção desligada, dois desses testes falham.
- **Fila** (`a50_read.rs`): fechar e reabrir a tela depressa põe a nova leitura na fila, em vez de recusá-la.
- **Conflito real** (`tests/slot-session.test.mjs`): a troca pelo botão do headset aparece como "O headset mudou de slot antes da troca", com o slot em uso.

**No aplicativo aberto, em simulação** (Build Dev, WebKitGTK sob Xvfb, em inglês, 23/12/2026). Abrir o Equalizador mostrou os três slots sem clique. Minimizar, voltar e clicar logo em outro slot trocou o slot nas três tentativas, sem aviso. Sair e voltar à tela releu os slots. A simulação não passa pela interface HID: a correção da REF-016 está provada pelos testes de `a50_memory.rs`, não por este ensaio. As telas de leitura, falha, conflito e 360 px foram vistas no Chromium, nos dois temas, com respostas simuladas.

**Não verificado.** No A50, a volta da janela com a tela aberta: a reabertura foi feita pela bancada, com a mesma sessão de memória.

### Ensaio das REFs 012 e 016 no A50

Exige autorização, Alloy fechado, headset ligado e nenhum slot com "Não gravado". Nada é gravado na memória permanente. O roteiro muda só o slot em uso, guarda um backup antes e compara os slots e os ajustes no fim.

```sh
python3 diagnosticos/astro_eq_acustica/slots.py --preparar                        # só compila, sem headset
python3 diagnosticos/astro_eq_acustica/slots.py <diretório privado novo>          # as duas partes
python3 diagnosticos/astro_eq_acustica/slots.py --simular <diretório novo>        # a parte 1, sem headset
python3 diagnosticos/astro_eq_acustica/slots.py --restaurar <diretório da parte 1 interrompida>
```

| Parte                                                                                                             | Quem faz                   | Resultado esperado                                                                    |
| ----------------------------------------------------------------------------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------- |
| 1. Leitura ao abrir e seis trocas de slot, cada uma logo depois de reabrir a interface HID, com a leitura vencida | Script, menos de um minuto | Leitura igual ao backup, com o tempo; as seis trocas confirmadas, com um comando cada |
| 1. Uma troca feita por fora com a sessão ausente                                                                  | Script                     | O pedido seguinte é recusado como conflito, sem nada enviado                          |
| 2. O Alloy Dev aberto só para leitura, com perfil à parte; abrir o Equalizador                                    | Usuário, uma resposta      | Os três slots aparecem sem clique                                                     |
| 2. Desligar o headset, esperar e ligar de novo                                                                    | Usuário, uma resposta      | Os slots voltam sozinhos                                                              |

A parte 1 usa a mesma sessão de memória do aplicativo sobre o HID real, mas não a janela: a reabertura é feita pela bancada. Com Ctrl+C, com o terminal fechado ou com o roteiro encerrado à força, a bancada devolve o slot e termina; os três casos foram ensaiados com o headset simulado. Se a própria bancada for encerrada, ou se o headset sumir no meio, `--restaurar` devolve o slot e não escreve nada se os slots diferirem do backup.

#### Resultado no A50 · 23/12/2026

Executado à noite, com autorização de João Pedro, no `de0ca3c`, que junta o `0916f43` à REF-064 ("Conectando…"). A sessão de memória, a bancada e o `slots.py` são iguais nos dois. A tela já tinha o aviso da REF-064, então os resultados dela valem para a junção. Nada foi gravado na memória, e o headset terminou igual ao início.

| Verificação                                           | Resultado                                |
| ----------------------------------------------------- | ---------------------------------------- |
| Seis trocas de slot logo após reabrir a interface HID | Confirmadas, em 2,6 a 2,9 s cada         |
| Pedido depois de uma troca feita por fora             | Recusado como conflito, sem nada enviado |
| Slots ao abrir o Equalizador, com a base livre        | Aparecem sozinhos                        |
| Slots ao desligar e ligar o headset                   | Voltam sozinhos                          |
| Slots depois de reconectar a base                     | Voltam sozinhos                          |

- **Primeira tentativa da tela: falhou.** Os slots não apareceram ao abrir nem ao religar o headset, e o painel mostrou "Leitura da memória indisponível". A base estava com um bloqueio de segurança criado às 12h02 do mesmo dia, horas antes do ensaio, e nesse estado a leitura não é feita. Reconectar o USB liberou a base, sem criar outro bloqueio, e os slots voltaram.
- **Segunda tentativa, com a base livre: passou.** Os três slots vieram sozinhos ao abrir, com REFERENCE+ em uso, e ao religar o headset.
- **Causa do bloqueio: desconhecida.** O motivo só é escrito no terminal e não ficou guardado. O registro do sistema sugere que o Alloy foi aberto dois segundos antes, sem prova. Pendência na [REF-068](docs/NOTAS-USO.md#ref-068--guardar-e-mostrar-o-motivo-do-bloqueio-de-segurança-do-a50).
- **Não registrado aqui:** o tempo da leitura ao abrir e o tempo individual de cada troca, só a faixa acima.

## REF-068 · Motivo do bloqueio de segurança do A50

Validação de 24/12/2026, só automatizada. Nenhum aparelho foi usado. A regra do bloqueio, os arquivos dele e a tela não mudaram.

O primeiro motivo de cada conexão bloqueada entra uma vez em **Configurações → Registros do aplicativo**, com o componente `a50_usb_block`. Os registros duram 30 dias, até 256 entradas, e entram na exportação de diagnóstico. Stable e Dev têm registros separados.

| Código                   | Significado                                                                                                                      |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| `<operação>_<falha>`     | Falha de comunicação que criou o bloqueio                                                                                        |
| `<operação>_interrupted` | Escrita interrompida, ou gravação sem desfecho registrado                                                                        |
| `not_armed`              | O bloqueio preventivo foi gravado só em parte: a escrita foi recusada, mas a base ficou bloqueada                                |
| `not_removed`            | A operação terminou bem, mas o bloqueio preventivo não pôde ser removido                                                         |
| `already_blocked`        | Base conectada já bloqueada, sem causa vista por este processo: escrita cortada pelo fim do Alloy, falha anterior ou outro canal |

Operações: `poll` (consulta periódica), `setting` (ajuste ao vivo), `memory_read`, `memory_change` (slot, bandas ou prévia) e `memory_save`. Falhas mais prováveis: `timeout`, `partial`, `malformed` e `disconnected`. Esta última também aparece ao puxar o cabo da base durante uma consulta e entra como informação, não como aviso.

**Automatizado** (`a50_read.rs` e `safety/block_log.rs`):

- Uma falha na consulta grava `poll_timeout` uma única vez, mesmo com novas verificações, e o arquivo do bloqueio continua vazio.
- Outro canal que encontra o mesmo bloqueio grava só `already_blocked`, também uma vez.
- O bloqueio de uma conexão antiga e uma raiz de segurança ainda não preparada não geram registro.
- Uma recusa antes do envio não bloqueia e não gera registro.

**Não verificado.** Um bloqueio real no A50 e a entrada correspondente na tela. Provocar a falha no aparelho não faz parte desta entrega. Se o Alloy for encerrado no instante da falha, o motivo pode se perder, e a próxima abertura mostra `already_blocked`.

## REF-068 · Stable e Dev juntos e consulta sem resposta

Validação de 26/12/2026, só com A50 simulado: um pseudoterminal no lugar do `/dev/hidraw0`, um `/sys` de umockdev e os aplicativos compilados, na mesma conta e com a mesma raiz de segurança. Só nesta compilação, o fingerprint do descritor foi trocado pelo do simulador. Nenhum aparelho foi usado.

| Situação                                                                                                                                       | Resultado                                                    |
| ---------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Stable e Dev abertos com menos de 1 s de diferença, oito vezes (quatro com a 0.2.0, quatro com a `dcbccd5`), encerrados com SIGTERM ou SIGKILL | Nenhum bloqueio; todas as consultas respondidas              |
| Headset desligado ao abrir a 0.2.0                                                                                                             | Só a consulta de estado; nenhum bloqueio                     |
| A base diz que o headset está ligado, mas ele não responde, 0.2.0                                                                              | Bloqueio 1,84 s depois de abrir                              |
| O mesmo, `dcbccd5`                                                                                                                             | Bloqueio 1,35 s depois de abrir, `HeadsetMajor` sem resposta |

O tempo é o da abertura mais o limite de 1,2 s da consulta. Uma falha em qualquer consulta da abertura daria um tempo parecido, então a medida não diz qual falhou em 23/12/2026. Os tempos são de uma medida cada, em compilação de depuração.

**Bloqueio preventivo de outro canal** (`a50_read.rs`, `safety.rs`):

- `the_armed_block_of_the_other_channel_is_not_read_as_a_quarantine` falha sem a correção: abrir o Alloy, ou usar outro aparelho, durante uma escrita do outro canal deixava o A50 bloqueado até reabrir.
- `the_block_left_by_the_other_channel_is_a_quarantine_once_its_lock_is_free` confirma que a escrita interrompida continua bloqueando.

**Não verificado.** O A50 real e a escrita simultânea pelas duas janelas; esse caso só passou em teste automatizado.

**Bloqueio retirado durante a leitura** (`safety.rs`): se o outro canal retirava o bloqueio entre a listagem e a leitura do arquivo, a leitura inteira falhava e esse canal recusava todos os aparelhos. A revisão reproduziu isso com dois processos. Um bloqueio que sumiu agora é ignorado; um registro de recuperação que some continua sendo falha (`a_block_lifted_after_the_listing_is_not_a_storage_failure`).

**Gravação no mouse em curso** (`dex_save.rs`): a mesma regra vale para o DEX. Durante a gravação, outro processo encontra o mouse em uso, e não bloqueado; se o Alloy cair no meio, a trava do dispositivo se solta e o bloqueio conta. `the_backup_and_the_block_exist_before_the_write_and_only_a_known_end_lifts_it` cobre os dois momentos.

## REF-068 · Aviso de base bloqueada

Protótipo aprovado pelo usuário em 26/12/2026. Regra em [NOTAS-USO.md](docs/NOTAS-USO.md#ref-068--guardar-e-mostrar-o-motivo-do-bloqueio-de-segurança-do-a50).

**Automático.** Os testes Rust cobrem a publicação do bloqueio, o fim dele, o bloqueio de outra conexão e os registros ilegíveis, que mantêm o aviso próprio. Os testes de DOM cobrem Controles, Configurações e o Equalizador, em português e em inglês, a base desconectada e a base liberada na mesma conexão.

**Simulação.** `ALLOY_SIMULATION_SCENARIO=present ALLOY_ASTRO_DEMO=blocked` abre o Alloy com a base bloqueada. Em 26/12/2026, o aplicativo Dev compilado foi conferido no WebKitGTK, nos dois temas: Controles, Configurações e Equalizador. O mesmo aplicativo, com o A50 simulado sem responder ao abrir, criou o bloqueio de verdade e mostrou o aviso nas três telas, só no tema claro.

**Não verificado.** O aviso com o A50 real, inclusive sumir ao reconectar a base. Não provocar o bloqueio de propósito: conferir quando ele acontecer.

## REF-050 · Controles do mouse DEX

No mouse real: [leitura do DEX](#leitura-do-mouse-dex-pelo-app), [ajuste ao vivo](#ajuste-ao-vivo-do-mouse-dex-pelo-app) e [gravação](#gravação-no-aparelho--26122026).

- **Núcleo** (`crates/alloy-core/src/dex/`): imagem do setor, CRC, faixas e passos do DPI, o que pode ser gravado por transporte e a sessão (ajuste, escolha de nível, gravação parcial, falha, falta de confirmação e volta ao onboard).
- **Shell** (`src-tauri/src/inventory/dex.rs`): cenários, revisão, instância trocada e bloqueio.
- **Tela** (`tests/dex.test.mjs`, `tests/dom/dex.test.mjs`): níveis, eixos, LOD, taxa, estados do botão, teclado e inglês.
- **Roteiro da bancada** (`diagnosticos/logitech-dex/test_niveis.py`): sequência inteira, retomada, falha, interrupção e restauração com um mouse em memória. Em 25/12/2026 o executor também rodou inteiro contra um mouse simulado no Linux, com nós, permissões e terminal reais; nada rodou no aparelho.

A demonstração usa `ALLOY_SIMULATION_SCENARIO=present` e, opcionalmente, `ALLOY_DEX_DEMO`: `receiver` (padrão), `cable`, `disconnected`, `no_response`, `change_failure`, `save_failure`, `save_unconfirmed`, `low_battery`, `idle`, `released` e `read_only`.

**Aplicativo Dev compilado, WebKitGTK, em 23/12/2026.** Demonstração. A tela a 1440 × 900 foi conferida nos dois temas; os demais estados, em um deles. A volta ao onboard (`idle`) só tem teste automático. Capturas fora do Git.

| Cenário                                 | Resultado                                                                 |
| --------------------------------------- | ------------------------------------------------------------------------- |
| 1440 × 900 com o Ajuste avançado aberto | Tudo cabe sem rolar; o cartão Sensor não se move                          |
| 1024 × 720 e 400 × 900                  | Sem corte; os cartões e os níveis quebram em linhas                       |
| Mudar o DPI do nível 1                  | Vale na hora; "Não gravado" no nível e ao lado do botão                   |
| Mudar o DPI do nível 3                  | "Não gravado", botão desabilitado e dica "Operação em validação."         |
| Gravar, falhar e não confirmar          | "Gravando…" e o resultado; sem confirmação, os controles ficam bloqueados |
| Cabo e sem resposta                     | Cabeçalho e controles conforme o estado                                   |
| Desconectado                            | O mouse não aparece na Home                                               |

**No aparelho:** o [ensaio dos níveis](diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050) e o [ajuste pelo app](#ajuste-ao-vivo-no-aparelho--26122026) passaram em 26/12/2026.

## REF-064 · Aviso de espera da base

Nos 20 segundos depois de conectar a base do A50, a tela mostra "Conectando…". Regra em [NOTAS-USO.md](docs/NOTAS-USO.md#ref-064--avisar-que-o-a50-está-conectando).

**Automático.** Os testes Rust cobrem a publicação da espera, o fim na primeira tentativa de leitura, a conexão bloqueada e a base conectada havia muito tempo. Os testes de DOM cobrem a Home, Controles, Configurações e o Equalizador, inclusive a leitura dos slots que começa sozinha.

**Simulação.** `ALLOY_SIMULATION_SCENARIO=present ALLOY_ASTRO_DEMO=connecting` abre o Alloy com a base recém-conectada; depois de 20 segundos, o headset simulado responde. Em 23/12/2026, o aplicativo real foi conferido nos dois temas: Home, Controles, Equalizador e Configurações durante a espera, e Home e Equalizador depois dela.

### Ensaio da REF-064 no A50

Roteiro sem gravação. Executado em 23/12/2026; resultado abaixo.

| Passo                                                                             | Resultado esperado                                                                                                               |
| --------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| 1. Com o Alloy aberto na Home e o headset ligado, desconectar e reconectar a base | "Conectando…" em poucos segundos, sem "Sem fio" nem bateria; por volta de 20 segundos depois, "Conectado", "Sem fio" e a bateria |
| 2. Repetir com o Equalizador aberto                                               | "Conectando…" no cabeçalho e no painel; os três slots aparecem sem clique                                                        |
| 3. Repetir com o headset desligado                                                | "Conectando…" e depois "Desligado"                                                                                               |
| 4. Fechar e abrir o Alloy com a base conectada há mais de 20 segundos             | "Conectando…" não aparece                                                                                                        |

#### Resultado do aviso no A50 · 23/12/2026

Versão `de0ca3c`, com o Alloy de teste só em leitura e quatro reconexões da base: três no ensaio longo e uma no curto. O aviso passou. O headset foi lido antes e depois: slot 2 em uso, com slots, bandas e ajustes iguais. Nada foi gravado. O roteiro do ensaio longo, que também cobria as [REFs 012 e 016](#resultado-no-a50--23122026-1), trocou o slot em uso e o devolveu no fim.

| Passo                                  | Observado                                                                                                                      |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| 1. Home                                | "Conectando…" e depois "Conectado", "Sem Fio" e 66% de bateria, em capturas de 3 a 30 s                                        |
| 2. Equalizador                         | "Conectando…" no cabeçalho e na Memória do headset aos 3, 8 e 15 s, com os slots em "—"; aos 21 s, "Conectado", 65% e "Lendo…" |
| 3. Headset desligado                   | "Conectando…" e depois "Desligado"                                                                                             |
| 4. Alloy reaberto com a base conectada | Sem o aviso                                                                                                                    |

Os slots carregados foram vistos pelo usuário em outra reconexão: ele acompanhou o aviso na Home e só depois entrou no Equalizador.

**Base bloqueada por segurança.** No início, a base estava bloqueada desde antes do ensaio. O Equalizador mostrou "Leitura da memória indisponível" e não leu os slots; reconectar a base liberou a leitura. A causa é desconhecida e está na [REF-068](docs/NOTAS-USO.md#ref-068--guardar-e-mostrar-o-motivo-do-bloqueio-de-segurança-do-a50).

**Sem registro:** se "Sem Fio" e a bateria ficaram ocultos durante o aviso na Home; o tempo exato até a primeira leitura; os slots preenchidos com o Equalizador aberto durante toda a espera; há quantos segundos a base estava conectada no passo 4; e se "Conectando…" ficou de fora com a base bloqueada. Os testes automáticos cobrem esses comportamentos, menos o tempo no aparelho.

## REF-048 · Configurações do mouse DEX

**Só com mouse simulado**, com os cenários de `ALLOY_DEX_DEMO` da [REF-050](#ref-050--controles-do-mouse-dex). As versões mostradas na demonstração são as lidas na bancada.

- **Automatizado** (`src-tauri/src/inventory/dex.rs`, `tests/dom/dex.test.mjs`): identificação pelo receptor, pelo cabo, sem resposta e desconectado; nenhum ajuste enviado ao abrir.
- **Aplicativo Dev compilado, WebKitGTK, em 23/12/2026:** receptor nos dois temas; cabo e sem resposta no tema Claro. Tudo cabe a 1440 × 900 sem rolar.

**Correção de 23/12/2026.** Na versão do PR #99, mudar **Notificações de bateria** dava "O valor ou arquivo informado é inválido.", porque o núcleo só aceitava a preferência no A50. Agora aceita no DEX: "Personalizar" foi salvo no app compilado, e um teste cobre as preferências de cada modelo.

**Falta no aparelho:** a [leitura do DEX](#leitura-do-mouse-dex-pelo-app).

## REF-077 · Textos de desconexão

**Automático** (`tests/dom/device-header.test.mjs`, `astro-heading.test.mjs` e `dex.test.mjs`): texto, ícone e aviso sem o USB; linha Headset das Configurações; headset desligado, mouse sem resposta e mouse conectado.

**Aplicativo Dev compilado, WebKitGTK, em 25/12/2026**, só com simulação: `ALLOY_SIMULATION_SCENARIO=present`, `ALLOY_ASTRO_DEMO` e `ALLOY_DEX_DEMO`, com **Exibir desconectados** ligado.

| Situação                                                               | Resultado                                                                                                                                         |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Os dois `disconnected`, Escuro e Claro em português e Escuro em inglês | **Desconectado** com o ícone `unlink` e **Dispositivo indisponível.** em Controles; Configurações com **Desconectado** nas linhas Headset e Mouse |
| Headset `off` e mouse `no_response`, no Claro                          | **Desligado** e **Sem resposta**, sem o aviso                                                                                                     |
| Headset `on` e mouse `receiver`, no Escuro                             | **Conectado** nos dois                                                                                                                            |

**Revisão de `4f47b1a`, em 26/12/2026, sem defeitos:** suítes de interface e formato aprovados. No aplicativo compilado (WebKitGTK em X11, simulado, Claro), a tabela se confirmou, e o ícone `unlink` apareceu também no Equalizador.

**Falta no aparelho:** retirar o USB da base e o receptor com a tela Controles aberta.

## Leitura do mouse DEX pelo app

**Automatizada e aprovada no aparelho em 25/12/2026.** [O que o app lê](LOGITECH_DEX.md#leitura-pelo-app--23122026).

- **Protocolo** (`crates/alloy-core/src/dex/hidpp.rs`): um mouse em memória responde com os formatos da bancada e encerra o teste diante de qualquer pedido fora da lista. Cobre os dois transportes, receptor de outro mouse, mouse ausente, outro modelo, outro perfil, memória danificada, resposta truncada e ajustes recusados sem envio.
- **Nó e agenda** (`src-tauri/src/platform/linux/discovery/dex.rs`): relatórios alheios, prazo, encerramento, desconexão, trava ocupada e leitura pedida durante outra.
- **Inventário** (`inventory/dex/board.rs`, `inventory/mod.rs`, `inventory/catalog.rs`): receptor sem mouse, mouse que para de responder, conexão antiga, troca entre cabo e receptor e aviso de bateria baixa.
- **Tela** (`tests/dom/dex.test.mjs`): valores à vista e nenhum pedido enviado.
- **Aplicativo Dev compilado, WebKitGTK, em 23/12/2026:** `ALLOY_DEX_DEMO=read_only` mostra os valores com os controles desabilitados. Com `ALLOY_DEX_READ=read-only` e nenhum mouse, a Home abre sem dispositivos.

### Resultado no aparelho · 25/12/2026

Executado no `7efbaea`, das 13:38 às 13:46 (horário de Brasília), com autorização de João Pedro, que mexeu no mouse e no cabo e respondeu. **Passou.** Nada foi gravado no mouse, e a regra temporária foi retirada.

| Condição                                    | Resultado                                                                                                                |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| Receptor (`046d:c54d`) e cabo (`046d:c0a0`) | Cinco níveis, DPI em uso, LOD 2, taxa (8.000 Hz sem fio, 1.000 Hz no cabo), versões, conexão e carga iguais aos da sonda |
| Controles                                   | Nenhum ajustável                                                                                                         |
| Cabo e receptor juntos                      | Um só mouse na Home                                                                                                      |
| Mouse desligado                             | "Sem resposta" 18,4 s depois do Enter (limite de 35 s), sem valores antigos                                              |
| Mouse ligado de novo                        | Os valores já estavam na tela quando João Pedro apertou Enter                                                            |
| Ponteiro, em 65 s com o app lendo           | João Pedro respondeu que não travou, não pulou nem sumiu                                                                 |
| Sonda no fim                                | Igual à do começo, fora a carga (79% para 78%)                                                                           |

- **Não medido:** o tempo de volta desde que o mouse foi ligado; o limite de 10 s do roteiro fica sem prova.
- **Primeira tentativa, no `9f843a6`, em 24/12/2026 (horário de Brasília):** o script parou ao conferir os cinco níveis, por um defeito dele. No Hyprland, o WebKit publica os níveis como nome dos botões, e o script só procurava no texto.

### Roteiro no aparelho

Só leitura, sem ajuste nem gravação. Instalar a regra e abrir o app no computador do usuário pedem autorização.

1. Copiar `packaging/logitech-dex/72-alloy-engine-dex.rules` para `/etc/udev/rules.d/`, executar `udevadm control --reload` e reconectar o receptor. Conferir com `getfacl` que só o nó da interface 02 recebeu acesso. Se o kernel tiver criado um nó próprio para o mouse pareado, abaixo do nó do receptor, ele também deve ficar sem acesso.
2. Abrir o Dev com `ALLOY_DEX_READ=read-only` e perfil descartável. O mouse aparece na Home, sem fio, com a carga.
3. Em Controles, comparar os cinco níveis, o LOD e a taxa com `python -B sonda.py cabo` ou `receptor.py --mouse`. Em Configurações, comparar as versões. Nada pode ser ajustado.
4. Desligar o mouse: "Sem resposta" em até 35 s, sem valores antigos. Ligar: volta em até 10 s com a tela aberta.
5. Ligar o cabo com o receptor no lugar: um só mouse na Home, agora por USB e em carga. Tirar o cabo: volta para o receptor.
6. Usar o mouse durante as leituras e notar se o ponteiro falha.
7. Repetir a leitura da bancada e confirmar que modo, sensor, taxa e setor estão iguais. Retirar a regra se ela não for ficar.

## Ajuste ao vivo do mouse DEX pelo app

**Passou no aparelho em 26/12/2026**, no `0acbe29`, pelo receptor e pelo cabo ([resultado](#ajuste-ao-vivo-no-aparelho--26122026)). A tabela abaixo é do mouse simulado, em 25/12/2026. [O que o app envia](LOGITECH_DEX.md#ajuste-ao-vivo-pelo-app--25122026).

- **Protocolo** (`crates/alloy-core/src/dex/hidpp.rs`): bytes de cada pedido pelos dois transportes, memória intacta, espera depois da troca de modo, mouse que ignora o ajuste, resposta perdida depois do ajuste, Alloy reaberto com o mouse ajustado, outro modelo, outro perfil, memória danificada, sem resposta, e ajustes mantidos quando o mouse volta ao onboard ou troca de conexão.
- **Fila e inventário** (`discovery/dex.rs`, `inventory/dex/board.rs`, `capabilities.rs`): gesto antes da leitura, conexão que acabou, encerramento sem ninguém esperando, tela desatualizada, falha à vista até a leitura seguinte e a variável própria do ajuste.
- **Aplicativo Dev compilado, WebKitGTK**, com um mouse HID++ simulado num pseudoterminal no lugar do `hidraw`. O binário do teste trocava só a impressão digital do descritor, porque o descritor real não está no repositório.

| Condição                                           | Resultado                                                                                        |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| Nível 3, arrastar o DPI, LOD 1 e 500 Hz, pelo cabo | Um pedido por gesto, valor conferido e "Não gravado"; botão de gravar desabilitado               |
| Nível 3 e 4.000 Hz, pelo receptor                  | Um pedido por gesto, valores conferidos                                                          |
| Mouse que ignora o ajuste                          | "A alteração não foi aplicada.", nível anterior mantido                                          |
| Volta sozinho ao onboard                           | Nível 1 em uso, nível 3 ainda "Não gravado", nada reenviado; escolher o nível 3 o aplica de novo |
| Mouse que para de responder                        | Um pedido sem resposta, depois "Sem resposta" sem valores; ao voltar, os ajustes seguem na tela  |
| Sem `ALLOY_DEX_ADJUST`                             | Controles desabilitados, só leituras enviadas                                                    |
| Memória do mouse simulado                          | Igual em todos os casos                                                                          |

**Revisão independente, em 26/12/2026.** No `ef3c38e`, a leitura em modo host podia mostrar os valores da memória, e não os em uso, depois de uma resposta perdida ou ao reabrir o Alloy. Corrigido no `0ccc985` e conferido no aplicativo compilado, pelo receptor simulado:

- Com a resposta do 2202.6 perdida depois de aplicada, aparece "A alteração não foi aplicada." e a tela mostra os 2.520 DPI em uso.
- Reaberto, o Alloy mostra 2.520 DPI e 500 Hz, e mudar só a taxa não mexe no DPI. O nível 02 editado para 2.520 volta como 04, o de DPI mais próximo.
- O roteiro do aparelho passou com o mouse simulado em 24 situações, com cortes e falhas no meio.

**No aparelho, em 25/12/2026, 23:27 (America/Sao_Paulo): parou no segundo ajuste.** Alloy do `0ccc985`, pelo receptor, com autorização. A leitura coincidiu com o backup D41 e escolher o nível 03 (1.600 DPI) valeu. Mudar para 4.000 DPI saiu como não aplicado, com `Unexpected` no registro. Nenhuma gravação, mouse devolvido ao onboard e regra retirada. A memória não foi relida depois da parada, e os bytes não ficaram registrados.

- **Causa, confirmada no aparelho em 26/12/2026.** O Alloy exigia que 8100.4 respondesse perfil 1 também em host. O primeiro ajuste encontra o mouse em onboard; o segundo já o encontra em host, onde a bancada nunca tinha feito essa consulta. Ali o DEX responde perfil 0, como outros mouses Logitech. Com o simulado respondendo 0000, o mesmo binário para no mesmo ponto, com a mesma mensagem.
- **Por que o simulado não pegou.** Ele respondia 0001 nos dois modos.
- **Correção.** O perfil 1 precisa ser o único habilitado no diretório, e 8100.4 só é consultado em onboard. O simulado passa a responder 0000 em host, e os testes cobrem também 0001 e ffff.
- **Roteiro.** Antes de abrir o Alloy, põe o mouse em host e guarda o que ele responde, sem ajustar. Se parar, guarda as respostas de novo e relê a memória. Com o mouse simulado, 25 situações passaram duas vezes seguidas.

### Ajuste ao vivo no aparelho · 26/12/2026

Alloy do `0acbe29`, entre 11:32 e 11:37 (horário de Brasília), na mesma sessão do [ensaio dos níveis](diagnosticos/logitech-dex/RESULTADOS.md#d96--26122026--ensaio-dos-níveis-pelos-dois-transportes), com autorização de João Pedro. **Passou.** O ajuste não gravou nada, e a regra temporária foi retirada.

| Condição                                                            | Resultado                                                                                       |
| ------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Nível 3 em 4.000 DPI, LOD 1 e outra taxa, pelo receptor e pelo cabo | Lidos no mouse com o Alloy fechado: 4.000 DPI, LOD 1 e código de taxa 5 no receptor e 2 no cabo |
| Ponteiro                                                            | João Pedro confirmou a mudança de velocidade nas duas conexões                                  |
| Consultas em modo host                                              | 8100.4 responde perfil 0 (na memória, 1). 8100.0 e o diretório não mudam                        |
| Memória depois de cada conexão                                      | Igual ao original                                                                               |

Gravar pelo Alloy não fez parte deste teste.

## Gravação no mouse DEX pelo app

**[Passou no aparelho](#gravação-no-aparelho--26122026) em 26/12/2026.** As falhas abaixo, só com mouse simulado. [O que o app envia](LOGITECH_DEX.md#gravação-pelo-app--26122026).

- **Protocolo** (`crates/alloy-core/src/dex/hidpp.rs`): bytes da transação pelos dois transportes, parada em cada uma das 18 partes (recusada, perdida ou aplicada sem resposta) sem reenvio, e recusa por carga, versão, modelo, perfis, memória mudada, falta de resposta ou falta de backup. Com a gravação aberta, da abertura sem resposta ao último bloco (partes 1 a 17), nada mais é enviado, nem leituras. Só a parte 18, o fechamento, é seguida da releitura que decide o resultado. Uma abertura recusada pelo mouse não deixa gravação aberta e também é seguida de releitura.
- **Registros** (`discovery/dex_save.rs`): backup e bloqueio no disco antes da gravação, bloqueio retirado só com desfecho conhecido e registrado, disco sem permissão.
- **Inventário** (`inventory/dex/board.rs`, `capabilities.rs`): uma gravação por vez, tela desatualizada, falha até o próximo ajuste, dúvida até a próxima conexão e a variável própria.
- **Aplicativo Dev compilado, WebKitGTK**, sem trocar nada no binário, acionado pela árvore de acessibilidade, com o mouse HID++ simulado. 18 situações, duas vezes seguidas:

| Condição                                                                                                                                | Resultado                                                                                                                       |
| --------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Nível 1, LOD e taxa, pelo cabo e pelo receptor                                                                                          | "Gravado", só os campos pedidos e o CRC mudam, vale ao religar o mouse e ao reabrir o Alloy; uma segunda gravação também passa  |
| Quatro níveis de uma vez, pelo cabo e pelo receptor                                                                                     | Uma gravação, os quatro na memória, o nível escolhido continua em uso                                                           |
| Sem `ALLOY_DEX_SAVE`                                                                                                                    | Botão desabilitado                                                                                                              |
| Carga baixa (desde a [REF-092](#ref-092--recusa-por-bateria-baixa), com aviso próprio), mouse que recusa, disco sem lugar para o backup | "Falha na gravação", nada escrito, ajuste mantido; tentar de novo grava                                                         |
| Última resposta perdida                                                                                                                 | A releitura prova o resultado: "Gravado"                                                                                        |
| Resposta perdida na abertura ou num bloco, mouse desligado no meio                                                                      | "Gravação não confirmada"; nada mais é enviado desde a resposta perdida, nem leituras, nem com o Alloy reaberto, até reconectar |
| Cabo ou receptor retirado no meio                                                                                                       | A conexão nova é lida, nada é refeito                                                                                           |
| Blocos aplicados aos poucos e cortados                                                                                                  | Depois de reconectar, níveis indisponíveis                                                                                      |
| Fechar a janela no meio                                                                                                                 | A gravação termina antes de o Alloy fechar                                                                                      |
| Matar o Alloy no meio                                                                                                                   | Conexão bloqueada ao reabrir                                                                                                    |

### Gravação no aparelho · 26/12/2026

Alloy do `5297c11`, entre 18:50 e 18:53 (horário de Brasília), com autorização de João Pedro para quatro gravações. **Passou.** As quatro saíram na primeira tentativa, sem recuperação, e a regra temporária foi retirada.

| Condição                                                                                                                                      | Resultado                                                                                                                        |
| --------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| Gravações 1 (cabo) e 3 (receptor): cinco níveis em 850, 1.060, 2.000, 2.440 e 4.000 DPI, LOD 1, taxa em 500 Hz no cabo e 4.000 Hz no receptor | "Gravado"; os 1.530 bytes lidos pela sonda são os previstos                                                                      |
| Desligar e ligar o mouse, em cada conexão                                                                                                     | Liga em 850 DPI, LOD 1, 500 Hz no cabo e 4.000 Hz no receptor; a memória continua a prevista                                     |
| Gravações 2 (cabo) e 4 (receptor): valores originais, também pelo Alloy                                                                       | Memória igual ao backup D41, lida duas vezes                                                                                     |
| Registros do Alloy                                                                                                                            | Quatro gravações começadas e quatro confirmadas                                                                                  |
| Carga indicada, em menos de 3 minutos                                                                                                         | 91% e 60% no cabo, 60% e 91% no receptor. A oscilação é do próprio mouse, e por isso o aviso de bateria baixa pede três leituras |

**Sem prova no aparelho:** gravação cortada no meio, recusa por carga baixa e a retomada do roteiro (`recuperar`). Esses casos passaram só com mouse simulado.

### REF-092 — recusa por bateria baixa

**Só com mouse simulado, em 29/12/2026.** Nada foi gravado no aparelho. A demonstração tem o cenário `ALLOY_DEX_DEMO=low_battery`.

- **Automatizado** (`inventory/dex.rs`, `inventory/dex/board.rs`, `tests/dex.test.mjs`, `tests/dom/dex.test.mjs`): o aviso aparece só nessa recusa, o ajuste segue pendente, o botão continua disponível, e gravar de novo ou ajustar tira o aviso. Ele clareia no lugar, e nada anima com a opção desligada.
- **Aplicativo Dev compilado, WebKitGTK**, com o mouse HID++ simulado, nos dois temas:

| Condição                        | Resultado                                                                                                                                        |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| 49% pelo receptor e 29% no cabo | "Bateria baixa para gravar. Nada foi gravado. Carregue o mouse e tente de novo.", com "Não gravado"; nada escrito; com 90%, tentar de novo grava |
| Mouse que recusa                | Continua "Falha na gravação", sem o aviso                                                                                                        |
| Carga boa, pelo receptor        | Grava como antes                                                                                                                                 |

## Mouse DEX na Stable e no pacote

**Só com mouse simulado, em 26/12/2026.** Nada instalado no computador do usuário. Os testes no aparelho usaram o Dev; a Stable ainda não foi usada nele.

- **Automatizado** (`capabilities.rs`, `tests/packaging.test.mjs`): a Stable lê, ajusta e grava sem variável, e nenhuma variável muda isso; o Dev mantém as variáveis; o pacote instala as três regras; a regra do DEX cobre os mesmos produtos e revisões que o app abre.
- **Aplicativo Stable compilado, WebKitGTK**, sem nenhuma troca no binário, com um mouse HID++ simulado num pseudoterminal no lugar do `hidraw`:

| Condição                                                                    | Resultado                                                                                                                                                                                   |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Cabo e receptor, só ajustar                                                 | Níveis lidos; nível 3, 4.000 DPI, LOD 1 e taxa ajustados e conferidos; **Gravar no mouse** habilitado; nenhuma gravação e memória igual                                                     |
| Cabo e receptor, gravar                                                     | Desabilitado sem nada pendente. DPI, LOD e taxa numa gravação: "Gravado", só os campos pedidos e o CRC mudam, vale ao religar o mouse e ao reabrir o Alloy; a segunda gravação também passa |
| Quatro níveis de uma vez, pelo cabo e pelo receptor                         | Uma gravação, os quatro na memória                                                                                                                                                          |
| `ALLOY_DEX_READ`, `ALLOY_DEX_ADJUST` e `ALLOY_DEX_SAVE` em `off`, pelo cabo | Ajusta e grava do mesmo jeito: a Stable ignora as variáveis                                                                                                                                 |
| Carga baixa e mouse que recusa, pelo receptor                               | "Falha na gravação", nada escrito; tentar de novo grava                                                                                                                                     |
| Resposta perdida num bloco                                                  | "Gravação não confirmada", nada mais enviado até reconectar                                                                                                                                 |
| Fechar a janela no meio                                                     | A gravação termina antes de o Alloy fechar                                                                                                                                                  |
| Sem acesso, pelo cabo                                                       | O mouse aparece com "Sem resposta" e nada ajustável                                                                                                                                         |
| Sem acesso, pelo receptor                                                   | O mouse não aparece                                                                                                                                                                         |
| Sem mouse                                                                   | Home sem dispositivos                                                                                                                                                                       |

- **Regra** (`udevadm test` do systemd 255, com `/sys` simulado): `uaccess` só na interface 02 de `046d:c0a0` `3703` e de `046d:c54d` `1404`. Sem acesso: interfaces 00 e 01, nó do mouse pareado, outras revisões, outro mouse Logitech, VATA PRO e as demais interfaces do A50.
- **Receita:** a função `package()` do `PKGBUILD`, executada fora do `makepkg`, gera a árvore com a regra e a documentação do mouse, e as mensagens do `.install` saem na instalação e na atualização da 0.3.0.

**Falta:** compilar o pacote em chroot limpo, com `namcap`; instalar no computador do usuário e conferir as ACLs; gravar pela Stable no aparelho, com autorização própria.

## REF-018 e REF-047 · Balanço e equalizador por canal

**Automatizado, sem headset.** `audio_control.rs` cobre a posição publicada, o volume ajustado com o balanço numa ponta, a mudança externa de volume, a troca e a falta de uma saída e o bloqueio sem a concessão. `tests/dom/balance.test.mjs` cobre a tela: motivo do bloqueio, gesto, **Centralizar** e aviso de ajuste externo. Os testes `closing_*` cobrem a devolução ao fechar, com saídas simuladas e a mesma fila do app: as duas pontas, uma posição intermediária, o centro, a tela já oculta, um volume escolhido no Alloy, um volume mudado por outro programa antes e durante o fechamento, e a falta das saídas. `a_balance_that_failed_*` cobre um balanço sem conclusão, seguido de um volume escolhido no Alloy ou em outro programa. `opening_after_a_crash_*` e `a_crash_in_the_middle_*` cobrem a devolução ao abrir depois de uma queda, inclusive no meio de uma escrita, com outro volume e com outra saída. `a_gesture_right_after_*` cobre um balanço pedido assim que as saídas aparecem, e `a_refused_headset_*`, a trava com outra instância, sem mexer na tela. As duas bancadas do ensaio abaixo rodam inteiras com saídas e headset simulados, inclusive com escrita sem confirmação e com outro programa mudando o volume no meio.

### Ensaio no A50

Um roteiro só, de cerca de 3 minutos, com cinco perguntas de uma tecla, sem microfone. Exige autorização, Alloy fechado, slots sem "Não gravado", volumes Game e Chat entre 10% e 100% e nenhum outro som no headset, o que o roteiro confere.

```sh
python3 diagnosticos/astro_eq_acustica/canais.py --preparar          # só compila, sem headset
python3 diagnosticos/astro_eq_acustica/canais.py <diretório privado novo> <slot em uso>
python3 diagnosticos/astro_eq_acustica/canais.py --so-equalizador <diretório novo> <slot em uso>
python3 diagnosticos/astro_eq_acustica/estalo.py --restaurar <diretório do ensaio interrompido> <slot em uso>
```

| Parte          | O que muda                                                                                                                                                                                                                       | O que se pergunta                                                                                                       |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| 1. Balanço     | Só os volumes Game e Chat do sistema, nunca acima dos atuais. Vai de ponta a ponta e volta, a cada 5 posições e 50 ms, com som nas duas saídas; confere cada posição por releitura e, nas pontas e no centro, de novo 1 s depois | Em cada ponta, em ordem sorteada: qual dos dois sons se ouve, o grave (Game) ou o agudo (Chat)                          |
| 2. Equalizador | As cinco bandas do slot em uso, do PRO para −7 dB e de volta, sem `SAVE_VALUES`                                                                                                                                                  | Em três sons sorteados: o volume mudou no meio? Um no Game com mudança, um no Chat com mudança e um no Chat sem mudança |

| Resultado                                                      | O que decide                                                                      |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| Parte 1 sem interrupção, e cada ponta deixou só o som esperado | O balanço funciona em toda a faixa; pode ser liberado, com aprovação do usuário   |
| Parte 1 sem confirmação numa posição                           | O volume real não acompanha o pedido naquela posição; investigar antes de liberar |
| Mudou no Game e não no Chat                                    | O equalizador atua só no Game; o aviso atual está certo                           |
| Mudou no Game e no Chat                                        | O equalizador atua também no Chat; o aviso e a legenda precisam mudar             |
| Não mudou no Game, ou mudou sem o teste mexer                  | Inconclusivo; os controles do ensaio falharam                                     |

Ao terminar, ou com Ctrl+C, as bancadas devolvem os volumes e o slot e conferem. Se outro programa mudar um volume no meio, a bancada para, deixa esse volume como está, devolve o outro e mostra os valores do início. Em qualquer interrupção, o roteiro diz o que voltou; se o slot não voltou, mostra o comando que o devolve.

**Limites.** O ensaio não cobre os botões Game/Voice do headset, a troca de perfil de áudio no meio de um gesto, a perda de uma saída nem a tela do Alloy com o headset real. A devolução dos volumes ao fechar é posterior a ele; o resultado está abaixo.

#### Resultado no A50 · 23/12/2026

Executado no `8eb7db5`, com autorização de João Pedro, que ouviu e respondeu. Nada foi gravado no headset; volumes, bandas, slot em uso (02) e ajustes terminaram iguais aos do início.

| Condição                         | Ouviu              | Esperado     |
| -------------------------------- | ------------------ | ------------ |
| Balanço na ponta Game            | só o grave (Game)  | só o grave   |
| Balanço na ponta Chat            | só o agudo (Chat)  | só o agudo   |
| Equalizador baixado, som no Game | o volume mudou     | mudar        |
| Equalizador baixado, som no Chat | o volume não mudou | é a pergunta |
| Nada mudado, som no Chat         | o volume não mudou | não mudar    |

- **REF-018:** a faixa inteira foi percorrida sem interrupção, e cada ponta deixou só o canal esperado. O balanço foi liberado na Stable e perdeu o selo **Experimental**.
- **REF-047:** o equalizador atua só no canal Game. O aviso e a legenda atuais estão certos.
- **O que isso não prova:** foram uma pessoa, uma resposta por condição e um só tom na parte do equalizador. Um efeito pequeno demais para se ouvir no Chat não apareceria.

#### Devolução ao fechar, no A50 · 24/12/2026

Executado no `ebc57d7`, com autorização de João Pedro: voz no Chat, bipes no Game e o Alloy fechado pelo botão da janela, com saída 0. **Passou.** Quem devolveu os volumes foi o Alloy.

| Condição             | Volume Game / Chat | Ouviu       |
| -------------------- | ------------------ | ----------- |
| Sem o Alloy          | 1,0 / 1,0          | os dois     |
| Balanço todo no Chat | 0,0 / 1,0          | só a voz    |
| Alloy fechado        | 1,0 / 1,0          | os dois     |
| Balanço todo no Game | 1,0 / 0,0          | só os bipes |
| Alloy fechado        | 1,0 / 1,0          | os dois     |

- **Primeira tentativa, no `e9191a2`, com dois tons contínuos:** os volumes voltaram do mesmo modo, mas João Pedro ouviu só o som da saída que acabara de voltar. O segundo resultado é compatível com o tom contínuo passar despercebido, mas não prova: o commit também mudou, embora não no fechamento normal.
- **Encerrado à força com o balanço no Chat, no `e9191a2`:** o Game ficou mudo com o mixer em 100%. Daí a devolução ao abrir, ainda não vista no A50.
- **Sem headset:** no PipeWire 1.0.5, com duas saídas virtuais gravadas ao mesmo tempo, a mesma escrita zerou e devolveu uma sem mudar o nível da outra, nos dois sentidos.
- **Não ensaiado:** fechar pela bandeja, reabrir depois de encerrar o processo e desconectar a base com o balanço numa ponta.

## REF-065 · Editar dispositivo

**Automatizado.**

- **Núcleo e banco:** desenho de outra categoria recusado; migração do schema 8 com os dados preservados; nome e aparência salvos juntos por unidade ou por modelo; falha entre os dois sem gravação parcial.
- **Interface** (`tests/dom/device-editor.test.mjs`): opções de cada aparelho, rascunho e prévia, Cancelar, X e Esc, aviso de restauração, nome inválido, janela presa durante a gravação, falha ao salvar e aparelho não reconhecido.
- **Desenhos** (mesmo arquivo): as 70 combinações, sem arquivo faltando ou sobrando. Medidos à parte, todos têm pelo menos 27% de pixels visíveis, longe do limite de 1% que acusa um quadro em branco (REF-045). O limite era de 10% até 24/12/2026, quando o desenho do A50 virou "Imagem indisponível" no computador do usuário. A medida usava o tamanho original no canvas, e o WebKit pode pintar o SVG no tamanho do cartão: a 175 px, o A50 cobria 8,8%, o mouse, 11,8%, e o teclado, 63%. Agora o tamanho vai explícito, e a medida é a mesma em qualquer cartão (29%, 38,9% e 58,7% no WebKitGTK 2.52.6, de 74 a 246 px). No PC do usuário (WebKitGTK 2.54.4), a falha antiga se repetiu com a janela em 1000 × 700, 938 × 1017 e 700 × 700, e não em 1100 × 760 ou mais larga; falta repetir a tabela com a correção.

**Aplicativo Dev compilado, WebKitGTK sob Xvfb, em 24/12/2026, com aparelhos simulados.** Headset, mouse e teclado nos dois temas; português e inglês; larguras de 1440 e 360 px e altura mínima de 460 px; edição só pelo teclado; Home em grade e em lista; aparência e nome mantidos depois de fechar e abrir o Alloy; restauração. Em 20 aberturas seguidas da janela, a prévia apareceu em todas. O ensaio achou quatro defeitos, corrigidos: textos centralizados, X pequeno demais, foco invisível nas cores e nos seletores (ao entrar com Tab e, achado na revisão, ao mudar com as setas), e barra de rolagem sobre os campos.

**Falta no computador do usuário.** Trocar a aparência do A50 e do VATA reais, reconectar, trocar de porta USB e reiniciar o Alloy. Nada é gravado nos aparelhos. O banco passa ao schema 9: usar perfil separado, porque versões anteriores o recusam.

Para refazer os desenhos a partir do Figma: `node scripts/alloy-core-drawings.mjs <exportação.json>`.

## REF-066 · Imagem personalizada

**Automatizado.**

- **Conversão** (`src-tauri/src/device_images.rs`): os três formatos, transparência, orientações EXIF, metadados removidos, extensão falsa, arquivo truncado e limites.
- **Gravação e entrega:** migração do schema 9 com os dados preservados, falha na transação sem perder a imagem anterior, importação cancelada, limpeza de cópias sem uso, **Restaurar padrões** e recusa de endereços desconhecidos.
- **Interface** (`tests/dom/device-editor.test.mjs`): estados da área, **Confirmar** desabilitado, erros com a imagem anterior mantida, substituição sobre a prévia, alternância, fechamento durante a importação, os dois avisos de restauração e o desenho no lugar de uma cópia perdida.

**Memória**, medida na conversão: pico de 217 MB com um JPEG de 64 megapixels e de 391 MB com um PNG de 16 bits de 32 megapixels. A decodificação é limitada a 256 MB; acima disso, a imagem é recusada.

**Aplicativo Dev compilado, WebKitGTK no X11 (Xvfb), em 24/12/2026, com aparelhos simulados.** Importar arrastando e pelo seletor; os três formatos; arquivo inválido e dois arquivos de uma vez; imagem de 63 megapixels, com **Importando…** na tela; Esc durante a importação, sem deixar arquivo; imagem mantida depois de reabrir o Alloy; volta ao desenho sem perder a imagem; restauração, com a cópia apagada só depois do **Confirmar**; cópia retirada do disco; Home em grade e em lista; os dois temas; 1440 e 360 px. Reordenar os cartões por arraste continua funcionando.

**Corrigido na revisão.** A prévia do teclado usava uma área de 166 px de altura, e uma foto alta aparecia menor que na Home; agora o quadrado é o mesmo. A 360 px, o erro de um arquivo recusado nascia fora da vista; agora a janela rola até ele. Soltar dois arquivos durante uma importação mostra o erro e interrompe a importação, que antes trocava a imagem depois.

**Falta no computador do usuário.** Arrastar um arquivo do gerenciador de arquivos no Hyprland (Wayland), que o contêiner não cobre; importar uma foto do A50 e do VATA reais e reabrir o Alloy. Nada é gravado nos aparelhos. O banco passa ao schema 10: usar perfil separado.

## REF-067 · Enquadramento da imagem

**Automatizado.**

- **Cálculo** (`tests/framing.test.mjs`): valores digitados, limites, quatro giros de 90° e a garantia de que a imagem não sai do recorte, com várias escalas, ângulos e proporções.
- **Núcleo e banco:** faixas exatas, valor fora delas recusado sem gravar, ida e volta pelo banco e imagem guardada antes da REF-067.
- **Interface** (`tests/dom/device-editor.test.mjs`): campo, controle e prévia sincronizados, texto incompleto, erros, setas, arraste, Escape durante o arraste, restauração e imagem nova.

**Aplicativo Dev compilado, WebKitGTK no X11 (Xvfb), em 24/12/2026, com aparelhos simulados.** Uma imagem com os cantos numerados, a 160% e −8° e fora do centro, tem o mesmo recorte na prévia, na Home e nas Configurações: na comparação das capturas, a diferença média entre a Home e as Configurações foi de 0,4 em 255, e entre a prévia e a Home, com a grade por cima, de 1,9. Conferidos também os campos, os erros, as setas, o arraste, Escape no meio do arraste, os dois temas, português e inglês, 1440 e 360 px. O ensaio achou um defeito, corrigido: um clique no campo não selecionava o valor. Na janela de 360 × 800, o erro da escala aparece à vista ao confirmar o campo.

**Painel revisto (alternativa A), no mesmo aplicativo e no mesmo dia.** Controle deslizante da rotação, Escape no meio do arraste dele, giros de 90° para os dois lados, valor fora da faixa, **Redefinir** ativo e inativo com o foco na foto, dicas dos botões, dois temas, português e inglês, 1440 e 360 px. O recorte na Home e nas Configurações não mudou: o cálculo é o mesmo.

**Corrigido na revisão.** Encolher a foto, ou girar uma foto estreita, pode aproximar a posição do centro. O Escape no meio do arraste do controle deslizante devolvia só o valor, e não a posição; voltar ao valor no mesmo gesto também a perdia. Cada passo agora parte do enquadramento do começo do gesto. Conferido no aplicativo com uma foto alta no VATA: Escape na escala e na rotação, ida e volta no mesmo gesto e soltar fora do controle, seguido de ajuste pelo teclado. Há teste de interface para os dois controles, que falha sem a correção. Um segundo achado: ao passar direto da escala para a rotação, ou o contrário, o Escape fechava a janela, porque os dois controles dividiam o mesmo gesto. Agora cada um tem o seu. Conferido no aplicativo nos dois sentidos, com Escape e com ida e volta, e vindo do campo numérico; sem gesto em curso, o Escape continua fechando a janela.

**Roda do mouse, no aplicativo Dev compilado (X11, Xvfb).** Um passo da roda muda 5% em 1440 e em 360 px; os limites de 50 e 200% valem; reduzir e ampliar de volta devolve a posição de uma foto junto da borda; a janela estreita não rola com o ponteiro na foto e rola fora dela, sem mudar a foto que passa sob o ponteiro durante a rolagem. O touchpad só foi coberto por teste unitário. No Wayland do usuário, falta ver.

**Recorte largo do teclado, no aplicativo Dev compilado (X11, Xvfb).** Uma foto 16:9 do teclado ocupa 380 × 214 px no cartão de 1440 px, no lugar de 214 × 120, com a altura da foto do mouse. Conferidos a grade, a lista, as Configurações e o editor, com arraste até a borda, em 1440, 1000 e 360 px; o ensaio achou o recorte saindo da área do editor a 360 px, corrigido. Os testes unitários repetem, no recorte largo, a garantia de que a imagem não some, e a de que uma foto alta alcança as duas laterais.

**Falta no computador do usuário.** Enquadrar uma foto larga do teclado e uma alta do mouse e aprovar o aspecto na Home. Nada é gravado nos aparelhos.

## REF-069 · Iniciar com o sistema

**Automatizado.** `platform::linux::autostart` cobre a decisão por sessão (Hyprland, Hyprland com uwsm, GNOME, KDE, XFCE, Cinnamon, sway e sessão sem nome), a entrada gravada, removida, desligada pelo ambiente ou recusada, e os dois formatos da linha. `instance.rs` confere que uma abertura automática não traz a janela para a frente. `tests/dom/autostart.test.mjs` confere o que a tela mostra em cada caso.

**App compilado, 24/12/2026.** Build Stable de depuração em `/usr/bin`, no contêiner, com Xvfb, openbox, bandeja e systemd simulados no D-Bus e `XDG_CURRENT_DESKTOP` trocado por sessão:

| Caso                                                      | Resultado                                                                                                        |
| --------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `--autostart` sem registro, ou depois de desligar a chave | Sai com código 0, sem janela                                                                                     |
| Ligar no Hyprland e copiar                                | Entrada criada; a área de transferência recebe a linha em Lua                                                    |
| GNOME, KDE e Hyprland com uwsm                            | Só a chave, sem texto nem botão                                                                                  |
| Sessão desconhecida (sway)                                | Aviso, sem linha                                                                                                 |
| Primeira abertura por `--autostart` no Hyprland           | O texto e o botão somem                                                                                          |
| `--autostart` com o Alloy aberto                          | Sai em 2 s, sem segunda instância                                                                                |
| Iniciar minimizado                                        | Só o ícone na bandeja; abrir pelo lançador mostra a janela                                                       |
| Bandeja que some, ou ausente por 20 s                     | A janela aparece. Desde a [REF-079](#ref-079--encerrar-a-barra-não-abre-o-alloy), só na bandeja ausente por 20 s |
| Pasta de início automático impossível de gravar           | A chave continua desligada, com o motivo na linha                                                                |
| Restaurar padrões (conferido na revisão)                  | A entrada é removida                                                                                             |

**Primeira tentativa no computador do usuário (24/12/2026).** A linha foi colada dentro do bloco `hl.on("hyprland.start", …)` existente, e o Alloy não abriu no login. Numa instância isolada do Hyprland dele, a linha aninhada foi ignorada e a mesma linha fora do bloco funcionou.

**Login real no computador do usuário (25/12/2026).** Com o pacote candidato 0.3.0-1 instalado, três logins, cada um numa sessão nova e na primeira tentativa (horário de Brasília):

| Login                             | Resultado                                                                                                             |
| --------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| 17:00, chave ligada               | O Alloy abriu sozinho, uma vez, com a janela e as preferências anteriores. O texto e o botão **Copiar linha** sumiram |
| 17:02, com **Iniciar minimizado** | Só o ícone na bandeja; a janela abriu por ele                                                                         |
| 17:03, chave desligada            | Nada abriu, e a entrada de início automático não existe mais                                                          |

O `autostart.lua` do usuário tem o comando direto dentro do bloco `hyprland.start` existente, e não a linha copiada do Alloy. Foi esse formato que os logins provaram; a linha copiada só foi provada na instância isolada. Nenhum GNOME ou KDE real foi usado.

## REF-072 · Áudio ao religar a base

**Ensaio isolado**, sem aparelho e sem tocar no som da sessão: `diagnosticos/astro-reconexao/ensaio.sh`, como usuário comum. Exige `cc`, `pkg-config`, o programa `pipewire` e os cabeçalhos dele, `python3` e namespaces de usuário liberados. O script sobe um PipeWire próprio em `/tmp` e um `/sys` descartável. A base de mentira (`base.c`) chega com o perfil desligado, ativa as três rotas 0,3 s depois e, ao sair, some do PipeWire e do USB. Cada volta usa endereço USB e identidade novos.

| Código                    | Resultado em 25/12/2026, PipeWire 1.0.5                                       |
| ------------------------- | ----------------------------------------------------------------------------- |
| v0.2.0                    | Falha já na primeira conexão: as três rotas aparecem sem volume e sem escrita |
| `b7cd961`, sem a correção | A mesma falha                                                                 |
| Com a correção            | Três conexões seguidas, com os três volumes lidos e liberados em todas        |

O ensaio usa o observador de áudio real do Alloy, sem WirePlumber e sem a janela. O reconhecimento USB do modelo é fornecido pelo teste. O código do PipeWire que descarta os parâmetros foi lido em `src/pipewire/impl-device.c`.

**A50 real, 25/12/2026, 13:32 (-03), `1318fcf`: passou.** O Alloy ficou aberto o tempo todo, e o cabo da base ficou uns 10 s fora em cada volta, sempre na mesma porta. Nada foi gravado no headset.

| Volta | Balanço antes de tirar o cabo | Volume Game, Volume Chat, Balanço e Sensibilidade |
| ----- | ----------------------------- | ------------------------------------------------- |
| 1     | Todo no Chat                  | Ativos de novo em 0,3 s                           |
| 2     | Todo no Game                  | Ativos de novo em 0,3 s                           |

O tempo conta de quando as duas saídas reaparecem no PipeWire, com até cerca de 0,3 s de atraso na detecção. Depois de cada volta, os valores eram os mesmos: Game 100, Chat 100, balanço 0 e sensibilidade 83. Os volumes do sistema terminaram iguais aos do começo, e o balanço funcionou na conexão nova. No `283ad42`, sem a correção, a falha apareceu em 2 de 2 tentativas no A50, em 24/12/2026.

**Sem teste:** religar em outra porta USB e religar com o headset desligado. A sensibilidade de antes do ensaio não foi anotada, então não há comparação com o valor inicial.

## REF-073 · Janela segue o ambiente

**Automatizado.** `src-tauri/src/platform/mod.rs` cobre a decoração por sessão. `crates/alloy-core/src/settings.rs` cobre a leitura e a gravação de `windowControls` com os três valores. `tests/dom/window-controls.test.mjs` cobre a ausência da opção em Aparência, com um valor salvo, e na prévia da importação.

**Alloy Dev compilado, com dispositivos simulados (25/12/2026).** WebKitGTK 2.52.6, no contêiner, comparado com a main `b0e3156`. O valor antigo foi posto no banco antes de abrir.

| Sessão e valor salvo                                                             | Antes                              | Depois                                            |
| -------------------------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------- |
| Hyprland simulado (Sway sem bordas), Sempre exibir                               | Barra com título e botão de fechar | Sem barra; fechar pelo compositor encerra o Alloy |
| Xfce (`xfwm4`, X11), Ocultar                                                     | Barra do sistema                   | A mesma barra, com os botões                      |
| Wayland sem decoração do servidor (Weston, sessão anunciada como GNOME), Ocultar | Barra desenhada pelo GTK           | A mesma barra, com o botão de fechar              |

Aparência sem **Controles de janela** no tema claro, e a janela sem barra nos dois temas. O botão invisível visto no computador do usuário não se repetiu no contêiner. Ele ficava na barra que saiu, com o CSS do Alloy; nas outras sessões, a barra é inteira do sistema.

**Hyprland real, no computador do usuário (25/12/2026).** Uma rodada do `946aa9b`, em sessão isolada, fora da tela dele, com perfil descartável, `always_show` salvo e dispositivos simulados. **Aprovado.**

- Sem barra, título nem botão de fechar, nos dois temas; "Fechar" também não está na árvore de acessibilidade.
- Aparência só tem **Tema**, **Visualização padrão da Home** e **Animações da interface**. O valor antigo continua no banco.
- Fechar por atalho do Hyprland encerra com código 0, sem processo restante.
- No mesmo roteiro, o `f48ab79`, sem a mudança, mostrou a barra e a opção.

**Limites.** O atalho do ensaio foi F12 ligado ao fechamento da janela, não o do usuário. Aparência foi fotografada só no tema claro. GNOME e KDE reais não foram ensaiados.

## REF-074 · Botões da janela no cabeçalho

**Automatizado.** `src-tauri/src/platform/mod.rs` cobre quem controla a janela em cada sessão. `tests/dom/header-window.test.mjs` cobre os botões, os nomes acessíveis, o arraste, os dois cliques e a ausência deles no Hyprland.

**Alloy Dev compilado, com dispositivos simulados (25 e 26/12/2026).** WebKitGTK 2.52.6, no contêiner, só com o gerenciador de janelas de cada ambiente, sem o ambiente completo.

| Sessão                                                                   | Resultado                                                                                                                                        |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Xfce (`xfwm4`, X11), KDE (KWin, X11 e Wayland) e GNOME (Mutter, Wayland) | Uma barra só. Maximizar, restaurar, dois cliques, arrastar, redimensionar pela borda, 360 px de largura, minimizar, voltar e fechar, com saída 0 |
| Hyprland simulado (Sway sem bordas)                                      | Cabeçalho igual ao de antes, sem botões nem contorno                                                                                             |
| Sessão sem nome (`xfwm4`, X11)                                           | Barra do sistema, sem botões no cabeçalho                                                                                                        |

- **Teclado, no `xfwm4`:** Tab chega aos botões com o contorno de foco; Enter maximiza e restaura; Espaço em **Fechar** encerra.
- **Ao fechar a janela, no `xfwm4`:** com **Encerrar**, o Alloy sai. Com **Minimizar para a bandeja** e uma bandeja simulada, a janela some, o processo continua e abrir o Alloy de novo a traz de volta.
- **Defeito achado e corrigido:** no KWin em Wayland apareciam duas barras. O Alloy agora recusa a do servidor a cada vez que a janela é mostrada.

**Revisão do PR #133 (26/12/2026).** Feita por outra sessão do Claude, no `4e04aef`, sem defeitos. Repetiu os roteiros em `xfwm4`, KWin (X11 e Wayland) e Mutter, além de uma sessão desconhecida em `openbox`, onde a barra do sistema continua. As suítes passaram de novo.

**Junção com a main `842688d` (26/12/2026).** 223 + 285 testes de interface e 554 do workspace Rust, sem falha; Clippy, formatação, tipos e contratos também. No app recompilado, repetidos os ensaios em `xfwm4`, KWin (X11 e Wayland) e Mutter, o teclado e a bandeja simulada, sem falha. Com a REF-078, o contorno aparece nos botões da janela pelo Tab e não aparece no clique.

**Limites.** O Hyprland simulado foi ensaiado antes dessa correção, que só age onde os botões são do Alloy. GNOME em X11 e os ambientes GNOME, KDE e Xfce completos não foram ensaiados.

## REF-076 · Sobre no leitor de tela

**Automatizado.** `tests/dom/about.test.mjs` cobre os cinco pares de rótulo e valor em `dl`; falha com os `span` de antes.

**WebKitGTK 2.52.6, no contêiner, com a interface compilada e IPC simulado (25/12/2026).** Árvore de acessibilidade lida pelo AT-SPI, a interface que o Orca usa, comparada com a main `623aebb`:

- Antes: a seção **Sobre** só expunha o título.
- Depois: expõe também a lista de descrição, com os cinco rótulos (`description term`), cada um seguido do seu valor (`description value`).
- Capturas idênticas, byte a byte, antes e depois: temas claro e escuro, janela de 1040 e de 420 px.

**Alloy Dev compilado, na revisão, com dispositivos simulados (25/12/2026).** Em outro contêiner, em X11, com a árvore AT-SPI lida na mesma sessão. O `946aa9b`, com o **Sobre** antigo, só expõe o título; o `7525691` expõe os cinco rótulos, cada um seguido do seu valor. Linhas, margens e fontes têm as mesmas medidas, e a captura, em um tema e a 1436 px, só difere no texto da versão.

**Limites.** O Orca não foi ouvido. Falta conferir no WebKitGTK do computador do usuário.

**Junção com a main `73e2848` (26/12/2026).** `npm test`, `lint`, `typecheck` e `format:check` repetidos na interface, sem falha.

## REF-078 · Contorno de foco só no Tab

Em 25/12/2026, no WebKitGTK 2.52.6 em Xvfb, com mouse e teclado do X (`xdotool`), IPC simulado e um VATA PRO. A cada passo, uma consulta lista todos os elementos com `outline` visível.

| Passo                                             | Antes                              | Depois                               |
| ------------------------------------------------- | ---------------------------------- | ------------------------------------ |
| Editar dispositivo → **Cancelar** com o mouse     | Contorno e dica no botão de editar | Nenhum                               |
| Fechar com Esc, aberto pelo mouse                 | Só a dica                          | Nenhum                               |
| Seta ou letra depois do mouse                     | Contorno                           | Nenhum                               |
| Clique num campo de texto                         | Contorno                           | Nenhum                               |
| Lista de efeitos: abrir com o mouse e usar a seta | Contorno na lista                  | Nenhum; a opção tem o fundo do hover |
| Seletor: abrir com o mouse e usar a seta          | Opção sem destaque                 | Fundo do hover na opção              |
| Tab e Shift+Tab                                   | Contorno                           | Contorno                             |
| Enter abre e Esc fecha, depois do Tab             | Contorno                           | Contorno                             |

A coluna "Depois" foi igual nos temas escuro e claro. "Antes" foi medido só no escuro. Falta o uso no computador do usuário.

A revisão do `7b7b6a4`, em 26/12/2026, repetiu o ensaio no app compilado (WebKitGTK em X11, mouse e teclado do sistema, A50 simulado, temas claro e escuro), sem defeitos. Cobriu também os rádios por clique e setas, Tab dentro do diálogo, Alt+Tab, a roda do mouse, a volta à Home com Esc e o menu de opções do preset: abre no mouse sem contorno, as setas dão o fundo do hover e Esc devolve o foco sem contorno.

As regras estão em `tests/dom/escape.test.mjs`, `select.test.mjs` e `tooltip.test.mjs`.

**Junção com a main `311de2c` (26/12/2026).** `npm test`, `lint`, `typecheck` e `format:check` repetidos na interface, sem falha.

## Release v0.3.0

### Verificações do CI fora do GitHub (25/12/2026)

Exceção da [política de release](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable), decidida pelo responsável só para esta versão: o CI do GitHub está desativado. Os passos dos três jobs de `ci.yml` rodaram no commit `cc87fff`, já com a REF-073, num contêiner Ubuntu 24.04, como usuário comum, com Node 26.13.1, npm 12.2.0 e Rust 1.100.1. O registro deste resultado muda só a documentação.

| Job             | Resultado                                                                                                                                                     |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rust-core`     | Formatação, 180 testes do núcleo e contratos, sem falha                                                                                                       |
| `frontend`      | Classificador, versão, Prettier, ESLint, tipos, 223 + 270 testes e build, sem falha                                                                           |
| `desktop-linux` | Clippy com `-D warnings`, 532 testes do workspace sem falha e build Tauri de release. 22 testes ignorados, que pedem aparelho, sessão real ou medição própria |

### Retorno para a 0.2.0 no contêiner (25/12/2026)

Feito pela revisão do PR #122 no commit `4a9abd0`, com as duas versões compiladas, canal Dev, aparelhos simulados e perfil descartável.

| Passo                                                                                       | Resultado                                                                    |
| ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| A 0.2.0 cria tema e preset, e a 0.3.0 abre o perfil                                         | Migração do schema 4 ao 10, com a cópia v4 em `backups/` e tudo mantido      |
| A 0.2.0 abre o perfil no schema 10                                                          | Abre com o aviso, recusa leitura e escrita, e o arquivo fica idêntico (hash) |
| [Procedimento da política](RELEASE_POLICY.md#retorno-a-uma-versão-anterior), com a cópia v4 | O tema e o preset de antes voltam. `--autostart` é ignorado, e a janela abre |
| A 0.3.0 abre de novo                                                                        | Migra outra vez, com uma segunda cópia                                       |

Pelo código, a 0.2.0 aceita os registros de segurança física que a 0.3.0 grava. O ensaio não cobre o pacote, o auxiliar nem aparelhos reais.

### Pacote candidato 0.3.0-1 (25/12/2026)

Gerado no commit `f48ab79`, no computador do usuário. Não é o pacote da release, que sai do checkout da tag. A [REF-073](#ref-073--janela-segue-o-ambiente) entrou depois dele. Ela não muda a migração, o início automático nem a abertura minimizada, então os três logins não foram repetidos.

| Verificação          | Resultado                                                                                                                                                                                                                                                                                                                                                                                        |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Compilação           | `makechrootpkg` em chroot limpo, uma vez. 5.412.742 bytes, SHA256 `2b4850939536accdd67713ac107931d5876cb5fd8c879d42bc2fd09227ba567a`                                                                                                                                                                                                                                                             |
| Conteúdo             | `namcap` só com os avisos esperados, nenhuma biblioteca faltando, nenhum caminho pessoal e CHANGELOG igual ao do commit                                                                                                                                                                                                                                                                          |
| Volta para a 0.2.0   | `pacman -U` num chroot separado, sem root no sistema real, a partir desse pacote: passou para a 0.2.0-1 e para a 0.2.0-1.1, com o auxiliar do teclado de cada uma e sem sobras                                                                                                                                                                                                                   |
| Sessão isolada       | Aceite e três logins em duas rodadas seguidas, todos os casos, com a atualização do schema 4 e interrupções                                                                                                                                                                                                                                                                                      |
| Sistema real, logins | Pacote instalado e [três logins](#ref-069--iniciar-com-o-sistema) na primeira tentativa                                                                                                                                                                                                                                                                                                          |
| Sistema real, aceite | Dez conferências sem nenhuma falha, às 17:05 (horário de Brasília): o menu abre o pacote instalado; fechar a janela encerra o Alloy (sem registro de por qual caminho ela foi fechada); **Sobre** mostra `0.3.0 · f48ab79`; os temas claro e escuro ficam salvos; Alloy e Alloy Dev abrem juntos, cada um com os próprios dados; fechar o Dev não fecha o Alloy; as preferências terminam iguais |

A 0.2.0-1.1 é um pacote de ensaio do início automático (commit `687e3f1`), nunca publicado.

### Pacote da release v0.3.0 (25/12/2026)

O responsável aprovou o merge do PR #122 e a tag. Compilado no computador do usuário.

| Passo                          | Resultado                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tag                            | Anotada `v0.3.0` (objeto `c9e2bd5`) no commit de merge `623aebbf332c639f3ce13dee1c70b6dd2c954dd2`, enviada ao GitHub                                                                                                                                                                                                                          |
| Origem                         | Clone limpo da tag e `make-source.sh v0.3.0`. O tar descomprimido tem SHA256 `80e480fa523794865c38f8644a42af8aa9c0326b5ed1ddaf2dd34ffbe16d694b`, igual ao gerado do mesmo commit no contêiner                                                                                                                                                 |
| Compilações                    | Duas com `makechrootpkg -c -u`, no mesmo chroot. Os 63 itens têm tipo, modo, dono e conteúdo idênticos. `.PKGINFO` e `.BUILDINFO` só diferem na data; o `.MTREE` não foi comparado. Pacote da primeira: `alloy-engine-0.3.0-1-x86_64.pkg.tar.zst`, 5.410.861 bytes, SHA256 `b18708b2f6963ee7ad24b965ae3b798e5433abb70b458209f748656fbdd7ee2b` |
| Conteúdo                       | `namcap` com os mesmos cinco avisos do candidato, nenhuma biblioteca faltando, nenhum caminho pessoal e auxiliar `0755 root:root`                                                                                                                                                                                                             |
| Sessão isolada                 | Conferência curta do pacote da tag, em duas rodadas, sem falha                                                                                                                                                                                                                                                                                |
| Atualização e volta, em chroot | A partir da 0.2.0-1 e da 0.2.0-1.1, com volta idêntica, e por cima do candidato                                                                                                                                                                                                                                                               |
| Sistema real                   | Instalado às 17:51 (horário de Brasília). O programa é idêntico ao do pacote, e o auxiliar ficou `2755 root:alloy-hid`. **Sobre** mostra `0.3.0 · 623aebb`. No Hyprland, não há barra, botão de fechar nem **Controles de janela**, com **Sempre exibir** salvo antes no perfil. As preferências ficaram iguais                               |
| Publicação                     | GitHub Releases `v0.3.0`, às 17:53, com o ok do responsável, o pacote e o `SHA256SUMS`. O pacote baixado da release é idêntico ao local                                                                                                                                                                                                       |

## REF-079 · Encerrar a barra não abre o Alloy

**App compilado, 26/12/2026.** Build Stable de depuração em `/usr/bin`, no contêiner, com sway, Waybar 0.9.24 real e capturas da tela. Os dois defeitos foram reproduzidos antes da correção.

| Caso                                                                                                          | Antes                                                    | Depois                               |
| ------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- | ------------------------------------ |
| Fechar para a bandeja e encerrar a Waybar                                                                     | A janela abria                                           | Continua oculta                      |
| **Iniciar minimizado** e encerrar a Waybar                                                                    | A janela abria, como registrado na REF-069               | Continua oculta                      |
| Abrir a Waybar de novo                                                                                        | A janela já estava aberta                                | O ícone volta, com a janela oculta   |
| **Iniciar minimizado**, abrir, entrar em Configurações e trocar **Encerrar** por **Minimizar para a bandeja** | O ícone não aparecia, e fechar deixava o Alloy sem ícone | O ícone aparece na hora              |
| Trocar para **Encerrar** e de volta para a bandeja                                                            | Não ensaiado                                             | O ícone some e reaparece             |
| Alloy aberto antes da Waybar                                                                                  | Não ensaiado                                             | O ícone aparece quando a barra chega |
| **Abrir** no menu do ícone, depois de a barra voltar                                                          | Não ensaiado                                             | A janela abre                        |
| Waybar encerrada e Alloy aberto pelo lançador                                                                 | Não ensaiado                                             | A janela abre                        |
| Fechar a janela sem nenhuma barra                                                                             | Não ensaiado                                             | O Alloy encerra, como já previsto    |
| **Iniciar minimizado** sem nenhuma barra                                                                      | Não ensaiado                                             | A janela abre depois de 20 s         |

**Automatizado.** `platform::linux` cobre a espera da bandeja no início automático. **Não ensaiado:** o Hyprland e a Waybar do computador do usuário, GNOME, KDE e X11.

**Revisão (26/12/2026).** A revisão independente do commit `f1c0e09` não achou defeitos e repetiu os casos principais no app compilado, em sway com bandeja simulada. Depois da junção com o ícone branco (PR #135), as suítes de Rust passaram: 554 testes, 22 ignorados. O usuário autorizou o merge no mesmo dia.

## REF-071 — Balanço com Chat à esquerda e Game à direita

25/12/2026, sem headset real. A inversão fica no `BalanceControl`; o backend não mudou.

- **Automatizado** (`tests/dom/balance.test.mjs`): a ponta esquerda pede a posição 100 (só Chat) e a direita, −100 (só Game). Alça, preenchimento, número, texto do leitor de tela, rótulos das pontas e **Centralizar** seguem a nova ordem. As suítes de frontend passaram: 223 e 274 testes.
- **Tela** (Chromium, IPC simulado, temas claro e escuro, 1040 e 360 px): seta para a esquerda, Home, End e clique no trilho levam ao lado escrito naquela ponta.
- **App compilado, na revisão** (12aff03, canal Dev, WebKitGTK em X11, A50 simulado, mouse e teclado do sistema): clique na ponta esquerda dá 99,5 / 0,5; Home, 100 / 0; End, 0 / 100; cada seta anda 0,5 para o seu lado. No arrasto, alça, preenchimento, número e texto do leitor de tela andam juntos. Esc encerra o gesto e mantém o último valor aplicado, como antes. **Centralizar** volta a 50 / 50 e some. Em inglês, no tema escuro, nenhum texto é cortado.
- **Não ensaiado:** o som de cada ponta no A50 depois da inversão.

Revisão independente do commit `12aff03` sem defeitos. O usuário autorizou o merge do PR #129 em 26/12/2026.

## REF-081 · Aviso falso ao ligar o computador

26/12/2026, sem aparelho real. A falha foi reproduzida antes da correção com o leitor do A50 iniciado antes da preparação da segurança: ele publicava falha de comunicação e continuava nela depois da preparação.

**Automatizado.**

- **A50** (`a50_read.rs`), com a thread real do leitor, em segundo plano e com a Home aberta: durante a preparação não há falha; no fim dela, o leitor acorda sozinho e segue para a leitura. Se a preparação falhar, a falha aparece.
- **Notificações** (`inventory/mod.rs`): a mesma falha só conta depois de o Alloy estar pronto. A regra vale para qualquer modelo.
- **DEX** (`dex.rs`): a leitura espera a preparação, também quando ela ainda nem começou, em vez de responder que o mouse está em uso. O VATA já esperava; os dois agora usam a mesma função.
- Suítes de Rust: 555 testes passaram, 22 ignorados. Clippy sem avisos.

**Não ensaiado:** o login real no computador do usuário com a base conectada.

**Revisão (26/12/2026).** A revisão independente do `213bacf` achou que o VATA e o DEX ainda eram recusados se lessem antes de a preparação começar, e reproduziu no app compilado com DEX simulado. Corrigido. Se a preparação não puder ser iniciada, o Alloy agora mostra falha em vez de esperar sem fim.

## REF-070 — Animações da interface

26/12/2026, sem aparelho real, com a interface compilada e IPC simulado (A50, DEX e VATA conectados).

**CPU no WebKitGTK 2.52.6**, janela de 1280 × 800 em Xvfb, sem placa de vídeo: todo o desenho recai na CPU, então os números servem para comparar, não para prever o gasto num computador com aceleração. Cada rodada repete nove ações: lista, grade, abrir o VATA, trocar de tela, voltar, abrir as Configurações, abrir e fechar uma lista e voltar. Soma de todos os processos do WebKit, com a prévia RGB desligada.

| Situação                  | Antes da REF-070 | Com a REF-070 |
| ------------------------- | ---------------- | ------------- |
| Opção desligada, por ação | 106 a 117 ms     | 119 a 130 ms  |
| Opção ligada, por ação    | 105 a 148 ms     | 607 a 723 ms  |
| Interface parada, por 5 s | 0,2% a 0,8%      | 0,2% a 0,6%   |

Com a opção desligada, a página não criou animação nem transição, e o gasto ficou uns 7 ms por ação acima do anterior (mediana de quatro rodadas intercaladas, 119 contra 113 ms), menos que a variação entre rodadas iguais. Desligar economiza cerca de 80% do gasto por ação.

**Automatizado.** `tests/motion.test.mjs` recusa animação fora de `src/styles/motion.css` e `src/lib/motion.ts`. `tests/dom/motion.test.mjs` cobre entrada, aparelho novo, grade e lista, troca de telas, saída da janela e a opção desligada. Suítes de frontend: 227 e 289 testes.

**Tela.** Percurso inteiro no Chromium, quadro a quadro, nos temas claro e escuro, sem erro e sem sobra de cópias ou animações no fim; o mesmo percurso no WebKitGTK, no tema escuro. Com o cursor na borda de baixo do card, ele sobe sem tremer, a 1280 e a 360 px. Nenhuma rolagem horizontal surge ao trocar de tela.

**Não ensaiado:** o computador do usuário (Hyprland, WebKitGTK 2.54, aceleração por placa de vídeo) e as telas do A50 e do DEX com aparelhos reais.

## Release v0.4.0

### Verificações do CI fora do GitHub (26/12/2026)

Exceção da [política de release](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable), que o responsável repetiu em 26/12/2026 só para esta versão: o CI do GitHub está desativado. Os passos dos três jobs de `ci.yml` rodaram no commit `badaa2b`, num contêiner Ubuntu 24.04, como usuário comum, com Node 26.13.1, npm 12.2.0 e Rust 1.100.1. O registro deste resultado muda só a documentação.

| Job             | Resultado                                                                                                                                                     |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rust-core`     | Formatação, 206 testes do núcleo e contratos, sem falha                                                                                                       |
| `frontend`      | Classificador, versão (também com `--tag v0.4.0`), Prettier, ESLint, tipos, 230 + 289 testes e build, sem falha                                               |
| `desktop-linux` | Clippy com `-D warnings`, 583 testes do workspace sem falha e build Tauri de release. 22 testes ignorados, que pedem aparelho, sessão real ou medição própria |

### Retorno para a 0.3.0 no contêiner (26/12/2026)

As duas versões compiladas (`badaa2b` e a tag `v0.3.0`), canal Dev, WebKitGTK em X11, aparelhos simulados e o mesmo perfil descartável, criado pela 0.3.0. O nome do mouse e o aviso de bateria desligado foram postos direto no banco.

| Passo                                                 | Resultado                                                                     |
| ----------------------------------------------------- | ----------------------------------------------------------------------------- |
| A 0.4.0 abre o perfil da 0.3.0 e troca o tema         | Schema 10 mantido, sem migração nem cópia; tema salvo e nome do mouse na Home |
| A 0.3.0 abre o perfil usado pela 0.4.0 e troca o tema | Abre sem aviso, com o nome do mouse, e salva o tema                           |
| A 0.4.0 abre de novo                                  | Tema e nome mantidos; banco íntegro                                           |

O código que lê e grava as preferências é o mesmo nas duas versões. Pelo código, a 0.3.0 não lê `dex-recovery/` e respeita o bloqueio de conexão que a 0.4.0 deixa em `astro-usb-blocked/`. O ensaio não cobre o pacote, o auxiliar nem aparelhos reais.

### Pacote candidato 0.4.0-1 (26/12/2026)

Gerado no commit `9e81150`, fora do computador do usuário. Não é o pacote da release, que sai do checkout da tag.

| Verificação                    | Resultado                                                                                                                                                                                                                                                                                                                                                        |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compilação                     | `makepkg` num Arch limpo criado com `pacstrap`, em chroot, sem o `makechrootpkg`, que pede systemd. WebKitGTK 2.54.6, Node 26.15.1 e Rust 1.100.1. 5.493.965 bytes, SHA256 `e0781886d53bde012e19b54d7722902ca8d05907f9c860ea6d6fbccb9d7f8b3b`                                                                                                                    |
| Conteúdo                       | `namcap` sem erros, com cinco avisos: script de instalação que chama `systemd-sysusers`, `ld-linux` sem uso nos dois binários, `hicolor-icon-theme` implícito e `libayatana-appindicator`, carregada em execução. Nenhuma biblioteca faltando e CHANGELOG igual ao do commit. Sobre a 0.3.0, só entram a regra `72-alloy-engine-dex.rules` e o `LOGITECH_DEX.md` |
| Atualização e volta, em chroot | 0.3.0, 0.4.0, 0.3.0 e 0.4.0, com o pacote publicado da 0.3.0: auxiliar `2755 root:alloy-hid` em todas, e a regra do mouse entra e sai com a versão                                                                                                                                                                                                               |
| Abertura                       | O Alloy instalado abre no WebKitGTK do Arch, sem aparelhos, em X11                                                                                                                                                                                                                                                                                               |
| Roteiro da instalação          | Ensaiado com o pacote e um mouse falso no `/sys`: caminho normal, Alloy aberto no começo, volta para a 0.3.0, mouse sem acesso e resposta negativa                                                                                                                                                                                                               |

No computador do usuário, a instalação e o acesso ao mouse passaram, e o candidato foi recusado pelo defeito [a seguir](#mouse-em-sem-resposta-depois-de-reconectar-26122026).

### Mouse em "Sem resposta" depois de reconectar (26/12/2026)

No teste do candidato no computador do usuário, a instalação passou, o acesso ao mouse ficou só na interface de controle, pelo cabo e pelo receptor, e **Controles** mostrou os cinco níveis. Ao reconectar o receptor com a Home aberta, o cartão ficou em **Sem resposta** até o usuário abri-lo. O candidato foi recusado.

**Causa.** O Alloy lia o mouse assim que o receptor aparecia, antes de o mouse voltar ao rádio. Sem resposta, a leitura seguinte só vinha em 60 s fora da tela do mouse.

**Correção.** Nos 20 s depois de conectar, tenta de novo a cada 1 s. Depois disso, a cada 5 s com a Home à vista. **Buscar dispositivos** também lê o mouse ([ritmo](LOGITECH_DEX.md)).

A Stable compilada, com a Home aberta e o mouse simulado, sem abrir o cartão. Tempo até o cartão mostrar a carga:

| Reconexão                                   | Antes      | Depois |
| ------------------------------------------- | ---------- | ------ |
| Tira e põe o cabo                           | 1,3 s      | 1,4 s  |
| Tira e põe o receptor                       | 60,2 s     | 2,2 s  |
| Do receptor para o cabo                     | 1,4 s      | 1,4 s  |
| Do cabo para o receptor                     | 60,2 s     | 2,3 s  |
| Tira o cabo com o receptor ligado           | 60,2 s     | 2,3 s  |
| Mouse que leva 12 s para voltar ao receptor | sem ensaio | 12,5 s |
| Mouse ligado 30 s depois do receptor        | sem ensaio | 5,6 s  |

O mouse simulado leva 2 s para voltar ao receptor e 0,3 s para responder no cabo. Nada foi gravado nele. O A50 já espera a base e repete a leitura na Home (REF-064), e o cartão do VATA PRO mostra só a conexão USB, sem depender de leitura.

Dois testes novos no leitor do mouse, e o da reconexão falha sem a correção. Suíte Rust completa: 585 testes, 22 ignorados, sem falha, com `clippy` e contratos. A interface não mudou.

### Segundo pacote candidato 0.4.0-1 (26/12/2026)

Gerado no commit `480665a`, do mesmo modo que o primeiro. Não é o pacote da release.

- 5.508.878 bytes, SHA256 `755a53390317362d056722db92ce28b918b27571ff5479a6ac19ee59af473c41`.
- `namcap` com os mesmos cinco avisos. Sobre o primeiro candidato, só mudam o binário do Alloy, o `LOGITECH_DEX.md` e os metadados do pacote.
- Roteiro novo, com receptor e cabo um de cada vez e a Home aberta, ensaiado em chroot com o pacote e um mouse falso no `/sys`: caminho normal, os dois ligados no começo, Alloy aberto no começo, volta para a 0.3.0, mouse sem acesso e resposta negativa.

No computador do usuário, em 26/12/2026, das 23:33 às 23:35, a instalação passou sem interrupção:

- 0.4.0-1 instalada, com o binário igual ao do pacote e o auxiliar `2755 root:alloy-hid`.
- Receptor, cabo e receptor de novo, um de cada vez, com a Home aberta: nas três vezes o cartão voltou sozinho a mostrar a carga.
- Nas três, só a interface de controle do mouse ficou com acesso. Nada foi gravado nos aparelhos.

**Sem ver neste candidato:** os cinco níveis em **Controles**, vistos no primeiro. A leitura deles não mudou.

### Pacote da release v0.4.0 (27/12/2026)

O responsável aprovou o merge do PR #146 e a tag. Compilado num Arch limpo, fora do computador do usuário.

| Passo                         | Resultado                                                                                                                                                                                                                                                                                                                                                                                               |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tag                           | Anotada `v0.4.0` (objeto `608b08b`) no commit de merge `17cc7398f027e92abb4e1541f40bc7134c38708f`, criada à 00:00 (horário de Brasília) e enviada ao GitHub                                                                                                                                                                                                                                             |
| Origem                        | `make-source.sh` no commit do merge, antes da tag. Repetido depois com `v0.4.0`, deu a mesma receita e as mesmas somas de origem                                                                                                                                                                                                                                                                        |
| Compilações                   | Duas com `makepkg`, no mesmo Arch limpo dos candidatos, sem `makechrootpkg`. Os 62 itens instalados têm tipo, modo, dono e conteúdo idênticos. `.PKGINFO` e `.BUILDINFO` só diferem na data, e o `.MTREE`, nas datas e nas somas desses dois. Pacote da primeira: `alloy-engine-0.4.0-1-x86_64.pkg.tar.zst`, 5.508.914 bytes, SHA256 `b8d2022b11c533ac7c5ad8e3cde5a4e0242e72fff6e0cadda891f6ab3cce855c` |
| Conteúdo                      | `namcap` com os mesmos cinco avisos. Sobre o segundo candidato, só mudam o CHANGELOG, o commit gravado no binário e os metadados                                                                                                                                                                                                                                                                        |
| Instalação e volta, em chroot | Por cima do segundo candidato, com volta para a 0.3.0, senha recusada, mouse sem acesso e janela fechada no meio                                                                                                                                                                                                                                                                                        |
| Sistema real                  | Instalado às 00:04 por cima do segundo candidato. O programa é idêntico ao do pacote, **Sobre** mostra `0.4.0 · 17cc739`, e o acesso ao mouse passou pelo receptor. Nada foi gravado nos aparelhos                                                                                                                                                                                                      |
| Publicação                    | GitHub Releases `v0.4.0`, às 00:05, com o ok do responsável, o pacote e o `SHA256SUMS`. O pacote baixado da release é idêntico ao local                                                                                                                                                                                                                                                                 |

## Release v0.5.0

### Pacote candidato 0.5.0-1 (27/12/2026)

Compilado do commit `e09a8d2`, com código igual ao da `main` `d86ccd5`, num Arch limpo fora do computador do usuário. Depois dele, a branch só muda documentação.

| Passo                                | Resultado                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Pacote                               | `alloy-engine-0.5.0-1-x86_64.pkg.tar.zst`, 5.542.356 bytes, SHA256 `019fcd1bb5545bbad62b0c7536e6561086ec150acdffe642c1e5fe5defaf2603`. Uma compilação; a comparação de duas fica para o pacote final                                                                                                                                                                                            |
| Conteúdo                             | Os mesmos 62 itens da 0.4.0 e os mesmos cinco avisos do `namcap`. Regras udev iguais                                                                                                                                                                                                                                                                                                            |
| Atualização e volta                  | 0.4.0, 0.5.0, 0.4.0 e 0.5.0, em chroot. O auxiliar do teclado troca a cada passo e fica com `root:alloy-hid` e modo `2755`                                                                                                                                                                                                                                                                      |
| Uso, com os três aparelhos simulados | No pacote instalado: três cartões na Home, sem o botão de busca; mouse de volta sozinho 2,5 s depois de reconectar o receptor; margens das Configurações iguais a 1920 px (560 / 560); pesquisa por "anima"; F5 na Home, no A50, no VATA e no DEX, com os títulos no mesmo lugar; foto inclinada arrastada. Duas passagens limpas e uma com a janela do teste fechada no meio. Nenhuma gravação |
| Setas na direção do VATA             | Cada toque é uma gravação. A partir de um efeito com direção, duas; a partir do Corredor, quatro, com o original devolvido                                                                                                                                                                                                                                                                      |

No ensaio, o descritor do A50 é inventado: o real não existe fora do computador do usuário. Por isso o binário ensaiado difere do pacote só nesse hash.
**No computador do usuário (27/12/2026, à noite, `e09a8d2`):** instalado e testado com os aparelhos reais, sem gravação. Passou tudo, menos a volta do mouse: depois de repor o receptor, ficou sem carga por mais de 95 s, mesmo com F5. O roteiro não pedia para mexer o mouse. No simulado, um mouse dormindo dá o mesmo resultado, e a carga volta segundos depois de ele acordar. Confirmado no mouse real com o [terceiro candidato](#terceiro-pacote-candidato-050-1-28122026).

### Segundo pacote candidato 0.5.0-1 (28/12/2026)

Compilado do commit `db3c75f`, com código igual ao da `main` `4eff48f`: o anterior mais a barra do balanço (REF-088). Depois dele, a branch só muda documentação. A versão é a mesma do primeiro: o que os distingue é o commit em **Sobre**.

| Passo                                                 | Resultado                                                                                                                                                                                                                             |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Testes, no mesmo commit                               | 256 e 343 da interface e 611 do workspace Rust, sem falha (22 ignorados, que pedem aparelho ou sessão real). Versão, Prettier, ESLint, tipos, `fmt`, contratos e Clippy também                                                        |
| Pacote                                                | `alloy-engine-0.5.0-1-x86_64.pkg.tar.zst`, 5.541.633 bytes, SHA256 `ecd40167e89c24ac823309b5213aeca15c68f66fc6a206a9ba578cba84c973d9`. Mesmos itens, regras udev e avisos do `namcap` do primeiro                                     |
| Atualização e volta                                   | 0.4.0, primeiro candidato, segundo candidato, 0.4.0 e segundo candidato, em chroot. Binário e auxiliar trocam a cada passo, com `root:alloy-hid` e modo `2755`                                                                        |
| Mouse que dorme, simulado                             | Receptor reposto na Home e mouse parado por 25 s: sem carga. Ao acordar, carga em cerca de 5 s                                                                                                                                        |
| Barra do balanço, com A50 e saídas de áudio simulados | Seguiu os botões até as duas pontas, travou com o aviso certo e voltou ao meio. Um arraste baixou a saída Chat a 0,11; um aperto no headset a devolveu a 1,0. Headset desligado: volta a ser só do computador; religado, a acompanhar |
| Teste cortado com um volume baixado                   | O Alloy aberto em seguida devolveu o volume                                                                                                                                                                                           |

O A50 simulado não recebeu nenhum relatório fora das leituras conhecidas. **Falta:** instalar e ver a barra e a volta do mouse com os aparelhos reais, e ouvir se o outro lado fica mudo em cada ponta.

**Recusado no ensaio (28/12/2026):** em 1 de 7 passagens com aparelhos simulados, no computador do usuário, o headset desligou entre a consulta de estado (`0x54`) e a do balanço (`0x72`), e o Alloy bloqueou a base. Forçada, a falha se repete sempre. Não foi testado com aparelhos reais.

### Terceiro pacote candidato 0.5.0-1 (28/12/2026)

Compilado do commit `fa67ea7`: a `main` `4eff48f`, a versão e a correção do PR 153 (`36bffe0`), mesclado depois na `main` `05579cb` com o mesmo código. Depois dele, a branch só muda documentação.

| Passo                                                           | Resultado                                                                                                                                   |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Testes, no mesmo commit                                         | 256 e 343 da interface e 612 do workspace Rust, sem falha (22 ignorados). Versão, Prettier, ESLint, tipos, `fmt`, contratos e Clippy também |
| Pacote                                                          | 5.531.827 bytes, SHA256 `d12d07f53d6a82e40aa873587e4b011750c69d214cbfd88d49e3d43c1f198ff9`. Mesmos itens e avisos do `namcap`               |
| Atualização e volta                                             | 0.4.0, segundo candidato, terceiro, 0.4.0 e terceiro, em chroot, com o auxiliar em `root:alloy-hid` e modo `2755`                           |
| Headset desligado ao receber `0x72`, `0x7c` ou `0x68`, simulado | Sem bloqueio nos três casos. A barra volta a ser só do computador e, ao religar, a acompanhar                                               |
| Sessão curta, simulada                                          | Quatro passagens limpas. Janela fechada com um volume baixado, Ctrl+C e senha errada: volumes devolvidos e Alloy reaberto                   |

**No computador do usuário (28/12/2026, à noite), com os aparelhos reais: passou, 15 de 15 itens, sem nenhuma gravação.** Antes, sete ensaios inteiros com aparelhos simulados, no mesmo computador, também passaram.

- **Mouse:** depois de repor o receptor, a carga voltou 6,2 s depois do pedido para mexer o mouse. Parado, tinha ficado sem ela por 25 s, o que combina com o mouse dormindo no teste do primeiro candidato.
- **Barra do balanço:** seguiu os botões Game e Chat do A50 até as duas pontas, e só o som do lado escolhido ficou. Um aperto no headset desfez o arraste feito na tela.
- **Headset desligado e religado com Controles aberta:** a base não ficou bloqueada, e a barra voltou a acompanhar.
- **Sobre** mostrou `fa67ea7`.

**Sem prova no aparelho:** o headset desligar exatamente entre o estado e a consulta seguinte, e as setas na paleta do VATA.

### Setas na direção, no VATA real (29/12/2026)

Com o `fa67ea7` instalado, a partir do Corredor, com autorização do responsável para as gravações.

- **Visto por ele:** o contorno apareceu inteiro em **Direção**, e a luz mudou de sentido a cada seta. A direção também mudou na tela.
- **Leitura automática: inconclusiva.** As duas leituras do teclado, uma depois de cada seta, vieram iguais, e não comprovaram a mudança.
- **Causa não provada.** O roteiro lê uns 2 s depois de a tela mudar. A segunda seta pode ter vindo antes da primeira leitura, ou essa leitura pode ter vindo antes da gravação: a tela mostra a escolha enquanto a gravação está em curso, com os controles travados, e volta ao valor lido se ela falhar. Isso é intencional e vale para os outros ajustes do teclado.
- **No fim:** o Corredor voltou, e a iluminação foi conferida igual à de antes.

### Verificações do CI, fora do GitHub (29/12/2026)

O CI do GitHub está desativado, e o responsável repetiu a [exceção](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable) só para esta versão. No commit `bdb402f`, num Arch limpo, os comandos dos três jobs passaram: 7 testes do classificador, 256 e 343 da interface e 612 do workspace Rust (22 ignorados, que pedem aparelho ou sessão real), mais versão, Prettier, ESLint, tipos, compilação da interface, `fmt`, contratos e Clippy. O binário de release é o do pacote. Depois dele, só mudou texto.

### Pacote da release v0.5.0 (29/12/2026)

O responsável aprovou o merge do PR #152, a tag, a publicação e a instalação. Compilado num Arch limpo, fora do computador do usuário.

| Passo                          | Resultado                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tag                            | Anotada `v0.5.0` (objeto `6b8abf9`) no commit de merge `80899f3baf5e0eada7f987cb0d97d824076b93b4`, criada no computador do usuário em 29/12/2026 e enviada ao GitHub                                                                                                                                                                                                                                                              |
| Origem                         | `make-source.sh` no commit do merge, antes da tag. Repetido depois com `v0.5.0`, deu a mesma receita e a mesma soma de origem                                                                                                                                                                                                                                                                                                     |
| Compilações                    | Duas com `makepkg`, no mesmo Arch limpo dos candidatos, sem `makechrootpkg`. Os 62 itens instalados têm tipo, modo, dono e conteúdo idênticos. O `.PKGINFO` saiu igual, e o `.BUILDINFO` só difere na pasta da compilação. No `.MTREE`, só muda a soma do `.BUILDINFO`. Pacote da primeira: `alloy-engine-0.5.0-1-x86_64.pkg.tar.zst`, 5.531.981 bytes, SHA256 `9358ad986befe835d1453228d86537ac3ee413b6676857a46d5cd71e778d8f69` |
| Conteúdo                       | Mesmos itens da 0.4.0 e os mesmos cinco avisos do `namcap`                                                                                                                                                                                                                                                                                                                                                                        |
| Atualização e volta, em chroot | 0.4.0, candidato anterior, final, 0.4.0 e final, com o auxiliar em `root:alloy-hid` e modo `2755`                                                                                                                                                                                                                                                                                                                                 |
| Instalação simulada            | Uma passagem completa e uma com a janela fechada na hora da senha, sem gravação nos aparelhos                                                                                                                                                                                                                                                                                                                                     |
| Sistema real                   | Instalado entre 01:09 e 01:10 por cima do terceiro candidato. O programa é idêntico ao do pacote, e **Sobre** mostra `80899f3`. Nada foi gravado nos aparelhos, e o Alloy do usuário voltou aberto                                                                                                                                                                                                                                |
| Publicação                     | GitHub Releases `v0.5.0`, às 00:57 (horário de Brasília), com o ok do responsável, o pacote e o `SHA256SUMS`. O pacote baixado da release é idêntico ao local, e o SHA256 informado pela API é o mesmo                                                                                                                                                                                                                            |

## Release v0.6.0

### Ensaio da instalação (31/12/2026)

Num Arch em contêiner, sem GPU e sem aparelhos, com a 0.5.0 instalada pelo pacman. Uma 0.6.0 e uma 0.6.1 do mesmo código, compiladas num Ubuntu 24.04 limpo, com chave descartável, servidor local e assinatura feita fora da máquina que compila. Duas passagens, cada uma num sistema novo, com o aplicativo Stable compilado.

| Passo                                                                  | Resultado                                                                                                                   |
| ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| Instalar por cima da 0.5.0 e depois `pacman -R`                        | Passou. As regras e o auxiliar novos ficam, o grupo `alloy-hid` e `/run/alloy-hid` continuam, e nada do pacote antigo sobra |
| Início automático ligado na 0.5.0                                      | Continua ligado e abre a 0.6.0                                                                                              |
| Aviso **Atualização pronta**, e **Reiniciar e atualizar** para a 0.6.1 | Passou, sem senha                                                                                                           |
| Pacote com um byte trocado                                             | Baixado e recusado. Nada muda                                                                                               |
| Versão nova que fecha ao abrir                                         | A anterior volta sozinha e avisa                                                                                            |
| Remover e reinstalar a 0.5.0                                           | Passou                                                                                                                      |
| Preferências                                                           | Iguais do começo ao fim                                                                                                     |

- `tests/appimage.test.mjs` cobre a assinatura fora da máquina que compila, a recusa de outra chave, senha ou arquivo, e a entrada do início automático.
- `fontes.sh` reuniu todas as fontes do pacote, com as do type2-runtime, da libfuse e do squashfuse, em 515 MB.
- Uma imagem de Ubuntu com bibliotecas modificadas, mesmo compilando sem erro, é recusada por `fontes.sh`, que não encontra a fonte da versão. O pacote precisa sair de um Ubuntu limpo.

### Ensaio da sessão no computador do responsável (31/12/2026)

O roteiro da sessão rodou inteiro num Arch em contêiner, com a 0.5.0 do pacman, o pacote candidato do commit `57e7e86`, `sudo` e auxiliar de verdade e os três aparelhos simulados. No pacote do ensaio, só o hash do descritor do A50 foi trocado, porque o real não existe fora do computador.

| Parte                                                                                            | Resultado                                                                                        |
| ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| Criar a chave, instalar, religar os três aparelhos, headset no suporte três vezes e tela         | Duas passagens limpas, sem gravação nos aparelhos                                                |
| Senha recusada, janela fechada na senha da chave, na do computador ou ao religar o USB, e Ctrl+C | O roteiro para sem deixar nada pela metade, e a repetição termina                                |
| Base simulada que recusa a leitura e segue dizendo "ligado"                                      | Bloqueia, como deve; o roteiro anota `answer_72_status_1_length_20` e pede para reconectar o USB |
| Voltar para a 0.5.0                                                                              | Passou, com a linha do Hyprland devolvida                                                        |
| Assinar, publicar e instalar pelo comando oficial, com um GitHub simulado                        | Duas passagens limpas; senha errada, envio cortado e arquivo alterado no envio não publicam nada |

**Falta:** a sessão com os aparelhos reais, no Hyprland com GPU, e o download pelo GitHub.

### Teste da devolução do volume (31/12/2026)

`opening_after_a_crash_gives_back_what_the_balance_left_low` falhava às vezes com a máquina carregada: 9 vezes em 1.990 execuções, oito em paralelo. O defeito era do teste, que lia o volume depois de a devolução ser assumida e antes de ser escrita. No aplicativo, a devolução e o encerramento correm no mesmo trabalhador, em ordem, e o volume do Chat ou do Game volta sempre. Com o teste corrigido, nenhuma falha em 1.928 execuções.

## REF-087 · Painéis no centro da janela

Medido em 26/12/2026 no WebKitGTK do contêiner, com a interface compilada e IPC simulado, nas Configurações do Alloy e em todas as telas do A50, do VATA PRO e do DEX. Margens dos painéis até as bordas da janela, esquerda e direita, com a barra de rolagem sobreposta:

| Janela  | Configurações, antes | Depois    | Configurações dos aparelhos, antes | Depois        |
| ------- | -------------------- | --------- | ---------------------------------- | ------------- |
| 1920 px | 680 / 440            | 560 / 560 | 352 / 288                          | 320 / 320     |
| 1280 px | 360 / 120            | 272 / 272 | 106,8 / 42,8                       | 106,8 / 106,8 |

- Com a barra clássica, de 21 px: 560 / 560 e 293 / 293 nas Configurações; 320 / 320 e 127,8 / 127,8 nos aparelhos.
- A 360 e 780 px, o conjunto de lista e painéis tem margens iguais, de 24 px, sem rolagem horizontal.
- Entre 937 e 1184 px, as margens não são iguais: os painéis ficam em 640 px, e o vazio cresce só à direita, até eles chegarem ao centro. A 950 px, a lista fica a 28,5 px da esquerda, e os painéis, a 41,5 px da direita; a 1110 px, 32 e 198 px.
- A Home já estava no centro. Com a barra clássica, ela deixa de se deslocar quando a rolagem aparece.
- Com o PR da pesquisa (REF-075) juntado localmente, as margens das Configurações são as mesmas, e o campo termina na borda direita dos painéis.
- `tests/centering.test.mjs` calcula as margens a partir do CSS, de 360 a 3840 px, com e sem barra. Com o CSS anterior, os nove testes falham.

**Falta:** ver no app instalado, no Hyprland do usuário.

## REF-083 · Setas na direção e na paleta do VATA

26/12/2026, sem teclado real. Tab entra pela opção marcada, e cada toque de seta aplica a opção vizinha, como já acontece com as setas de Brilho e Velocidade. Segurar a seta vale um passo, para não encadear alterações no teclado.

- **Automatizado** (`tests/dom/vata-choices.test.mjs`): entrada do Tab, com e sem valor reconhecido; volta nas pontas; ordem da tela diferente da ordem dos valores; seta segurada; Alt, Ctrl e Super com seta ignorados; foco devolvido à opção depois da alteração pendente.
- **Tela** (WebKitGTK em X11, IPC simulado com 250 ms por alteração, temas claro e escuro, mouse e teclado do sistema), com A Nuvem e Surmount: Tab, as quatro setas, Espaço na opção marcada (nada é enviado), seta segurada por 1,5 s (uma alteração), Tab e Shift+Tab saindo e voltando, e seta depois de um clique. O contorno só aparece depois de Tab.
- **Corrigido no ensaio:** a borda do grupo de direção cortava o contorno de foco, que agora fica por dentro.
- **Revisão** (26/12/2026, `b43a2e4`), no aplicativo compilado com VATA simulado, nos dois temas: sem defeitos. Setas em sequência rápida podem valer como uma, porque o grupo fica desabilitado até a alteração terminar.
- **No teclado real (29/12/2026):** a direção, [vista pelo usuário](#setas-na-direção-no-vata-real-29122026), com a leitura automática inconclusiva. A paleta não foi ensaiada nele.

## REF-084 · Foto inclinada no recorte largo

26/12/2026. Uma posição fora do limite agora vai para o ponto permitido mais próximo, calculado de uma vez. Antes, o cálculo do recorte largo dependia da posição já limitada, e o ajuste seguinte movia a foto de novo.

- **Automatizado** (`tests/framing.test.mjs`): limitar duas vezes dá o mesmo que limitar uma, e um passo na posição pedida nunca vira um salto, em 5 proporções, 4 escalas e 19 rotações, nos dois recortes. O teste falha com o cálculo anterior. Continuam valendo a garantia de que a imagem não some e a faixa que o núcleo aceita.
- **Comparação com o cálculo anterior**, em 300 mil enquadramentos sorteados: no recorte largo, limitar de novo movia a foto em 14% dos casos, e agora em nenhum. No recorte quadrado, nada muda além do arredondamento, de no máximo 0,1% por eixo.
- **Revisão** (26/12/2026, `b43a2e4`), no aplicativo compilado: foto larga inclinada junto da borda, por setas, arraste e roda, sem salto; salvar e reabrir devolve a mesma posição. Sem defeitos.

## REF-085 · Home sem o botão de buscar dispositivos

27/12/2026, sobre o commit `fbb7e03` do PR da v0.4.0.

- `tests/dom/home-search.test.mjs`: só grade e lista ao lado do título, no sistema e na demonstração, com a detecção ligada e desligada; aparelho ligado, desligado e reconectado aparece sem nenhuma busca; descoberta com falha, indisponível ou degradada mantém **Buscar dispositivos** no aviso, que some ao recuperar. Com o botão antigo, sete dos oito testes falham. Os testes que clicavam no botão passaram a receber o inventário pelo canal, como no aplicativo.
- `npm test`: 230 testes de unidade e 297 em DOM simulado, sem falha. `lint`, `typecheck` e `format:check` passaram. O Rust não mudou e não foi rodado de novo.
- WebKitGTK do contêiner, com IPC simulado: Home nos dois temas, a 400 px e com a descoberta em falha.
- Pela leitura do código (`discovery.rs` e `Supervisor::reconcile`): os eventos do udev e a conferência de 30 s incluem aparelhos novos só com a detecção ligada; F5 e **Recarregar** incluem sempre.

**Sem ver no computador do usuário:** a Home sem o botão. A reconexão automática do mouse com a Home aberta já passou nele com o [segundo pacote candidato](#segundo-pacote-candidato-040-1-26122026).

## REF-075 · Pesquisa nas Configurações

- **Automático:** `tests/settings-search.test.mjs` confere os exemplos aprovados, as outras palavras nos dois idiomas e o catálogo. `tests/dom/settings-search.test.mjs` monta o App: filtro, contagem por categoria, ajuste no resultado, rolagem devolvida, Esc em três passos, Ctrl+F, diálogo sem filtro e abertura do aparelho. Também acha cada linha da página pelo próprio nome, devolve o foco à lupa quando o campo some e limpa a pesquisa quando uma importação termina com a linha escondida.
- **WebKitGTK real, com IPC simulado (26/12/2026):** teclado e ponteiro por `xdotool`, nos dois temas, em 1104 × 720 e 360 × 640. Pesquisas "anima", "modo noturno", "layout", "bluetooth" e "notifica". A rolagem de 700 px voltou ao limpar por Esc e pelo X. Sem rolagem horizontal. Em 360 px, Esc e X devolvem o foco à lupa. A prévia e a falha de uma importação, com a busca trocada durante a escolha do arquivo, aparecem na tela (escuro em 360 px, claro em 1104 px).
- **Depois de juntar a main com a v0.4.0 e a REF-087 (27/12/2026):** os roteiros do WebKitGTK repetidos com os mesmos resultados. Painéis a 560 / 560 px das bordas em 1920 e a 272 / 272 em 1280, com o campo alinhado à borda direita deles.
- **Movimento (27/12/2026):** o bloco que a busca traz sobe como os cards (REF-070); os que já estavam, e a página devolvida ao limpar, não se movem. `tests/dom/motion.test.mjs` confere. Com a pesquisa ativa, os painéis seguem no centro: 560 / 560 e 272 / 272.
- **Falta:** ver no aplicativo instalado, no Hyprland, e ouvir com leitor de tela.

## REF-082 — Cor por tecla no Customizável

26/12/2026. Passou no teclado simulado e, no mesmo dia, no teclado real.

**Automatizado.**

- **Núcleo e auxiliar:** leitura da paleta só no slot 0 e no efeito 20; gravação só dos blocos que mudaram, numa transação; índices sem tecla preservados; falha em cada relatório; recusa de `10` e `11` fora dos blocos inteiros do slot 0; argumento do auxiliar limitado às 106 cores.
- **Cores originais** (`inventory/vata.rs`): guardadas antes da primeira gravação, nunca substituídas, e gravação recusada se o arquivo não puder ser lido.
- **Tela** (`tests/vata-keys.test.mjs` e `tests/dom/vata-keys.test.mjs`): clique, Ctrl + clique, arraste, Esc, setas e espaço; uma gravação por botão; **Desfazer**, **Descartar** e Ctrl + Z; releitura sem perder o que falta gravar; falta de confirmação e nova tentativa depois de reconectar; leitura sem cores e modo só leitura.

**App compilado** (canal Dev, WebKitGTK 2.52.6 em X11, teclado de bancada em memória, mouse e teclado do sistema): escolher WASD por Ctrl + clique, trocar a cor pelo seletor, arrastar, descartar, gravar e abrir o menu, nos dois temas e em 360 px. Em 360 px, o teclado mantém o tamanho e rola para os lados.

**Revisão (26/12/2026).** A revisão independente do `37c0cd7` não achou defeitos na gravação, com falhas em cada um dos sete blocos, e achou dois na tela, corrigidos e repetidos no app compilado: soltar o botão fora da prévia deixava o arraste preso, e o Esc numa amostra de cor perdia o foco, que agora vai à prévia.

### Roteiro no teclado real

Exige autorização própria: são **5 gravações**, contando as duas da devolução (3 se o Customizável já estiver ativo). Só quando o teclado não confirma uma das duas últimas, a devolução é refeita depois de reconectar, com até 7 ao todo. Cada gravação de cores escreve até 7 blocos na flash. Requer o auxiliar desta versão, Alloy Dev com `ALLOY_VATA_READ=helper ALLOY_VATA_WRITE=enabled`, perfil 1 ativo e a iluminação acesa.

Um roteiro automatizado, mantido fora do repositório, aciona a tela pela acessibilidade, relê o teclado e compara byte a byte depois de cada gravação. Guarda a iluminação em disco antes da primeira e as cores, que só podem ser lidas no Customizável, antes de mudá-las.

1. Pelo Alloy, escolher **Customizável** (gravação 1).
2. Pelo auxiliar, dar a cada tecla uma cor diferente da vizinha de fileira, com a tecla depois do AltGr como a única branca (gravação 2). Comparar com a prévia do Alloy.
3. Tirar o cabo, esperar 5 s e religar. As cores continuam.
4. Pelo Alloy, dar uma cor a cada grupo e gravar (gravação 3).
5. Pelo Alloy, **Restaurar cores originais** e gravar (gravação 4). Voltar ao efeito anterior (gravação 5).

Se uma gravação não for confirmada, reconectar o teclado. A escolha continua na prévia, e as cores originais, em `vata-keys-original.json`.

**Ensaio (26/12/2026):** Alloy e auxiliar compilados em modo release, com um teclado simulado no lugar do nó `hidraw`: 50 situações, limpas duas vezes seguidas. Incluem trocar o auxiliar anterior pelo novo, cada gravação ignorada ou sem resposta, cabo solto, e Ctrl + C, janela fechada ou processo morto no meio de cada gravação. Como o desenho é gravado fora do Alloy, o roteiro entrega a ele as cores originais, e esse arquivo só é exercitado na leitura.

**Resultado no teclado real (26/12/2026, 18:55 a 18:59, `b919293`): passou**, com autorização do usuário e exatamente 5 gravações: quatro pelo Alloy e a 2 pelo auxiliar.

- Cada gravação foi relida e bateu com o esperado. Depois de reconectar, registros e paleta voltaram iguais byte a byte.
- O usuário confirmou o desenho comparado com a prévia, as cores depois de reconectar, as cores por grupo e a iluminação final, no efeito Corredor. No fim, os registros eram os do começo.
- A tecla branca, depois do AltGr, é a **Fn**. A prévia a mostrava como uma segunda **Super**; o desenho do VATA foi corrigido depois do teste, sem mudar índices nem gravação.
- **Não exercitado no teclado real:** teste cortado no meio, gravação sem confirmação e o Alloy criar sozinho `vata-keys-original.json`.
- **Depois da correção da Fn:** 206 e 349 testes Rust e 232 e 296 da interface passaram. No app compilado, com teclado de bancada, a prévia mostra Fn. O auxiliar já instalado continua valendo.
- **Animações (27/12/2026):** o ícone de espera ao gravar e o contorno das amostras seguem o [catálogo](docs/ANIMACOES.md). App compilado de novo com a `main` da v0.5.0, nos dois temas.

## REF-086 — Painéis parados durante a leitura

27/12/2026, sem aparelho real, com IPC e tempos de leitura simulados (A50, DEX e VATA conectados), a 1280 × 800.

**Automatizado.** `tests/dom/wait.test.mjs` cobre Home, A50, VATA e DEX: blocos iguais antes, durante e depois da leitura; "—" sem "Indisponível" na espera; aviso só depois de 0,4 s; sinal imediato e mínimo de 0,6 s na recarga pedida; releitura do VATA com os valores à vista e sem nenhum envio; falha que tira os valores; nada animado nem medido com a opção desligada. A espera do Equalizador está em `tests/dom/slot-memory.test.mjs`. Com a `main` da v0.5.0 dentro, cobre também o aviso de base bloqueada do A50, que só entra depois da leitura e desliza; `tests/dom/vata-keys.test.mjs` cobre a cor por tecla: na releitura as cores por gravar continuam e **Gravar no teclado** não envia nada, e na primeira leitura há "—" e nenhuma cor. Na releitura do VATA, só o que ela travou fica sem se apagar: um controle já desabilitado não muda de opacidade. Suítes de frontend: 256 e 338 testes.

**Tela, no Chromium.** Quadro a quadro, com leituras de 0,15 s e de 1,2 s: nenhum bloco mudou de lugar por causa de uma leitura. Antes, os cards da Home desciam 124 px e o painel do VATA, 34 px. F5 em sete telas (Home, Controles, Equalizador e Configurações do A50, Iluminação e Configurações do VATA, Configurações do aplicativo), no escuro, no claro e com a opção desligada: o sinal apareceu em todas.

**Depois de juntar a `main` da v0.5.0**, no Chromium, com leituras de 0,7 s, nos dois temas e com a opção desligada: VATA no Customizável com quatro teclas por gravar e volta à janela, A50 com a base bloqueada em Controles e no Equalizador, e F5 nas Configurações com pesquisa aberta, também a 560 px. Durante a leitura nenhum bloco mudou de lugar, o campo de pesquisa ficou parado e nada foi enviado ao teclado. Na primeira visita ao VATA, sem saber o efeito, o painel ainda muda de altura quando a resposta chega.

**CPU no WebKitGTK**, medida antes dessa junção, com a medição da REF-070, duas rodadas intercaladas com a `main`:

| Situação                  | `main`       | Com a REF-086 |
| ------------------------- | ------------ | ------------- |
| Opção desligada, por ação | 191 e 301 ms | 189 e 197 ms  |
| Opção ligada, por ação    | 781 e 806 ms | 786 e 818 ms  |
| Interface parada          | 0,2% a 0,8%  | 0,2% a 0,4%   |

Com a opção desligada, nenhuma animação foi criada.

**Não ensaiado:** o computador do usuário, os aparelhos reais e o tempo real de cada leitura.

## REF-093 — Painel do VATA parado na primeira visita

29/12/2026, sem teclado real, com IPC simulado e 19 efeitos. A espera desenha os controles do último efeito lido, com "—", e esse efeito fica guardado entre aberturas (`alloy-engine:vata-effect`, no `localStorage` da janela). Ele não é mostrado nem enviado ao teclado. Sem ele, a espera mostra só efeito e brilho, que todo efeito tem.

**Automatizado.** `tests/dom/wait.test.mjs`: em cada efeito, com e sem o efeito guardado, os controles da espera continuam nos mesmos lugares depois da leitura, e nenhum valor nem o nome do efeito aparece antes dela; um valor guardado inválido não conta. Frontend: 256 testes de unidade e 345 em DOM simulado, sem falha.

**Medido no Chromium**, 19 efeitos a 1280, 900, 560 e 360 px:

| Situação                        | Painel muda de altura | Um controle some ou sai do lugar |
| ------------------------------- | --------------------- | -------------------------------- |
| v0.5.0, primeira visita         | 59 de 76              | 24 de 76                         |
| Efeito já lido neste computador | 1 de 76               | 1 de 76                          |
| Nenhum efeito lido ainda        | 76 de 76, para baixo  | 3 de 76                          |

As duas últimas linhas deram o mesmo no escuro em português e no claro em inglês.

**Limites.**

- Primeira leitura de todas: os outros controles entram abaixo, e o painel cresce para baixo, sem nada depois dele. No **Customizável** com a janela a 900 px ou menos, a prévia também cresce e empurra o painel.
- Efeito trocado fora do Alloy desde a última leitura: a espera tem a forma do efeito anterior, e o painel pode mudar de altura uma vez. Efeito e brilho ficam no lugar, salvo no caso do **Customizável** acima.
- **Customizável** a 420 px ou menos: as cores em uso quebram a linha e somam 40 px.

**Aplicativo compilado**, no WebKitGTK 2.52.6, com o teclado de bancada e a leitura atrasada em 4 s só na cópia do ensaio: aberto, lido, encerrado com SIGTERM e aberto de novo. Na segunda abertura a espera já tinha os três controles do Spectrum.

**Não ensaiado:** o teclado real e o computador do usuário.

## REF-088 — Balanço que acompanha os botões do headset

**No A50 real, só leitura, 27/12/2026.** Um roteiro à parte, sem o aplicativo, consultou `0x72` uma vez por segundo enquanto o usuário apertava os botões: 50 consultas, todas respondidas, nenhum relatório espontâneo. Parado em 126; Game até 255 (206 no caminho); Chat até 0 (200, 160, 70, 10); volta por 80 até 130. O balanço padrão, `0x77`, ficou em 126 antes e depois.

**Automatizado.** Núcleo: consulta `0x72` e respostas malformadas; só Controles pergunta, uma vez por segundo e sempre depois de a base dizer que o headset está ligado; cada parada dos botões move a barra, e 126 e 130 são o centro; toda posição alcançável com o headset de −99 a 99 volta igual depois da conta. Áudio, com saídas simuladas: a barra segue o headset sem escrever volume; um aperto desfaz o balanço do computador; a mesma leitura de novo não conta como aperto; um segundo aperto, ou o headset desligado, enquanto o primeiro espera na fila também termina no neutro; um aperto visto com a tela fechada vale ao voltar; na ponta, o pedido da tela é recusado. Tela (`tests/dom/balance.test.mjs`): textos, trava, Centralizar, movimento e nada animado com a opção desligada ou ao arrastar.

**Simulação.** `ALLOY_SIMULATION_SCENARIO=present ALLOY_ASTRO_DEMO=balance` abre o Alloy com alguém apertando os botões a cada 2,5 s: Game até o fim, centro, Chat até o fim e volta. O aplicativo Dev compilado foi conferido no WebKitGTK 2.52.6: ciclo inteiro gravado no tema escuro; no claro, a ponta travada e o arraste até o centro com o headset em 75% para o Game.

**Aplicativo com a base simulada, 28/12/2026.** Alloy Dev compilado, com o hash do descritor trocado só na cópia do ensaio e um A50 simulado em `/dev/hidraw0`. Em Controles, uma consulta `0x72` por segundo, cada uma depois do estado. Desligar o headset foi notado em cerca de um segundo, e as consultas pararam; ao religar, voltaram. No Equalizador e na Home, nenhuma. A base não ficou bloqueada. O contêiner não tem as saídas de áudio do A50, então nesse ensaio a barra ficou sem valor; a barra foi vista na demonstração, e a junção com o áudio está nos testes automatizados.

**Headset desligado no meio da leitura, 28/12/2026.** O ensaio do candidato da v0.5.0 com aparelhos simulados bloqueou a base em 1 de 7 passagens: o headset desligou entre a consulta de estado e a do balanço, que ficou sem resposta. O teste do núcleo `a_headset_turned_off_before_it_answers_does_not_fail_the_connection` força o caso em cada consulta ao headset (firmware, bateria, ajustes e balanço). Ele também confere que o bloqueio continua se a base diz que o headset está ligado, se ela fica muda ou se uma resposta atrasada chega no lugar de outra. No Alloy Dev compilado, com o A50 simulado desligando ao receber a consulta: antes da correção, `0x72` bloqueou a base; depois, `0x72`, `0x7c` e `0x68` mostraram "Desligado" sem bloqueio, e a leitura voltou em até 15 s depois da falta de resposta, já com o headset religado. Com o headset mudo e a base dizendo que ele está ligado, a base foi bloqueada.

**Aplicativo com o A50 real, 28/12/2026:** passou com o [terceiro candidato da v0.5.0](#terceiro-pacote-candidato-050-1-28122026), sem gravação.

**Não ensaiado:** o que se ouve nas posições intermediárias, a CPU gasta pelo movimento e o que a base real responde a `0x72` se o headset desligar entre o estado e a consulta. Se ela demorar a dizer que o headset desligou, a base ainda é bloqueada. Os casos do suporte, dos slots e dos ajustes foram corrigidos na [REF-091](#ref-091--headset-que-some-sem-bloquear-a-base).

## REF-091 — Headset que some sem bloquear a base

Só com A50 simulado, em 29/12/2026. A trava não foi provocada no aparelho real.

**Automatizado.** O headset some em cada consulta de cada operação, desligado e acoplado:

- `a_headset_turned_off_before_it_answers_does_not_fail_the_connection`: leituras da tela, com os dois valores que a base usa para "acoplado" e as respostas atrasadas, inclusive o nome de um slot, longo o bastante para passar por firmware.
- `a_headset_that_leaves_during_a_reading_of_the_slots_never_blocks_the_base`, `..._during_a_change_blocks_the_base_only_after_a_write` e `..._during_a_save_blocks_the_base_only_after_the_command`: leitura dos slots, troca de slot, bandas, **Gravar no headset** e gravação automática dos ajustes. Antes da primeira escrita, nada bloqueia, nenhum comando sai, e a leitura volta com o headset. Da escrita em diante, bloqueia sempre. Com a base muda ou dizendo "ligado", também.
- `a_headset_that_left_is_forgiven_only_before_the_setting_is_sent`: Retorno de voz, pelo caminho comum aos três ajustes do headset.
- `a_headset_that_missed_a_question_is_asked_again_only_after_the_next_state` e `only_the_check_of_an_unanswered_reading_outlives_the_view`: a pausa entre tentativas e as três perguntas depois de sair da tela.

**Aplicativo Dev compilado, com o A50 simulado em `/dev/hidraw0`** e o hash do descritor trocado só na cópia do ensaio. O headset sumiu ao receber a consulta indicada:

| Situação                                                      | `main` `66a677b` | Com a correção                     |
| ------------------------------------------------------------- | ---------------- | ---------------------------------- |
| Controles, balanço (`72`), acoplado                           | Bloqueou         | Livre; leitura voltou em 12 a 14 s |
| Equalizador lendo os slots (`69`), acoplado                   | Bloqueou         | Livre; slots voltaram em 7 s       |
| Equalizador lendo os slots (`69`), desligado                  | Bloqueou         | Livre; slots voltaram em 7 s       |
| Troca de slot, antes da escrita (`6A`), desligado             | Bloqueou         | Livre; nenhuma escrita saiu        |
| Retorno de voz, antes da escrita (`68`), acoplado             | Bloqueou         | Livre; nenhuma escrita saiu        |
| Sair do Equalizador 0,1 s depois da consulta (`69`), acoplado | Não ensaiado     | Livre                              |
| Troca de slot, na escrita (`67`), desligado                   | Bloqueou         | Bloqueou, como deve                |
| Leitura dos slots com a base dizendo "ligado"                 | Não ensaiado     | Bloqueou, como deve                |

**Não ensaiado:** o que a base real responde logo depois de o headset ir para o suporte. Se ela demorar a dizer "acoplado" ou "desligado", ainda bloqueia.

## REF-094 — Resposta inválida sem bloquear a base

Só com A50 simulado, em 29/12/2026. A trava não foi provocada no aparelho real.

**Automatizado.** `a_headset_turned_off_before_it_answers_does_not_fail_the_connection` e `a_headset_that_left_is_forgiven_only_before_the_setting_is_sent` repetem os casos da REF-091 com uma recusa da base (status 1) e com uma resposta vazia. Os dois falham sem a correção. `a_report_of_another_size_is_explained_and_keeps_its_shape` cobre o relatório de outro tamanho. `the_shape_of_an_invalid_answer_enters_once_per_connection` cobre o registro.

**Aplicativo Dev compilado, com o A50 simulado em `/dev/hidraw0`** e o hash do descritor trocado só na cópia do ensaio. A base recusou a consulta indicada:

| Situação                                                 | `main` `0a83840`                  | Com a correção                                 |
| -------------------------------------------------------- | --------------------------------- | ---------------------------------------------- |
| Controles, balanço (`72`), acoplado                      | Bloqueou, `poll_malformed`        | Livre; leitura voltou em 11 s                  |
| Controles, bateria (`7C`), acoplado                      | Bloqueou, `poll_malformed`        | Livre; leitura voltou em 11 s                  |
| Equalizador lendo os slots (`69`), acoplado              | Bloqueou, `memory_read_malformed` | Livre; slots voltaram em 7 s                   |
| Balanço (`72`), com um relatório de 8 bytes              | Bloqueou, `poll_malformed`        | Livre; `answer_72_size_8_first_05`             |
| Balanço (`72`), com a base dizendo "ligado" por mais 1 s | Bloqueou, `poll_malformed`        | Livre na segunda pergunta                      |
| Sair do Equalizador (`69`) nesses dois casos             | Bloqueou, `memory_read_malformed` | Livre                                          |
| Balanço (`72`), com a base sempre dizendo "ligado"       | Bloqueou, `poll_malformed`        | Bloqueou depois da segunda pergunta, como deve |
| Troca de slot, na escrita (`67`), acoplado               | Não ensaiado                      | Bloqueou, como deve                            |

**Registro novo.** `answer_<comando>_status_<n>_length_<n>`, com `_value_<byte>` quando a resposta tem um só byte. Entra em `a50_usb_block` como informação, uma vez por conexão e formato, também quando nada foi bloqueado. Exemplo: `answer_72_status_1_length_20`. Um relatório de outro tamanho ou tipo entra como `answer_<comando>_size_<n>_first_<byte>`.

**Não verificado:** o que a base real respondeu em 29/12/2026. O próximo caso real aparece nos registros.

## REF-090 — Menos estalo ao trocar de slot pelo Alloy

**Resultado: a pausa não entra.** Ela baixava o volume Game até zero no computador, enviava a troca de slot e devolvia o volume. A regra era entrar só se estalasse menos nas cinco rodadas.

**Teste de ouvido no A50, às cegas, concluído em 30/12/2026, 00:02 (-03).** Tom contínuo de 500 Hz. Em cada rodada, os mesmos três slots com a pausa e com a troca comum, em ordem sorteada.

| Rodada | A           | B           | Qual estalou menos |
| ------ | ----------- | ----------- | ------------------ |
| 1      | Com pausa   | Troca comum | Igual              |
| 2      | Troca comum | Com pausa   | Igual              |
| 3      | Com pausa   | Troca comum | Igual              |
| 4      | Com pausa   | Troca comum | Igual              |
| 5      | Com pausa   | Troca comum | Igual              |

- O usuário achou a pausa aceitável.
- Foram 42 trocas, porque ele repetiu as rodadas 1 e 3. Cada uma levou de 1,8 a 2,4 s.
- O volume chegou a zero só nas trocas com pausa e voltou ao valor anterior em todas.
- Nada foi gravado no headset. Os slots terminaram iguais ao backup, sem novo bloqueio USB.

**Limites:** uma pessoa e um tom. "Igual" não diz se estalou. Havia a opção "nenhum estalou", que não foi usada; isso sugere, sem provar, que houve estalo nos dois modos. A causa do estalo segue desconhecida.

O código, os ensaios com headset simulado e o roteiro da comparação ficaram no commit `0071efb`, no histórico do PR #160.

## REF-089 — Instalar e atualizar em qualquer Linux

Em 29/12/2026, em contêineres, sem GPU, sem os aparelhos e sem tocar no computador do usuário. Duas versões de ensaio, 0.5.0 e 0.6.0, do mesmo código, com chave descartável e servidor local.

**Automatizado.** `tests/appimage.test.mjs`, com versões falsas: lançador, prova da versão nova, volta com o banco anterior, prova cortada no meio, sessão encerrada no meio, processo anterior que ninguém recolheu, ponteiro inválido, instalação, pacote que não confere e remoção. `update::install` (Rust): preparar, trocar, desfazer, confirmar e pedir a senha. `tests/dom/updates.test.mjs`: aviso, painel e linhas de Sobre em cada situação.

**Aplicativo Stable compilado, com o comando único e o usuário comum:**

| Caso                                                                        | Arch   | Debian 13 | Fedora 45 | Ubuntu 26.04 |
| --------------------------------------------------------------------------- | ------ | --------- | --------- | ------------ |
| Instalar e abrir                                                            | Passou | Passou    | Passou    | Passou       |
| Atualizar pelo botão e abrir a nova, com o tema mantido                     | Passou | Passou    | Passou    | Passou       |
| Sem PipeWire: para antes de baixar e diz o motivo                           | —      | Passou    | —         | Passou       |
| Senha negada na instalação: instala, avisa, e rodar de novo libera o acesso | Passou | Passou    | —         | —            |
| Senha negada e depois aceita na atualização                                 | —      | —         | —         | Passou       |
| Pacote com um byte trocado: recusado, nada muda                             | Passou | —         | —         | —            |
| Versão nova que fecha ao abrir: a anterior volta e avisa                    | Passou | —         | —         | —            |
| Versão nova que trava: a anterior volta depois de 60 s e avisa              | —      | —         | Passou    | —            |
| Remover: programa, atalhos, regras e auxiliar saem; ajustes ficam           | —      | Passou    | Passou    | —            |

No Sway sem tela (Wayland, Arch), a 0.5.0 mostrou o aviso, e a 0.6.0 abriu e confirmou a prova. O clique não chegou à janela nesse ambiente, então a troca foi preparada pelos arquivos da instalação.

O ensaio achou e corrigiu: `permissoes.sh` parava quando o udev não estava rodando; Sobre dizia "versão mais nova" sem ter conferido e "Sem conexão" quando o pacote era recusado; o reinício esperava 20 s por um processo já encerrado; o cabeçalho passava da largura em 360 px.

**Acertos da revisão, no aplicativo compilado (Fedora 45), com uma prova pendente:** o início automático desligado sai sem recusar a versão; um segundo clique, por outro caminho, só chama a janela aberta; iniciado minimizado, sem janela na tela, a versão se confirma. Os outros casos estão em `tests/appimage.test.mjs`: diário do banco, volta cortada no meio, casa por link e remoção depois de uma instalação interrompida.

**Limites.** No Debian e no Ubuntu, a imagem não trazia o PipeWire, e a biblioteca foi copiada. Na atualização com senha, o `sudo` ficou no lugar do `pkexec`, porque o contêiner não tem a janela de senha do sistema. As regras foram instaladas, mas não havia aparelho para usá-las.

**Não ensaiado:** aparelhos reais com as regras em `/etc` e o auxiliar em `/var/lib`, Hyprland com GPU, janela de senha real, download pelo GitHub, openSUSE com ambiente gráfico e a troca do pacote do Arch já instalado para este formato.

## REF-095 — Tamanho do ícone

Em 30/12/2026, em contêiner sem tela, com o aplicativo Dev compilado em demonstração, sem aparelhos.

| Verificação                                                                                                  | Antes      | Depois     |
| ------------------------------------------------------------------------------------------------------------ | ---------- | ---------- |
| Símbolo na Waybar real, no Sway, com ícone de 18 px (WhatsApp, Steam e Telegram do Papirus: 14 px de altura) | 16 × 16 px | 14 × 14 px |
| Símbolo no rofi real, com ícone de 24 px                                                                     | 24 × 24 px | 20 × 20 px |

- `tray_icon_keeps_the_symbol_inside_a_transparent_margin` mede a margem nova, e `tray_icon_is_the_white_symbol` confirma a cor.
- `packaging/arch/generate-icons.sh` gerou os nove PNGs, o SVG, `tray.png` e `icon.png`; o PNG de 192 px continua idêntico ao `icon.png`. O SVG do pacote difere da matriz só no `viewBox`.
- **Não ensaiado:** outros ambientes gráficos, como GNOME e KDE, e a Waybar e o rofi do usuário com esta versão.
