# Alloy Engine — Testes e liberação de funcionalidades

Plano de testes com validação inicial registrada abaixo. A evidência física disponível está em DEVICE_CAPABILITIES e nos diagnósticos. Separar teste de software simulado, integração no sistema e ensaio físico; aprovação de um nível não comprova o seguinte.

## Estratégia

| Nível | Casos mínimos | Ambiente |
| --- | --- | --- |
| Unidade | Domínios, conversões RGB/HSV, Q12, ordenação, precedência, deduplicação, identidade, parsing e bounds de protocolo | Sem hardware, fixtures próprias sanitizadas |
| Contrato | Serialização Rust/TS, versão, resultado parcial, gerações, revisão, descarte de ACK antigo, resposta malformada | Transportes falsos determinísticos |
| Persistência | Migrações, rollback, concorrência, importação inválida, backup, disco cheio, reset | Banco temporário, sem tocar dados do usuário |
| UI | Hover, pressed, foco, selected, disabled/open, navegação, rascunho e falhas; ambos os temas, 1440×900, 1024×768, 800×600 e zoom 200% | Renderer e fixtures; testes automatizados e revisão manual |
| Integração Linux | Permissões, hotplug, reenumeração, PipeWire, bandeja, autostart, notificações e ausência de serviço | Arch/Hyprland alvo, sessão de teste |
| Hardware | Leitura, escrita reversível, readback, persistência separada | Modelo, firmware e transporte registrados; autorização explícita por ensaio |

Automatizar regressões sem dispositivos no CI, usando relógio controlado e injeção de falhas. Não rodar testes físicos automaticamente. Não usar fixtures de protótipo como prova de capacidade. A escolha das ferramentas de teste e do pipeline fica para o bootstrap; fixar dependências e incluir comandos reproduzíveis no README quando existirem.

## Verificação da fundação

- `cargo test --locked -p alloy-core` verifica identidade e representação JSON sem dependências de desktop.
- `cargo test --locked --workspace` cobre cenários simulados, dados inválidos no IPC, início e rollback da migração, reabertura do SQLite, revisão concorrente e recusa de banco mais novo.
- `npm run contracts:check` verifica o arquivo gerado. Os comandos de lint, formatação e build estão no [README](README.md).

Os 11 testes Rust passaram, incluindo 3 do núcleo isolado. Também passaram Clippy com warnings tratados como erro, formatação Rust e frontend, comparação de contratos, typecheck, ESLint e builds de desenvolvimento e release. `npm ci --offline` reinstalou as dependências a partir do lockfile.

Na sessão Arch/Hyprland Wayland, os binários abriram como usuário comum. A janela foi movida, redimensionada e fechada pelo compositor. Conferi os dois temas em 1024 × 680 e a composição compacta em 800 × 600. O símbolo permaneceu na mesma posição. A troca para tema claro foi gravada por IPC, restaurada em outro processo e substituída por escuro após nova escolha. O release também exerceu Configurações e os estados de presença, ausência, indisponibilidade e falha. Usei perfis XDG temporários. Também confirmei o fluxo completo de `tauri dev --no-watch` com identificadores de desktop ausentes dentro do Hyprland. O shell abriu, criou a preferência inicial e saiu pelo compositor. A decoração externa permaneceu sob decisão do compositor. As capturas ficam em armazenamento local fora do Git. No Chromium, uma ponte falsa isolada permitiu verificar o retorno de foco do popover, o inventário em 420 px e ausência de erros na sequência exercitada.

### Medição inicial

Uma amostra por build, cerca de 8 s após estabilizar a janela clara em 1024 × 680 com inventário simulado ocioso. CPU é a fração média de um núcleo lógico. RSS e PSS são medianas do processo do aplicativo e seus filhos somados. O build de desenvolvimento foi compilado sem informações de depuração e usou um Vite separado, excluído da medição.

| Build | CPU | RSS | PSS |
| --- | --- | --- | --- |
| Desenvolvimento | 0,37% | 681,77 MiB | 372,83 MiB |
| Release | 0,12% | 623,24 MiB | 318,79 MiB |

