# Alloy Engine — Notas de uso e refinamento

Registro de observações durante o uso do Alloy Engine. As mudanças abaixo são propostas para a futura etapa de refinamento, não instruções de implementação imediata. Cada item deve ser revisado e validado antes de ser considerado concluído.

## Organização e fluxo de trabalho

O documento é único e organizado pelo tipo principal de trabalho, não pela tela afetada. Cada referência mantém seu identificador permanente, mesmo quando muda de categoria. O campo Área identifica onde a alteração se aplica; a categoria original detalha sua natureza.

- **Interface e consistência visual:** corrigir ou alinhar a implementação com o design existente.
- **Lógica e comportamento funcional:** corrigir regras, interações, estados e funcionamento dos componentes.
- **Prototipação e Design System (Figma):** definir ou revisar o design antes de implementar.

Quando uma referência envolve mais de um tipo de trabalho, mantê-la na categoria principal e explicitar as fases e dependências na própria entrada, sem duplicar identificadores. Não implementar itens dependentes de prototipação antes da aprovação visual. Preservar as funções existentes, a acessibilidade e as especificações de hardware. Evitar textos explicativos sobre o funcionamento interno da interface (tooltips e notas do tipo "como isso funciona"): manter apenas mensagens curtas que informem um fato ou um estado úteis ao usuário. Manter tudo padronizado: usar somente as cores, os tamanhos e os espaçamentos já definidos no Design System (quadro Foundations do Figma: https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65), sem inventar valores novos; se faltar um valor, defini-lo primeiro no Figma a partir dos tokens existentes. Durante o refinamento, revisar a situação atual de cada item, executar as mudanças aplicáveis, validar os critérios de aceite e atualizar o status. Não iniciar alterações apenas pelo registro de uma nova observação.

**Resumo:** 2 referências pendentes — nenhuma de interface, 1 de lógica e 1 de prototipação.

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

**Pontos de parada obrigatórios:** parar e pedir ao usuário (a) a aprovação de todo protótipo no Figma antes de implementá-lo; (b) a autorização para os ensaios físicos que o AGENTS.md não libera, seguindo DEVICE_CAPABILITIES.md e TESTING.md: leituras e escritas ao vivo reversíveis no DEX, no VATA PRO e no A50 já estão autorizadas, dentro do ciclo descrito lá; gravação em memória, ações físicas e os demais casos listados continuam exigindo autorização específica; (c) uma decisão quando a entrada tiver um ponto de decisão em aberto ou faltar um valor no Foundations. Nesses casos, terminar o restante da onda e listar no relatório final o que ficou aguardando.

### Onda 1 — Ajustes isolados (sem Figma novo e sem dispositivo físico)

**Concluída em 17/12/2026 no PR #52.** As 20 referências foram integradas. A REF-038 teve aprovação visual e de textos antes da implementação.

| Ordem | REF              | O que é                                                          | Depende de                                                                     |
| ----- | ---------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| 1     | REF-004          | Esc volta à Home                                                 | —                                                                              |
| 2     | REF-008          | Esc não ativa o destaque de foco                                 | REF-004                                                                        |
| 3     | REF-010          | Botões laterais do mouse navegam no histórico                    | REF-004                                                                        |
| 4     | REF-011          | Recarregar sem voltar à Home                                     | —                                                                              |
| 5     | REF-003          | Ícone azul em botão selecionado e destaque da lista aberta       | —                                                                              |
| 6     | REF-030          | Hover dos botões de confirmação dos diálogos                     | —                                                                              |
| 7     | REF-005          | Menus suspensos no padrão do Noise Gate                          | —                                                                              |
| 8     | REF-006, REF-007 | Barra de rolagem e seção ativa das Configurações                 | —                                                                              |
| 9     | REF-001          | Remover tooltip redundante dos cartões                           | —                                                                              |
| 10    | REF-038          | Remover o tooltip e os textos citados pelo usuário na iluminação | Atualizar o Figma e o DEVICE_UI_SPEC.md e obter aprovação antes de implementar |
| 11    | REF-033          | Remover "Gen 4 · PC/Xbox" do cabeçalho                           | —                                                                              |
| 12    | REF-027          | Ícone USB igual ao do Figma                                      | —                                                                              |
| 13    | REF-028, REF-029 | Tamanho do Desfazer/Restaurar e Desfazer some após Restaurar     | REF-028 antes da REF-029                                                       |
| 14    | REF-031, REF-032 | Nome "Cópia de" e espaçamento do check do preset                 | —                                                                              |
| 15    | REF-022          | Painéis do teclado lado a lado                                   | —                                                                              |
| 16    | REF-024          | Camada cinza no periférico desconectado                          | —                                                                              |
| 17    | REF-021          | Ícone da bandeja um pouco menor                                  | —                                                                              |

### Onda 2 — Protótipos no Figma (parar para aprovação)

Prototipar com os componentes e tokens do Foundations, nos dois temas, e entregar todos juntos para aprovação. Nada desta onda é implementado antes do aceite do usuário.

**Decisões do usuário de 18/12/2026 aplicadas.** Aprovadas: REF-002, REF-014, REF-015, REF-040 e REF-043 conforme a proposta; REF-009, REF-026, REF-035/036 e REF-042 com ajustes. A REF-013/017 foi revista com a bancada física de 18/12/2026 (edição em tempo real e gravação no slot em uso) e teve o protótipo aprovado no mesmo dia, com o botão renomeado para "Gravar slot NN".

| Ordem | REF              | O que prototipar                                                                                                                                                                                            | Destrava                                |
| ----- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- |
| 1     | REF-035, REF-036 | Cabeçalho global das visões: título à esquerda, estado de conexão e bateria à direita, sem o nome do periférico (escopo revisto pela decisão de 17/12/2026 na REF-034 e aprovado com ajustes em 18/12/2026) | Implementação na Onda 4, após a REF-034 |
| 2     | REF-009          | Menu de contexto próprio                                                                                                                                                                                    | REF-013, REF-019                        |
| 3     | REF-013, REF-017 | Ações dos slots em menu de contexto e memória simplificada (revista com a bancada física em 18/12/2026)                                                                                                     | —                                       |
| 4     | REF-002          | Tooltip padrão do Alloy Engine                                                                                                                                                                              | —                                       |
| 5     | REF-014          | Ícone de Importar preset                                                                                                                                                                                    | —                                       |
| 6     | REF-015          | Controle de medição do microfone                                                                                                                                                                            | —                                       |
| 7     | REF-026          | Notificações do sistema                                                                                                                                                                                     | —                                       |
| 8     | REF-040          | Controle deslizante em escala percentual                                                                                                                                                                    | —                                       |
| 9     | REF-043          | Tecla pressionada na prévia e opção nas Preferências                                                                                                                                                        | —                                       |
| 10    | REF-042          | Prévia animada (só o comportamento visual; a implementação fica na Onda 5)                                                                                                                                  | —                                       |

### Onda 3 — Investigações

**3a. Só software (sem dispositivo físico):**

**Situação em 22/12/2026:** concluídas a REF-020 (PR #48), a REF-044 (PR #67), a REF-023 (PR #81), a REF-025 (PR #79) e a REF-045 (PR #83). Nenhuma pendente.

| Ordem | REF     | O que investigar                                                       | Destrava                |
| ----- | ------- | ---------------------------------------------------------------------- | ----------------------- |
| 1     | REF-020 | Edição do nome dos periféricos e seletores travados do teclado         | REF-034 (Onda 4)        |
| 2     | REF-044 | Textos fixos vs. dados lidos nas telas de Identificação e Preferências | correções na Onda 4     |
| 3     | REF-023 | Opção "Sempre exibir" da decoração da janela                           | —                       |
| 4     | REF-025 | Quais layouts e formatos de teclado oferecer                           | implementação na Onda 5 |
| 5     | REF-045 | Imagem do teclado ausente em uma sessão                                | —                       |

**3b. Com dispositivo físico (leituras e escritas ao vivo reversíveis seguem a exceção do AGENTS.md; parar para autorização antes de gravação em memória, ação física ou outro caso que ele não libere):**

**Situação em 24/12/2026:** concluídas a REF-039 (PR #75), as REFs 012 e 016 (PR #96), as REFs 018 e 047 (PR #94) e a REF-037 (PR #93). Nenhuma pendente.

| Ordem | REF     | O que investigar                                                   | Destrava                                 |
| ----- | ------- | ------------------------------------------------------------------ | ---------------------------------------- |
| 1     | REF-012 | Carregar as memórias do headset ao abrir o equalizador             | REF-016                                  |
| 2     | REF-016 | Conflito de memória ao ativar slots                                | —                                        |
| 3     | REF-018 | Balanço Game/Chat                                                  | —                                        |
| 4     | REF-039 | Brilho mínimo 1 e apagar pelo interruptor                          | REF-040                                  |
| 5     | REF-037 | Corrida das Sombras: estado desconhecido e controles bloqueados    | REF-041                                  |
| 6     | REF-047 | Canais de áudio e equalização: medição acústica do canal Bate-papo | decisão sobre como comunicar a limitação |

### Onda 4 — Implementar o que foi aprovado e investigado

**Situação em 22/12/2026:** concluídas a REF-034 (PR #49), a REF-035/036 (PR #59), a REF-044 (PR #67), a REF-009/019 (PR #66), a REF-053 (PR #62), a REF-014 (PR #72), a REF-002 (PR #73), a REF-015 (PR #74), a REF-040 (PR #75), a REF-026 (PR #76), a REF-013/017 (PR #77) e a REF-052 com a REF-061 (PR #78). Nenhuma pendente.

| Ordem | REF                       | O que é                                                                                                    | Depende de                              |
| ----- | ------------------------- | ---------------------------------------------------------------------------------------------------------- | --------------------------------------- |
| 1     | REF-034                   | Fonte compartilhada do nome de exibição dinâmico; cabeçalhos das visões sem o nome (decisão de 17/12/2026) | REF-020 (Onda 3a)                       |
| 2     | REF-035, REF-036          | Cabeçalhos globais, sem o nome do periférico (decisão de 17/12/2026, REF-034)                              | REF-034, aprovação da Onda 2            |
| 3     | REF-044                   | Corrigir os textos fixos encontrados                                                                       | Onda 3a                                 |
| 4     | REF-009, REF-019          | Menu de contexto e bloqueio do menu do navegador sobre imagens                                             | Onda 2                                  |
| 5     | REF-013, REF-017          | Menu dos slots, memória simplificada, edição em tempo real e gravação no slot em uso                       | Onda 2 (aprovada em 18/12/2026)         |
| 6     | REF-002, REF-014, REF-015 | Tooltip, ícone de importar e microfone                                                                     | Onda 2                                  |
| 7     | REF-026                   | Notificações do sistema                                                                                    | Onda 2                                  |
| 8     | REF-040                   | Controle deslizante percentual                                                                             | Onda 2, REF-039                         |
| 9     | REF-052, REF-061          | Equalizador estreito e alinhamento do painel de presets na versão desktop                                  | variante estreita aprovada, REF-013/017 |
| 10    | REF-053                   | Estado e bateria do headset lidos também no Equalizador                                                    | REF-035/036                             |

### Onda 5 — Funcionalidades futuras (graduais)

| Ordem | REF     | O que é                                                         | Depende de                                |
| ----- | ------- | --------------------------------------------------------------- | ----------------------------------------- |
| 1     | REF-041 | Novos efeitos de iluminação, um efeito validado por vez         | REF-037, bancada                          |
| 2     | REF-042 | Prévia animada, efeito por efeito                               | REF-041, Onda 2                           |
| 3     | REF-043 | Tecla pressionada acende e esmaece na prévia (PR #84, concluída) | Onda 2                                    |
| 4     | REF-025 | Novos layouts e formatos de teclado                             | Onda 3a                                   |
| 5     | REF-048 | Tela do mouse Logitech DEX: prototipar só o que ele controla    | Concluída na v0.4.0                       |
| 6     | REF-049 | Não exibir o P/N do periférico na interface (concluída)         | Aplicar a todas as telas de Identificação |
| 7     | REF-050 | Controles do mouse em dois cards, com níveis de DPI na memória  | Concluída na v0.4.0                       |
| 8     | REF-051 | Perfis do mouse: faixa de perfis (ideia futura)                 | Guardada; depende de remapear botões      |

### Onda 6 — Personalizar a imagem dos periféricos

Uma referência por PR, nesta ordem. Antes do código, o usuário aprova o protótipo e a [prancha de estados complementares](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=927-80598), desenhada em 23/12/2026.

| Ordem | REF     | O que é                                                          | Depende de                                      |
| ----- | ------- | ---------------------------------------------------------------- | ----------------------------------------------- |
| 1     | REF-065 | Janela Editar dispositivo, com nome e 70 desenhos Alloy Core     | Aprovação do protótipo e da prancha complementar |
| 2     | REF-066 | Imagem personalizada: importar, guardar e remover                | REF-065; teste de arrastar arquivo no WebKitGTK |
| 3     | REF-067 | Enquadramento da imagem: escala, rotação e posição               | REF-066                                         |

As REFs 066 e 067 chegam juntas ao usuário: sem o enquadramento, a tela de importação fica diferente do protótipo.

### Onda 7 — Mouse DEX, balanço invertido, botões de janela e animações (v0.4.0)

**Concluída em 27/12/2026**, com a publicação da v0.4.0.

Os itens 1 e 2 andam em sequência; os itens 3 a 6 são independentes e podem andar em paralelo com eles. A REF-070 começa só depois que os outros estiverem prontos.

| Ordem | REF              | O que é                                                                | Depende de                                                                  |
| ----- | ---------------- | ---------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| 1     | REF-048, REF-050 | Mouse DEX no app: ler, ajustar e gravar                                | PR #102 e a ordem abaixo |
| 2     | REF-077          | Textos de desconexão iguais no headset e no mouse                      | PR #102, que mexe na mesma tela                                             |
| 3     | REF-071          | Balanço com Chat à esquerda e Game à direita                           | Lados conferidos no fone; aprovação no Figma                                |
| 4     | REF-074          | Botões de janela ao lado da engrenagem, fora do Hyprland               | Aprovação no Figma; mover e redimensionar próprios                          |
| 5     | REF-076          | Dados de **Sobre** lidos pelo leitor de tela                           | —                                                                           |
| 6     | REF-078          | Contorno de foco só na navegação por Tab                               | —                                                                           |
| 7     | REF-070          | Animações mais ricas e, em seguida, a opção de reduzi-las e poupar CPU | Itens 1 a 6; aprovação no Figma                                             |

**Mouse DEX.** Em 25/12/2026, o usuário decidiu que a v0.4.0 leva o mouse completo: ler, ajustar e gravar. A decisão define o escopo; cada gravação na memória do mouse continua pedindo backup e autorização própria. Um PR por passo, nesta ordem:

1. Leitura do mouse real, só no canal Dev (PR #102).
2. Ajuste ao vivo de DPI, LOD e taxa.
3. [Ensaio dos níveis](../diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050), com quatro gravações. Não depende do passo 2.
4. **Gravar no mouse** no aparelho, depois dos passos 2 e 3. [Passou](../TESTING.md#gravação-no-aparelho--26122026) em 26/12/2026, com quatro gravações.
5. Liberação na Stable, com a regra udev no pacote. Ler, ajustar e gravar sem variável, [testado só com mouse simulado](../TESTING.md#mouse-dex-na-stable-e-no-pacote) na Stable. Merge do PR #138 autorizado pelo usuário em 26/12/2026.

**Fora da v0.4.0:** as REFs 068 e 075 passaram para a Onda 8, e a REF-051 segue guardada como ideia.

### Onda 8 — Pesquisa, cor por tecla, bloqueio do A50 e acertos pequenos (v0.5.0)

**Concluída em 29/12/2026**, com a publicação da v0.5.0.

Escopo aprovado pelo usuário em 26/12/2026. Os itens são independentes e podem andar em paralelo. Desenho, investigação e código em branch podem começar já; o merge de código esperava a v0.4.0, publicada em 27/12/2026.

| Ordem | REF              | O que é                                                                  | Depende de                                                           |
| ----- | ---------------- | ------------------------------------------------------------------------ | -------------------------------------------------------------------- |
| 1     | REF-083, REF-084 | Setas do teclado nos grupos de opções do VATA; foto inclinada sem saltos | —                                                                    |
| 2     | REF-075          | Pesquisa nas Configurações                                               | —                                                                    |
| 3     | REF-082, REF-042 | Cor por tecla no Customizável, com a prévia dele                         | Aprovação no Figma; ensaio no teclado, com autorização para gravar   |
| 4     | REF-068          | Causa do bloqueio de segurança do A50 e, se for o caso, aviso na tela    | Investigação no código; aprovação no Figma só se houver mudança visual |
| 5     | REF-087          | Painéis das Configurações no centro da janela                            | —                                                                      |
| 6     | REF-085          | Home sem o botão de buscar dispositivos                                  | —                                                                      |
| 7     | REF-086          | Painéis parados e valores suaves durante a leitura                       | —                                                                    |
| 8     | REF-088          | Balanço Chat/Game acompanha os botões do headset                         | Ensaio de leitura no A50, feito em 27/12/2026                        |

A autorização do escopo não cobre gravações no teclado nem no headset: cada ensaio pede a sua.

### Onda 9 — Instalação em qualquer Linux e acertos da v0.5.0 (v0.6.0)

Escopo aprovado pelo usuário em 29/12/2026. Os itens são independentes e podem andar em paralelo, um PR por referência.

| Ordem | REF     | O que é                                                        | Depende de                                                        |
| ----- | ------- | -------------------------------------------------------------- | ----------------------------------------------------------------- |
| 1     | REF-089 | Instalar com um comando em quase todo Linux e atualizar pelo app | Concluída (v0.6.0) |
| 2     | REF-091 | Casos restantes em que desligar ou acoplar o headset trava a base | Concluída (PR #159) |
| 3     | REF-090 | Menos estalo ao trocar de slot pelo Alloy                      | Encerrada sem mudança: a pausa não reduziu o estalo no teste de ouvido |
| 4     | REF-092 | Aviso de gravação recusada por bateria baixa no mouse          | Concluída (PR #158) |
| 5     | REF-093 | Painel de iluminação do VATA sem mudar de altura               | Concluída (PR #156) |
| 6     | REF-094 | Base do A50 bloqueada por uma resposta inválida ao pôr o headset no suporte | Concluída (PR #162) |

**Situação em 31/12/2026:** onda concluída, com a `v0.6.0` publicada. No uso real, o headset foi ao suporte sem travar a base, mas o registro não prova que as correções das REFs 091 e 094 agiram ([resultado](../TESTING.md#aparelhos-reais-com-a-v060-31122026)).

A aprovação do escopo não autoriza gravar nos aparelhos nem instalar nada no computador do usuário.

**Fora da v0.6.0:** a REF-051 segue guardada, assim como o remapeamento de botões do mouse, de que ela depende. AUR também fica fora. Em 29/12/2026, o usuário decidiu abrir o projeto num repositório público novo, sob a GPL 3.0 ([política de release](../RELEASE_POLICY.md#10-github-releases)).

### Onda 10 — Acabamento da versão pública

Escolhida pelo usuário em 31/12/2026, depois da v0.6.0. Não usa os aparelhos. **Concluída no mesmo dia**, no [PR #7](https://github.com/JP-Out/alloy-engine/pull/7), e publicada na [v0.6.1](https://github.com/JP-Out/alloy-engine/releases/tag/v0.6.1).

| Ordem | REF     | O que é                                                                 | Depende de                                    |
| ----- | ------- | ----------------------------------------------------------------------- | --------------------------------------------- |
| 1     | —       | Modelos de relato, política de segurança e alerta de bibliotecas        | Avisos privados ligados no GitHub pelo usuário |
| 2     | —       | Ensaio em GNOME e KDE completos ([resultado](../TESTING.md#onda-10--gnome-e-kde)) | —                                             |
| 3     | REF-097 | Bandeja no GNOME                                                        | Achado no ensaio                              |
| 4     | REF-098 | Abrir de novo traz a janela no GNOME                                    | Achado no ensaio                              |
| 5     | REF-099 | Instalação avisa quando falta a biblioteca gráfica                      | Achado no ensaio                              |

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
- **Status:** Concluída (22/12/2026, merge do PR #72). Implementada em 21/12/2026. Revisão DuoForge aprovada em 22/12/2026 na 2/5 (`2870ec8`, com as REF-014, REF-002 e REF-015; revisão estática), sem achados nesta referência. Validada pelo usuário no `npm run preview` em 22/12/2026. Importar usa `file-input` e Novo preset usa `plus`, os dois com 20 px e traço 1,5, no alvo de 36 px que já tinham. Causa da pouca legibilidade: o recuo lateral padrão do botão (12 px) deixava só 10 px de largura para o ícone, qualquer que fosse o tamanho pedido; o recuo passou aos 4 px do Figma. O diálogo Importar preset usa o mesmo ícone, em 18 px como antes, para a ação ter um símbolo só. Nomes, tooltips e ações não mudaram. Medido no WebKitGTK (fora de tela, dados simulados), nos dois temas. Teste: `tests/dom/preset-icons.test.mjs`. Protótipo aprovado em 18/12/2026. [Quadro REF-014](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=686-6548). Importar usa o Lucide `file-input` (`folder-input` não será usado), com botões de 36 px e ícones de 20 px e traço 1,5, como no Figma (o código usa 18 px). O ícone comunica importação de arquivo, não download nem exportação. Pronta para implementação na Onda 4.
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
- **Status:** Concluída (17/12/2026, merge do PR #47). O usuário conferiu a bandeja pelo `npm run preview` e autorizou o merge em 17/12/2026. Revisão DuoForge 1/5 aprovou `6cc6767` sem achados (obrigatórias 0/2), em escopo parcial: o PNG binário ficou fora da análise de conteúdo, e a nitidez e a fidelidade ao 03B foram conferidas só na captura local. A bandeja faz parte do produto (política "Minimizar para a bandeja", APP_SETTINGS.md). Causa: a bandeja usava o ícone da janela (`icon.png`, 192 px), em que o 03B ocupa o quadro inteiro, e o host o desenhava 1–2 px maior que os vizinhos, que têm margem transparente (o CopyQ deixa 1/16 de cada lado). A bandeja passou a usar `src-tauri/icons/tray.png`: o vetor 03B original (`src/assets/alloy-03b.svg`, sem redesenho) com margem de 1/18 de cada lado (viewBox `-1.5 -1.5 27 27`, 144 px). No Waybar da sessão de referência (`icon-size` 18), o símbolo passa de 18 para 16 px, igual ao Steam e ao WhatsApp; ícone da janela, do lançador e do pacote sem alteração. Teste: `tray_icon_keeps_the_symbol_inside_a_transparent_margin` (margem de 8 px no quadro de 144) e a validação completa do AGENTS.md. Conferência real: binário Dev em simulação (`present`), item SNI registrado com o PNG novo e captura do Waybar com o 03B em 16×16 px; o painel tem só tema escuro, e a cor do símbolo não mudou. DESIGN_SYSTEM.md registra a margem.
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
- **Status:** Concluída (16/12/2026, merge do PR #44 em `c9f9e4a`; status registrado depois, porque o PR não incluiu o commit de conclusão). O aceite manual pendente abaixo (ordem de foco, Personalizar, Layout e Formato no WebKitGTK) não foi registrado antes do merge. Revisão DuoForge aprovada pelo Claude Code em 16/12/2026 (1/5, commit `d98a120`, obrigatórias 0/2). Identificação e Preferências do VATA PRO usam a grade do A50, com uma coluna até 624 px úteis. A especificação do teclado previa empilhamento fixo e foi atualizada conforme esta REF. Validação do AGENTS.md aprovada. Chromium e WebKitGTK real em janela offscreen com IPC simulado, nos dois temas e idiomas, mostraram os painéis sem rolagem em 1024 × 768, com rolagem apenas vertical em 800 × 600 e empilhados em 720 × 600. No Chromium, Tab, seleção de Personalizar e acesso a Layout e Formato funcionaram. Achado não impeditivo pendente de aceite manual no WebKitGTK pelo `npm run preview` — conferir a ordem de foco com Tab, a seleção de Personalizar e o acesso a Layout e Formato.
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
- **Status:** Concluída (16/12/2026, merge do PR #45). O usuário conferiu no canal Dev desta branch o A50 desconectado (foto a 38% e só "Desconectado") e autorizou o merge em 16/12/2026. Revisão DuoForge 2/5 aprovou a ampliação em `8c97c3d` em 16/12/2026 (obrigatórias 0/2), depois da 1/5 aprovar `431e6d3`. Não impeditivos não aplicados: o auxiliar `faded()` do teste não confere que o alvo da regra é a própria `img` (repetido nas duas revisões). Não impeditivo não aplicado: o auxiliar `faded()` do teste reduz cada elemento selecionado ao ID do cartão e não confere que o alvo da regra é a própria `img`. Validação manual (16/12/2026): o usuário conferiu o A50 desconectado no canal Dev desta branch (o `npm run preview` é sempre simulação `present`; usado o mesmo binário e perfil com `ALLOY_ASTRO_DEMO=disconnected`) e decidiu manter os 38% do Figma. Ampliação pedida pelo usuário na mesma data: periférico com bateria desconectado mostra só "Desconectado", sem a linha "Bateria indisponível", como no Figma; `batteryFor` (`src/features/home/model.ts`) devolve `null` quando a conexão é `disconnected`. O fone desligado com a base conectada e a conexão desconhecida continuam com o estado da bateria. A linha "Desconectado conhecido" do HOME_SPEC.md (último valor com idade quando útil) foi atualizada para essa decisão. Testes: `tests/home.test.mjs` e `tests/dom/disconnected.test.mjs` (A50 com bateria; falha com a linha de bateria de volta). Implementação: o Figma já define o estado: o `Device Card` e o `Device List Item` com `State=Disconnected` mostram a foto com opacidade de 38%, nos dois temas; a implementação segue esse valor, sem token novo. `src/features/home/device-card.tsx` marca o contêiner da imagem com `data-disconnected` quando `connection` é `disconnected` (não em conexão desconhecida), e `src/features/home/home.css` aplica `opacity: 0.38` só à `img`. Vale para qualquer imagem, sem arquivo alternativo, acompanha a forma e os cantos da própria imagem e sai ao reconectar sem remontar o cartão. Só aparece com a preferência de exibir desconectados ativa, porque o filtro da Home já oculta os desconectados sem ela. Nome, nome acessível, hover, foco e ação do cartão ficam como estavam; o estado textual só perde a linha de bateria (ampliação acima), e a descrição acessível acompanha o texto visível. Diferenças do Figma fora do escopo, mantidas: o nome esmaecido (`Text Disabled`) e o ícone `unlink` do Connection Indicator (o código usa `unplug`). Regra registrada em DESIGN_SYSTEM.md (Grade e lista da Home). Teste: `tests/dom/disconnected.test.mjs` (grade e lista, só o desconectado, conexão desconhecida sem efeito, reconexão pelo Buscar sem recriar o cartão; falha sem a marcação). Validação completa do AGENTS.md aprovada. Chromium isolado e WebKitGTK real em janela offscreen com IPC simulado, em 1024 × 768, nos dois temas: opacidade 0,38 só no desconectado, hover e reconexão corretos. No tema escuro o headset preto esmaece pouco (igual ao Figma); a intensidade fica para conferência no `npm run preview`.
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
- **Status:** Concluída (16/12/2026, merge do PR #41). O usuário testou no WebKitGTK pelo `npm run preview` e autorizou o merge em 16/12/2026. Revisão DuoForge 1/5 aprovou `81448ca` (obrigatórias 0/2), com um achado não impeditivo não aplicado: em `tests/dom/usb-icon.test.mjs`, comparar `document.querySelector(...) === null` com `true`, para que uma regressão não faça o `node:test` inspecionar um nó SVG (veja TESTING.md). Implementação em `e2e6a22`. Figma consultado (sessão de 5 chamadas: `create_session` e 4 leituras com `use_figma`, sem alterações): o ícone de referência é o desenho próprio **USB · Tridente** (tridente vertical: haste com seta, círculo à esquerda, quadrado à direita e círculo na base), usado no conjunto `Ícones / Lucide` (`Icon=usb`, 18 px; nós 2:368 e 2:475) e no `Connection Indicator` (`Type=USB`, 16 px; nós 2:661 e 2:680), que alimentam o indicador de conexão dos cartões e a categoria Dispositivos. O código usava o `Usb` da Lucide, que é o desenho diagonal; a Lucide 1.87 não tem o tridente. Mudança: ícone próprio `UsbIcon` em `src/components/icons/usb.ts`, criado com `createLucideIcon` na grade de 24 a partir da geometria do Figma (haste, seta e ramos num único traço, para as junções não escurecerem com cor semitransparente), e troca nos dois únicos usos: conexão por cabo dos cartões da Home (`device-card.tsx`, 16 px) e categoria Dispositivos das Configurações (`settings-page.tsx`, 18 px). Tamanho, cor herdada, `aria-hidden` e o destaque da seleção (REF-003) ficam como estavam; nenhum outro ícone mudou. Traço: no Figma o tridente tem 1,425 a 18 px e os demais ícones do conjunto 1,275 (cerca de 12% mais grosso); no código todos os ícones usam o traço padrão 2 da Lucide, mantido também no tridente, conforme a diretriz de preservar a espessura (a diferença de 2 para 2,24 não é perceptível em 16–18 px, conferida em captura). Regra registrada no DESIGN_SYSTEM.md. Teste: `tests/dom/usb-icon.test.mjs` (grade, lista e Configurações; falha com o `Usb` antigo) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado em 1024×768, nos dois temas (Home em grade e lista, Configurações com a categoria ativa), e no WebKitGTK real (janela offscreen), nos dois temas.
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
- **Status:** Concluída (16/12/2026, merge do PR #42). O usuário testou no WebKitGTK pelo `npm run preview` (nos dois temas), aprovou no Figma os botões Desfazer das quatro telas do equalizador e autorizou o merge em 16/12/2026. Ampliação: `fafb880`, correção `79f462e`. Revisão DuoForge 4/5 aprovou `f52bdb7` em 16/12/2026 (Chromium com IPC simulado de 360 a 1024 px, nos dois temas; 180 testes); um não impeditivo não aplicado: com uma edição já aplicada e o foco num campo de texto do editor, manter Home (ou End) pressionado bloqueia o Ctrl+Z até soltar a tecla, porque o editor conta as teclas de ajuste capturadas na seção inteira. Revisão DuoForge 3/5 (`63e5091`) pediu, para esta REF, que o campo de ganho do Básico não invadisse as bandas vizinhas com texto longo (reproduzido em 560×420 com zeros à esquerda); corrigido em `79f462e`: o quadro fica limitado à coluna e o texto rola dentro do campo (conferido no Chromium em 560×420 com "000007"). Ampliação: o `<output>` do ganho de cada banda do modo Básico virou um campo de texto (`GainField` em `editor.tsx`) no mesmo quadro (`.eq-fader-value`, com as medidas, as cores e a tipografia anteriores e a largura do texto acompanhando o valor, para ele continuar centrado); usa `bandValue` do campo Ganho do Avançado, aceita o sinal tipográfico (−) e o sufixo dB, seleciona o texto ao receber o foco e seleciona a banda, como o fader; foco e valor inválido seguem o campo do Avançado (contorno de destaque e borda de erro). O Figma não foi alterado nesta ampliação: o quadro do valor já existe no protótipo e não muda de aparência. Teste em `tests/dom/undo.test.mjs` (cinco campos, nome acessível, valores com sinal e sufixo, inválidos, Esc e Desfazer) e inspeção no Chromium com IPC simulado (escuro e claro em 1024×768, escuro em 560×420: valor centrado, foco visível, borda de erro, sem rolagem horizontal). Na mesma rodada foi aplicado o não impeditivo da revisão 1/5 (o teste DOM compara booleanos). Implementação inicial (`5bedca7`) aprovada na revisão DuoForge 1/5: Causa: no Figma, Restaurar parâmetros do preset é um botão de 36 × 36 px com o ícone `Lucide / rotate-ccw` de 20 px; no código o Restaurar usava 18 px e o Desfazer (`Undo2`) 16 px, com o mesmo botão (`eq-tool`, 36 px). Os dois ícones passaram a 20 px. O Desfazer aparecia à direita do Restaurar e empurrava o Restaurar 44 px para a esquerda; agora ocupa um lugar reservado do tamanho do botão (`.eq-undo-slot`) à esquerda do Restaurar, e nem o Restaurar, nem o seletor Básico/Avançado, nem a largura do título mudam quando ele aparece ou some. Quando a barra quebra em janela estreita (contêiner até 560 px), as ações ficam à direita, como na largura normal, para o lugar vazio não virar recuo. Decisão visual: o lugar reservado foi preferido ao botão sempre visível e desabilitado, porque a REF-029 pede que o Desfazer desapareça. Figma (sessão de 10 chamadas: `create_session` e 9 `use_figma`, 2 de escrita): criado o componente `Lucide / undo-2` (nó 593:9368, seção ASTRO A50 · Equalização da página 02 — Components, 20 px, traço 1,5 e cor ligada ao mesmo token do `rotate-ccw`) e o botão **Desfazer** (cópia do Restaurar preset, com o ícone novo) antes do Restaurar em **Operações do rascunho** das quatro telas do equalizador (Básico e Avançado, escuro e claro; nós 593:14310, 593:14316, 593:14322 e 593:14328). Regra registrada em DESIGN_SYSTEM.md (Equalização). Teste: `tests/dom/undo.test.mjs` (lugar reservado antes do Restaurar, botões e ícones de 20 px nos dois modos, regra da janela estreita; falha com o código anterior) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado: escuro em 1024×768 (Básico) e claro em 1024×768 e 560×420 (Avançado, nome longo): Restaurar em x fixo com e sem o Desfazer, mesmos tamanho e cor, título truncado sem invadir os botões. Pendente: validação no WebKitGTK (`npm run preview`) e aprovação do protótipo atualizado no Figma. Revisão DuoForge 1/5 aprovou `c1fe5e3` (obrigatórias 0/2), em 16/12/2026; um não impeditivo, aplicado depois em `fafb880` a pedido do usuário: `tests/dom/undo.test.mjs` comparava nós DOM diretamente entre si ou com `null` (a convenção do TESTING.md prefere comparar booleanos, como `undo() === null`, para o node:test não inspecionar a árvore numa falha).
- **Área:** ASTRO A50 / Equalizador / Barra de ações do editor (modos Básico e Avançado); campos de ganho do modo Básico (ampliação de 16/12/2026)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** Nos modos Básico e Avançado do equalizador, ao editar qualquer parâmetro aparece o botão Desfazer ao lado do botão Restaurar parâmetros do preset. O botão Desfazer não existe no Figma, mas o usuário considera que faz sentido mantê-lo. Visualmente, o Desfazer parece menor que o Restaurar, e a diferença destoa quando os dois ficam lado a lado. Leitura inicial do código: os dois botões usam o mesmo componente de botão de ícone e a mesma classe, mas o ícone do Restaurar (`RotateCcw`) tem tamanho 18 e o do Desfazer (`Undo2`) tem tamanho 16, o que provavelmente causa a diferença percebida. Além disso, o Desfazer só é renderizado quando há histórico, ou seja, surge dinamicamente ao lado do Restaurar.
- **Comportamento desejado:** Os dois botões devem ter o mesmo tamanho, com ícones de mesmo tamanho nominal, e ficar alinhados entre si, no mesmo eixo e com espaçamento regular, tanto com o Desfazer presente quanto ausente. O tamanho de referência é o do botão Restaurar já prototipado no Figma; não supor outro valor. Ampliação (pedido do usuário, 16/12/2026): no modo Básico, o valor em dB de cada uma das cinco bandas pode ser digitado no próprio quadro do valor, como alternativa ao fader; vale a mesma regra do campo Ganho do modo Avançado (inteiro de −7 a +7 dB), o valor confirmado entra no histórico do Desfazer, um valor inválido não é aplicado e Esc devolve o valor atual.
- **Diretrizes de implementação:** Usar o tamanho do ícone e do botão do Restaurar, conforme o Figma, também para o Desfazer, e confirmar se a diferença vem apenas do ícone (16 contra 18) ou também de estilo da classe do botão. Preservar a posição do Restaurar e evitar deslocamento do layout quando o Desfazer aparece ou some (avaliar reservar o espaço ou manter o botão visível desabilitado sem histórico, conforme a decisão visual). Preservar funções, tooltips, nomes acessíveis, estados de foco e desabilitado, navegação por teclado e o comportamento de Desfazer e Restaurar. Como o Desfazer não existe no Figma, registrar o botão no protótipo e no Design System (mesmo tamanho e estilo do Restaurar) para que a referência visual passe a incluí-lo; não remover o botão.
- **Critérios de aceite:**
  - Desfazer e Restaurar têm botões e ícones do mesmo tamanho e estão alinhados, nos modos Básico e Avançado.
  - Quando o Desfazer aparece ou desaparece, o Restaurar e o restante da barra não mudam de posição de forma perceptível.
  - Funções, tooltips, acessibilidade e estados continuam inalterados, nos temas claro e escuro.
  - O Figma e o Design System passam a incluir o botão Desfazer com o mesmo padrão.
  - (Ampliação) No modo Básico, o ganho das cinco bandas pode ser digitado no quadro do valor, aceitando de −7 a +7 dB (com ou sem sinal e sufixo dB); Enter ou a saída do campo aplicam o valor como uma edição, que o Desfazer reverte; um valor fora da faixa ou fracionário fica marcado como inválido e não é aplicado; Esc devolve o valor atual. A aparência do quadro não muda, e o foco é visível, nos dois temas.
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
- **Status:** Concluída (16/12/2026, merge do PR #43). O usuário testou no WebKitGTK pelo `npm run preview` (commit `92b61a5`, simulação) e aprovou em 16/12/2026, incluindo os ajustes pedidos depois do primeiro teste. A revisão 5/5 (`391ea58`) não apontou nada no ajuste desta REF, mas terminou no limite de 5 revisões sem aprovação (item da REF-031); por decisão do usuário, segue sem nova revisão. Revisão DuoForge (tarefa conjunta com a REF-031): sem achados nas rodadas 1/5 a 4/5; a 4/5 aprovou `e297171`. O Figma não define esse espaço: o componente `EQ · Item de preset` tem só o nome e a marca (gap de 8 px e padding de 12 px, ligados a tokens) e o botão de três pontos não aparece nas linhas das telas. O usuário decidiu (16/12/2026) usar 8 px, o mesmo gap do item no Figma, só no código e no DESIGN_SYSTEM.md, sem editar o Figma. Causa: em `.eq-preset-row` o botão do nome (com a marca no fim) e o botão de opções eram vizinhos sem intervalo, e o fundo de hover do botão quase encostava na marca. Correção: `column-gap: 8px` na linha (`src/features/astro/equalizer/equalizer.css`); o botão continua aparecendo só por opacidade (o espaço dele já é reservado), então a marca não se move no hover; tamanhos dos ícones, truncamento do nome, alvos de clique e foco ficam iguais; o nome perde 8 px de largura antes de truncar. Vale para presets de fábrica e personalizados. Na validação visual apareceu um defeito preexistente que contrariava o critério de nomes longos: o item da grade da lista (`div[data-eq-preset]`) tinha o mínimo automático do grid, crescia com o nome e a lista rolava na horizontal sem truncar; `min-inline-size: 0` nos itens de `.eq-preset-list` faz o nome truncar com reticências (o `title` continua com o nome completo). Teste: `tests/dom/preset-check.test.mjs` (regras do CSS e estrutura da linha nos dois tipos de preset; falha sem o afastamento). Inspeção no Chromium isolado com IPC simulado, nos dois temas, em 1024×768 e 560×420: 8 px entre a marca e o botão, marca parada com e sem hover, nome longo truncado, sem rolagem horizontal. Ajuste pedido pelo usuário depois da aprovação 4/5 (16/12/2026): no preset aplicado o botão de três pontos fica sempre visível ao lado da marca, e não só no hover ou no foco, para a marca não parecer deslocada quando o cursor sai (`.eq-preset-row[data-selected="true"] .eq-menu-trigger`); nos demais presets o comportamento continua o mesmo. Teste em `tests/dom/preset-check.test.mjs`. Revisão independente colada pelo usuário (16/12/2026, sobre `ea2243e`) apontou que o `column-gap` criava um vão de 8 px entre os botões que não selecionava o preset, contra o critério de preservar a área clicável; corrigido em `e5ecc0e`: o afastamento passa a ser `padding-inline-end: 8px` do botão do nome (`.eq-preset-name`), com a mesma aparência; no Chromium isolado, nos dois temas, a distância continua 8 px e um clique nesse espaço seleciona o preset. Sem nova revisão DuoForge (limite de 5 revisões).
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
- **Status:** Concluída (16/12/2026, merge do PR #40). O usuário testou no WebKitGTK pelo `npm run preview` e autorizou o merge em 16/12/2026. Revisão DuoForge 1/5 aprovou `72ff8ea` sem achados (obrigatórias 0/2), em 16/12/2026. Causa: a legenda `Gen 4 · PC/Xbox` estava escrita diretamente no cabeçalho de Controles (`src/features/astro/page.tsx`) e no componente `DeviceHeader` do Figma. A linha foi removida do código e das variantes Dark e Light do `DeviceHeader` (página 02 — Components); o bloco de identificação passou de três para duas linhas (nome de exibição e título da visão), sem espaço vazio, e o estado e a bateria continuam centralizados à direita. Conflito registrado: o DEVICE_UI_SPEC.md dizia que o `DeviceHeader` identifica modelo e variante; o trecho e a tabela de componentes passam a dizer que ele mostra o nome de exibição, o título e o estado, sem variante de hardware, que fica no bloco de identidade das Configurações. Fora do escopo: o bloco de identidade das Configurações ("ASTRO Gaming · Gen 4 · PC/Xbox") permanece, como a entrada permite; o subtítulo do equalizador ("ASTRO A50 Wireless · Gen 4") fica para a REF-036; o nome "ASTRO A50 Wireless" fixo acima do título, quando não há nome personalizado, é da REF-034; os avisos funcionais que citam Gen 4 continuam. A VATA não tem detalhe de variante no cabeçalho. Teste: `tests/dom/astro-heading.test.mjs` (falha com a legenda de volta) e a validação completa do AGENTS.md. Inspeção no Chromium isolado com IPC simulado, nos dois temas em 1024×768 e no claro em 560×420: cabeçalho com 54 px, estado e bateria alinhados ao centro do bloco, sem rolagem horizontal.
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
- **Status:** Concluída (17/12/2026, PR #52). [Prévia e textos aprovados](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=675-71183). Removidos o tooltip, o ícone de ajuda e os três textos citados. Aviso curto apenas para efeito sem modelo e “Somente leitura” quando aplicável. Demais avisos e acessibilidade preservados.
- **Validação:** 216 testes do frontend e 345 testes Rust passaram, com 15 ignorados. Build e verificações locais aprovados. Inspeção em Chromium e WebKitGTK com IPC simulado, nos dois temas e idiomas, sem acesso físico. Sem pendências manuais para esta referência.
- **Revisão e integração (17/12/2026):** O usuário revisou a implementação de `c9d6347` fora do DuoForge e autorizou o merge. O DuoForge não concluiu uma revisão. O usuário dispensou os checks remotos deste PR por falta de cota do CI. Os commits seguintes alteraram apenas a documentação.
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

### REF-046 — Padronizar o topo das Configurações dos periféricos em um elemento único

- **Data:** 17/12/2026
- **Status:** Concluída (17/12/2026, merge do PR #51 autorizado pelo usuário): revisão DuoForge 2/5 aprovada em `5af0518` (a 1/5 pediu incluir o título no elemento padrão, corrigido em `673330c`; revisão estática, contexto complementar parcial, tela genérica verificada só no código); testes DOM, WebKitGTK nos dois temas a 1024 e 560 px e teste do usuário no `npm run preview`. o componente `DeviceSettingsTop` (título "Configurações" com o foco da navegação, imagem, nome com o lápis e motivo sem reconhecimento) substitui os títulos e blocos próprios do ASTRO (`.astro-device`), do VATA (`.vata-device`, `.vata-settings h1`) e da tela genérica; tamanhos e espaçamentos vêm só de `.device-settings-top`, `.device-identity` e da regra comum das páginas de Configurações (`.device-scroll > .device-settings`, 24 px até os cartões), e a margem das telas de periférico deixou de ser exclusiva do ASTRO. Nas Configurações do headset, as mensagens de estado (indisponível, carregando, erro) passaram a vir abaixo do nome, antes dos cartões. Revisão DuoForge 1/5 (`93ba430`): 1 obrigatória (o título ainda era de cada tela), corrigida. Medido no WebKitGTK, nos dois temas, a 1024 e 560 px: título na mesma posição, 24 px até a imagem, 4 px até o nome e 24 px até os cartões nas duas telas. PR próprio, empilhado sobre o da REF-044 (#50). Figma não alterado nesta etapa.
- **Área:** Configurações do dispositivo (ASTRO A50, Redragon VATA PRO e tela genérica)
- **Categoria:** Interface e consistência visual
- **Comportamento atual:** No preview de 17/12/2026, o usuário notou que o título e o bloco de identidade das Configurações do headset tinham medidas diferentes das do teclado. Cada tela tinha regras próprias: margem superior e lateral só no ASTRO (título em 84 px × 91 px no teclado), intervalo de página de 24 px no ASTRO e 20 px no teclado, 3 px × 4 px entre imagem e nome e um `padding-block-end` de 24 px só no teclado (44 px do nome aos cartões).
- **Comportamento desejado:** Um elemento padrão para o topo das Configurações de qualquer periférico, com o mesmo título, os mesmos tamanhos e os mesmos espaçamentos, sem ajuste individual por tela.
- **Critérios de aceite:**
  - Headset, teclado e tela genérica usam o mesmo componente e a mesma regra de CSS, sem regra própria de bloco por periférico.
  - Título "Configurações" na mesma posição e no mesmo tamanho nas duas telas; nome com o mesmo tamanho; espaços iguais (título → imagem, imagem → nome, nome → cartões).
  - Só o tamanho da imagem varia, pela categoria visual do modelo já usada na Home.
  - Dois temas, sem estouro horizontal em janela estreita.
- **Dependências e referências:** REF-044 (sem as linhas de texto abaixo da imagem); DEVICE_UI_SPEC.md (Configurações).
- **Evidência:** Captura do usuário no preview; medições no WebKitGTK antes e depois (fora do Git).

### REF-052 — Equalizador sem sobreposição na janela estreita (360 px)

- **Data:** 21/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #78, junto com a REF-061). [Protótipo da variante A](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=845-31958) aprovado pelo usuário em 22/12/2026. Validada no WebKitGTK com headset simulado; o usuário aprovou pelas capturas, sem ensaio na janela real. Revisada em outra sessão do Claude, sem DuoForge. Ver a [validação no WebKitGTK](../TESTING.md#ref-052-e-ref-061--equalizador-estreito-e-altura-dos-painéis).
- **Decisão visual:** Até 440 px de largura do contêiner do equalizador (544 px de janela no layout atual), manter as cinco bandas lado a lado com rótulos numéricos, Hz e dB na escala lateral e nomes acessíveis completos. Colocar o seletor Básico/Avançado em linha própria, “Em uso” acima de “Não gravado” e a legenda do gráfico em duas linhas, mantendo o nome do canal inteiro. Preservar o layout normal acima desse limite.
- **Área:** ASTRO A50 / Equalizador / editor básico e barra do editor
- **Categoria:** Interface e consistência visual (com protótipo da variante estreita)
- **Comportamento atual:** Na validação do PR #59 (20/12/2026, prévia nativa no WebKitGTK, dispositivos simulados), com a janela na largura mínima de 360 px (`minWidth` do `tauri.conf.json`), o editor básico do Equalizador se sobrepõe: os rótulos "Banda N" e as frequências ("4.001 Hz") invadem as colunas vizinhas, as caixas de ganho ("+6 dB") passam da coluna e o seletor Básico/Avançado sai do cartão. O defeito já existia na `main`, antes da REF-035/036; o cabeçalho da visão está correto nessa largura.
- **Causa (leitura do CSS em 21/12/2026):** a 360 px a área do Equalizador tem cerca de 256 px (64 px da barra lateral e 20 px de recuo de cada lado) e o editor, com o recuo de 16 px da regra `@container (max-width: 560px)`, cerca de 222 px. A grade `.eq-faders` (20 px da escala e cinco colunas com intervalo de 6 px) deixa cerca de 34 px por banda, mas `.eq-fader-value` tem `min-inline-size: 70px`, que vence o `max-inline-size: 100%`, e os rótulos de banda e de frequência usam `white-space: nowrap`. Na barra, o grupo de ações (lugar do Desfazer, Restaurar e o seletor com dois botões de 92 px) não quebra (`flex: none`) e soma cerca de 284 px.
- **Comportamento desejado:** Na largura mínima e em larguras intermediárias, o editor mostra as cinco bandas, os ganhos e o seletor de modo sem sobreposição, sem estouro do cartão e sem rolagem horizontal da página, nos dois temas e nos idiomas disponíveis. A largura normal não muda.
- **Critérios de aceite:**
  - A 360 px, nenhum rótulo, valor ou controle do editor sobrepõe outro nem passa do cartão.
  - O valor de cada banda continua editável e legível, com a unidade identificável.
  - O seletor Básico/Avançado, o Restaurar e o Desfazer continuam visíveis e operáveis.
  - Sem mudança visual acima da largura em que a variante estreita entra.
- **Dependências e referências:** REF-028 (campo de ganho e lugar fixo do Desfazer), DEVICE_UI_SPEC.md (janela estreita e rolagem), ASTRO_A50.md (Equalizador).
- **Evidência:** Capturas da validação do usuário de 20/12/2026 (`base-bands.png`, `en-eq360-360x600.png`), fora do Git.

### REF-061 — Alinhar a altura dos painéis do Equalizador e de Presets

- **Área:** A50 → Equalizador, layout em duas colunas.
- **Evidência:** Duas capturas do usuário em 22/12/2026, a 1920 × 1080 no modo Básico. O editor mede 374 px. O painel Presets mede 448 px sem presets pessoais e 616 px com a lista cheia. A memória do headset desce 168 px entre os dois estados.
- **Causa:** Em `equalizer.css`, a biblioteca tem altura mínima de 448 px e o alinhamento inicial da grade deixa os painéis com alturas independentes. A lista pessoal cresce até o limite de 220 px ou 40% da altura da janela antes de rolar.
- **Preferência do usuário:** Aproveitar a altura disponível na janela para dimensionar os dois painéis juntos. Ampliar os trilhos e a escala das bandas no modo Básico. Preservar a altura confortável das linhas de presets e evitar rolagem precoce. A proporção deve considerar também o espaço necessário para a memória do headset.
- **Critérios de aceite:**
  - Em duas colunas, alinhar as bordas superiores e inferiores dos dois painéis. A quantidade de presets não deve deslocar a memória nem criar uma faixa vazia abaixo do editor.
  - A 1920 × 1080, buscar exibir de três a cinco presets pessoais completos sem rolar, além dos de fábrica, mantendo a memória visível. Usar a altura útil como referência para iniciar a rolagem, sem impor um limite fixo de itens.
  - Manter os cabeçalhos e ações de criação e importação acessíveis. Usar rolagem interna quando necessário, sem cortar menus ou foco do teclado. Preservar a rolagem vertical da página no layout empilhado da REF-052.
  - Comparar zero, um, três, cinco e mais de cinco presets pessoais, incluindo nomes longos, nos modos Básico e Avançado, nos dois temas e idiomas no WebKitGTK. Reproduzir as duas capturas de referência.
- **Implementação (22/12/2026):** Em duas colunas, editor e Presets medem 524 px com qualquer quantidade de presets, e a memória não se move. A lista pessoal mostra três linhas e rola por dentro. Trilhos e gráfico preenchem o editor (trilho de 294 px, antes 144; gráfico de 286 px, antes 234). Em janelas baixas, a página rola.
- **Ajuste pedido pelo usuário (22/12/2026):** A primeira versão esticava os painéis até 736 px a 1920 × 1080, e o usuário achou o equalizador grande demais e largo demais. A altura deixou de seguir a janela e a largura máxima da visão passou de 1280 para 1040 px (editor de 982 para 742 px). Ele confirmou que achava a visão larga demais e estranhou a lista ainda não rolar com cinco presets pessoais; agora ela rola a partir do quarto.
- **Correção incluída:** Desde o PR #77, o gráfico do modo Avançado encostava nos campos da banda. O intervalo de 16 px voltou em todas as larguras.
- **Status:** Concluída (22/12/2026, merge do PR #78, junto com a REF-052). Tamanho aprovado pelo usuário: 1040 px de largura e trilhos de 294 px. Validada no WebKitGTK com headset simulado; o usuário aprovou pelas capturas, sem ensaio na janela real. Revisada em outra sessão do Claude, sem DuoForge. Ver a [validação no WebKitGTK](../TESTING.md#ref-052-e-ref-061--equalizador-estreito-e-altura-dos-painéis).

### REF-062 — Texto quando não há presets em Meus presets

- **Área:** A50 → Equalizador → Presets → Meus presets.
- **Pedido do usuário (22/12/2026):** Mostrar um texto centralizado quando não houver nenhum preset personalizado. Prototipar no Figma e implementar em seguida.
- **Comportamento anterior:** Sem presets pessoais, a área abaixo de Meus presets ficava vazia.
- **Decisão visual:** Uma linha no centro da área da lista, com "Nenhum preset personalizado" em português e "No custom presets" em inglês. Usa Control Caption (13/18) e Text Secondary. [Protótipo no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=863-74542).
- **Critérios de aceite:**
  - O texto aparece só quando a biblioteca carregou e não há preset pessoal. Some ao criar, duplicar ou importar o primeiro e volta ao excluir o último.
  - Não aparece durante o carregamento nem quando a carga falha.
  - Em duas colunas, os painéis mantêm os 524 px da REF-061. Com os painéis empilhados, o texto ocupa a altura de um item, e criar o primeiro preset não desloca a memória do headset.
  - Texto inteiro e centralizado nos dois temas e idiomas, até 360 px de janela.
- **Status:** Concluída (22/12/2026, merge do PR #82). Textos aprovados pelo usuário em 22/12/2026. Validada no WebKitGTK com dispositivos simulados, sem ensaio no computador do usuário. Ver a [validação](../TESTING.md#ref-062--texto-de-meus-presets-vazio).

### REF-077 — Textos de desconexão iguais no headset e no mouse

- **Data:** 25/12/2026
- **Status:** Concluída (26/12/2026, PR #132). Protótipo aprovado e código feito em 25/12/2026. Revisão de `4f47b1a` em 26/12/2026, sem defeitos. Falta conferir nos aparelhos reais, sem gravar.
- **Área:** ASTRO A50 e mouse DEX / Controles e Configurações
- **Categoria:** Interface
- **Comportamento desejado:**
  - Sem USB, os dois mostram **Desconectado** em Controles, com o ícone `unlink` e o aviso **Dispositivo indisponível.**
  - Nas Configurações do A50 sem USB, a linha Headset mostra **Desconectado** em vez de **Sem resposta**.
  - Com o mouse respondendo, o cabeçalho mostra **Conectado** em vez de **Mouse conectado**. Substitui o texto da REF-048 e segue a REF-055.
- **Não muda:** o headset desligado continua **Desligado**. O mouse desligado continua **Sem resposta**, porque o Alloy não distingue desligado de dormindo.
- **Desenho:** [prancha no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=961-114938).
- **Critérios de aceite:** telas iguais à prancha, nos dois temas e nos dois idiomas; nenhum texto muda no teclado.
- **Relacionadas:** REF-048 e REF-055.
- **Evidência:** pedido e aprovação do usuário por voz em 25/12/2026.

### REF-078 — Contorno de foco só na navegação por Tab

- **Data:** 25/12/2026
- **Status:** Concluída (26/12/2026, merge do PR #131, autorizado pelo usuário), para a v0.4.0. Revisada sem defeitos no `7b7b6a4`.
- **Área:** Toda a interface / foco e teclado
- **Categoria:** Interface
- **Comportamento observado:** O contorno de foco aparecia usando só o mouse ou ao apertar uma tecla que não é o Tab. Exemplo: abrir **Editar dispositivo** e clicar em **Cancelar** deixava o contorno, e a dica, no botão de editar.
- **Causa:** O WebKit responde a `:focus-visible` em qualquer tecla e quando o código devolve o foco a partir de um campo de texto. A REF-008 só tratava o Esc.
- **Comportamento desejado:** O contorno aparece só depois de Tab ou Shift+Tab e some no próximo clique. O desenho dele não muda.
- **Regra:** uma marca na raiz (`src/lib/focus-ring.ts`) e uma regra global em `alloy.css`, que valem também para componentes novos. Substitui a guarda da REF-008 e mantém o retorno sem contorno da REF-004.
- **Consequências:**
  - Campos de texto também não mostram o contorno no clique; o cursor indica o campo.
  - A dica por foco segue a mesma regra.
  - Nos seletores e nos menus do Equalizador abertos pelo mouse, a opção alcançada pelas setas usa o fundo do hover, como no menu de contexto.
- **Critérios de aceite:** com o mouse, Esc, setas, Enter ou letras, nenhum contorno surge; com Tab e Shift+Tab, ele aparece em todos os controles, nos dois temas.
- **Relacionadas:** REF-004 e REF-008.
- **Resultado:** [validação da REF-078](../TESTING.md#ref-078--contorno-de-foco-só-no-tab).
- **Evidência:** pedido do usuário por voz em 25/12/2026.

### REF-080 — Ícone branco na bandeja do sistema

- **Data:** 25/12/2026
- **Status:** Concluída (25/12/2026, PR #135), fora da fila, por pedido do usuário, que viu o ícone na Waybar em 31/12/2026, com a candidata da 0.6.0.
- **Área:** Bandeja do sistema / ícone do Alloy Engine
- **Categoria:** Interface e consistência visual
- **Comportamento anterior:** A bandeja mostrava o símbolo 03B em azul.
- **Comportamento desejado:** O mesmo símbolo em branco, na versão que já existe no Figma. O ícone do aplicativo, da janela e do lançador continua azul.
- **Figma:** componente [03B / Mono claro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=404-243), com a mesma geometria do azul e preenchimento `#FFFFFF`.
- **Implementação:** `src-tauri/icons/tray.png` gerado de novo a partir de `src/assets/alloy-03b.svg`, em branco. A silhueta, os 144 px e a margem da REF-021 não mudam. Vale para a Stable e o Dev.
- **Limite conhecido:** Num painel claro, o branco perde contraste. A barra do usuário é escura.
- **Critérios de aceite:** O ícone da bandeja é branco, do mesmo tamanho de antes; os outros ícones do Alloy continuam azuis.
- **Relacionada:** REF-021.
- **Evidência:** pedido do usuário por voz em 25/12/2026.

### REF-100 — Animações menos fluidas na v0.6.0

- **Data:** 31/12/2026
- **Status:** Concluída (31/12/2026, merge do [PR #8](https://github.com/JP-Out/alloy-engine/pull/8) autorizado pelo usuário). Na comparação às cegas, em 31/12/2026, o usuário achou mais fluido o motor do sistema. Na v0.6.1.
- **Área:** Aplicativo inteiro, na instalação sem gerenciador de pacotes
- **Categoria:** Lógica e comportamento funcional
- **Comportamento anterior:** O usuário achou as animações mais lentas que na v0.5.0. A duração e o código delas são os mesmos nas duas versões.
- **Causa:** A v0.5.0 usava o WebKitGTK do sistema (2.54 no Arch). O pacote da v0.6.0 leva o 2.52.6 do Ubuntu 24.04, que gasta mais processador e atualiza menos quadros. A medição no computador do usuário e a comparação às cegas na tela dele apontam para o mesmo lado.
- **Solução:** O Alloy instalado usa o WebKitGTK do sistema quando ele carrega inteiro e é igual ou mais novo que o do pacote. Nas outras máquinas, segue com o do pacote. `ALLOY_MOTOR=pacote` força o do pacote.
- **Critérios de aceite:** Com o motor do sistema disponível, ele é o carregado; sem ele, mais velho ou incompleto, o Alloy abre com o do pacote; o usuário vê diferença na comparação às cegas.
- **Resultado:** [validação da REF-100](../TESTING.md#ref-100--motor-de-tela-e-fluidez).
- **Relacionadas:** REF-070, REF-089, REF-101.

### REF-101 — Falha do WebKit ao sair pela bandeja

- **Data:** 31/12/2026
- **Status:** Pendente. Vista uma vez no computador do usuário, na v0.6.0.
- **Área:** Encerramento do aplicativo
- **Categoria:** Lógica e comportamento funcional
- **Comportamento observado:** Ao sair pela bandeja, o processo web terminou com falha de segmentação, já no encerramento. O volume voltou e o Alloy reabriu normal. As outras saídas do dia não falharam.
- **O que se sabe:** A pilha passa pelo WebKitGTK do pacote e pelo Mesa do sistema. A mistura dos dois como causa é hipótese. A REF-100 deixa de misturá-los onde o motor do sistema é usado, mas isso não prova que a falha some.
- **Próximo passo:** Acompanhar as saídas da próxima versão; se repetir, comparar a pilha.
- **Relacionada:** REF-100.

### REF-096 — Aviso de Importar, Exportar e Restaurar fora de vista

- **Data:** 31/12/2026
- **Status:** Concluída (31/12/2026, merge do [PR #5](https://github.com/JP-Out/alloy-engine/pull/5), autorizado pelo usuário). Fora das ondas: defeito anotado durante a REF-075.
- **Área:** Configurações, card Dados e diagnóstico
- **Categoria:** Interface e consistência visual
- **Comportamento anterior:** O resultado dessas ações sai depois da última linha do card. Com o botão perto do fim da janela, o aviso ficava abaixo da área visível, e o clique parecia não ter feito nada. Valia para a falha e para o sucesso, também em 1100 × 900.
- **Comportamento desejado:** O aviso aparece sem precisar rolar a página.
- **Solução:** A página rola só o necessário para mostrar o aviso, como já fazia com o conflito de importação. O foco continua no botão, e o desenho não muda.
- **Critérios de aceite:** Falha de Importar e sucesso de Exportar, Exportar registros e Restaurar à vista, com a janela baixa ou alta.
- **Resultado:** [validação da REF-096](../TESTING.md#ref-096--aviso-das-ações-de-dados).
- **Relacionadas:** REF-075.

### REF-095 — Ícone do Alloy ainda grande na bandeja e no lançador

- **Data:** 30/12/2026
- **Status:** Concluída (30/12/2026, merge do [PR #1](https://github.com/JP-Out/alloy-engine/pull/1) autorizado pelo usuário, que aprovou o antes e depois). Ele conferiu o tamanho na barra e no menu em 31/12/2026, com a candidata da 0.6.0.
- **Área:** Ícone do aplicativo e ícone da bandeja
- **Categoria:** Interface e consistência visual
- **Comportamento anterior:** Na Waybar do usuário (ícone de 18 px), o símbolo ocupava 16 px, e a Steam e o WhatsApp, 14 px. A REF-021 tinha medido os vizinhos em 16 px. No rofi (ícone de 24 px), o símbolo ocupava os 24 px, e os vizinhos, cerca de 20 px, porque o ícone do aplicativo não tinha margem nenhuma.
- **Comportamento desejado:** O mesmo tamanho dos vizinhos, sem redesenhar o símbolo 03B.
- **Solução:** Margem transparente de 1/9 em cada lado na bandeja e de 1/12 no ícone do aplicativo, arredondada para o pixel inteiro em cada tamanho. `packaging/arch/generate-icons.sh` gera todos os arquivos a partir da matriz, inclusive `tray.png` e `icon.png`.
- **Outros sistemas:** A margem está no próprio arquivo, então vale para qualquer lançador, barra de tarefas ou bandeja, em proporção ao tamanho que cada um usa.
- **Critérios de aceite:** 14 px num ícone de bandeja de 18 px; 20 px num ícone de aplicativo de 24 px; geometria e cores iguais às de antes.
- **Resultado:** [validação da REF-095](../TESTING.md#ref-095--tamanho-do-ícone).
- **Relacionadas:** REF-021 e REF-080.
- **Evidência:** duas capturas do usuário, da Waybar e do rofi, em 30/12/2026.

### REF-085 — Remover o botão de buscar dispositivos da Home

- **Data:** 27/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #147, depois da publicação da v0.4.0). O usuário aprovou o merge em 27/12/2026. Revisada em outra sessão do Claude, no commit `02f5a81`. Na Onda 8 (v0.5.0).
- **Área:** Home
- **Categoria:** Interface
- **Pedido do usuário:** Remover o botão ao lado de **Mostrar grade** e **Mostrar lista**. Ele nunca o pediu.
- **Comportamento anterior:** O botão buscava os aparelhos de novo. O Figma nunca o teve: todas as Homes mostram só grade e lista.
- **Solução:** O botão saiu. Na demonstração, saiu também o **Buscar dispositivos** que aparecia com a detecção desligada e não fazia nada. **Buscar dispositivos** continua só no aviso de falha da descoberta.
- **Sem o botão:**
  - Com **Detecção automática** ligada, que é o padrão, a Home mostra sozinha o que foi ligado, desligado ou reconectado, e confere tudo de novo a cada 30 s.
  - Com ela desligada, um aparelho ligado ou reconectado depois de abrir o Alloy só aparece com F5, com **Recarregar** no botão direito, ao religar a opção ou ao reabrir o Alloy. A tela não diz isso.
- **Critérios de aceite:** só grade e lista ao lado do título, nos dois temas; aparelhos aparecem, somem e voltam sem busca; a falha da descoberta mantém uma saída.
- **Relacionadas:** REF-001 e REF-011.
- **Evidência:** [validação](../TESTING.md#ref-085--home-sem-o-botão-de-buscar-dispositivos).

### REF-093 — Painel de iluminação do VATA muda de altura na primeira visita

- **Data:** 29/12/2026
- **Status:** Concluída (29/12/2026, merge do PR #156 autorizado pelo usuário). Testada só com teclado simulado. Na Onda 9 (v0.6.0).
- **Área:** Iluminação do Redragon VATA PRO
- **Categoria:** Interface e consistência visual
- **Comportamento anterior:** Na primeira visita à iluminação, o painel mudava de altura quando a leitura chegava. Era uma limitação registrada na v0.5.0, que a REF-086 não resolveu.
- **Comportamento desejado:** O painel já nasce com a altura final, ou muda sem empurrar o que está abaixo.
- **Diretrizes:** Seguir a REF-086 e o [catálogo de animações](ANIMACOES.md). Não mostrar valores inventados antes da leitura.
- **Critérios de aceite:**
  - Da abertura da tela até o fim da primeira leitura, nenhum bloco muda de posição, nos dois temas e nos dois idiomas.
  - Vale também para efeitos com menos controles e para a janela estreita, ou o limite fica registrado.
- **Solução:** A espera usa a forma do último efeito lido, guardado entre aberturas, com "—" no lugar dos valores.
- **Limites:** O painel ainda pode mudar de altura uma vez na primeira leitura de todas, sem efeito guardado, e quando o efeito foi trocado fora do Alloy. No Customizável, também a 420 px ou menos de janela.
- **Resultado:** [validação da REF-093](../TESTING.md#ref-093--painel-do-vata-parado-na-primeira-visita).
- **Relacionadas:** REF-086.
- **Evidência:** limitação conhecida da v0.5.0 no [CHANGELOG](../CHANGELOG.md).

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
- **Status:** Concluída (23/12/2026, PR #96). Imagens e merge aprovados pelo usuário. Passou no [ensaio no A50](../TESTING.md#resultado-no-a50--23122026-1), sem gravação, na segunda tentativa: na primeira, a base estava com um bloqueio de segurança de causa desconhecida (REF-068).
- **Solução:** O Equalizador lê os três slots ao abrir e ao voltar a ficar visível, sem escrever nada. **Ler memória** deixa de ser permanente e só aparece depois de uma falha. Recarregar (REF-011) também relê. O comportamento abaixo é o anterior à mudança. [Validação](../TESTING.md#ref-012-e-ref-016--leitura-automática-e-ativação-de-slots).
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
- **Status:** Concluída (23/12/2026, PR #96). Merge aprovado pelo usuário. No [ensaio no A50](../TESTING.md#resultado-no-a50--23122026-1), seis trocas logo após reabrir a interface HID foram confirmadas, e uma mudança real foi recusada sem nada enviado.
- **Causa comprovada em teste:** Ao voltar de oculta, a janela reabre a interface HID e a leitura anterior perde a validade. Uma ativação pedida antes da próxima consulta, em até dois segundos, era recusada como conflito, sem nada ter mudado e sem nada ser enviado ao headset. Não há como provar que esse foi o gatilho do relato de 12/12/2026; ele é compatível com o aviso descrito.
- **Solução:** A ativação relê a memória inteira antes de enviar. Se nada mudou, segue; se algo mudou, nada é enviado. Gravar e restaurar mantêm a recusa. [Validação](../TESTING.md#ref-012-e-ref-016--leitura-automática-e-ativação-de-slots).
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Durante o uso das memórias físicas do headset, especialmente ao acionar `Ativar slot`, o aplicativo apresenta o aviso: “A memória mudou durante a leitura. Atualize para comparar.” Ainda não foi confirmado se a ativação física é concluída, bloqueada ou se o aviso é indevido.
- **Comportamento desejado:** A ativação de um slot deve funcionar quando o estado físico e as condições de segurança permitirem, sem avisos indevidos de conflito. Quando existir uma alteração concorrente real, informar a situação e permitir uma atualização segura do estado antes de uma nova ação explícita.
- **Diretrizes de investigação:** Reproduzir a ocorrência, comparar os snapshots antes e depois da operação, verificar a distinção entre slot ativo, conteúdo gravado e alterações temporárias, e identificar se a própria ativação ou uma leitura concorrente dispara a validação. Essas são hipóteses, não causas confirmadas. Revisar serialização, revisão de estado e tratamento de conflitos; preservar as validações de segurança, sem suprimir o aviso indiscriminadamente, repetir escritas automaticamente ou sobrescrever memórias. Considerar as interações com REF-012 (leitura automática) e REF-013 (ações por slot). Qualquer ensaio físico deve respeitar os procedimentos e autorizações vigentes.
- **Critérios de aceite:** Ativação de slot em condições válidas não gera aviso indevido; mudanças concorrentes reais continuam detectadas e tratadas; a interface distingue operação confirmada, conflito e estado desconhecido; nenhuma alteração não solicitada de memória ocorre. Registrar a causa comprovada e os testes de regressão.
- **Evidência:** Relato direto do usuário durante o uso e transcrição literal do aviso. Frequência, gatilho exato e causa técnica ainda não confirmados.

### REF-018 — Investigar e validar o controle de balanço Game/Chat do headset

- **Data:** 12/12/2026
- **Status:** Concluída (24/12/2026, PR #94). Merge aprovado pelo usuário, condicionado ao teste da devolução ao fechar, que [passou no A50](../TESTING.md#devolução-ao-fechar-no-a50--24122026). O [ensaio de toda a faixa](../TESTING.md#ref-018-e-ref-047--balanço-e-equalizador-por-canal) passou em 23/12/2026. O balanço entrou na Stable e perdeu o selo **Experimental**.
- **Causa do bloqueio (23/12/2026):** intencional, sem regressão nem limitação do Linux. O controle está implementado como balanço por software: atenua no PipeWire a saída Game ou a Chat e nunca escreve no headset. O Gate E só o ensaiou em −1, 0 e +1, com as saídas ociosas, e por isso a Stable o deixou de fora. O balanço físico do headset é outro ajuste: o protocolo conhecido só o lê (126 na bancada), e o valor inicial gravado não serve como controle ao vivo.
- **Ao fechar (24/12/2026):** o Alloy devolve o volume da saída que o balanço baixou, se ninguém o mudou depois ([regra](../ASTRO_A50.md#ao-fechar-o-alloy-e-depois-de-uma-queda)). Se o app cair ou for encerrado à força, o volume volta quando o Alloy abrir de novo. "Restaurar balanço anterior", descrito no ASTRO_A50.md, não existe no app.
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
- **Status:** Concluída (21/12/2026, merge do PR #66, com a REF-009). Revisão DuoForge aprovada na 2/5 (`d1114b8`) e validação no app real aprovada pelo usuário. Causa confirmada: o menu era o padrão do WebKitGTK, que aparece em qualquer `contextmenu` não cancelado. Agora nenhuma imagem (nem outro ponto da interface) recebe o menu do navegador: sobre imagens aparece o menu Geral do Alloy (Voltar e Recarregar), sem ações de imagem; o clique primário nos cartões, o menu do preset e o Copiar do texto selecionado continuam funcionando. Teste: imagem do cartão no App (`tests/dom/context-menu.test.mjs`). Validada no app real pelo usuário.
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
- **Status:** Concluída (17/12/2026, merge do PR #48). O usuário aprovou os testes do roteiro (preview e modo real) e autorizou o merge em 17/12/2026. Revisão DuoForge 5/5 (High, obrigatórias ampliadas para 4 a pedido do usuário) aprovou `73656bd`, com um não impeditivo: na sequência A → A+B → A, uma falha tardia da primeira leitura pode causar uma releitura redundante, sem efeito na tela. **Causa:** o inventário real cria toda unidade com `persistent_identity: false` e ID de sessão (`live-…`), porque o A50 e o VATA verificados em bancada não informam serial USB nem outro identificador único, e as preferências individuais exigiam identidade persistente (DATA_MODEL.md, "Identidades reais na Etapa 04"). O mesmo gate travava o lápis, a Representação do teclado/Layout/Formato e as Notificações de bateria em toda unidade real; Layout e Formato também ficam desabilitados em "Usar padrão global" por especificação e têm um só par (REF-025). "Detectar layout e formato" só decide a herança global. **Decisão do usuário (17/12/2026), modelo híbrido:** unidade com identificador único guarda as preferências na identidade persistente; unidade sem identificador guarda por modelo, sem presumir identidade física. **Implementação:** migração 005 aditiva (`model_preferences`, chave = modelo do catálogo; `device_preferences` e demais dados intactos, com cópia de segurança antes de migrar). Ponto único de decisão no núcleo (`PreferenceOwner::of`): identidade persistente → unidade; modelo reconhecido sem identidade → modelo; não reconhecido → nenhum. `Inventory::preference_owner` aplica a regra nos comandos de renomear, teclado e bateria; o snapshot de configurações projeta as preferências do modelo com o ID de sessão de cada unidade (`scope: "model"`). `persistent_identity` não muda, nada usa a porta USB nem inventa serial, e as salvaguardas de identificação, leitura e escrita física seguem iguais (só preferências locais de apresentação). No frontend, `personalizable` libera lápis e seletores, e `effectiveDevices` (ponto único do nome efetivo, base para a REF-034) aplica o nome em todas as telas e numera temporariamente unidades idênticas ("Nome (1)", "Nome (2)"). Bateria: a política é guardada por modelo; a emissão real continua dependendo das notificações do sistema (REF-026). Ordem personalizada, último acesso, restauração de rota e importação continuam exigindo identidade persistente; as preferências por modelo não entram no JSON portátil v1, e "Restaurar padrões" no modo real passou a removê-las (texto da confirmação atualizado). **Ajustes de interface pedidos pelo usuário no preview (17/12/2026):** as preferências ficam sempre como seletores, desabilitados enquanto bloqueados e liberados em "Personalizar"; saíram as frases "Layout e formato seguem o padrão global." e "Define só o desenho da prévia…"; o nome nos cartões da Home ocupa uma linha, com reticências. Só uma unidade não reconhecida fica sem o lápis, com "Nome e preferências indisponíveis: a unidade não foi reconhecida." (PT/EN). **Testes:** núcleo (`crates/alloy-core/src/inventory.rs`: reconexão e troca de porta mantêm a preferência com outro ID de sessão, unidades idênticas compartilham, modelo desconhecido ou inconclusivo não recebe preferência); armazenamento (`src-tauri/src/persistence/settings.rs`: escopos independentes, persistência após reabrir, revisão, migração 4→5 preservando dados, restauração por modo, chave de modelo fora do catálogo ignorada); frontend (`tests/preferences.test.mjs` e `tests/dom/identity.test.mjs`) e a validação completa do AGENTS.md. Inspeção no WebKitGTK offscreen com IPC simulado nos dois temas. **Revisões DuoForge:** 1/5 (`dff5c90`) pediu explicar Layout e Formato bloqueados; a correção `ea6beda` foi aprovada na 2/5 e depois substituída por decisão do usuário. A 3/5 (`0472897`, esforço High autorizado) pediu duas correções obrigatórias: reler a projeção quando o inventário muda (descoberta tardia e reconexão perdiam o nome até outra consulta) e exigir reconhecimento válido mesmo com identidade persistente (núcleo, inventário e interface). Ambas foram corrigidas, com testes; a numeração passou a considerar só as unidades conectadas ao mesmo tempo (sugestão não impeditiva). A 4/5 (`246db46`, High) parou no limite com duas obrigatórias, corrigidas com autorização do usuário: cada leitura das configurações tem ordem de disparo e só a mais recente prevalece (a releitura espera gravações em andamento), e uma falha libera nova tentativa na próxima atualização do inventário; a releitura acompanha também mudança de modelo com o mesmo ID. Não impeditivos aplicados: guarda de plataforma do import restaurada e numeração só entre unidades com conexão confirmada. A 5/5 aprovou. Validação do usuário aprovada com o roteiro do PR #48.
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
- **Status:** Concluída (22/12/2026, PR #81). Substituída pela REF-073, que tirou a opção e a barra. Versão final ensaiada no Hyprland 0.57.2 do computador do usuário, em simulação. Ver a [validação](../TESTING.md#ref-023--sempre-exibir).
- **Causa comprovada:** A preferência era gravada e chegava à plataforma. O Hyprland responde aos dois protocolos de decoração do Wayland com “decoração do servidor”, mas não desenha barra de título. O GTK 3 acredita nessa resposta e deixa de desenhar a dele. Pedir a decoração nativa, portanto, não mostrava nada.
- **Decisão:** No Hyprland, a janela nasce com uma barra GTK própria, escondida em Automático e Ocultar e mostrada na hora em Sempre exibir. Barra compacta, nas cores do tema do Alloy, só com Fechar. O Hyprland não anuncia Minimizar, e Maximizar não teve efeito no ensaio, porque a regra `suppress_event = maximize` o anula. Em sessões não reconhecidas não há barra própria, para não duplicar a do ambiente. Quando a opção não tem efeito, a tela informa o motivo.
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
- **Status:** Concluída (22/12/2026, merge do PR #79). O usuário aprovou os 15 teclados do protótipo no mesmo dia. Versão final, `76f64e7`, conferida no computador dele, com teclado simulado. Ver a [validação](../TESTING.md#ref-025--layouts-e-formatos-de-teclado).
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
- **Resultado da investigação (22/12/2026):**
  - **Proposta:** ABNT2, ANSI e ISO em Full Size, TKL, 75%, 65% e 60%. São 15 pares, todos com desenho, então nenhuma combinação dos seletores fica incompatível. O 96% (pouca diferença para o Full Size) e o 40% (sem arranjo comum entre fabricantes) ficam fora.
  - **Protótipo:** [prancha REF-025](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=858-72005), com os 15 teclados e os seletores nos dois temas. Medidas e conferência em [experimentos/teclado-layouts](../experimentos/teclado-layouts/README.md).
  - **Antes:** só existia o par ABNT2 / Full Size. Os seletores das Preferências já filtram pelos pares do renderer; os das Configurações globais listam todas as opções do catálogo. O contorno em L do Enter, as cores do Spectrum e a persistência aceitam outras geometrias sem mudança de estrutura.
  - **Relação com a REF-020:** o bloqueio dos seletores vinha da falta de identidade persistente, resolvida no PR #48. Ter uma única opção não os desabilitava, só os deixava sem alternativa.
- **Decisões aprovadas (22/12/2026):**
  - ABNT2 em 75% e 65%: com a seta para cima na linha do Shift, não sobra espaço para a tecla `/ ?`. A proposta desenha sem ela, com Shift direito de 1,75u. A evidência é indireta: um [relato de usuários do RK84](https://www.clubedohardware.com.br/forums/topic/1644534-como-usar-o-no-teclado-rk-royal-kludge-rk84-75-abnt/) e um [artigo sobre a tecla](https://typingsafari.com/blog/tecla-extra-abnt2-barra-interrogacao-intlro).
  - ISO com as legendas do Reino Unido.
  - Teclas do mesmo tamanho em todos os formatos, com o teclado centralizado. O CSS anterior esticava qualquer geometria até 864 px, e o 60% ficaria 1,5 vez maior.
  - Texto de ajuda em Layout padrão e Formato padrão: "Usado com a detecção desligada ou quando o layout não é identificado." (e "o formato"). Com a detecção ligada, o VATA PRO é sempre reconhecido como ABNT2 Full Size e trocar o padrão não muda a prévia dele.
- **Implementação:** `keyboard_geometry` em `crates/alloy-core/src/keyboard.rs` gera os 15 pares, exportados em `KEYBOARD_GEOMETRIES`. A largura natural do desenho vem da geometria e só encolhe em janela estreita. Pause, Home, AltGr e Enter em tecla de 1u usam legenda de 10 px. A nota "A prévia visual será aplicada quando o renderer estiver disponível." foi para junto das opções de animação, as únicas ainda sem efeito. [Validação](../TESTING.md#ref-025--layouts-e-formatos-de-teclado).
- **Limitações e dependências:**
  - Um valor novo gravado ou exportado não é lido por versões anteriores do app. A versão 0.2.0 já recusa o banco atual (schema 7). Pela [RELEASE_POLICY.md](../RELEASE_POLICY.md), a mudança não cabe em uma PATCH.
  - A REF-043 (tecla pressionada) precisa associar `KeyboardEvent.code` às teclas de cada layout, não só do ABNT2.

### REF-029 — Ocultar o botão Desfazer depois de Restaurar os parâmetros do preset

- **Data:** 13/12/2026
- **Status:** Concluída (16/12/2026, merge do PR #42). O usuário testou no WebKitGTK pelo `npm run preview` (nos dois temas), aprovou no Figma os botões Desfazer das quatro telas do equalizador e autorizou o merge em 16/12/2026. Ampliação: `710584b`, correções `e62e2b3` e `1339538`. Revisão DuoForge 4/5 aprovou `f52bdb7` em 16/12/2026 (Chromium com IPC simulado de 360 a 1024 px, nos dois temas; 180 testes); um não impeditivo não aplicado: com uma edição já aplicada e o foco num campo de texto do editor, manter Home (ou End) pressionado bloqueia o Ctrl+Z até soltar a tecla, porque o editor conta as teclas de ajuste capturadas na seção inteira. Corrigido depois, em 23/12/2026: num campo de texto, essas teclas não contam mais como ajuste em andamento. Revisão DuoForge 3/5 (`63e5091`) pediu, para esta REF, que o Ctrl+Z não agisse durante um ajuste em andamento: um arraste que volta ao valor inicial com o mouse pressionado passava pela comparação entre rascunho e valor confirmado, e o atalho desfazia a edição anterior; corrigido em `1339538`: o editor registra o ponteiro pressionado (até a soltura na janela) e as teclas de ajuste mantidas, e o atalho não age nesse intervalo, com teste de regressão. Revisão DuoForge 2/5 (`46f8a50`, obrigatórias 1/2) pediu um item, corrigido em `e62e2b3`: com as bandas já iguais à referência (0 → 3 → 0), `restore` saía antes de esvaziar o histórico e o Desfazer trazia o 3 de volta; agora só encerra o histórico, sem gravar de novo (na interface o Restaurar fica desabilitado nesse estado). Teste da sequência em `tests/equalizer.test.mjs`. Ampliação: Ctrl+Z (ou Meta+Z), sem Shift, Alt nem composição, aciona o Desfazer pela regra de `src/features/astro/equalizer/undo-key.ts`, ligada à página do equalizador só quando ela está ativa (Configurações fechadas), sem diálogo próprio aberto e sem ajuste em andamento; como o Esc da REF-004, cede a menus e diálogos abertos e a outros campos de texto. O botão anuncia o atalho com `aria-keyshortcuts` (o tooltip não mudou). Nos campos numéricos do editor (`data-eq-undo`: ganho do Básico e campos do Avançado), um texto pendente é descartado primeiro e, sem ele, o atalho desfaz a última edição; o desfazer nativo do navegador fica bloqueado nesses campos porque usa uma pilha da página inteira: no Chromium, ele revertia o texto de outro campo de ganho sem aplicar o valor. Testes: `tests/equalizer.test.mjs` (regra do atalho) e `tests/dom/undo.test.mjs` (fora e dentro dos campos, fader, texto pendente, sem histórico, depois de Restaurar; falha sem o ouvinte). No Chromium com teclado real: com o foco num campo de ganho, Ctrl+Z desfez as edições em ordem e os campos mostraram sempre os valores aplicados. Implementação inicial (`891540f`) aprovada na revisão DuoForge 1/5: Causa confirmada: `restore` passava por `finishBands`, que empilha o estado anterior no histórico como numa edição comum; o Desfazer (visível com histórico) ficava na tela e trazia de volta o que foi restaurado. Agora Restaurar volta às bandas de referência e esvazia o histórico; o Desfazer some e só reaparece com uma nova edição, que é tudo o que ele desfaz. Ponto de decisão: prevalece o comportamento pedido pelo usuário (Restaurar é definitivo para o histórico da sessão), registrado em ASTRO_A50.md. As demais ações que redefinem a base já recomeçavam o histórico (abrir o equalizador, descartar ou salvar como cópia o rascunho de um preset de fábrica, criar, duplicar ou importar um preset, que entra com histórico vazio, e recarregar um preset sem pendências); renomear só troca os metadados e mantém o histórico das bandas. A visibilidade do Desfazer vem de uma regra única (`canUndo` em `model.ts`). Sem mudança na confirmação dos presets personalizados, na gravação do Restaurar nem em escritas físicas (o equalizador local não grava no headset). Testes: `tests/equalizer.test.mjs` (Restaurar esvazia o histórico, Desfazer sem histórico não grava, nova edição desfaz só ela; o teste antigo que esperava desfazer o Restaurar foi atualizado) e `tests/dom/undo.test.mjs` (o botão some após Restaurar e volta com nova edição, nos modos Básico e Avançado), mais a validação completa do AGENTS.md. Pendente: validação no WebKitGTK (`npm run preview`). Revisão DuoForge 1/5 aprovou `c1fe5e3` (obrigatórias 0/2), em 16/12/2026; um não impeditivo, aplicado depois em `fafb880` a pedido do usuário: `tests/dom/undo.test.mjs` comparava nós DOM diretamente entre si ou com `null` (a convenção do TESTING.md prefere comparar booleanos, como `undo() === null`, para o node:test não inspecionar a árvore numa falha).
- **Área:** ASTRO A50 / Equalizador / Histórico de edição (Desfazer e Restaurar)
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Depois de editar o equalizador, o botão Desfazer aparece. Ao acionar Restaurar, que devolve os parâmetros do preset ao estado original e, portanto, reverte todas as modificações, o botão Desfazer continua visível. Para o usuário, isso é incoerente: após restaurar, não haveria mais nada a desfazer. Leitura inicial do código: Restaurar é executado como uma nova edição e registra o estado anterior ao restauro no histórico (o mesmo mecanismo das edições comuns), e o Desfazer é exibido sempre que o histórico não está vazio; por isso o botão permanece e, ao ser acionado, desfaz o restauro e traz as alterações de volta.
- **Comportamento desejado:** Após Restaurar, o botão Desfazer deve desaparecer, pois os parâmetros voltaram ao estado do preset e não há alterações pendentes para desfazer. Ampliação (pedido do usuário, 16/12/2026): Ctrl+Z aciona o Desfazer com o mesmo comportamento do botão.
- **Ponto de decisão:** Como hoje o Desfazer também permite reverter um restauro, a mudança pedida tira essa possibilidade (restaurar passa a ser definitivo para o histórico da sessão). Registrar essa consequência; a alternativa é manter o histórico e esconder o botão apenas se o usuário confirmar que não quer reverter restauros. Para presets personalizados, o Restaurar já abre uma confirmação, e isso pode ser considerado ao decidir. O comportamento desejado pelo usuário prevalece, salvo decisão em contrário na etapa de refinamento.
- **Diretrizes de implementação:** Definir com clareza as regras de visibilidade do Desfazer (por exemplo, existe histórico de edições posteriores ao último estado de referência) e aplicá-las de forma centralizada, sem duplicar condições. Ao restaurar, limpar ou invalidar o histórico anterior; tratar também outras ações que redefinem a base (selecionar outro preset, salvar, aplicar) para que o botão apareça apenas quando houver algo a desfazer. Após restaurar e voltar a editar, o Desfazer deve reaparecer e desfazer apenas as novas edições. Preservar a gravação, as salvaguardas e o comportamento do Restaurar e do Desfazer nos demais casos, nos modos Básico e Avançado. Considerar a interação com a REF-028 (o botão aparece e some ao lado do Restaurar, sem deslocar o layout) e não reaplicar nem gravar configurações físicas por causa dessa mudança.
- **Critérios de aceite:**
  - Editar o equalizador faz o Desfazer aparecer; acionar Restaurar faz o Desfazer desaparecer, nos modos Básico e Avançado.
  - Depois de Restaurar, uma nova edição faz o Desfazer reaparecer e desfazer apenas essa edição.
  - O Desfazer não restaura o estado anterior ao restauro, a menos que o ponto de decisão determine o contrário.
  - Sem regressão no Restaurar (inclusive a confirmação de presets personalizados), no Desfazer e na persistência dos dados.
  - A mudança não dispara escritas físicas no headset.
  - (Ampliação) Ctrl+Z aciona o Desfazer com a mesma regra do botão, nos modos Básico e Avançado e também com o foco num fader ou num campo numérico do editor; sem nada a desfazer, nada acontece. O atalho não age com as Configurações, um diálogo ou um menu abertos nem em outros campos de texto; num campo do editor com texto digitado e ainda não aplicado, descarta esse texto primeiro.
- **Justificativa:** Coerência da interface: um botão de desfazer só deve aparecer quando há algo a desfazer.
- **Evidência:** Observação direta durante o uso e leitura do código em 13/12/2026; sem captura.

### REF-031 — Sugerir nome diferenciado ao duplicar um preset

- **Data:** 13/12/2026
- **Status:** Concluída (16/12/2026, merge do PR #43). O usuário testou no WebKitGTK pelo `npm run preview` (commit `92b61a5`, simulação) e aprovou em 16/12/2026, incluindo os ajustes pedidos depois do primeiro teste. Revisão DuoForge 4/5 aprovou `e297171` (obrigatórias 2/3), sem achados. O Figma não tem a janela Duplicar nem um padrão de nome de cópia; o usuário aprovou (16/12/2026) o padrão "Cópia de X" e, se já existir, "Cópia de X (2)", "(3)"…, sem acumular prefixo e cortando o nome original para caber em 64. Implementação: `copyName` em `src/features/astro/equalizer/model.ts` (função pura) gera a sugestão ao abrir Duplicar (`page.tsx`), com o prefixo traduzido (`Cópia de`/`Copy of` em `src/lib/i18n.ts`); compara com os nomes da biblioteca (fábrica e personalizados, sem os snapshots de slot) sem diferenciar maiúsculas; ao duplicar uma cópia, retira o prefixo de qualquer dos dois idiomas e o número final; conta grafemas com `Intl.Segmenter`, como o `validated_name` do núcleo, e corta o fim do nome original (sem deixar espaço antes do número). O campo continua editável, a gravação e as validações não mudam, e Renomear, Novo preset e Importar ficam como estavam. Padrão registrado em ASTRO_A50.md. Testes: `tests/equalizer.test.mjs` (numeração, prefixo nos dois idiomas, maiúsculas, nomes longos e emoji) e `tests/dom/duplicate-name.test.mjs` (sugestão na janela, confirmação sem editar, edição, Renomear e Novo preset inalterados, inglês; falha sem a mudança). Inspeção no Chromium isolado com IPC simulado, nos dois temas: a janela abre com "Cópia de Rock (2)" quando "Cópia de Rock" já existe ("Copy of Rock (2)" em inglês) e confirmar cria o preset com esse nome. Revisão DuoForge 1/5 (`cc384f6`, obrigatórias 1/2) apontou dois itens, corrigidos em `7517c96`: a sugestão podia passar dos 4096 bytes aceitos pelo núcleo com um nome longo em bytes (por exemplo, uma letra com milhares de acentos combinantes), e agora respeita também esse limite, ficando só com o prefixo (e o número) se nada do nome couber; e duplicar "Cópia de (2)" repetia o prefixo, e agora o número só sai quando há um nome antes dele ("(2)" vira a base). Casos acrescentados em `tests/equalizer.test.mjs`. Revisão DuoForge 2/5 (`e5614ca`, obrigatórias 2/2) confirmou as duas correções e apontou um item, corrigido em `e5224e2`: quando nada do nome cabia, a sugestão era só "Cópia de", e duplicá-la sugeria "Cópia de Cópia de"; agora o nome igual ao prefixo (nos dois idiomas) é tratado como cópia de base vazia e a sugestão seguinte é "Cópia de (2)" ou "Copy of (2)". Revisão DuoForge 3/5 (`43ac162`) parou no limite (obrigatórias 2/2) com um item: duplicar "Cópia de (2)" com "Cópia de" já existente sugeria "Cópia de (2) (2)"; a pedido do usuário, o teto de obrigatórias foi ampliado para 3 (16/12/2026) e o item foi corrigido em `15a6b3f`: quando depois do prefixo sobra só o número e o prefixo isolado já existe, a base fica vazia e a sugestão é o próximo número livre ("Cópia de (3)"); um original chamado "(2)" continua como base. Revisão DuoForge 5/5 (`391ea58`, com o complemento dos ajustes pedidos pelo usuário) parou no limite interno de 5 revisões, sem aprovação, com um item: a retirada do número final reconhecia qualquer número entre parênteses, e duplicar "Cópia de Rock(2024)" sugeria "Cópia de Rock"; corrigido em `958adbf` (só a numeração gerada, espaço e "(2)" ou maior, sai do nome) com teste em `tests/equalizer.test.mjs`. O teto de revisões é fixo e não pode ser ampliado; por decisão do usuário (16/12/2026), essa correção e os ajustes abaixo ficam sem revisão DuoForge aprovada. Trabalho extra (fora do escopo da REF, pedido pelo usuário em 16/12/2026): nas janelas Duplicar, Renomear e Novo preset, um nome longo fazia o campo crescer com o texto (`field-sizing: content` herdado do antigo seletor), alargando a janela e escondendo os botões; o campo de texto compartilhado dos diálogos (`.settings-association-select`, também no nome do dispositivo e no nome do slot) passa a ocupar a largura da coluna, e o texto rola dentro dele. Teste em `tests/dom/duplicate-name.test.mjs`; no Chromium isolado, nos dois temas, em 1024×768 e 560×420, o campo fica com 364 px, os botões ficam visíveis e a janela não rola (com a regra antiga, o conteúdo chegava a 503 px numa janela de 412 px). O limite de 64 caracteres da sugestão foi mantido por decisão do usuário: "Cópia de" com o nome cortado nunca passa do limite validado pelo núcleo. Revisão independente colada pelo usuário (16/12/2026, sobre `ea2243e`) apontou dois itens, corrigidos em `ab33d5e`: "Cópia de Rock (2024)" perdia o ano ao ser duplicada (a variante com espaço ainda era lida como numeração gerada), e a cópia numerada de um nome longo, com a base cortada, voltava ao nome sem número ("Cópia de" + 51 caracteres em vez de "(3)"). Regra atual: o " (n)" final (n ≥ 2) só é numeração gerada quando outra cópia existente, no mesmo idioma do prefixo, geraria exatamente esse nome (considerando o corte da base); então a série continua a partir de "(2)". Sem outra cópia da série, o número faz parte do nome ("Cópia de Rock (2024) (2)"). Casos em `tests/equalizer.test.mjs`. Sem nova revisão DuoForge (limite de 5 revisões).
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
- **Status:** Concluída (17/12/2026, merge do PR #49 autorizado pelo usuário): revisão DuoForge 2/5 aprovada em `775eb6d`, sem achados (revisão estática, contexto complementar parcial; requisitos atualizados para a decisão abaixo); testes DOM, WebKitGTK nos dois temas e teste do usuário no `npm run preview`. Pendência registrada: a tela genérica das visões ainda não implementadas (`src/app.tsx`) mostra o nome do periférico abaixo do título, o que contraria a decisão; corrigida em 20/12/2026 na REF-035/036, que passou essa tela ao cabeçalho global. **Decisão do usuário (17/12/2026, depois de testar no preview):** o nome do periférico não aparece acima nem abaixo do título das visões, em Controles, no Equalizador nem em visões futuras; fica só centralizado sobre a prévia do teclado, onde faz sentido. Essa decisão substitui o comportamento desejado e os critérios desta entrada sobre o cabeçalho (título do periférico no cabeçalho de Controles e no equalizador, truncamento junto do título). Antes dela, a primeira versão (`e19a007`, aprovada pela revisão DuoForge 1/5 em `3dfe460`) mostrava o nome nos três lugares, e a segunda (`08cb52b`) o truncava na largura do título; ambas foram rejeitadas no preview. **Situação encontrada:** o cabeçalho de Controles do ASTRO usava o nome personalizado ou o texto fixo "ASTRO A50 Wireless"; a Iluminação do VATA, a constante `PRODUCT_NAME` ("Redragon VATA PRO"); e o subtítulo do equalizador, "ASTRO A50 Wireless · Gen 4". **Resultado:** o cabeçalho de Controles mostra só o título da visão, o estado e a bateria, e o do Equalizador só o título; não resta nome de dispositivo, de modelo ou de variante nos cabeçalhos e subtítulos das visões. Sobre a prévia do teclado, o nome é o nome de exibição global (`effectiveDevices`, da REF-020: personalizado, senão o original, com a numeração temporária de unidades idênticas), exibido pelo componente `DeviceTitle` (`src/features/navigation/device-title.tsx`), sem constante de modelo; acompanha a renomeação sem recarregar e, quando não cabe, termina em reticências numa linha, sem limite fixo e sem tooltip (`.device-title`), com o texto completo no DOM e nas Configurações. A posição e o estilo do nome sobre a prévia não mudaram. A Home e as Configurações continuam mostrando o nome. **Especificação e Figma:** DEVICE_UI_SPEC.md registra a regra (DeviceHeader sem nome do dispositivo, em visões atuais e futuras) e TESTING.md, os testes. No Figma, o texto do nome saiu do componente `DeviceHeader` (Dark e Light; nós 11:3503 e 11:3522), que ficou só com o título da visão, o estado e a bateria; a página de periféricos não tem outro cabeçalho com nome. **Testes:** `tests/dom/device-title.test.mjs` (Controles e Equalizador sem nome, Iluminação com o nome do dispositivo e troca reativa, renomear o teclado nas Configurações muda a prévia e a Home sem recarregar, regras de truncamento; os testes de cabeçalho falharam com o nome recolocado por mutação temporária) e `tests/dom/astro-heading.test.mjs` (REF-033, ajustado para o cabeçalho só com o título).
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
- **Status:** Concluída (24/12/2026, merge do PR #93). Causa: falta de validação, não falha do teclado ([detalhes](../TESTING.md#causa-do-bloqueio-na-corrida-das-sombras-23122026)). A direção, o brilho, a velocidade e o interruptor foram liberados. O roteiro automático passou no teclado em 24/12/2026 (UTC) ([resultado](../TESTING.md#resultado-da-corrida-das-sombras-no-vata-pro-em-24122026-utc)). No mesmo dia, todos os controles funcionaram pela tela do Alloy com o teclado real.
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
- **Status:** Concluída (22/12/2026, merge do PR #75, junto com a REF-040). Implementada em 22/12/2026. O usuário aprovou brilho mínimo, interruptor e velocidade no [ensaio físico do VATA PRO](../TESTING.md#resultado-no-vata-pro-em-22122026). Opção 1: no Spectrum e no Sólido, onde zero apaga, o núcleo oferece brilho de 1 a 5 e recusa uma intenção de brilho 0; apagar é só pelo interruptor, que continua gravando 0 e restaurando o último brilho positivo. Zero lido do teclado: com referência, o controle mostra o nível que o interruptor vai restaurar; sem referência, mostra um travessão e continua editável, para escolher um nível e religar. Nos demais efeitos o zero continua sendo só um nível, sujeito aos níveis liberados. Não exigiu medição nova: os níveis 1 a 5 já tinham sido escritos, relidos e vistos na bancada de 12/12/2026. O ensaio de 22/12/2026 não aferiu cada degrau de brilho nem os atalhos físicos.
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
- **Status:** Concluída (24/12/2026, merge do PR #110) — os 16 efeitos que faltavam foram vistos no teclado em 24/12/2026 ([TESTING.md](../TESTING.md#resultado-do-catálogo-no-vata-pro-em-24122026-utc)) e a lista passa a ter os 19, com os controles de cada um. A paleta do Surmount, conferida no teclado em 25/12/2026 (UTC), entrou depois ([validação](../TESTING.md#paleta-do-surmount)). O editor do Customizável fica fora.
- **Seletor (24/12/2026):** alternativa A da [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=920-56307) aprovada pelo usuário e implementada. A lista abre em colunas de 7 a partir do oitavo efeito, com as colunas que couberem no cartão, e ← → trocam de coluna. Aparecem só os efeitos liberados e o que estiver ativo no teclado.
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
- **Status:** Concluída (21/12/2026, merge do PR #67). Revisão DuoForge aprovada na 1/5 (`f2afb3c`), sem obrigatórias (revisão estática, contexto complementar parcial). **Levantamento por dispositivo (aprovado pelo usuário em 21/12/2026).** Headset A50, Identificação: firmware do headset e da base, porta USB, carga, carregamento, leitura da bateria e estado do headset são dados lidos; Conexão ("USB na base · Rádio no headset") é constante do modelo; o ID USB "9886:002c" estava fixo na tela; a linha "Número de série do headset" mostrava sempre "Não disponível", porque o A50 não informa serial; a Base dizia "Conectada · Modo PC", mas o modo não é lido. Teclado VATA, Identificação: fabricante, modelo e layout eram constantes no próprio arquivo do teclado; ID USB, revisão e porta vêm da detecção; o resumo explicava a origem dos dados ("Fabricante, modelo e layout vêm do catálogo do Alloy…" e "Unidade verificada pela revisão USB, pela interface 01 e pelo descritor… ff1c:0092"), o que as diretrizes deste documento vetam; o aviso da prévia limitada tinha o par "ABNT2 Full Size" no texto. Dados e diagnóstico: a exceção com representação personalizada mostrava "ABNT2 · Full Size" fixo, qualquer que fosse o par gravado (defeito). Fora do escopo: a lista de riscos do SAVE_VALUES (sai com a REF-013/017) e o aviso de importação de `.astroeq` (descreve o arquivo, não o aparelho). **Implementação.** Catálogo único de modelos no frontend (`src/lib/device-catalog.ts`: fabricante, modelo, conexão quando o modelo a define, layout e formato físicos de teclados), lido pelas telas do A50 e do VATA; um periférico novo ganha uma entrada, sem texto por modelo na tela. O `AstroSnapshot` ganhou `usbId`, publicado junto com a porta só com sessão física: é o ID com que o catálogo de detecção (`inventory/catalog.rs`, `Candidate::usb_id`, também usado pelo VATA) reconheceu a unidade; sem sessão, "Não disponível". Na demonstração (`npm run preview`), a sessão física também é simulada: com a leitura simulada, a porta ("1-4") e o ID USB aparecem como os demais valores de demonstração; sem ela (base desconectada, sem permissão), ficam indisponíveis — antes, só a porta e o ID apareciam indisponíveis ao lado de firmware e bateria simulados (apontado pelo usuário no preview, 21/12/2026). Saíram a linha do número de série do A50 e o "· Modo PC" da Base (agora "Conectada"); o resumo de identificação do VATA só mostra estados úteis (unidade ambígua, dados da última conexão, identificação inconclusiva); o aviso da prévia usa o nome do par desenhado; a exceção mostra o layout e o formato gravados. Figma (página 03, telas do ASTRO nos dois temas, inclusive os quadros de exploração e de edição de nome): linha do número de série oculta e Base "Conectada"; as telas do VATA não tinham os textos explicativos. Testes: `tests/dom/astro-heading.test.mjs` (Conexão do catálogo, ID e porta da sessão física, indisponíveis sem ela, Base sem modo e sem a linha do serial) e `tests/vata-read.test.mjs` (resumo sem explicação), cada um falhando com a mutação correspondente. ASTRO_A50.md e REDRAGON_VATA_PRO.md atualizados. Validação no preview (`npm run preview`, 21/12/2026) aprovada pelo usuário, com o Figma e a interface correspondendo. Histórico — parcial (17/12/2026): por decisão do usuário, saíram os textos fixos abaixo da imagem nas Configurações do ASTRO ("ASTRO Gaming · Gen 4 · PC/Xbox" e "Headset A00085 · Base A00087"), que não vinham da leitura do dispositivo e apareceriam iguais para outra unidade; o bloco ficou só com a imagem e o nome, sem outra linha de texto, e esses dados só voltam se vierem de um dado lido ou do catálogo de forma modular. Feito em PR próprio (branch `fix/ref-044-texto-fixo-astro`, empilhada sobre a da REF-034, PR #49, porque altera as mesmas specs e testes); sem as linhas, o bloco perdeu o espaço reservado abaixo do nome (`padding-block-end` de 24 px, apontado pelo usuário no preview), e a distância até os cartões ficou só o intervalo de 24 px da página; DEVICE_UI_SPEC.md, ASTRO_A50.md, TESTING.md e `tests/dom/astro-heading.test.mjs` atualizados, e o Figma (telas do ASTRO na página 03, conteúdo do slot "Identidade do produto", Dark e Light) ficou só com a imagem e o nome. Continuam pendentes o levantamento por dispositivo e os demais textos fixos citados abaixo ("USB na base · Rádio no headset", ID USB "9886:002c", "ABNT2 · Full Size" e as telas do teclado). Revisão DuoForge 1/5 aprovada em `55b571a`, sem obrigatórias (revisão estática, contexto complementar parcial); o achado não impeditivo (o teste procurava termos de modelo também no nome) foi corrigido em `fdb6278`, sem nova revisão. PR #50 mesclado como entrega parcial, com autorização do usuário; a REF-044 continua pendente para o restante.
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
- **Status:** Concluída (22/12/2026, merge do PR #83). Causa identificada e corrigida. A falha original foi reproduzida no contêiner, sem nada injetado, primeiro pela revisão do PR. No computador do usuário ela não se repetiu, nem antes nem depois da correção. Ver a [validação](../TESTING.md#ref-045--foto-do-periférico-que-não-carrega).
  - **Causa:** se o WebKit pinta uma foto que ainda está chegando, pode guardar o quadro incompleto como definitivo. `load` dispara, o tamanho está certo e `decode()` resolve, mas o quadro não tem nenhum pixel visível. Ele fica na memória da sessão e se repete em toda tela com o mesmo endereço, por isso faltava na Home e nas Configurações. Atinge o teclado e o headset. Depende do instante da pintura, daí ser intermitente. Não depende de `decoding="async"` nem do renderizador DMABUF: ocorre com e sem os dois.
  - **Comprovação (WebKitGTK 2.52.6):** página de teste com as mesmas fotos, sem falha injetada: 344 quadros incompletos em 1.600 cargas pintadas durante a chegada (com e sem `decoding="async"`) e nenhum em 2.400 pintadas só depois do `load`. Com a entrega do arquivo mais lenta, 200 em 200 contra 0 em 200.
  - **Correção:** a foto só é pintada depois do `load` (`src/components/device-image.tsx`). Como proteção, o componente confere `decode()` e os pixels num canvas, espera até 5 s pela carga e tenta mais duas vezes com outro endereço; a tela seguinte já usa o que funcionou.
  - **Aplicativo real:** antes, 4 falhas do teclado em 42 aberturas; com a correção, nenhuma em 102. Só com a detecção, sem adiar a pintura, houve 3 falhas em 60 aberturas, e as três se recuperaram com registro.
  - **Computador do usuário (WebKitGTK 2.54.4):** nenhuma falha em 100 aberturas da `main` nem em 100 com a correção. Isso mostra que não houve regressão, mas não prova a correção; a prova é a do WebKitGTK 2.52.6.
  - **Todos os periféricos (pedido do usuário de 22/12/2026):** a recarga e o substituto "Imagem indisponível", com o ícone do tipo de aparelho, valem para qualquer modelo na Home e nas Configurações. Um periférico desconhecido ou sem foto mostra o substituto direto. `src/lib/device-visuals.ts` exige uma entrada por modelo do contrato.
  - **Registros:** cada desfecho entra uma vez por sessão em **Registros do aplicativo** (`image_vata_pro` ou `image_astro_a50`; `load_failed`, `decode_failed`, `frame_incomplete`, `timed_out`, `recovered`, `unavailable`).
- **Área:** Home / Configurações do dispositivo / Imagens dos periféricos
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Na primeira abertura do `npm run preview` depois de uma nova compilação (branch da REF-001, canal Dev, demonstração), o cartão do Redragon VATA PRO na Home mostrou o nome e o estado, mas a área da imagem ficou vazia, com o espaço reservado. A imagem também faltou nas Configurações do teclado e não voltou com hover, troca entre grade e lista ou redimensionamento da janela. Em cerca de dez aberturas seguintes não se repetiu, e o usuário nunca a tinha visto na `main`.
- **Comportamento desejado:** A imagem do periférico aparece em todas as telas que a usam, em qualquer abertura do aplicativo. Se o recurso não puder ser carregado, a interface não fica com uma área vazia sem explicação.
- **Diretrizes de investigação:** O arquivo estava na build (`dist/assets/keyboard-demo-*.webp`) e a REF-001 não alterou a imagem, o cartão nem as Configurações. Como a falha atingiu duas telas na mesma sessão, a suspeita é uma falha de carga ou de decodificação do recurso que o WebKit manteve para aquela URL, e não um erro de pintura de um cartão; o protocolo de recursos do Tauri na primeira abertura após a compilação, a decodificação de WebP com a renderização acelerada do WebKitGTK 2.54 e o atributo `decoding="async"` são hipóteses, não causas confirmadas. O WebKitGTK por software (offscreen) carregou e pintou a imagem em cinco aberturas. Registrar o erro do elemento (`error`, `naturalWidth`) quando ocorrer, para distinguir falha de carga de falha de pintura, sem depender de reprodução no hardware.
- **Critérios de aceite:** Causa identificada ou, se não reproduzível, instrumentação mínima que registre a falha de carga da imagem; nenhuma regressão no carregamento das imagens do headset e do teclado nas duas visões da Home e nas Configurações, nos dois temas.
- **Evidência:** Captura do usuário em 16/12/2026 (cartão do teclado sem imagem, com foco visível); journal do usuário sem registros do preview; não reproduzida depois.

### REF-047 — Canais de áudio e equalização do headset

- **Data:** 18/12/2026
- **Status:** Concluída (24/12/2026, PR #94): o equalizador atua só no canal Game, e o aviso da interface está certo. Histórico: proposta B aprovada pelo usuário em 21/12/2026, implementada (branch `feat/ref-047-aviso-canal`, PR #65) e validada pelo usuário no app real em 21/12/2026: build Dev com o A50 conectado, trocando a saída padrão do sistema entre HDMI e os canais Chat e Game do headset; o aviso apareceu só com o canal Chat e sumiu nas outras saídas. Revisão DuoForge 1/5 em `2f8eebb` sem obrigatórias (revisão estática, contexto complementar parcial); a sugestão opcional, um teste DOM da troca Game → Chat → Game com o Equalizador aberto, não foi aplicada. A medição acústica do canal Bate-papo continuava pendente e foi substituída pelo ensaio de ouvido de 23/12/2026. **Implementação:** o observador do PipeWire (`src-tauri/src/platform/linux/audio.rs`) passou a fazer o bind, só de leitura, do objeto de metadados `default` e segue a chave `default.audio.sink`; o grafo (`audio/graph.rs`) guarda o `node.name` de cada nó e marca a leitura do headset cujo nó é a saída padrão (nunca o microfone, e só pelo nó já associado à base); o `AstroSnapshot` publica `defaultPlayback`. No Equalizador do A50, a legenda passou a "Resposta calculada · Canal Game", e o aviso aparece abaixo do cabeçalho só com `defaultPlayback = chat_playback`, a partir da mesma leitura publicada do cabeçalho (só `watch_astro`). Testes: `the_system_default_output_marks_only_the_headset_playback_node_with_that_name` (metadado, troca, chave configurada ignorada, JSON inválido, remoção da chave, de todas as chaves e do objeto, renomeação do nó), `the_default_output_is_published_only_for_this_unit_and_generation` e `tests/dom/channel-notice.test.mjs`; cada um falha com a mutação correspondente. ASTRO_A50.md e DEVICE_UI_SPEC.md atualizados. **Protótipo:** [Quadro REF-047](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=805-31514), página "06 — Onda 2 · Protótipos", nos dois temas. Proposta A (recomendada inicialmente, não escolhida): só a legenda do gráfico do editor passa de "Resposta calculada" a "Resposta calculada · Canal Game"; é o fato medido, vale sempre e não exige leitura nova. Proposta B (escolhida pelo usuário): a legenda de A e uma linha com o ícone Lucide `info`, logo abaixo do cabeçalho, que só aparece quando a saída padrão do sistema for o canal Chat do headset ("A saída padrão do sistema é o canal Chat do headset. O equalizador atua no canal Game.") e some quando deixar de ser; exige que o app passe a ler a saída padrão do PipeWire, o que hoje não faz. Nenhuma das duas afirma o que acontece no canal Chat nem oferece botão que mude a saída. Os nomes dos canais seguem os de Controles (Volume Game, Volume Chat).
- **Área:** ASTRO A50 / Equalizador / Saídas de áudio Jogo e Bate-papo
- **Categoria:** Lógica e comportamento funcional (investigação)
- **Comportamento atual:** O A50 aparece no sistema como duas saídas: Jogo (`alsa_output.usb-Astro_Gaming_Astro_A50-00.stereo-game`) e Bate-papo (`…stereo-chat`), e nesta máquina a saída padrão do PipeWire é a Bate-papo. Na bancada da REF-013/017 (18/12/2026), o usuário não ouviu as mudanças do EQ enquanto o Spotify tocava pela saída Bate-papo; depois de mover só esse fluxo para a saída Jogo (`pactl move-sink-input`, sem mudar a saída padrão), passou a ouvir as mudanças na hora, inclusive a troca de slot pelo botão do headset. O Alloy não informa em qual canal o EQ atua.
- **Evidência:** Comprovado: o EQ atua no canal Jogo (medição acústica pelo microfone do headset, com ruído rosa tocado na saída Jogo: −10,9 dB com todas as bandas em −7 dB e volta a −0,4 dB com os valores originais; registros em TESTING.md, branch `bench/astro-ref-013-017`). Não comprovado: que o canal Bate-papo não recebe o EQ; a evidência é só a percepção do usuário, sem medição. Não foi encontrada documentação oficial que confirme o comportamento.
- **Medição sem microfone (23/12/2026):** João Pedro não quer medir pelo microfone do headset. O [ensaio de ouvido](../TESTING.md#ref-018-e-ref-047--balanço-e-equalizador-por-canal), junto com o da REF-018, substituiu o `medir.sh … chat` abaixo e passou em 23/12/2026: baixar as cinco bandas mudou o som no Game e não mudou no Chat. O equalizador atua só no canal Game, e o aviso já implementado está certo.
- **Diretrizes de investigação:** Medir o canal Bate-papo com o mesmo método, só com autorização de bancada: `diagnosticos/astro_eq_acustica/medir.sh DIR 3 2 chat` (branch `bench/astro-ref-013-017`), que toca o ruído rosa na saída Bate-papo e escreve e restaura o EQ do slot em uso. Relacionar o resultado com a REF-018 (balanço Game/Chat). Depois da medição, avaliar com o usuário se e como a interface comunica a limitação (por exemplo, junto do equalizador), sem textos sobre o funcionamento interno e sem prometer comportamento não medido.
- **Restrições:** O Alloy não altera automaticamente a saída de áudio do sistema nem move fluxos entre as saídas; qualquer orientação ao usuário fica a cargo da decisão de comunicação.
- **Critérios de aceite:** O efeito do EQ no canal Bate-papo foi medido e registrado em TESTING.md e no ASTRO_A50.md; a forma de comunicar a limitação foi decidida com o usuário e, se envolver interface, prototipada e aprovada antes da implementação; nenhuma mudança automática na saída de áudio do sistema.
- **Justificativa:** Evitar que o usuário edite o EQ sem ouvir diferença por estar tocando o áudio pela saída que o EQ não afeta.

### REF-053 — Ler estado e bateria do headset também no Equalizador

- **Data:** 21/12/2026
- **Status:** Concluída (21/12/2026, merge do PR #62 pelo usuário, `3e4306e`). Sem revisão DuoForge: o usuário aprovou e mesclou depois do teste físico, dispensando a revisão. Implementação (branch `fix/ref-053-telemetria-equalizador`, `9b3b642`); validação com o A50 físico aprovada pelo usuário em 21/12/2026: no Equalizador, a bateria seguiu atual e o estado acompanhou a retirada e a colocação do fone na base, às vezes na hora e às vezes com alguns segundos de atraso, dentro do intervalo de 30 s do estado. A memória dos slots não foi exercitada nessa execução (sem `ALLOY_ASTRO_EQ_READ=validation`); a exclusividade das operações de memória é coberta pelos testes do leitor. `scope()` em `src-tauri/src/platform/linux/discovery/a50_read.rs` passou a tratar o Equalizador da própria unidade (mesmo id e mesma geração USB) como `ReadScope::Home`: só estado (30 s) e bateria (45 s), sem configurações nem firmware. As operações de memória do Equalizador continuam na mesma thread e no mesmo handle, uma de cada vez, e bloqueiam as outras leituras enquanto estão ativas (`authorizes`). Teste: `the_equalizer_of_this_unit_keeps_status_and_battery_at_the_home_rhythm` (falha com o escopo antigo) e a validação completa do AGENTS.md.
- **Área:** ASTRO A50 / leitor HID (telemetria) / cabeçalho do Equalizador
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** O leitor só consultava estado e bateria com a Home ou Controles/Configurações visíveis; no Equalizador o escopo era `Hidden` e as consultas paravam. Com o cabeçalho global da REF-035/036, o Equalizador mostrava a última leitura: a bateria passava a "Último valor · HH:MM" depois de 60 s (validado pelo usuário com o A50 físico em 21/12/2026), o ícone de carga ficava o da última amostra e o texto do estado (por exemplo, "Ligado · Fora da base") não tinha marca de atualidade, mesmo com o fone colocado na base.
- **Comportamento desejado:** Pedido do usuário (21/12/2026): mostrar estado, bateria e carregamento continuamente, independentemente da tela do periférico. No Equalizador, ler estado e bateria no ritmo esparso da Home, sem disputar a fila com as leituras e gravações dos slots.
- **Critérios de aceite:**
  - No Equalizador da unidade aberta, estado e bateria continuam sendo lidos (estado a cada 30 s, bateria a cada 45 s), e a bateria não aparece como último valor com o fone ligado e acessível.
  - O Equalizador de outra unidade ou de outra geração USB não lê esta unidade.
  - Nenhuma leitura de configurações ou de firmware no Equalizador; nenhuma escrita nova.
  - Leituras e gravações da memória dos slots continuam exclusivas enquanto ativas.
- **Dependências e referências:** REF-035/036 (cabeçalho global); ASTRO_A50.md (telemetria); TESTING.md (leitura HID somente leitura).
- **Evidência:** Teste do usuário com o A50 físico e a build Dev da `main` (`e57730e`) em 21/12/2026, com `ALLOY_ASTRO_HID_READ=read-only`, perfil descartável e o acesso ao `hidraw3` (interface 06) concedido pelo `uaccess` da regra `70-alloy-engine.rules`, sem ACL manual.

### REF-089 — Instalar e atualizar o Alloy em quase todo Linux

- **Data:** 29/12/2026
- **Status:** Concluída (31/12/2026, publicação da [v0.6.0](https://github.com/JP-Out/alloy-engine/releases/tag/v0.6.0), autorizada pelo usuário e instalada no computador dele pelo comando oficial). Na Onda 9 (v0.6.0). A primeira atualização de verdade pelo aplicativo, da 0.6.0 para a [v0.6.1](https://github.com/JP-Out/alloy-engine/releases/tag/v0.6.1), foi feita pelo usuário no mesmo dia e passou.
- **Área:** Empacotamento e distribuição
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** Cada versão é instalada com `pacman -U` e o caminho do arquivo baixado da release.
- **Comportamento desejado:** Um comando instala em quase todas as distribuições, sem apt, pacman, yay ou dnf. O Alloy avisa que há versão nova e se atualiza ao reiniciar.
- **Proposta:** [Instalação na pasta do usuário](../RELEASE_POLICY.md#51-instalação-em-qualquer-distribuição) e [aviso no aplicativo](../RELEASE_POLICY.md#8-atualizações-e-recuperação).
- **Critérios de aceite:**
  - Instalar com o mesmo comando em Arch, Debian, Fedora e Ubuntu, abrir, atualizar pelo aviso e remover.
  - Pacote adulterado ou com outra assinatura não entra.
  - Versão nova que não abre dá lugar à anterior, com os ajustes de antes.
  - A senha só é pedida na instalação ou quando o acesso aos aparelhos muda.
- **Relacionadas:** REF-069, [testes](../TESTING.md#ref-089--instalar-e-atualizar-em-qualquer-linux).
- **Evidência:** o usuário recusou a primeira proposta, um repositório local do pacman, e pediu esta em 29/12/2026. Desenho do aviso aprovado por ele no mesmo dia.

### REF-090 — Menos estalo ao trocar de slot pelo Alloy

- **Data:** 29/12/2026
- **Status:** Encerrada sem mudança (30/12/2026). No teste de ouvido no A50, o usuário respondeu "igual" nas cinco rodadas. A pausa não entra na v0.6.0.
- **Área:** Equalizador do ASTRO A50
- **Categoria:** Lógica e comportamento funcional
- **Comportamento atual:** O headset estala ao trocar de slot com som tocando, pelo Alloy ou pelo próprio botão. Na REF-063, o botão estalou com som e não em silêncio.
- **Comportamento desejado:** Trocar de slot pelo Alloy com menos estalo. O botão do headset fica fora do alcance.
- **Hipótese, sem prova:** baixar o volume Game no computador durante a troca e devolvê-lo em seguida evita o estalo.
- **Diretrizes:**
  - O volume e o mudo originais voltam sempre, inclusive com falha, desconexão, fechamento do Alloy ou mudança feita pelo usuário durante a troca.
  - Respeitar o balanço (REFs 018, 071 e 088) e não tocar na saída Chat.
  - Não propor medição pelo microfone do headset, descartada pelo usuário.
- **Critérios de aceite:**
  - Comparação às cegas, de ouvido, no A50. Se não estalar menos, a mudança não entra.
  - A pausa no som é curta e aceita pelo usuário.
- **Resultado:** [teste da REF-090](../TESTING.md#ref-090--menos-estalo-ao-trocar-de-slot-pelo-alloy). O usuário achou a pausa aceitável, mas ela não trouxe ganho. A troca de slot continua como na v0.5.0. O código testado ficou só no histórico do PR #160, no commit `0071efb`.
- **Para reabrir:** só com uma hipótese nova sobre a causa do estalo, que segue sem prova.
- **Relacionadas:** REF-056 e REF-063.
- **Evidência:** limitação conhecida da v0.5.0 e resultado da REF-063.

### REF-091 — Headset desligado ou acoplado ainda bloqueia a base em alguns casos

- **Data:** 29/12/2026
- **Status:** Concluída (29/12/2026, merge do PR #159). Testada só com o A50 simulado; a trava não deve ser provocada no aparelho. Na Onda 9 (v0.6.0).
- **Área:** Comunicação com o ASTRO A50
- **Categoria:** Lógica e comportamento funcional
- **Comportamento anterior:** O PR #153 corrigiu o headset desligado durante as leituras da tela. A base ainda era bloqueada se o headset fosse posto no suporte nesse momento e ela respondesse "acoplado", ou se ele sumisse durante a leitura e a gravação dos slots e as mudanças nos ajustes.
- **Comportamento desejado:** Quando a base prova que o headset está desligado ou acoplado, uma leitura sem resposta não bloqueia o USB.
- **Diretrizes:**
  - Manter o bloqueio quando a base não responde ou a prova é ambígua.
  - Numa escrita ou gravação sem confirmação, manter o bloqueio, salvo prova de que o comando não foi enviado.
  - Não provocar a trava no A50 real.
- **Critérios de aceite:**
  - Testes que forçam o headset a sumir em cada consulta, desligado e acoplado, inclusive na leitura dos slots.
  - Testes que mostram o bloqueio mantido nos casos ambíguos e nas escritas sem confirmação.
- **Limites:** Se a base real demorar a dizer "acoplado" ou "desligado", ainda bloqueia. Base muda ou que diz "ligado", e escrita ou releitura depois dela sem resposta, continuam bloqueando de propósito.
- **Resultado:** [validação da REF-091](../TESTING.md#ref-091--headset-que-some-sem-bloquear-a-base).
- **Relacionadas:** REF-068.
- **Evidência:** limites registrados no [TESTING.md](../TESTING.md#ref-088--balanço-que-acompanha-os-botões-do-headset).

### REF-094 — Resposta inválida ao pôr o headset no suporte bloqueia a base

- **Data:** 29/12/2026
- **Status:** Concluída (29/12/2026, merge do PR #162). Testada só com o A50 simulado; a trava não deve ser provocada no aparelho. Na Onda 9 (v0.6.0).
- **Área:** Comunicação com o ASTRO A50
- **Categoria:** Lógica e comportamento funcional
- **Comportamento observado:** Na v0.5.0, com o headset no suporte, a Home mostrou "Sem resposta" e "Sem leitura", e chegou uma notificação. Os registros têm um só bloqueio, `poll_malformed`, em 29/12/2026 às 21:49:45. O usuário acha que pôs o headset no suporte perto dessa hora. Reconectar o USB resolveu.
- **Causa:** Uma consulta recebeu uma resposta que não servia, e isso bloqueia na hora. A REF-091 só trata a falta de resposta. Não se sabe qual consulta falhou nem o que a base respondeu, porque isso não era guardado. A recusa da base (status 1), que a sonda de diagnóstico já reconhece, é a hipótese mais provável.
- **Comportamento desejado:** Quando a base prova que o headset está desligado ou acoplado, uma resposta inválida a uma leitura do headset não bloqueia o USB, com as mesmas três perguntas e os mesmos limites da REF-091.
- **Critérios de aceite:**
  - O bloqueio `poll_malformed` se repete no simulado sem a correção e some com ela.
  - Escrita, releitura, base que diz "ligado" e resposta inválida da própria base continuam bloqueando.
  - Os registros guardam o comando, o status e o tamanho da resposta inválida, também quando nada foi bloqueado. De um relatório de outro tamanho ou tipo, guardam o tamanho e o primeiro byte.
  - Se a base ainda diz "ligado", as perguntas se repetem uma vez, 2 s depois, antes de bloquear.
- **Limites:** Se a base real demorar mais de 2 s a dizer "acoplado", ou se a pergunta que falhou foi o próprio estado, ainda bloqueia. O registro novo mostra qual foi o caso.
- **Resultado:** [validação da REF-094](../TESTING.md#ref-094--resposta-inválida-sem-bloquear-a-base).
- **Relacionadas:** REF-068 e REF-091.

## Prototipação e Design System (Figma)

Mudanças que requerem definição ou revisão visual no Figma antes da implementação. Após aprovação do protótipo, executar as alterações de código vinculadas à mesma referência.

### REF-002 — Padronizar os tooltips com a identidade visual do Alloy Engine

- **Data:** 11/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #73). Implementada em 21/12/2026. Revisão DuoForge aprovada em 22/12/2026 na 2/5 (`2870ec8`, com as REF-014, REF-002 e REF-015; revisão estática). A 1/5 (`c5d0cbc`) trouxe dois obrigatórios, corrigidos em `6f698c1` com testes: a dica aberta pelo foco sumia por 500 ms ao passar o ponteiro sobre o mesmo alvo, e não fechava quando o texto cortado passava a caber ao ampliar a janela. Validada pelo usuário no `npm run preview` em 22/12/2026. Os tooltips eram o atributo `title`, desenhado pelo próprio WebKitGTK. Agora uma camada única (`src/components/tooltip.tsx`) mostra a dica de todo controle com `data-tooltip`: cabeçalho, barras laterais, botões só com ícone, ajuda contextual e o motivo de "Gravar no headset" desabilitado (também no botão desabilitado). Segue as regras do protótipo; sem nenhuma animação. Escolhas da implementação: no ícone de ajuda, cuja única função é a dica, o clique mostra e o clique seguinte esconde; um texto já visível por inteiro (nome de preset, categoria das Configurações) só ganha dica quando está cortado ou oculto; ao rolar ou redimensionar, a dica acompanha o alvo. O texto que acrescenta informação continua ligado por `aria-describedby`. No Foundations, a largura virou a variável `Size/280`, ligada ao componente Tooltip. Medido no WebKitGTK (fora de tela, dados simulados) a 1440, 800 × 600 e 360 px, nos dois temas. Testes: `tests/dom/tooltip.test.mjs`. Protótipo aprovado em 18/12/2026, conforme a proposta. [Quadro REF-002](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=686-5313). Componente "Tooltip" (uma linha e várias linhas, até 280 px, Control Caption 13/18, Surface com contorno Outline High de 1 px, raio 8, recuo 8 × 12, Text Primary), na geometria da ajuda contextual do equalizador, para a ajuda e os controles só com ícone, com deslizamento a 8 px das bordas da janela. Uma linha por padrão e quebra quando necessário; aparece após 500 ms de hover e na hora com foco de teclado; some ao sair, perder o foco, clicar ou pressionar Esc; sem animação com movimento reduzido; sem `aria-describedby` quando o texto repete o nome acessível. Os cartões da Home continuam sem tooltip (REF-001). A largura de 280 px vira token do Foundations na implementação. Pronta para implementação na Onda 4.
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
- **Status:** Concluída (21/12/2026, merge do PR #66, com a REF-019). `src/features/navigation/context-menu.tsx`: um ouvinte de `contextmenu` na janela impede o menu do WebKitGTK e abre o menu do Alloy, salvo quando um controle já tratou o evento (menu do preset). Tipos: Campo editável sobre `input`, `textarea` ou `contenteditable` editáveis (as ações voltam ao campo com a seleção do momento da abertura e usam `execCommand`, que preserva o Desfazer do campo; Selecionar tudo usa `select()`); Texto selecionado quando o clique cai sobre a seleção do documento (ou pela tecla Menu); Geral no restante, com o mesmo `back` da seta e do Esc (`app.tsx`) e `location.reload()`, que passa pela memória da REF-011. Posição, teclado e fechamento conforme o quadro; novo token `--alloy-text-disabled` (Text Disabled do Figma). Para o Colar funcionar, a janela principal liga `javascript-can-access-clipboard` do WebKitGTK (`platform/linux.rs`, dependência direta `webkit2gtk` 3.1, a mesma do wry). Testes: `tests/dom/context-menu.test.mjs` (posição, tipos, imagens, precedência, seleção restaurada, teclado, clique fora e o Voltar no App), cada um falhando com a mutação correspondente; WebKitGTK offscreen com IPC simulado nos dois temas, em inglês e a 360 px: medidas iguais às do protótipo. DESIGN_SYSTEM.md e ARCHITECTURE.md atualizados. Ajustes do primeiro teste no app real (21/12/2026): o menu abria com o primeiro item focado (contorno de foco, sobretudo na Home) e o foco no menu escondia a seleção de texto até ele fechar; agora o menu nunca recebe o foco (itens com `tabIndex=-1`, `mousedown` cancelado, teclado lido na captura da janela), e o destaque do hover também é o das setas, que já abre no primeiro item pela tecla Menu. Prioridade alta: num `<dialog>` modal o menu ficava atrás da camada superior e inerte; agora é renderizado dentro do diálogo aberto, como as listas do `Select`, e o Esc fecha só o menu. Validação dos ajustes no app real aprovada pelo usuário em 21/12/2026. Revisão DuoForge 1/5 (`d00d0d4`): um obrigatório corrigido — uma imagem dentro de uma seleção de texto abria só Copiar; o alvo de imagem (`img`, `picture`) agora força o menu Geral. Não impeditivo também corrigido: o ponteiro sobre um item desabilitado mantinha o destaque anterior, que o Enter executaria; os itens desabilitados não recebem o ponteiro (`pointer-events: none`) e o menu limpa o destaque. Revisão DuoForge aprovada na 2/5 (`d1114b8`, 21/12/2026), sem regressões (revisão estática). Histórico: protótipo aprovado com ajustes em 18/12/2026. Achado da revisão de 18/12/2026 corrigido em 21/12/2026: o componente `EQ · Menu contextual de preset` (página 02, `241:4075`) passou a usar instâncias de `Menu · Ação` (Excluir na variante Destrutiva), com recuo de 5 px, raio de 8 px, itens de 36 px sem intervalo, ícones de 16 px, texto 16/24 e largura pelo conteúdo com mínimo de 174 px, como o `.eq-menu`; saíram os retângulos de realce e o divisor, que o menu implementado não tem. As 10 instâncias herdam a mudança. Diferença restante: o `.eq-menu` tem sombra e o arquivo não tem estilo de efeito para ela. [Quadro REF-009](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=681-3690). Componente "Menu de contexto" com os tipos Geral (Voltar, Recarregar), Geral sem retorno (Voltar desabilitado), Texto selecionado (Copiar) e Campo editável (Recortar, Copiar, Colar, Selecionar tudo), nos dois temas. Decisões: o menu do Alloy substitui o do WebKitGTK também nos campos editáveis, preservando a edição de texto (Recortar e Copiar desabilitados sem seleção; Desfazer e Refazer continuam no teclado). A largura deixa de ser fixa (230 px) e acompanha o item mais longo (recuos, ícone, intervalo e texto), sem outro valor fixo; só a área da janela a limita (8 px de margem), e nesse caso o rótulo quebra linha dentro do menu. O menu segue o menu de presets já implementado (`.eq-menu`: texto 16/24, ícone de 16 px, item de 36 px, recuo 10, intervalo 10, raio 5; menu com recuo 5 e raio 8), pelo novo item `Menu · Ação`, com os estados normal, hover, pressionado, foco e desabilitado. Posição junto ao cursor e dentro da janela, teclado e precedência mantidos. Pronta para implementação na Onda 4, com a REF-019.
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
- **Decisão posterior (18/12/2026):** o usuário aprovou um menu próprio também para os campos editáveis e pediu largura ajustada ao conteúdo. Critérios acrescentados: menus curtos não apresentam grandes áreas vazias; menus com opções longas ou traduções se ajustam sem truncamento indevido; nos campos editáveis, a edição de texto continua funcionando como esperado.
- **Critérios de aceite da prototipação:** O componente possui variantes clara e escura, estados visuais coerentes com o restante da interface e especificação de posicionamento e interação básica. As duas variantes apresentam as ações especificadas, cada uma acompanhada de um ícone Lucide consistente com o sistema, e o design é aprovado antes de qualquer implementação. Na implementação posterior, validar o retorno equivalente à seta, o recarregamento e a cópia exclusiva do texto selecionado.
- **Limites:** Registrar a prototipação e as ações acordadas para implementação posterior. Não definir outras ações ou contextos sem aprovação. A correção funcional do recarregamento é tratada separadamente na REF-011; o comportamento de Voltar sem histórico deve ser validado durante o refinamento. Não alterar código ou Figma no momento do registro.
- **Justificativa:** Evitar a aparência de um componente externo ao Alloy Engine e estabelecer um padrão visual reutilizável para menus de contexto atuais e futuros.
- **Evidência:** Observação direta durante o uso; origem técnica não verificada.

### REF-013 — Reorganizar as ações dos slots de memória do headset em um menu de contexto

- **Data:** 12/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #77). Implementada em 22/12/2026, com os nove passos do [roteiro](../TESTING.md#ref-013017--slots-e-memória-do-a50) executados no A50. Pendência registrada: a sobrevivência de uma edição não gravada ao ciclo de energia não foi validada. Em 22/12/2026, o usuário aprovou manter “Aplicar ao slot NN” no menu dos presets quando há um slot selecionado. Essa ação adicional não constava do protótipo e sua execução no A50 não fez parte dos nove passos e continua sem teste. Protótipo aprovado em 18/12/2026, depois da revisão com a bancada física e dos estados visuais; o botão de gravação passou a "Gravar slot NN". Pronta para implementação na Onda 4, com a REF-017. [Quadro REF-013/017](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=685-5090). Botão de opções (…) sempre visível nos três slots, com alvo de 36 px e ícone de 16 px; o mesmo menu abre pelo botão direito no cartão; abrir o menu não seleciona nem ativa o slot. O menu segue o de presets implementado (`.eq-menu`) e tem só Ativar slot (Lucide `circle-check`) e Renomear slot (`pencil`); no slot em uso, Ativar fica desabilitado, sem texto explicativo. Saem a barra Slot de destino, Aplicar bandas temporariamente (e o ícone `timer` previsto) e Renomear slot temporariamente. Renomear guarda o nome no Alloy, sem estado temporário e sem escrever no headset. "Gravar slot NN" grava o slot selecionado, inclusive o slot em uso, sem escolher destino (o rótulo nomeia o slot selecionado e o botão fica desabilitado sem alterações nele; antes "Gravar no headset"): sem outros ajustes pendentes, grava direto, sem diálogo; com outros ajustes pendentes, um diálogo os lista antes de gravar (ver a decisão após a bancada). Sem caixa de ciência e sem lista de riscos.
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Prototipação e Design System
- **Decisão posterior (18/12/2026):** botão de opções sempre visível; menu igual ao de presets implementado, com Ativar slot e Renomear slot; Renomear persiste no Alloy. A ação temporária sai junto com a REF-017. O destino explícito previsto nesta decisão foi substituído pela decisão após a bancada, abaixo.
- **Investigação (18/12/2026) — alcance da gravação:** comprovado: o `SAVE_VALUES` (`0x61`) não tem payload nem seletor de slot e grava a configuração ativa inteira do headset (Gate 6A, com as referências eh-fifty e astro-a50-linux). O Alloy só o envia depois de duas leituras completas e concordantes em que, entre os seis bancos do EQ e os dez pares nativos que lê, apenas o destino difere do gravado; recusa sem enviar se outro slot ou par nativo tiver alteração pendente, se o destino estiver em uso ou se a revisão mudou (ASTRO_A50.md e `check_save`). No Gate 6B.2, cada gravação mudou só a banda escolhida nos campos observados, também após o ciclo de energia. Não comprovado: o efeito em campos sem leitura (Dolby, desligamento automático, brilho e outros) caso tenham sido alterados fora do Alloy. Decisão: sai a confirmação "Entendo que a gravação afeta toda a configuração ativa do headset", porque nos campos legíveis o efeito se limita ao destino e a proteção real é a recusa automática; o diálogo mantém o destino e uma linha objetiva: "Ajustes feitos no headset fora do Alloy também podem ficar gravados." Gravar passa a aplicar as bandas do editor ao destino (escrita volátil já validada) e chamar o `SAVE_VALUES` numa única ação explícita, com as mesmas verificações e o envio único. Próximo passo, só se for preciso eliminar o risco residual e com autorização de bancada: enumerar na unidade os campos sem leitura que o `0x61` persiste.
- **Bancada física (18/12/2026, autorizada pelo usuário):** A50 Gen 4 com base `40372.43` e fone `39964.43`, slot 03 em uso, executor `authorized_astro_ref_013_017` (branch `bench/astro-ref-013-017`); registros privados fora do Git. Medido: (1) o `SAVE_VALUES` grava o slot em uso: +1 dB na banda 3 do slot 03 foi gravado e se manteve após o ciclo de energia; (2) o comando é global também na prática: o sidetone (ativo 100%, gravado 0%) e os alertas (ativo 30%, gravado 35%), que estavam pendentes, foram gravados no mesmo envio e persistiram após o ciclo, sem mudança em nenhum outro campo legível. Um segundo `SAVE_VALUES` e um segundo ciclo devolveram os bancos gravados ao backup. Consequências: a recusa do slot em uso como destino não tem base física; quando houver ajuste pendente fora do EQ, ele também será gravado, e isso precisa de aviso objetivo. Campos sem leitura (Dolby, brilho, desligamento automático) continuam sem medição.
- **Decisão após a bancada (18/12/2026):** o destino deixa de ser escolhido: o botão "Gravar slot NN" grava o slot selecionado, inclusive o slot em uso. Como o `SAVE_VALUES` é global, o Alloy deixa de recusar a gravação quando há outros ajustes pendentes e passa a informá-los: sem outros ajustes pendentes, grava direto, sem confirmação; com outros ajustes pendentes, um diálogo ("Gravar no headset") diz que o headset grava todos os ajustes pendentes de uma vez e lista os que o Alloy identifica, com valor atual e valor gravado, entre os pares nativos que lê (sidetone, alertas, noise gate, EQ do microfone, balanço padrão e os níveis de microfone, bate-papo, jogo, aux e ganho do microfone); depois, numa linha, os outros slots com "Não gravado" ("As alterações não gravadas do slot 01 também podem ser gravadas."), sem tratar isso como comprovado, porque a bancada não mediu o efeito do `SAVE_VALUES` sobre outro slot com alterações pendentes. Ações: Cancelar, com o foco inicial (Esc fecha sem gravar), e "Gravar tudo", que diz o que o headset fará (revisão visual de 18/12/2026; antes "Gravar no slot NN"). Sai a linha genérica "Ajustes feitos no headset fora do Alloy também podem ficar gravados.". Os campos que o Alloy não lê (Dolby, brilho, desligamento automático e outros) ficam documentados aqui, no ASTRO_A50.md e no DEVICE_CAPABILITIES.md, e não aparecem no diálogo: se tiverem sido alterados fora do Alloy, também podem ser gravados, e isso não é verificável pelo Alloy. A gravação continua exigindo identidade inequívoca, firmware validado, leituras concordantes, um único envio e confirmação por releitura. Na implementação, e só nela, mudam as travas `volatile_intent` (recusa escrever no slot em uso) e `check_save` (recusa o slot em uso e pares pendentes), e o ASTRO_A50.md e o DEVICE_CAPABILITIES.md são atualizados no mesmo PR, com a referência à bancada (TESTING.md, branch `bench/astro-ref-013-017`).
- **Comportamento atual:** Os botões `Ativar slot`, `Aplicar bandas temporariamente` e `Renomear slot temporariamente` ficam em uma barra abaixo dos três cartões de memória física, ao lado do seletor `Slot de destino`. Essa organização ocupa espaço adicional e separa as ações dos slots aos quais se referem.
- **Comportamento desejado (consolidado com as decisões de 18/12/2026):** Cada cartão de memória tem um acionador de três pontos sempre visível, com o menu também pelo botão direito, contendo só `Ativar slot` e `Renomear slot`. A barra de ações, o seletor `Slot de destino` e as ações temporárias saem. "Gravar slot NN" grava o slot selecionado, inclusive o slot em uso. O pedido original, de mover as três ações existentes para o menu, foi substituído.
- **Diretrizes visuais:** Utilizar como referência visual e de interação prioritária o menu de contexto dos presets de fábrica já prototipado e presente no equalizador (acionador de três pontos, menu ancorado ao botão, ícones à esquerda dos rótulos, bordas e estados de foco). Reutilizar o componente existente se compatível; não depender da criação do menu geral da REF-009 nem exigir que ambos sejam idênticos. Avaliar compartilhamento de estilos apenas quando preservar o padrão existente. Manter ícones Lucide, variantes clara e escura, estados normal, hover, foco e desabilitado, posicionamento sem cortes e acesso por teclado.
- **Diretrizes funcionais (consolidadas com as decisões de 18/12/2026):** A ação do menu opera sobre o slot do próprio cartão, com identificação inequívoca. Diferenciar o slot selecionado (que é o destino da gravação) do slot em uso. No slot em uso, `Ativar slot` fica desabilitado, sem texto explicativo. Abrir ou fechar o menu não altera o hardware. A gravação segue a decisão após a bancada, com as salvaguardas mantidas ali. `Ler memória` (REF-012) não faz parte desta mudança.
- **Fluxo:** (1) Prototipar a organização no Figma — feito; (2) obter aprovação visual — feito em 18/12/2026; (3) implementar a reorganização, com a REF-017; (4) validar a correspondência entre ações, slots e estados físicos.
- **Critérios de aceite:**
  - Cada um dos três cartões possui um acionador de três pontos sempre visível e um menu de contexto com `Ativar slot` e `Renomear slot`, respeitando a disponibilidade real de cada ação (critério revisto em 18/12/2026).
  - A barra inferior deixa de conter esses três botões, sem perda de informação ou de funcionalidades necessárias.
  - Nenhuma ação é aplicada ao slot errado; seleção visual e slot em uso continuam distinguíveis.
  - O menu segue o padrão visual e de interação do menu de contexto dos presets de fábrica, nos dois temas; a REF-009 não é uma dependência obrigatória.
  - Abrir o menu não seleciona nem ativa o slot; Renomear guarda o nome no Alloy, sem estado temporário (critério revisto em 18/12/2026).
  - "Gravar slot NN" grava o slot selecionado, inclusive o slot em uso, sem seletor de destino; sem outros ajustes pendentes, grava sem diálogo; com outros ajustes pendentes, o diálogo lista os que o Alloy identifica, com os outros slots não gravados apresentados como possibilidade, sem confirmação redundante nem ações ou etapas temporárias (critério revisto em 18/12/2026, após a bancada física).
  - "Gravar slot NN" fica desabilitado quando o slot selecionado não tem alterações; no diálogo, a ação confirmadora é "Gravar tudo", o foco inicial fica em Cancelar e Esc fecha sem gravar; durante a gravação, o botão mostra "Gravando…" e o editor e os menus dos slots ficam bloqueados até a releitura (critério acrescentado em 18/12/2026, revisão visual).
- **Justificativa:** Reduzir a poluição visual e aproximar as ações do respectivo slot de memória.
- **Evidência:** Captura `image(20261212-032201).webp`, mostrando os três cartões de memória e a barra de ações inferior. Captura complementar `image(20261212-032402).webp`: menu existente dos presets de fábrica, acionado pelos três pontos, com as ações Duplicar e Exportar; esta é a referência visual prioritária, não uma indicação de que essas ações devam ser copiadas para os slots. A necessidade de manter ou adaptar o seletor de destino deve ser avaliada no refinamento.

### REF-015 — Redesenhar o controle de ativação da medição do microfone

- **Data:** 12/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #74). Implementada em 21/12/2026. Revisão DuoForge aprovada em 22/12/2026 na 2/5 (`2870ec8`, com as REF-014, REF-002 e REF-015; revisão estática), sem achados nesta referência. Validada pelo usuário no `npm run preview` em 22/12/2026. O botão de texto deu lugar ao interruptor "Nível de entrada" (nome acessível "Medir nível de entrada"), o mesmo componente das Configurações, com os quatro estados do quadro e a legenda abaixo da escala. As regras da medição não mudaram: nada liga sozinho. Diferença em relação ao quadro: a legenda do estado ligado é "O medidor está usando o microfone.", texto padronizado depois pela REF-055. Conferido no WebKitGTK (fora de tela, dados simulados) nos dois temas, a 1440 e 360 px. Pendência registrada: conferir com o microfone real do A50. Testes: `tests/dom/meter-switch.test.mjs`. Protótipo aprovado em 18/12/2026, como está. [Quadro REF-015](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=687-7275). O botão Ativar medição vira o interruptor "Nível de entrada" no próprio medidor, com os estados Desligado, Ligado ("Microfone em uso pelo medidor"), Ligado aguardando o microfone ("Aguardando o microfone…", podendo desligar) e Indisponível. Sem botão de ícone `activity` e sem outros controles. Pronta para implementação na Onda 4.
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
- **Status:** Concluída (22/12/2026, merge do PR #77). Implementada em 22/12/2026, com os nove passos do [roteiro](../TESTING.md#ref-013017--slots-e-memória-do-a50) executados no A50. Pendência registrada: a sobrevivência de uma edição não gravada ao ciclo de energia não foi validada. Protótipo aprovado em 18/12/2026, depois da revisão com a bancada física e dos estados visuais. Pronta para implementação na Onda 4, com a REF-013. Prototipada com a REF-013 no [mesmo quadro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=685-5090): a memória mostra o que o headset tem em cada slot. Selecionar um slot leva o conteúdo dele ao editor, sem ativá-lo; editar as bandas escreve no headset sem gravar: no slot em uso, o som muda na hora; fora de uso, as alterações soam quando o slot for ativado, pelo Alloy ou pelo botão do headset. O cartão do slot mostra o ponto laranja e "Não gravado" até "Gravar slot NN" (confirmada a releitura, a indicação some) ou Restaurar (que devolve ao headset os valores gravados); os seis estados estão na decisão visual abaixo. Ativar slot coloca o slot em uso com as alterações não gravadas; Renomear guarda o nome no Alloy. Contorno azul de 2 px = slot selecionado no Alloy; fone e "Em uso" = slot em uso no headset. Saem o seletor Inspecionar, o Atual | Gravado, a etiqueta Alteração temporária, o Rascunho local, as mensagens de sincronização e a matriz de sete estados, trocada por quatro (selecionar, editar, gravar e ativar). Sem ação temporária e sem prévia separada. Leitura indisponível e recusas de gravação usam as mensagens de erro existentes, junto da ação.
- **Área:** ASTRO A50 / Equalizador / Memória do headset
- **Categoria:** Prototipação e Design System
- **Decisão posterior (18/12/2026):** o usuário considerou a proposta de 17/12/2026 complexa demais e pediu o fluxo selecionar, editar, gravar, ativar e renomear, sem alternância Atual | Gravado, sem configuração temporária como segunda memória e com uma só indicação discreta de alterações não gravadas.
- **Investigação (18/12/2026) — prévia sonora sem gravar (superada pela bancada e pela decisão abaixo; mantida como histórico):** comprovado: a escrita volátil das bandas (ganho, frequência e Q12) e a ativação de slot funcionam e foram restauradas por releitura (Gates 3 e 4), sempre com o slot escrito fora de uso; a interface só aplica bandas a um slot fora de uso e o `check_save` recusa o slot em uso como destino. Como o headset toca o slot em uso, ouvir uma edição exigiria escrever no slot em uso, o que nunca foi ensaiado nem liberado, ou ativar o slot editado, o que o colocaria em uso e impediria gravá-lo e continuar a aplicar as edições. Não comprovado: escrita volátil no slot em uso, sua audibilidade e a volta ao valor gravado sem novo `SAVE_VALUES`. Decisão: sem prévia sonora e sem ação temporária; o fluxo fica selecionar, editar e gravar, e o slot em uso só recebe gravação depois de ativar outro. Próximo passo, só com autorização de bancada (DEVICE_CAPABILITIES.md e TESTING.md): ensaio de escrita volátil no slot em uso, com releitura e restauração; se aprovado, poderia liberar prévia em tempo real e gravação no slot em uso, com novo protótipo.
- **Bancada física (18/12/2026, autorizada pelo usuário):** mesma unidade e executor da REF-013. Medido: (1) a escrita volátil de ganhos no slot em uso é aceita, confirmada por releitura, não altera o banco gravado e é reversível; (2) ela muda o som na hora: a medição acústica pelo microfone do headset, com ruído rosa, deu −10,9 dB (−8 a −18 dB entre 125 Hz e 2 kHz) com todas as bandas do slot 03 em −7 dB, sem reativar, e voltou a −0,4 dB quando os valores originais foram escritos; o controle positivo (ativar o slot 02) mudou o espectro como esperado; (3) ativar um slot preserva as edições não gravadas do banco ativo, também ao voltar ao slot de origem, e o slot editado continua soando editado ao ser reativado (−10,5 dB). Um corte de 6 dB só no _low shelf_ de 95 Hz não foi percebido de ouvido. Consequência: a prévia sonora sem gravar é viável editando o slot em uso, sem ação temporária separada. Não medido: se edições do EQ não gravadas sobrevivem a um ciclo de energia; os ajustes nativos pendentes voltaram ao valor gravado.
- **Decisão após a bancada (18/12/2026):** o EQ é editado em tempo real no slot em uso, sem ação temporária nem etapa intermediária; as alterações não gravadas ficam no banco ativo do headset, são preservadas ao trocar de slot (pelo Alloy ou pelo botão do headset) e passam a soar quando o slot é ativado. "Não gravado" indica que o banco ativo do slot difere do gravado, conforme a releitura, e não um rascunho do Alloy; por isso também aparece para alterações feitas fora do Alloy e some se o headset as descartar (por exemplo, num ciclo de energia, ainda não medido para o EQ). Ao arrastar um controle, a implementação limita a taxa de escrita e faz uma escrita final ao soltar; a latência percebida não foi medida. A gravação segue a decisão da REF-013. O EQ só atua no canal Jogo (REF-047), sem mudança neste fluxo.
- **Decisão visual (18/12/2026, estados da memória):** com base na Foundations (página 01), o protótipo ganhou o componente `EQ · Slot da memória` (variantes de seleção e propriedades Em uso, Não gravado e Gravado) e a matriz "Estados da memória" com seis estados nos dois temas: selecionado, em uso, não gravado, gravando, gravado e falha na gravação. Cada sinal tem forma, texto e cor próprios:
  - **Selecionado:** contorno `Primary` de 2 px e número do slot em azul, a mesma cor de seleção do resto do Alloy.
  - **Em uso:** ícone Lucide `headphones` de 14 px e "Em uso" em `Text Secondary`. Sai o ponto azul, que usava o token de foco e se confundia com a seleção.
  - **Não gravado:** ponto de 8 px em `Tertiary` (#FF5E01, laranja, nos dois temas) e "Não gravado" em `Text Primary`, no cartão de qualquer slot com alterações, selecionado ou não. No Figma, o ponto usa o alias `Feedback / Pendente` na coleção Alloy / Controles, que aponta para `Tertiary`, como o `Feedback / Destructive` aponta para `Error`; não há cor nova.
  - **Gravando:** o botão mostra Lucide `loader-circle` e "Gravando…"; o cartão mantém "Não gravado" até a releitura confirmar.
  - **Gravado:** confirmada a releitura, "Não gravado" dá lugar a Lucide `check` e "Gravado" em `Text Secondary` por alguns segundos, e depois o cartão fica sem indicação; cada slot perde a indicação só quando a releitura confirma aquele slot.
  - **Falha na gravação:** a mensagem "A gravação não foi confirmada. As alterações do slot NN continuam sem gravar." com Lucide `circle-alert` em `Feedback / Destructive` e texto em `Text Primary`, acima dos slots; o cartão continua com "Não gravado" e "Gravar slot NN" fica disponível para tentar de novo. A cor de erro só aparece aqui.
  - **Avaliação do `Tertiary`:** a Foundations não atribui uma finalidade ao `Tertiary` e o código ainda não o usa; o laranja não é erro (`Error` é vermelho) nem seleção (`Primary` é azul), por isso serve para "alteração pendente". Ele fica no indicador, e não na borda: a borda já significa seleção, e um slot selecionado e não gravado precisaria de duas bordas. O texto não usa laranja: sobre a superfície clara o contraste é 3,06:1, abaixo dos 4,5:1 exigidos para texto, embora atenda aos 3:1 de indicador; no tema escuro é 5,19:1. O ponto fica sobre a superfície, sem o tom de seleção, porque sobre ele o contraste cairia para 2,65:1 no tema claro.
  - **Implementação:** o CSS ganha o token do `Tertiary` da Foundations (hoje inexistente em `alloy.css`), sem nova cor. Estados com `aria-live` discreto para "Gravando…", "Gravado" e a falha; a lista de estados do cartão entra no nome acessível do slot.
  - **Observação fora do escopo:** o `Error` da Foundations no tema claro (#FF4564) tem 3,34:1 sobre o branco, enquanto o CSS usa #B3263E (6,43:1); por isso o texto da falha fica em `Text Primary`. Alinhar os dois valores é assunto de outra referência.
- **Conflito com a especificação:** ASTRO_A50.md descreve Inspecionar slot com revisões ativa e gravada, Aplicar bandas temporariamente, Renomear slot temporariamente (nome escrito no headset) e a confirmação de Gravar no headset com aceite dos riscos residuais; o ASTRO_A50.md e o DEVICE_CAPABILITIES.md, e as travas `volatile_intent` e `check_save`, também proíbem escrever e gravar no slot em uso e gravar com pares nativos pendentes. Essas passagens e travas mudam junto com a implementação, depois da validação visual, com a evidência da bancada de 18/12/2026.
- **Comportamento atual:** A seção Memória do headset apresenta um seletor `Inspecionar` com as opções `Gravado` e `Ativo`. A diferença entre as opções e o efeito da seleção sobre os dados exibidos não são claros para o usuário.
- **Investigação prévia (concluída em 18/12/2026):** `Ativo` é o banco em vigor no headset e `Gravado` é o banco persistente; a escolha manual entre os dois não é necessária (ver a bancada e as decisões acima).
- **Comportamento desejado (consolidado com as decisões de 18/12/2026):** A memória mostra o que o headset tem em cada slot, sem o seletor `Inspecionar`. O fluxo é selecionar, editar em tempo real, gravar e ativar, com "Não gravado" como único indicador de alterações pendentes, conforme as decisões acima.
- **Diretrizes visuais e funcionais (consolidadas com as decisões de 18/12/2026):** Seguir o protótipo aprovado, nos temas claro e escuro, com a REF-013 e considerando o carregamento automático das memórias (REF-012). Selecionar um slot não o ativa nem grava. Editar as bandas escreve no banco ativo do headset, sem gravar; a gravação persistente só ocorre em "Gravar slot NN". Preservar as salvaguardas de leitura e escrita.
- **Fluxo:** (1) Confirmar a semântica e a necessidade do seletor — feito; (2) prototipar a simplificação — feito; (3) obter aprovação visual e funcional — feito em 18/12/2026; (4) implementar e testar, com a REF-013.
- **Critérios de aceite (revistos em 18/12/2026, após a bancada física):** O usuário consulta, modifica e grava a memória sem conhecer a arquitetura interna do dispositivo, num fluxo claramente mais simples que o protótipo de 17/12/2026. Não há seletor Atual | Gravado nem configuração temporária tratada como segunda memória, nem ações temporárias ou etapas intermediárias. Editar o slot em uso muda o som na hora; alterações não gravadas são preservadas ao trocar de slot e soam quando o slot é ativado; "Não gravado" é o único indicador de alterações pendentes, reflete o que o headset tem e some só depois da gravação confirmada por releitura; nada aparece como salvo antes da confirmação; alterações não gravadas não são descartadas em silêncio. Selecionado, em uso, não gravado, gravando, gravado e falha na gravação se distinguem por forma e texto, além da cor, inclusive quando aparecem juntos no mesmo cartão (selecionado, em uso e não gravado); "Não gravado" usa o `Tertiary`, não a cor de erro, e some só depois da releitura que confirma aquele slot; a cor de erro aparece só na falha real; os indicadores e os textos atendem ao contraste mínimo nos dois temas (critério revisto em 18/12/2026, revisão visual). A solução é consistente nos dois temas e preserva as restrições de segurança (identidade, firmware validado, releitura e envio único).
- **Justificativa:** Reduzir a complexidade da interface do equalizador e evitar confusão entre os estados de memória.
- **Evidência:** Capturas `image(20261212-033236).webp` e `image(20261212-033243).webp`, mostrando as opções Gravado e Ativo do seletor Inspecionar. O significado técnico das opções foi confirmado depois, na investigação e na bancada de 18/12/2026.

### REF-026 — Prototipar e ligar as notificações do sistema às configurações de Notificações

- **Data:** 13/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #76). Implementada em 22/12/2026. [Entrega de exemplos com a janela oculta](../TESTING.md#ref-026--notificações-com-a-janela-oculta) confirmada no Arch/Hyprland. Intervalos de 30 s para estado e 45 s para bateria aprovados pelo usuário. Pendência registrada: os gatilhos físicos (bateria baixa, conexão, desconexão e erro de comunicação no aparelho) não foram testados. Emissão, regras e limites em [APP_SETTINGS.md](../APP_SETTINGS.md#emissão-das-notificações-ref-026). Protótipo aprovado com ajustes em 18/12/2026. [Quadro REF-026](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=688-7397). Integração pelo serviço de notificações da sessão (`org.freedesktop.Notifications` por D-Bus, ou biblioteca do projeto que use esse padrão): o Alloy fornece aplicativo, ícone, título, mensagem, urgência e categoria, e o gerenciador (SwayNC, Dunst, Mako, GNOME, KDE Plasma ou outro) define aparência, posição e tamanho; os cartões do Figma são exemplos de conteúdo, em PT e EN, não especificação da aparência. Decisões: urgência crítica para bateria baixa e erro de comunicação e baixa para conexão e desconexão; sem o botão "Abrir Alloy Engine". Quando o serviço anuncia ações (`GetCapabilities`), clicar na notificação abre o Alloy ou traz a janela existente à frente; sem esse suporte, a notificação só informa. Em vários serviços, notificações críticas não expiram sozinhas (especificação freedesktop). Sem layout por gerenciador e sem alertas repetidos sem mudança relevante de estado.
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
  - A integração usa o serviço de notificações da sessão; aparência e interações ficam com o gerenciador, conforme as capacidades anunciadas, e a falta da ação padrão não prejudica o aplicativo (critério acrescentado em 18/12/2026).
- **Justificativa:** Avisar o usuário sobre eventos importantes do periférico mesmo quando ele não está olhando o aplicativo, e dar a cada preferência de Notificações um efeito real e verificável.
- **Evidência:** Observação direta durante o uso e leitura da documentação do projeto (APP_SETTINGS.md, DEVICE_CAPABILITIES.md, ASTRO_A50.md), que descreve as regras e registra a emissão como pendente de integração. Sem captura.

### REF-035 — Unificar o cabeçalho da iluminação do teclado com o dos controles do headset

- **Data:** 13/12/2026
- **Status:** Concluída (21/12/2026, merge do PR #59 pelo usuário, `5c2a8a7`), junto com a REF-036. Revisão DuoForge 1/5 em `26d67cf` sem obrigatórias, com um opcional (cobrir a bateria vencida no teste) e um não impeditivo (frase anterior à implementação no status), ambos aplicados em `82a9d7b`; revisão 2/5 aprovada em `82a9d7b`, e o não impeditivo restante (comentário do auxiliar do teste) foi corrigido em `c0ff955`. As duas revisões foram estáticas, com contexto complementar parcial. Teste do usuário em 20/12/2026 na prévia nativa (WebKitGTK, dispositivos simulados): Controles sem diferença de pixels, Equalizador e Iluminação conforme o protótipo, renomeação, temas e inglês aprovados. Pendências de validação: a passagem da bateria para "Último valor" depois de 60 s no Equalizador só pode ser vista com o headset físico, porque a demonstração não faz a amostra vencer (o backend republica a amostra vencida em `a50_read.rs`; o texto está coberto pelo teste DOM); a sobreposição das bandas do Equalizador a 360 px, vista no mesmo teste, já existia na `main` e foi registrada na REF-052. Implementação (20/12/2026, branch `fix/ref-035-036-cabecalho-global`): Novo componente `DeviceHeader` (`src/features/navigation/device-header.tsx`), independente de categoria: `<header class="device-header">` com o h1 da visão (View Title 28/36, peso 600) e, quando a tela os tiver, os indicadores à direita (`.device-header-status`, itens de 13/18 px, texto `muted` e ícone em `--alloy-battery`); as regras saíram de `.astro-heading` (astro.css) e de `.eq-heading` (equalizer.css) para o `alloy.css`, com os mesmos valores. Usam o componente: Controles (estado do headset e bateria, como antes), Equalizador (REF-036), Iluminação (ícone USB e "Teclado conectado"; "Desconectado" ou "Conexão desconhecida" com o ícone `unplug` da Home) e a tela genérica das visões ainda não implementadas, que deixou de mostrar o nome do periférico abaixo do título (pendência da REF-034). As Configurações seguem com o topo padrão da REF-046, sem indicadores, porque os cartões de Identificação e Bateria já os mostram. O nome continua só sobre a prévia do teclado. Limitação registrada: no Equalizador o backend não lê o headset (escopo de telemetria `Hidden` para `AstroActivity::Equalizer`); o cabeçalho só acompanha a leitura publicada por `watch_astro` (sem escrita e sem leitura nova), e a bateria passa a "Último valor · HH:MM" depois de 60 s. Ler estado e bateria durante o Equalizador mudaria o comportamento físico e exige autorização e bancada próprias; não foi feito nesta referência e passou à REF-053. Testes: `tests/dom/device-header.test.mjs` (estrutura e indicadores nas três visões, só `watch_astro`/`unwatch_astro` no Equalizador, regra global e tela genérica sem nome; cada teste falhou com a mutação correspondente) e ajustes em `device-title.test.mjs` e `astro-heading.test.mjs`; validação completa do AGENTS.md (220 testes de frontend, Rust, lint, typecheck e formatação). WebKitGTK offscreen com IPC simulado, nos dois temas a 1024 e 560 px e em inglês a 720 px: título em posição e tamanho idênticos nas três visões, indicadores centralizados com o título, sem nome no cabeçalho e sem rolagem horizontal. Protótipo: aprovado com ajustes em 18/12/2026. [Quadro REF-035/036](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=678-24576), página "06 — Onda 2 · Protótipos", índice em [https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=692-33050](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=692-33050). O `DeviceHeader` de Controles (título 28/36 à esquerda; estado de conexão e bateria à direita) passa ao Equalizador e à Iluminação, sem nome do periférico acima ou abaixo do título (REF-034); o nome continua centralizado sobre a prévia do teclado. Decisão: estado e bateria aparecem no cabeçalho das telas internas do periférico quando aplicáveis, sem repetir o que a própria tela já mostra (por exemplo, os cartões de Identificação e Bateria das Configurações do dispositivo). A regra vale só para conexão e bateria: indicadores dos cartões da Home não são replicados, e novos indicadores de futuros periféricos são avaliados um a um. O mestre `DeviceHeader` passou de Heading 1 (24/32) para View Title (28/36) em 18/12/2026.
- **Área:** Periféricos / Cabeçalho das visões (Iluminação do teclado e Controles do headset); componente de cabeçalho compartilhado
- **Categoria:** Prototipação e Design System
- **Decisão posterior (17/12/2026):** pela decisão da REF-034, nenhuma visão mostra o nome do periférico acima ou abaixo do título. O nome pequeno e azul acima do título, descrito abaixo, não será feito; o nome de exibição continua centralizado sobre a prévia do teclado. Os critérios de aceite foram ajustados a essa decisão.
- **Comportamento atual:** Os cabeçalhos dos periféricos são diferentes. No headset, em Controles, o nome do dispositivo aparece em cima, em azul e pequeno, acima do título da visão. No teclado, em Iluminação, o título da visão aparece no topo e o nome do dispositivo aparece centralizado, grande, acima da prévia do teclado, o que destoa do padrão do headset. Isso ocorre tanto no design (Figma) quanto na implementação. Leitura inicial do código: o nome exibido no teclado é uma constante escrita na página de iluminação (nome do produto), e a especificação de interface (DEVICE_UI_SPEC.md) prevê explicitamente centralizar o nome do dispositivo acima da prévia do teclado e mostrar apenas layout e formato abaixo; portanto esta mudança contradiz a especificação.
- **Comportamento desejado:** Globalizar o cabeçalho e deixá-lo igual em todos os periféricos: o nome do dispositivo aparece em cima, pequeno e em azul, como no headset, acima do título da visão (por exemplo, "Iluminação"). O nome é o nome de exibição do teclado (o nome do dispositivo, que pode ser editado), e não um texto fixo de modelo ou de marca. Remover o nome grande e centralizado de cima da prévia do teclado, mantendo a prévia e a indicação de layout e formato abaixo dela.
- **Fluxo:** (1) Atualizar o Figma: definir o cabeçalho global compartilhado (nome do dispositivo pequeno e azul em cima, título da visão abaixo) e aplicá-lo à Iluminação do teclado, retirando o nome centralizado da prévia; (2) aprovar o protótipo e atualizar a especificação (DEVICE_UI_SPEC.md), registrando o conflito com o trecho atual; (3) implementar usando o mesmo componente de cabeçalho em todos os periféricos; (4) validar nos dois temas, nos idiomas disponíveis e no WebKitGTK real. A implementação depende da aprovação do protótipo.
- **Dependências:** REF-034 (nome de exibição global, que fornece o texto do cabeçalho, com truncamento responsivo) e REF-033 (remoção do texto de variante do cabeçalho). O cabeçalho unificado deve nascer como componente compartilhado independente de categoria, reutilizando o estilo do cabeçalho do headset (cor, tamanho e posição do nome), sem criar valores novos.
- **Diretrizes de design:** Usar somente as cores, tamanhos e espaçamentos já definidos no Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65), sem inventar valores. Garantir que o espaço liberado acima da prévia seja redistribuído sem deixar vazio, mantendo a prévia centralizada. Preservar a indicação de layout e formato e a acessibilidade (a ajuda contextual sobre a natureza simulada da prévia deixa de ser exigida, conforme a REF-038) (hierarquia de títulos, nome acessível do dispositivo). Verificar outros periféricos e telas que repitam o padrão antigo.
- **Critérios de aceite:**
  - O protótipo no Figma mostra o mesmo cabeçalho para headset e teclado e foi aprovado antes da implementação; a especificação foi atualizada.
  - Na Iluminação do teclado, nenhum nome do periférico aparece acima ou abaixo do título da visão, como em Controles; o nome de exibição continua centralizado sobre a prévia do teclado (critério revisto em 17/12/2026 pela decisão da REF-034).
  - O nome sobre a prévia é um texto dinâmico, obtido do nome de exibição do dispositivo (editável), e não um texto fixo de modelo ou de marca: ao editar o nome ou ao conectar outro teclado, ele acompanha a mudança.
  - Todos os periféricos usam o mesmo componente de cabeçalho, nos dois temas e nos idiomas disponíveis.
  - Estado de conexão e bateria aparecem no cabeçalho das telas internas quando aplicáveis e não se repetem onde a própria tela já os mostra; nenhum outro indicador é acrescentado sem avaliação própria (critério acrescentado em 18/12/2026).
  - A prévia do teclado e o layout e o formato exibidos abaixo permanecem inalterados (o tooltip explicativo da prévia é tratado na REF-038).
- **Justificativa:** Dar consistência visual entre periféricos e tratar o cabeçalho como um padrão global, independente de modelo ou categoria.
- **Evidência:** Captura enviada pelo usuário na conversa (tela Iluminação com o nome do teclado grande e centralizado acima da prévia, e "ABNT2 Full Size" abaixo) e leitura do código e da especificação em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-036 — Aplicar o cabeçalho global à seção Equalizador

- **Data:** 13/12/2026
- **Status:** Concluída (21/12/2026, merge do PR #59), junto com a REF-035, no mesmo componente e no mesmo PR (revisões, teste do usuário e pendências na REF-035): o Equalizador usa o `DeviceHeader`, sem subtítulo e sem nome, com o estado do headset e a bateria da última leitura publicada (detalhes e limitação na REF-035). Protótipo aprovado com ajustes em 18/12/2026, com a REF-035 no [mesmo quadro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=678-24576): o Equalizador recebe o cabeçalho global, sem o subtítulo "ASTRO A50 Wireless · Gen 4" e sem nome acima do título; estado e bateria seguem a decisão registrada na REF-035. O "Header compartilhado · A50" a mais na tela Equalizador Avançado Claro da página 03 foi ocultado em 18/12/2026.
- **Área:** ASTRO A50 / Equalizador / Cabeçalho da visão; demais seções de periféricos com cabeçalho próprio
- **Categoria:** Prototipação e Design System
- **Decisão posterior (17/12/2026):** pela decisão da REF-034, nenhuma visão mostra o nome do periférico acima ou abaixo do título. O nome pequeno e azul acima do título, descrito abaixo, não será feito; o nome de exibição continua centralizado sobre a prévia do teclado. Os critérios de aceite foram ajustados a essa decisão.
- **Comportamento atual:** O cabeçalho da seção Equalizador segue um estilo diferente do de Controles e do da Iluminação do teclado: o título da visão ("Equalizador") aparece em destaque no topo e, abaixo dele, em cinza, aparece o texto "ASTRO A50 Wireless · Gen 4", sem nada escrito em cima. Leitura inicial do código: o texto abaixo do título está escrito diretamente na página do equalizador, com nome de modelo e variante fixos, e não vem do nome de exibição do dispositivo. Com isso, há hoje pelo menos três padrões de cabeçalho distintos entre as seções.
- **Comportamento desejado:** Padronizar o cabeçalho do Equalizador com o cabeçalho global definido na REF-035: o nome de exibição do dispositivo, pequeno e em azul, acima do título da visão ("Equalizador"), e nada de nome de modelo ou de variante abaixo do título. O nome vem do nome de exibição global e dinâmico (REF-034), com truncamento responsivo.
- **Fluxo:** (1) Incluir o Equalizador no protótipo do cabeçalho global do Figma (junto com o definido na REF-035) e confirmar que todas as visões de periféricos (Áudio, Microfone, Equalização, Iluminação e outras) usam o mesmo padrão; (2) aprovar o protótipo e atualizar a especificação; (3) implementar usando o componente compartilhado; (4) validar nos dois temas e nos idiomas disponíveis. A implementação depende da aprovação do protótipo da REF-035.
- **Dependências:** REF-035 (cabeçalho global unificado), REF-034 (nome de exibição dinâmico global) e REF-033 (remoção da variante "Gen 4"; esta referência cobre o subtítulo do equalizador mencionado nela).
- **Diretrizes:** Reutilizar o mesmo componente de cabeçalho, sem criar estilos paralelos, e usar somente as cores, os tamanhos e os espaçamentos do Foundations. Revisar todas as seções de cada periférico para identificar outros cabeçalhos com padrão próprio e incluí-los na padronização. Preservar a hierarquia de títulos e a acessibilidade (título principal da visão, nome acessível do dispositivo) e o título do editor (nome do preset) mostrado dentro da seção do equalizador, que não faz parte desta mudança.
- **Critérios de aceite:**
  - O cabeçalho do Equalizador é idêntico, em estrutura e estilo, ao de Controles e ao da Iluminação do teclado: título da visão sem nome do periférico acima ou abaixo (critério revisto em 17/12/2026 pela decisão da REF-034).
  - Nenhum texto de modelo, de variante ou de nome do periférico permanece abaixo ou acima do título.
  - Todas as seções de periféricos usam o mesmo componente de cabeçalho, nos dois temas e nos idiomas disponíveis, e o protótipo no Figma foi aprovado antes da implementação.
  - O título do editor e o restante do equalizador permanecem inalterados.
- **Justificativa:** Eliminar a variação de cabeçalhos entre seções e tratar o cabeçalho como um padrão global.
- **Evidência:** Captura enviada pelo usuário na conversa (título "Equalizador" com "ASTRO A50 Wireless · Gen 4" em cinza abaixo) e leitura do código em 13/12/2026. A captura é um anexo da conversa, não do repositório.

### REF-040 — Padronizar os controles deslizantes de nível em escala percentual normalizada

- **Data:** 13/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #75, junto com a REF-039). Implementada em 22/12/2026. O usuário aprovou brilho mínimo, interruptor e velocidade no [ensaio físico do VATA PRO](../TESTING.md#resultado-no-vata-pro-em-22122026). O núcleo publica no catálogo os níveis que cada controle oferece (`levels`), e `src/lib/level-scale.ts` converte entre porcentagem e nível legal, sem regra por modelo. A nota "Níveis liberados" saiu, porque mostrava o nível nativo. Sem nível liberado para o efeito (REF-037), o controle fica desabilitado e situa o último valor lido no domínio documentado de 0 a 25: brilho 5 aparece como 20% na Corrida das Sombras e como 100% no Spectrum. O foco do teclado volta ao controle depois de cada alteração. Conferida no WebKitGTK (fora de tela, dados simulados), nos dois temas. Testes: `tests/level-scale.test.mjs` e `tests/dom/level-slider.test.mjs`. Protótipo aprovado em 18/12/2026, conforme a proposta. [Quadro REF-040](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=689-8906). Mesmo `SliderControl` com trilho por níveis; 0% é o menor nível legal do contexto e 100% o maior, com posições proporcionais aos níveis informados pelo núcleo. Exemplos reais: brilho do Spectrum e do Sólido 1–5 (REF-039), velocidade do Spectrum 0–5 (nível 2 = 40%) e brilho da Passagem Dupla [4, 5]; hipotéticos 1–25 e [1, 4, 5]. Regras: nível legal mais próximo, empate no sentido do gesto, Page Up/Down com avanço mínimo de um nível, domínio de um nível em somente leitura, valor desconhecido com travessão, inversão do byte da velocidade mantida no adaptador; nenhum nível intermediário inventado. Decisões: a interface mostra só a porcentagem; o nível nativo fica na lógica e nos dados enviados ao dispositivo; o leitor de tela anuncia a porcentagem com o nível ("40%, nível 2 de 0 a 5"). O conflito com DEVICE_UI_SPEC.md e REDRAGON_VATA_PRO.md, que pediam o nível nativo sem %, foi resolvido junto com a implementação.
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
- **Status:** Concluída (27/12/2026, com a cor por tecla da REF-082, PR #141). Os 19 efeitos têm prévia. No teclado, só Spectrum, Corredor e Respiração tiveram o ritmo cronometrado; o dos outros efeitos é estimado. Histórico: protótipo aprovado com ajustes em 18/12/2026. [Quadro REF-042](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=691-20104). Storyboard conceitual (a distribuição e o deslocamento reais do Spectrum dependem da calibração do RGB_EFFECT_PREVIEW.md): Spectrum em movimento, apagar com esmaecimento e retomada do mesmo ponto e troca de cor; brilho, velocidade e direção seguem a mesma regra. Decisões: o efeito escolhido anima sozinho, no próprio loop, sem alternar para outros efeitos; sem controles de reprodução (Pausar/Retomar, Play, pausa manual ou pausa guardada), o que não impede suspender a animação fora de vista, ao sair da tela ou com movimento reduzido; 300 ms para ligar e apagar e 200 ms para troca de cor; prévia simulada, que nunca grava no teclado. Prioridade de implementação: Sólido (estático quando apropriado), Spectrum e Corrida das Sombras, cada um só com comportamento medido (REF-041); a ordem dos demais efeitos fica para depois. RGB_EFFECT_PREVIEW.md deixou de prever a pausa da prévia. Implementação na Onda 5. Em 23/12/2026, primeira parte implementada: transições de ligar, apagar, cor e brilho no Spectrum e no Sólido ([validação](../TESTING.md#ref-042--transições-da-prévia)). Segunda parte, na mesma data: movimento do Spectrum pelo ciclo lido no firmware, com o teclado inteiro numa cor só em vez das faixas do storyboard ([validação](../TESTING.md#movimento-do-spectrum)); conferido no teclado em 24/12/2026 (UTC): cor única confirmada, sentido e ritmo corrigidos e comparados de novo, com a mesma ordem e voltas de 6,96 s no teclado e 6,77 s na prévia. Terceira parte, em 24/12/2026: movimento dos outros 15 efeitos, inclusive a Corrida das Sombras, com a forma lida no firmware e o ritmo estimado, aprovado pelo usuário na [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=947-58873) ([validação](../TESTING.md#movimento-dos-outros-efeitos)). O Surmount veio depois, com a paleta, e o Customizável, com a cor por tecla (REF-082, 27/12/2026).
- **Área:** Teclado / Iluminação / Prévia do teclado
- **Categoria:** Prototipação e Design System (com implementação posterior)
- **Comportamento atual:** A prévia do teclado é estática: ela não acompanha os efeitos de iluminação do teclado e não tem animação nem transição quando a cor muda ou quando a iluminação é apagada ou ligada; o resultado simplesmente troca de estado. O interruptor de iluminação já funciona na prévia (ao desligar, ela passa a mostrar o teclado apagado, e ao ligar volta a mostrar o estado aceso), mas a troca é instantânea; o que falta é o comportamento durante um efeito: apagar ou ligar os LEDs com um efeito em andamento deveria interromper e retomar o efeito de forma visível na prévia, com transição suave. Leitura inicial do código e da documentação: a prévia só tem modelo visual para Spectrum, Sólido e Paleta, e os demais efeitos aparecem sem modelo visual; a arquitetura da prévia dinâmica já está especificada em RGB_EFFECT_PREVIEW.md, mas a parte animada ainda não foi implementada.
- **Comportamento desejado:** Fazer a prévia seguir o comportamento do teclado: animar os efeitos que se movem ou variam no tempo (por exemplo, Spectrum, ondas, respiração e frentes direcionais), refletir em tempo real as mudanças de cor, de brilho, de velocidade e de direção e fazer transições suaves ao ligar ou apagar a iluminação, inclusive durante um efeito em andamento: ao apagar os LEDs, a animação do efeito esmaece e para; ao ligar, o efeito é retomado. A prévia continua sendo uma representação calculada a partir dos parâmetros, e não uma imagem do estado instantâneo físico do teclado.
- **Fluxo:** (1) Prototipar no Figma o comportamento animado da prévia (estados ligada e apagada, transições de cor, brilho e ligar/apagar, e a representação dos efeitos animados), com os tokens do Foundations, nos dois temas; (2) obter aprovação visual e definir a lista de efeitos que receberão animação, na ordem de validação da REF-041; (3) calibrar cada efeito com medições e gravações da unidade, conforme o plano de implementação do RGB_EFFECT_PREVIEW.md (primeira animação com o Spectrum, depois grupos de efeitos e cobertura); (4) implementar e validar desempenho e fidelidade. A implementação depende da aprovação do protótipo e das medições, e acontece de forma gradual, efeito por efeito.
- **Dependências e referências:** REF-041 (catálogo de efeitos e validação de cada um; a prévia de um efeito só é animada após o efeito ter comportamento medido), REF-038 (sem textos explicativos sobre a prévia; mantém apenas a mensagem de ausência de modelo visual), REF-037 (efeito Corrida das Sombras sem modelo visual e com controles bloqueados) e REF-040 (domínios dos controles de nível, que alimentam a calibração).
- **Diretrizes:** Seguir a arquitetura já especificada (prévia universal orientada por dados, renderização por tempo local independente da taxa de quadros, calibração por efeito) e o teto de fluidez configurável em APP_SETTINGS.md. Respeitar a preferência de movimento reduzido do sistema, sem controles de reprodução (decisão de 18/12/2026), suspender a animação quando a tela não estiver visível e cancelar a renderização ao sair da rota, para não consumir recursos. Não afirmar o estado físico do teclado nem inventar animação de efeito sem medição: efeitos sem modelo medido continuam sem modelo visual. A prévia não deve gravar nem reaplicar configurações no teclado. Usar somente cores, tamanhos e espaçamentos do Foundations (https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine-%E2%80%94-Home-Dashboard?node-id=2-65).
- **Critérios de aceite:**
  - O protótipo com o comportamento animado foi aprovado e a lista de efeitos animados definida antes da implementação.
  - A prévia reflete mudanças de cor, brilho, velocidade e direção e faz transição ao ligar ou apagar a iluminação, nos efeitos com modelo medido, inclusive com um efeito animado em andamento (apagar interrompe a animação e ligar a retoma).
  - Efeitos animados seguem o comportamento medido do teclado, sem animação inventada; os demais continuam sem modelo visual.
  - A animação respeita o movimento reduzido e o teto de fluidez, não tem controles de reprodução (critério revisto em 18/12/2026) e é suspensa fora de vista, com desempenho aceitável no WebKitGTK real.
  - Funciona nos dois temas e não altera o estado do teclado.
- **Justificativa:** Dar ao usuário um retorno visual imediato do que cada ajuste faz, acompanhando os efeitos do teclado.
- **Evidência:** Observação do usuário durante o uso (a prévia é estática e não anima mudanças de cor nem de ligar ou apagar) e leitura do código e da documentação em 13/12/2026.

### REF-043 — Feedback de tecla pressionada na prévia do teclado (acende e esmaece), com opção para ligar ou desligar

- **Data:** 13/12/2026
- **Status:** Concluída (22/12/2026, merge do PR #84, autorizado pelo usuário). A revisão independente no projeto terminou sem defeito pendente em `b5699d9`, conferido também no Hyprland do usuário com teclado virtual; falta o uso com o VATA real. Protótipo aprovado em 18/12/2026, como está. [Quadro REF-043](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=690-9972). Linha do tempo da tecla pressionada (acende, 2,0 s aceso, 600 ms de esmaecimento) com o efeito ligado e com a iluminação apagada, e a opção "Destacar teclas pressionadas" nas Preferências do teclado. Decisões: desligada por padrão; destaque com os tokens de emissão do protótipo; reage também com a iluminação apagada; só teclados, sem ampliar a função. O código fica em `src/features/vata/pressed-keys.ts` (mapa e tempos) e na camada `PressedKeys` de `preview.tsx`; a escolha, na migração 008. Decisões da implementação:
  - O mapa segue a posição física em cada um dos três layouts e cobre os 15 pares da REF-025. No bloco numérico do ABNT2, a tecla "." é a `NumpadComma` e a "," é a `NumpadDecimal`. O WebKitGTK envia `OSLeft` e `OSRight` para o Super.
  - Uma tecla mantida continua acesa enquanto o sistema a repete. Modificadores não se repetem e apagam no tempo normal.
  - Com o teclado desconectado não há destaque: o evento viria de outro teclado.
  - F5 recarrega a interface (REF-011) e Esc volta à Home (REF-004). As duas ações são imediatas, então o destaque dessas teclas não chega a ser visto.
  - Correção em 23/12/2026, no primeiro uso com o VATA real: o bloco numérico dele tem o "0" largo e só a tecla ".", e o desenho mostrava "." e ",". O VATA passou a ter desenho próprio (`VATA_KEYBOARD_GEOMETRY`), e a tecla "." acende com `NumpadDecimal`. Os 15 pares genéricos não mudaram. O usuário aprovou as imagens e o merge do PR #90 em 23/12/2026; falta repetir o "0" e o "." no VATA real.
  - [Validação](../TESTING.md#ref-043--teclas-pressionadas-na-prévia).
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

### REF-048 — Prototipar a tela do mouse Logitech DEX com apenas os controles efetivos, sem expor o modo host

- **Data:** 18/12/2026
- **Status:** Concluída (27/12/2026, publicada na v0.4.0). Tela Configurações aprovada pelo usuário em 23/12/2026, nos dois temas, como está no Figma: [Escuro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=743-30760), [Claro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=743-31550). Implementada em 23/12/2026 no PR #99. A leitura do mouse real entrou depois, só no Dev, e [passou no aparelho](../TESTING.md#resultado-no-aparelho--25122026) em 25/12/2026. As notificações de bateria valem também para o mouse. Pelo cabo, Firmware do receptor aparece como "Indisponível"; sem resposta do mouse, só valem as linhas que o receptor informa. Investigação de bancada concluída no PR #54, mesclado em 20/12/2026; a matriz está em `LOGITECH_DEX.md`.
- **Área:** Mouse (Logitech G PRO X SUPERLIGHT 2 DEX) / tela de controles e Configurações
- **Categoria:** Prototipação e Design System (exige aprovação no Figma antes de implementar)
- **Comportamento atual:** O DEX está suspenso para interface e código de produto. A bancada mostrou que DPI X/Y, LOD e taxa de relatórios só aceitam escrita no modo host, que é temporário: o mouse voltou ao modo onboard após cerca de 342 s sem uso, ao desligar e religar e, conforme o transporte, na troca de conexão. No modo onboard, os três ajustes foram recusados.
- **Comportamento desejado (decisão do usuário em 18/12/2026):** A tela mostra o que o mouse consegue controlar, sem seletor de modo onboard/host e sem aviso sobre ajuste temporário. O modo host é tratado pelo aplicativo, por baixo da interface. O usuário descartou expor esse mecanismo.
- **Estado da conexão (REF-035/036).** Nos dois temas, seguir o padrão do ASTRO A50 no `DeviceHeader` de Controles. Mostrar à direita o ícone Lucide da biblioteca e o estado do mouse conforme o transporte da leitura atual.
  - **Cabo USB** — ícone `usb` e **Conectado** quando o mouse responde pelo cabo.
  - **Receptor USB** — ícone `radio` e **Conectado** quando o mouse responde pelo receptor.
  - **Sem sinal** — ícone de desconexão `unlink`. Exibir **Desconectado** se a desconexão estiver confirmada ou **Sem resposta** se apenas o receptor estiver presente e o estado do mouse for incerto. Ocultar a bateria sem leitura atual válida.
  - Se o cabo e o receptor estiverem conectados ao mesmo tempo, usar o transporte que fornece a leitura confirmada do mouse. A presença do receptor por si só não indica conexão do mouse.
  - Em Configurações, mostrar **Receptor USB** ou **Cabo USB** em Identificação › Conexão. O cartão Bateria informa a carga, o carregamento e o estado do mouse. Seguir o A50 e evitar repetir esses dados no cabeçalho dessa tela.
- **Escopo da tela (conforme a matriz de bancada):**
  - Entram: identidade e firmware; bateria e carregamento; DPI de 100 a 44.000, com X e Y independentes e passo variável por faixa; LOD; taxa de relatórios (125 a 1.000 Hz no cabo, até 8.000 Hz pelo receptor, conforme o transporte).
  - Perfis onboard: fora do protótipo (decisão de 20/12/2026, REF-050). A faixa de perfis fica como ideia futura na REF-051. Os cinco níveis de DPI do perfil ativo entraram em 22/12/2026 (REF-050).
  - Fora: RGB e LED, macros, remapeamento, pareamento, firmware e escrita em flash.
- **Pontos de decisão (a definir com o usuário e no Figma):**
  - Rótulos do LOD: a bancada leu os códigos 1 e 2 e não confirmou a unidade; o código 0 está pendente.
  - Como a tela representa a taxa configurada e o movimento medido, já que 8.000 Hz sustentados não foram comprovados.
  - Estado exibido quando o mouse volta ao modo onboard e o ajuste ainda não foi reaplicado.
  - P/N da unidade: 810-010257 (etiqueta), registrado só na documentação de bancada; nunca na interface (ver REF-049).
- **Diretrizes:** Usar apenas cores, tamanhos e espaçamentos do Foundations, reutilizando os componentes existentes (slider, seletor, bateria, identificação). Sem texto explicativo; manter só mensagens curtas que informem um fato útil.
- **Resultado da investigação de gravação (19/12/2026, PR #58, mesclado em 20/12/2026):** Este item retrata o primeiro ensaio; os ensaios posteriores e o estado atual de cada validação estão em `LOGITECH_DEX.md` e TESTING.md. Em 19/12/2026, a gravação persistente no perfil onboard do DEX funcionou pelo Linux, sem software do fabricante. Um único ensaio, no perfil 2 (desabilitado), alterou o DPI de X de 800 para 805, manteve o valor após desligar e ligar e restaurou os 800 DPI; depois da restauração e de um segundo desligamento, os 1.530 bytes ficaram idênticos ao backup. As permissões temporárias foram removidas. Ainda não validados: gravação no perfil ativo, LOD, taxa de relatórios, DPI de Y e o comportamento após inatividade. A gravação continua bloqueada para o aplicativo até essas validações e exige autorização por ensaio. Se forem aprovadas, a tela deixa de depender da reaplicação em modo host e passa a ter uma ação explícita de gravar no mouse, nos moldes de "Gravar no headset" (aplicar, reler e gravar), que ainda não existe no protótipo e exige novo quadro e aprovação.
- **Conflito a resolver antes de implementar (apenas se a gravação no perfil não for liberada):** Manter o ajuste exige reaplicá-lo quando o mouse voltar ao onboard, e o AGENTS.md proíbe reaplicar configurações físicas na conexão, na inicialização e no encerramento. A confiabilidade dessa reaplicação não foi testada. Decidir a regra (por exemplo, reaplicar só a configuração que o usuário definiu na sessão, com releitura) e registrar a exceção antes da implementação.
- **Critérios de aceite:**
  - O protótipo foi aprovado no Figma, nos dois temas, antes de qualquer código.
  - A tela não tem seletor de modo nem aviso de ajuste temporário, e só oferece controles que a matriz comprova.
  - Nenhum controle de RGB, macro, remapeamento, pareamento ou firmware aparece.
  - Os valores exibidos distinguem o atual lido de qualquer ajuste anterior.
  - A decisão entre gravar no perfil onboard e reaplicar no modo host foi tomada com base nas validações pendentes do PR #58, e a regra escolhida foi documentada antes da implementação.
- **Dependências e referências:** PR #54 (matriz `LOGITECH_DEX.md`), DEVICE_CAPABILITIES.md (seção 1), IMPLEMENTATION_PLAN.md ("Retomada do mouse"), AGENTS.md (regra de reaplicação), REF-038 (mensagens curtas, sem texto explicativo).
- **Justificativa:** Mostrar ao usuário somente o que o mouse realmente controla, sem expor detalhes de funcionamento do protocolo.
- **Evidência:** Decisão do usuário por voz em 18/12/2026; matriz de bancada do PR #54.

### REF-049 — Não exibir o P/N (código de peça) do periférico na interface

- **Data:** 20/12/2026
- **Status:** Concluída (23/12/2026), sem mudança de tela. Uma busca nos textos das seis páginas do Figma e no código do aplicativo não encontrou nenhum P/N; o protótipo do DEX (REF-048) também não o inclui. A diretriz continua valendo para telas novas.
- **Área:** Todos os periféricos / Configurações / Identificação
- **Categoria:** Prototipação e Design System (decisão de conteúdo das telas de propriedades)
- **Comportamento desejado (decisão do usuário em 20/12/2026):** O P/N (código de peça da etiqueta) não aparece como texto fixo na tela de propriedades nem em outro ponto da interface. Ele pode constar na documentação de bancada para registrar a unidade testada, como o P/N 810-010257 do DEX em LOGITECH_DEX.md.
- **Diretrizes:** A identificação mostrada ao usuário vem de dado lido do aparelho (modelo, conexão, ID USB, revisão, firmware). Nada de constante por modelo no código ou na interface (global e agnóstico de hardware).
- **Critérios de aceite:**
  - Nenhuma tela de Identificação exibe P/N, em nenhum periférico.
  - O protótipo do DEX (REF-048) não inclui P/N.
  - Nenhum P/N fixo no código do aplicativo.
- **Dependências e referências:** REF-048, REF-036 (nome e identificação globais), LOGITECH_DEX.md.
- **Justificativa:** Um valor fixo por modelo quebra o princípio de sistema global e fica errado nas outras variantes de cor ou região.
- **Evidência:** Decisão do usuário por voz em 20/12/2026.

### REF-050 — Tela de Controles do mouse em dois cards, sem card de Perfis

- **Data:** 20/12/2026
- **Status:** Concluída (27/12/2026, publicada na v0.4.0). Protótipo aprovado pelo usuário em 22/12/2026, nos dois temas: [Escuro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=743-30305), [Claro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=743-31096) e nível não gravado ([Escuro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=907-25366), [Claro](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=907-26089)). Tela implementada só com mouse simulado no PR #97, mesclado em 23/12/2026 com o ok do usuário. No mesmo dia ele liberou encontrar e ler o mouse real, só leitura; a leitura [passou no aparelho](../TESTING.md#resultado-no-aparelho--25122026) em 25/12/2026. O ajuste ao vivo tem código desde 25/12/2026, desligado por padrão, e [passou no aparelho](../TESTING.md#ajuste-ao-vivo-no-aparelho--26122026) em 26/12/2026. No mesmo dia passou o [ensaio dos níveis](../diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050), com quatro gravações e o original devolvido. A gravação pelo app [passou no aparelho](../TESTING.md#gravação-no-aparelho--26122026) na mesma data. Os três entram na Stable, sem variável.
- **Área:** Mouse (Logitech G PRO X SUPERLIGHT 2 DEX) / Controles
- **Categoria:** Prototipação e Design System (estrutura da tela e botão Gravar no mouse, reutilizando componente existente)
- **Comportamento atual:** O protótipo empilha o cartão Sensibilidade e sensor sobre o cartão Perfis. Ao expandir o Ajuste avançado de DPI, o cartão Perfis é deslocado, e a área entre os dois fica vazia quando o ajuste está recolhido. O cartão Perfis só mostra o perfil em uso, sem controle associado.
- **Comportamento desejado (decisão do usuário em 20/12/2026):**
  - Duas colunas com a grade dos cartões de Configurações e do A50. Esquerda: cartão **Sensibilidade**, com o slider de DPI e o Ajuste avançado de DPI (X e Y). Direita: cartão **Sensor**, com LOD e Taxa de relatórios, uma linha cada.
  - Expandir o Ajuste avançado aumenta só o cartão da esquerda. Substituído em parte em 22/12/2026: a barra "Memória do mouse", abaixo dos cartões, desce junto.
  - Sem cartão Perfis e sem indicador de somente leitura. A linha de níveis de DPI, antes excluída, entrou em 22/12/2026.
  - Cabeçalho de estado conforme a REF-048.
- **Níveis de DPI e memória do mouse (decisão do usuário em 22/12/2026):**
  - Barra **Memória do mouse** abaixo dos dois cartões, como a "Memória do headset" no Equalizador, com os cinco níveis de DPI do perfil ativo e o botão **Gravar no mouse**. O botão saiu do cartão Sensor, onde parecia valer só para LOD e taxa. O nível 01 mostra "Ao ligar".
  - Clicar num nível o aplica na hora e abre para edição: DPI, X, Y e LOD mostrados são os dele.
  - O LOD é de cada nível. A dica diz "Altura em que o sensor desliga. Vale para o nível selecionado." A taxa de relatórios vale para o mouse todo.
  - Com qualquer ajuste pendente, **Não gravado** aparece ao lado do botão. Mudar DPI, X, Y ou LOD marca também o nível editado; mudar a taxa não marca nível. No nível 01, "Ao ligar" e "Não gravado" podem aparecer juntos; nenhum quadro mostra essa combinação.
  - Sem foto nem nome do mouse nesta tela.
- **Ensaio antes de liberar a gravação dos níveis:** só o nível 1 (X, Y e LOD) e o X do nível 2 tiveram a gravação provada. Falta gravar, reler e restaurar Y e LOD do nível 2 e os níveis 3 a 5, com LOD diferente em cada um, e confirmar que escolher um nível muda o DPI na hora. Cada gravação exige backup e autorização própria.
- **Padronização pendente no mesmo ajuste:**
  - Tema Claro: incluir a linha Firmware do receptor em Identificação, igual ao Escuro.
  - Conferir os textos ocultos dos ícones de ajuda: só mensagem curta com fato útil.
  - Confirmar o formato da Revisão USB.
  - Usar só cores, tamanhos e espaçamentos do Foundations e componentes existentes.
- **Valores que a interface pode oferecer:** apenas os validados em bancada (matriz de `LOGITECH_DEX.md`), conforme a conexão ativa. O passo do DPI varia por faixa e não foi validado em todas. A unidade do LOD é desconhecida, então os rótulos ficam numéricos.
- **Estados indisponíveis:** sem resposta do mouse, receptor ausente e falta de permissão no hidraw usam o estado desabilitado dos componentes existentes e o estado de capacidade do Alloy, sem texto explicativo novo.
- **Gravar no mouse (decisão do usuário em 20/12/2026):** o ajuste de DPI, LOD e taxa vale ao vivo na hora, e o botão **Gravar no mouse** grava no perfil ativo da memória do mouse. A gravação não é automática. Reutilizar o botão "Gravar no headset" e os estados dele (Não gravado, Gravando, Gravado, Falha), com a mesma aparência e a mesma posição relativa. No Figma, o botão do headset é um quadro solto, então os quatro estados do mouse formam um conjunto próprio, criado a partir dele. Sem texto explicativo e sem aviso de ajuste temporário.
  - Alternativa registrada e não adotada: gravar sozinho após alguns segundos sem mexer no slider. Evitaria o botão, mas exigiria definir o intervalo e um ensaio do comportamento. Cada gravação reescreve o setor do perfil na memória flash, que tem número limitado de ciclos, então regravar a cada movimento do slider está fora de cogitação.
  - Pendente de definição na implementação: o que o estado Não gravado indica quando o mouse volta ao modo onboard sem o ajuste ter sido salvo, e o comportamento quando a gravação falha (restaurar o valor anterior conforme o backup do setor).
- **Decisões da implementação (23/12/2026, a confirmar pelo usuário; nenhum quadro mostra estes casos):**
  - Com X e Y diferentes, o nível e o campo mostram os dois valores, como "800 / 900 DPI". Mover o slider geral iguala os eixos.
  - Ajuste aplicado, mas sem gravação provada: "Não gravado", com o botão desabilitado e a dica "Operação em validação.". São os níveis 3 a 5, Y e LOD do nível 2 e X do nível 2 pelo receptor.
  - Com pendências dos dois tipos, o botão grava a parte provada e o resto continua "Não gravado".
  - Se o mouse volta sozinho ao modo onboard, os ajustes seguem na tela como "Não gravado", a seleção vai para o nível em uso e nada é reaplicado até o próximo gesto.
  - Gravação sem confirmação bloqueia os controles, com "Operação bloqueada por segurança.". Não há reenvio nem restauração automática.
- **Fora desta etapa:** a troca de perfil e a faixa de perfis estão na REF-051.
- **Critérios de aceite:**
  - Os dois temas têm a mesma estrutura e o mesmo conteúdo.
  - Expandir o Ajuste avançado não desloca o cartão Sensor; a barra Memória do mouse desce, e a tela a 1440 × 900 continua sem rolar.
  - Nenhum valor, cor ou espaçamento fora do Foundations.
  - Nenhum controle que a matriz não comprove.
  - O botão Gravar no mouse reutiliza, no código, o componente e os estados do headset.
- **Dependências e referências:** REF-048, REF-049, `LOGITECH_DEX.md`, quadros do A50 (Controles) e do VATA PRO.
- **Justificativa:** O cartão Perfis ocupava espaço sem oferecer controle, e a pilha vertical quebrava o layout quando o DPI expandia.
- **Evidência:** Decisão do usuário por voz em 20/12/2026; pedidos e aprovação da tela em 22/12/2026.

### REF-051 — Perfis do mouse: faixa de perfis (ideia futura)

- **Data:** 20/12/2026
- **Status:** Guardada como ideia por decisão do usuário em 23/12/2026. Sem quadro, ensaio ou código previsto. Os níveis de DPI saíram desta ideia em 22/12/2026 e estão no protótipo aprovado da REF-050.
- **Área:** Mouse (Logitech G PRO X SUPERLIGHT 2 DEX) / Controles
- **Categoria:** Prototipação e Design System (nova função; exige ensaio de bancada antes do protótipo)
- **Comportamento desejado (ideia do usuário em 20/12/2026):**
  - Faixa fixa de perfis (1 a 5) no topo dos Controles, com o ativo marcado. Selecionar um perfil faz os cartões abaixo mostrarem os valores dele, e o Gravar no mouse grava no perfil selecionado. O perfil abrange DPI, LOD, taxa e, no futuro, botões.
  - Cinco níveis de DPI por perfil, editáveis e alternáveis por clique na própria interface, sem botão físico (movido para a REF-050, no perfil ativo).
- **Por que fica guardada (decisão do usuário em 23/12/2026):** o mouse não tem um botão dedicado à troca de perfil. Para trocar pelo próprio mouse, seria preciso antes remapear botões, com algo como o G-Shift. Os cinco níveis de DPI da REF-050 atendem ao uso atual.
- **Formas de trocar de perfil, se a ideia voltar:**
  - **Botão lateral dedicado:** o botão passa a trocar de perfil e perde a função atual. Depende do remapeamento.
  - **G-Shift:** segurar um botão dá uma segunda função aos outros, e uma dessas combinações troca o perfil. Só o botão segurado perde a função atual. Também depende do remapeamento.
  - **Pelo Alloy:** escolher o perfil na tela ou trocar conforme o programa aberto. Dispensa o remapeamento, mas exige o Alloy em execução e o comando de seleção comprovado.
- **Lido na unidade (D04 e D10):**
  - Cinco perfis na memória, só o 1 habilitado. Os perfis 2 a 5 têm os mesmos cinco níveis de DPI do perfil 1.
  - Cada perfil guarda dois mapas para os cinco botões, o primário e o alternativo. O alternativo está vazio (`ffffffff`) em todos.
  - O mouse não anuncia `1b04`, o recurso HID++ de remapeamento ao vivo. O caminho conhecido para remapear é gravar o mapa no perfil.
- **Informado por fontes públicas, sem teste nesta unidade:**
  - Em outro mouse da Logitech, o PRO X2 SUPERSTRIKE, o G HUB oferece a função "Onboard Profile Cycle", que ocupa um botão ou uma combinação com G-Shift e funciona sem o programa aberto ([PC Gamer](https://www.pcgamer.com/hardware/gaming-mice/you-dont-need-g-hub-running-to-keep-or-flick-between-the-logitech-g-pro-x2-superstrikes-settings)).
  - No G600, a segunda função vale enquanto o botão de G-Shift está pressionado ([suporte da Logitech](https://support.logi.com/hc/articles/360023248894)).
- **Hipóteses a comprovar em ensaio, cada uma com autorização própria:**
  - O mapa alternativo é a camada usada pelo G-Shift.
  - O DEX aceita as funções de G-Shift e de troca de perfil gravadas nos botões. Nenhum mapa de botões foi gravado até hoje.
  - Os perfis 2 a 5 podem ser habilitados e desabilitados com segurança. Isso altera o diretório, que nunca foi gravado.
  - O comando de seleção de perfil (`8100.3`) funciona e pode ser desfeito. Ele nunca foi enviado, e a seleção de perfil segue excluída do projeto.
- **Relação com a REF-050:** alternar o nível por clique seria um ajuste ao vivo em modo host e volta ao nível inicial após cerca de 5 a 7 minutos parado, a menos que seja salvo.
- **Critérios de aceite:** definir se a ideia for retomada, depois dos ensaios.
- **Dependências e referências:**
  - Trocar pelo mouse depende do remapeamento de botões, hoje excluído do projeto (`LOGITECH_DEX.md`) e sem REF própria.
  - Com os perfis da memória do mouse, todas as formas dependem de habilitar mais de um; as do Alloy dependem também do comando de seleção.
  - REF-048, REF-050, `LOGITECH_DEX.md` (matriz de persistência), `DEVICE_CAPABILITIES.md` (botões e perfis), `diagnosticos/logitech-dex/PROTOCOL.md` e AGENTS.md (autorização de gravação em memória do dispositivo).
- **Justificativa:** O perfil é o contexto de toda a configuração do mouse. A ideia só vale se a troca for comprovada, então fica registrada e fora do protótipo atual.
- **Evidência:** Decisão do usuário por voz em 20/12/2026; decisão por mensagem em 23/12/2026; leituras D04 e D10 em `diagnosticos/logitech-dex/RESULTADOS.md`.

### REF-054 — Configurações do teclado no Figma com os cartões lado a lado

- **Data:** 21/12/2026
- **Status:** Concluída (21/12/2026, merge do PR #68 autorizado pelo usuário). Só o Figma muda; o código já tem a grade lado a lado.
- **Área:** Teclado (Redragon VATA PRO) / Configurações do dispositivo
- **Categoria:** Prototipação e Design System (correspondência entre protótipo e implementação)
- **Comportamento anterior:** No Figma, os cartões Identificação e Preferências ficavam empilhados, cada um com 640 de largura e centralizados. A implementação usa a grade de duas colunas das Configurações (`.astro-grid`): Identificação à esquerda e Preferências à direita, alinhados pelo topo.
- **Comportamento desejado (pedido do usuário em 21/12/2026):** o protótipo segue a implementação, com os dois cartões lado a lado.
- **Ajuste feito no Figma (página 03):**
  - Nas 10 telas de Configurações do teclado, nos dois temas: as principais ("Redragon VATA PRO · Dispositivo"), as de exploração ("Alloy Core · Teclado") e as de edição de nome e aparência (Alloy Core, Importar imagem e Ajustar imagem).
  - O quadro da linha de Identificação virou "Identificação e Preferências": horizontal, espaço de 20 e alinhado pelo topo, com os dois cartões de 630 de largura, ((1280 − 20) / 2), como a grade do código.
- **Critérios de aceite:**
  - Os dois temas e todas as cópias da tela têm a mesma estrutura.
  - Os cartões ficam lado a lado com as mesmas larguras, o mesmo espaçamento e o mesmo alinhamento da implementação.
  - Nenhum valor fora do Foundations.
- **Camada oculta de propósito (não alterar):** em 44 das 46 cópias de "Identidade do produto" na página 03, a foto e o nome com opacidade 0 são a versão anterior à personalização do periférico. O topo atual (foto ou tema personalizado e nome) fica por cima. Deixá-las visíveis sobrepõe as duas fotos; a tentativa de 21/12/2026 foi desfeita no mesmo dia.
- **Dependências e referências:** `src/features/vata/settings.tsx`, `src/features/astro/astro.css` (`.astro-grid`), REF-046.
- **Justificativa:** O Figma é a referência visual; o protótipo deve corresponder à interface aprovada.
- **Evidência:** Pedido do usuário em 21/12/2026; captura do Figma da tela clara principal depois do ajuste.

### REF-055 — Textos de estado dos periféricos: documentar no Figma e padronizar

- **Data:** 21/12/2026
- **Status:** Concluída (21/12/2026, merge do PR #70 em `58ef17e`). Implementada para o A50 e o VATA PRO e validada localmente com dados simulados, sem ensaio físico. O DEX continua restrito ao Figma. Pendência registrada: a revisão DuoForge 5/5 aprovou `5798fd5`; `4a96c6f` e `6e5e5b5` (cor dos ícones e iniciais maiúsculas na Home) ficaram sem revisão independente, por limite do orçamento.
- **Área:** Headset (ASTRO A50), teclado (VATA PRO) e mouse (Logitech DEX): cabeçalho das visões, cartão da Home, Configurações e avisos das telas
- **Categoria:** Prototipação e Design System (estados e textos)
- **Antes da REF-055 (levantamento de 21/12/2026, código da `main` em `66f245e` e Figma nas páginas 02, 03, 05 e 06):**
  - Para o A50, o Figma destaca o estado conectado: headset ligado fora da base, bateria disponível e base conectada. Os outros estados existem só no código.
  - O mesmo estado tem textos diferentes: no cabeçalho do headset, o Figma mostra "Headset conectado" e o app mostra "Ligado · Fora da base"; no teclado, "Teclado conectado"; no mouse, só no Figma, "Mouse conectado" e "Mouse desconectado".
  - **Só no app, sem protótipo:**
    - cabeçalho do headset: "Na base", "Desligado" e "Desconhecido";
    - cartão da Home: "Base USB conectada", "Conexão desconhecida", "Sem permissão de acesso", "Identificação inconclusiva", "Dispositivo não suportado", "Falha ao ler a bateria", "Bateria indisponível" e "Bateria desconhecida";
    - Configurações do A50: "Carregando", "Descarregando", "Último valor · HH:MM", "Não disponível" e a Base "Desconectado" e "Conexão desconhecida";
    - avisos e controles: "Dispositivo indisponível.", "Carregando dados do headset…" e os motivos de bloqueio ("Sem permissão para acessar o dispositivo.", "A identidade da conexão ainda não foi confirmada.", "A operação ainda aguarda validação.", "Indisponível nesta sessão." e "A leitura do dispositivo falhou.").
  - **Inconsistências:**
    - "Não disponível" no A50 e "Indisponível" no VATA para o mesmo caso;
    - a Base mostra "Conectada" e, ao cair, "Desconectado", no masculino;
    - o componente Home da página 02 diz "Dados simulados", e o app e a página 03 dizem "Dados de demonstração";
    - textos com "·" juntando duas informações ("Ligado · Fora da base", "Último valor · HH:MM").
  - **Teclado (VATA), levantamento completo de 21/12/2026:**
    - Figma: só o cabeçalho "Teclado conectado", o tipo "USB", a prévia "Ligada" e "Apagada", o status de aplicação ("Aguardando confirmação", "Confirmado" e "Falha de aplicação"), "Editor indisponível" e "Sem modelo visual para este efeito".
    - No app: os estados da iluminação "Estado desconhecido", "Estado da iluminação desconhecido", "Sem modelo visual", "Efeito desconhecido", "Lendo a iluminação…", "Iluminação ainda não lida.", "Aplicando a alteração no teclado…", "Somente leitura", "Indisponível" e os "Em validação" ("Leitura em validação", "Cor em validação para este efeito.", "Sentido físico em validação"), além de 9 motivos de falha de leitura, 7 vereditos de identidade com aviso, 24 recusas e 6 falhas de alteração.
  - **Mouse (DEX), levantamento de 21/12/2026 (só Figma; sem código de produto):** cabeçalho "Mouse conectado" e "Mouse desconectado"; conexão "Receptor USB" e "Cabo USB"; estado nas Configurações "Respondendo" e "Sem sinal"; "Em uso" (perfil), "Somente leitura" (níveis de DPI) e "Não disponível"; tipo na Home "Sem fio" e "USB".
  - **Só no Figma na época do levantamento:** notificações da REF-026, memória e slots da REF-013/017 e medição do microfone da REF-015, implementadas depois nessas referências.
- **Comportamento desejado (pedido do usuário em 21/12/2026):**
  - Documentar no Figma todos os estados de cada periférico, inclusive os que o app já tem, os do mouse e os do teclado, como base para implementá-los depois.
  - Um único texto por estado, igual no Figma e no app, e igual entre periféricos quando o estado é o mesmo.
  - Textos curtos, de 1 ou 2 palavras, sem "·" separando duas informações e sem tom de texto gerado ("Fora da base" em vez de "Ligado · Fora da base").
- **Decisão do usuário (21/12/2026): dois níveis de detalhe.**
  - **Geral (cabeçalho das visões e cartão da Home):** o mesmo conjunto de estados para todos os periféricos sem fio (headset e mouse); o teclado com fio usa só os que se aplicam.
  - **Detalhado (Configurações do dispositivo, na área que descreve a conexão e a bateria):** cada periférico mostra o que a leitura dele oferece, como base, carregamento e tipo de receptor. Mesmo detalhado, cada valor segue curto e sem "·".
- **Estados gerais (aceitos pelo usuário em 21/12/2026; inglês aprovado):**

  | Situação                                              | Antes                                                                                                    | pt-BR                | Inglês                |
  | ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------- | -------------------- | --------------------- |
  | Aparelho ligado e respondendo                         | "Ligado · Fora da base" e "Headset conectado" (A50); "Mouse conectado" (DEX); "Teclado conectado" (VATA) | **Conectado**        | **Connected**         |
  | Aparelho carregando                                   | "Na base" (A50)                                                                                          | **Carregando**       | **Charging**          |
  | Receptor ligado, aparelho desligado                   | "Desligado" (A50)                                                                                        | **Desligado**        | **Off**               |
  | Receptor ligado, aparelho sem resposta ou sem leitura | "Desconhecido" (A50); "Sem sinal" (DEX)                                                                  | **Sem resposta**     | **Not responding**    |
  | Receptor ou aparelho fora do PC                       | "Desconectado" e "Mouse desconectado"                                                                    | **Desconectado**     | **Disconnected**      |
  | Tipo de conexão (Home)                                | "Sem fio" e "USB"                                                                                        | **Sem Fio**, **USB** | **Wireless**, **USB** |
  - A50: mostrar **Carregando** apenas com carga confirmada. Se estiver na base e respondendo sem carregar, usar **Conectado** e detalhar **Na base** nas Configurações. Se apenas a base responder, usar **Sem resposta** para o headset na Home e no cabeçalho.
  - Mouse: **Desligado** e **Carregando** só depois que a bancada comprovar que a leitura distingue o receptor do mouse respondendo e o sono (`LOGITECH_DEX.md`, "Depende de validação"); até lá, **Conectado**, **Sem resposta** e **Desconectado**.

- **Detalhe nas Configurações (aprovado):**

  | Periférico     | Linha                                    | pt-BR                                                          | Inglês                                                |
  | -------------- | ---------------------------------------- | -------------------------------------------------------------- | ----------------------------------------------------- |
  | Headset (A50)  | Base                                     | **Conectada**, **Desconectada**                                | **Connected**, **Disconnected**                       |
  | Headset (A50)  | Headset                                  | **Fora da base**, **Na base**, **Desligado**, **Sem resposta** | **Undocked**, **Docked**, **Off**, **Not responding** |
  | Headset (A50)  | Carregamento                             | **Carregando**, **Descarregando**, **Sem leitura**             | **Charging**, **Discharging**, **No reading**         |
  | Mouse (DEX)    | Conexão                                  | **Receptor USB**, **Cabo USB**                                 | **USB receiver**, **USB cable**                       |
  | Mouse (DEX)    | Receptor                                 | **Conectado**, **Desconectado**                                | **Connected**, **Disconnected**                       |
  | Mouse (DEX)    | Mouse (hoje "Respondendo" e "Sem sinal") | **Conectado**, **Sem resposta**                                | **Connected**, **Not responding**                     |
  | Teclado (VATA) | Conexão                                  | **USB** (sem detalhe extra hoje)                               | **USB**                                               |

- **Estados da iluminação do teclado (visão Iluminação):**

  | Situação                        | Antes                                                                                                       | pt-BR                   | Inglês             |
  | ------------------------------- | ----------------------------------------------------------------------------------------------------------- | ----------------------- | ------------------ |
  | Iluminação acesa                | "Ligada"                                                                                                    | **Ligada**              | **On**             |
  | Iluminação apagada              | "Apagada"                                                                                                   | **Apagada**             | **Off**            |
  | Estado não lido ou desconhecido | "Estado desconhecido", "Estado da iluminação desconhecido", "Iluminação ainda não lida."                    | **Sem leitura**         | **No reading**     |
  | Lendo                           | "Lendo a iluminação…"                                                                                       | **Lendo…**              | **Reading…**       |
  | Aplicando                       | "Aplicando a alteração no teclado…"                                                                         | **Aplicando…**          | **Applying…**      |
  | Aguardando a confirmação        | "Aguardando confirmação"                                                                                    | **Aguardando**          | **Pending**        |
  | Alteração confirmada            | "Confirmado"                                                                                                | **Confirmado**          | **Confirmed**      |
  | Alteração recusada              | "Falha de aplicação"                                                                                        | **Não aplicado**        | **Not applied**    |
  | Efeito sem prévia               | "Sem modelo visual", "Sem modelo visual para este efeito"                                                   | **Sem prévia**          | **No preview**     |
  | Efeito não reconhecido          | "Efeito desconhecido"                                                                                       | **Efeito desconhecido** | **Unknown effect** |
  | Ainda não validado em bancada   | "Em validação", "Leitura em validação", "Cor em validação para este efeito.", "Sentido físico em validação" | **Em validação**        | **Unverified**     |

- **Textos comuns aos três:**

  | Situação                           | Antes                                                                        | pt-BR                | Inglês            |
  | ---------------------------------- | ---------------------------------------------------------------------------- | -------------------- | ----------------- |
  | Conexão incerta                    | "Conexão desconhecida"                                                       | **Desconhecida**     | **Unknown**       |
  | Só a base responde (Configurações) | "Base USB conectada"                                                         | **Apenas base**      | **Base only**     |
  | Valor que não pode ser lido        | "Não disponível" (A50 e DEX) / "Indisponível" (VATA) / "Editor indisponível" | **Indisponível**     | **Unavailable**   |
  | Controle só de leitura             | "Somente leitura"                                                            | **Só leitura**       | **Read-only**     |
  | Leitura antiga                     | "Último valor · HH:MM"                                                       | **Leitura: HH:MM**   | **Read: HH:MM**   |
  | Bateria com falha                  | "Falha ao ler a bateria"                                                     | **Falha na leitura** | **Read failed**   |
  | Bateria sem leitura                | "Bateria indisponível" / "Bateria desconhecida" / "Sem indicação"            | **Sem leitura**      | **No reading**    |
  | Sem permissão                      | "Sem permissão de acesso"                                                    | **Sem permissão**    | **No permission** |
  | Identidade não confirmada          | "Identificação inconclusiva"                                                 | **Não identificado** | **Unidentified**  |
  | Não suportado                      | "Dispositivo não suportado"                                                  | **Sem suporte**      | **Unsupported**   |
  | Rodapé da simulação                | "Dados simulados" (componente da página 02) / "Dados de demonstração"        | **Demonstração**     | **Demo data**     |

- **Avisos e controles.** Os rótulos curtos identificam o estado. As frases explicam a causa ou orientam a próxima ação. Em Configurações, usar Base / Base station, Headset / Headset, Carregamento / Charging status, Conexão / Connection, Receptor / Receiver e Mouse / Mouse.

  | Contexto                          | pt-BR                                         | Inglês                                       |
  | --------------------------------- | --------------------------------------------- | -------------------------------------------- |
  | Perfil do DEX                     | Em uso                                        | In use                                       |
  | Dispositivo indisponível          | Dispositivo indisponível.                     | Device unavailable.                          |
  | Dados do A50 ou valor em consulta | Carregando dados…                             | Loading data…                                |
  | Acesso                            | Sem permissão para acessar o dispositivo.     | Permission to access the device was denied.  |
  | Identidade                        | Conexão não identificada.                     | Unidentified connection.                     |
  | Validação                         | Operação em validação.                        | Operation under review.                      |
  | Sessão                            | Indisponível nesta sessão.                    | Unavailable in this session.                 |
  | Comunicação                       | Falha ao ler o dispositivo.                   | Could not read the device.                   |
  | Segurança                         | Operação bloqueada por segurança.             | Operation blocked for safety.                |
  | Firmware                          | Firmware não validado para esta operação.     | Firmware unverified for this operation.      |
  | Ajuste                            | A leitura não confirmou o ajuste.             | The reading did not confirm the change.      |
  | Medidor                           | Aguardando o microfone…                       | Waiting for the microphone…                  |
  | Medição ativa                     | O medidor está usando o microfone.            | The meter is using the microphone.           |
  | Ganho                             | Ganho externo acima de 100%.                  | External gain exceeds 100%.                  |
  | Balanço                           | Ajuste externo de volume desativou o balanço. | An external volume change disabled balance.  |
  | Modo                              | O modo ativo difere do modo salvo.            | The active mode differs from the saved mode. |
  | Envio                             | Envio suspenso nas preferências globais.      | Sending paused in global settings.           |

- **VATA PRO — leitura e identificação.** As chaves correspondem a `src/features/vata/model.ts`. Uma leitura real confirmada e uma identidade compatível dispensam aviso. Manter “Ler novamente” / “Read again” apenas quando a tela permitir nova tentativa.

  | Situação                                            | pt-BR                                                                            | Inglês                                                                       |
  | --------------------------------------------------- | -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
  | Prévia alternativa                                  | Combinação indisponível. A prévia usa {nome}.                                    | Combination unavailable. Preview uses {name}.                                |
  | Cor inválida                                        | Use seis dígitos hexadecimais, como #FF0000.                                     | Use six hexadecimal digits, such as #FF0000.                                 |
  | Valor fora dos limites                              | O valor está fora da faixa documentada.                                          | The value is outside the documented range.                                   |
  | disabled                                            | Leitura da iluminação desativada nesta versão.                                   | Lighting readings are disabled in this version.                              |
  | idle                                                | A iluminação ainda não foi lida.                                                 | Lighting has not been read yet.                                              |
  | reading                                             | Lendo…                                                                           | Reading…                                                                     |
  | safety_unavailable                                  | Leitura bloqueada por segurança.                                                 | Reading blocked for safety.                                                  |
  | in_use                                              | Outra instância do Alloy Engine está usando o teclado.                           | Another instance of Alloy Engine is using the keyboard.                      |
  | quarantined                                         | Alteração sem confirmação. Reconecte o teclado para ler ou alterar a iluminação. | Change unconfirmed. Reconnect the keyboard to read or change lighting.       |
  | confirmed (Dev)                                     | Leitura simulada com dados de bancada.                                           | Simulated reading using bench data.                                          |
  | timeout                                             | O teclado não respondeu a tempo.                                                 | The keyboard timed out.                                                      |
  | disconnected                                        | Teclado desconectado durante a leitura.                                          | Keyboard disconnected during the read.                                       |
  | permission_denied                                   | Sem permissão para ler a iluminação.                                             | Permission to read lighting was denied.                                      |
  | invalid_response, device_status                     | Resposta inesperada do teclado. Nenhum valor exibido.                            | Unexpected keyboard response. No values shown.                               |
  | unknown_slot                                        | Slot ativo desconhecido. Nenhum valor exibido.                                   | Unknown active slot. No values shown.                                        |
  | stale                                               | A conexão mudou durante a leitura.                                               | The connection changed during the read.                                      |
  | busy                                                | Outro programa está usando a interface de iluminação.                            | Another app is using the lighting interface.                                 |
  | io                                                  | Falha de comunicação com o teclado.                                              | Keyboard communication failed.                                               |
  | Identidade — inconclusive                           | Identificação inconclusiva. Leitura bloqueada.                                   | Identity uncertain. Reading blocked.                                         |
  | Identidade — incompatible_revision                  | Revisão USB incompatível. Leitura bloqueada.                                     | Incompatible USB revision. Reading blocked.                                  |
  | Identidade — incompatible_interface                 | Interface USB incompatível. Leitura bloqueada.                                   | Incompatible USB interface. Reading blocked.                                 |
  | Identidade — incompatible_descriptor                | Descritor HID incompatível. Leitura bloqueada.                                   | Incompatible HID descriptor. Reading blocked.                                |
  | Identidade — disconnected                           | Dispositivo indisponível.                                                        | Device unavailable.                                                          |
  | Identidade — access_unavailable                     | Sem permissão para ler a iluminação. Acesso físico aguarda aprovação.            | Permission to read lighting was denied. Hardware access is pending approval. |
  | Identidade — ambiguous                              | Deixe apenas um teclado compatível conectado para liberar a leitura.             | Keep only one compatible keyboard connected to enable reading.               |
  | Configurações — ambiguous                           | Não foi possível distinguir os teclados conectados.                              | Could not tell the connected keyboards apart.                                |
  | Configurações — disconnected                        | Dados da última conexão verificada.                                              | Data from the last verified connection.                                      |
  | Configurações — demais incompatibilidades ou dúvida | Identificação inconclusiva ou incompatível.                                      | Identity uncertain or incompatible.                                          |

- **VATA PRO — recusas de alteração.** Mostrar “Nada foi enviado.” / “Nothing was sent.” uma vez no aviso das 22 recusas que já trazem essa garantia. Preservar as exceções `no_restore` e `quarantined`. Quando a leitura retornar `refused`, usar o mesmo motivo.

  | Motivo             | pt-BR                                                    | Inglês                                                  |
  | ------------------ | -------------------------------------------------------- | ------------------------------------------------------- |
  | unreadable         | Falha ao ler o estado do teclado.                        | Could not read the keyboard state.                      |
  | stale              | O estado mudou. A iluminação será lida novamente.        | The state changed. Lighting will be read again.         |
  | slot               | Alteração disponível apenas no perfil 1.                 | Changes are available only in profile 1.                |
  | unknown_effect     | Alterações não validadas para o efeito atual.            | Changes are unverified for the current effect.          |
  | not_permitted      | Alteração indisponível para este efeito.                 | Change unavailable for this effect.                     |
  | out_of_domain      | Valor indisponível para este efeito.                     | Value unavailable for this effect.                      |
  | no_change          | O teclado já usa esse valor.                             | The keyboard already uses this value.                   |
  | color_flag         | Alterações não validadas para este modo de cor.          | Changes are unverified for this color mode.             |
  | identity           | O teclado não corresponde à unidade validada.            | The keyboard does not match the verified unit.          |
  | unavailable        | Dispositivo indisponível.                                | Device unavailable.                                     |
  | ambiguous          | Há mais de um teclado compatível conectado.              | Multiple compatible keyboards are connected.            |
  | busy               | Outra operação está usando o teclado.                    | Another operation is using the keyboard.                |
  | rate_limited       | Limite de alterações atingido. Aguarde um instante.      | Change limit reached. Wait a moment.                    |
  | no_session         | É preciso uma sessão local ativa.                        | An active local session is required.                    |
  | environment        | O auxiliar de acesso recusou o ambiente de execução.     | The access helper rejected the runtime environment.     |
  | usage              | Pedido inválido para o auxiliar de acesso.               | Invalid request to the access helper.                   |
  | no_restore         | Sem brilho anterior confirmado. Escolha um nível.        | No verified previous brightness. Choose a level.        |
  | lighting_off       | Ligue a iluminação para alterar.                         | Turn on lighting to make changes.                       |
  | safety_unavailable | Verificação de segurança indisponível.                   | Safety check unavailable.                               |
  | in_use             | Outra instância do Alloy Engine está usando o teclado.   | Another instance of Alloy Engine is using the keyboard. |
  | quarantined        | Alteração anterior sem confirmação. Reconecte o teclado. | Previous change unconfirmed. Reconnect the keyboard.    |
  | record             | Falha ao gravar o registro de segurança.                 | Could not save the safety record.                       |
  | helper_unavailable | Auxiliar de acesso ao teclado não instalado.             | Keyboard access helper is not installed.                |
  | pending            | Outra alteração está em andamento.                       | Another change is in progress.                          |

- **VATA PRO — resultado da alteração.** Usar “Sem confirmação” / “Unconfirmed” quando o resultado for incerto. Nesse caso, a alteração pode ter chegado ao teclado. Reservar “Não aplicado” / “Not applied” para recusas confirmadas. O app não mostra aviso de sucesso na confirmação real.

  | Resultado       | pt-BR                                           | Inglês                                          |
  | --------------- | ----------------------------------------------- | ----------------------------------------------- |
  | confirmed (Dev) | Alteração simulada. O teclado não foi alterado. | Simulated change. The keyboard was unchanged.   |
  | transport       | Falha de comunicação durante a alteração.       | Communication failed during the change.         |
  | response        | Resposta inesperada durante a alteração.        | Unexpected response during the change.          |
  | device_status   | O teclado recusou parte da alteração.           | The keyboard rejected part of the change.       |
  | readback        | Falha ao reler o teclado após a alteração.      | Could not read the keyboard after the change.   |
  | mismatch        | A leitura difere do ajuste solicitado.          | The reading differs from the requested setting. |
  | interrupted     | Alteração interrompida.                         | Change interrupted.                             |

- **Notificações da REF-026:** manter “Bateria baixa” / “Low battery”, “Dispositivo conectado” / “Device connected”, “Dispositivo desconectado” / “Device disconnected” e “Erro de comunicação” / “Communication error”.

- **Pranchas no Figma (página 06, temas claro e escuro, pt-BR e inglês):** [A50](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=826-31958), [VATA PRO](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=826-32201), [recusas e resultados do VATA](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=826-32729), [DEX](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=826-32606) e [estados comuns](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=826-33012). As páginas 02, 03 e 06 usam os rótulos revisados nos componentes e nos exemplos de tela.

- **Home após aprovação visual.** A [grade e a lista](../DESIGN_SYSTEM.md#grade-e-lista-da-home) seguem a ordem ícone → estado → tipo de conexão → bateria. O ajuste de espaçamento abrangeu 84 variantes conectadas de `Device Card` e `Device List Item` no [Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy?node-id=2-6069). São 4 px dentro do grupo de conexão e 12 px até a bateria. No app, o ícone de conexão ativa usa o azul da bateria e só a linha de estado dos cartões usa iniciais maiúsculas nos dois idiomas. Os textos das tabelas representam os rótulos compartilhados. Por exemplo, “Sem resposta” aparece como “Sem Resposta” na Home.
- **Inventário e A50.** A [Home](../HOME_SPEC.md#estados-do-inventário-ref-055) preserva a REF-024 e distingue conexão desconhecida de desconexão confirmada. O inventário fornece `batteryPower` sem nova operação no aparelho. A contagem inclui o fone quando responde, inclusive durante a carga. Em [Configurações do A50](../ASTRO_A50.md), distinguir “Sem fio” de “Apenas base” e separar posição de carregamento.
- **VATA PRO.** A confirmação real permanece silenciosa (REF-038). Distinguir recusa de resultado incerto. Os rótulos de confirmação da prancha continuam disponíveis para o protótipo.
- **Validação local com dados simulados.** Em `6e5e5b5`, o preview de demonstração abriu e os 240 testes de frontend e infraestrutura passaram (133 gerais e 107 DOM). Ao longo do PR, passaram 349 testes Rust, com 16 ignorados, além das verificações de contratos, tipos, lint, formatação, Clippy e build Tauri sem pacote. A inspeção visual usou Chromium (360, 760 e 1024 px) e WebKitGTK nos dois temas e idiomas. Não houve ensaio físico. Ver [roteiro de reprodução](../TESTING.md#ref-055).
- **Limite da revisão.** A quinta rodada do DuoForge aprovou `5798fd5`. Os ajustes posteriores de cor (`4a96c6f`) e capitalização (`6e5e5b5`) ficaram fora dessa revisão. O DEX segue restrito ao Figma.
- **Critérios de aceite:**
  - Cada estado geral tem um texto só, igual no Figma, no app e entre periféricos; o detalhe de cada aparelho fica nas Configurações.
  - Os rótulos usam até duas palavras, com exceções como “Fora da base” e “Falha na leitura”. Nenhum usa “·” para juntar informações.
  - Todo estado que o app mostra está desenhado no Figma, nos dois temas.
  - Os dois idiomas são revisados juntos.
- **Dependências e referências:** REF-024 (cartão desconectado), REF-035/036 (cabeçalho global), REF-044 (textos fixos), REF-026, REF-013/017 e REF-015 (estados só no Figma), REF-048/050 (mouse), `src/lib/i18n.ts`, `src/features/astro/header-status.tsx`, `src/features/home/device-card.tsx`, `src/features/astro/page.tsx`, `src/features/astro/controls.tsx`, `src/features/vata/page.tsx` e `src/features/vata/model.ts`.
- **Justificativa:** Antes da REF-055, o Figma cobria poucos estados e o mesmo estado aparecia com textos diferentes entre telas.
- **Evidência:** Levantamento de 21/12/2026 no código e no Figma (páginas 02, 03, 05 e 06, incluindo as consultas específicas do teclado e do mouse); pedido do usuário por voz em 21/12/2026.

### REF-056 — Ativar e editar o slot do A50 com um único clique

- **Área:** A50 → Equalizador → Presets e Memória do headset.
- **Observação:** Ao ativar os três slots pelo menu, o usuário ouviu a troca, mas o editor continuou mostrando o preset ASTRO (+6, −5, 0, +7, +7 dB). Esperava editar o que estava ouvindo. Só após orientação descobriu que precisava clicar no cartão do slot para carregar suas bandas. A primeira tentativa de ajustar o ganho ficou inconclusiva.
- **Proposta do usuário (22/12/2026):** Ao clicar no cartão, ouvir e editar o mesmo slot em uma única ação. Eliminar a etapa separada “Ativar slot”. Manter “Aplicar ao slot” como opção extra no menu dos presets.
- **Conflito com a especificação vigente:** A REF-013/017 e o ASTRO_A50.md separam seleção e ativação e permitem editar um slot fora de uso. Revisar o fluxo no Figma antes de alterar esse comportamento. A mudança também afeta o passo 7 do roteiro de bancada.
- **Critérios de aceite propostos:**
  - Um clique no cartão ativa o slot e abre suas bandas no editor. Se já estiver em uso, basta abrir suas bandas. A troca não grava nada na memória permanente.
  - O editor só permite alterar um slot confirmado como “Em uso”. Se a ativação falhar, a interface informa a falha e impede edições no destino incorreto.
  - Ao trocar pelo botão do headset durante a edição de um slot, o editor acompanha o slot confirmado e preserva as alterações pendentes de cada slot.
  - “Aplicar ao slot” copia as bandas para o slot em uso sem renomeá-lo. Abrir o menu ou selecionar um cartão não aplica um preset.
- **Decisão (22/12/2026):** O usuário manteve “Ativar slot” no menu, desabilitado no slot já em uso; a ação faz o mesmo que clicar no cartão. [Protótipo no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=867-52234). O destino de “Aplicar ao slot” e a troca pelo botão do headset seguem os itens 2 e 3 da prancha. Os dois, e o descarte descrito abaixo, foram apresentados no pedido de merge, que o usuário aprovou sem pedir mudanças.
- **Edição durante a troca pelo botão:** Antes, uma edição ainda não enviada era reenviada ao slot anterior. Agora ela não é enviada, porque aquele slot saiu de uso, e a tela avisa. O que o headset já havia confirmado continua no slot anterior.
- **Evidência:** Bancada do PR #77, passo 2, em 22/12/2026. Ver REF-013 e REF-017.
- **Status:** Concluída (22/12/2026, PR #86). Merge aprovado pelo usuário, com o ensaio no A50 deixado para depois. Validada no WebKitGTK e no Hyprland do usuário, com headset simulado. **Pendente:** o [roteiro no A50](../TESTING.md#roteiro-para-o-a50). [Validação](../TESTING.md#ref-056--ativar-e-editar-o-slot-com-um-clique).

### REF-057 — Listar os slots e os ajustes pendentes juntos em “Gravar no headset”

- **Área:** A50 → Equalizador → Memória do headset → Gravar no headset.
- **Observação:** Ao gravar o slot 03, o diálogo destacou “Retorno de voz” com um marcador e relegou o aviso do slot 01 a um parágrafo menor. Isso dificulta conferir todas as alterações antes de confirmar.
- **Proposta:** Usar uma única lista para as alterações adicionais. Cada slot pendente recebe um item próprio com o mesmo destaque visual de “Retorno de voz”.
- **Critérios de aceite:**
  - Cada ajuste e cada slot adicional aparece uma vez, com o mesmo marcador, alinhamento e hierarquia de título, inclusive quando há apenas slots pendentes.
  - O texto de cada item distingue o que será gravado do que pode ser gravado junto. A introdução da lista preserva essa distinção.
  - No cenário da bancada, “Retorno de voz” mostra 1% atual e 0% gravado. “Slot 01” informa que as alterações podem ser gravadas junto com o slot 03.
  - Validar a leitura da lista e o acesso a “Cancelar” e “Gravar tudo” com vários itens, nos dois temas e idiomas.
- **Evidência:** Captura e sugestão do usuário durante o passo 7 do PR #77, em 22/12/2026. Ver REF-013 e REF-017.
- **Decisão visual:** [Protótipo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=867-53342) aprovado pelo usuário em 22/12/2026. Ajustes primeiro ("Será gravado"), depois os slots ("Pode ser gravado junto com o slot NN"). O "pode" vem do ensaio único da bancada. Com quatro itens ou mais, só a lista rola, e **Cancelar** e **Gravar tudo** ficam à vista. Os espaçamentos do diálogo não mudaram.
- **Status:** Concluída (22/12/2026, PR #85). Merge aprovado pelo usuário. Validada no WebKitGTK e no Hyprland do usuário, com headset simulado, sem ensaio no aparelho. Pendência à parte já resolvida: a simulação gravava só o slot pedido, e o headset gravou também o slot 01 na bancada; hoje a simulação também grava todos os slots. Ver a [validação](../TESTING.md#ref-057--lista-única-em-gravar-no-headset).

### REF-058 — Gravar os ajustes do headset sem editar o Equalizador

- **Área:** A50 → Controles e memória do headset.
- **Observação:** O Retorno de voz muda na hora, mas o PR #77 só habilita a gravação quando há alteração no slot selecionado. O comando de gravação do headset é global. Sensibilidade e silêncio do microfone no PipeWire ficam fora dessa operação.
- **Decisão (22/12/2026):** O usuário escolheu a gravação automática, alguns segundos depois da última mudança e só sem slot pendente. Com slot pendente, a gravação é pelo botão do Equalizador. Ele aprovou o [protótipo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=867-53687), que substitui a preferência anterior de não haver botão em Controles: há botão só depois de uma falha ou para uma pendência encontrada ao abrir ou reconectar.
- **Regra:** Retorno de voz, Noise Gate e Volume dos alertas são gravados 5 segundos depois da última mudança. Com slot alterado, prévia de preset ou qualquer pendência que não foi feita no Alloy nesta conexão, nada é gravado sozinho. [Regras completas](../ASTRO_A50.md#gravação-dos-ajustes-do-headset).
- **Escolhas da implementação, para o usuário avaliar:** Segurar um controle ou deixar a lista do Noise Gate aberta adia a gravação. Durante a gravação, "Gravando…" aparece nas duas telas, porque os ajustes ficam travados nas duas. Na janela de 360 px, o estado fica abaixo do título, porque os dois não cabem na mesma linha com o tamanho de texto atual.
- **Decisão (23/12/2026):** Se o headset é desligado antes da gravação e volta com o mesmo ajuste ainda não gravado, o Alloy o grava 5 segundos depois. O usuário aprovou depois do passo 6 do ensaio. Nunca com slot alterado, e só na mesma conexão da base. Implementada no PR #91 e aprovada no [teste próprio no A50](../TESTING.md#retomada-da-gravação-quando-o-headset-volta), em 23/12/2026.
- **Evidência:** Dúvida durante o passo 7 do PR #77 em 22/12/2026, condição de habilitação em `memory.tsx` e bancada da REF-013.
- **Status:** Concluída (23/12/2026, PR #88). Merge aprovado pelo usuário. Validada com headset simulado. No [ensaio no A50](../TESTING.md#ensaio-da-gravação-automática-no-a50), em 23/12/2026, sete dos oito passos passaram, com cinco gravações confirmadas e o headset igual ao backup no fim. O passo 6 não passou como estava escrito: o ajuste não gravado sobreviveu a desligar só o headset, e o texto do app foi corrigido. A retomada quando o headset volta, decidida depois, está no PR #91. [Validação](../TESTING.md#ref-058--gravar-os-ajustes-do-headset-sozinho).

### REF-060 — Ouvir o preset ao selecioná-lo na biblioteca do A50

- **Bancada de 22/12/2026, passo 7:** Após trocar de slot pelo botão do A50 durante a prévia, o preset anterior mantinha os três pontos até um clique fora da linha. Corrigido o foco residual do clique. A opção permanece visível por seleção, ponteiro sobre o item, navegação por teclado, menu aberto e em telas sem hover. [Reprodução e validação](../TESTING.md#ref-060--troca-pelo-botão-do-headset).
- **Achados da [bancada física](../TESTING.md#ref-060--bancada-física-da-prévia) em 22/12/2026:**
  - Criar ou duplicar selecionava a nova entrada, mas exigia outro clique para ouvir. Corrigido, também em **Importar**: o novo preset toca como num clique.
  - Após “Restaurar slot 02”, e ao voltar de Controles, PRO continuava selecionado apesar do fim da prévia. Corrigido: o editor abre o slot em uso, com o ganho pendente. Vale também quando a janela oculta encerra a prévia. Um preset que não tocava continua aberto.
  - Reconectar a base com o Alloy aberto bloqueava a conexão 1 a 2 segundos após a enumeração e impedia a recuperação da prévia. Corrigido com uma espera de 20 segundos após a enumeração antes da primeira consulta, sem mudar o bloqueio. Confirmado no A50 em 22/12/2026; 5 segundos não bastaram.
  - **Melhoria proposta:** indicar na tela a espera de 20 segundos após reconectar a base. Aprovada em 23/12/2026 e registrada como REF-064.
  - Estalos nas trocas, em deslocamentos grandes no Avançado e ao encerrar: não são causados só pela prévia. Em 23/12/2026, ocorreram também na main `27ed460`, sem ela, em trocas de slot e numa edição ao vivo. O usuário acha que vêm do próprio fone, o que não está comprovado; falta apertar o botão do headset com o Alloy fechado. Não seguram o PR #87.
  - Leve atraso nas trocas: não medido.
- **Área:** A50 → Equalizador → Presets.
- **Observação:** No PR #77, selecionar um preset atualiza o editor. Para ouvir a diferença, o usuário precisa aplicar as bandas ao slot em uso. Em 22/12/2026, pediu para comparar os presets pelo som com um clique.
- **Proposta:** Selecionar um preset inicia a pré-escuta. Manter “Aplicar ao slot” como ação explícita para ficar com a edição. A gravação permanente continua separada.
- **Conflito e investigação:** O ASTRO_A50.md separa biblioteca e memória. A bancada confirmou o efeito audível no canal Jogo ao editar o slot em uso. Investigar se é possível ouvir um preset sem alterar esse slot. Se for necessária uma edição temporária, avaliar a reversão e a proteção das edições pendentes antes de aprovar o fluxo. Ver REF-047, REF-056 e REF-058.
- **Critérios de aceite propostos:**
  - Ao alternar entre presets com equalizações distintas, o usuário ouve a mudança no canal Jogo sem escolher um slot nem acionar “Aplicar ao slot”.
  - Ao passar de ASTRO para PRO, o som e as bandas do editor acompanham o novo preset. Ajustar uma banda durante a pré-escuta muda o som imediatamente.
  - Identificar qual preset está sendo ouvido e distinguir a pré-escuta da aplicação ao slot e da gravação permanente. Avaliar o rótulo “Em prévia” no protótipo.
  - Encerrar a pré-escuta sem aplicar preserva a equalização anterior, inclusive edições ainda não gravadas. A comparação não dispara gravação permanente.
  - Se a pré-escuta estiver indisponível, o editor deixa isso claro. Validar também troca pelo botão do headset, suspensão e interrupção da comunicação.
- **Decisão (22/12/2026):** O usuário aprovou o [protótipo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=867-54523). O headset só toca o que está em um slot, então a prévia ocupa o slot em uso, sem gravar, e devolve as bandas ao terminar, inclusive ao sair da tela e ao fechar o Alloy. Essa escrita ao fechar é uma exceção registrada no [ASTRO_A50.md](../ASTRO_A50.md#prévia-do-preset). Em 22/12/2026, depois da bancada, o usuário decidiu manter a devolução ao fechar ou sair do Equalizador e registrar a exceção no [AGENTS.md](../AGENTS.md).
- **Escolhas da implementação, para o usuário avaliar:** Minimizar a janela ou abrir as Configurações também encerra a prévia. Abrir a tela ou editar um preset sem clicar nele não inicia a prévia. Depois de uma queda, a gravação e uma nova prévia esperam **Restaurar slot** ou uma edição naquele slot.
- **Status:** Concluída (23/12/2026, PR #87). Merge aprovado pelo usuário depois da [bancada](../TESTING.md#ref-060--bancada-física-da-prévia) e da [repetição no A50](../TESTING.md#ref-060--repetição-no-a50), que passou nos seis passos sem gravação permanente. À parte: os estalos, também presentes sem a prévia, e o aviso da espera de 20 segundos (REF-064). [Validação](../TESTING.md#ref-060--ouvir-o-preset-com-um-clique).

### REF-063 — Reduzir os estalos ao mudar a equalização do A50

- **Área:** A50 → Equalizador, prévia, "Aplicar ao slot" e troca de slot.
- **Observação do usuário (23/12/2026):** O headset estala quando a equalização muda, com e sem a prévia. Pediu uma solução, se houver.
- **O que o código mostrava:** Um preset ia ao headset em até seis comandos, os ganhos primeiro e depois cada banda, com misturas das duas equalizações no meio. Entre um comando e o seguinte havia duas leituras integrais, 64 consultas. A troca de slot é um comando só.
- **Hipóteses, sem prova:** o headset troca o filtro sem suavizar, e cada comando audível pode estalar. Por isso, menos mudanças audíveis dariam menos estalos.
- **Implementação:** Uma leitura integral entre comandos, em vez de duas, com a releitura mantida depois de cada escrita. Centro e largura mudam com a banda em 0 dB quando isso reduz as mudanças audíveis. O ajuste ao vivo de uma banda não passa por 0 dB.
- **Limites:** O slot passa um instante com parte das bandas em 0 dB. Não muda a troca de slot, pelo Alloy ou pelo botão, nem o tamanho do salto numa edição. Um preset pode levar um comando a mais.
- **Critérios de aceite:**
  - Entre os presets de fábrica, o som muda no máximo duas vezes por troca.
  - Toda escrita continua confirmada por releitura, sem reenvio, e uma mudança externa interrompe o lote.
  - A [comparação de ouvido no A50](../TESTING.md#ref-063--estalos-ao-mudar-a-equalização) mostra menos estalos por troca de preset do que a ordem anterior.
- **Status:** Concluída (23/12/2026, PR #92). Merge aprovado pelo usuário. Na [comparação de ouvido no A50](../TESTING.md#resultado-no-a50--23122026), às cegas, a ordem nova estalou menos nas cinco rodadas; o usuário descartou medir pelo microfone do headset. O botão do headset, com o Alloy fechado, estala com som e não em silêncio: esse estalo continua, fora do alcance do Alloy. Reduzir o volume durante a troca de slot pelo Alloy é uma possibilidade, não implementada.

### REF-064 — Avisar que o A50 está conectando

- **Área:** A50 → Home, Controles, Equalizador e Configurações.
- **Observação:** Depois de conectar a base, o Alloy espera 20 segundos para fazer a primeira leitura (REF-060). Nesse intervalo, a tela mostrava "Sem resposta" e "Indisponível", como se houvesse uma falha.
- **Decisão (23/12/2026):** O usuário aprovou o [protótipo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=913-55678), depois de pedir que "Sem fio" saísse do cartão da Home quando não há conexão com o headset.
- **Regra:**
  - "Conectando…" aparece até a primeira leitura, sem contagem nem notificação. Com o headset desligado, passa a "Desligado". "Sem resposta" fica só para uma falha.
  - Só os ajustes do headset esperam. Volumes, balanço, microfone, presets e editor continuam livres.
  - Os slots mostram "—" e são lidos sozinhos quando a base responde. **Ler memória** não aparece durante a espera.
  - Na Home, o tipo de conexão só acompanha "Conectado" e "Carregando".
  - O aviso não aparece se a base já estava conectada havia mais de 20 segundos, nem numa conexão bloqueada por segurança.
- **Limites:** A espera continua a mesma. Nada novo é enviado ao headset.
- **Critérios de aceite:**
  - Ao reconectar a base com o Alloy aberto, todas as telas do A50 mostram "Conectando…" e nenhuma mostra "Sem resposta" ou "Indisponível nesta sessão" para os ajustes do headset.
  - Depois da espera, o estado, os ajustes e os slots aparecem sem clique.
- **Status:** Concluída (23/12/2026, PR #100). Protótipo e merge aprovados pelo usuário. O aviso passou no [ensaio no A50](../TESTING.md#resultado-do-aviso-no-a50--23122026), sem gravação; os pontos sem registro no aparelho estão listados ali.

### REF-065 — Editar dispositivo: nome e desenho Alloy Core de cada periférico

- **Data:** 23/12/2026
- **Status:** Concluída (24/12/2026, merge do PR #108, autorizado pelo usuário). Protótipo, prancha complementar e desenho petróleo como imagem inicial aprovados pelo usuário em 24/12/2026.
- **Área:** Configurações do headset, do mouse e do teclado; Home em grade e em lista
- **Categoria:** Prototipação e Design System, com implementação
- **Conjunto:** esta entrada é a base. A [REF-066](#ref-066--imagem-personalizada-do-periférico-importar-guardar-e-remover) acrescenta a imagem do usuário, e a [REF-067](#ref-067--enquadrar-a-imagem-personalizada-escala-rotação-e-posição), o enquadramento.
- **Comportamento anterior:** O lápis ao lado do nome, nas Configurações, abre **Editar nome**. A imagem é fixa por modelo (`src/lib/device-visuals.ts`): três ilustrações provisórias em WebP, iguais para todos.
- **Comportamento desejado:** Um botão de paleta no lugar do lápis abre a janela **Editar dispositivo**, onde o usuário troca o nome e escolhe a aparência, com prévia. O resultado vale nas Configurações e na Home, nos dois temas.

**Protótipo (Figma, página 03)**

- Fluxo principal: [Dispositivos · Edição de nome e aparência](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=652-49202), 30 quadros de edição (três aparelhos, dois temas, cinco estados) e um [quadro de comportamento](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=659-20791). É a referência.
- [Exploração — Edição de dispositivo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=606-6909): versão anterior, útil pelas regras escritas e pelas telas com a imagem salva. Usa o lápis; no fluxo principal ele virou paleta, que é o que vale.
- [Alloy Core · Matrizes do editor](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=652-49320), página 05: os 70 desenhos.

| Aparelho | Escuro, Alloy Core | Claro, Alloy Core | Restaurar (escuro / claro) |
| -------- | ------------------ | ----------------- | -------------------------- |
| Headset  | `658:20091`        | `658:26648`       | `658:21568` / `658:28006`  |
| Mouse    | `658:22078`        | `658:28516`       | `658:23159` / `658:29487`  |
| Teclado  | `658:23620`        | `658:29948`       | `658:25626` / `658:31642`  |

**Opções por aparelho**

| Aparelho | Acabamento | Conexão           | Outra opção                         | Combinações | Padrão inicial                      |
| -------- | ---------- | ----------------- | ----------------------------------- | ----------- | ----------------------------------- |
| Headset  | 7 cores    | Com fio / Sem fio | Microfone: Com / Sem microfone      | 28          | Petróleo, sem fio, com microfone    |
| Mouse    | 7 cores    | Com fio / Sem fio | nenhuma                             | 14          | Petróleo, sem fio                   |
| Teclado  | 7 cores    | Com fio / Sem fio | Formato: Compacto / Numérico        | 28          | Petróleo, com fio, bloco numérico   |

| Acabamento | Nome exibido               | Amostra no Figma |
| ---------- | -------------------------- | ---------------- |
| Petróleo   | Petróleo · Original        | `#0e444b`        |
| Verde      | Verde · Oliva mineral      | `#647451`        |
| Preto      | Preto · Titânio escovado   | `#383d46`        |
| Branco     | Branco · Cerâmica fosca    | `#e1e4e3`        |
| Azul       | Azul · Aço temperado       | `#3e6484`        |
| Vermelho   | Vermelho · Óxido acetinado | `#9e4d48`        |
| Amarelo    | Amarelo · Ocre anodizado   | `#c69a4e`        |

As cores são do desenho, não da interface: registrar as amostras no Foundations antes de usá-las no CSS.

**Regras**

- **Janela:** 896 × 690 px, raio 12, espaçamento interno 28 e intervalo 24. Controles à esquerda (380 px), prévia à direita (436 px, área de 396 × 332 e desenho de 263 × 263), ações no rodapé.
- **Botão de acesso:** 36 × 36 px, nome acessível e tooltip **Editar dispositivo**, após 250 ms. Some para um aparelho não reconhecido, como o lápis hoje (`personalizable`).
- **Rascunho:** abre com o estado salvo. Toda escolha muda a prévia na hora e nada fora da janela. **Confirmar** grava; **Cancelar**, o X e Esc descartam. O foco volta ao botão.
- **Durante a gravação:** **Confirmar**, **Cancelar**, o X e Esc não fazem nada até o resultado, como já ocorre com `busy` em `SettingsDialog`.
- **Nome:** mantém a regra atual (1 a 64 caracteres, uma linha, espaços externos aparados). A validação acontece no **Confirmar**, como hoje: o botão continua ativo e, com valor inválido, mostra o erro, leva o foco ao campo e não grava. O título da prévia acompanha cada tecla e termina em reticências quando não cabe; o campo e o valor salvo ficam completos.
- **Só aparência:** Conexão, Microfone e Formato mudam o desenho. Não alteram a conexão real, a bateria, o microfone, a iluminação, a prévia RGB nem as preferências Representação, Layout e Formato do teclado. Nada é enviado ao aparelho.
- **Restaurar padrão:** pede confirmação sobre o editor: "Restaurar padrão?" / "O nome e a aparência voltarão ao padrão inicial.", com **Confirmar** em vermelho. Cancelar ou Esc fecha só o aviso. Confirmar muda só o rascunho; a gravação acontece no **Confirmar** do editor. Substitui **Restaurar nome original**.
- **Tamanho no protótipo:** na grade, mouse 252 px, teclado 530 e headset 258; na lista, 74, 106 e 80; nas Configurações, 156, 326 e 142 (quadros quadrados, com margem em volta do desenho).
- **Desconectado:** continua com 38% de opacidade (REF-024), e uma falha de carga continua com **Imagem indisponível** (REF-045).

**Diretrizes de implementação**

- **Desenhos:** exportar as 70 matrizes em SVG, por script versionado que confira nomes e quantidade. São cerca de 1,2 MB sem compressão. Não gerar as cores por troca de paleta: comparando os SVGs exportados sem as cores, a geometria varia entre acabamentos no teclado e no headset com fio. Carregar só o desenho em uso.
- **Componente único:** `DeviceImage` passa a receber a aparência efetiva, usada na Home, nas Configurações e na prévia. `deviceVisuals` guarda o padrão de cada modelo.
- **Detecção de quadro em branco:** `blank()` acusa imagens com menos de 1% de pixels visíveis (10% até 24/12/2026, o que escondia o desenho do A50 num cartão pequeno). Medir os 70 desenhos, principalmente o headset sem microfone, e ajustar o critério se algum ficar perto do limite.
- **Persistência:** migração aditiva (009, se nenhuma outra entrar antes) em `device_preferences` e `model_preferences`, com a aparência em campo tipado e validado no núcleo. Sem escolha salva, vale o padrão inicial. Nome e aparência entram numa única transação, com a revisão existente.
- **Escopo:** `PreferenceOwner::of`, sem regra nova. O A50 e o VATA verificados não informam serial, então a escolha vale para o modelo e é compartilhada por unidades idênticas.
- **Restaurar padrões (Dados):** também remove a aparência; atualizar o texto da confirmação.
- **Exportação:** a aparência fica fora do JSON portátil v1, como as demais preferências por modelo. Incluí-la pede decisão própria.
- **Documentos a atualizar no mesmo PR:** DEVICE_UI_SPEC.md (Nome de exibição, topo das Configurações), DESIGN_SYSTEM.md (lápis, edição no título), DATA_MODEL.md, HOME_SPEC.md e CHANGELOG.md.

**Decisões**

1. **Imagem inicial.** No protótipo, o desenho Alloy Core petróleo substitui a ilustração atual de todos os aparelhos, e não há opção para mantê-la. Aprovado pelo usuário em 24/12/2026: o desenho petróleo substitui as três ilustrações provisórias.
2. **Tamanho nas Configurações.** O protótipo difere da REF-046 (125 px; 418 × 166 px no teclado). Mantidas as áreas da REF-046, com o desenho encaixado nelas, para os cartões não mudarem de lugar.
3. **Seletor Aparência.** A linha **Alloy Core / Imagem personalizada** só entra com a REF-066: até lá, teria uma única opção.
4. **Desenho inicial escolhido de propósito.** Guardado como ausência de escolha, igual a **Restaurar padrão**.

**Estados complementares no Figma (página 06, aprovados em 24/12/2026)**

A [prancha complementar](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=927-80598) cobre as REFs 065 a 067 nos dois temas, sem mudar os quadros da página 03:

- **Janela estreita:** com o app a 360 px, uma coluna de 328 px, prévia primeiro, conteúdo com rolagem e **Cancelar** e **Confirmar** sempre visíveis. **Restaurar padrão** vai para o fim do conteúdo. No seletor de aparência, **Imagem personalizada** ocupa a largura do próprio texto, com pelo menos 8 px de cada lado, e **Alloy Core** fica com o resto. Há um quadro com a altura mínima.
- **Nome inválido** e **falha ao salvar** usam os textos que o app já tem. A 360 px, a falha ao salvar fica na área fixa, logo acima de **Cancelar** e **Confirmar**, alinhada à esquerda e com quebra de linha.
- **Salvando…** aparece no **Confirmar** durante a gravação.
- **Foco pelo teclado** nas cores e **textos em inglês**, com tabela no fim da prancha.
- No tema claro, o texto de erro usa a cor do app (`--alloy-error`, `#b3263e`), não o token do Figma (`#ff4564`), menos legível.

Nos quadros claros do teclado, na página 03, o cartão Preferências aparece escuro atrás da janela e o título da visão quase some. Parece defeito do quadro; não reproduzir.

**Critérios de aceite**

- [x] A paleta abre **Editar dispositivo** nos três aparelhos, com só as opções da categoria.
- [x] Cada uma das 70 combinações mostra o desenho correspondente do Figma, nos dois temas.
- [x] A prévia acompanha nome e aparência; a Home e as Configurações só mudam depois de **Confirmar**, sem recarregar.
- [x] Cancelar, X e Esc não gravam nada. Esc no aviso de restauração mantém o editor e o rascunho.
- [ ] Nome e aparência persistem ao reiniciar, reconectar e trocar de porta USB. (Reinício conferido em demonstração; reconexão e troca de porta dependem dos aparelhos reais.)
- [x] Uma falha ao salvar mantém o rascunho e o estado anterior, sem gravação parcial.
- [x] Um nome inválido mostra o erro ao confirmar, recebe o foco e não grava. Durante a gravação, a janela não fecha.
- [x] Restaurar padrão só vale depois do **Confirmar** do editor e não afeta outro modelo.
- [x] Nenhuma opção gera comunicação com o aparelho nem muda preferências de hardware.
- [x] Tudo funciona só pelo teclado, com cor selecionada indicada também por marca e nome acessível.
- [x] Sem corte nem sobreposição a 360 px, em português e inglês.

**Testes**

- **Núcleo e banco (Rust):** aparência válida por modelo e recusa de combinação de outra categoria; migração da 008 com dados existentes; escopo por unidade e por modelo; conflito de revisão; nome e aparência na mesma transação; restauração do modo real sem tocar na demonstração.
- **Interface (`tests/dom/`):** opções por aparelho; rascunho, Cancelar, X e Esc; aviso de restauração; nome inválido com foco no campo; ações sem efeito durante a gravação; falha ao salvar; reflexo na grade, na lista e nas Configurações; aparelho não reconhecido sem o botão.
- **Desenhos:** teste que exige as 70 combinações, sem arquivo faltando ou sobrando, e passa cada uma pelo critério de quadro em branco.
- **WebKitGTK real:** três aparelhos simulados, dois temas, dois idiomas, larguras de 360, 1024 e 1440 px; várias aberturas seguidas, como na REF-045. Capturas para o usuário antes do merge.
- **No computador do usuário:** trocar a aparência do A50 e do VATA reais, reconectar e reiniciar. Não exige gravação no aparelho.

**Resultado:** [validação da REF-065](../TESTING.md#ref-065--editar-dispositivo).

**Dependências:** REF-020, REF-024, REF-034, REF-045, REF-046 e REF-048. **Evidência:** pedido do usuário em 23/12/2026 e leitura do Figma, só leitura, na mesma data.

### REF-066 — Imagem personalizada do periférico: importar, guardar e remover

- **Data:** 23/12/2026
- **Status:** Concluída (24/12/2026, merge do PR #111, autorizado pelo usuário). Protótipo aprovado pelo usuário em 24/12/2026.
- **Área:** Janela **Editar dispositivo**, aparência **Imagem personalizada**; Home e Configurações
- **Categoria:** Prototipação e Design System, com implementação
- **Comportamento anterior:** Não havia como usar uma imagem própria. A REF-024 já previa esse envio como função futura.
- **Comportamento desejado:** O usuário escolhe ou arrasta uma imagem PNG, JPEG ou WebP para representar o periférico no Alloy. O arquivo original nunca é alterado nem apagado.

| Aparelho | Importar (escuro / claro) | Restaurar com imagem (escuro / claro) |
| -------- | ------------------------- | ------------------------------------- |
| Headset  | `658:20664` / `658:27104` | `658:21577` / `658:28015`             |
| Mouse    | `658:22511` / `658:28841` | `658:23168` / `658:29496`             |
| Teclado  | `658:24498` / `658:30516` | `658:25635` / `658:31651`             |

Resultado salvo, no fluxo principal (tema escuro; headset, mouse e teclado): Home em grade `658:34047`, `658:34159` e `658:34481`; Configurações `658:32787`, `658:32922` e `658:33265`.

**Regras do protótipo**

- **Sem imagem:** área tracejada de 380 × 190 px com "Arraste e solte sua imagem", "PNG, JPEG ou WebP" e **Selecionar arquivo**. A prévia segue com o desenho Alloy Core e **Confirmar** fica desabilitado.
- **Com imagem:** aparecem o nome do arquivo, **Substituir imagem** e os controles da REF-067.
- **Aviso:** "O uso das imagens importadas é de responsabilidade do usuário.", centralizado abaixo do nome; em janela estreita, quebra sem cortar.
- **Alternar a aparência** preserva as escolhas do Alloy Core, a imagem e o enquadramento. **Confirmar** grava as duas configurações e qual delas está ativa.
- **Restaurar padrão** acrescenta "A imagem importada será removida." se houver imagem salva ou no rascunho, mesmo com Alloy Core selecionado. A remoção só acontece no **Confirmar** do editor.
- **Restaurar padrões (Dados)** também apaga as cópias guardadas das imagens, depois que a restauração for gravada. Os arquivos originais do usuário não mudam.
- **Exibição:** recorte quadrado com raio de 3% do lado. Na grade, 214 px; na lista, 70; nas Configurações, 120 no headset e 154 no mouse e no teclado. O cartão largo do teclado também mostrava um quadrado; desde o pedido de 24/12/2026, o recorte dele tem o dobro da largura (REF-067, decisão 7).

**Diretrizes de implementação (propostas, o protótipo não define)**

- **Seletor:** o GTK existente (`platform/linux.rs`), com um tipo novo para imagens. O caminho não chega à interface.
- **Arrastar e soltar:** investigar primeiro. A Home já usa arrastar e soltar do HTML para reordenar cartões, e o Tauri tem tratamento próprio para arquivos. Provar no WebKitGTK real, em Wayland, que os dois convivem. Se não for possível, avisar o usuário e entregar só o seletor.
- **Validação no Rust:** identificar pelo conteúdo, não pela extensão. Recusar SVG, GIF e arquivo corrompido. Limites propostos: 20 MB e 64 megapixels, conferidos antes de decodificar. Medir o uso de memória na implementação e reduzir se for alto. Animação usa só o primeiro quadro.
- **Cópia própria:** aplicar a orientação EXIF, remover metadados (inclusive localização), preservar a transparência e regravar com no máximo 2048 px no maior lado. Exige uma biblioteca de decodificação nova no projeto; avaliar a `image`, só com os três formatos.
- **Armazenamento:** cópia nos dados locais do Alloy, por canal e por escopo (real ou demonstração), com nome aleatório, e referência no banco. Gravar o arquivo antes da transação e apagar o antigo só depois dela. Remover órfãos ao iniciar.
- **Entrega à tela:** a CSP só aceita `img-src 'self'`. Usar um protocolo interno que sirva apenas a imagem registrada, por identificador opaco, e liberar só esse esquema. Não abrir acesso geral a arquivos.
- **`DeviceImage`:** uma imagem do usuário pode ser quase toda transparente. O critério de `blank()` não pode acusar falha nela.
- **Arquivo perdido:** se a cópia sumir ou não abrir, mostrar o desenho Alloy Core salvo e registrar o código da falha, sem nome nem caminho do arquivo.
- **Exportação:** a imagem fica fora do JSON portátil (limite de 128 KiB) e dos registros.

**Estados complementares no Figma (aprovados em 24/12/2026)**, na mesma [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=927-80598), seção 2:

- Arquivo sobre a área ("Solte a imagem aqui") e "Importando…".
- Erros abaixo da área: "Use uma imagem PNG, JPEG ou WebP.", "Use uma imagem de até 20 MB e 64 megapixels.", "Não foi possível abrir a imagem." e "Use uma imagem por vez.".
- Com uma imagem já importada, o erro fica logo abaixo da linha de **Substituir imagem** (quadros "Erro ao substituir": 896 px `930:58418` e `930:58608`; 360 px `930:58323` e `930:58513`). A imagem anterior e o enquadramento continuam no rascunho. Soltar um arquivo sobre a prévia também substitui a imagem.
- Durante "Importando…", **Confirmar** fica desabilitado. **Cancelar**, o X e Esc interrompem a importação, fecham a janela e descartam o arquivo temporário.

**Decisões da implementação**

1. **Onde soltar.** Com **Imagem personalizada** selecionada, a janela inteira do Alloy aceita o arquivo, não só a área tracejada. O GTK entrega o arquivo à janela, e a interface não recebe o caminho. Fora dessa opção, um arquivo solto é ignorado.
2. **Rascunho em memória.** A imagem só vai para o disco no **Confirmar**; não existe arquivo temporário.
3. **Perfil de cor.** Mantido na cópia, para a foto não mudar de cor. Os outros metadados saem.
4. **Memória.** A decodificação para em 256 MB. Uma imagem de 16 bits com transparência pode ser recusada antes dos 64 megapixels, a partir de cerca de 32.
5. **Tamanho nas Configurações.** Mantidas as áreas da REF-046: o mouse usa 120 px, não os 154 do protótipo.
6. **Enquadramento.** A imagem começa inteira dentro do quadrado; a REF-067 permite ajustar.

**Critérios de aceite**

- [ ] PNG, JPEG e WebP entram pelo seletor e por arraste. Outro formato é recusado com motivo, mesmo com extensão trocada, e o rascunho não muda. (Conferido no X11; o arraste no Wayland depende do computador do usuário.)
- [x] A imagem salva aparece igual na prévia, na grade, na lista e nas Configurações, e continua após reiniciar.
- [x] Mover ou apagar o arquivo original não afeta o Alloy; importar, substituir e remover não altera o original.
- [x] A cópia guardada não tem EXIF, e uma foto de celular aparece na orientação certa.
- [x] Alternar entre as aparências não perde nenhuma das duas configurações.
- [x] Cancelar não deixa arquivo novo no disco. Substituir e restaurar removem a cópia anterior depois de gravar.
- [x] Um erro ao substituir mantém a imagem e o enquadramento anteriores.
- [x] Fechar durante a importação não deixa arquivo temporário nem muda o que estava salvo.
- [x] **Restaurar padrões** (Dados) apaga todas as cópias guardadas e não toca nos arquivos originais; se a restauração falhar, as cópias continuam.
- [x] Sem a cópia no disco, aparece o desenho Alloy Core, nunca uma área vazia.
- [x] Reordenar os cartões da Home por arraste continua funcionando.
- [x] A interface não recebe caminhos nem consegue ler outro arquivo.

**Testes**

- **Rust:** os três formatos, transparência, as oito orientações EXIF, metadados removidos, extensão falsa, arquivo truncado, dimensões enormes em arquivo pequeno e limites exatos; falha em cada passo da gravação, sem perder a imagem anterior; importação cancelada; **Restaurar padrões** com e sem falha; órfãos; isolamento entre canais e entre real e demonstração; protocolo interno recusando identificador desconhecido ou com caminho.
- **Interface (`tests/dom/`):** estados da área, **Confirmar** desabilitado sem imagem, cancelamento do seletor, fechamento durante a importação, erros com e sem imagem anterior, substituição por arraste sobre a prévia, alternância, os dois avisos de restauração e imagem ausente.
- **WebKitGTK real:** seletor nativo, arraste a partir do gerenciador de arquivos no Hyprland, reordenação da Home, CSP sem violação no console, dois temas. Capturas antes do merge.
- **No computador do usuário:** importar uma foto de cada aparelho, reiniciar e conferir. Não exige gravação no aparelho.

**Resultado:** [validação da REF-066](../TESTING.md#ref-066--imagem-personalizada).

**Dependências:** REF-065, REF-024 e REF-045. **Evidência:** a mesma da REF-065.

### REF-067 — Enquadrar a imagem personalizada: escala, rotação e posição

- **Data:** 23/12/2026
- **Status:** Concluída (24/12/2026, merge do PR #112, autorizado pelo usuário). Protótipo aprovado pelo usuário em 24/12/2026. Ajuste pedido no mesmo dia, no teste dele: a roda do mouse muda a escala.
- **Área:** Janela **Editar dispositivo**, com uma imagem importada
- **Categoria:** Prototipação e Design System, com implementação
- **Comportamento anterior:** A imagem aparecia sempre inteira e centralizada.
- **Comportamento desejado:** O usuário ajusta a imagem dentro do recorte quadrado e vê, na prévia, o mesmo resultado que aparecerá no app.

| Aparelho | Ajustar (escuro / claro)  |
| -------- | ------------------------- |
| Headset  | `658:21103` / `658:27542` |
| Mouse    | `658:22822` / `658:29151` |
| Teclado  | `658:25049` / `658:31066` |

**Regras**

| Controle                    | Protótipo                                          | A completar (proposta)                                          |
| --------------------------- | -------------------------------------------------- | --------------------------------------------------------------- |
| **Escala**                  | 50% a 200%, por controle deslizante e campo        | 100% = imagem inteira dentro do recorte; passo de 1%            |
| **Rotação**                 | Campo em graus, aceita negativos                   | −180° a 180°, passo de 1°, por campo e controle deslizante      |
| **Girar 90°**               | Dois botões de ícone, à esquerda e à direita       | Somado ao ângulo atual e trazido para a faixa                   |
| **Posição**                 | Arrastar na prévia ("Arraste para posicionar")     | Setas movem 1%, com Shift 10%; a imagem não sai toda do recorte |
| **Redefinir**               | Centraliza, volta à escala inicial e zera o ângulo | Junto da foto; escala de 100%; mantém a imagem e o nome         |

- O painel passa a se chamar **Enquadramento** e mostra o limite tracejado e a grade de terços, só no editor.
- Escala e rotação aceitam digitação, com % e ° automáticos. Campo, controle e prévia mudam juntos a cada valor válido. Um valor inválido mostra erro e mantém a última prévia válida.
- Os valores 115% e −8° dos quadros são exemplos, não padrões.
- **Substituir imagem** começa com o enquadramento inicial.

**Diretrizes de implementação**

- Guardar os números, não uma imagem recortada: escala, ângulo e deslocamento relativo ao lado maior do recorte. Assim o ajuste pode ser refeito e serve a qualquer tamanho. O núcleo valida as faixas.
- Uma única função transforma esses números em exibição, usada pela prévia, pela Home e pelas Configurações.
- Reaproveitar o controle deslizante e o campo numérico já usados nos ajustes percentuais (REF-040).
- **Confirmar** segue a regra do nome (REF-065): continua ativo e, com escala ou rotação inválida, mostra o erro, leva o foco ao primeiro campo inválido e não grava.

**Estados complementares no Figma (aprovados em 24/12/2026)**, na mesma [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=927-80598), seções 1, 3 e 4: "Use de 50 a 200%.", "Use de −180° a 180°.", foco na área de enquadramento, janela estreita e inglês.

**Decisões da implementação**

1. **Limite da posição.** Contado nos eixos da própria imagem: qualquer ponto dela pode ir ao centro do recorte, o que permite aproximar um detalhe do canto. Uma imagem pequena ou estreita chega até perto da borda, sem sumir.
2. **Quando o erro aparece.** Ao sair do campo ou no **Confirmar**, porque "1" é o começo de "115". Trocar para **Alloy Core** descarta o texto inválido e mantém o último valor.
3. **Precisão.** Escala e rotação em números inteiros; posição em milésimos do recorte, para o arraste ser contínuo.
4. **Fora do recorte.** A parte cortada não aparece, como no protótipo.
5. **Painel revisto em 24/12/2026.** O usuário não gostou do botão **Girar 90°** nem de dois botões de restaurar com o mesmo ícone, e escolheu a alternativa A da [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=941-83005): rotação com controle deslizante igual ao da escala, giro para os dois lados e **Redefinir** junto da foto, no lugar de **Restaurar enquadramento**. A alternativa B, com as ferramentas sob a foto, foi recusada por deixar a coluna esquerda vazia. A escolha vale sobre os quadros da tabela.
6. **Roda do mouse.** Pedida pelo usuário em 24/12/2026: sobre a área da foto, para cima amplia e para baixo reduz, 5% por passo, nos limites da escala. Ali ela não rola a janela. Num touchpad, a escala segue o deslize.
7. **Recorte largo no teclado.** No teste do usuário em 24/12/2026, a foto do teclado ficou "muito pequenininha" na tela inicial, porque uma foto larga encolhia para caber num quadrado. Ele escolheu cartões padronizados, com a mesma altura e margem: a alternativa A da [prancha](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=959-91213), em que o recorte do teclado tem o dobro da largura na Home, na lista, nas Configurações e no editor. A alternativa B, com a foto de borda a borda, foi recusada por deixar o teclado diferente dos outros. A posição passa a ser relativa ao lado maior do recorte, sem mudar o que já valia no quadrado. Uma foto de teclado já enquadrada em versão de teste mantém os números e pode precisar de novo ajuste.

**Critérios de aceite**

- [x] O recorte da prévia é o mesmo na grade, na lista e nas Configurações, em proporção.
- [x] Escala e rotação dão o mesmo resultado pelo campo, pelo controle e pelo botão.
- [x] Imagens quadradas, largas, altas e transparentes começam inteiras e centralizadas.
- [x] Reabrir o editor mostra o enquadramento salvo, e ele pode ser ajustado de novo sem perda de qualidade.
- [x] **Redefinir** não muda nome, imagem nem aparência ativa.
- [x] Tudo pode ser feito só pelo teclado, com nome e valor acessíveis.
- [x] Arrastar não seleciona texto, não move a janela e termina certo se o ponteiro sair da área.

**Testes**

- **Unitários:** a função de enquadramento nos limites (50%, 200%, ±180°, cantos), proporções extremas, quatro giros de 90° voltando ao início e ida e volta pelo banco.
- **Interface (`tests/dom/`):** digitação parcial ("-", vazio, "115%"), valores fora da faixa, sincronismo, arraste, setas, restauração e **Confirmar** com campo inválido, que mostra o erro, foca o campo e não grava.
- **WebKitGTK real:** comparar por captura o recorte da prévia com o da Home e o das Configurações, com uma imagem de teste numerada nos cantos; arraste contínuo com imagem de 2048 px; dois temas e 360 px de largura.
- **No computador do usuário:** enquadrar uma foto larga do teclado e uma alta do mouse e aprovar o aspecto na Home.

**Resultado:** [validação da REF-067](../TESTING.md#ref-067--enquadramento-da-imagem).

**Dependências:** REF-066 e REF-040. **Evidência:** a mesma da REF-065.

### REF-068 — Guardar e mostrar o motivo do bloqueio de segurança do A50

- **Data:** 23/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #142, autorizado pelo usuário). Revisada em outra sessão do Claude, no commit `36027f7`. Na Onda 8 (v0.5.0). O motivo do bloqueio fica guardado desde 24/12/2026, e a tela avisa quando a base está bloqueada. A causa da ocorrência de 23/12/2026 não foi provada.
- **Motivo guardado:** O primeiro motivo de cada bloqueio entra uma vez em **Configurações → Registros do aplicativo**, como `a50_usb_block`, com a hora, a operação e o tipo de falha. Uma base já bloqueada ao abrir o Alloy aparece como `already_blocked`. [Códigos e validação](../TESTING.md#ref-068--motivo-do-bloqueio-de-segurança-do-a50).
- **Aviso na tela:** [prancha REF-068](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=982-98257), aprovada pelo usuário em 26/12/2026. Uma linha abaixo do título em Controles e em Configurações, e acima dos slots no Equalizador: “Base bloqueada por segurança. Reconecte o cabo USB da base para liberar.” **Ler memória** não aparece nesse estado, porque não solta a base. A Home e o cabeçalho continuam com “Sem resposta”, sem notificação nova. [Validação](../TESTING.md#ref-068--aviso-de-base-bloqueada).
- **Sem prova no aparelho:** o aviso com o A50 real, inclusive sumir ao reconectar a base, e a correção entre Stable e Dev com as duas janelas abertas. Não provocar o bloqueio. Quando ele se repetir, ler o motivo nos registros antes de reconectar; se a causa for do Alloy, abrir outra referência.
- **Área:** ASTRO A50 / Conexão / Segurança
- **Categoria:** Investigação de falha
- **Comportamento observado:** No ensaio das REFs 012 e 016, os slots não apareceram ao abrir o Equalizador nem ao religar o headset, e o painel mostrou "Leitura da memória indisponível". A base tinha um bloqueio de segurança criado às 12h02 daquele dia, horas antes do ensaio. Ele só saiu ao reconectar o USB da base; depois, a leitura funcionou.
- **O que não se sabe:** Que falha criou o bloqueio e em que operação. O registro do sistema sugere que o Alloy foi aberto dois segundos antes, sem prova. O Alloy escreve o motivo só no terminal, e o registro em disco não o guarda.
- **Comportamento desejado:** Descobrir a causa. Para isso, guardar nos registros do aplicativo o motivo, a hora e a operação que criaram o bloqueio, sem dados privados. Avaliar se a tela deve dizer que a base está bloqueada e que reconectar o USB a libera.
- **Investigação de 26/12/2026, com A50 simulado** ([roteiro e medidas](../TESTING.md#ref-068--stable-e-dev-juntos-e-consulta-sem-resposta)):
  - **Stable e Dev abertos juntos não criaram o bloqueio** em oito aberturas simultâneas. A trava do dispositivo separa as leituras dos dois.
  - **Uma consulta sem resposta logo ao abrir cria.** Na 0.2.0, o arquivo surgiu 1,8 s depois de abrir, sem nenhum ajuste. Em 23/12, foram 2 s entre o programa aberto e o bloqueio. É a causa mais provável, sem prova: não se sabe qual consulta falhou nem por que o A50 não respondeu.
  - **Defeito à parte, corrigido:** se um canal abrisse, ou usasse outro aparelho, durante uma escrita do outro canal no A50, lia o bloqueio preventivo como definitivo até ser reaberto. Isso não cria o arquivo e não explica as 12h02. Agora o bloqueio só conta quando a trava do dispositivo está livre; o de uma escrita interrompida continua valendo.
- **Limites:** Não remover nem encurtar o bloqueio por causa desta ocorrência. Uma mudança visual pede protótipo aprovado.
- **Critérios de aceite:** Um novo bloqueio deixa motivo, hora e operação consultáveis depois de fechar o Alloy; a causa desta ocorrência é identificada ou registrada como não reproduzida.
- **Evidência:** [Ensaio no A50](../TESTING.md#resultado-no-a50--23122026-1).

### REF-069 — Iniciar o Alloy com o sistema

- **Data:** 24/12/2026
- **Status:** Implementada e revisada (24/12/2026, merge do PR #109). Protótipo aprovado em 24/12/2026, com a condição de a linha não aparecer fora do Hyprland. Os [três logins reais](../TESTING.md#ref-069--iniciar-com-o-sistema) passaram no computador do usuário em 25/12/2026, com o pacote candidato 0.3.0-1
- **Área:** Configurações → Geral
- **Categoria:** Prototipação e lógica
- **Comportamento anterior:** **Iniciar com o sistema** e **Iniciar minimizado** apareciam bloqueadas. A regra está em [APP_SETTINGS.md](../APP_SETTINGS.md#geral), mas nada registrava o Alloy na sessão (pendência I4 da [política de release](../RELEASE_POLICY.md)).
- **Protótipo:** [prancha REF-069](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=937-91261), com os estados que faltavam, nos dois temas.
- **Regra:**
  - A linha e o texto de colar na configuração aparecem só no Hyprland que não lê a pasta de início automático. Em GNOME, KDE e no Hyprland com uwsm basta a chave; uma sessão desconhecida recebe um aviso, sem linha. [Tabela por sessão](../APP_SETTINGS.md#o-que-cada-sistema-mostra-ref-069).
  - Ligar a opção grava `~/.config/autostart/com.alloyengine.desktop.desktop`; desligar remove só esse arquivo. Só a Stable instalada faz isso.
  - Na sessão de referência, `xdg-desktop-autostart.target` estava inativo ([TESTING.md](../TESTING.md)), então o Hyprland não leria essa entrada. Nesse caso, **Copiar linha** copia o comando para a configuração do Hyprland, em Lua ou no formato antigo. O Alloy não edita esses arquivos. A linha vai no fim da configuração, [fora de qualquer bloco](../APP_SETTINGS.md#o-que-cada-sistema-mostra-ref-069); o usuário preferiu manter o texto da tela sem essa instrução.
  - O comando usa `--autostart`. Com a opção desligada, o Alloy aberto assim sai sem mostrar nada. A linha é colada uma vez, e a chave do Alloy passa a mandar.
  - O aviso some depois da primeira abertura com `--autostart`.
  - **Iniciar minimizado** vale só para o início automático. O Alloy espera a bandeja por 20 segundos e, sem ela, mostra a janela.
- **Limites:** Sem privilégios administrativos, serviço ou daemon. Importar um arquivo de configurações não liga o início automático sem confirmação. Nada é enviado aos periféricos.
- **Critérios de aceite:**
  - No Hyprland do usuário, com o pacote instalado, o Alloy abre no login com a opção ligada e não abre com ela desligada.
  - Nunca há duas instâncias, mesmo com a entrada XDG e a linha do Hyprland juntas.
  - Com **Iniciar minimizado**, só o ícone aparece; sem bandeja, a janela aparece.
  - Uma falha ao gravar mantém a opção desligada, mostra o motivo e permite tentar de novo.
  - **Restaurar preferências padrão** remove a entrada do Alloy.
- **Evidência:** pedido do usuário em 24/12/2026. A sintaxe em Lua vem do [exemplo oficial do Hyprland](https://github.com/hyprwm/Hyprland/blob/main/example/hyprland.lua) e passou numa instância isolada do Hyprland do usuário. Nos logins reais, ele usa o comando direto dentro do bloco `hyprland.start`.

### REF-070 — Enriquecer as animações do Alloy e fazer a opção de reduzi-las poupar CPU

- **Data:** 24/12/2026
- **Status:** Concluída (26/12/2026, PR #145), para a v0.4.0. Merge autorizado pelo usuário. Revisada sem defeitos no `d78b35b`. [Desenho](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=985-98948) aprovado pelo usuário no mesmo dia. O [catálogo de animações](ANIMACOES.md) e a regra no AGENTS.md, pedidos por ele, fazem a função nova já nascer animada. [Validação e CPU](../TESTING.md#ref-070--animações-da-interface). Falta ver no computador do usuário.
- **Área:** Toda a interface; Configurações → Aparência
- **Categoria:** Prototipação, interface e desempenho
- **Comportamento atual** (código conferido em 24/12/2026, `eab7c18`):
  - Fora da prévia do teclado, a interface quase não se move: só as chaves de ligar e desligar deslizam (140 ms) e dois ícones giram durante uma espera. Cards, troca de tela, menus e diálogos aparecem de uma vez.
  - A opção já existe: **Configurações → Aparência → Animações da interface**, ligada por padrão. Desligada, ou com o movimento reduzido do sistema, ela zera a duração das animações e transições em CSS, torna imediata a rolagem das Configurações e para a prévia do teclado num quadro fixo.
  - A regra de CSS (`src/features/settings/settings.css`) alcança só o que está dentro de `.alloy-window`, sem `::after`. Menus e tooltips podem ser criados fora dali; hoje não têm animação, mas uma animação nova neles escaparia da opção.
  - O gasto conhecido está na prévia do teclado: no computador do usuário, o Spectrum usou [27% de um núcleo à vista](../TESTING.md#prévia-com-a-janela-fora-de-vista) e uma versão anterior usou [cerca de 1% parada](../TESTING.md#ref-042--transições-da-prévia). O efeito da opção sobre a CPU no resto da interface não foi medido.
- **Comportamento desejado, nesta ordem:**
  1. **Animações mais ricas.** Deixar os cards e toda a tela mais dinâmicos e bem animados.
  2. **Reduzir de verdade.** Depois, trabalhar a opção existente para que ela diminua o gasto de CPU, pensando em computadores mais lentos e em quem não quer gastar processamento com animação.
- **Diretrizes:**
  - Desenhar o movimento primeiro no Figma e só programar depois da aprovação do usuário. Definir ali durações e curvas, que ainda não existem no Foundations.
  - Com a opção desligada, não basta zerar a duração: o trabalho por trás da animação (temporizadores, quadros, desfoques) também não deve rodar.
  - Toda animação nova obedece à opção e ao movimento reduzido do sistema, inclusive em menus, tooltips e diálogos, e para com a janela fora de vista.
  - A animação não atrasa cliques, teclado nem foco, e nenhuma informação depende só dela.
- **Decidido no protótipo:** a opção continua uma chave só e continua parando também a prévia do teclado. Os tooltips seguem sem animação.
- **Critérios de aceite:**
  - Protótipo aprovado pelo usuário, nos temas claro e escuro.
  - Com a opção desligada, nenhuma animação roda em nenhuma tela, menu ou diálogo.
  - CPU medida no WebKitGTK real, antes e depois, com a opção ligada e desligada, nas mesmas telas e ações. Desligada, o gasto é comprovadamente menor durante o uso, e não passa do que era antes das animações novas.
  - Com a interface parada ou a janela escondida, as animações novas não gastam CPU.
- **Dependências:** as demais referências pendentes. **Relacionadas:** REF-042 (prévia do teclado) e [Aparência](../APP_SETTINGS.md#aparência).
- **Evidência:** pedido do usuário por voz em 24/12/2026.

### REF-071 — Inverter os lados do balanço Game/Chat

- **Data:** 24/12/2026
- **Status:** Concluída (25/12/2026, PR #129). Desenho e nome aprovados pelo usuário em 25/12/2026. Código revisado sem defeitos no `12aff03`. As duas pontas foram ouvidas no A50 em 28/12/2026.
- **Área:** ASTRO A50 / Áudio / Balanço Game/Chat
- **Categoria:** Prototipação e interface
- **Comportamento anterior** (código conferido em 24/12/2026, `b7cd961`): Game fica à esquerda e Chat à direita, com o visor na mesma ordem (`Game / Chat`). Levar o controle para a esquerda abaixa o Chat; para a direita, abaixa o Game.
- **Comportamento desejado:** Chat à esquerda e Game à direita, por pedido do usuário. No fone, os botões Game e Chat ficam os dois no lado direito (informado por ele em 25/12/2026), então o aparelho não define um lado esquerdo e um direito. Levar o controle para um lado favorece a saída escrita naquele lado.
- **Diretrizes:**
  - Desenhar primeiro no Figma e só programar depois da aprovação do usuário.
  - Inverter juntos os rótulos, o sentido do controle, o preenchimento, as setas do teclado e a ordem do visor. Trocar só os rótulos deixaria o controle ao contrário.
  - A inversão fica só na tela, no `BalanceControl`. O sentido da posição (`x`) no backend, a fórmula e a recuperação dos volumes depois de uma queda não mudam.
  - Continua sendo um balanço por software: nada é escrito no headset, e o balanço físico não muda.
  - Atualizar a [definição do balanço](../ASTRO_A50.md#controles--balanço-gamechat-do-sistema) e os testes.
- **Protótipo:** [prancha REF-071](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=964-167473), aprovada em 25/12/2026, com o nome **Balanço Chat/Game** e o visor na mesma ordem; **Volume Game** continua acima de **Volume Chat**.
- **Critérios de aceite:**
  - Protótipo aprovado pelo usuário, nos temas claro e escuro.
  - Na ponta esquerda só o Chat toca; na ponta direita, só o Game. No centro, os dois ficam no volume de referência.
  - Mouse, setas, Home e End seguem o novo sentido, e o visor e o texto lido por leitores de tela mostram os valores na nova ordem.
  - **Centralizar**, a devolução dos volumes ao fechar e a recuperação depois de uma queda continuam funcionando.
- **Relacionadas:** REF-018 (balanço liberado) e REF-047 (canais de áudio).
- **Evidência:** pedido do usuário por voz em 24/12/2026.

### REF-072 — Recuperar o áudio do A50 ao religar a base com o Alloy aberto

- **Data:** 25/12/2026
- **Status:** Concluída (25/12/2026, merge do PR #124, autorizado pelo usuário). Revisada sem achados e validada no A50 no `1318fcf`.
- **Área:** ASTRO A50 / Áudio
- **Categoria:** Lógica
- **Comportamento observado:** Com o Alloy aberto, tirar e religar o cabo da base deixava **Volume Game**, **Volume Chat**, **Balanço Game/Chat** e **Sensibilidade do microfone** em "—", desativados. Só reabrir o Alloy resolvia. Visto no A50 em 2 de 2 tentativas, no `283ad42`.
- **Causa:** Quando a placa chega, o WirePlumber a publica no PipeWire com o perfil desligado e o ativa em seguida. O Alloy assinava as mudanças de perfil e rota (`subscribe_params`), mas o servidor descarta os parâmetros que outro processo responde depois; a mudança só chega como aviso no `info` do Device. Sem rota ativa, o Alloy não lê o volume. Ao reabrir, o perfil já está ligado. O defeito existe desde a v0.2.0 e vale também para uma base conectada pela primeira vez com o Alloy aberto.
- **Correção:** O Alloy pede de novo o perfil e as rotas sempre que o Device avisa que mudaram, um pedido por parâmetro.
- **Limites:** Nada é enviado ao headset nem reaplicado na reconexão.
- **Critérios de aceite:** Com o Alloy aberto, religar a base devolve os quatro controles sem reabrir o app, em todas as reconexões seguidas.
- **Resultado:** [validação da REF-072](../TESTING.md#ref-072--áudio-ao-religar-a-base).

### REF-073 — A janela segue o ambiente, sem a opção Controles de janela

- **Data:** 25/12/2026
- **Status:** Concluída (25/12/2026, merge do PR #125, autorizado pelo usuário), para a v0.3.0. Revisada sem achados no `65573a1` e ensaiada no Hyprland do computador do usuário no `946aa9b`.
- **Área:** Janela; Configurações / Aparência
- **Categoria:** Interface
- **Comportamento anterior:** No Hyprland, com **Sempre exibir** salvo, o Alloy desenhava uma barra com o título e um botão de fechar que funcionava, mas estava invisível no computador do usuário.
- **Decisão do usuário (25/12/2026):** No Hyprland, aplicativo não tem botão de fechar. A opção **Controles de janela** sai, e o Alloy decide sozinho: no Hyprland, sem barra nem botão; onde há gerenciador de janelas, a barra do próprio sistema, como já era. Os botões no cabeçalho ficam para a REF-074.
- **Figma:** sem mudança. As Configurações globais desenhadas ali (`317:5617` e `317:5977`) nunca tiveram a opção.
- **Compatibilidade:** `windowControls` continua no banco e nos arquivos exportados, sem migração, no formato que a v0.2.0 lê. O valor salvo não tem efeito.
- **Resultado:** [validação da REF-073](../TESTING.md#ref-073--janela-segue-o-ambiente).

### REF-074 — Botões de janela ao lado da engrenagem

- **Data:** 25/12/2026
- **Status:** Concluída (26/12/2026, merge do PR #133, autorizado pelo usuário). Revisada sem achados no `4e04aef`. Desenho aprovado pelo usuário em 25/12/2026, com **Fechar** vermelho.
- **Área:** Cabeçalho, em todas as telas
- **Categoria:** Prototipação e interface
- **Comportamento antes:** Fora do Hyprland, minimizar, maximizar e fechar ficam na barra do sistema, acima do cabeçalho.
- **Comportamento desejado:** Os três botões no próprio cabeçalho, à direita da engrenagem e depois de um separador, no lugar da barra do sistema. No Hyprland, nada muda: sem botões.
- **Desenho:** [prancha aprovada](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=964-169392), nos dois temas.
  - Com a janela maximizada, o botão do meio vira **Restaurar**, com outro ícone.
  - Abaixo de 520 px, o nome some e ficam o símbolo e os cinco botões.
  - **Fechar** fica vermelho sob o cursor.
  - A parte vazia do cabeçalho move a janela; dois cliques maximizam ou restauram.
  - A janela solta tem contorno de 1 px.
- **Regra:** os botões só existem onde o Alloy reconhece um ambiente com gerenciador de janelas. Em sessão desconhecida ou com nomes misturados, a barra do sistema continua.
- **Limite:** com um diálogo aberto, o cabeçalho inteiro fica inativo, inclusive estes botões. O atalho do sistema continua fechando a janela.
- **Critérios de aceite:** ensaio em GNOME, KDE e Xfce, em Wayland e X11, nos dois temas; botões com nome acessível e uso pelo teclado; nunca duas barras nem janela sem modo de fechar.
- **Validação:** [TESTING.md](../TESTING.md#ref-074--botões-da-janela-no-cabeçalho).

### REF-075 — Pesquisa inteligente nas Configurações

- **Data:** 25/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #143, autorizado pelo usuário). Revisada em outra sessão do Claude, no commit `f12f086`. Na Onda 8 (v0.5.0). Passou no aplicativo instalado em 27/12/2026. O usuário aprovou o [protótipo](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=972-94904) em 26/12/2026. A v0.4.0 foi publicada em 27/12/2026.
- **Área:** Configurações
- **Categoria:** Prototipação e interface
- **Comportamento desejado:** Uma barra de pesquisa que ajude a achar uma configuração, mesmo sem o nome exato dela.
- **Diretrizes:** Desenhar primeiro no Figma e só programar depois da aprovação do usuário.
- **Decidido no protótipo:** campo compacto na linha do título, com só a lupa na janela estreita; filtra a página e mantém os controles; alcança as Configurações de cada aparelho, abrindo a tela dele; reconhece outras palavras nos dois idiomas. Regra em [APP_SETTINGS.md](../APP_SETTINGS.md#pesquisa).
- **Critérios de aceite:** achar cada linha pelo nome e pelas palavras da prancha, sem exigir acento; mudar o ajuste no próprio resultado; limpar ou Esc devolver a página onde estava; funcionar nos dois temas, nos dois idiomas e em 360 px.
- **Resultado:** [validação da REF-075](../TESTING.md#ref-075--pesquisa-nas-configurações).
- **Evidência:** pedido do usuário por voz em 25/12/2026.

### REF-076 — Dados de Sobre fora do leitor de tela

- **Data:** 25/12/2026
- **Status:** Concluída (25/12/2026, PR #128), para a v0.4.0.
- **Área:** Configurações / Sobre
- **Categoria:** Lógica
- **Comportamento atual:** No WebKit, versão, ambiente, licença, repositório e créditos não aparecem para o leitor de tela. Achado no teste do pacote 0.3.0-1; o código escrevia cada par com `span`, sem ligação entre rótulo e valor.
- **Causa:** O WebKitGTK tira da árvore de acessibilidade a linha `display: flex` que só contém `span`, junto com o texto dela. A mesma linha com `div`, `p` ou `dt`/`dd` aparece.
- **Correção:** Sobre passa a ser uma lista de descrição (`dl`), com um `dt` e um `dd` por linha e as mesmas classes.
- **Critérios de aceite:** O leitor de tela lê cada rótulo com o seu valor, no WebKitGTK real, sem mudança visual.
- **Resultado:** [validação da REF-076](../TESTING.md#ref-076--sobre-no-leitor-de-tela).

### REF-097 — No GNOME, o Alloy encerra em vez de ir para a bandeja

- **Data:** 31/12/2026
- **Status:** Concluída (31/12/2026, merge do [PR #7](https://github.com/JP-Out/alloy-engine/pull/7), autorizado pelo usuário). Na v0.6.1.
- **Área:** Bandeja e janela
- **Categoria:** Lógica e comportamento funcional
- **Comportamento anterior:** Com a extensão AppIndicator, o ícone aparecia, mas fechar a janela encerrava o Alloy, mesmo com "Minimizar para a bandeja" escolhido.
- **Causa:** A extensão publica só o caminho do ícone, sem o nome no barramento que o KDE e a Waybar publicam. O Alloy não reconhecia o próprio ícone.
- **Solução:** Sem o nome, vale o caminho, que traz o identificador do canal. Com o nome, o processo continua conferido.
- **Critérios de aceite:** Fechar deixa o Alloy na bandeja; Abrir, Sair e "Iniciar minimizado" funcionam; sem a extensão, fechar encerra, como avisa a tela.
- **Relacionadas:** REF-069, REF-079.

### REF-098 — No GNOME, abrir o Alloy de novo não traz a janela minimizada

- **Data:** 31/12/2026
- **Status:** Concluída (31/12/2026, merge do [PR #7](https://github.com/JP-Out/alloy-engine/pull/7), autorizado pelo usuário). Na v0.6.1.
- **Área:** Atalho do aplicativo
- **Categoria:** Lógica e comportamento funcional
- **Comportamento anterior:** Com a janela minimizada, uma nova abertura pelo atalho não a trazia.
- **Causa:** O atalho não declarava `StartupNotify`, e o GNOME abria o Alloy sem a autorização de trazer a janela.
- **Solução:** `StartupNotify=true` no atalho. Uma instalação da 0.6.0 só recebe o atalho novo ao rodar o instalador outra vez, porque a atualização pelo aplicativo não o troca.
- **Critérios de aceite:** Aberto de novo pelo atalho, o Alloy volta com foco, minimizado ou na bandeja.

### REF-099 — Janela em branco quando falta a libGLESv2

- **Data:** 31/12/2026
- **Status:** Concluída (31/12/2026, merge do [PR #7](https://github.com/JP-Out/alloy-engine/pull/7), autorizado pelo usuário). Na v0.6.1.
- **Área:** Instalação
- **Categoria:** Lógica e comportamento funcional
- **Comportamento anterior:** Num Ubuntu 26.04 com um KDE enxuto, o Alloy instalava sem aviso e abria em branco.
- **Causa:** O pacote usa a `libGLESv2` do sistema, que esse KDE não traz. O GNOME sempre a tem.
- **Solução:** O instalador para antes de baixar e diz qual pacote instalar.
- **Relacionada:** REF-089.

### REF-079 — O Alloy abre sozinho ao encerrar a barra

- **Data:** 26/12/2026
- **Status:** Concluída (26/12/2026, PR #136).
- **Área:** Bandeja e janela
- **Categoria:** Lógica
- **Comportamento observado:** Com o Alloy na bandeja, encerrar a Waybar abria a janela dele no meio da tela. Na mesma sessão, com **Iniciar minimizado**, o ícone não aparecia na bandeja depois de fechar a janela.
- **Causa:** São dois defeitos.
  - O Alloy conferia a bandeja a cada 2 segundos e, sem ela, mostrava a janela, para não ficar inacessível.
  - O ícone era removido e criado de novo quando a opção de fechamento mudava. O registro antigo continuava na barra, e o ícone novo nunca era desenhado.
- **Comportamento desejado:** Encerrar a barra não abre nada. O ícone volta com a barra, e abrir o Alloy pelo lançador mostra a janela.
- **Mantido:** sem nenhuma bandeja nos 20 segundos depois de um início minimizado, a janela aparece; fechar a janela sem bandeja encerra o Alloy.
- **Relacionadas:** REF-069.
- **Resultado:** [validação da REF-079](../TESTING.md#ref-079--encerrar-a-barra-não-abre-o-alloy).
- **Evidência:** relato do usuário por voz em 25 e 26/12/2026.

### REF-081 — Aviso falso do A50 ao ligar o computador

- **Data:** 26/12/2026
- **Status:** Concluída (26/12/2026, PR #137). Falta ver um login real no computador do usuário com a versão nova.
- **Área:** Notificações, abertura do Alloy e leitura dos dispositivos
- **Categoria:** Lógica
- **Comportamento observado:** Ao ligar o computador, a primeira coisa na tela foi a notificação "ASTRO A50 não está respondendo. Reconecte a base.", com o headset funcionando.
- **Registros do computador (só leitura):** computador ligado do zero, sem suspensão, e base conectada desde a partida, sem interrupção no USB. Nenhum bloqueio de segurança (REF-068). A comunicação voltou sem reconectar a base.
- **Causa:** Ao abrir, o Alloy prepara a segurança física em segundo plano. Se o leitor do A50 começasse antes, tratava a preparação como falha de comunicação e parava, porque nada o acordava no fim. Dez segundos depois saía o aviso. Reproduzida em teste; a hora exata da notificação não ficou registrada.
- **Comportamento desejado:** A preparação do Alloy nunca vira aviso de erro, em nenhum dispositivo, inclusive os que forem acrescentados depois. Uma falha real continua avisada.
- **Mantido:** o bloqueio de segurança da REF-068 e os 10 segundos de falha antes do aviso.
- **Relacionadas:** REF-026, REF-064, REF-068 e REF-069.
- **Resultado:** [validação da REF-081](../TESTING.md#ref-081--aviso-falso-ao-ligar-o-computador).
- **Evidência:** relato e imagem do usuário em 26/12/2026.

### REF-082 — Cor por tecla no efeito Customizável

- **Data:** 26/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #141, autorizado pelo usuário). Desenho aprovado pelo usuário em 26/12/2026 (Figma `977-96272`) e conferido no teclado real no mesmo dia ([validação](../TESTING.md#ref-082--cor-por-tecla-no-customizável)). Revisada em outra sessão do Claude, sem pendências. Na Onda 8 (v0.5.0).
- **Área:** Teclado / Iluminação
- **Categoria:** Prototipação e lógica
- **Comportamento atual:** O Customizável pode ser escolhido, mas não tem editor nem prévia. O Alloy não lê nem grava as cores de cada tecla. Ficou fora da REF-041.
- **Comportamento desejado:** Escolher a cor de cada tecla no Alloy e ver o resultado na prévia, que completa a REF-042.
- **O que já foi provado no teclado:** leitura dos 378 bytes de cor do slot 0 e troca reversível da cor do Esc, índice 0 ([capacidades](../DEVICE_CAPABILITIES.md)).
- **Provado em 26/12/2026:** a posição das 106 teclas, a gravação em bloco e a permanência das cores ao reconectar. A tecla depois do AltGr é a Fn.
- **Diretrizes:**
  - Desenhar primeiro no Figma, nos dois temas, e só programar depois da aprovação do usuário.
  - Guardar as cores originais antes da primeira gravação, reler depois e poder devolvê-las.
  - O auxiliar do teclado não aceita bytes livres; a operação nova segue essa regra.
- **Decidido no protótipo:** as teclas são escolhidas na própria prévia, por clique, Ctrl + clique, arraste ou grupo. As cores ficam só na prévia até **Gravar no teclado**, que grava tudo de uma vez. Há **Desfazer**, **Descartar** e **Restaurar cores originais**.
- **Critérios de aceite:** protótipo aprovado; cada tecla oferecida conferida no teclado real; cores originais recuperáveis; prévia igual às cores lidas.
- **Relacionadas:** REF-041 e REF-042.
- **Evidência:** escopo da Onda 8 aprovado pelo usuário em 26/12/2026.

### REF-083 — Setas do teclado nos grupos de opções do VATA

- **Data:** 26/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #140, autorizado pelo usuário). Revisada em outra sessão do Claude, sem defeitos, no commit `b43a2e4`. Na Onda 8 (v0.5.0). No teclado real, em 29/12/2026, o usuário viu a direção mudar pelas setas ([registro](../TESTING.md#setas-na-direção-no-vata-real-29122026)); a paleta não foi ensaiada nele.
- **Área:** Teclado / Iluminação / Direção e paleta
- **Categoria:** Lógica
- **Comportamento atual:** Os botões de direção e de paleta se declaram como grupo de opções (`radiogroup`), mas as setas não trocam a opção; só Tab com Espaço ou Enter.
- **Comportamento desejado:** Tab entra no grupo pela opção marcada, e as setas passam de uma opção a outra.
- **Decidido na implementação:** cada toque de seta aplica a opção vizinha, como em Brilho e Velocidade. Segurar a seta vale um passo só.
- **Critérios de aceite:** direção e paleta funcionam só com o teclado, com teste, e respeitam o contorno da REF-078.
- **Relacionadas:** REF-041 e REF-078.
- **Resultado:** [validação da REF-083](../TESTING.md#ref-083--setas-na-direção-e-na-paleta-do-vata).
- **Evidência:** revisão do código, `src/features/vata/controls.tsx`.

### REF-084 — Foto inclinada salta no enquadramento largo

- **Data:** 26/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #140, autorizado pelo usuário). Revisada em outra sessão do Claude, sem defeitos, no commit `b43a2e4`. Na Onda 8 (v0.5.0).
- **Área:** Editar dispositivo / Enquadramento
- **Categoria:** Lógica
- **Comportamento atual:** No recorte largo do teclado, com a foto inclinada e empurrada na diagonal, o ajuste seguinte move a foto de novo. A imagem não some.
- **Causa:** Em `clampFraming`, com `aspect` 2, limitar uma posição já limitada dá outro resultado. Com foto 16:9, escala 84 e rotação −38, a posição (244, 592) vira (95, 402) e, limitada de novo, (38, 330).
- **Comportamento desejado:** Limitar duas vezes dá o mesmo que limitar uma.
- **Critérios de aceite:** teste dessa regra em várias proporções, escalas e rotações; o recorte quadrado não muda.
- **Relacionada:** REF-067.
- **Resultado:** [validação da REF-084](../TESTING.md#ref-084--foto-inclinada-no-recorte-largo).
- **Evidência:** cálculo repetido em 26/12/2026 com o código da `main`.

### REF-086 — Painéis pulam e texto pisca durante a leitura

- **Data:** 27/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #149, depois da publicação da v0.4.0). O usuário aprovou o merge em 27/12/2026, com os vídeos do app. Na Onda 8 (v0.5.0). Passou no app instalado, com os aparelhos reais, em 27/12/2026. Desenho aprovado pelo usuário em 27/12/2026, com dois acertos dele: roda junto do texto e sinal imediato ao recarregar.
- **Área:** Home, Controles, Equalizador, Iluminação e Configurações dos aparelhos
- **Categoria:** Prototipação e interface
- **Comportamento anterior:** A cada leitura, uma linha de texto entra acima dos painéis, empurra o conteúdo e some. Medido com aparelhos simulados, em janela de 1280 × 800:

  | Onde                | Texto                       | O que pula                                                       |
  | ------------------- | --------------------------- | ---------------------------------------------------------------- |
  | Home                | "Carregando dispositivos…"  | Os cards descem 124 px e voltam                                  |
  | Controles do A50    | "Carregando dados…"         | Os painéis sobem 42 px e encolhem 106 px                         |
  | Configurações do A50 | "Carregando dados…"         | Os painéis sobem 42 px                                           |
  | Iluminação do VATA  | "Lendo…"                    | O painel desce 34 px e muda de altura, a cada volta à janela     |
  | Equalizador         | "Lendo a memória…"          | Nada pula; só o texto pisca                                      |
  | Mouse DEX           | "Sem resposta" no cabeçalho | Nada pula; os valores surgem de repente                          |

- **Comportamento desejado:** Os painéis ficam parados e só os valores mudam.
  - Releitura: os últimos valores continuam à vista até o novo chegar.
  - Primeira leitura: o painel já aparece no tamanho final, com "—", e os valores clareiam em 200 ms.
  - Recarga pedida pelo usuário (F5, **Recarregar**, **Ler memória**, **Ler novamente**, ou **Buscar dispositivos** no aviso de falha da Home): roda e "Lendo…" ou "Buscando dispositivos…" na hora, por ao menos 0,6 s, no topo, sem empurrar nada.
  - Leitura automática: o mesmo aviso, só depois de 0,4 s.
  - Aviso real, como falha: o painel desliza até o novo lugar em 320 ms.
  - Com as animações desligadas, nada anima, mas a leitura também não faz pular nem piscar.
- **Diretrizes:** seguir [ANIMACOES.md](ANIMACOES.md) e acrescentar ali o movimento novo.
- **Critérios de aceite:** nenhum bloco muda de lugar durante uma leitura sem falha, nas telas acima, nos dois temas e com a opção ligada e desligada; valor antigo nunca é gravado como se fosse atual; teste para cada tela.
- **Relacionada:** REF-070.
- **Evidência:** pedido do usuário por voz em 27/12/2026; [prancha no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=991-140013); [validação](../TESTING.md#ref-086--painéis-parados-durante-a-leitura).

### REF-087 — Painéis das Configurações fora do centro

- **Data:** 26/12/2026
- **Status:** Concluída (27/12/2026, merge do PR #148, depois da publicação da v0.4.0). O usuário aprovou a correção em 27/12/2026, com a imagem do antes e depois. Revisada em outra sessão do Claude, no commit `b8c857a`. Na Onda 8 (v0.5.0). Passou no app instalado, no Hyprland, em 27/12/2026.
- **Área:** Configurações e telas dos aparelhos
- **Categoria:** Interface e consistência visual
- **Comportamento anterior:** Os painéis das Configurações ficavam 120 px à direita do centro: a 1920 px de largura, 680 px livres à esquerda e 440 px à direita. O Figma tinha o mesmo desvio.
- **Causa:** O que estava no centro era o conjunto de lista de categorias e painéis. A lista não tem fundo, então só os painéis pesam na tela. Nas telas dos aparelhos, a barra lateral de 64 px causava um desvio de 32 px. A barra de rolagem sobreposta não influi; a clássica, que ocupa 21 px, somava mais 10,5 px para o outro lado. Abaixo de 800 px, a margem direita também era até 8 px maior que a esquerda.
- **Comportamento desejado:** Painéis no centro da janela, com e sem barra de rolagem, sempre que houver largura para isso.
- **Solução:** O lado direito repete a largura da lista ou da barra lateral. Os painéis das Configurações continuam com até 800 px. O centro não os deixa com menos de 640 px. Entre 937 e 1184 px de janela há uma transição: os painéis ficam em 640 px, e o vazio à direita cresce até eles chegarem ao centro. Até 936 px, o conjunto ocupa a janela, com margens iguais.
- **Critérios de aceite:**
  - Configurações: painéis no centro a partir de 1184 px de janela; até 936 px, conjunto com margens iguais; entre os dois, a transição, sem passar do centro.
  - Telas dos aparelhos: conteúdo no centro a partir de 1104 px; abaixo disso, margens iguais ao lado da barra lateral.
  - O mesmo com a barra de rolagem sobreposta e com a clássica, sem rolagem horizontal em 360 px.
  - Pesquisa da REF-075 alinhada à borda direita dos painéis.
- **Protótipo:** [prancha no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=991-150238).
- **Resultado:** [validação da REF-087](../TESTING.md#ref-087--painéis-no-centro-da-janela).
- **Relacionadas:** REF-006 e REF-075.

### REF-088 — Balanço Chat/Game não acompanha os botões do headset

- **Data:** 27/12/2026
- **Status:** Concluída (28/12/2026, merge do PR #151 autorizado pelo usuário). Desenho aprovado por ele em 27/12/2026. O ensaio de leitura passou no A50 em 27/12/2026, e o código usa os valores medidos. Na Onda 8 (v0.5.0).
- **Área:** Controles do ASTRO A50
- **Categoria:** Funcionalidade e interface
- **Comportamento anterior:** Os botões Game e Chat do headset mudam o que se ouve, e a barra fica parada. Não é regressão: nenhuma versão leu essa posição; a barra mostrava só o balanço feito no computador.
- **Comportamento desejado:** A própria barra se move, como o usuário pediu.
  - Vale o último ajuste. Ao apertar um botão do headset, o balanço do computador volta ao neutro.
  - Arrastar continua funcionando, baixando no computador a saída mais alta.
  - Com o headset todo de um lado, a barra trava na ponta e diz qual botão apertar.
  - Com o headset desligado ou sem leitura, tudo como antes.
- **No aparelho:** o app e o mudo nas pontas passaram em 28/12/2026. **Falta:** saber se o que se ouve segue a posição em linha reta.
- **Protótipo:** [prancha no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/?node-id=993-130085).
- **Resultado:** [validação da REF-088](../TESTING.md#ref-088--balanço-que-acompanha-os-botões-do-headset).
- **Relacionadas:** REF-018, REF-071 e REF-070.
- **Evidência:** pedido do usuário por voz em 26/12/2026.

### REF-092 — Avisar que o mouse recusou a gravação por bateria baixa

- **Data:** 29/12/2026
- **Status:** Concluída (29/12/2026, merge do PR #158). Protótipo aprovado pelo usuário no mesmo dia. O aviso só foi testado com mouse simulado. Na Onda 9 (v0.6.0).
- **Área:** Controles do Logitech DEX
- **Categoria:** Prototipação e Design System (aviso novo)
- **Comportamento anterior:** O Alloy reconhecia a recusa por carga baixa ao gravar no mouse, mas a tela não dizia esse motivo.
- **Comportamento desejado:** Uma mensagem curta diz que a bateria está baixa e que nada foi gravado. Os ajustes continuam como "Não gravado".
- **Diretrizes:** Desenhar primeiro no Figma, nos dois temas, com os componentes existentes. Textos em português e inglês. Não gravar no mouse real para testar.
- **Critérios de aceite:**
  - Com o mouse simulado em carga baixa, o motivo aparece e os ajustes continuam pendentes.
  - As outras falhas de gravação mantêm o próprio texto.
- **Protótipo:** [prancha no Figma](https://www.figma.com/design/BPqIR4TuYpbu9PRTdNOp88/Alloy-Engine?node-id=1001-131199).
- **Resultado:** [validação da REF-092](../TESTING.md#ref-092--recusa-por-bateria-baixa).
- **Relacionadas:** REF-050.
- **Evidência:** `Failure::LowBattery` no código e escopo aprovado pelo usuário em 29/12/2026.
