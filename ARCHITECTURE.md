# Alloy Engine — Arquitetura e contratos de implementação

A Etapa 01 consolida Tauri 2, Rust, React, TypeScript, Vite, Tailwind, shadcn/ui, Lucide, Serde, ts-rs e SQLite via rusqlite. Os contratos previstos para etapas posteriores continuam sujeitos aos gates das especificações.

## Camadas e dependências

| Camada | Responsabilidade |
| --- | --- |
| React/TypeScript | Rotas, estado de apresentação, rascunhos, componentes acessíveis, renderer local |
| Tauri IPC | Comandos semânticos tipados, validação de argumentos e escopo mínimo de permissões |
| Núcleo Rust | Inventário, identidade, capacidades, snapshots, fila e supervisão de sessões |
| Adaptadores | Traduzir operações semânticas em HID ou APIs do sistema; validar modelo, revisão, transporte e domínio |
| Serviços de sessão | PipeWire/WirePlumber, udev, notificações, bandeja, autostart, tema e política de janelas; falhas independentes |
| SQLite | Preferências, biblioteca local, ordem, migrações e retenção de diagnóstico; nunca autoridade do estado físico |

```text
crates/alloy-core/         domínio, DTOs e gerador de contratos
src/                       aplicativo React, componentes, estilos e cliente IPC
src-tauri/
  capabilities/            lista de permissões da janela principal
  migrations/              SQL versionado
  src/
    commands.rs            fronteira semântica
    persistence.rs         conexão SQLite e repositório de preferências
    platform/              política de decoração e leitura da sessão GTK no Linux
    inventory/             catálogo, canal de publicação e autoridade de identidade
    platform/linux/        observadores udev/sysfs e PipeWire
    simulation.rs          inventário determinístico A50/VATA
```

`alloy-core` depende de bibliotecas portáveis e pode ser testado separadamente. GTK é uma dependência condicional do shell Linux. Protocolos futuros ficam independentes de transporte e descoberta. Adaptadores de plataforma traduzirão APIs do sistema e capacidades efetivas conforme houver uso. IDs opacos, DTOs, regras de negócio e UI não recebem caminhos `hidraw`, nós de áudio ou APIs do compositor. Windows e macOS exigirão validação própria de WebView, APIs HID, áudio e políticas do desktop.

A janela principal recebe comandos semânticos enumerados no manifesto e na capability `main`. O contrato do inventário v3 distingue origem, descoberta, reconhecimento, acesso, geração e validade de valor. Serde valida os argumentos no backend. O gerador ts-rs exporta DTOs e versão em `src/lib/contracts.ts`. A WebView usa CSP para recursos locais e IPC. O desenvolvimento permite a folha de estilo do Vite no endereço de loopback.

A persistência inicial abre o diretório local de dados resolvido pelo Tauri em I/O bloqueante isolado. Uma conexão SQLite serializa as operações, ativa chaves estrangeiras e executa a migração com `user_version` em transação. A alteração de tema verifica a revisão antes de gravar e publica o valor após commit. Falha de acesso ou versão incompatível é informada ao renderer. O inventário simulado tem cinco cenários independentes, com revisão interna a cada cenário e origem explícita de simulação. A Home mantém um snapshot comum para grade e lista. A navegação por destino usa ID opaco e conserva foco e rolagem da Home em memória. O tema e a última apresentação têm revisões independentes no SQLite. O cabeçalho é compartilhado entre a Home e os destinos contextuais.

## Identidade, descoberta e ciclo de vida