É uma linha de base local para o shell ocioso. GPU, wakeups, uso prolongado e integrações futuras exigem medições próprias.


## Verificação da Home e navegação

- Os 13 testes Rust e quatro testes do frontend verificam os contratos v2, a migração de uma base existente, revisões independentes, ordenação estável, disponibilidade e escolha de destino por modelo. Builds frontend, debug e release, Clippy, formatação, typecheck, ESLint e reprodução dos contratos passaram.
- Os testes em Chromium com ponte simulada verificaram carregamento, ausência, falha e recuperação, leitura indisponível, nome longo, estados de ponteiro, foco por teclado e retorno com a rolagem anterior. Cabeçalho e cards mantiveram coordenadas ao trocar de tema. As miniaturas foram verificadas dentro de seus espaços.
- No WebKitGTK real com Hyprland e perfis XDG temporários, grade e lista foram capturadas nos dois temas a 1440 × 900. Também foram inspecionadas as composições de 1024 × 768 e 800 × 600. A marca manteve os mesmos limites de 24 × 24 px nas seis capturas. Teclado, abertura das duas rotas iniciais, retorno com foco no card e reabertura com lista e tema claro foram verificados. Os cenários de ausência, indisponibilidade e falha podem ser reproduzidos com `ALLOY_SIMULATION_SCENARIO`, conforme o [README](README.md). A aparência das fotos oficiais continua condicionada à autorização dos recursos.

### Medição da Home

Mesma metodologia da fundação, no Arch/Hyprland com WebKitGTK 2.54.3, janela clara de 1024 × 680 estabilizada e inventário simulado. Cada amostra cobre cerca de 8 s e três processos da aplicação. A CPU é média em relação a um núcleo lógico. RSS e PSS são medianas e o Vite fica fora do conjunto.

| Build e condição | CPU | RSS | PSS |
| --- | --- | --- | --- |
| Release da fundação · ocioso | 0,12% | 623,24 MiB | 318,79 MiB |
| Release da Home · ocioso | 0,12% | 628,95 MiB | 319,57 MiB |
| Release da Home · após 20 trocas de visualização | 0,12% | 640,11 MiB | 330,97 MiB |
| Desenvolvimento · ocioso | 0,12% | 682,98 MiB | 369,67 MiB |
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

| Condição | CPU | RSS | PSS |
| --- | --- | --- | --- |
| Fundação histórica ociosa | 0,12% | 623,24 MiB | 318,79 MiB |
| Home histórica ociosa | 0,12% | 628,95 MiB | 319,57 MiB |
| Home histórica após 20 trocas de visualização | 0,12% | 640,11 MiB | 330,97 MiB |
| Home ociosa na Etapa 03 | 0,12% | 641,70 MiB | 367,06 MiB |
| Configurações ociosas | 0,12% | 640,12 MiB | 361,56 MiB |
| Configurações após 20 ciclos | 0,00% | 658,06 MiB | 379,46 MiB |

A Home da Etapa 03 ficou 47,49 MiB acima da PSS histórica. As Configurações aumentaram 17,90 MiB após vinte ciclos em relação à abertura estabilizada. A medição inicial a 1440 × 900 registrou 4,32% de CPU em Configurações, valor que não se repetiu na janela comparável após estabilização. São amostras do ambiente local e de cargas diferentes. Uma série mais longa é necessária para caracterizar a tendência de memória e o custo das transições.

### Acompanhamento após a revisão

Ensaio adicional no release, em 1024 × 680, com tema claro, perfil XDG temporário e os mesmos 11 pontos por amostra. O cenário atravessou 60 ciclos Home e Configurações e alternou o tema em cada ciclo.

| Condição | CPU | PSS |
| --- | --- | --- |
| Home ociosa na abertura | 0,00% | 357,73 MiB |
| Configurações ociosas na primeira abertura | 4,32% | 365,98 MiB |
| Configurações após 20 ciclos | 3,33% | 403,62 MiB |
| Configurações após 60 ciclos | 3,56% | 430,72 MiB |
| Home após voltar e aguardar 12 s | 0,00% | 430,27 MiB |

