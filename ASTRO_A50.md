# Alloy Engine — ASTRO A50 Wireless Gen 4

Especificação funcional para a edição PC/Xbox, em modo PC no Linux. Usa o [Device Layout](DEVICE_UI_SPEC.md) e as evidências de [DEVICE_CAPABILITIES.md, seção 3](DEVICE_CAPABILITIES.md#3-astro-a50-wireless-gen-4--pcxbox) e [provas de conceito](DEVICE_CAPABILITIES.md#4-provas-de-conceito-e-evidências-locais). Os limites do transporte HID vêm da [implementação de referência do Gen 4](https://github.com/onepushmain/astro-a50-linux/tree/main/app/js). Dados de bancada no Figma são ilustrativos e não operam o hardware.

## Escopo e liberação

| Visão | Seção e recursos | Liberação |
| --- | --- | --- |
| Controles | Áudio: volumes Game e Chat | Leitura de bancada e API de escrita documentada. Ensaio local de escrita protegido interrompido antes de modificar volume. Validar escrita no perfil real antes de liberar |
| Controles | Áudio: balanço Game/Chat do sistema | Proposta por software. Exige duas saídas, validação de ganho e teste de interação com mixers externos |
| Controles | Microfone: ganho e mute do sistema | Fonte e estado observados; gate de lançamento para teste de escrita e roteamento. Ganho HID é separado e fica fora da interface de primeira entrega |
| Controles | Microfone: retorno de voz e Noise Gate | Leituras confirmadas. Escritas condicionadas a teste controlado de cada ajuste |
| Controles | Microfone: nível | Proposto. Captura de pico na sessão depende de permissão e confirmação da fonte |
| Equalizador | Cinco bandas, slot e comparação | Leitura ativa e salva confirmada. Consultar dados dos slots sem trocar slot do fone. Edição, troca do slot no fone e gravação condicionadas a testes independentes |
| Configurações | Identificação, firmware, conexão, bateria | Leituras confirmadas; serial da unidade de fone indefinido; dock/comportamento de carga com ensaio pendente |
| Configurações | Alertas sonoros | Alteração volátil testada e restaurada. A escrita e a persistência têm gates distintos |
| Configurações | Notificações de bateria | Exceção à política global do Alloy; depende da telemetria válida do headset e do serviço de notificação da sessão |

A edição alvo tem base A00087, fone A00085 segundo a documentação da variante, chave PC/Xbox, VID/PID USB `9886:002c`. Versões de bancada `40372.43` (base) e `39964.43` (fone). A etiqueta da base confirma A00087; o número da unidade do fone segue indisponível. Não extrapolar protocolo para A50 X, outras gerações ou modo Xbox. O card já existente na Home leva a Controles. Os grupos de Controles são Áudio e Microfone. Configurações reúne Identificação, Bateria e Preferências. Equalizador é um destino próprio entre Controles e Configurações. Mantém-se imagem real da Home, com porte moderado e espaço para os metadados.

## Descoberta, estado e integração

O Rust correlaciona udev/ALSA com a base USB e sua interface HID 06 (coleção `ff32:0074`, report ID `02`). O áudio usa a sessão do usuário. A saída Game é a rota `stereo-game`, Chat é `stereo-chat`, e microfone é `mono-chat`. Na bancada, o perfil ativo foi `output:stereo-game+output:stereo-chat+input:mono-chat`. A integração resolve nós por classe, identidade comum do dispositivo ALSA e rota. Selecionar a instância associada à base física, excluir monitores e rejeitar correspondência ambígua. Recriar associação em alteração no grafo, rota ou perfil. IDs do PipeWire e números USB são transitórios. Não usar saída padrão como substituto. O acesso a áudio permanece independente da permissão HID.

O modelo acompanha base (USB presente/ausente), headset (ligado, desligado, acoplado ou desconhecido), estado do acesso HID e disponibilidade de cada nó de áudio. Eventos de áudio têm atualização por assinatura do grafo. Hardware usa fila única, eco/resultado validados e polling esparso se faltarem eventos. Usar, como proposta de partida, estado relevante a cada 15 s na visão aberta e bateria a cada 30 s, priorizando comandos de usuário. Na Home e no Equalizador da unidade aberta (REF-053), o ritmo é esparso: estado a cada 30 s e bateria a cada 45 s, sem configurações nem firmware; as operações de memória do Equalizador têm exclusividade enquanto ativas. Em desconexão, suspender consultas dependentes, aplicar backoff após falhas repetidas e revalidar tudo ao retornar. Um timeout de firmware ou ausência de ACL não informa que o fone está desligado. A base pode permanecer acessível e as saídas continuar enumeradas após desligar o fone.

As ações descritas a seguir são nomes conceituais de contratos Tauri. Acompanhar cada pedido com identidade, geração e revisão. Todos os controles bootstrapeiam a partir de releitura. Mudanças externas são observadas; mudanças físicas só atualizam os campos que o protocolo ou o sistema relata. A partir da desconexão, não reaplicar rascunhos, mutes ou ganhos antigos de forma automática.

## Controles · Áudio e microfone do sistema

| Controle e componente | Origem, domínio e estado inicial | Aplicação e confirmação | Persistência e sincronização |
| --- | --- | --- | --- |
| Volume Game e Volume Chat, `SliderControl` da família Áudio | PipeWire. Referências individuais em %, 0–100 em passo 1 na interface. 100% equivale ao ganho linear unitário. Ler canais, mute e volume real; se já estiver acima de 100% externamente, mostrar o valor real com indicação de valor externo antes de edição | `setRouteReference(route, percent)`, manter proporções dos canais, recalcular ganho efetivo segundo o balanço. Sem balanço, ganho efetivo é a referência. Limite de 20 atualizações/s com valor final. Confirmar em readback/evento do nó | Política WirePlumber por rota. Alteração externa vira referência conforme a política de balanço abaixo. Roda física atua após a saída do host e não é refletida nesses valores |
| Mute Game e Mute Chat, capacidade do sistema fora da visualização atual | Bool do respectivo sink PipeWire. Ler o mute real, inclusive quando referência = 0 | `setNodeMute(route, bool)` por solicitação. Nunca trocar o volume para implementar mute. Exibir pendência e confirmar o bool; falha mantém estado confirmado. Silenciar não restaura a referência nem muda o balanço | Política do sistema. Observar mute externo sem recalcular a referência. Perda de nó bloqueia só a rota afetada |
| Sensibilidade, `SliderControl` da família Áudio em Microfone | % de ganho da fonte `mono-chat`, 0–100 passo 1 na UI, tratamento de ganho externo acima de 100% igual ao volume de saída. Nenhum vínculo com o ganho HID de bancada `77/77` | `setSourceGain(percent)`, 20 Hz e atualização final, validação e releitura do nó de entrada. Mute fica independente | Política do sistema por fonte, atualizações externas por eventos. Perda de fonte bloqueia ganho e mute e encerra o medidor |
| Silenciar microfone, `ToggleControl` em Microfone | Bool PipeWire de `mono-chat`. O movimento do braço silencia no hardware e pode manter o bool do sistema intacto | `setNodeMute(mic, bool)`; confirmar por evento ou readback. Mostrar “O braço do microfone pode silenciar o fone separadamente” em ajuda. Não inferir braço levantado pelo silêncio | Política do sistema. Atualizar por eventos e reler ao reconectar. Sem telemetria física validada, não mostrar estado do braço |
| Nível, `LevelMeter` em Microfone | Pico do sinal da fonte, escala proposta de −60 a 0 dBFS; silêncio digital fica no piso e sinal ≥ 0 dBFS acende clip. Zero de ganho, mute e falta de sinal têm estados próprios | `startMeter(source, generation)` após ativação explícita em painel visível e acesso de captura. Capturar a fonte certa sem tornar-se entrada padrão. Agregar pico de janelas de 50 ms, publicar até 20 Hz, ataque imediato, queda de 24 dB/s e clip mantido por 1 s. `stopMeter` no mute, saída da aba, perda de foco sustentada ou desconexão | Buffer efêmero em memória, sem gravar, transmitir ou armazenar áudio. Sem opt-in, mostrar “Medição desativada” e segmentos neutros. Se sem acesso, mostrar motivo, sem inventar nível. Sem depender de pseudo-telemetria do HID |

Em Controles, “Áudio do sistema” e “Entrada do sistema” identificam o escopo. A ajuda de “Sensibilidade” explica que o controle ajusta o ganho da entrada no sistema. Game e Chat ocupam linhas próprias. Os toggles de mute de saída foram removidos da composição. O mute do microfone permanece. No protótipo, o medidor aparece desativado.

Para volumes, mudanças externas e automação compartilham o escritor serializado por nó. Para ajuste de todos os canais, redimensionar a partir do maior ganho linear dos canais, preservando sua proporção relativa; em um vetor todo zero, usar a última proporção confirmada ou canais iguais se ela for desconhecida. Se API de ganho usada pela sessão tiver curva de UI, converter para ganho linear antes de calcular. Apresentar a atenuação separadamente das referências, sem permitir ganho automático acima da referência de qualquer canal. Não aplicar esses comandos quando o nó não está correlacionado. Ganho do sistema afeta o nível dos aplicativos que consomem a fonte; não altera sensibilidade nativa.

Aceite para áudio e microfone: confirmar Gain/Mute com leitura e alteração externa em cada rota, testar nós recriados e origem errada, validar foco, 0% sem mute e 100% limitados na UI, verificar ausência de salto de canal ou de ganho no braço físico. Rodar mute/ganho sem stream ativo no primeiro teste reversível e confirmar restauração. O ensaio físico do medidor confirmou vínculo exclusivo, exibição de nível e encerramento. Calibração com sinal conhecido, saturação física e custo sustentado não foram medidos. Verificar que o microfone não permanece em captura depois de sair da visão.

## Controles · Balanço Game/Chat do sistema

**BalanceControl** usa posição inteira `x ∈ [-100,100]`, passo 1, com Game à esquerda, Chat à direita e 0 no centro. “Centralizar” volta a 0 preservando as duas referências. O visor apresenta `Game / Chat` como preferência visual, com `50 / 50` em `x=0` e posições `Game = (100 − x)/2` e `Chat = (100 + x)/2` em todo o domínio. Uma posição ímpar gera meio ponto e usa vírgula decimal. A dupla representa a posição do fader, sem pretensão de descrever potência, ganho linear ou volume efetivo. A faixa é neutra no centro e se colore apenas entre centro e alça fora dele. O balanço altera somente os ganhos de saída no Linux. As teclas Game/Voice do A50 e o padrão HID têm efeito separado e podem compor atenuações com as do host. A posição física lida em bancada foi `126`. Esse dado não é a origem de `x` e não comanda a UI. Nenhuma ação deste componente chama `SET_DEFAULT_BALANCE` ou tenta escrever no balanço corrente do hardware. Recomendar centro físico para quem adotar o ajuste de host; não corrigir automaticamente a posição física ou a rota dos aplicativos.

Definição de ambos os fatores em ganho linear por canal, com os volumes individuais do usuário como referência:

```text
t = x / 100
aGame = 1 - max(0, t)
aChat = 1 - max(0, -t)
alvoGame[c] = refGame[c] * aGame
alvoChat[c] = refChat[c] * aChat
```

| Posição | Fator Game | Fator Chat | Exemplo com referências de 80% Game e 60% Chat |
| --- | ---: | ---: | --- |
| −100 | 1,00 | 0,00 | 80% / 0% |
| −50 | 1,00 | 0,50 | 80% / 30% |
| 0 | 1,00 | 1,00 | 80% / 60% |
| +50 | 0,50 | 1,00 | 40% / 60% |
| +100 | 0,00 | 1,00 | 0% / 60% |

O backend guarda `{geração, endpoints, referência[c], confirmado[c], posiçãoConfirmada}`. O slider exibe intenção imediata, posição confirmada e estado de sincronização. O resumo mostra as atenuações por rota; zero de ganho por balanço não muda mute. Em um endpoint já acima da unidade por mudança externa, pode-se preservar o ganho de referência existente até interação explícita naquele volume. O balanço só aplica fatores entre 0 e 1, inclusive.

### Eventos e política de alterações externas

Em abertura de sessão com dois nós válidos, ler ambos antes de habilitar. Começar com `x=0` e ganhos atuais como referências quando não houver contexto ativo comparável. Persistir posição preferida em SQLite por par de rotas e dispositivo, após confirmação. Durante a mesma conexão, voltar à visão conserva o estado do backend. Em nova conexão ou reinício, iniciar neutro, sem reusar referências persistidas. Havendo preferência não neutra, oferecer **Restaurar balanço anterior** como ação explícita que reduz as novas referências. Evitar reaplicar uma atenuação por cima de ganhos restaurados pelo PipeWire sem confirmação do usuário; apresentar os volumes de sistema que se tornaram a nova referência.

Um evento próprio é correlacionado pelo nó, geração, sequência, valor esperado por canal e releitura, dentro de uma janela de confirmação. Tolerância inicial de contribuição por canal `0,002`, ajustável após teste de quantização da rota. Eventos inconclusivos são tratados como estado externo após leitura dos dois nós. Mudanças externas de **mute** apenas atualizam o bool. Para mudanças externas de **ganho** com mixagem ativa, cancelar o gesto, ler ambos e adotar os ganhos audíveis atuais como novas referências com `x=0`, sem escrever nada. A interface explica “Balanço desativado após ajuste externo de volume”. Essa política cobre a extremidade com fator zero sem dividir por zero ou restaurar um volume que o usuário acabou de baixar. Uma mudança explicitamente feita em Volume Game/Chat do Alloy é reconhecida como alteração da referência e preserva o valor de `x`.

### Escrita, falha parcial e perda de rota

```text
ao mover: manter apenas a posição mais recente na fila e mostrar prévia
a cada 50 ms no máximo: calcular ambos os ganhos a partir das referências
ao terminar o gesto: enfileirar flush do último valor, preservando o limite
com escritor único do par:
    obter snapshot anterior e validar geração, nós e revisão
    escrever só canais com alteração, em operações agrupadas
    verificar os dois nós após aplicar, sem supor atomicidade no PipeWire
    se ambos conferirem, publicar posição e ganhos confirmados
    em falha, reler ambos e restaurar só valores inequivocamente próprios
    se restauração integral confirmada, voltar a posição anterior
    caso contrário, adotar o recuperável, desligar o ajuste e mostrar divergência
```

Somente um lote em voo, com último valor pendente substituível. Para impedir sobreposição com alterações externas entre os writes, comparar antes de cada write ou rollback e abandonar em mudança de geração, perfil ou revisão. Limitar a espera do lote pela sessão a 500 ms inicialmente, sem retry automático ilimitado. Em endpoint ausente, bloquear o balanço e indicar a rota faltante, mas manter editável o volume da rota presente. Se uma atenuação própria persistir na rota sobrevivente, restaurar o valor anterior somente quando o ganho atual coincidir com a última escrita confirmada, a conexão do nó for a mesma e a revisão externa estiver intacta. Nunca tocar em outro dispositivo como substituição. Tratar troca de perfil e suspensão do serviço como invalidação e seguir a regra de reconexão. O mecanismo não precisa de serviço de fundo enquanto o Alloy está fechado para conservar a última posição registrada. O gerenciador de áudio pode persistir ganhos efetivos; na nova sessão, tratar como realidade do host.

Aceite específico: teste de todos os extremos, centralização, muting independente, movimentação rápida com taxa limitada e trailing, sequências concorrentes, troca de perfil no meio do gesto, queda de cada rota, falha no segundo write e restauração segura. Verificar que eventos próprios não recentralizam o controle. Alterar no mixer externo com `x=±100` e confirmar que recentralizar a UI não gera write ou aumento. Medir diferença de ganho por canal e testar manipulação física separada com ambas as rotas em uso. Até concluir, apresentar como **Experimental** no protótipo.

## Controles · Microfone do headset

| Controle e componente | Domínio, leitura e amostra | Aplicação futura, persistência e limite |
| --- | --- | --- |
| Retorno de voz (Sidetone), slider de áudio de 0–100% | Ganho do monitoramento nativo no headset, independente de qualquer retorno de voz do sistema operacional. Percentual inteiro 0–100. GET de slider 5 ativo/salvo, amostra `0/0` | A escrita volátil do slider 5 foi liberada por opt-in após confirmar e restaurar o valor por releitura. A audibilidade permanece sem ensaio |
| Noise Gate, seletor de modos | Presets nativos `0 Transmissão (Streaming), 1 Noturno (Night), 2 Casa (Home), 3 Torneio (Tournament)`. GET `6A`, amostra `2/2`. Opções enumeradas, sem unidade dB | Após gate, SET `64` ao selecionar, releitura e comparação. Mapear pelo enum do firmware. O protótipo permite seleção ilustrativa com ícones Radio, Moon, House e Trophy. A escrita volátil foi liberada por opt-in após validação física de Casa e Torneio. Transmissão e Noturno seguem sem ensaio físico de escrita |
| EQ do microfone, capacidade fora da visualização atual | Presets HID `0,1,2`. GET `7B`, amostra `2/2`. Usar rótulos numéricos de protocolo se a descrição do firmware for desconhecida | Após gate, SET `71` ao selecionar, releitura. Sem editor de bandas do microfone. Guardar na memória só via sincronização |
| Ganho interno, reservado | Slider HID 4, amostra `77/77` e faixa referenciada 0–100 | Fora do MVP visual para evitar dois controles de ganho com funções pouco distinguíveis. Eventual controle específico de hardware requer confirmação e teste acústico |

A classe de erros é comum a alertas e EQ. Leitura prévia, validação de geração e firmware, ACK e GET posterior. Se os valores forem alterados por outro cliente ou acionamento físico, mostrar confirmado atualizado e marcar qualquer rascunho como desatualizado. Após desligar, reter dados só como histórico e, ao ligar, consultar novamente. Estado pendente aparece como valores ativos diferentes dos gravados. Os presets e o percentual são domínios de hardware, sem significar intensidade em dB medida. Nos ajustes nativos liberados, o Alloy consulta o estado do headset imediatamente antes de enviar o SET e rejeita a alteração quando o fone está desligado. A liberação volátil por opt-in se baseia nas sequências confirmadas e restauradas por releitura. O comportamento acústico permanece sem comprovação.

A seção **Ajustes do headset** dispensa o aviso permanente de leitura. O ícone de ajuda ao lado de Noise Gate explica que o ajuste reduz a captação de sons quando a pessoa deixa de falar. Em uso real, informar a indisponibilidade de escrita junto ao controle afetado e conservar seu valor lido. No seletor, a ajuda contextual orienta a escolha por situação. **Transmissão** usa filtragem mínima em ambientes silenciosos, **Noturno** favorece fala baixa, **Casa** é voltado ao ruído cotidiano e **Torneio** a ambientes muito ruidosos. São orientações de uso, sem pressupor limiares em dB ou confirmar desempenho acústico na unidade. [Orientação da equipe ASTRO para o A50](https://www.reddit.com/r/AstroGaming/comments/c3hafi/) · [Descrição dos modos pela equipe ASTRO](https://www.reddit.com/r/AstroGaming/comments/cce7pl/)

O seletor de Noise Gate abre uma lista ancorada à caixa do modo, com o ícone de cada opção e uma marca no modo selecionado. O posicionamento e a navegação por teclado seguem a [especificação de listas contextuais](DEVICE_UI_SPEC.md#listas-contextuais). A seleção interativa do protótipo preserva os modos previstos. No aplicativo, as operações de escrita continuam condicionadas aos testes do protocolo.

## Equalizador de cinco bandas

A barra contextual oferece **Controles**, **Equalizador** e **Configurações do dispositivo**, com Configurações no rodapé. O equalizador usa o ícone Lucide `audio-lines`. A biblioteca fica à direita do editor quando a largura permite. Os três slots aparecem abaixo. Em janelas estreitas o editor vem primeiro, seguido pela biblioteca e pela memória em uma área rolável. O cabeçalho e a barra contextual permanecem fixos.

O EQ atua no canal Game (medido na bancada da REF-013/017; o canal Chat não foi medido). Pela REF-047, a legenda do gráfico é "Resposta calculada · Canal Game", e uma linha com o ícone Lucide `info`, logo abaixo do cabeçalho, avisa "A saída padrão do sistema é o canal Chat do headset. O equalizador atua no canal Game." só enquanto a saída padrão do sistema for o nó Chat desta unidade. O observador do PipeWire lê, sem escrever, a chave `default.audio.sink` do objeto de metadados `default` (o `node.name` da saída padrão efetiva) e a compara com o `node.name` do nó Chat já associado à base pela identidade ALSA/USB; a saída padrão nunca serve para encontrar os nós do headset. O snapshot publica o resultado em `defaultPlayback` (`chat_playback`, `game_playback` ou `null` quando é outra saída ou não há leitura). O Alloy não muda a saída padrão nem move fluxos, e o aviso não afirma o que acontece no canal Chat.

### Biblioteca e dados originais

O Gen 4 tem cinco presets de fábrica recuperados por captura USB de gravações feitas pelo ASTRO Command Center. A amostra abaixo conserva os inteiros da captura na ordem das bandas 1 a 5. Esses parâmetros são evidência documental independente da leitura da unidade local. [Templates capturados](https://github.com/manuacl/astro-a50-gui/blob/main/templates.py)

| Preset | Ganho em dB | Centro em Hz | Largura bruta Q12 |
| --- | --- | --- | --- |
| ASTRO | 6, −5, 0, 7, 7 | 90, 406, 783, 4001, 7001 | 0, 8192, 8192, 8192, 0 |
| PRO | 5, −2, 1, 7, 1 | 95, 406, 783, 3901, 6339 | 0, 8192, 8192, 2048, 0 |
| MEDIA | 0, −3, 0, 2, 4 | 95, 406, 783, 3901, 6339 | 0, 8192, 8192, 6963, 0 |
| STUDIO | 0, 0, 0, 5, 7 | 95, 419, 783, 3499, 6100 | 0, 4096, 8192, 4096, 0 |
| A50 MOD KIT | −5, −7, 5, −7, 5 | 200, 325, 2753, 6691, 11002 | 0, 6963, 8192, 2048, 0 |

A biblioteca SQLite usa IDs independentes de nomes, origem, schema versionado, nome, bandas e revisão. Os cinco presets de fábrica são imutáveis. Editá-los cria um rascunho que pode ser mantido localmente ou copiado para **Meus presets** por **Novo preset**. Ao trocar de preset com uma edição de fábrica pendente, permitir salvar uma cópia, descartar ou cancelar. Os dois modos compartilham o rascunho, a seleção e o histórico de edição.

Em presets personalizados, salvar automaticamente ao concluir uma alteração válida, como soltar a alça, confirmar um valor pelo teclado ou deixar um campo válido. Movimentos intermediários atualizam só o editor. Consolidar repetições consecutivas de teclado, serializar commits por ID e comparar a revisão antes de gravar na biblioteca. Em caso de falha, preservar a edição em memória, marcar a pendência no preset e oferecer nova tentativa sem perder configurações. Confirmações locais bem-sucedidas são silenciosas. A persistência em SQLite não altera o slot em uso nem grava no headset.

**Importar .astroeq** é uma ação direta no cabeçalho de Presets. **Novo preset** fica junto ao cabeçalho Meus presets. As opções **Renomear**, **Duplicar**, **Exportar** quando compatível e **Excluir** abrem em um menu ancorado ao botão de três pontos do item, sem fundo escurecido. Clique direito abre o mesmo menu. Abrir o menu preserva o preset em edição e associa todas as ações ao ID do item que o abriu, mesmo quando outro preset estiver selecionado. Reposicionar ou inverter a abertura conforme a área disponível e renderizar o menu fora da área de recorte da biblioteca. Setas percorrem as ações, Enter ou Espaço confirmam, Escape ou clique fora fecham. Fechar também depois de selecionar uma ação e devolver o foco ao botão de origem, ou ao item adjacente após exclusão. **Duplicar** abre com um nome sugerido no idioma da interface: **Cópia de** seguido do nome original (**Copy of** em inglês); se esse nome já existir na biblioteca (sem diferenciar maiúsculas), acrescenta ` (2)`, ` (3)`… Duplicar uma cópia não acumula o prefixo nem o número. Quando o nome passaria de 64 caracteres visíveis, o fim do nome original é cortado. O campo continua editável; Renomear, Novo preset e Importar não recebem sugestão (REF-031).

Renomear abre um formulário com o nome atual, Cancelar e Confirmar. A confirmação usa o título **Excluir preset** e a mensagem **Deseja excluir ‘{nome}’?**, com **Cancelar** e **Excluir** e cor semântica de erro na confirmação. Inserir o nome completo dinamicamente e permitir quebra de linha, inclusive em sequências sem espaços. Manter os botões visíveis e acessíveis por teclado mesmo quando a mensagem crescer. Reutilizar o padrão de confirmação destrutiva do Design System. Excluir uma entrada local preserva as configurações já gravadas no headset. Em desktop, limitar a altura da lista ao espaço disponível, com rolagem interna e cabeçalhos e ações acessíveis. Em janelas estreitas, preferir a rolagem da página quando a região interna ficar pequena. Usar a scrollbar do Design System, truncar nomes de uma linha com reticências e expor o nome completo por ajuda contextual e tecnologia assistiva. A lista crescente mantém estáveis a memória e o editor.

O formato `.astroeq` documentado pela referência é texto INI, com `[General]` e `Name`, mais `[Eq_Bands]`, chaves `Eq_Band_n` para ganhos, `Eq_Freq_Band_n` para centros e `Eq_Bandwidth_n` somente nas três bandas centrais. Aceitar BOM e ponto decimal. Rejeitar arquivo incompleto, não finito, fora dos domínios ou de geração não confirmada. Exibir prévia e criar item local após consentimento. Exportar cinco ganhos, cinco frequências e as três larguras com ponto decimal e precisão suficiente para recuperar o inteiro Q12. Testar ida e volta com presets originais, arquivos inválidos e importação no Command Center Gen 4. Importar e exportar são ações locais. [Implementação do formato](https://github.com/manuacl/astro-a50-gui/blob/main/astroeq.py)

O Command Center importou e reexportou quatro presets de fábrica e um preset local do Alloy com os mesmos valores internos. Ele escreve `1.699951171875` como `1.7`, e ambos voltam ao Q12 6963. O Alloy preserva a precisão da exportação, e a comparação após o Command Center deve usar o inteiro Q12. STUDIO não foi ensaiado individualmente. [Ensaio](TESTING.md#interoperabilidade-astroeq-com-o-command-center)

### Bandas e apresentação

Uma banda guarda `index, kind, gainDb, frequencyHz, bandwidthRaw`. O adaptador mantém o inteiro bruto recebido, inclusive quando a apresentação arredonda. O modelo de edição usa 1 Low Shelf, 2 a 4 Peaking e 5 High Shelf. A referência de formato identifica as extremidades como shelves e as leituras confirmam largura zero nelas. A forma e os coeficientes do DSP continuam pendentes de medição. Tipo e quantidade de filtros são fixos no A50.

| Campo | Domínio de edição da referência | Interface e leitura |
| --- | --- | --- |
| Ganho | −7 a +7 dB em passos de 1 dB | Fader ou campo numérico. GET `69`; SET `63` recebe todos os cinco ganhos do slot |
| Centro | 80 a 15.000 Hz em inteiros | Campo preciso em Hz e posição no eixo logarítmico. Incrementos de navegação podem ser adaptativos sem mudar a precisão do valor |
| Largura | 0,10–3,00 na interface de referência com passo de navegação de 0,10. Bruto 409–12.288, resolução 1/4096 | Mostrar `raw/4096` com duas casas. Preservar bruto quando o usuário mantiver o valor. Em edição deliberada, quantizar pela referência e reconhecer os extremos, em especial 0,10 → 409. Bandas 1 e 5 têm largura fixa em 0 e campo omitido. GET `70` e SET `6F` agrupam centro e largura |
| Nome do slot | Até 11 ASCII imprimíveis no protocolo de referência | O nome local pode ser maior. Pedir nome compatível ou confirmação da abreviação antes de gravar `6D`; ler com `6E` |

O modo **Básico** oferece cinco faders verticais, ganhos numéricos, frequência central, escala de −7 a +7 dB e uma referência de 0 dB. O ganho de cada banda também pode ser digitado no próprio quadro do valor (inteiro de −7 a +7 dB, com ou sem sinal e sufixo dB): Enter ou a saída do campo aplicam como uma edição, um valor fora da faixa fica marcado como inválido e não é aplicado, e Esc devolve o valor atual (REF-028). O realce preenche da referência ao ganho em ambos os sentidos. O modo **Avançado** usa eixo logarítmico de 20 Hz a 20 kHz, linha de 0 dB e cinco pontos em `(centro, ganho)`. Selecionar qualquer ponto atualiza o anel e os campos editáveis de frequência e ganho. A largura aparece apenas nas bandas 2, 3 e 4. Durante o arraste, converter a posição horizontal do ponto na frequência pela inversa logarítmica, arredondar em Hz e limitar a 80–15.000 Hz. Converter a posição vertical em ganho inteiro e limitar a −7 a +7 dB. A edição direta confere unidade, faixa e incremento antes de atualizar o estado. Para largura, manter o inteiro Q12 e aplicar a quantização da tabela. Entrada inválida conserva o último valor válido e recebe indicação no próprio campo.

Os faders, as frequências exibidas no Básico, os pontos e os campos avançados usam o mesmo estado, inclusive ao alternar modo. Atualizar a curva combinada durante a edição local. Expandir o eixo vertical para o próximo intervalo legível que comporte os extremos da resposta, preservando 0 dB e a transformação do gesto em andamento. Essa expansão não muda a faixa de ajuste de cada banda.

**Restaurar parâmetros do preset** repõe todas as bandas do snapshot carregado ao começar a edição, incluindo os inteiros de largura. Em um preset local já salvo automaticamente, pedir confirmação antes de substituir a configuração persistida e só gravar após confirmar. **Desfazer** reverte a última edição concluída pelo histórico e só aparece quando há edição a desfazer. Restaurar encerra o histórico: depois dele o Desfazer some e não traz de volta o estado restaurado; uma nova edição o faz reaparecer, desfazendo só as edições posteriores (REF-029). Abrir, descartar ou recarregar o preset também recomeça o histórico. **Ctrl+Z** aciona o Desfazer com a mesma regra do botão (REF-029); não age com as Configurações, um diálogo ou um menu abertos, em outros campos de texto nem durante um ajuste em andamento. Nos campos numéricos do editor, um texto digitado e ainda não aplicado é descartado primeiro; sem ele, o atalho desfaz a última edição, e o desfazer nativo do navegador não é usado nesses campos. **Zerar ganhos** coloca os cinco ganhos em 0 dB, mantendo frequências, tipos de filtro e largura. As duas últimas operações descrevem semânticas distintas para a implementação. O botão atual e sua ajuda correspondem a Restaurar.

A curva apresentada é **resposta calculada**. Calcular a magnitude da cascata de cinco biquads em frequências logarítmicas, somando `20 log10 |H_i(e^{jω})|` de cada filtro. Para a visualização aproximada do protótipo, adotar taxa de referência de 48 kHz, inclinação de shelf `S=1` e usar `raw/4096` como entrada `Q` do modelo de peaking apenas como hipótese de visualização. A largura do Command Center continua exibida sem unidade física assumida. Qualquer troca para interpretação em oitavas ou Q físico exige confrontar valores com medições do DSP. Os pontos são alças de edição individuais e podem ficar fora da curva combinada. O eixo em dB da curva combinada abrange ganhos somados além de ±7. A curva não usa amostras de áudio. [Cálculo de referência](https://www.w3.org/TR/audio-eq-cookbook/) · [Interação por banda](https://www.fabfilter.com/help/pro-q/using/bandcontrols) · [Limites da UI de referência](https://github.com/manuacl/astro-a50-gui/blob/main/advanced_eq.py)

### Memória, aplicação e falhas

Os **slots físicos 1–3** registram nome, cinco ganhos, frequência e largura de cada banda, revisões ativa/gravada e o slot em uso. A bancada confirmou o **slot 2 REFERENCE+**, ganhos `+7,+2,+1,+3,+2`, frequências `80,122,4048,5489,8696` e larguras brutas `0,5734,7372,10649,0`. Os estados **Vazio** em 01 e 03 são demonstrativos. Falta snapshot desses slots na unidade. Um marcador identifica o slot em uso e permanece independente da borda do slot inspecionado.

| Estado | Critério e rótulo |
| --- | --- |
| Preset armazenado | Validar o snapshot gravado e mostrar o nome com texto primário |
| Slot vazio | Mostrar **Vazio** com texto secundário e contorno tracejado, mantendo as dimensões do card. Exigir indicação inequívoca de ausência de configuração |
| Preset sem nome | Dados válidos e nome vazio ou composto só por padding. Mostrar **Sem nome** |
| Informações indisponíveis | Falta de leitura confirmada, erro ou timeout. Mostrar **Indisponível** |

As referências do Gen 4 consultadas documentam nome, ganhos, frequência/largura e slot ativo. Nenhuma delas confirma um marcador de ausência de configuração ou uma operação de apagar slot. Ganhos em 0 dB podem representar um preset plano válido. Antes de liberar o estado **Vazio** em produção, verificar os três snapshots gravados em uma unidade conhecida e procurar indicação explícita de slot vazio no firmware ou no configurador. [Protocolo do Gen 4](https://github.com/tdryer/eh-fifty#protocol-documentation) · [Implementação independente](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/device.js)

Em um slot efetivamente vazio, desabilitar a inspeção e usar o cursor `not-allowed` sobre o card. Expor o estado vazio no nome acessível e só considerar o tooltip **Slot vazio** quando oferecer contexto adicional. Uma tentativa de inspeção mantém a equalização e o rascunho atuais. O slot vazio continua elegível como destino de gravação quando o dispositivo suportar a operação. Falhas de leitura mantêm o estado **Indisponível** e seguem o fluxo de nova leitura.

| Operação | Efeito e limites |
| --- | --- |
| Inspecionar slot | Selecionar um slot com dados e carregar o snapshot no próprio equalizador. Quando disponíveis, comparar revisões ativa e gravada. Preservar, salvar como cópia ou resolver o rascunho atual antes da troca de origem. Manter o slot fisicamente ativo. Em vazio confirmado, deixar a inspeção desabilitada e manter a configuração em edição. Em falha, preservar a edição anterior e permitir nova leitura |
| Carregar para edição | Copiar um preset da biblioteca ou snapshot confirmado para o rascunho, preservando a origem. Permitir alterar os campos cobertos pela capacidade. A edição permanece isolada até uma confirmação explícita, sem sobrescrever outros presets ou slots |
| Ativar slot | Ação separada e condicionada ao teste do SET `67` e GET `6C`. A alteração física atualiza somente o indicador e as leituras, sem apagar rascunho |
| Aplicar bandas temporariamente | Ação explícita para um slot fora de uso. Envia somente as bandas alteradas e confirma por releitura. A edição no gráfico permanece local. |
| Gravar no headset | Escolher o número de destino e confirmar o escopo. Ler revisão e valores, aplicar lote volátil autorizado e reler. Só então chamar `SAVE_VALUES 0x61`, que persiste o conjunto ativo, incluindo outras preferências HID eventualmente alteradas. Bloquear gravação se houver outras mudanças ainda sem consentimento. Verificar valores salvos e a consistência após ciclo de energia |

A biblioteca do Alloy, a configuração em edição, o registro volátil e a memória são estados independentes. Carregar um preset para edição mantém o slot ativo. **Gravar no headset** abre a escolha de destino na seção Memória com os nomes atuais e realce no slot selecionado. A confirmação é uma ação explícita e permanece indisponível no protótipo. Confirmações rotineiras de leitura são silenciosas. Falha, pendência perceptível e divergência aparecem perto da ação. A versão real só libera escrita, pré-escuta HID e ativação após ensaios independentes na unidade conhecida. Se houver modo de audição por software no futuro, ele terá origem de host, rota explicitamente selecionada e prevenção de processamento duplo. [Protocolo do Gen 4](https://github.com/tdryer/eh-fifty#protocol-documentation) · [Sequenciamento de referência](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/device.js)

O backend Rust serializa todas as operações numa fila por identidade e geração, com um comando em voo. Comparar revisões antes de escrever. Agrupar cinco ganhos em um vetor e centro/largura por banda, omitindo no-ops. No papel de teste, coalescer pedidos de aplicação equivalentes por até 180 ms e restringir a um lote ativo. Comando de gravação confirmado é separado, demora potencial de segundos e nunca é repetido automaticamente. Após timeout ou desconexão, invalidar a geração e suspender escrita até redescobrir o dispositivo. Reler slot ativo e os três snapshots ao reconectar. Preservar o rascunho local e mostrá-lo como desatualizado se houver mudança; rollback só para valores próprios cuja revisão ainda confira.

### Critérios de aceite

- Comparar os cinco presets com as capturas da referência, incluindo os inteiros Q12. Checar extremos, prateleiras 1/5 sem largura e importação/exportação sem perda de precisão.
- Validar faders e gráfico nos dois temas. Trocar de modo e banda mantendo rascunho. Resposta plana para cinco ganhos zero, valor combinado para sobreposição e posições em escala logarítmica.
- Confirmar que carregar preset, salvar localmente, inspecionar slot, ativar slot e gravar têm efeitos distintos. Exercitar botão físico, falhas parciais, resposta perdida e reconexão com alteração externa.
- Testar diretamente a escrita do EQ, seleção de slot, save e persistência em ensaios próprios antes de habilitar.

## Configurações · Identificação e bateria

| Campo / componente | Fonte, unidade e estado inicial | Atualização, ausência e teste |
| --- | --- | --- |
| Fabricante, modelo, geração e variante / `DeviceInformation` | Fabricante ASTRO Gaming (Logitech), ASTRO A50 Wireless, Gen 4 · PC/Xbox. Identificação por relatoria, rótulo e perfil | Valores de catálogo após correspondência de hardware. Não identificar outra edição só pelo nome USB. Não são exibidos abaixo da imagem nas Configurações, onde eram texto fixo (REF-044, 17/12/2026) |
| Modelo base e IDs / `DeviceInformation` | Base A00087, USB `9886:002c`, caminho lógico visto `1-4`. Fone A00085 conforme catálogo | udev/sysfs. Reavaliar caminho a cada conexão e copiar valores quando disponíveis. Excluir caráter de ID permanente do bus/porta |
| Serial / `DeviceInformation` | Indisponível para unidade de fone; GET `83` expirou | Exibir “Não disponível” quando a identidade técnica justificar o campo. Não inferir a partir do VID/PID nem do rótulo da base |
| Firmware / `DeviceInformation` | Base `40372.43`, fone `39964.43` na bancada | HID por componente. Ler na conexão, tempo curto de cache. Tratar permissão e timeout localizados, mostrar último valor apenas se rotulado. Sem atualização |
| Conexão / `DeviceInformation` | USB para base e rádio para fone, em modo PC. Estado separado de cada enlace | Base via udev. Fone por GET `54`: off, on, docked ou desconhecido. Validar dock e desencaixe fisicamente. Off ou falha HID não apaga presença USB |
| Percentual / `BatteryIndicator` | Inteiro 0–100 via GET `7C`, amostra 99% ligado, sem carga indicada | Amostra atual somente com fone em estado válido e idade ≤60 s (dois intervalos de consulta de referência). Fone desligado e fora da base pode reportar 99% em cache. Mostrar “Último valor” com hora, ou “Indisponível” |
| Estado de energia e telemetria / `CapabilityState` | Carregando, descarregando, acoplado, desligado, desconhecido. Interpretar flags disponíveis e idade | Suprimir notificações com estado insuficiente. Fallback “Sem indicação de carga” se houver contradição. Revalidar física e temporalmente antes de tratar como descarregando/conectado |
| Autonomia e tempo de uso | Ausentes da primeira interface | Nenhuma autonomia ou vida útil total é lida no protocolo. Evitar exibir dado simulado como telemetria |

Se autonomia estimada for implementada, calcular apenas com no mínimo 30 min de descarga contínua, seis amostras válidas e diminuição de ao menos dez pontos percentuais na mesma sessão. Usar taxa de descarga robusta em %/h sobre tempo monotônico e estimar `percentual atual / taxa de descarga` em horas, com rótulo “Estimativa do Alloy”. Validar erro e incerteza em ciclos reais antes de liberar. Invalidar com carga, redução brusca de taxa ou condição de uso, falta de amostra atual, aumento de percentual, alteração de bateria/firmware ou reconexão. Separadamente, duração de uma sessão on-line pode ser calculada com tempo monotônico, rotulada “Sessão atual” e reiniciada quando não for possível inferir continuidade. Nenhuma dessas estimativas consta como dado em tempo real no protótipo.

## Configurações · Preferências do dispositivo

A política de avisos fica no card **Bateria**, abaixo da telemetria e separada por um divisor. O volume dos alertas nativos mantém seu card de **Preferências**.

| Controle | Domínio e estado inicial | Aplicação, falhas e persistência |
| --- | --- | --- |
| Volume dos alertas / `SliderControl` da família Áudio | Hardware, inteiro 0–100%, ativo e salvo. GET `7A`; amostra `35/35` | Durante o gesto mostrar rascunho; no fim `setAlertVolume(value)` em HID `76`, releitura ativo/salvo. Mudança documentada e restaurada `35→34→35`. Sem tocar alerta de teste no slider. Ao reconectar reler. Aplicação volátil; gravar só pela ação global depois do gate |
| Notificações de bateria / `SelectControl` | Usar padrão global, Personalizar ou Desativar. O modo inicial usa o padrão global | Persistir opção por identidade estável ou, sem identificador único, pelo modelo, inclusive com fone desconectado. Notificações globais desligadas suspendem o envio e preservam a exceção. O volume dos alertas nativos continua independente |
| Limiar individual / `SelectControl` | Exibido em Personalizar. 5%–50% em passos de 5%, inicialmente o limiar global efetivo, originalmente 20% | Gravar após a seleção e reavaliar a partir da próxima amostra válida. Falha mantém o ajuste anterior. O controle atua no armazenamento local do Alloy |

Aplicar as regras de amostra, estado de carga, rearme e entrega da [política de bateria do Alloy](APP_SETTINGS.md#política-de-bateria-baixa). No A50, exigir telemetria válida do fone, inclusive com base presente. Testar fone desligado com percentual antigo, carga na base, reconexão breve, retomada da sessão e rejeição pelo serviço de notificações.

O protótipo distingue leitura comprovada, proposta de controle host e indisponibilidade. Informações sobre firmware e bateria são snapshots de bancada. Mixer da porta Stream, DSP externo, volume mestre HID, controle de Dolby, brilho, atualização, restauração de fábrica e preferências de energia sem validação ficam fora desta entrega.

## Correspondência com o Figma

| Visualização | Dark | Light |
| --- | --- | --- |
| Controles | Abrir frame (referência interna) | Abrir frame (referência interna) |
| Configurações | Abrir frame (referência interna) | Abrir frame (referência interna) |
| Equalizador · Básico | Abrir frame (referência interna) | Abrir frame (referência interna) |
| Equalizador · Avançado | Abrir frame (referência interna) | Abrir frame (referência interna) |

O protótipo usa dados de demonstração identificados, com referência nos valores de bancada do headset. Os cartões da Home abrem Controles. A barra contextual dá acesso ao Equalizador e às Configurações. A troca de tema conserva a visualização. Na Home escura, o retorno recupera a lista se ela tiver sido a origem. No tema claro, o retorno usa a grade disponível.

O Figma apresenta curvas calculadas de amostra para os presets de fábrica, seleção de banda e campos com aparência editável. A interface demonstra a importação direta, a criação e o menu contextual de uma entrada local, o formulário de renomear, os tooltips do Noise Gate e a seleção de destino. Edição contínua, digitação, recálculo, salvamento automático, crescimento da biblioteca e transferência de arquivos pertencem à implementação. A escrita de EQ, ativação de slot, Noise Gate e Sidetone continuam sujeitas à validação física. Visualizar protótipo (referência interna)

A revisão anterior conferiu Básico, Avançado e Microfone nos dois temas a 1440 × 900. As provas temporárias a 800 × 600 conferiram a composição do gráfico e dos campos, o empilhamento da biblioteca e o acesso à memória por rolagem. Na revisão final, as capturas a 1440 × 900 nos dois temas conferiram o menu ancorado, a inspeção de REFERENCE+ no próprio editor, a confirmação de exclusão local, o seletor de destino e o slider de retorno de voz.

## Referências de implementação

- [Evidência local e referências da variante](DEVICE_CAPABILITIES.md#3-astro-a50-wireless-gen-4--pcxbox)
- [Dispositivo e parsing no Gen 4](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/device.js) e [comandos e domínios](https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/protocol.js)
- [Manual da variante PC/Xbox](https://www.logitech.com/content/dam/astro/en/support/qsg/a50-gen-4/astro-webqsg-a50-gen4-xb1-amr-rev003.pdf)
- [PipeWire SPA Parameters](https://pipewire.pages.freedesktop.org/pipewire/group__spa__param.html) e [políticas de rota do WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html)

## Etapa 05 · Desenvolvimento e liberação

A entrega desta etapa delimita Controles e Configurações. Equalizador, biblioteca, slots, SAVE_VALUES, ganho interno do microfone e mixer Stream permanecem fora do escopo. A imagem segue a ilustração provisória autorizada do Alloy.

| Capacidade | Evidência da Etapa 05 | Disponibilidade no aplicativo |
| --- | --- | --- |
| Identidade USB, porta atual e conexão da base | Catálogo e correspondência por fingerprint, com indicação sanitizada de porta | Real. A porta é informativa e só vale na conexão atual |
| Firmware da base e estado do fone | GET do adaptador de bancada confirmou 40372.43 e fone desligado | Bancada autorizada. A janela normal permanece sem leitura HID |
| Bateria, firmware do fone e valores nativos ativos/salvos | Contrato e parsing testados offline. O fone estava desligado no ensaio; as consultas dependentes foram suspensas | Demonstração, com atualidade e falhas explícitas. Pendente em modo real |
| Ganhos Game/Chat/microfone e mute | Três objetos correlacionados pela API nativa PipeWire; dois canais por saída, um na fonte | Leitura observacional real. Escritas do sistema bloqueadas até os gates próprios |
| Balanço e valores nativos modificáveis | Fórmula linear, intenções, confirmação simulada e restauração seletiva verificadas em fixtures | Edição simulada. Balanço segue Experimental; nenhuma escrita real liberada |
| Captura para medidor e envio de notificação | Cálculo de pico e política de episódio verificados com entradas sintéticas | Medidor neutro. Captura e emissão permanecem bloqueadas |
| Preferências e renomeação | Herança, revisão e persistência local pelas migrações 003 e 005 | Identidades de demonstração guardam por unidade. A unidade real, sem identificador único, guarda nome, bateria e representação por modelo |

A autorização já executada cobriu só o acesso temporário e uma rodada GET. A associação de áudio tem vida própria e mantém seus parâmetros de leitura quando o acesso HID está ausente. Sem evidência inicial que sustente uma associação, a interface orienta reabrir o Alloy depois de o áudio estar disponível, sem reiniciar o PipeWire ou o WirePlumber. [Autorizações e bancada](TESTING.md#etapa-05--astro-a50-gen-4)

## Etapa 05.1 · Matriz de evidências

| Capacidade | Evidência de bancada | Disponibilidade no Alloy |
| --- | --- | --- |
| Interface HID 06 | Gates A e B temporários verificados. Regra removida e ACL original restaurada | Transporte integrado com opt-in de leitura e acesso confirmado |
| Firmware, estado e bateria | Base 40372.43, fone 39964.43, ligado, 73% sem carga. A Home mostrou 72% na execução normal posterior | Leitura autorizada. Estado, atualidade e contexto HID validados no backend |
| Sidetone ativo e salvo | Gate F confirmou 0/0 → 1/0 → 0/0 na bancada e no Alloy | Leitura autorizada. Escrita volátil liberada com opt-in explícito por execução |
| Noise Gate ativo e salvo | Gate G confirmou Casa/Casa → Torneio/Casa → Casa/Casa na bancada e no Alloy | Leitura autorizada. Escrita volátil liberada com opt-in explícito por execução |
| Alertas ativos e salvos | Gate H confirmou 35/35 → 34/35 → 35/35 na bancada e no Alloy | Leitura autorizada. Escrita volátil por opt-in explícito por execução |
| Ganhos Game e Chat | Gate C confirmou 100 → 99 → 100% em cada rota, com os canais proporcionais e mutes intactos, na bancada e no Alloy | Escrita por opt-in explícito por execução |
| Ganho e mute do microfone | Gate D confirmou 100 → 99 → 100% e mute desligado → ligado → desligado, na bancada e no Alloy | Escrita por opt-in explícito por execução |
| Balanço | Gate E confirmou −1 → 0 → +1 → 0 na bancada e no Alloy. Ganhos e mutes originais restaurados | Experimental. Escrita por opt-in explícito por execução |
| Medidor | Gate I confirmou a fonte física exclusiva, negociação, nível na interface e encerramento ao abrir Configurações | Captura por opt-in explícito por execução e ativação na interface. Publica somente nível e clipping |
| Avisos de bateria e exceções individuais | Política e rearme testados com dados sintéticos. A política da unidade real é guardada por modelo | Emissão para a unidade real bloqueada até as notificações do sistema (REF-026) |

O modo simulado mantém a própria autoridade e não acessa as integrações físicas. Sidetone, Noise Gate e alertas exigem `ALLOY_ASTRO_HID_NATIVE=enabled`, opt-in de leitura e ACL aplicável. `ALLOY_ASTRO_AUDIO_WRITE=enabled` habilita os cinco controles PipeWire validados. Cada escrita exige um gesto e uma releitura na instância verificada. `ALLOY_ASTRO_METER=enabled` disponibiliza o botão Ativar medição sem iniciar captura. A carga de preferências e a reconexão não reaplicam ajustes. [Como os ensaios foram executados](TESTING.md#etapa-051--integração-física-do-astro)

Os modos `validation-sidetone`, `validation-noise-gate` e `validation-alerts` são restritos aos valores dos ensaios e exigem o opt-in HID e a ACL aplicável.

**Stable (06.6.3).** Os opt-ins acima valem só no canal Dev. A Stable libera, sem variáveis nem consentimento, as capacidades do perfil da release: leitura HID, Sidetone, Noise Gate e alertas, ganhos e mute PipeWire, medidor, leitura da memória do EQ, escrita volátil e gravação persistente. Controles nativos e escritas do EQ exigem a base `40372.43` com o fone `39964.43`, relido antes de cada escrita volátil do EQ e com leitura atual do fone nos controles nativos; firmware diferente mostra motivo próprio. O balanço continua Experimental e fora da Stable. Os modos `validation*` não existem na Stable. Matriz e caminhos em [RELEASE_POLICY.md](RELEASE_POLICY.md#detalhes-da-implementação-0663); revalidação integrada (I7) concluída em [TESTING.md](TESTING.md#capacidades-sem-variáveis--0663).

### Memória no Alloy · estado dos gates

A visão tem leitura sob demanda. O modo de validação exige `ALLOY_ASTRO_HID_READ=read-only`, `ALLOY_ASTRO_EQ_READ=validation`, identificação da interface e ACL autorizada. O mesmo worker revalida visibilidade, testemunhas e gerações USB/HID antes de cada relatório. Dois snapshots completos coincidentes, com headset disponível e slot em uso estável, são necessários para publicar. A janela entre consultas ainda admite mudanças que ocorram e sejam revertidas entre observações. Uma falha descarta o lote. Timeout, resposta inconclusiva ou perda de sincronização coloca a conexão USB observada em quarentena compartilhada entre leitura da memória, telemetria e ajustes nativos. Uma divergência entre duas leituras completas pede nova comparação, sem invalidar o transporte. Os nomes preservam todos os bytes ASCII imprimíveis, inclusive espaços. Somente zeros após o terminador são aceitos como preenchimento. Na resposta observada de 52 bytes, os bytes adicionais após o terminador fazem parte da comparação do snapshot e do backup privado. A interface recebe somente o texto ASCII anterior ao terminador. Se algum banco do slot contiver bytes adicionais sem semântica verificada, a escrita do nome fica bloqueada. Nenhum padrão de valores foi aprovado como marcador de slot vazio.

Selecionar o banco ou inspecionar um slot abre um rascunho local. Depois de **Ler memória**, a visão visível consulta o slot em uso a cada dois segundos. Uma troca pelo botão do headset dispara nova leitura integral, atualiza o marcador e preserva a seleção e o rascunho. O horário corresponde à última leitura integral confirmada. Se a observação falhar, a tela conserva o último valor confirmado e oferece releitura.

O opt-in adicional `ALLOY_ASTRO_EQ_WRITE=enabled` habilita **Ativar slot**, **Aplicar bandas temporariamente** e **Renomear slot temporariamente** no mesmo worker HID. A confirmação vincula o pedido ao destino, às gerações USB/HID e à revisão observada. Aplicar bandas preserva o nome. A edição usa um slot fora de uso. A renomeação também exige texto ASCII imprimível de até 11 caracteres, nome original representável e ausência de bytes opacos nos dois bancos. A ativação espera duas observações do novo slot antes de confirmar a memória inteira. O editor local, as ações simuladas e os controles PipeWire e HID nativos mantêm suas permissões próprias.

A operação conserva no worker um backup integral dos dois bancos dos três slots, o slot em uso e os três ajustes nativos monitorados. Antes de escrever, o worker registra esse backup em armazenamento local privado para inspeção após desconexão ou encerramento. A ação **Restaurar alterações do Alloy** usa o backup em memória da última operação na mesma sessão, após confirmar que a releitura atual coincide com o último estado próprio e que os bancos gravados e dados opacos seguem íntegros. Falhas depois de um envio preservam o backup e distinguem as escritas confirmadas do envio pendente. O worker bloqueia outras escritas de EQ durante recuperação inconclusiva. Nenhuma operação é reaplicada na abertura, na reconexão ou no encerramento. [Validação integrada](TESTING.md#integração-dos-gates-1-a-5-no-alloy)

**Gravar no headset** exige um terceiro opt-in de processo, `ALLOY_ASTRO_EQ_SAVE=enabled`, que só vale junto de `ALLOY_ASTRO_EQ_WRITE=enabled`. O transporte libera `SAVE_VALUES` somente com esse gate e o worker só o envia para a combinação validada no Gate 6B.2: A50 Gen 4 PC/Xbox no descritor do catálogo, base `40372.43` e fone `39964.43`. O firmware é lido na mesma instância USB/HID ao abrir a memória e de novo imediatamente antes de cada gravação. O botão fica desabilitado sem o opt-in, com firmware diferente, com o slot em uso como destino ou sem alterações pendentes no destino. A confirmação informa a abrangência global do comando, os campos sem cobertura (brilho, desligamento automático, Dolby e outros) e a validação restrita ao modo PC. O envio exige marcar o aceite dos riscos residuais.

Antes de transmitir, o worker faz duas leituras completas e concordantes dos seis bancos do EQ e dos dez pares nativos: quatro sliders Stream, ganho HID do microfone, Sidetone, Noise Gate, alertas, EQ do microfone e balanço padrão. A primeira leitura deve coincidir com a revisão confirmada na tela. A gravação é recusada sem envio se algum par nativo tiver ativo diferente do gravado, se outro slot tiver alterações pendentes, se o destino estiver em uso ou se os bytes opacos do nome diferirem entre os bancos. Também é recusada se um nome protegido fosse alterado. O motivo aparece junto da ação. O registro privado da intenção, com as duas leituras, o estado esperado e o firmware, é sincronizado em disco antes de uma última releitura integral. Somente então sai um único `0x61`, com timeout próprio de 3,5 s. O eco `61 00` apenas confirma a resposta. A conclusão exige duas releituras iguais ao estado esperado, com o banco gravado do destino igual ao ativo e nada mais alterado. Um segundo registro guarda o resultado.

Timeout, resposta inválida, perda de acesso ou releitura divergente deixam a gravação como indeterminada. O comando não é repetido, a instância USB ambígua entra em quarentena e novas escritas de EQ e a restauração volátil ficam bloqueadas até reconectar a base e inspecionar a memória. Depois de uma gravação confirmada, os bancos ativo e gravado coincidem e não resta backup volátil. A volta ao valor anterior é uma nova aplicação temporária seguida de outra gravação autorizada. A persistência depende de um ciclo de energia e de uma nova leitura. O Alloy nunca reaplica nem regrava na conexão, na inicialização ou no encerramento. [Integração da gravação](TESTING.md#integração-da-gravação-persistente-no-alloy)

Na primeira bancada da Etapa 06, o transporte abriu a interface correta com ACL temporária. A sonda GET rejeitou uma resposta durante a primeira leitura completa e interrompeu o Gate 2. Em nova conexão, o diagnóstico confirmou a leitura do estado e do slot em uso e isolou a falha no nome ativo do slot 1. A captura privada confirmou o eco do comando e do slot, o nome ASCII terminado em NUL e quatro bytes não nulos após o terminador. O decodificador aceita esta forma de leitura preservando o corpo completo do nome. A restauração desses bytes por SET segue sem evidência. Após a correção, duas leituras concordantes confirmaram os seis bancos e o slot 03 em uso. O release apresentou os três nomes do banco gravado e o indicador histórico do slot 03. O backup privado preserva os parâmetros e nomes retornados, inclusive dados adicionais. A rodada não autoriza escrita dos parâmetros nem gravação persistente. A regra temporária foi removida e a ACL original foi verificada. [Registro da bancada](TESTING.md#primeira-bancada-dos-gates-1-e-2)

A primeira ativação de bancada recebeu o eco de 03→02. A leitura integral coincidiu com a transição e não confirmou o lote. O visor foi a 02 e o usuário restaurou 03 pelo botão físico. A sonda passou a aguardar duas leituras concordantes do destino antes da comparação integral. A ativação no aplicativo e a escrita dos parâmetros continuam condicionadas à validação autorizada.

A repetição autorizada confirmou a ativação 03→02 e a restauração para 03 pela sonda, com os seis bancos e os ajustes nativos conhecidos iguais ao backup. O visor confirmou o retorno. A ACL original foi verificada. A evidência cobre a ativação volátil em bancada, com a liberação no aplicativo ainda pendente. [Registro do Gate 3](TESTING.md#repetição-autorizada-do-gate-3)

O Gate 4 confirmou a escrita volátil de ganho e sua reversão na sonda. A banda 3 do slot 01 passou de 0 a 1 dB e voltou a 0 dB por releitura, com o slot 03 em uso. Os seis bancos e os ajustes nativos conhecidos coincidiram com o backup ao final. A liberação de escrita no aplicativo permanece pendente. [Registro do Gate 4](TESTING.md#gate-4--ganho-de-uma-banda)

No ensaio exclusivo de frequência, a banda 3 do slot 01 confirmou 783 → 784 → 783 Hz, com ganho de 0 dB e Q12 bruto de 8192 preservados. O banco gravado permaneceu intacto e a releitura final conferiu os dois bancos de todos os slots. A confirmação vale para a escrita volátil na sonda. [Registro de frequência](TESTING.md#gate-4--frequência-de-uma-banda)

O Gate 4C confirmou Q12 bruto 8192 → 8193 → 8192 na banda 3 do slot 01, mantendo 0 dB, 783 Hz, o banco gravado e o slot 03 em uso. A releitura final confirmou os seis bancos e ajustes nativos conhecidos. [Registro do Gate 4C](TESTING.md#gate-4c--q12-de-uma-banda)

Os slots 01 e 03 apresentaram bytes adicionais nos dois bancos e seguem inelegíveis para escrita do nome. A renomeação na biblioteca local continua independente da memória física. [Decisão de bancada](TESTING.md#gate-4--nome-de-um-slot)

O Gate 4D.1 confirmou que o reenvio do próprio nome do slot 02 recebe o eco correto e mantém os seis bancos e ajustes nativos conhecidos iguais ao backup, com o slot 03 em uso. O Gate 4D.2 confirmou a troca e restauração do nome ativo no mesmo slot, com igualdade final dos seis bancos, corpos de nome e ajustes nativos conhecidos. [Gate 4D.1](TESTING.md#gate-4d1--reenvio-do-nome-original-do-slot-02) · [Gate 4D.2](TESTING.md#gate-4d2--alteração-reversível-do-nome-do-slot-02)

O Gate 5 consolidou a recuperação em caso de conflito ou resposta ambígua. A restauração volátil exige coincidência entre a releitura e o último estado próprio confirmado e preservação do banco gravado e dos dados opacos dos dois bancos em relação ao backup. Em caso de conflito, preservar o backup e o rascunho e distinguir o último valor confirmado de qualquer envio pendente. [Gate 5](TESTING.md#gate-5--recuperação-de-falhas-e-alterações-externas)

A investigação do Gate 6A trata a gravação como global. A enumeração completa do que `SAVE_VALUES` altera continua pendente para o firmware observado. [Gate 6A](TESTING.md#gate-6a--investigação-e-preparação-da-gravação-persistente) O Gate 6B.2 confirmou a gravação e a restauração persistentes de uma banda nessa unidade. A integração reproduz as mesmas condições no aplicativo e não amplia a cobertura dos campos sem leitura. [Gate 6B.2](TESTING.md#gate-6b2--ensaio-controlado-de-save_values)