1. Enumerar candidatos relevantes na abertura, independentemente da inclusão automática. Filtrar por catálogo, verificar modelo/variante/revisão/interface e fingerprint específico antes de escrita; udev e sysfs fornecem correlação. Não identificar pelo nome USB genérico. A50: distinguir base, fone e rotas de áudio. VATA: exigir fingerprint documentado.
2. Atribuir chave estável somente se a identidade for comprovável. Caminhos, números de barramento, hidraw e IDs PipeWire são temporários. Identidade ambígua admite leitura segura da conexão corrente quando inequívoca; não aplicar exceções persistentes nem escrever se houver dúvida sobre o alvo.
3. Atribuir uma geração à conexão e gerações aos contextos que exigem invalidação independente. Revisar o snapshot quando o estado relevante mudar. Remoção e perda de continuidade invalidam os contextos associados. Mudança de permissão ou reenumeração de uma interface invalida o transporte afetado. Cancelar intenções pendentes da geração anterior. Reconexão exige revalidação e mantém operações físicas suspensas até os gates de leitura e escrita.
4. Monitorar remoções sempre; inclusão automática conforme APP_SETTINGS. Busca manual reenumera sem duplicar dispositivos; não chamar rotinas de escrita. Fone off não significa base desconectada. Dispositivo sem suporte não recebe adaptador de escrita.

## Contrato IPC proposto

| Operação | Entrada / saída semântica |
| --- | --- |
| `inventory.list` / `inventory.refresh` | Inventário filtrável, estado da descoberta e revisão; refresh sem efeito físico |
| `device.snapshot` | Chave e geração → capacidades, estado e revisão atual |
| `device.refresh` | Chave e geração, escopo opcional autorizado → releitura |
| `device.apply` | Chave, geração, revisão esperada, ID da capacidade e valor tipado → resultado correlacionado |
| `preset.*` | CRUD local, importação/exportação validada; comandos de memória física separados e com consentimento |
| `settings.get` / `settings.update` | Preferências e revisão; alteração validada e persistida em transação |
| `settings.import/export/reset` | Prévia e confirmação de escopo; nenhuma escrita física |
| `diagnostics.list/export` | Registros sanitizados com intervalo e paginação |

Os nomes pontuados são nomes lógicos, não nomes obrigatórios de funções Tauri. Não criar comando genérico que aceite bytes HID, argumentos de shell ou caminhos arbitrários. Descritores de capacidade: ID, origem `hardware | sistema | alloy`, domínio/unidade, transportes, leitura/escrita liberadas independentemente, disponibilidade, evidência e motivo. Snapshot: chave, geração, revisão, timestamp e validade; campo inclui valor confirmado, salvo se legível, condição e erro. Ausência não é zero. Rascunho não altera snapshot. Resultado de operação: `operationId`, geração, revisão, estado `confirmed | rejected | conflict | partial | unknown`, campos verificados e erro sanitizado. ACK de transporte não comprova estado ou persistência. Revisões e IDs serializados sem perda de precisão (string decimal se exceder inteiro seguro JS).

Eventos conceituais: `inventory.changed`, `device.snapshot.changed`, `operation.changed`, `settings.changed`, `session.capabilities.changed`. Envelope contém versão de contrato, identidade quando aplicável, geração, revisão, instante, payload. Para evitar janela de corrida no boot, assinar eventos antes do snapshot, armazenar temporariamente e aplicar somente eventos mais novos; em lacuna/overflow, obter snapshot novamente. Remover listeners ao desmontar. Descartar eventos de geração antiga, inclusive ACK tardio. Não usar eventos de UI para comandar hardware.

## Operações e segurança

Um escritor por unidade; fila limitada e um comando físico em voo. Serializar recursos de áudio que compartilham rota. Validar identidade, capacidade, faixa, modo, geração e revisão antes de enviar. Coalescer apenas intenções compatíveis, preservar última intenção, não cancelar transação física em curso. Sliders atualizam rascunho durante gesto. Limites específicos seguem ASTRO_A50 e REDRAGON_VATA_PRO (180 ms propostos e limite VATA de 500 ms); não generalizar. Timeout não é permissão de retry; releitura e nova intenção explícita. Falha parcial publica valores reais e só restaura alterações próprias com revisão válida. Persistência física nunca implícita na saída, startup, importação ou reconexão. Gravação A50 exige escopo total de SAVE_VALUES confirmado; ver especificação.

