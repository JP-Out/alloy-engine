# Alloy Engine — Configurações do aplicativo

Especificação de produto para as preferências globais abertas pela engrenagem do cabeçalho. Os requisitos abaixo orientam a implementação e os gates de integração. O protótipo representa a composição e alguns estados.

| Responsabilidade | Local |
| --- | --- |
| Padrões do aplicativo, comportamento da janela, inventário, diagnóstico e política de notificações | Configurações globais |
| Exceção à política de bateria de uma unidade | Configurações do dispositivo › Bateria |
| Representação visual do teclado de uma unidade | Configurações do dispositivo › Preferências |
| Ajustes nativos, como volume dos alertas do ASTRO A50 | Configurações do dispositivo, conforme capacidade |
| Identificação, USB, firmware, conexão e telemetria | Leitura nas Configurações do dispositivo |

## Navegação e interação

Manter o menu lateral visível e rolar apenas o painel de conteúdo. Cada item aponta para uma seção por ID estável. A categoria ativa usa fundo discreto e indicador azul vertical, com a mesma geometria dos demais itens.

- O Scroll Spy usa o contêiner de conteúdo. Ativar o último título que cruzou a linha de referência perto do topo. Antes do primeiro título, ativar Geral. Ao alcançar o fim da rolagem, ativar Sobre mesmo que seu título fique abaixo da linha. Recalcular após redimensionamento, mudança de idioma ou alteração do conteúdo.
- Ao escolher uma categoria, rolar até seu título e destacar o destino. Durante a rolagem programática, manter o destino selecionado. Retomar o Scroll Spy ao chegar ao alvo ou quando a pessoa interromper o movimento. Com teclado, levar o foco ao título ao seguir um destino. A rolagem manual conserva o foco. Movimento reduzido ou animações desligadas tornam o deslocamento instantâneo.
- Listas simples seguem o [padrão contextual](DESIGN_SYSTEM.md#seleção-e-estados). Preservar o valor salvo e a geometria de dependências desabilitadas. Explicar, por exemplo, que o início minimizado requer inicialização automática e bandeja e que o limiar exige avisos globais. Diferenciar restauração por ícone e cor semântica e confirmar explicitamente antes de gravar.

### Pesquisa

O campo fica na linha do título e continua à vista com a página rolada (REF-075). Ctrl+F leva a ele. Até 580 px de largura, só a lupa aparece, e o campo aberto ocupa o lugar do título.

- Com algo digitado, a página mostra só as linhas encontradas, nos seus cards e com o próprio controle. A lateral mostra quantas há em cada categoria e desabilita as vazias.
- Cada termo precisa começar uma palavra do rótulo, das opções do seletor ou da lista de outras palavras em `src/features/settings/search.ts`. Português e inglês valem sempre, sem acento nem maiúscula. O nome de uma categoria traz todas as linhas dela.
- **Nos aparelhos** lista os ajustes das Configurações de cada aparelho à mostra na Home. O clique abre essa tela; nada é ajustado ali.
- Com animações, o bloco que a busca traz sobe como os cards; os que já estavam ficam parados, e limpar devolve a página na hora ([movimento](docs/ANIMACOES.md)).
- Limpar o campo ou apertar Esc devolve a página inteira, na rolagem de antes. Esc no campo vazio sai do campo; o seguinte fecha as Configurações.
- As linhas de fora ficam escondidas, não desmontadas: uma mudança em curso continua. Se a prévia ou a falha de uma importação chegar com a linha dela escondida, a pesquisa é limpa e a página vai até a linha.
- Uma linha nova nas Configurações entra também no catálogo de `search.ts`; o teste de integração falha se ela faltar.

## Geral

| Preferência | Inicial | Comportamento e dependências |
| --- | --- | --- |
| Idioma | Idioma do sistema | Usar Português, English ou Idioma do sistema. Em português, carregar pt-BR. Quando o idioma do ambiente estiver fora do catálogo, usar português. Traduzir imediatamente a interface, preservando rota e foco. |
| Iniciar com o sistema | Desligado | Registrar na sessão do usuário, sem privilégios administrativos. Validar o mecanismo da distribuição e evitar duas instâncias. Falha de integração mantém a alteração disponível para nova tentativa e informa o estado efetivo. |
| Iniciar minimizado | Desligado | Aplica-se ao início automático. Habilitar quando Iniciar com o sistema estiver ligado e houver bandeja funcional. Abrir normalmente pelo launcher. Sem bandeja na abertura, mostrar a janela. Se ela desaparecer depois, a janela continua oculta (REF-079). |
| Ao fechar a janela | Encerrar | Encerrar ou Minimizar para a bandeja, inclusive quando o pedido vier do gerenciador de janelas ou da decoração nativa. Exigir bandeja confirmada para ocultar a janela. Com a opção efetiva de bandeja, manter processo e oferecer Abrir e Sair. Sem bandeja, fechar encerra a sessão do aplicativo. |
| Restaurar última visualização | Ligado | Restaurar rota funcional e contexto recente de uso, com fallback à Home se o dispositivo, categoria ou capacidade não estiver disponível. Nunca restaurar modais, diagnósticos abertos ou operações pendentes. Desligado inicia na Home pela visualização padrão. |

A primeira implementação Linux deve validar XDG Autostart com o pacote instalado e com a sessão Hyprland alvo. A inscrição pertence ao canal Stable, e o canal Dev não cria uma por padrão ([política de release](RELEASE_POLICY.md#5-empacotamento-inicial-para-arch-linux)). Uma sessão que não consuma entradas XDG pode precisar de integração de usuário específica. Verificar host/watcher de bandeja e caminho de recuperação da janela antes de ocultá-la. Reavaliar a disponibilidade em troca de sessão. Encerrar cancela observadores e conclui a persistência local em andamento de forma consistente. Reiniciar ou fechar não dispara gravações nos periféricos. [XDG Autostart](https://specifications.freedesktop.org/autostart/latest/) · [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest/markup.html) · [Barras no Hyprland](https://wiki.hypr.land/useful-utilities/status-bars/)

### O que cada sistema mostra (REF-069)

A linha para copiar é exclusiva do Hyprland que não lê a pasta de início automático. Nenhum outro sistema a mostra (decisão do usuário em 24/12/2026).

| Sessão | Com a chave ligada |
| --- | --- |
| GNOME, KDE, XFCE, Cinnamon, MATE, LXQt, LXDE, Budgie, Unity e Pantheon | Só a chave. O ambiente lê a pasta |
| Qualquer sessão com `xdg-desktop-autostart.target` ativo, como o Hyprland iniciado pelo uwsm | Só a chave. O systemd lê a pasta |
| Hyprland sem esse alvo ativo | “Cole a linha na configuração do Hyprland para concluir.” e **Copiar linha**, até a primeira abertura pela linha |
| Sessão desconhecida | “Esta sessão pode não abrir o Alloy sozinha.”, sem linha para copiar |
| Canal Dev, ou Stable fora de `/usr/bin` | Chave bloqueada: “Disponível só na versão instalada.” |

- A chave mostra o registro real, `~/.config/autostart/com.alloyengine.desktop.desktop`. Se o ambiente gráfico o desligar, ela aparece desligada.
- O registro e a linha do Hyprland chamam `alloy-engine --autostart`. Sem registro ativo, essa chamada sai sem abrir nada; com o Alloy já aberto, sai sem trazer a janela para a frente.
- O Alloy não edita os arquivos do Hyprland. A linha sai em Lua ou, se só existir `hyprland.conf`, no formato antigo.
- Colar a linha no fim da configuração do Hyprland, fora de qualquer bloco. Dentro de um `hl.on("hyprland.start", …)` já existente, o Hyprland a ignora. O texto da tela não muda (decisão do usuário em 24/12/2026).
- **Iniciar minimizado** vale só para essa chamada. O Alloy espera a bandeja por 20 segundos; sem ela, mostra a janela. Se a bandeja sumir depois, a janela continua oculta (REF-079). O ícone fica na bandeja até a janela ser aberta, mesmo com **Ao fechar a janela** em Encerrar.
- Importar configurações muda o registro só depois da confirmação da prévia. Restaurar padrões o remove.

## Aparência

| Preferência | Inicial | Comportamento e dependências |
| --- | --- | --- |
| Tema | Acompanhar o sistema | Claro, Escuro ou Acompanhar o sistema. Aplicar pelo Design System. Durante o acompanhamento, reagir ao sinal de aparência da sessão quando disponível. Usar Escuro como fallback estável e reavaliar ao recuperar o sinal. O atalho do cabeçalho alterna entre aparências efetivas e registra a opção explícita na mesma preferência. |
| Visualização padrão da Home | Grade | Grade ou Lista. Usar na primeira abertura, sem sessão anterior ou com restauração desligada. Alternar na Home altera a sessão; o seletor em Configurações define o padrão e vale para o próximo contexto inicial. Voltar de uma tela conserva a apresentação e a rolagem correntes. |
| Animações da interface | Ligadas | Governa todo o movimento da interface ([catálogo](docs/ANIMACOES.md)). Desligada, nada anima nem mantém temporizador de animação. Movimento reduzido do ambiente prevalece, mesmo com a preferência ligada. Suspender trabalho visual com janela oculta. A prévia RGB tem controle próprio, respeitando também movimento reduzido. |

A janela não tem preferência: segue o ambiente ([política](ARCHITECTURE.md#decoração-e-controles-de-janela)). A opção **Controles de janela** saiu na REF-073. O campo `windowControls` continua no banco e nos arquivos exportados, com o valor que tinha, só para que outras versões os leiam. Ele não tem efeito nem aparece na tela, e a importação não o anuncia.

O atalho do cabeçalho e o seletor global gravam a mesma preferência de tema. Acompanhar o sistema usa o sinal da WebView. A Home separa a apresentação da sessão do padrão inicial. Ao reabrir, a restauração usa a última apresentação quando houver uma escolha registrada. Voltar das Configurações conserva a rota, o foco e a rolagem correntes.

## Dispositivos

| Preferência | Inicial | Comportamento e dependências |
| --- | --- | --- |
| Detecção automática | Ligada | Observar eventos de presença e atualizar o inventário. Desligar pausa a inclusão automática; manter leitura inicial; **Recarregar** ou F5 incluem os aparelhos novos (REF-085). Observar a remoção de conexões já abertas para invalidar controles. |
| Exibir desconectados | Desligado | Exibe conhecidos com estado Desconectado. Dados históricos expõem idade ou indisponibilidade. |
| Exibir identificados sem suporte | Desligado | Exibe somente candidatos de classes relevantes já identificados, com estado Sem suporte e sem acesso a operações físicas. Dispositivos estranhos ao escopo continuam omitidos. |
| Ordenação | Nome (A–Z) | Nome (A–Z), Nome (Z–A), Categoria, Último acesso e Ordem personalizada. Aplicar a mesma ordem na grade e na lista. Reutilizar o comparador de nomes e a mesma ordem de categorias nas duas visualizações. |

Descoberta por udev identifica candidatos. A compatibilidade depende do adaptador, da identidade e das evidências exigidas para o modelo e a revisão. Um dispositivo compatível pode ter somente determinadas capacidades liberadas. Manter permissões insuficientes como estado próprio, com orientação para recuperar acesso.

### Último acesso e ordem personalizada

- Registrar acesso quando uma abertura intencional a partir de um card, item ou destino direto confirmado troca o contexto para a tela de um periférico. Evitar duplicatas na troca de abas do mesmo dispositivo e na restauração automática da sessão. Consultas, conexões, desconexões, descoberta e tarefas de fundo não contam.
- Persistir o último instante de acesso indexado pela identidade estável. Mostrar os acessos mais recentes primeiro. Em empate ou no grupo de nunca acessados, usar nome ascendente por colação do idioma, categoria e chave estável. Na ordem por categoria, usar as categorias do catálogo e desempatar por nome e chave.
- Conservar o foco, a rolagem e a ordem durante hover, foco dentro da lista, gesto de reordenação ou diálogo aberto. Publicar a nova ordem ao preparar uma entrada na Home ou em ponto ocioso sem gesto; se o retorno restaura um snapshot, aplicar depois da retomada da interação. A escolha explícita de modo de ordenação aplica a nova ordem imediatamente e mantém o foco no dispositivo quando possível.
- Na ordem personalizada, persistir sequência de identidades estáveis, com arraste e alternativa por teclado na Home. Acrescentar itens novos no fim, em ordem estável. Conservar a posição de itens conhecidos quando filtrados ou desconectados. Unidades indistinguíveis não recebem histórico ou posição individual persistente.

## Teclados

| Preferência | Inicial | Comportamento e dependências |
| --- | --- | --- |
| Detectar layout e formato | Ligado | Tenta identificar geometria física por campo. A política atua sobre teclados que usam o padrão global. |
| Layout padrão | ABNT2 | ABNT2, ANSI, ISO e variantes efetivamente suportadas pelo renderer. É fallback no automático e escolha direta no modo manual. |
| Formato padrão | Full Size | Catálogo planejado inclui Full Size, 96%, TKL, 75%, 65%, 60% e 40%. Listar somente perfis presentes e compatíveis com as escolhas da versão. |
| Animações da prévia RGB | Ligadas | Ativa animação somente para efeitos com representação disponível. Mostrar estado estático quando desligada ou com movimento reduzido. A preferência tem efeito apenas no renderer. |
| Fluidez da prévia | Equilibrada | Opções propostas Econômica, Equilibrada e Alta. Usar tetos de 24, 30 e 60 quadros/s como metas de implementação. A taxa efetiva pode ser menor. Desabilitar quando a prévia animada estiver off ou suspensa por movimento reduzido e preservar o valor escolhido. |

### Resolução da representação

1. **Personalizar** usa o par individual explicitamente confirmado. Essa escolha tem prioridade sobre detecção e preferências globais. **Usar padrão global** é o estado inicial para novos teclados e reavalia a política corrente. O card **Preferências** mostra **Representação do teclado**, **Layout** e **Formato**. Herdado mostra os valores efetivos para consulta em seletores desabilitados; Personalizar libera os campos com o par efetivo como ponto de partida.
2. No padrão global, com automático desligado, usar o par padrão escolhido. Com automático ligado, resolver cada campo de modo independente e marcar **Detectado** somente com evidência física confiável ou variante inequívoca do catálogo. Cruzar modelo, variante, descritores, interfaces e revisão. Preencher o campo inconclusivo pelo padrão compatível e indicar **Padrão visual**. Quando a combinação faltar, resolver para o par padrão disponível e preservar a informação parcial para diagnóstico.
3. Os seletores consultam os pares realmente renderizáveis. Ao trocar um campo, manter o outro se compatível. Se for incompatível, mostrar as opções restantes e pedir escolha antes de confirmar o par. Se uma atualização retirar um par salvo, manter a intenção armazenada, indicar a indisponibilidade e usar temporariamente a política global. Usar IDs estáveis de layout e formato; os percentuais rotulam formatos.
4. Persistir modo e par individual por identidade estável. Voltar ao padrão global limpa a exceção ativa. Sem identificador único, persistir pelo modelo reconhecido; unidades indistinguíveis compartilham a escolha ([preferências por modelo](DATA_MODEL.md#preferências-por-modelo-migração-005)). Reavaliar na reconexão sem sobrescrever a preferência. VID/PID partilhado, idioma, configurações XKB e códigos lógicos de teclas são insuficientes isoladamente para afirmar geometria física.
5. Atualizar somente o desenho do teclado. Layout de digitação, XKB/Hyprland, mapeamento físico, associações de zonas e parâmetros do firmware seguem inalterados pelo controle de representação. Divergência entre perfil visual e mapa comprovado desativa a animação por tecla que depender dessa associação.

Suspender o loop da prévia quando a janela estiver oculta, a área sair da visão ou a aplicação perder a visibilidade. Descartar quadros intermediários e reduzir a cadência se CPU/GPU ou energia exigirem. Retomar a partir do último estado confiável de forma fluida. Medir os tetos propostos na WebView Linux. Escala de fluidez não regula polling HID nem envio de comandos. [Arquitetura da prévia](RGB_EFFECT_PREVIEW.md) · [VATA PRO](REDRAGON_VATA_PRO.md)

## Notificações

| Preferência | Inicial | Comportamento e dependências |
| --- | --- | --- |
| Notificar bateria baixa | Desligada | Chave global do Alloy. Suspende avisos de todos os dispositivos quando desabilitada e conserva limiares e exceções. |
| Limiar padrão | 20% | 5% a 50%, em passos de 5%. Disponível com a política global habilitada. Herdado por novos dispositivos; alterar reavalia somente a próxima amostra válida. |
| Conexão e desconexão | Desligada | Eventos confirmados de dispositivos acompanhados. A primeira enumeração estabelece base, sem emitir notificações em lote. Deduplicar reenumerações breves e publicar o estado final. |
| Erros de comunicação | Ligada | Avisar falhas relevantes que persistem e exigem atenção enquanto a janela estiver oculta. Se a janela estiver em uso, preferir feedback local. Suprimir tentativas transitórias e repetir apenas ao mudar a causa ou surgir novo episódio após recuperação. |

### Política de bateria baixa

- Modos por unidade com telemetria de bateria: **Usar padrão global**, **Personalizar** e **Desativar**. Usar padrão global é o inicial. Personalizar expõe o mesmo domínio de limiar e, com a chave global ligada, prevalece. Desativar silencia apenas a unidade. Ao voltar ao padrão, resolver o limiar global vigente. Com a chave global desligada, manter modo e limiar individuais visíveis, com explicação da suspensão e edição disponível localmente.
- Uma notificação exige amostra recente validada pelo adaptador, identidade presente, telemetria conectada, condição confirmada de que não carrega e percentual menor ou igual ao limiar. Em caso de estado de carga ambíguo, valor antigo ou leitura ausente, suspender a decisão. Tratamento de idade e flags depende do adaptador. O status da base do A50 sozinho não confirma a condição do fone.
- **Confirmar no tempo, em todos os aparelhos.** O percentual informado pode oscilar dezenas de pontos em minutos: o mouse DEX respondeu 65%, 50% e 36% em dois minutos e meio. O aviso só sai com três leituras no limiar ou abaixo dele, ao longo de pelo menos cinco minutos. Uma leitura alta isolada no meio não recomeça a contagem; duas seguidas recomeçam. Assim, uma carga baixa que oscila também é avisada. Falta de resposta não conta nem recomeça. O rearme por percentual pede três leituras altas seguidas, no mesmo prazo; carga confirmada rearma na hora. Com a janela oculta, o aviso leva pouco mais de cinco minutos no A50 e cerca de dez no mouse, que é lido a cada cinco. Vale para qualquer modelo com bateria, inclusive os que vierem. Uma leitura errada que persista por esse tempo ainda gera aviso. A tela continua mostrando o que o aparelho responde.
- Emitir no máximo uma vez por episódio. Persistir a confirmação do episódio por identidade e limiar. Rearmar após carga confirmada ou leituras confirmadas de pelo menos cinco pontos percentuais acima do limiar. Ausência, desconexão breve, alternar a chave e reiniciar conservam o estado. Mudança de limiar cria contexto de elegibilidade a partir da próxima leitura válida, sem republicar um episódio ainda aberto. Validar rearme após mudança de limiar e gesto de sincronização.
- Notificações são do Alloy. O volume de alertas sonoros do ASTRO A50 continua como configuração nativa separada. Monitorar em primeiro plano e, mediante escolha explícita de manter o aplicativo na bandeja, com o processo ativo. Encerrar para a monitoração. Serviço de usuário separado fica condicionado a uma estratégia futura explícita. Usar o serviço de notificações da sessão, verificar disponibilidade e tratar rejeição ou indisponibilidade sem indicar entrega. Registrar o aceite do serviço para deduplicar, respeitar a política da sessão e limitar tentativas após falha. [Notificações do desktop](https://specifications.freedesktop.org/notification/latest/index.html) · [Telemetria e alertas do A50](ASTRO_A50.md#configurações--preferências-do-dispositivo)

## Dados e diagnóstico

| Ação | Comportamento |
| --- | --- |
| Exportar configurações | Seletor de arquivo e JSON com identificador do produto, versão do esquema, preferências aplicáveis e exceções compatíveis. Gravar atomicamente. Excluir telemetria, histórico de acesso, logs, segredos e biblioteca de presets; presets têm fluxo próprio. Excluir números de série, caminhos e nomes da máquina. Vincular exceções a referências portáteis anônimas e exigir associação explícita na importação quando a identidade não puder ser confirmada. |
| Importar configurações | Importação explícita com limite de tamanho, validação de tipo, faixa, chave e versão, migrações conhecidas e prévia do que mudará. Preservar valores ausentes; descartar desconhecidos com aviso. Uma versão superior incompatível bloqueia o lote. Confirmar, então gravar em uma transação. Nunca executar conteúdo do arquivo. Efeitos do SO podem exigir confirmação e checagem de disponibilidade; não iniciar serviços pelo conteúdo do arquivo nem escrever no hardware. |
| Consultar registros | Exibir histórico local com horário, nível, componente e mensagem sanitizada. Usar anel de retenção limitado por tamanho e idade. Nunca gravar áudio, digitação, cargas HID brutas por padrão, credenciais, caminhos pessoais ou identificadores de unidade desnecessários. |
| Exportar registros | Exibir prévia sanitizada e solicitar o arquivo de destino. Permitir selecionar intervalo. Nenhum envio automático. |
| Restaurar preferências padrão | Pedir confirmação. Restaurar preferências globais e remover exceções locais por dispositivo explicitadas na confirmação; preservar biblioteca de presets, histórico de acessos, registros e conteúdo físico. Reconciliar a inscrição de início automático pertencente ao Alloy e refletir falha da integração. |

O nome personalizado é uma exceção por dispositivo. A prévia de importação identifica a unidade de destino a partir da associação confirmada. Na restauração global, listar a remoção de nomes personalizados quando ela fizer parte do reset. [Contrato de portabilidade](DATA_MODEL.md#nome-de-exibição-do-dispositivo)

## Sobre

Mostrar versão da build empacotada e dados de ambiente estritamente pertinentes, como sistema, sessão e arquitetura. Exibir licença, endereço do repositório e créditos provenientes de metadata do projeto e do empacotamento, quando disponíveis. Campos ausentes ficam neutros, com ação indisponível se faltar destino. **Atualizações** mostra a situação (conferida, baixando, pronta, falhou) e a ação dela, e **Baixar atualizações automaticamente** liga a busca periódica (REF-089, [política de release](RELEASE_POLICY.md#8-atualizações-e-recuperação)). Com uma versão pronta, o cabeçalho mostra **Atualização pronta**. No canal Development e no pacote do Arch, a linha diz que a instalação não se atualiza sozinha.

## Persistência, disponibilidade e aceite

- Tauri/React envia comandos semânticos ao núcleo Rust. Usar SQLite com esquema versionado e confirmação automática após escolha concluída. Agrupar mudanças dependentes na mesma transação. Em falha, restaurar ou sinalizar o último estado válido, manter contexto e oferecer nova tentativa. Salvar tema, idioma e opções locais mesmo sem hardware conectado. Mudanças dependentes do ambiente distinguem valor solicitado, suporte e estado efetivo.
- Preferir controles desabilitados com ajuda sucinta quando a indisponibilidade for temporária ou específica da sessão. Exibir apenas opções aplicáveis ao catálogo atual. Proteger a transição com fallback visível da janela e recuperação de foco. Os campos de informações usam origem e disponibilidade explícitas.
- Validar no Arch/Hyprland com e sem host de bandeja, notificações, sinal de tema e suporte a movimento reduzido. Testar fallback ao reiniciar, acesso por teclado, inventário ambíguo, ordenação estável nas duas vistas, edição de exceção desconectada, exportação e importação inválida sem mudança parcial e restauração sem tráfego de escrita no hardware.
- Comparar amostra válida, antiga, carga, fone off, reconexão, limiar global versus individual, prevalência de desativação global, rearme, reinício e falha de notificação. Conferir no renderer variantes inequívocas, evidência parcial, par removido, retorno à herança, catálogo de pares suportados e suspensão da animação.

Configurações globais no Figma (referência interna) · Estados de personalização (referência interna) · [Especificação de telas](DEVICE_UI_SPEC.md) · [Design System](DESIGN_SYSTEM.md)

## Disponibilidade na Etapa 03

- Português e English são os catálogos disponíveis.
- No Linux, o fechamento na bandeja depende de host StatusNotifier confirmado e de registro do ícone do Alloy. O menu oferece Abrir e Sair. Se o host desaparecer com a janela oculta, por exemplo ao encerrar a Waybar, a janela continua oculta: o ícone volta junto com a barra, e abrir o Alloy pelo lançador também a mostra (REF-079). Iniciar com o sistema e Iniciar minimizado seguem [a tabela por sessão](#o-que-cada-sistema-mostra-ref-069).
- O inventário continua simulado. Exibir desconectados, ordenação e registro de acesso intencional têm efeito agora. Inclusão física e candidatos ainda sem suporte dependem dos adaptadores futuros. A ordem personalizada usa arraste ou Alt + setas na Home.
- O catálogo da representação oferece ABNT2, ANSI e ISO em Full Size, TKL, 75%, 65% e 60%, com desenho para todos os pares (REF-025). O JSON e o núcleo validam a precedência de exceções de teclado e bateria. A detecção usa a variante do catálogo de modelos. Os cenários simulados não notificam a sessão.
- A seção Sobre mostra versão e ambiente da build. Projeto privado e licença ainda indefinida aparecem como informações.

## Disponibilidade na Etapa 04

A preferência de detecção automática regula a inclusão de novas conexões no inventário do sistema. Enumeração inicial, **Recarregar** e acompanhamento de remoções continuam disponíveis. Após uma interrupção do monitor, revalidar unidades conhecidas preserva a escolha de detecção automática. Evidência insuficiente mantém a conexão inconclusiva e oferece busca manual; dispositivos novos continuam sujeitos à preferência de inclusão. Os filtros de desconectados e de candidatos sem suporte atuam sobre o mesmo inventário da grade e da lista. O último acesso a uma conexão sem identidade persistente dura até sair. A ordem personalizada gravada e as exceções individuais exigem identidade persistente. Restauração e exportação aplicam o escopo do modo ativo para exceções; preferências globais continuam comuns. Notificações reais de bateria seguem condicionadas à sua própria integração.

## Contratos complementares

A [arquitetura](ARCHITECTURE.md) define integração com a sessão e o [modelo de dados](DATA_MODEL.md) define transações, escopo de exportação, migrações e estado de notificação. A fluidez é um teto solicitado, independente da taxa efetiva de desenho; reduzir a cadência não altera a preferência. O tratamento visual da restauração segue os [estados interativos do Design System](DESIGN_SYSTEM.md#estados-interativos).

### ASTRO · Uso da política individual

A tela Bateria do A50 reutiliza o padrão global, a opção personalizada e a desativação. A preferência individual é persistida em transação para identidades compatíveis quando verificadas, inclusive nas fixtures de demonstração. Desligar avisos globalmente preserva a exceção. O A50 real, sem identificador único, usa a política do modelo, e o episódio já avisado também é guardado pelo modelo, o que evita repetir o aviso depois de reconectar ou reiniciar. O volume de alertas nativos continua independente da política de notificação.

Na Etapa 05.1, a máquina de episódios entrega ao armazenamento um checkpoint após a confirmação do serviço e outro após o rearme confirmado. O teste reabre o estado serializado para conferir a continuidade. A tabela `battery_episodes` (migração 006) guarda esse estado desde a REF-026.

### Emissão das notificações (REF-026)

- **Envio.** `src-tauri/src/platform/linux/notifications.rs` avalia cada publicação do inventário real e chama `org.freedesktop.Notifications`. Conteúdo e regras ficam no núcleo (`crates/alloy-core/src/notification.rs`). A demonstração não cria esse canal. Clicar na notificação abre a janela quando o serviço anuncia `actions`.
- **Conexão e desconexão.** A mudança precisa ficar estável por 3 s. Sem identificador único, a contagem é por modelo. Vale para a conexão USB (a base do A50 e o teclado); ligar ou desligar o fone não notifica.
- **Erros de comunicação.** Falha de comunicação do A50 que dura 10 s com a janela sem foco. Enquanto o Alloy ainda prepara a segurança física, ao abrir, nenhum dispositivo conta como falha, seja qual for o modelo (REF-081). Permissão negada e aparelho em uso por outro canal não contam, porque reconectar a base não os resolve. Uma entrega recusada é tentada até três vezes, com 60 s de intervalo.
- **Leitura em segundo plano.** Com bateria baixa ou erros de comunicação ligados, o estado e a bateria do A50 continuam sendo lidos (só consultas, 30 s e 45 s) quando nenhuma tela os pede. O nó e a trava do aparelho são liberados entre as leituras, para o outro canal poder usá-lo. Sem nenhum dos dois avisos, a leitura para com a janela oculta, como antes.
- **Falha do serviço.** O diagnóstico registra `delivery_failed` na primeira recusa e `delivery_restored` quando o envio volta. Nada indica entrega sem o aceite do serviço.
