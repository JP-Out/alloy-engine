# Alloy Engine — Redragon VATA PRO

Especificação de Iluminação e Configurações para o **Redragon VATA PRO K580RGB-PRO ABNT2** cabeado. A fonte para os nomes e parâmetros é a [matriz brasileira](diagnosticos/redragon/MATRIZ_EFEITOS.md). O [protocolo EVision da unidade](diagnosticos/redragon/PROTOCOL.md), os [ensaios](diagnosticos/redragon/testes/RESULTADOS.md) e a [pesquisa de capacidades](DEVICE_CAPABILITIES.md) determinam o que pode ser liberado. A [arquitetura da prévia RGB](RGB_EFFECT_PREVIEW.md) define a representação universal de teclados.

## Identificação e escopo

| Campo | Fonte em execução e apresentação |
| --- | --- |
| Produto, modelo e layout | Redragon VATA PRO, K580RGB-PRO, ABNT2. Catálogo validado pelo pacote oficial e pela etiqueta da unidade. A identificação USB compartilhada exige confirmação da família |
| Conexão e presença | USB, cabeado. Em Configurações › Identificação, mostrar **Porta USB** quando udev/sysfs resolverem de forma inequívoca o caminho físico do dispositivo USB atual. Atualizar a linha ao reconectar ou mudar de porta e omiti-la quando o caminho não for confiável. **ID USB** continua mostrando VID:PID. Número de barramento, número de dispositivo e nome hidraw são efêmeros |
| ID USB | `0c45:5004`, unidade SONiX. Validar a interface 01 e a coleção `ff1c:0092`, com descritor compatível |
| Revisão USB | `1.05`, normalizada a partir de `bcdDevice 0105`. Exibir como **Revisão USB** |
| Versão do firmware | Indisponível enquanto faltar um campo identificado no hardware. O nome do atualizador do pacote não identifica a versão instalada |
| Número de série | Usar valor de dispositivo apenas se exposto e confiável. No protótipo, o campo fica oculto sem valor verificável |