Erros mínimos: `unsupported`, `temporarily_unavailable`, `permission_denied`, `unknown`, `invalid_value`, `stale_revision`, `disconnected`, `timeout`, `conflict`, `partial_failure`, `storage_failure`. Incluir operação, recuperabilidade e mensagem localizada; sem dados pessoais ou relatórios brutos. Retornar estado efetivo quando conhecido.

Permissões Linux: executar como usuário comum; regras udev mínimas para interface pertinente e ACL de sessão; instalação explícita, sem `sudo` no renderer, sem chmod global e sem interceptar digitação. Verificar conflito com configuradores externos; se não houver exclusividade segura, bloquear escrita. Não iniciar daemon/serviço externo sem consentimento. Limitar Tauri capabilities ao necessário, CSP restritiva e conteúdo local; links externos pelo mecanismo autorizado; importar JSON como dados e limitar tamanho. Não registrar teclas, áudio bruto, segredos ou tráfego HID por padrão.

## Decoração e controles de janela

Um adaptador de plataforma do núcleo Rust resolve a política por janela a partir da preferência global, do SO, da sessão gráfica e das capacidades confirmadas do backend de janelas. O cabeçalho compartilhado recebe o estado efetivo e apresenta somente os controles personalizados autorizados. Distinguir a preferência solicitada, o perfil da sessão (`tiling`, `convencional` ou `desconhecido`), o responsável efetivo (`sistema`, `compositor` ou `alloy`) e as ações disponíveis. Se o responsável efetivo for incerto, informar essa condição e omitir os controles personalizados.

- Em Linux, combinar evidências do backend da janela, metadados da sessão corrente quando disponíveis e identificadores XDG. Separar `XDG_CURRENT_DESKTOP` por dois-pontos e comparar nomes completos normalizados. Tratar `XDG_SESSION_DESKTOP` e `DESKTOP_SESSION` como indícios adicionais. Usar uma lista curta de sessões verificadas (Hyprland é o primeiro alvo tiling), associada à sessão da própria janela. Variáveis podem estar ausentes, herdadas ou contraditórias, inclusive em sessões aninhadas. Se os sinais disponíveis não sustentarem a classificação, usar **Desconhecido**. Wayland, X11 e XWayland descrevem o transporte e ajudam a escolher a integração. A classificação não pode depender apenas deles. Nenhum fluxo geral depende de `hyprctl` ou de IPC específico do Hyprland.
- Separar a classificação da sessão da negociação de decoração. Usar o backend nativo do SO e, quando o toolkit expuser evidência suficiente, a decoração efetiva da janela. O compositor pode impor outra política. Um pedido de remoção de decoração, mesmo aceito pela API, não comprova ausência de controles externos. Sem confirmação suficiente, usar a decoração padrão da plataforma e manter os controles personalizados fora do cabeçalho.

| Preferência | Resolução efetiva |
| --- | --- |
| Automático | Em tiling reconhecido, delegar ao compositor e ocultar minimizar, maximizar e fechar personalizados. Em sessão convencional, preferir os controles nativos. Usar os do Alloy apenas quando necessários, com ausência de controles nativos confirmada e ações verificadas. Em sessão desconhecida, usar a decoração padrão da plataforma, com os botões personalizados ocultos. |
| Sempre exibir | Preferir a decoração nativa onde ela puder oferecer controles adequados. Se ela não estiver disponível e a janela puder exibir controles próprios sem sobreposição, mostrar somente as ações verificadas. Se o ambiente impedir a escolha, aplicar o modo seguro e informar a limitação. |
| Ocultar | Suprimir os controles personalizados. Solicitar a remoção dos controles nativos apenas quando o backend permitir e continuar existindo um meio acessível de gerenciar e fechar a janela. Quando o ambiente exigir decoração nativa, conservá-la e informar a limitação. |