A PSS inicial da Home ficou 38,16 MiB acima da referência da Etapa 02. Nesta série, o aumento entre a primeira abertura de Configurações e o ciclo 60 foi de 64,74 MiB. Da abertura da Home à amostra final estabilizada, foram 72,54 MiB. No controle que alternou apenas o tema na Home, a PSS foi de 355,39 MiB na abertura, 365,23 MiB após 20 trocas, 383,06 MiB após 60 e 383,01 MiB após estabilizar, um aumento de 27,62 MiB. Cada cenário foi executado uma vez. Para atribuir o aumento, são necessárias repetições e instrumentação de caches e superfícies do WebKitGTK e da memória do frontend. A rota ficou montada para preservar foco e rolagem.

## Casos transversais de aceite

- Inventário inicial e vazio, inclusão automática desligada, busca manual, duas unidades iguais, remoção durante edição e permissão revogada; nenhum comando enviado ao alvo errado.
- Evento externo durante gesto, geração antiga, fila cheia, timeout antes/depois do envio, confirmação divergente e escrita parcial. Nunca reenviar intenção antiga; leitura posterior é autoridade.
- Fechar/reabrir, minimizar, bandeja ausente, restauração de rota inválida, preferência local sem conexão e importação/reset. Zero escrita física não solicitada.
- Bateria: percentual válido/antigo, fone off, carga desconhecida, limiar global e individual, master off, rearme +5 pontos, reinício e falha de serviço. Sem duplicação de episódio.
- UI: testar controle por ponteiro e teclado, feedback durante o clique, hover em seleção ativa, foco contrastante, disabled sem ação, Escape e retorno de foco, nomes longos e componentes sem deslocamento. Capturar telas principais, não só biblioteca.
- RGB: geometria ABNT2 Full Size, moldura adaptada sem cortar teclas, iluminação ligada/apagada, tema, fallback para efeito sem modelo, layout incompatível, suspensão em janela oculta, movimento reduzido e zero IPC/HID por quadro. Comparar tetos de 24/30/60 e redução adaptativa, registrar taxa efetiva.

## Decoração e ciclo de vida da janela