O núcleo Rust identifica a unidade, correlaciona udev e hidraw e oferece comandos semânticos à interface Tauri/React. O fingerprint exigido para escrita é o SHA-256 do descritor da interface 01 documentado em [PROTOCOL.md](diagnosticos/redragon/PROTOCOL.md#unidade-e-pacote). VID/PID isolado não autoriza escrita. A identidade precisa sobreviver à reenumeração preservando a unidade física, sem depender de número de barramento ou de `hidraw`. Com unidades indistinguíveis, suspender escrita até resolução. O report ID é `04`, com 64 bytes contando o ID. O acesso local à interface de controle segue a [análise de isolamento](#acesso-à-interface-01-e-isolamento). Uma ACL geral no hidraw não é aceita como política permanente. A interface HID padrão de digitação permanece operante.

## Identidade, acesso e leitura (07.3 e 07.4)

### Veredito de identidade

`alloy-core::vata::identity` avalia evidências passivas de udev e sysfs: revisão USB, classe/subclasse/protocolo das interfaces 00 e 01, nó hidraw único da interface 01, SHA-256 do descritor e coleções de topo analisadas no próprio descritor. O protocolo só é permitido com veredito **compatível**. VID/PID isolado nunca basta.

| Veredito | Condição | Leitura |
| --- | --- | --- |
| Compatível | Revisão `0105`, interfaces `03/01/01` e `03/01/02`, descritor com o SHA-256 documentado e coleção `ff1c:0092` só com o report `04`, com entrada e saída | Permitida |
| Inconclusiva | Revisão, interface ou descritor ilegível, nó ausente ou mais de um nó na interface 01 | Bloqueada |
| Revisão, interface ou descritor incompatível | Valor lido diferente do validado | Bloqueada |
| Desconectado | Sem sessão conectada | Bloqueada |
| Acesso indisponível | Compatível, mas o usuário não tem leitura e escrita no nó | Bloqueada |
| Ambíguo | Mais de uma unidade compatível conectada, sem atributo que as distinga (a unidade não expõe série) | Bloqueada até restar uma |

A identidade do inventário continua sendo o caminho USB verificado, sem barramento, número de dispositivo ou nome hidraw. Configurações mostram **ID USB**, **Revisão USB** e **Porta USB** (`ID_PATH` do udev) somente quando observados.

### Acesso à interface 01 e isolamento

**Modelo de ameaças.** A interface 01 do VATA reúne a coleção de fabricante (report `04`) e um teclado NKRO completo (report `01`), além de controles de sistema e de mídia. O hidraw entrega a todo descritor aberto todos os relatórios de entrada da interface. Não existe abertura exclusiva: `flock` é cooperativo e `EVIOCGRAB` só se aplica ao evdev. `HIDIOCREVOKE` revoga um descritor, mas não restringe o que ele lê. Quem abrir o nó, portanto, recebe tudo o que é digitado. Quem puder escrever nele também envia qualquer comando de fabricante, inclusive remapeamento (`08`) e macros (`0a`): isso permite injetar digitação e deixar alterações gravadas no teclado. Os ativos protegidos são a digitação e a configuração gravada do teclado. O adversário é qualquer processo da conta do usuário (navegador ou extensão comprometidos, scripts, programas sem sandbox). O Wayland isola a digitação entre clientes, mas o acesso ao hidraw contornaria essa proteção.

| Alternativa | Resultado | Decisão |
| --- | --- | --- |
| A · `uaccess` ou ACL permanente no hidraw da interface 01 | Simples, mas qualquer processo da sessão passa a ter leitura e escrita da interface 01: lê a digitação e pode remapear teclas ou gravar macros | Rejeitada como política. Aceitável só como janela temporária de bancada, com autorização |
| B · Auxiliar `setgid` mínimo, grupo dedicado e regra udev `GROUP`/`MODE 0660` só nesse nó, sem `uaccess` | Usuários comuns não abrem o nó, nem para ler nem para escrever. O auxiliar valida a identidade, envia somente comandos fixos, descarta relatórios diferentes de `04` sem examiná-los e termina. Processo `setgid` não pode ser depurado pelo usuário e ignora `LD_PRELOAD` | **Recomendada para o produto (07.6)**, sujeita a aprovação. Exige grupo, binário privilegiado no pacote e auditoria |
| C · Serviço de sistema como root, ativado por socket | Isolamento equivalente ao de B, mas com daemon, IPC de sistema e política polkit | Rejeitada por complexidade |
| D · logind `TakeDevice` ou portal | `TakeDevice` só atende ao controlador da sessão (o compositor). Não há portal para hidraw | Indisponível para o aplicativo |
| E · HID-BPF negando a abertura | Exige carregador privilegiado e programa BPF por kernel | Rejeitada por complexidade |
| F · Desanexar `usbhid` ou usar usbfs | Derruba a digitação da interface 01 | Proibida |

### Decisão: auxiliar `setgid` (alternativa B), aprovada em 12/12/2026

Aprovação **arquitetural** para a 07.6, **antecipada para a 07.5** (implementação em [Escritas e auxiliar](#escritas-e-auxiliar-075)). Instalação efetiva, mudança de permissões e ensaios físicos seguem dependendo de autorização específica. Condições:

- Grupo dedicado `alloy-hid`, sem usuários comuns como membros. Regra udev só na interface de controle (`0c45:5004`, interface 01), com `GROUP`/`MODE 0660`, sem `uaccess` nem ACL geral.
- Auxiliar em Rust, `setgid alloy-hid`, nunca root. Binário e diretórios de instalação do root, sem escrita por usuários comuns.
- Só operações semânticas permitidas, sem comandos HID arbitrários, offsets ou caminhos livres. Identidade, descritor, revisão, parâmetros e capacidades validados de forma independente, inclusive quando o auxiliar for invocado diretamente por outro programa.
- Nenhum relatório de digitação interpretado, armazenado, registrado ou encaminhado. Nenhum descritor HID entregue ao aplicativo.
- Proteção contra depuração, vazamento de memória e influência do ambiente. Avaliar a permissão de execução em ambientes com vários usuários.
- Serialização, limites de frequência e concorrência, integrados à segurança física e à recuperação existentes.
- Falha fechada, sem fallback automático para acesso direto. Sem daemon, serviço root nem pedidos recorrentes de senha, e independente da interface gráfica.
- A 07.6 valida instalação, atualização e remoção pelo pacman, inclusive a resolução do GID do grupo no sistema de destino.

**Exclusão cooperativa x isolamento efetivo.** A trava do dispositivo da raiz de segurança física compartilhada e o `flock` no hidraw impedem que Stable e Dev, ou duas leituras do mesmo canal, intercalem consultas. Isso não impede que outro programa (OpenRGB, por exemplo) abra o nó. Nesse caso, a validação de report ID, tamanho, eco do pedido e status recusa respostas trocadas, e nenhum valor é exibido. Só as alternativas B, C ou E isolariam de fato o nó.

**Estado atual.** O Alloy nunca altera permissões. O nó permanece `root:root 0600`, sem ACL, até a instalação autorizada do auxiliar. A leitura direta da 07.4 continua opt-in do Dev (`ALLOY_VATA_READ=read-only`) e nunca escreve. O caminho definitivo é `ALLOY_VATA_READ=helper`: leitura e escrita só pelo auxiliar, sem fallback para o acesso direto. A Stable não lê nem escreve. `ALLOY_VATA_READ=bench-fixture` usa um transporte falso com a evidência de bancada, nunca abre o nó e aparece rotulado como simulado.

### Adaptador de leitura

- `protocol.rs` só codifica `03` (0x2c bytes) e `05` (42 bytes no offset `42 × slot`) e valida, na resposta, tamanho 64, report `04`, eco dos bytes 1–6 e status 0.
- `reading.rs` lê `03`, resolve o slot ativo (byte 10, recusado fora de 0–2) e lê os três registros. Qualquer falha descarta a leitura inteira. A interpretação usa só campos confirmados: efeito (`+0`, desconhecido preservado), brilho (`+1`), velocidade (`+2`, exibida como nível que cresce com a rapidez: `5 − byte` no Spectrum, o próprio byte nos demais efeitos, por `speed_level`), direção (`+3`, bruta, com `ff`/`00` associados ao par do efeito e sentido físico não confirmado) e cor (`+5..+7`, só no Sólido). Valores fora de 0–25, e a velocidade do Spectrum acima de 5, ficam em bruto. Aceso/apagado só é afirmado quando a escrita de brilho do efeito foi validada (Spectrum). Os registros e o bloco `03` brutos seguem no snapshot em hexadecimal.
- O transporte Linux (`discovery/vata.rs`) recusa root, revalida o nó pelo descritor e pelo token USB, abre com `O_NOFOLLOW`, usa `flock` não bloqueante, envia somente pedidos `03`/`05` vindos do núcleo, espera cada resposta até 500 ms e descarta, sem examinar, relatórios diferentes de `04`. O nó fica aberto apenas durante as quatro trocas.
- A leitura ocorre ao abrir Iluminação, sempre que a janela recebe foco e após reconexão do nó. **Ler novamente** só aparece junto às mensagens de estado recuperável (falha, em uso, segurança indisponível, ainda não lida) e na leitura simulada do Dev. Com a leitura real confirmada não há mensagem nem botão; a releitura vem do foco. Exibir o botão também nesse estado é um controle novo e depende do Figma e de aprovação. Cada leitura envia quatro relatórios (`03` e `05` × 3). Não há polling nem intervalo mínimo; o número total depende do uso da janela. O snapshot leva geração da conexão, geração do nó HID, revisão e origem. Resultados de uma conexão ou nó anteriores são descartados.

## Escritas e auxiliar (07.5)

**Domínios liberados** (só slot 0, só a partir de um efeito conhecido do catálogo): seleção de Spectrum (4), Sólido (6), Corrida das Sombras (12) e Customizável (20); brilho 0–5 no Spectrum (1, 2 e 3 validados por releitura e confirmados a olho em 12/12/2026) e no Sólido (0–5 escritos, relidos e vistos no gate 6, mesma tabela de brilho no firmware) e {4, 5} na Passagem Dupla (16); velocidade 0–5 no Spectrum (bytes 3 e 4 validados por releitura; 0–5 pela análise do firmware 0105, que congela o ciclo de 6 em diante; extremos escritos, relidos e vistos a olho em 12/12/2026); cor global das teclas no Sólido, só com a flag de cor `0` lida. Direção, paleta, Customizável por tecla e os demais efeitos e níveis seguem indisponíveis até evidência própria. Valores do configurador oficial não ampliam os domínios.

**Transação** (`vata::writing`). Antes: estado lido igual ao digest SHA-256 do snapshot em que a interface se baseou (slot e três registros), slot 0, efeito conhecido, campo e valor no domínio, mudança efetiva. Depois: `01 → 06 → 02` com 10 ms antes do `02`; o `02` sai sempre que o `01` foi aceito; releitura dos três registros e comparação com o plano, que só muda os bytes do campo (na cor, a flag `0` e a tripla em dois `06`). Desfechos: **confirmado**, **recusado** (nada enviado) ou **não confirmado** (algo enviado e a releitura não comprova). Sem nova tentativa automática.

**Auxiliar** (`crates/alloy-hid-helper`). Binário Rust `setgid alloy-hid`, nunca root, sem daemon. Gramática fixa: `vata read` e `vata apply --unit <token> --state <digest> {effect|brightness|speed} <n> | color <RRGGBB>`. Recusa antes de qualquer acesso: privilégio diferente do esperado (`euid` comum, `egid ≠ rgid`), descritores 0–2 ausentes, limites de recursos insuficientes, argumentos fora da gramática, sessão local ativa ausente (`/run/systemd/sessions`, `seat0`, ativa, não remota). Endurecimento: `PR_SET_DUMPABLE 0`, `no_new_privs`, `close_range`, `umask 077`, sinais bloqueados, `RLIMIT_CORE/NOFILE/CPU/FSIZE/NPROC` reduzidos, ambiente nunca lido, pânico aborta sem mensagem. Serialização e frequência no próprio auxiliar, também quando invocado diretamente: `flock` em `/run/alloy-hid/vata.state`, intervalo de 500 ms entre escritas e 150 ms entre operações, 20 escritas por minuto, 200 por hora e 120 leituras por minuto, registrados antes de abrir o nó. O auxiliar nunca cria arquivos: diretório e arquivos vêm do `tmpfiles` do root. Descoberta pelo sysfs com o veredito do núcleo; abertura com `O_NOFOLLOW`, conferência do `rdev`, de `HIDIOCGRAWINFO`, do descritor (`HIDIOCGRDESC`) e do caminho físico após abrir, e nova descoberta para excluir troca entre verificação e abertura; `flock` no hidraw. Só `01`, `02`, `03`, `05` e `06` montados pelo núcleo saem; relatórios diferentes de `04` são zerados e descartados sem exame. Bloqueio da conexão no próprio auxiliar, independente do aplicativo: a conexão USB (`b<bus>d<dev>:<porta>`, sem o nó hidraw) vai para `vata.state` antes de qualquer envio e só sai num desfecho confirmado ou recusado e registrado no diário. Uma reenumeração do hidraw sem desconexão física não libera o bloqueio. Com a conexão bloqueada, `vata apply` é recusado (`quarantined`) até a reconexão ou o boot. A leitura continua permitida. Diário em `/run/alloy-hid/vata.journal` com intenção, resultado e digests, sem bytes de digitação. Saída: uma linha JSON versionada; o descritor nunca sai do auxiliar.

**Aplicativo.** `ALLOY_VATA_WRITE=enabled` (Dev) só vale com `helper` ou `bench-fixture`. O auxiliar é aceito somente no caminho fixo do canal (`/usr/local/lib/alloy-engine/` no Dev, `/usr/lib/alloy-engine/` no pacote), arquivo e diretórios do root sem escrita de grupo ou outros, `setgid` do grupo `alloy-hid`; execução com ambiente vazio, sem `stdin`, prazo de 15 s e resposta validada. O token da unidade devolvido pelo auxiliar precisa corresponder à porta USB observada. A intenção (`apply_vata`) é validada contra o snapshot confirmado e sua revisão; uma por unidade, sem sobreposição com leituras. Antes de executar: trava do dispositivo da segurança física compartilhada, bloqueio durável da conexão USB e registro `pending` em `vata-recovery/` (diretório novo, ignorado pela Stable v0.1.0), ambos sincronizados. Depois: registro do desfecho; o bloqueio só sai se o desfecho foi confirmado ou recusado. Não confirmado, interrompido ou sem registro: a conexão fica em quarentena até a reconexão física, sem leitura nem escrita. Uma recusa por estado alterado relê, nunca reescreve. Conexão, reconexão, início e encerramento não aplicam nada.

**Interruptor e bloqueio** (`vata::control`). Uma regra só, no núcleo, para leitura, escrita e prévia: brilho 0 apaga onde isso foi observado nesta unidade (`zero_turns_off`: Spectrum e Sólido, exposto no catálogo como `zeroTurnsOff`). Desligar grava brilho 0; religar grava a referência, o último brilho positivo confirmado do **slot 0**, lido ou escrito, guardado pelo Alloy em `vata-restore.json` (versão 2, `{"version":2,"level":n}`) no diretório de dados do canal. O firmware guarda um brilho por slot e a troca de efeito o preserva, por isso a referência é do slot, não do efeito; a versão 1 (por efeito) migra adotando a última referência confirmada. `access` é o contrato publicado: listas liberadas, interruptor e `locked`. Apagada e religável (`locked`), só o interruptor altera o teclado, e `resolve` recusa as demais intenções com **lighting_off** antes de qualquer envio; efeito, brilho, velocidade e cor ficam visíveis e desabilitados, com o brilho exibindo a referência. O bloqueio só existe quando o interruptor pode religar: sem referência válida, nada bloqueia e o brilho escolhe um nível positivo. Assim nenhum estado apagado é um beco sem saída, e o estado original (Sólido, brilho 0, `#FFFFFF`) volta pela própria sessão: religar, escolher Sólido e a cor, desligar. A interface só desenha o contrato, sem regra paralela. Testes de regressão percorrem os estados alcançáveis pelas intenções e exigem o original byte a byte a partir de cada estado liberado.

**Fidelidade de cor do Sólido (investigação de 12/12/2026).** Branco `#FFFFFF` e cinza `#808080` aparecem vermelhos no teclado; vermelho, verde e azul aparecem corretos, o azul com pouca intensidade. A causa **não está nos bytes, na flag nem no software oficial**: o configurador grava a cor fixa com a flag `+4 = 0` e o `COLORREF` em `+5..+7` sem transformação, igual ao Alloy, e a releitura confirmou a tripla e a flag. O firmware 0105 trata `+5..+7` linearmente no Sólido e usa o próprio branco em outros caminhos. Nada encontrado no firmware transforma branco em vermelho. A hipótese restante era dependente da carga: com os três canais acesos, a corrente média triplica. Uma queda da alimentação dos LEDs apagaria primeiro os canais de tensão direta maior (verde e azul) e deixaria o vermelho. Essa hipótese é coerente com todas as observações. No gate 6, o branco passou de dourado (brilho 1) a vermelho (3–5). Com dois canais, amarelo e magenta ficaram vermelhos e ciano ficou verde. Na porta USB original, a perda cresce com a carga e afeta primeiro o azul e depois o verde. **Causa identificada (12/12/2026): a porta USB.** O responsável trocou o teclado de porta: ele saiu da `3-3`, no controlador do processador (AMD Matisse, `0b:00.3`), e foi para a `1-4`, no controlador do chipset (AMD A320, `02:00.0`). Na porta nova, o Spectrum mostrou todo o espectro com todos os LEDs acesos: ciano, vermelho, magenta, amarelo e laranja. Teclado, firmware, configuração e cabo eram os mesmos, então a perda das misturas depende da porta, ou seja, da alimentação que ela entrega. Isso descarta desgaste dos LEDs e um limite de corrente do próprio circuito. O mecanismo exato da porta antiga não foi medido (tensão, limite do controlador ou ligação do painel). Na porta nova, a regra udev valeu do mesmo jeito: `hidraw1` `root:alloy-hid 0660` e `hidraw0` `root:root 0600`. O Alloy grava e relê a cor correta. Na porta nova, branco, primárias, misturas e laranja foram confirmados a olho no gate 6 breve. A fidelidade física depende de uma porta com alimentação suficiente. A tabela de brilho do firmware faz os passos 3 → 4 → 5 (×1,48 e ×1,34) parecerem bem menores que os de 1 a 3 (×2). Análise do firmware

**Prévia de cor.** Branco e cinza não têm matiz: a prévia não reforça a saturação de cores neutras (antes o branco aparecia vermelho). A nota **Níveis liberados** só aparece quando a evidência deixa lacunas na faixa a partir de 0.

**Interface.** Sliders físicos mantêm o arraste como rascunho local preso aos níveis liberados (no sentido do gesto) e enviam a intenção ao soltar, numa tecla ou ao sair do controle. A cor sai somente pelo **Aplicar** do editor. O seletor lista só os efeitos liberados e o atual. Pendente, confirmado, recusado e não confirmado têm mensagens próprias; a simulação declara que o teclado não foi alterado. Sem controles ou telas novos.

**Instalação preparada, não executada.** `packaging/vata-helper/`: grupo de sistema sem membros (`sysusers`), `/run/alloy-hid` `0770 root:alloy-hid` com `vata.state` e `vata.journal` `0660` (`tmpfiles`) e `71-alloy-engine-vata.rules` (`usb_id`, `0c45:5004`, revisão `0105`, interface 01, `GROUP="alloy-hid"`, `MODE="0660"`, sem `uaccess`). `scripts/vata-helper-dev.sh status | install <binário> | uninstall` instala a bancada do Dev em `/usr/local/lib` e `/etc`, sem reaplicar regras a nós existentes. A integração ao PKGBUILD fica para a 07.6.

**Riscos residuais.** O grupo `alloy-hid` também lê a digitação: qualquer falha no auxiliar exporia esse acesso ao usuário que o executa, mitigada pela gramática fixa, pela ausência de saída de relatórios e pelo endurecimento. Qualquer usuário local com sessão ativa no `seat0` pode executar o auxiliar e mudar a iluminação dentro dos domínios liberados e dos limites. A exclusão com outros programas que abram o nó como root continua cooperativa. A persistência no flash de cada campo segue não caracterizada. O bloqueio do auxiliar é da conexão USB (barramento, endereço e porta), não do nó hidraw. Se uma reconexão reusar o mesmo endereço USB, o bloqueio continua (falha fechada) até a próxima reconexão ou o boot.

## Navegação e composição

O cartão do teclado na Home abre **Iluminação**. O `DeviceLayout` conserva cabeçalho do Alloy, barra contextual e área rolável. Voltar recupera o modo de apresentação da Home na mesma combinação de tema quando disponível. O ícone Lucide `lightbulb` com tooltip **Iluminação** abre a visão principal. Sol e lua ficam reservados ao seletor de tema. A chave no rodapé representa as configurações do dispositivo. A engrenagem do cabeçalho identifica o aplicativo. Trocar tema mantém a visualização e, no protótipo, o efeito escolhido.

As duas telas reutilizam o cabeçalho global com a marca ALLOY ENGINE bicolor, o divisor de largura integral, as ações de janela e o `DeviceSidebar`. O título da visão começa na margem esquerda. Em Iluminação, centralizar **Redragon VATA PRO** acima do teclado universal, com largura de referência de 836 px e proporção fixa. Envolver as teclas na base universal neutra definida em [RGB_EFFECT_PREVIEW.md](RGB_EFFECT_PREVIEW.md#moldura-universal-da-prévia), sem reproduzir carcaça ou afetar a iluminação. Exibir somente **ABNT2 Full Size** abaixo do teclado. Explicar pela ajuda contextual que a visualização depende do estado conhecido do dispositivo. O toggle **Iluminação** abre o card e um divisor separa a ativação dos parâmetros. A grade usa até três colunas, largura útil mínima de 344 px por campo, 32 px entre colunas e 20 px entre linhas. Recolher a grade conforme a largura disponível, com rolagem vertical na área principal em janelas menores.

Configurações segue a apresentação do A50, com foto e nome centralizados sobre o fundo e o card **Identificação** abaixo. O título fica no alinhamento esquerdo que a área útil determina. O grupo central referencia o contêiner responsivo, e o card usa a largura disponível. Modelo, layout, fabricante, conexão, **ID USB** e revisão ficam na identificação. Porta, série e firmware aparecem quando houver fonte válida. A Home também utiliza a foto do modelo.

O card **Preferências** fica abaixo de Identificação. **Representação do teclado** oferece **Usar padrão global** e **Personalizar**. Layout e formato mostram os valores efetivos em herança. Personalizar libera a escolha entre pares disponíveis no renderer e prevalece sobre a detecção e os padrões globais. Persistir por identidade estável, com retorno ao padrão global. Aplicar apenas ao desenho da prévia. A variante física ABNT2 na identificação, o mapa do teclado, o layout do sistema e as configurações do firmware permanecem independentes. [Resolução e persistência](APP_SETTINGS.md#resolução-da-representação)

Representação do teclado, Layout e Formato usam seletores compactos alinhados no mesmo card. Em herança, Layout e Formato mantêm a altura de 40 px e exibem o par efetivo como informação. A escolha manual usa listas ancoradas. O seletor de efeito conserva o catálogo centralizado e a altura de 48 px para acomodar a seleção principal. [Padrões de seleção](DESIGN_SYSTEM.md#seleção-e-estados)

## Catálogo e disponibilidade

Identificadores são os decimais **1 a 18 e 20**, com os nomes de exibição derivados da [matriz de efeitos](diagnosticos/redragon/MATRIZ_EFEITOS.md#matriz-por-efeito). O 19 fica omitido. A UI padroniza **Lâmina Veloz** (3), **Reativo (horizontal)** (9), **Corrida das Sombras** (12), **Passagem Dupla** (16) e **Vulto do Espectro** (18), mantendo os identificadores e rótulos originais no material de investigação. Em app e protótipo, marcar o item selecionado no catálogo com fundo e indicador visível. Um código desconhecido recebido pela interface continua legível como “Efeito desconhecido (ID)”, sem conversão para outra opção.

| Caso | Campos exibidos | Estado real e demonstração |
| --- | --- | --- |
| Spectrum (4) | Brilho e velocidade | Brilho 5 → 0 → 5 confirmado visualmente. Velocidade 3 → 4 → 3 confirmada por leitura. Firmware 0105: período `40 × (byte + 1)` tiques, byte maior é mais lento e 6+ congela. Exemplo inicial de bancada 5 e 3 |
| Sólido (6) | Brilho e cor das teclas | Seleção e cores vermelha/azul confirmadas. Seleção após Spectrum persistiu num ciclo USB. O controle de cor não é de laterais |
| Corrida das Sombras (12) | Brilho, velocidade e direção vertical | Seleção e escrita em `0x00`/`0xff` confirmadas por leitura. A direção física continua inconclusiva |
| Passagem Dupla (16) | Brilho e cor | Passo 5 → 4 → 5 de brilho verificado por leitura. A cor deste modo ainda é evidência do configurador |
| Vulto do Espectro (18) | Brilho e dispersão/convergência | Os rótulos seguem os ícones oficiais. A direção física segue pendente. O ramo observado não oferece velocidade |
| Surmount (17) | Brilho e paleta | Quatro posições de paleta. Leitura semântica e escrita seguem em validação. Sem campo hexadecimal livre |
| Lâmina Veloz (3) | Brilho, velocidade e direção | Cor é condicional ao fluxo oficial. A UI informa validação pendente e expõe o seletor somente com predicado adicional confirmado |
| Customizável (20) | Estado preservado, com indicação de que o editor ainda não está disponível | Esc no índice 0 passou em leitura e observação visual. Demais LEDs e persistência da paleta após reconexão seguem pendentes |
| Demais | Controles conforme B, V, D e C da matriz | Catálogo e disponibilidade por análise do app. Tratar a escrita como não validada quando faltar ensaio por campo e modo |

No backend, `fieldsFor(mode)` retorna compatibilidade, domínio, leitura e validação de escrita separadamente. Incompatível fica ausente. Compatível com confirmação insuficiente pode oferecer leitura identificada ou prévia declarada no protótipo. Em execução real, permitir edição somente conforme o gate validado da combinação SKU, revisão, modo e parâmetro. Não emitir comandos para antecipar uma seleção ainda na lista.

## Especificação dos controles

| Controle | UI, domínio e leitura | Aplicação proposta, confirmação e limites |
| --- | --- | --- |
| Efeito | `EffectPicker`, ID enumerado. Exibir nome e chevron descendente. A superfície inteira abre o catálogo, com estados normal, hover, foco, pressionado, aberto e desabilitado | Selecionar uma opção liberada consolida uma intenção ao fechar o seletor. Validar identidade, slot e revisão, escrever somente os campos autorizados pelo modo e conferir com leitura. Sem edição por lotes enquanto se percorre lista com o foco |
| Brilho | `SliderControl` + `SliderRail` Stepped, domínio do app `0–25`, passo bruto inteiro 1. Leitura em `+1`. Exibir nível, sem símbolo de % | Valores `0, 1, 4, 5` observados e cobertura conforme modo. O intervalo de fabricação pode não ter 26 degraus visuais distintos. Em execução, restringir seleção aos degraus liberados por modo até ampliar teste. Emitir no fim do gesto. Sem converter para porcentagem ou tratar 5 como máximo universal |
| Velocidade | Mesmo slider, domínio do app `0–25`, passo bruto 1 em `+2`. A UI mostra nível, sem frequência ou milissegundos presumidos | Confirmação por leitura local de 3 e 4 em Spectrum. No Spectrum, o nível exibido é invertido em relação ao byte (decisão do responsável, 12/12/2026): nível 0 grava o byte 5 (mais lento) e nível 5 grava o byte 0 (mais rápido), então arrastar para a direita acelera. Nos demais efeitos o nível é o byte até haver evidência do sentido. Validar extremos visualmente e por efeito. Emitir no fim da interação |
| Direção | Segmentado com ícone e texto por opção. Campo `+3`, par `0xff` e `0x00` | Exibir os rótulos da tabela abaixo. Mostrar indicação discreta de validação física pendente. A leitura em Corrida das Sombras confirmou bytes e restauração. A direção observável de cada opção ainda precisa de bancada |
| Cor das teclas | `ColorControl` abre um editor com plano de saturação/valor HSV, barra de matiz, amostra e campo HEX `#RRGGBB` normalizado. Cada canal usa 0–255. Dados em `+5..+7` e flag `+4` quando aplicável | Arrastar no seletor altera apenas a prévia. Confirmar com “Aplicar cor” ou Enter válido. Soltar o ponteiro e sair do campo atualizam somente o rascunho. No Sólido, o caminho de cor fixa confirmou flag 0, vermelho e azul em bancada. Verificar a tripla e a flag. Usar lista de permissões por efeito para outras combinações |
| Paleta | Segmentos discretos com cor e nome. Surmount tem vermelho, amarelo, verde e azul. Campo candidato `+0x11`, valores 0–3 | Somente demonstração/consulta até confirmar operações e interpretação no teclado. Sem seletor de RGB livre ou escrita derivada dos swatches |
| Cor condicional | Mensagem breve quando a matriz registra um predicado ainda não resolvido | Sem apresentar color picker ou inventar faixa. A visibilidade é decidida pelo adaptador quando a condição estiver verificada |

### Toggle global de iluminação

**Requisito do produto.** O toggle **Iluminação** fica disponível independentemente do efeito selecionado. Desligar deve apagar todos os LEDs de iluminação controláveis pelo Alloy, incluindo as regiões que vierem a ter controle validado. O efeito, o nível anterior, a velocidade, a direção, a cor e a paleta devem ser preservados conforme aplicável. Enquanto a luz estiver desligada, manter os parâmetros visíveis e desabilitados. Ao religar, restaurar a configuração anterior. O estado deve acompanhar os ajustes físicos do teclado.

**Evidência e liberação.** O apagamento por brilho `5 → 0 → 5` foi validado em **Spectrum (4)**. Investigar o mecanismo para os demais efeitos e regiões e verificar a restauração da configuração e o efeito dos atalhos físicos. O requisito universal permanece pendente de validação. Até a liberação de cada caminho de escrita, manter o toggle visível e indicar a indisponibilidade da operação quando faltar cobertura técnica, leitura ou permissão. Um estado desconhecido deve permanecer distinto de apagado.

1. Ler identidade, geração, modo, slot, brilho, velocidade, direção e cor antes de decidir. Para desligar, capturar o último brilho positivo do mesmo dispositivo, slot e efeito. Guardar no Alloy para restaurar, separadamente do estado real.
2. Serializar a intenção no escritor existente. Usar o mecanismo aprovado para o escopo, incluindo brilho zero quando houver evidência. Preservar os parâmetros e a paleta. Ao religar, restaurar a configuração anterior compatível com o snapshot atual. No caminho de brilho zero, basta restaurar o último brilho positivo, pois os outros parâmetros permanecem no teclado. Na ausência de referência válida, pedir um nível positivo permitido, sem supor 5.
3. Ignorar no-ops. Reconsultar a unidade após ajustes físicos detectáveis e depois de escrever. Confirmar a nova leitura com revisão consistente e publicar sucesso silenciosamente. Tratar o estado de brilho como indicação de ligado/desligado somente onde essa equivalência foi validada. Um modo novo, outro slot ou outra unidade invalida a restauração automática do snapshot anterior. Reconexão só atualiza a leitura.
4. Enquanto a transação estiver pendente, manter o último estado confirmado e impedir cliques concorrentes. Em falha, reler antes de indicar ligado ou desligado. Se o resultado continuar desconhecido, indicar indisponibilidade com ação de nova tentativa. Em conflito externo, aceitar o estado lido e revalidar para uma nova ação.
5. Antes da liberação, testar zero, restauração, zonas afetadas, comportamento após atalho físico e reconexão, persistência, conflitos e erros após envio em cada efeito/revisão que vier a ser habilitado. O resultado do Spectrum não cobre a paleta Customizável, as faixas laterais de outros modos nem comportamentos reativos.


Ao desligar, manter visíveis o seletor do efeito e os controles do modo na mesma geometria. O estado desabilitado reduz o realce e a opacidade preservando rótulos, escala, escolha e último valor positivo. Bloquear ponteiro, foco acionável e abertura de sobreposições nesses controles. Manter o toggle disponível para religar. A prévia muda para **Apagada**, com as mesmas teclas, proporção e legendas.

Reduzir manualmente o brilho a zero em um modo com equivalência validada usa a mesma transação de desligamento. Salvar o nível positivo confirmado antes do gesto. O toggle passa a desligado após readback de zero e o controle desabilitado exibe a referência de restauração. Um zero recebido externamente se reconcilia com a mesma regra. Em um modo cujo zero ainda não foi caracterizado, mostrar o brilho lido e manter a disponibilidade do toggle segundo as capacidades desse modo. Nunca inferir que as regiões apagaram só pelo valor numérico.

### Direções condicionais

| Modo | `0xff` | `0x00` |
| --- | --- | --- |
| Corrida das Sombras (12) | ↑ Para cima | ↓ Para baixo |
| Vulto do Espectro (18) | Espalhar | Convergir |
| A Nuvem (2), Lâmina Veloz (3) e ramo lateral confirmado no configurador | ← Esquerda | → Direita |

Os rótulos descrevem os ícones do configurador oficial. A trajetória física permanece pendente. A UI usa o segmentado com propriedades de ícone, texto e seleção. Um valor bruto sem correspondência fica sem segmento ativo. [Mapeamento original](diagnosticos/redragon/MATRIZ_EFEITOS.md#rótulos-de-direção-no-configurador-oficial)

### Seletor de cor e iluminação por tecla

Na tela principal, a amostra e o HEX aparecem abaixo do rótulo **Cor das teclas**, alinhados à esquerda como os demais campos. O editor mostra a amostra do rascunho em separado da cor aplicada, que permanece no campo da tela principal. Usar HSV para editar e converter ao RGB de 8 bits por canal para aplicar. O plano varia saturação da esquerda para a direita e valor de baixo para cima. A barra cobre toda a matiz. Preservar a última matiz quando a cor for acromática. Arredondar cada canal ao inteiro mais próximo na conversão e normalizar a exibição para seis dígitos hexadecimais em caixa alta. Ao digitar, aceitar seis dígitos com ou sem `#`, sem distinção de caixa. Um valor incompleto ou inválido mantém a última amostra válida e bloqueia aplicar. Escape ou Cancelar descartam o rascunho. Esta versão usa HEX como entrada numérica única.

O seletor mantém o rascunho enquanto estiver aberto. Um **Aplicar cor** local confirma uma vez, sob a fila e o gate específicos de modo e campo. Sem alteração, fechar sem operação. A atualização contínua do ponteiro tem efeito visual local. A escrita, quando liberada, confirma tripla e flag por releitura. Em falha, mostrar o estado relido ou indisponível, mantendo a possibilidade de tentar de novo explicitamente. Preservar a tripla readback para diagnóstico quando o efeito ignorar cor. A amostra indica a cor configurada nas teclas compatíveis. As laterais ficam fora deste controle.

Em **Customizável (20)**, os testes leram os 378 bytes da paleta do slot 0 e confirmaram leitura, alteração e restauração da tripla do índice 0. O Esc exibiu magenta e ciano. Em Sólido, permaneceu na cor global durante o ensaio. O restante do mapa ABNT2 é candidato estático e a persistência da paleta em reconexão segue pendente. Preservar a seleção Customizável e a paleta existente ao abrir ou sair da tela, sem aplicar paleta padrão. Identificar o modo normalmente quando a leitura retornar ID 20. A indicação discreta **Editor indisponível** diz respeito à edição por tecla. Manter o destaque se o modo estiver ativo. Validação dos outros índices, escrita em bloco, editor, seleção múltipla e importação/exportação ficam para uma etapa futura. [Ensaio do Esc](diagnosticos/redragon/testes/RESULTADOS.md#cor-individual-do-esc-em-customizável--2-de-dezembro-de-2026)

## Transações, concorrência e persistência

O adaptador lê o bloco `03` para resolver o slot e lê os registros `05` com stride de 42 bytes. O renderer recebe identidade estável, geração de conexão, revisão de snapshot, valor confirmado, validação e presença. Comparar resposta com report, comprimento, eco do pedido, status e leitura posterior. Identificadores do renderer são opacos. O frontend nunca recebe um canal de escrita HID genérico.

Um escritor por unidade mantém no máximo uma transação em voo. Interações contínuas atualizam o rascunho local a cada gesto. Ao concluir, publicar a intenção final. Coalescer confirmações rápidas por 180 ms como ponto inicial de integração e substituir o pedido pendente pelo mais recente. Executar no máximo uma transação automática a cada 500 ms por unidade até medir custo e persistência. Vários campos só entram juntos se forem compatíveis e confirmados para o mesmo modo e slot. As janelas são propostas de produto e precisam de teste. Os movimentos intermediários nunca chegam ao teclado.

Para operações validadas, a referência reusa a sequência `01 → 06 → 02` e relê `05`. Quando necessário, o modo usa um único byte. Flags associadas aos IDs 1, 2, 3, 8 e 9 exigem validação específica para compor a escrita. A edição de cor fixa pode precisar de flag e tripla. Não enviar um bloco inteiro de configuração só para atualizar um campo. Manter os demais campos no plano e comparar o registro após a operação. Aguardar encerramento de cada transação antes de qualquer nova escrita.

A seleção de Sólido restaurada no teste foi o único ensaio Linux de persistência por ciclo USB neste fluxo. A alteração física de brilho teve retenção observada em teste independente. Persistência dos outros parâmetros escritos por Linux e momento da gravação seguem pendentes. Tratar o caminho como potencialmente persistente, favorecer paridade com a UI oficial e evitar duplicação automática. Não há um botão permanente de salvar. Fechar janela, iniciar sessão ou reconectar não reaplica iluminação. Preferências do Alloy, como filtros do catálogo, podem persistir no SQLite de forma independente.

## Fluxo obrigatório de mudança de efeito

1. Consultar efeito, slot e parâmetros atuais. Exibir dados como confirmados somente quando a leitura e a identidade forem válidas.
2. Ao selecionar no catálogo, criar uma intenção com ID escolhido, chave da unidade, geração, slot e revisão do snapshot. Mostrar a escolha enquanto a operação estiver em curso. Exibir um indicador local apenas se a pendência durar tempo suficiente para ser percebida.
3. Descobrir campos compatíveis e seus domínios. Validar se a seleção pode escrever. Excluir do plano o rascunho de parâmetros incompatíveis.
4. Reler contexto e preservar campos não afetados e slots inativos. Cancelar a intenção se o atalho físico, a porta, o slot ou outro cliente alterou a revisão relevante.
5. Executar a transação validada conforme o modo, com escritor exclusivo e limites de frequência. Se houver nova seleção durante a operação, manter só a mais recente na fila. Não interromper a transação em voo.
6. Consultar novamente o dispositivo e conferir estado no slot original. Encerrar o estado de pendência só após readback.
7. Confirmar se houve correspondência e publicar os campos reais. Quando faltar confirmação, indicar “Não foi possível confirmar o efeito” e manter a UI em estado desconhecido até releitura. Quando houver divergência conhecida, mostrar o modo retornado.
8. Recalcular a interface com o modo confirmado e descartar intenção obsoleta. Uma seleção posterior só começa após reconciliar seu snapshot. Se houve escrita externa ou desconexão, exigir nova intenção e evitar retry cego.

```text
seleção(id) → substituir intenção pendente
quando a fila estiver livre:
  estado = ler identidade, geração, slot e registro
  plano = validar capacidade(id, estado) + preservar campos não tocados
  se a geração ou revisão mudou: publicar estado e pedir nova ação
  aplicar a transação mínima
  confirmou = ler slot e comparar campos relevantes
  publicar confirmado, divergência ou resultado desconhecido
```

## Observação externa, erros e critérios de aceite

Consultar na entrada, no retorno do foco e ao receber mudança de presença. Para detectar atalhos físicos quando a visão está ativa, começar com leitura esparsa a cada 2 s, conforme custo medido, sem capturar teclas. Suspender enquanto houver transação. Na ausência, parar consultas e invalidar dados editáveis. Em reconexão, redescobrir identidade e estado antes de reativar controles. Distinguir ausência, acesso negado, resposta malformada, timeout, conflito de revisão e resposta divergente. Tratar falha depois de iniciar transação como possivelmente aplicada. Encerrar se a identidade continuar presente e a referência conhecida permitir. Reler na sequência e evitar restauração automática se um cliente externo já alterou o valor. Um único aviso local de pendência ou falha basta, com recuperação clara.

- Conferir identidade, variante física ABNT2, revisão USB rotulada e ausência de bateria. Validar herança, personalização visual, retorno ao padrão e persistência por unidade com combinações suportadas.
- Exibir 19 rótulos oficiais e nenhum ID 19. Testar ID desconhecido, todas as máscaras e a condição pendente de Lamina Veloz.
- Comparar Spectrum, Sólido, Corrida das Sombras, Vulto do Espectro, A Nuvem e Surmount. Verificar os três pares de direção, a ausência de seleção para valor desconhecido, os campos condicionais e a faixa 0–25 sem percentual.
- Testar o rascunho local, HEX completo e inválido, perda de foco, cancelamento e estado confirmado. Provar que nenhum arraste intermediário escreve.
- Em ensaio futuro autorizado, medir endpoints e degraus por modo, conferir sentido físico de direção e plano de cor/flag. Validar readback, divergência, fila, luta com atalhos físicos e reconexão. Amostrar persistência de cada parâmetro sem assumir igualdade com Sólido.
- Conferir abertura pelos cartões da Home, retorno à grade/lista, troca de tema, navegação contextual, leiaute em coluna única e acesso ao catálogo e ao seletor por teclado no aplicativo futuro.

A foto usada na Home e em Configurações é a vista superior oficial da variante brasileira. [Redragon VATA PRO ABNT2](https://www.redragon.com.br/vata-pro)

## Protótipo no Figma

- Abrir pela Home em lista clara (referência interna).
- Iluminação escura (referência interna) e Iluminação clara (referência interna).
- Configurações escuras (referência interna) e Configurações claras (referência interna).
- Componentes de iluminação e escalas discretas (referência interna).
- Teclado universal e amostras de tema e estado (referência interna).

O toggle do protótipo alterna a visibilidade das instâncias Ligada e Apagada nos dois temas. Os campos do efeito atual ficam no mesmo lugar ao alternar a iluminação. Spectrum exibe faixas estáticas multicoloridas. Ao escolher Surmount, o seletor de paletas existente permite comparar quatro amostras sólidas no mesmo teclado, começando por vermelho. Essa troca temporária do Figma tem finalidade exclusivamente visual. A escrita da paleta, a distribuição física e a animação seguem pendentes de validação. O catálogo destaca o efeito atual e indica quando o editor do Customizável está indisponível. O HSV demonstra escolhas no plano e na matiz com amostra e HEX sincronizados e ações de cancelar ou aplicar. Digitação de HEX, animação, aplicação física e readback seguem as regras de implementação acima.

A validação anterior da estrutura cobriu 1440 × 900 e 800 × 600, com grade empilhada em largura menor e rolagem vertical. Nesta revisão, foram inspecionadas as telas principais de 1440 × 900 em ambos os temas. No modo de apresentação, foram verificados os quatro segmentos de Surmount, o desligamento e a restauração da última cor ao religar, e o retorno à composição multicolorida ao selecionar Spectrum. O teste responsivo do renderer definitivo fica para a implementação. As evidências físicas continuam registradas separadamente nos ensaios de bancada.