Respeitar as convenções do SO, como posição dos controles no macOS e comportamento nativo de restaurar ou tela cheia. A disponibilidade de cada ação depende das capacidades efetivas da janela. Resolver o estado antes da primeira exibição quando possível. Reavaliar após mudança de preferência ou de capacidade conhecida. Aplicar mudanças a quente somente quando a plataforma mantiver a janela recuperável e sem controles duplicados. Se a alteração exigir recriação, conservar a decoração efetiva e aplicar na próxima inicialização da janela, com aviso sucinto em Aparência. O renderer não configura decorações por rota. [Preferência em Aparência](APP_SETTINGS.md#aparência) · [Padrão visual](DESIGN_SYSTEM.md#controles-de-janela-no-cabeçalho)

**Fechamento.** Encaminhar o pedido normal de fechamento da janela principal, feito pelo compositor, decoração nativa, atalho do sistema ou botão Alloy, ao mesmo fluxo no backend (por exemplo, `WindowEvent::CloseRequested` no Tauri). Em **Encerrar**, seguir a rotina de desligamento do aplicativo uma vez. Em **Minimizar para a bandeja**, interceptar o pedido e ocultar somente com bandeja funcional e caminho de retorno confirmado. Se a bandeja já estiver indisponível, seguir o fallback de encerramento. Se a operação de ocultar falhar, manter a janela acessível e indicar a falha. Se o host desaparecer enquanto a janela estiver oculta, recuperar a janela. A ação explícita **Sair** e a finalização solicitada pela sessão do SO encerram de fato. Uma terminação forçada pode impedir a aplicação da política. Minimizar normalmente é uma ação de janela separada. [Evento de fechamento do Tauri](https://docs.rs/tauri/latest/tauri/enum.WindowEvent.html#variant.CloseRequested) · [XDG Desktop Entry](https://specifications.freedesktop.org/desktop-entry/latest-single/) · [Negociação xdg-decoration](https://wayland.app/protocols/xdg-decoration-unstable-v1)

### Implementação da fundação

A janela nasce invisível e solicita decoração de acordo com a política Automático antes de ser apresentada. O Linux combina o backend GTK efetivo com os identificadores XDG da sessão. Hyprland reconhecido em GTK Wayland delega o gerenciamento ao compositor. Sessões convencionais, contraditórias ou desconhecidas conservam a decoração padrão. A fundação não expõe comandos de janela à WebView. O compositor pode impor sua própria decoração e o Tauri não fornece, por essa chamada, confirmação dos controles externos efetivos.

Sempre exibir e Ocultar existem na política interna testável. A fundação ainda não grava essa preferência nem oferece o seletor. O fechamento normal encerra a janela principal. Bandeja e interceptação para ocultação pertencem à integração de sessão futura.

### Configurações globais · Etapa 03

O renderer usa uma página contínua com atalhos de seção e um único snapshot de preferências. O botão do cabeçalho abre a página sobre o contexto da rota corrente. Tema, catálogo de idioma e redução de movimento são aplicados no renderer. A revisão global protege preferências, nomes e ordem. A sessão e o histórico de acesso não substituem essa revisão. A origem do inventário continua simulada e independente das preferências.

O IPC v2 é aditivo e expõe operações semânticas de configuração, sessão, renomeação, ordem, prévia/confirmar/cancelar importação, exportação, restauração e registros. Os serviços de janela e os seletores GTK ficam na borda do shell. O renderer fornece intenção e dados tipados. O usuário seleciona o arquivo no diálogo nativo, o backend controla o acesso e nenhum comando IPC recebe um caminho arbitrário.

O Linux usa a política existente de decoração e a bandeja do Tauri. Após confirmar uma alteração direta, importação ou restauração, o backend publica a política de fechamento enquanto a fila de gravação ainda está serializada. A confirmação da operação aguarda a tentativa de reconciliar a bandeja. O evento do compositor consulta a política em memória e exige host registrado e item ativo do Alloy para ocultar a janela. A UI consulta a disponibilidade na inicialização, ao alterar a política e ao recuperar foco. O verificador de recuperação só roda com a janela oculta. Sessões sem host continuam encerrando pelo compositor, preservando a escolha local. Autostart precisa de validação do pacote na sessão XDG alvo antes de oferecer registro. O núcleo continua independente de GTK, D-Bus e Tauri.

## Integração Linux · Etapa 04

- **Domínio e bordas.** O núcleo portátil contém DTOs, política de modelo, reconciliação de sessões e fila validada com transporte falso. No shell, o catálogo verifica a evidência USB e o estado publicado une os modos real e de demonstração. Os observadores ficam em `platform/linux/`. O modo normal cria um worker udev e um worker PipeWire. Um erro real permanece no modo do sistema. A escolha de simulação é explícita no início do processo e seus workers físicos ficam desligados.
- **Descoberta.** Assinar udev antes da enumeração. Agrupar pela entidade USB pai, validar revisão, interfaces e SHA-256 dos descritores sysfs e consultar os metadados de acesso do nó pertinente. A reconciliação inicial e manual incluem novas conexões. Com inclusão automática desativada, continuar a reconciliar remoções e mudanças conhecidas. Rajadas são agrupadas por até 90 ms. Erro do socket ou saturação do lote suspende a continuidade até nova enumeração. Perda de monitor, remoção confirmada e candidato novo são tratados separadamente. Com inclusão automática desligada, a recuperação revalida as conexões já observadas e conserva a política de inclusão para novos candidatos. Presença sem evidência suficiente fica inconclusiva em inventário degradado, com opção de busca manual. Uma verificação de segurança a cada 30 s cobre ACLs e perdas sem evento observável. Só há revisão nova quando o snapshot muda. Os workers encerram e liberam recursos ao sair.
- **Identidade.** Os diretórios sysfs da conexão USB e do cartão ALSA são referenciados com `O_PATH`. A associação compara instâncias vivas, incluindo dispositivo do filesystem e inode retido, além do endereço USB enquanto a conexão existir. O ID opaco continua temporário. Sua geração de conexão muda na perda de continuidade. A mesma instância USB revalidada pode recuperar o card com nova geração. O snapshot declara `hidGeneration` separadamente para invalidações do transporte HID e o expõe apenas como contexto, com as operações físicas ainda bloqueadas. [open(2)](https://man7.org/linux/man-pages/man2/open.2.html)
- **Áudio.** API nativa PipeWire, com assinaturas de registry, propriedades dos objetos e parâmetros SPA de perfil e rota ativa do cartão A50. A associação exige a instância viva do cartão ALSA e da conexão USB, classe e propriedade de rota. Cada destino só é publicado se for inequívoco. Após revalidar a mesma conexão USB, o grafo existente pode publicar as rotas sob a geração atual. Se caminho, índice ALSA ou ID de objeto PipeWire forem reutilizados, vínculos e eventos da instância anterior não acompanham a troca. Evidência ALSA temporariamente indisponível suspende a publicação e usa a próxima reconciliação já programada como oportunidade de recuperação. O cliente WirePlumber observado indica disponibilidade do gerenciador. No erro do servidor, remover destinos e reconectar com espera progressiva. Ganho, mute e captura ficam reservados aos respectivos gates.
- **Primeiro vínculo de áudio.** Um cartão ainda sem metadados completos fica pendente. O observador preserva a referência inicial ao diretório ALSA ou à instância USB localizada pela associação exata entre `device.bus-path` e `ID_PATH`. Só completa o vínculo após correlacionar essas referências com o inventário validado. O índice ALSA e o ID PipeWire são coordenadas de consulta. Nós que chegam antes de seus cartões mantêm referência independente ao diretório ALSA, ou aguardam as primeiras propriedades após a sincronização de um registro PipeWire inicial sem remoções. A reutilização do ID encerra a relação anterior. Evidência contraditória invalida o vínculo para a vida daquele objeto. Sem evidência prévia suficiente, a rota fica indisponível até a observação segura. A recuperação aproveita eventos e a reconciliação já existente, com assinatura de perfil e rota iniciada quando o primeiro vínculo for confirmado.
- **IPC.** `list_inventory`, `refresh_inventory`, `watch_inventory`, `unwatch_inventory`, `get_device_snapshot` e `get_session_services`. A assinatura e o snapshot inicial são obtidos sob o mesmo mutex. Cada publicação contém o inventário integral daquela revisão, com versões e gerações dos itens. Isso permite que a publicação mais recente recupere uma lacuna e que a UI ignore respostas antigas. O canal é específico do inventário, limitado a um assinante da janela principal, sem permissão genérica de emissão. A UI cancela a assinatura na desmontagem.
- **Sessão.** A consulta de notificações e host de bandeja usa D-Bus sem ativar serviços, em uma tarefa bloqueante fora da thread gráfica. A lógica aprovada de janela e fechamento continua independente. A aparência usa a observação já disponível na WebView. Autostart segue condicionado ao pacote e à sessão. A avaliação passiva de disponibilidade não emite notificações.
- **Dependências.** `udev` (MIT, libudev) e `pipewire` (MIT, libpipewire e SPA) usam as APIs nativas no Linux. Os bindings PipeWire requerem libclang no build e Rust 1.80 ou superior. `rustix` fornece espera em descritor e consulta de acesso, `sha2` verifica os descritores, e `uuid` fornece o namespace efêmero. Tudo é condicional por plataforma e fixado no lockfile. O CI só compila e testa fixtures. HIDAPI/hidraw é candidato para uma etapa com operação autorizada. Esta entrega não precisa dele e não abre nós HID. GIO atende à consulta D-Bus já ligada ao desktop. [udev-rs](https://docs.rs/udev/0.9.3/udev/) · [PipeWire Rust](https://docs.rs/crate/pipewire/0.10.1) · [HIDAPI](https://github.com/libusb/hidapi)

## Ciclo de vida e observabilidade

Instância única; restauração de rota somente válida. Encerrar interrompe observadores, impede novas intenções, cancela fila pendente, aguarda bounded shutdown de transação em voo e conclui transações locais; estado físico desconhecido exige releitura na próxima abertura. Bandeja mantém processo apenas se política efetiva e host funcional; recuperar janela se indisponível. Monitorar bateria conforme APP_SETTINGS, não iniciar trabalho visual oculto. Prévia RGB sem IPC por quadro; consultar estado somente por evento/sondagem limitada com backoff, intervalos por adaptador após medição. Não criar loop de polling agressivo comum a todos.

Métricas propostas para bancada: latência de operação/readback, duração p50/p95, taxa de erros, fila máxima, CPU/GPU/memória, wakeups e FPS efetivos. Não afirmar metas numéricas antes de baseline no ambiente alvo. Registrar perfil de execução, build e condições. Ver [TESTING.md](TESTING.md).

## ASTRO A50 · Etapa 05

O núcleo portátil agrega o protocolo tipado, a fila por geração HID, a validade da bateria, as transações de ganho e o cálculo do medidor com vetores sintéticos. Cada transação HID fecha o contexto em erro ou timeout. Um eco de escrita não confirma valor. A referência USB e a geração HID continuam distintas das instâncias do PipeWire. O observador assina `Props` em um proxy dedicado à instância de observação de cada rota verificada. Mudanças de perfil, rota, nó ou geração USB invalidam os níveis anteriores. O callback captura a instância que originou a assinatura, e o grafo publica níveis apenas se essa instância ainda estiver ativa. O proxy anterior é descartado e a rota aguarda a leitura inicial do novo.

A janela recebe snapshots por canal inscrito antes da leitura inicial. Uma revisão nova substitui o snapshot e os identificadores de nó ficam opacos. Os controles ASTRO compartilham um envio IPC em voo e mantêm a última intenção pendente de cada controle. Cada envio revalida a visibilidade da visualização e usa a identidade, a geração e a revisão confirmadas naquele momento. Os ajustes contínuos têm intervalo mínimo comum de 50 ms. Ocultar a janela, abrir as Configurações globais ou trocar a visualização cancela gestos e envios pendentes. Uma confirmação em voo ainda pode atualizar o snapshot correspondente. A sessão real continua rejeitando operações de escrita. O modo de demonstração tem um escritor serializado por inventário e não instancia os workers Linux.

A bancada Linux usa `rustix` e hidraw não bloqueante, com revalidação da instância, do descritor e do inode, sem nova dependência de HIDAPI. O adaptador de bancada é compilado só em testes e o ensaio é opt-in. A janela normal não abre o transporte HID nesta entrega intermediária. A disponibilidade de redirecionar o transporte para outra plataforma depende de um adaptador igualmente restrito.

A publicação inclui o identificador da intenção confirmada quando a revisão resulta do próprio comando. Revisões externas sem essa correlação invalidam rascunhos pendentes. Um eco HID só inicia a releitura dos bancos ativo e salvo. Divergência é publicada sem novo envio.

## Etapa 05.1 · Transporte físico

O leitor Linux tem um dono por contexto HID e roda fora do observador PipeWire e do mutex de publicação. Ele abre apenas a interface 06, após opt-in de leitura do processo e revalidação de ACL, descritor, geração e inode. A Home consulta estado e bateria com cadência esparsa. As duas telas ASTRO compartilham a agenda ativa. Ocultação fecha o descritor e a expiração da bateria continua por um único prazo monotônico. Uma resposta que possa pertencer a uma transação anterior bloqueia outra troca na mesma instância USB.

A autorização da interface indica somente demanda de visibilidade. Ela não habilita comandos ou substitui a autorização de lançamento, a revisão da unidade ou a permissão do sistema. O inventário aplica resultados apenas a uma geração HID e USB compatível. O PipeWire conserva os próprios proxies e faz novas tentativas limitadas quando falta a leitura inicial.

O escritor PipeWire processa intenções tipadas por meio do mesmo loop que observa as instâncias dos nós. A fila em Rust combina a última intenção por controle e serializa o par do balanço. A confirmação vem de um proxy dedicado à operação. Mudança de instância, conflito ou prazo esgotado exigem observação nova antes de outra escrita. O dono do HID coordena leituras e mudanças nativas no mesmo transporte, confirma por releitura e mantém a escrita condicionada a cada capacidade. Nenhuma fila de efeitos fica no SQLite.

O grafo usa o dispositivo de perfil, a direção e o destino SPA para distinguir rotas. A posição de um resultado numa enumeração não identifica o destino. O observador aplica a máscara de mudanças de PipeWire antes de substituir propriedades de nós e cartões. Eventos de parâmetros sem atualização de propriedades preservam o vínculo observado. Uma mudança efetiva continua invalidando o contexto de confirmação. [Parâmetros SPA](https://pipewire.pages.freedesktop.org/pipewire/group__spa__param.html)

O medidor usa opt-in por execução e ativação explícita. O stream é limitado ao serial PipeWire da fonte de microfone verificada. A associação exige link exclusivo e verificação contínua de instância e mute. O backend revoga a captura ao perder demanda, foco, visibilidade ou a fonte. A parada do renderer é restrita à sessão do próprio canal para que uma mensagem atrasada não afete uma nova ativação. Apenas nível e clip saem do worker. [Seleção de alvo e política de vínculos](https://pipewire.pages.freedesktop.org/wireplumber/policies/linking.html)