- Validar **Automático**, **Sempre exibir** e **Ocultar** em Hyprland, em uma sessão Linux convencional e em sessão desconhecida ou aninhada. Incluir X11 e Wayland com perfis de janela diferentes, além de XWayland em sessão tiling. Simular identificadores XDG ausentes, herdados e contraditórios e confirmar o fallback sem depender de comandos do compositor. Em Windows e macOS, executar a matriz quando cada plataforma entrar no escopo de suporte.
- Simular e ensaiar decoração nativa presente, ausente, imposta pelo compositor e de estado desconhecido. Confirmar que há no máximo um conjunto de botões e que as ações exibidas funcionam. Testar alteração em tempo real, aplicação adiada para a próxima abertura, falha durante a mudança e recuperação da janela. Verificar arraste, redimensionamento, minimizar, maximizar/restaurar ou tela cheia conforme as convenções de cada plataforma suportada.
- Capturar a Home, as telas dos dispositivos e as Configurações globais com os botões personalizados presentes e ausentes nos dois temas. Conferir altura de 60 px e o mesmo eixo da marca dentro da área cliente, região de controles nativos quando aplicável, disponibilidade de Tema e Configurações e ordem de foco sem alvos invisíveis.
- Exercitar fechamento pelo botão nativo, atalho ou comando normal do compositor e botão Alloy. Para **Encerrar**, confirmar saída limpa. Para **Minimizar para a bandeja**, confirmar interceptação, janela ocultada e retorno por **Abrir** com bandeja funcional. Sem host, verificar encerramento com a preferência preservada. Simular falha de ocultação e perda do host com a janela oculta, garantindo uma janela recuperável. Verificar que **Sair** e o fim normal da sessão encerram de fato e que eventos repetidos não iniciam duas transições.
- Confirmar persistência da escolha solicitada, reavaliação ao mudar de sessão, exportação/importação para outro ambiente, importação parcial sem o campo e restauração para **Automático**. Registrar versão do SO, compositor, backend, decoração efetiva e qualquer limitação de aplicação. [Política de janelas](ARCHITECTURE.md#decoração-e-controles-de-janela) · [Configuração de Aparência](APP_SETTINGS.md#aparência)

## Renomeação de dispositivos

- Validar Unicode com acentos combinados e emoji, espaços internos, aparo externo, vazio e limites de 64 e 65 grafemas. Testar composição por IME, Enter, Escape, cancelamento ao perder contexto e restauração explícita do original.
- Usar duas unidades com nomes iguais e IDs distintos. Confirmar atualização sem reinício na grade e na lista, nos títulos, seletores e novas notificações. Verificar ordenação localizada e estável, truncamento acessível, nomes extensos nos dois temas e retorno de foco.
- Simular falha de commit e revisão concorrente, preservando nome confirmado e rascunho. Reabrir e reconectar usando a identidade estável. Exercitar unidade reconhecida desconectada e identidade ambígua. Assegurar que a operação não chama transportes físicos ou APIs de renomeação do SO.
- Testar exportação/importação com associação explícita, nomes duplicados, ausência e valor `null`, validação sem gravação parcial e prévia do reset. Verificar que restauração confirmada remove somente a exceção e mantém identidade e metadados. [Contrato de dados](DATA_MODEL.md#nome-de-exibição-do-dispositivo)

## Gates por capacidade física

Registrar por operação e combinação de SKU/revisão/firmware/transporte/modo: fonte de evidência, identidade, pré-condições, leitura original, domínio, comando semântico, readback, observação física quando pertinente, restauração, resultado após reconexão/ciclo de energia quando requerido, falhas e aprovação. Status sugeridos: investigação, leitura validada, escrita reversível validada, persistência validada, liberada para produto. Gates de leitura, escrita e persistência são independentes. Evidência local existente não autoriza ampliar faixas ou modos. Proibição de escrita permanece no backend mesmo se a UI falhar.

| Dispositivo | Testes a concluir antes de liberar |
| --- | --- |
| A50 | Volume/mute e mic do sistema por rota correta; balanço Game/Chat e conflitos externos; sidetone e gate; medidor sem captura indevida; alertas ativos vs persistentes; ativação/edição de EQ e gravação SAVE_VALUES com escopo total; estado vazio inequívoco antes de expor Vazio. Ver ASTRO_A50. |
| VATA PRO | Verificar fingerprint antes de abrir escrita; validar efeito/campo/domínio, direção física, brilho 0/restauração por modo e regiões, persistência por campo, flags de cor e paleta Surmount. Preservar Customizável sem editor. Ver REDRAGON_VATA_PRO e plano de iluminação. |
| DEX | Suspenso. Não escrever, desenvolver adaptador ou desenhar UI. Retomar plano de investigação de DEVICE_CAPABILITIES quando a unidade chegar. |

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

| Cenário | CPU | RSS (MiB) | PSS (MiB) | Threads | Descritores |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home simulada, ociosa | 0,00% | 634,93 | 285,75 | 101 | 94 |
| Home real, ociosa | 0,12% | 637,72 | 287,17 | 104 | 110 |
| Após 60 ciclos de Configurações, sem troca de tema | 0,25% | 697,32 | 344,46 | 103 | 111 |
| Configurações, após estabilização | 0,12% | 666,33 | 314,53 | 90 | 111 |
| Após 60 trocas de tema | 0,00% | 664,02 | 313,28 | 100 | 110 |
| Tema, após estabilização | 0,00% | 660,25 | 308,45 | 87 | 110 |
| Home real após 95 s de descoberta ativa | 0,00% | 632,09 | 281,75 | 84 | 110 |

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
