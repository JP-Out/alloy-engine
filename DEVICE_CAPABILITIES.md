# Alloy Engine — Capacidades dos periféricos

**Investigação em 1 de dezembro de 2026 · Arch Linux / Hyprland · kernel 6.18.65-2-lts**

## Resultado para o MVP

| Dispositivo | Identificação | O que já tem evidência para prototipar | O que ainda condiciona a implementação |
| --- | --- | --- | --- |
| Logitech G PRO X SUPERLIGHT 2 DEX | USB direto `046d:c0a0`, WPID `40b8`, Model ID `40b8c0a00000`. Confirmados por cabo em D03. | Bateria, DPI e taxa de relatórios, com a disponibilidade determinada pelo dispositivo e pelo transporte. | Escrita reversível em host pelo cabo e rádio. Em onboard, leitura. Ver [gates e medições](LOGITECH_DEX.md). |
| Redragon VATA PRO | Etiqueta `K580RGB-PRO`. USB `0c45:5004`, fabricante USB `SONiX`, produto `USB DEVICE`, `bcdDevice 1.05`. | Leitura e escrita reversível de seleção, brilho, velocidade, direção e cor global nos 19 efeitos, onde cada um tem o controle. Cor de cada uma das 106 teclas confirmada em Customizável e mantida após reconexão. Seleção de Sólido persistiu após reconexão. | Faltam resposta visual dos níveis intermediários por modo, persistência de campos individuais e controle independente das laterais. |
| ASTRO A50 Wireless Gen 4 · PC/Xbox | Base `A00087`, P/N `881-000381`, USB `9886:002c`. Firmware da base `40372.43`, do fone `39964.43`. | Bateria e estado, EQ de cinco bandas, ganho de microfone e volume Game/Chat do sistema. O volume de alertas ativo foi alterado e restaurado em bancada. | Validar separadamente a escrita dos demais controles HID e a persistência após aplicar um preset. Reservar a gravação em memória para um teste próprio. |

A documentação do projeto foi consultada pelo MCP do Notion. O plano prevê UI em React/TypeScript, shell Tauri 2, núcleo Rust, persistência SQLite e adaptadores atrás do gerenciador de dispositivos, com Arch Linux e Hyprland como primeiro alvo. As ferramentas citadas ali são candidatas, sujeitas à compatibilidade por modelo. Para o MVP atual, a decisão posterior de remover perfis globais, sidebar e ações rápidas da Home continua valendo. Slots de EQ do Astro e memória do mouse são capacidades dos respectivos dispositivos. Na busca local, não encontrei repositório, estrutura de aplicação ou os arquivos de arquitetura citados no Notion. Havia um ZIP exportado do dashboard com dois PNGs. Esta pasta contém a documentação e os diagnósticos isolados. A revisão documental posterior acrescenta contratos propostos em [ARCHITECTURE.md](ARCHITECTURE.md), sem afirmar que exista aplicação implementada. Notion (referência interna)

**Como ler as matrizes.** Viabilidade indica o grau de suporte no caminho técnico descrito. Validação indica a origem da evidência, independentemente da viabilidade. **Bancada** significa observado nesta unidade. **Relato do modelo** significa teste público no modelo indicado. **Fabricante/código** identifica fonte documental. **Pendente** marca o que falta confirmar localmente. Quando leitura e escrita divergem, cada coluna indica a diferença. Prioridades: **P0** primeira tela ou integração, **P1** incremento após validação, **P2** investigação posterior, **Fora** do desenho inicial.

## 1. Logitech G PRO X SUPERLIGHT 2 DEX

### Identificação, protocolos e integrações

- O DEX por cabo é `046d:c0a0`. Pelo receptor, distinguir **o receptor listado no barramento** do **mouse pareado**. Há relatórios do DEX com `046d:c54d` no Solaar e no PeriHub e com `046d:c547` no logi-cli. O receptor compartilhado não identifica o modelo. Validar WPID `40b8` e Model ID `40b8c0a00000`. O SUPERLIGHT 2 comum usa `c09b`/`40a9` e serve apenas como comparação. A base da comunicação são coleções USB HID de entrada e coleções proprietárias HID++ para configuração. Um relato do receptor `c54d` mostra interface 2, página `ff00`, usos 1 e 2. O DEX anuncia HID++ 4.2 usando a família de comandos HID++ 2.0, com índices de recursos descobertos dinamicamente. [M1] [M3] [M4] [M5] [M6]
- Evidência específica de firmware: relatório Solaar com **MPM 37.01.B0005**, bootloader **BL2 38.01.B0005** e receptor principal **07.02.B0011**. PeriHub leu feature table e perfis com **MPM 37.03.0007**, **BL2 38.01.0005**, em Windows pelo `c54d`. Essas versões são de unidades públicas. A unidade local apresentou MPM 37.03.0007, BL2 38.03.0007 e receptor 07.02.B0011. [M3] [M4]
- **Solaar** é a referência Linux mais direta para a sondagem, telemetria e ajustes ao vivo. O ajuste `dpi_extended` manda X, Y e LOD juntos. No DEX, o mantenedor confirmou que valores inválidos de LOD podiam impedir toda a escrita. A correção do PR #2840 teve retorno positivo no modelo exato. Conferir versão e código atuais antes de utilizar o CLI. Um relato independente de macOS conseguiu ler o DEX, mas viu erro no setter ao vivo e usou o setor de perfil como alternativa. Isso delimita a garantia por firmware/modo. Evitar fallback automático para flash. [M2] [M6] [M7] [M9]
- **libratbag/Piper** não é a base do MVP para este modelo. No Arch com ratbagd 0.18, a detecção do cabo falhou sem entrada correspondente. Adicionar a entrada permitiu enumerar recursos, porém o driver rejeitou o layout onboard `0x07`. Os PRs #1676 e #1806 tratam a família, ainda estavam abertos na consulta e não estabelecem distribuição estável com DEX suportado. PeriHub tem leitura do DEX e setor decodificado, mas isso não valida gravar o perfil no alvo. [M4] [M5] [M8]
- Para a integração Linux, o processo do usuário precisa de permissão no `hidraw` pertinente, de preferência por regras de dispositivo e ACL do assento. O kernel mantém a entrada normal. Um backend Rust pode usar hidapi/udev sem depender de ratbagd. O Solaar serve à bancada e pode reativar configurações do seu próprio cache em eventos. Se estiver em uso, evitar um segundo escritor concorrente. Leitura sob demanda e configurações residentes no hardware dispensam um serviço próprio. Reaplicação no host e alertas com a janela fechada precisam de processo na sessão do usuário. [M9] [L1]

### Matriz

As fontes externas contextualizam a [matriz local do DEX](LOGITECH_DEX.md), que registra os gates e os domínios por modo e transporte.

| Funcionalidade | Leitura | Escrita | Viabilidade | Validação | Implementação | Persistência | Limitações | Fontes | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Identidade, conexão, firmware e presença | Sim | — | **Suportada** | Unidade confirmada por cabo e rádio. Vínculo legível mesmo com mouse desligado. | udev/sysfs por USB, HID++ `0001`, `0003`, `0005`, `1d4b`, slots do receptor | Sessão | Receptor presente pode ter mouse desligado. ID do receptor não é identidade do mouse. | [M1] [M3] [M4] | P0 |
| Bateria, estado de carga | Sim | — | **Suportada** | 18% e 51% em carga no cabo, 50% e 51% em descarga pelo rádio. | HID++ `1004` v5, Solaar. Consultar eventos efetivamente disponíveis. | Telemetria | Fora de alcance ou dormindo, distinguir dado antigo de medida atual. | [M3] [M4] | P0 |
| DPI X/Y, vincular e ajustar | Sim, inclusive faixa | Sim, condicionado | **Parcialmente suportada** | 957 valores por eixo de 100 a 44.000 DPI. Em host, 800 → 805 → 800 em X e Y separadamente nos dois transportes. Erro 05 em onboard. | HID++ `2202`, Solaar `dpi_extended`. Manter LOD válido no mesmo payload. | Em host, X voltou de 805 a 800 após inatividade e movimento (D33). X também voltou a 800 após desligar e religar (D35) e trocar para cabo (D37) | Passo variável. Vincular eixos é uma intenção do host. Deslocamento físico pendente. | [M1] [M2] [M4] [M6] [M7] | P0 |
| Polling rate / taxa de relatórios | Sim, valor e opções reportadas | Sim, condicionado | **Parcialmente suportada** | Em host, 1000 → 500 → 1000 Hz no cabo e 8000 → 4000 → 8000 Hz no rádio. Erro 02 em onboard. | HID++ `8061`, Solaar `report_rate_extended`, validar eventos no nível USB e do kernel | Ativo ou perfil, verificar separadamente | Ficha técnica indica até 4 kHz sem fio e 1 kHz cabeado. Página comercial anuncia até 8 kHz LIGHTSPEED. Confirmação depende do par receptor/firmware, modo e medição. | [M1] [M3] [M4] [M10] | P0 |
| LOD / altura de rastreio | Sim | Sim, com restrições | **Parcialmente suportada** | Em host, 2 → 1 → 2 com X/Y preservados. Código 0 e altura física pendentes. | `2202` com DPI, opções reportadas | A validar | Não usar inteiros genéricos como rótulos nem transpor tabela de outro Logitech. | [M2] [M4] [M7] | P1 |
| Ler slots onboard e níveis de DPI | Sim, D04 e D10 | — | **Suportada** | Cinco perfis locais do formato 7, apenas o primeiro habilitado. | HID++ `8100`, decodificação do formato `0x07` | Hardware | A leitura de uma unidade não determina todos os setores ou revisões. Preservar campos desconhecidos. | [M4] [M5] [M8] | P2 |
| Selecionar slot, modo host/onboard e salvar perfil | Parcial, modo e slots são consultáveis | Seleção e escrita dependentes | **Parcialmente suportada** | Hardware com memória confirmado. Solaar implementa alternância. logi-cli relata escrita no DEX em macOS. Persistência local pendente. | `8100`. Usar implementação comprovada e leitura de volta antes de oferecer | Hardware quando salvo e ativo no modo correto | Formato 7 não funciona no ratbagd estudado. Evitar troca de modo implícita e gravação de setores pelo MVP. | [M1] [M4] [M5] [M6] [M9] | P2 |
| Botões, macros e perfis por app | Mapa onboard em parte. Eventos comuns pelo sistema | Mapeamento nativo depende de perfil. Regras do host são possíveis | **Potencialmente suportada** para remapeamento nativo e macros | Fabricante anuncia botões programáveis. logi-cli relata caminho via setor e modo. Feature table DEX não apresenta `1b04`. | Onboard `8100` ou atalho do compositor para eventos disponíveis | Hardware via perfil ou software | Desvio global de botões, macros e enumeração de apps em Wayland exigem investigação separada. Não liberar escrita de macros baseada no formato de outro modelo. | [M1] [M4] [M6] | P2 |
| Aceleração/velocidade do ponteiro no host | Via compositor | Via compositor | **Emulada** | Implementação do Hyprland documentada. DEX não testado na máquina. | Configuração de input por dispositivo do Hyprland | Software | Muda interpretação dos eventos. DPI do sensor tem controle próprio. | [H1] [M4] | P2 |
| LED físico de energia/carga e aviso nativo | O LED existe. Padrão configurável não verificado | Não verificada | **Não verificada** para controle do padrão | Guia confirma LED físico. Duas enumerações do DEX não anunciam controle de iluminação. | Tabelas D03/D10 sem controle reconhecido. Inspeção física pendente | Firmware, comportamento padrão não caracterizado aqui | Presença de LED não demonstra comando para cor, brilho, piscar ou limiar de bateria. | [M3] [M4] [M11] | P2 |
| RGB decorativo programável | Sem interface pública encontrada | Não, nas interfaces enumeradas | **Não suportada** no caminho HID++ público documentado | DEX sem `1300`, `8070` ou `8071` nos relatos. PeriHub relata nenhum LED configurável. | — | — | A conclusão cobre as interfaces e firmwares observados. Recursos privados não foram investigados como caminho de produto. | [M3] [M4] | Fora |
| Bluetooth e pareamento LIGHTSPEED | USB/radio via receptor. Bluetooth não consta no modelo | Pareamento compatível, a validar | **Parcialmente suportada** para pareamento LIGHTSPEED | Ficha do DEX especifica LIGHTSPEED 2 e possibilidade de receptor 2:1 compatível. | Solaar e utilitários do fabricante, em ensaio isolado | Receptor/dispositivo | Não inferir compatibilidade por aparência do dongle. Pareamento pode derrubar o enlace e alterar modo. | [M1] [M6] [M9] | P2 |
| Diagnóstico de atividade, temporizadores e modos extras | Identificadores de features e campos em perfis | Não verificada | **Potencialmente suportada** | DEX expõe `2250`, `2251`, `8090`, `80e0` e campos lidos de temporização. | Sondagem HID++ somente em funções semânticas verificadas | A validar | Presença de uma feature ou de um campo não comprova a interpretação, acesso nem efeito. Contadores não são necessários ao MVP. | [M3] [M4] | P2 |
| Atualização de firmware pelo Alloy | Versão, sim | Fora do escopo | **Não verificada** para escrita Linux | Identificação por HID++ e atualização pelo produto oficial têm caminhos distintos. | Leitura HID++ `0003` | Hardware | Dispositivo, bootloader e receiver têm versões distintas. Nenhum teste de atualização nesta investigação. | [M1] [M3] | Fora |

### Retomada do DEX · bancada

[Resultados locais](LOGITECH_DEX.md) em 18/12/2026. Cabo c0a0 e receptor c54d presentes juntos em D01. Cabo isolado em D02. A matriz reúne fontes externas e observações desta unidade. D03–D04 confirmaram identidade, carga, faixas, taxas e cinco perfis. No cabo em onboard, D05–D08 retornaram erro 05 para DPI/LOD e 02 para taxa. Valores intactos. O rádio repetiu as rejeições em onboard. Em host temporário pelo cabo e LIGHTSPEED, X/Y, LOD e taxa aceitaram um passo, com releitura e restauração. Modo e perfil originais confirmados ao final. Movimento no evdev em onboard com médias de 993 quadros/s no cabo e 4.707 no rádio. O passo de X em host deixou de estar ativo após repouso prolongado, ciclo de energia e troca do rádio para o cabo. Em D40 sobreviveu a 133,85 s e já não estava ativo após 342,07 s em outra amostra. O limiar exato permanece desconhecido. A investigação autorizada em AGENTS.md mantém a suspensão de UI e produto.

### Plano de bancada

1. Registrar P/N da unidade, `bcdDevice`, USB direto, receiver, interfaces, WPID, Model ID e firmwares da aplicação, do bootloader e do receptor. Em cabo de dados, retirar o receptor da bancada para evitar dupla enumeração. Em LIGHTSPEED, testar receptor sozinho, depois mouse ativo, desligado e religado.
2. Sondar features por transporte, com um único gerenciador e sem reaplicação de configurações salvas. Ler `1004`, `2202`, `8061`, `8100` e a lista de taxas. Registrar disponibilidade por transporte. Em seguida, medir o estado de carga por cabo, suspensão e desconexão.
3. Salvar os valores originais de X, Y, LOD, taxa, modo e slot. Testar um passo válido de DPI, ler imediatamente, usar o cursor e restaurar. Testar LOD independentemente, mantendo X/Y válidos. Registrar códigos de erro e comportamento em host/onboard. Não usar escrita de setor para mascarar falha de ajuste ao vivo.
4. Testar inicialmente 500 Hz e 1 kHz, depois apenas as opções anunciadas por cada transporte. Verificar readback após mudar, enumerar o endpoint e amostrar relatórios durante movimento sustentado no USB ou no kernel sem depender do FPS ou de um medidor do compositor. Registrar distribuição de intervalos, perdas e carga de CPU. Comparar com o relato de 8 kHz que confirma o retorno do comando, não a taxa real do agente local.
5. Repetir leituras após dormir/acordar, desligar/ligar e trocar de transporte. Identificar se a configuração era volátil, do slot em memória ou reaplicada por um programa. Para futuro teste de gravação, exigir perfil/slot isolado, backup completo validado e restauração prevista, autorização separada e ferramenta com suporte ao modelo e firmware.
6. Caracterizar o LED visualmente em carga e bateria baixa. Inspecionar a tabela de features para comprovar eventual controle suportado antes de habilitar qualquer automação física. Testar o aviso do Alloy primeiro com dados simulados e depois com o limiar cruzado na unidade real.

## 2. Redragon VATA PRO K580RGB-PRO

A [investigação de prévia RGB](RGB_EFFECT_PREVIEW.md) usa estas capacidades para definir quais elementos visuais vêm da configuração lida e quais exigem simulação e calibração.

### Identificação, protocolos e integrações

A **etiqueta física** identifica o VATA PRO `K580RGB-PRO`. A ficha Redragon Brasil associa esse part number à edição USB óptica V-Óptical, com referência ABNT2, RGB e teclas programáveis. O USB desta unidade informa `SONiX` / `USB DEVICE`, `0c45:5004`, `bcdDevice 0105`, USB full-speed a 12 Mbit/s. “Redragon Mitra RGB Keyboard” é a associação do banco `usb.ids` para o ID compartilhado. Nem o Mitra/K551, nem o K556 `1.07`, nem o K580 `320f:5000` são evidência de escrita nesta unidade. Também há manuais de variantes comercializadas como VATA PRO com rádio. O hardware validado aqui é a unidade USB da etiqueta. [K1] [K2] [K3] [K4] [K5]

- Interface USB **00**: teclado boot HID, uso padrão e saída de indicadores, com `usbhid`. Interface **01**: declara protocolo boot Mouse, mas o descritor efetivo inclui teclado, system e consumer control e coleção de fabricante **`ff1c:0092`**. A coleção de configuração usa relatório **`04`**, **64 bytes incluindo ID**, e IN interrupt `0x82`. O descritor não anuncia OUT interrupt na 01. O kernel envia relatórios de saída pela transferência de controle `SET_REPORT` nessa situação. O PoC leu o cabeçalho de iluminação por `hidraw`, sem capturar eventos de digitação nem desanexar interfaces. [K3] [L1] [L2]
- O OpenRGB associa o ID e a página de uso ao controlador EVision. Essa detecção é genérica. Projetos compatíveis com outras revisões relatam mapas de efeitos diferentes e gravação imediata dos modos em flash. O PeriHub documenta uma leitura conservadora e mantém `0c45:5004` em leitura no caminho revisado. `rgb_keyboard` também documenta RGB, perfil, brilho e remapeamento por família. Seu caminho de leitura clássico depende de IN/OUT interrupt e pode desanexar `usbhid`, portanto não é um teste seguro para assumir compatibilidade com a interface observada. OpenRGB SDK seria uma alternativa de integração via serviço opt-in, depois de validar exatamente a variante e restringir a sondagem ao dispositivo. [K2] [K3] [K4] [K5] [K6] [K7]
- Permissão: a interface 01 compartilha a coleção de teclado com a de fabricante. Quem abre o `hidraw` recebe a digitação, e não existe abertura exclusiva. Uma ACL geral ou `uaccess` no nó permitiria a qualquer programa do usuário ler as teclas e não é aceita como política. O modelo de ameaças, as alternativas e a proposta de auxiliar restrito estão em [REDRAGON_VATA_PRO.md](REDRAGON_VATA_PRO.md#acesso-à-interface-01-e-isolamento). Sem serviço para efeitos nativos persistentes. Efeitos ao vivo exigiriam processo ativo quando comprovados. [K3] [L1]

### Investigação complementar de escrita

O pacote da Redragon Brasil foi extraído e inspecionado estaticamente. O configurador reconhece `0c45:5004` e `ff1c:0092` e usa `WriteFile` e `ReadFile` na coleção de 64 bytes. A bancada Linux confirmou `03` para informações e slot ativo e `05` para três registros de 42 bytes nos offsets `0x00`, `0x2a` e `0x54`. A sequência oficial `01 → 06 → 02` confirmou escrita e restauração do brilho no offset `42 × slot + 1`. As provas `5 → 4 → 5` no efeito 16 e `5 → 0 → 5` no efeito 4 preservaram o slot 0 e os demais bytes consultados. O usuário confirmou que a iluminação apagou e voltou no segundo ensaio. [K10] [K11] [K12]

O configurador oferece valores discretos de 0 a 25 para brilho e velocidade. A unidade foi lida com brilho bruto 0, 1, 4 e 5 em ações físicas. A escala efetiva por efeito segue pendente. O app também contém rotinas separadas para efeito, direção, RGB, cor por tecla, seleção de slot, remapeamento e macros. A análise de cada caminho e o procedimento para captura USB estão na documentação da investigação. [K10] [K11]

### Matriz

| Funcionalidade | Leitura | Escrita | Viabilidade | Validação | Implementação | Persistência | Limitações | Fontes | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Identificação, teclado e controles de mídia | Identidade e capacidades HID, sim | — | **Suportada** | Etiqueta e descritores em bancada. Media usage visível, botões não exercitados individualmente. | udev + `usbhid` e eventos do compositor | Sessão | Agrupar duas interfaces como um aparelho. Nome USB e PID genérico não resolvem o part number. | [K1] [K2] [L1] | P0 |
| Indicadores Caps Lock, Num Lock e Scroll Lock | Sim, estado de saída do kernel | Saída HID padrão exposta pelo kernel. Sondagem passiva | **Suportada** para leitura do estado no host | Bancada: os três indicadores binários estão na interface 00. Usuário observou Caps Lock piscar com Shift. | `/sys/class/leds/input*::*lock` e `usbhid` | Sessão | A leitura representa a saída do kernel. A causa da piscada física permanece em investigação. | [K12] | Diagnóstico |
| Estado de iluminação e brilho | Sim, três registros completos e slot ativo | Escrita e restauração confirmadas por leitura Linux | **Suportada** nos 19 efeitos, slot 0 | Bancada: `5 → 4 → 5` e `5 → 0 → 5`. Só o byte de brilho mudou nos 126 bytes lidos. O usuário viu apagado, fraco e forte (0, 1 e 5) nos 19 efeitos. | EVision `05` para leitura e `01 → 06 → 02` para escrita. Um byte em `42 × slot + 1` | Brilho 0 ajustado pelo controle físico persistiu após reconexão. Persistência da escrita Linux pendente | App usa 0–25. Escala efetiva dos níveis intermediários e faixa por modo pendentes. | [K10] [K11] [K12] | P0 leitura, P1 escrita |
| Seleção de efeitos | ID em `+0`, nomes de 19 modos no pacote oficial | Linux confirmou os 19 IDs com restauração | **Suportada** | HID: Spectrum → Sólido, Corrida das Sombras ou Customizável, com retorno a Spectrum. Usuário viu teclas e laterais em cor fixa no Sólido. | EVision `01 → 06 → 02`, campo `+0`. Alguns outros modos também escrevem `+4`. | Sólido (6) após Spectrum (4) persistiu em um ciclo USB | Paleta do Surmount e edição por tecla do Customizável pendentes. | [K10] [K12] [K13] | P0 leitura, P1 escrita |
| Velocidade, direção e cor | Valores atuais em `+2`, `+3` e `+5..+7` | Velocidade 0/5, direção `ff/00` e vermelho/azul em cada efeito que tem o controle | **Suportada** para escritas ensaiadas | Bancada: leitura e restauração dos três parâmetros. Alteração de cor confirmada visualmente nas teclas. Velocidade e direção vistas em 24/12/2026. | EVision `06`. A cor fixa do configurador inclui flag 0 em `+4`. | Persistência após reconexão pendente para esses campos | Domínios do app e valores testados estão na matriz. A cor fixa das laterais permaneceu igual ao alterar a tripla em Sólido. | [K10] [K12] [K13] | P1 |
| Cor por tecla | `10` leu os 378 bytes da paleta do slot 0 | `11` alterou e restaurou a tripla RGB do índice 0 e, em bloco, a paleta das 106 teclas | **Suportada** em Customizável (20) | HID e visual: Esc magenta e ciano. Em Sólido, o Esc seguiu a cor global com a tripla personalizada alterada. | EVision `10` e `01 → 11 → 02` | Confirmada após reconexão em 26/12/2026 | Mapa de 106 teclas e escrita em bloco conferidos no teclado (REF-082, [TESTING.md](TESTING.md#ref-082--cor-por-tecla-no-customizável)). O índice 116 é a Fn. Permanência ao trocar de efeito não conferida à parte. | [K10] [K11] [K12] [K13] | P2 |
| Iluminação lateral e botões extras | Estado de zona não verificado | Controle independente não identificado | **Não verificada** para controle independente | As laterais acompanharam a seleção de Sólido e mantiveram a cor quando mudou o RGB global das teclas. O usuário relatou retorno do RGB lateral e G1–G5 e REC apagados na mesma sessão. | Seleção de efeito por EVision `06` para o comportamento global observado | Não verificada para ajuste de zona | Comandos e índices específicos para laterais e botões extras pendentes. | [K3] [K10] [K11] [K12] [K13] | P2 |
| Iluminação ao vivo / reativa ao áudio | Não verificada | Não verificada | **Potencialmente suportada** | Efeito ao vivo em outros EVision, não validado no alvo. | Se houver canal volátil, SDK OpenRGB local ou adaptador próprio | Sessão, com processo ativo | Verificar separação entre RAM e flash. Evitar gravar cor persistente a cada frame. Não prometer animador de áudio. | [K3] [K6] | P2 |
| Teclas extras, remapeamento e macros nativos | Rotinas `0f` e `09` identificadas | Rotinas `08` e `0a` identificadas | **Potencialmente suportada** | Estática: mapa de entradas de três bytes e fluxo de ler/aplicar macros. Sem teste físico desses comandos. | Adaptador com mapa validado, backup e restauração | Não verificada nesta unidade | Sem formato completo de macros nem vínculo seguro dos índices físicos. Fn pode ficar no firmware. | [K1] [K10] [K11] | P2 |
| Atalhos do host para teclas reconhecidas | Eventos padrão e estado no compositor | Sim, do host | **Emulada** | Descritor local tem consumer/system. Validação de tecla por tecla pendente. | Bindings do Hyprland e serviço do usuário quando necessário | Software | Não equivale a gravar macros no teclado. Não prometer captura de atalhos de outros aplicativos em Wayland. | [H1] [L2] | P2 |
| Intervalo USB e ajuste de polling | Descritor da interface 01 reporta `bInterval 1` ms | Campo candidato em `42 × slot + 0x0f` | **Não verificada** para efeito na taxa | Intervalo USB lido. Campo de configuração localizado estaticamente. | Descritor USB e medição de tráfego | Não verificada | `bInterval` é intervalo de serviço do endpoint. A frequência efetiva do teclado pode divergir. | [K3] [K11] [L2] | Fora |
| Bateria e rádio | A unidade testada só expôs USB | — | **Não verificada** para qualquer variante sem fio sob nome similar | Ficha brasileira do SKU e bancada confirmam USB nesta unidade. | Identidade e transporte USB em produção | — | Não oferecer telemetria de bateria do teclado. Manuais de outras versões comerciais não determinam sensores desta unidade. | [K1] | Fora |
| Selecionar slot físico de iluminação | Sim, `03` byte 10 | `04` no app, reenvia 44 bytes | **Potencialmente suportada** | Slot ativo e cabeçalhos lidos fisicamente. Setter identificado estaticamente. | EVision `03/04` | Não verificada para escrita | Exige validar o bloco completo e o efeito da troca. Slot físico é independente dos perfis globais do Alloy. | [K10] [K11] | P2 |
| Gravar flash, perfis de RGB ou firmware | Cabeçalho de uso lido, backup completo pendente | Proibido neste ensaio | **Não verificada** para gravação segura pelo Alloy | Efeitos nativos persistem. Escrita em flash por família não confirma mapa e firmware locais. | Somente depois de corroborar protocolo da revisão, backup e restauração | Hardware quando suportado | Sem EEPROM arbitrária, atualizador, firmware alternativo ou restaurar padrão de fábrica. | [K3] [K4] [K5] | Fora |

## 3. ASTRO A50 Wireless Gen 4 · PC/Xbox

### Identificação, protocolos e integrações

- A etiqueta informa estação **`A00087`**, P/N **`881-000381`**, FCC **`JNZA00087`**. O usuário confirmou a chave **PC / Xbox**. O identificador regulatório também reúne manual de PS4, por isso a etiqueta sozinha não distingue a plataforma. A Logitech documenta o par A00085/A00087 para a edição Xbox Gen 4. A identificação A00085 para o fone vem do conjunto documentado, pois a foto identifica apenas a base. Em modo PC, a base se apresenta como **`Astro Gaming Astro A50`**, **`9886:002c`**, `bcdDevice 0.00`, USB 12 Mbit/s. Por HID, a base reportou firmware **`40372.43`**, o fone **`39964.43`**. O GET separado para ID interno do fone `0x83` expirou mesmo com outras operações funcionando. O identificador da unidade de fone não foi inferido do USB da base. [A1] [A2] [A3] [A5]
- Interfaces USB **00–05** pertencem ao USB Audio Class 1.0 e estão associadas a `snd-usb-audio`. A interface **06** está associada a `usbhid`. Sua coleção proprietária é `ff32:0074`, relatório **02**, 63 bytes de payload e 64 com ID, com interrupt IN/OUT. A interface de controle e o áudio ALSA/PipeWire podem funcionar em paralelo sem desanexar driver. A presença USB é da base. A conexão de rádio do fone é um segundo estado. [A2] [A3] [A4] [L1]
- `eh-fifty` é a referência do protocolo e usa PyUSB/libusb. `astro-a50-linux` usa WebHID para a UI e uma sonda `hidraw` para Waybar. Documenta transações, valores ativos e gravados, mudanças ao vivo e sincronização explícita. A sonda Rust pode seguir esse transporte e modelo de estado com dependências do projeto. Em bancada, a prova Python usou a biblioteca padrão, `hidraw` e nenhum pacote novo. `pactl` leu o servidor PipeWire-Pulse local. Para o produto, usar o grafo/sessão do PipeWire/WirePlumber ou um adaptador CLI isolado na prova de integração. [A3] [A4] [A6] [A7]
- Os três endpoints de áudio em modo PC foram confirmados na máquina, com perfil `output:stereo-game+output:stereo-chat+input:mono-chat`. Formatos negociados: Game e Chat estéreo a 48 kHz, fonte de voz mono a 16 kHz. Os monitores de saída não representam microfones adicionais. Alterações de rota/perfil podem recriar os IDs numéricos. Resolver propriedades e o nome do endpoint a cada descoberta. Filtro EasyEffects, se utilizado, atua no host e exige PipeWire e pipeline ativo. [A6] [A7] [A8]
- As ACLs atuais do `hidraw` não dão acesso ao usuário. O projeto de referência publica regra `uaccess` para o A50. Em produção, restringir à interface de controle no assento local, sem elevar o frontend. Um único cliente deve possuir a fila HID. A50 Control e seu coletor Waybar têm mitigação local de concorrência, mas isso não coordena outros clientes. Em repouso, áudio só depende dos serviços de sessão existentes. Bateria ou alertas com o Alloy fechado podem usar serviço de usuário opt-in. [A3] [A4] [L1]

### Matriz

| Funcionalidade | Leitura | Escrita | Viabilidade | Validação | Implementação | Persistência | Limitações | Fontes | Prioridade |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Identidade USB, plataforma e firmware | Sim | — | **Suportada** | Bancada: USB, etiqueta, chave, firmware base/fone. GET de ID interno do fone com timeout. | udev/sysfs, `03`/`55` base, `DA`/`D6` fone | Sessão para presença. Hardware para firmware | `bcdDevice` não fornece o firmware do fone. Usar modelo + plataforma + FW, não só A50. | [A1] [A2] [A3] [A5] | P0 |
| Bateria, carregamento, ligado e acoplado | Sim | — | **Suportada** | Bancada: 99%, sem carga indicada, on/off. Estado docked=true não exercitado. | HID `7c`, `54` | Telemetria | Base retornou 99% com o fone desligado e fora da base. Mostrar como último valor ou indisponível nessa condição. | [A3] [A4] | P0 |
| Volume, mute e roteamento de Game/Chat no Linux | Sim | Sim pelo sistema | **Suportada** | Bancada: topologia, níveis e mute lidos. Escrita local abortada antes de mudar o volume, primeiro por reenumeração e depois por stream ativo. API de escrita documentada. | PipeWire, WirePlumber, `pactl` ou `wpctl` | Software, por rota/perfil e política de restauração | Ganho ou mute do nó é um controle do sistema. Não representa posição da roda física do A50. Em caso de reconexão, resolver a rota novamente. | [A6] [A7] | P0 |
| EQ do fone, slot ativo, nome e cinco bandas | Sim, inclusive valores ativos e salvos | Sim em implementação comunitária do Gen 4 | **Suportada** para leitura. **Parcialmente suportada** para entrega de escrita | Bancada: leitura dos dois bancos nos três slots. Ativação e alterações independentes de ganho, frequência e Q12 de uma banda confirmadas com reversão na sonda restrita. | HID `6c`/`67`, `6e`/`6d`, `69`/`63`, `70`/`6f` | Ativo em sessão. Sincronização para memória suportada documentalmente | Três slots. Referência usa ganhos inteiros entre −7 e +7 dB, frequência de 80 a 15.000 Hz, Q12 nas bandas centrais e 0 nas shelves. Validar faixas e reverter por leitura. | [A3] [A4] | P0 |
| Salvar conjunto de configurações | Leitura ativa/salva em vários campos | Comando explícito na referência | **Parcialmente suportada** | Bancada: Gate 6B.2 gravou e restaurou uma banda com dois ciclos de energia na base `40372.43` e no fone `39964.43`. A bancada da REF-013/017 (18/12/2026) gravou o slot em uso e mediu que o comando também persiste os pares nativos pendentes; o ensaio de 22/12/2026 mostrou que também persiste a edição pendente de outro slot. O aplicativo libera um envio por pedido só nessa combinação, com opt-in próprio e checagem dos seis bancos e dez pares nativos, e pede aceite quando há outros pendentes. Campos sem leitura seguem fora da cobertura. | HID `SAVE_VALUES 61` e verificação de campos | Hardware | O comando salva o conjunto ativo, pode comprometer mudanças vindas de outro cliente e levar segundos. Não disparar a cada slider: os ajustes do headset são gravados uma vez, 5 segundos depois da última mudança, e só sem slot pendente (REF-058). | [A3] [A4] | P1 |
| Ganho do microfone do fone | Sim, ativo/salvo | Sim em referência | **Suportada** para leitura. **Parcialmente suportada** localmente para escrita | Bancada: `77/77`. Escrita pendente. | HID slider 4 `68/62`. O ganho do node PipeWire é outro caminho | Ativo e memória com sincronização | Evitar mostrar ganho HID e ganho PipeWire com a mesma função. Aplicar limites e confirmação separados. | [A3] [A4] [A6] | P0 |
| Mute do microfone | Sim no nó do sistema | Sim no nó do sistema | **Suportada** para mute de software | Bancada: fonte e estado lidos. Guia confirma mute físico por elevar o braço. Telemetria do mute físico pendente. | PipeWire/WirePlumber. Chave mecânica do fone é separada | Software para mute do sistema | O controle físico pode silenciar sem alterar o boolean do PipeWire. UX precisa distinguir. | [A2] [A6] | P0 |
| Sidetone, noise gate e EQ do microfone | Sim, ativo/salvo | Sim em referência | **Parcialmente suportada** | Sidetone e Noise Gate têm escrita volátil confirmada por releitura e liberada por opt-in. Noise Gate foi ensaiado em Casa e Torneio. EQ do microfone tem amostra `2/2` e escrita pendente. | HID sliders, `6a/64`, `7b/71` | Ativo e hardware após sincronizar | Gate e EQ de microfone são presets do dispositivo. Sidetone não deve virar loopback de software por padrão. | [A3] [A4] | P1 |
| Balanço Game/Chat atual e inicial | Sim, corrente e inicial/salvo | Inicial em referência. Corrente ajustável fisicamente, escrita HID ao vivo incerta | **Parcialmente suportada** | Bancada: atual `126`, inicial `126/126`. Faixa documentada 0–255. | `72`, `77/73`. Mistura PipeWire é alternativa do host | Hardware para padrão salvo. Corrente em sessão | Não usar o setter de balanço inicial como controle live. A leitura do corrente na barra (REF-088) está pronta e desligada até o ensaio no aparelho. Para emulação, só quando os dois sinks existirem e com rótulo próprio. | [A3] [A4] [A6] | P1 |
| Mixer da porta Stream (mic, chat, game, aux) | Sim, ativo/salvo | Sim em referência | **Parcialmente suportada** | Bancada: `100/69/64/11`, valores salvos iguais. Saída analógica não medida. | Sliders HID 0 a 3 `68/62` | Ativo e hardware após sincronizar | Escopo da mixagem física Stream. Criar UI depois de validar saída e roteamento com cabos. | [A2] [A3] [A4] | P2 |
| Volume dos alertas sonoros | Sim, ativo/salvo | Sim, escrita ao vivo confirmada e revertida | **Suportada** | Bancada: `35/35 → 34/35 → 35/35`. | HID `7a/76` | Ativo. Salvar é outra operação | Prova confirma readback, sem teste de audição nem gravação em flash. | [A3] [A4] | P1 |
| Volume mestre/roda do fone por HID | Não verificada | Sem caminho eficaz encontrado | **Não suportada** pelos setters investigados | `eh-fifty` descreve operações que parecem ineficazes e app de referência as recusa. | Roda física ou volume do host quando apropriado | Físico ou software | Não apresentar slider mestre de hardware ligado a `pactl`. | [A3] [A4] | Fora |
| EQ avançado do sistema, normalização e DSP | Sim se integrado ao pipeline | Sim, host | **Emulada** | Documentação EasyEffects. Não instalado/testado localmente. | PipeWire/EasyEffects ou filter-chain | Software, pipeline ativo | Não altera EQ interno. Aplicar só ao endpoint selecionado, evitando processamento duplo. | [A7] [A8] | P2 |
| Dolby ou espacial integrado, brilho da base e atualização | Estado dependente, brilho é descrito em referência | Não verificada localmente para Dolby/brilho. Firmware fora do escopo | **Não verificada** para entrega | Tecla e LEDs descritos no manual. `eh-fifty` enumera brilho e limitações. Sem teste local. | Hardware e protocolo específico apenas se validado | A validar | Sem presumir relação com plugin de áudio, RGB de terceiros ou compatibilidade do A50 X/Gen 5. | [A2] [A3] [A4] [A5] | Fora |

## 4. Provas de conceito e evidências locais

| Teste | Execução e evidência | Resultado |
| --- | --- | --- |
| Inventário e identificação | `lsusb`, `lsusb -t/-v`, udev/sysfs e `hid_probe.py inventory`. Leitura de descritores sem capturar eventos. | VATA PRO e A50 presentes. Naquela coleta, nenhum DEX identificado. Ver D01 para a retomada. `bcdDevice` do VATA é `1.05`. O Astro é UAC1 mais HID vendor. |
| Acesso e drivers | Inventário fora do sandbox confirmou nós de controle com modo `0600`, `root:root`. As leituras HID usaram lxsudo pontualmente. | A ALSA/PipeWire é acessível pela sessão do usuário. A sonda HID requer permissão adicional. Nenhuma regra udev foi instalada. |
| Astro antes e depois de reconectar | Ao verificar a edição, a numeração USB da base mudou de `3` para `7`, na mesma porta, com o mesmo VID/PID. O primeiro teste PipeWire saiu ao perder Chat. Após retornar, a operação HID respondeu e a saída Chat voltou a ser encontrada. | Redescoberta funcionou. Um segundo teste de escrita PipeWire parou por stream ativo, sem alterar volumes. Persistência do volume do host após power-cycle não foi exercitada. |
| Astro desligado e depois ligado | Leitura HID inicial: fone off/fora da base, bateria 99, base `40372.43`. Ligado: 99%, fone `39964.43`, slot 2 `REFERENCE+`, ganhos ativos e salvos `[7, 2, 1, 3, 2]`. Centros `[80, 122, 4048, 5489, 8696]` Hz. | Estado e telemetria confirmados. O GET `83` para ID interno do fone retornou `HID_ERROR_SLAVE_TIMEOUT`. A leitura de versão por major/minor separados funcionou. |
| Astro · alteração e reversão do volume de alertas | `hid_probe.py astro-trial`. Captura, redução de um ponto e readback, restauração no bloco `finally` e nova leitura. | Ativo/salvo `35/35 → 34/35 → 35/35`. Não foi emitido comando de sincronização para flash. |
| VATA PRO · leitura da iluminação | `hid_probe.py status`. Requisição de leitura EVision, com eco do pedido validado. Chave de seleção por VID/PID, revisão, interface, usage page e report. | Início: modo `4`, brilho `4`, velocidade `3`, direção `0`, RGB bruto `#00FFFF`. Modo e RGB são campos, não nomes de efeito inferidos. |
| VATA PRO · controle físico, reconexão e persistência | `hid_probe.py watch-keyboard`. O usuário acionou os controles e reconectou. Antes: `devnum 3`, `hidraw2`, modo `4`, brilho `0`. Após ausência: `devnum 4`, `hidraw1`, modo `4`, brilho `0`. | O brilho reduzido persistiu em um ciclo USB. Também foram observados níveis `1` e `5` e modos `5, 8, 13, 11, 1, 16`. O teste prova leitura e atuação física. O script não escreveu configurações. |
| VATA PRO · conferência final | O usuário informou que optou por outro efeito e que percebe o brilho como o original. A leitura final registrou modo `16`, brilho bruto `5`, velocidade `3`, direção `255`, RGB `#00FFFF`. | Comparar valores brutos dentro do mesmo efeito. A referência original era modo `4`/brilho `4`. O efeito permaneceu conforme a escolha do usuário. |
| VATA PRO · leitura complementar do slot e três cabeçalhos | `diagnosticos/redragon/testes/leitura_vata.py`. Comandos `03` e `05` com fingerprint e resposta validados. | Slot ativo 0, modo 16, brilho 5. Slots 1 e 2 retornaram outros cabeçalhos em offsets 42 e 84. Vetores de escrita de brilho verificados offline. [K10] |
| VATA PRO · escrita e restauração do brilho | `diagnosticos/redragon/testes/brilho_vata.py`. `01 → 06 → 02`, leitura de três registros de 42 bytes por etapa. | Slot 0. Brilho `5 → 4 → 5` no efeito 16 e `5 → 0 → 5` no efeito 4. Os outros 125 bytes permaneceram iguais. O usuário viu apagar e voltar no efeito 4. Sessão sem reconexão. [K12] |
| VATA PRO · efeitos, persistência e parâmetros de iluminação | `efeito_vata.py` e `parametros_vata.py` no slot 0. Comparei os três registros antes, durante e após cada restauração. | Seleção de Sólido persistiu após reconectar. Escrita de velocidade, cor e direção verificada por HID. Cor das teclas confirmada visualmente. O estado inicial Spectrum foi restaurado. [K12] [K13] |
| VATA PRO · cor individual do Esc | `diagnosticos/redragon/testes/esc_vata.py`. Leitura dos 378 bytes da paleta e alteração de uma tripla RGB no slot 0. | O Esc exibiu magenta e ciano em Customizável. Em Sólido, permaneceu na cor global. A leitura confirmou a restauração integral da paleta e dos três registros de iluminação. A persistência foi confirmada depois, no ensaio das 106 teclas (REF-082). [K12] [K13] |
| Ferramentas concorrentes | Solaar, ratbagd, OpenRGB e EasyEffects não estavam instalados como pacotes identificados. Não foi identificado processo com esses nomes na última verificação. Não foi iniciada outra ferramenta HID durante os ensaios. | Convivência real de dois clientes ainda não testada. Na produção, serializar por aparelho, coalescer sliders e mostrar conflitos/timeout com retry limitado. |

As leituras HID enviam um relatório de solicitação, operação de transporte necessária para obter a resposta. As escritas de configuração observadas em bancada foram o ajuste transitório de alertas do Astro e os ensaios de iluminação EVision no VATA PRO pelo Linux, todos revertidos. A tentativa PipeWire parou antes de alterar qualquer configuração. A persistência de uma configuração **nova** no flash do Astro e a persistência da escrita de brilho do VATA seguem pendentes. Firmware, bootloader, memória de mapeamento e regras permanentes ficaram fora dos ensaios.

### Scripts utilizados

- [`diagnosticos/hid_probe.py`](diagnosticos/hid_probe.py) · inventário USB/HID, consultas A50 e VATA, leitura durante reconexão e ensaio reversível de alertas no A50. A seleção falha se o dispositivo for ambíguo. Nenhum serial e nenhum conteúdo de teclas são emitidos.
- [`diagnosticos/astro_audio.py`](diagnosticos/astro_audio.py) · filtro VID/PID em `pactl`, enumeração de perfil e nós, tentativa de volume da saída Chat com proteção contra sessão em uso e verificação de restauração. Executar como usuário da sessão PipeWire. O ramo de restauração do volume PipeWire ainda não foi exercitado fisicamente.
- [`diagnosticos/redragon/testes/esc_vata.py`](diagnosticos/redragon/testes/esc_vata.py) · ensaio reversível do Esc com leitura integral da paleta. Sem `--executar`, verifica os vetores de relatório offline.

Exemplos para reprodução no diretório desta pesquisa:

```sh
python3 -B diagnosticos/hid_probe.py inventory
python3 -B diagnosticos/astro_audio.py
lxsudo /usr/bin/python3 -I -B "$PWD/diagnosticos/hid_probe.py" status
```

## 5. Funcionalidades combinadas

| Composição | Capacidades necessárias | Classificação e requisitos | Custos e limites |
| --- | --- | --- | --- |
| LED do DEX piscando com bateria baixa | Leitura de bateria `1004`, controle de LED, modo de piscar ou acesso a liga/desliga | Leitura documentada. LED físico documentado. Controle de host e limiar nativo configurável **não verificados**. Para emular piscar no LED seria preciso comprovar um comando volátil na unidade e resguardar o estado original. | Manter CPU e rádio acordados com polling ou alternância frequente pode reduzir autonomia. Sem números antes de medir. Evitar acionar enquanto dorme e nunca usar flash como temporizador. |
| Notificação de bateria baixa — DEX e A50 | Telemetria válida, limiar configurado no host, estado carregando/offline | **Emulada**. Um aviso desktop ou indicador em tray funciona independente de LED gravável. Guardar a preferência no SQLite. Enquanto a janela estiver fechada, depende de processo de usuário ou integração Waybar. | Eventos quando disponíveis, senão polling esparso e backoff. Histerese, uma notificação por cruzamento e supressão durante carga/offline. Medir tempo de wake e consumo. |
| Aviso de base conectada com Astro desligado | Presença USB + HID de fone ligado/docked + idade da leitura | **Emulada**. Estado derivado que impede usar a bateria antiga como se estivesse online. | Diferenciar permissão, timeout, fone off e base desligada. Um timeout isolado de firmware não derruba áudio. |
| Mistura Game/Chat pelo sistema | Dois sinks ativos e controle de ganho por rota | **Emulada**. Possível ajustar o balanço por ganho do host, sem alterar o balanço padrão nativo. | Preservar volumes individuais e evitar dupla mistura com a tecla física. Desabilitar o controle se só houver uma saída. |
| RGB por música ou modo noturno no VATA PRO | Controle volátil de cores, mapeamento de LEDs e, para música, sinal de áudio | **Potencialmente suportada**. A tecnologia EVision oferece exemplos em outros modelos, ainda faltam testes de escrita volátil no VATA. | Um efeito do host precisa de processo ativo. Usar taxa moderada e evitar escrever flash continuamente. Efeito nativo já selecionado tem custo do próprio dispositivo. |

## 6. Arquitetura e escopo atual

### Contrato de capacidades

- **Núcleo Rust**: inventário por udev e correlacionador de USB/HID e áudio. Um adaptador por protocolo/família com verificações por SKU/firmware. Para decidir a identidade: DEX usa WPID/Model ID além do USB. VATA usa etiqueta de bancada e fingerprint do descritor/USB. A50 usa identidade da base e estado separado do fone. Números de `hidraw`, bus/device USB e object IDs PipeWire são efêmeros.
- **Capacidade declarada e estado real**: para cada recurso, expor leitura e escrita independentes, domínio de valores retornado, unidades, transporte, origem (hardware/host), valor atual/salvo quando existir, timestamp e condição de indisponibilidade. `unsupported`, `temporarily_unavailable`, `permission_denied` e `unknown` são causas distintas. O protocolo e suas operações ficam no backend.
- **Controle de I/O**: um escritor por dispositivo, operações serializadas, timeout por transação, verificação após escrita, coalescência para sliders e tratamento de remoção no meio do comando. Atualizar a UI por snapshots/eventos. Não expor HID bruto, gravação em memória ou privilégios ao renderer. Usar SQLite para preferências do usuário e diagnóstico consensual. Firmware e perfis residentes são consultados em seu próprio domínio.
- **Dependências**: `hidapi` com backend hidraw e udev/sysfs são suficientes para as sondagens demonstradas. Solaar fornece referência de comportamento Linux do DEX, sem garantir cada escrita nesse firmware. OpenRGB SDK pode ser transportado por localhost se a variante for validada e o serviço instalado/ativado voluntariamente. Áudio usa serviços de sessão existentes. Tecnologias de transporte podem ser atrás das interfaces planejadas, sem alterar Tauri/Rust/React/SQLite. Verificar licença antes de incorporar código. Solaar é GPL, `rgb_keyboard` é GPLv3+, OpenRGB é GPLv2, libratbag e Astro A50 Linux são MIT. A PoC não exige redistribuir esses projetos. Notion (referência interna) [M5] [M9] [K5] [K6] [A3] [L1]

### Descoberta liberada na Etapa 04

- **A50 PC/Xbox.** Verificar `9886:002c`, revisão `0000`, pares de interfaces USB Audio e HID 06. A leitura passiva do descritor sysfs da unidade de bancada confirmou SHA-256 `6e8f1e3e59bdf99d6041ca2285d406ad52385a4cd31f100d2084fcb54052eefa` para a coleção `ff32:0074`. O USB confirma a presença da base. O fone continua com estado desconhecido.
- **VATA PRO ABNT2.** Exigir revisão `0105`, interface de teclado 00, HID 01 e digest do descritor que contém `ff1c:0092`, conforme o protocolo de bancada. Uma revisão ou digest incompatível indica candidato sem suporte. Metadados ausentes resultam em identificação inconclusiva.
- **Estado efetivo.** A etapa usa apenas metadados observacionais. O acesso ao nó é indicado a partir dos metadados e da ACL atual. Leitura HID e todas as escritas físicas ficam desabilitadas, mesmo com acesso aparente. PipeWire identifica a presença das rotas, sem acessar áudio bruto nem alterar parâmetros. A falta de serial USB nas unidades de bancada impede associação automática persistente.
- **Permissões.** Nenhuma regra é instalada. Uma eventual regra para A50 deve selecionar a interface 06 reconhecida e usar ACL de sessão. No VATA, até uma ACL restrita à interface 01 pode expor relatórios de teclado a processos do usuário. A liberação desse acesso depende de uma análise de isolamento e de autorização específica.

### Escopo das telas individuais e gates de liberação

Decisão de produto posterior à investigação: no DEX real, o app encontra, lê e ajusta o mouse ao vivo, e grava na memória dele só pelo botão **Gravar no mouse**. O ajuste e a [gravação](TESTING.md#gravação-no-aparelho--26122026) passaram no aparelho em 26/12/2026. A matriz acima registra evidência histórica, não autorização para desenvolver ou escrever no mouse. O [plano de implementação](IMPLEMENTATION_PLAN.md) rege o escopo corrente. Os demais periféricos conservam seus gates específicos.

| Prototipar agora | Depende de validação extra | Manter fora por enquanto |
| --- | --- | --- |
| Componentes comuns de identidade, conexão, bateria com estado de carga/offline, valor atual e mensagens de permissão. Numérico/slider, seletor por opções do aparelho, estado ativo/salvo e feedback de leitura/escrita. | Indicador de sincronização só nos recursos que definem leitura ativa/salva. Uma seleção de opções ausentes no firmware deve permanecer indisponível. | Painel global de perfis, navegação lateral e ações rápidas da Home seguem a decisão de MVP. |
| **DEX:** telas Controles e Configurações, aprovadas em 23/12/2026, leitura do mouse real, aprovada no aparelho em 25/12/2026, e ajuste ao vivo e gravação, aprovados em 26/12/2026. | Leitura, ajuste e gravação pelo pacote instalado. Gravação cortada no meio e recusa por carga baixa, só com mouse simulado. | Perfis 2 a 5, firmware, macros e remapeamento. |
| **VATA PRO:** os 19 efeitos com brilho, e velocidade, direção, cor global das teclas e paleta onde o efeito tem o controle, e a cor por tecla do Customizável (REF-082). | Caracterizar os níveis intermediários. Conferir à parte a permanência da paleta por tecla ao trocar de efeito. | Controle independente das bordas, animador de áudio, remapeamento, firmware e seletor de polling. |
| **A50:** bateria, disponibilidade do fone, EQ de cinco bandas, volume Game/Chat do Linux e nível do microfone identificados por origem. | Editar e gravar EQ, sidetone, gate, mic EQ, balanço inicial e mixer Stream. O controle de alertas ao vivo já confirmou leitura/escrita. | Volume mestre de hardware via HID, suporte automático à variante A50 X/Gen 5 e atualização de firmware. |

## Referências

**Projeto e Linux**

- Notion (referência interna) · Arquitetura, roadmap, tecnologias e escopo planejados no Notion (referência interna).
- [L1] · Semântica de `hidraw`, report ID e fallback por controle, na [documentação do kernel Linux][L1].
- [L2] · Descritores, interfaces e relatórios na [especificação USB HID 1.11][L2].
- [H1] · Configuração por dispositivo na [documentação do Hyprland][H1].

**Mouse**

- [M1] · [Ficha técnica Logitech do DEX][M1], taxa cabeada/sem fio, memória e LIGHTSPEED.
- [M2] · [Issue Solaar #2836][M2], DPI/LOD no DEX, incluindo correção confirmada pelo relator.
- [M3] · [Issue Solaar #2904][M3], firmware e lista de features, leitura e configuração de taxa. [Interpretação do log pelo mantenedor][M10].
- [M4] · [Relatório PeriHub #32 sobre o DEX][M4], hardware e firmware do ensaio, registros de leitura do formato 7.
- [M5] · [Issue libratbag #1870][M5], falha exata do DEX no ratbagd e formato 7.
- [M6] · [logi-cli][M6], experiência no DEX em macOS com outro receptor e distinção entre setter e setor.
- [M7] · [Solaar PR #2840][M7], ajuste relativo a DPI/LOD.
- [M8] · [libratbag PR #1676][M8], também [PR #1806][M12], e [análise de perfis do PeriHub][M13].
- [M9] · [Configurações do Solaar][M9], [IDs de receptores][M14] e [regra de permissão][M15].
- [M11] · [Guia de montagem do DEX][M11] e [página oficial do produto com 8 kHz][M16].
- [M17] · [Documentação HID++ da Logitech][M17], base do protocolo autodescritivo. Usar os dumps do DEX para as features e revisões específicas.

**Teclado**

- [K1] · [Redragon Brasil, VATA PRO][K1], part number, teclas ópticas, USB e RGB.
- [K2] · [Banco usb.ids][K2], associação compartilhada a Mitra.
- [K3] · [PeriHub, protocolo EVision][K3], comparações, mapeamento por família e leitura restrita.
- [K4] · [Detecção EVision no OpenRGB][K4], mais [comparação comunitária do K556 1.07][K7] e [relato K580 com outro VID][K8].
- [K5] · [dokutan/rgb_keyboard][K5] e [notas sobre transporte][K9].
- [K6] · [OpenRGB SDK][K6], integração externa e processo servidor.
- [K10] · [Protocolo e leitura de bancada][K10], descoberta do slot e cabeçalhos, procedimento complementar e PoC.
- [K11] · [Análise estática do configurador oficial][K11], com comandos, endereços e comparação com ferramentas comunitárias.
- [K12] · [Resultados físicos e restauração de brilho][K12], com verificação por leitura, confirmação visual e persistência por parâmetro.
- [K13] · [Matriz específica dos 19 efeitos][K13], com controles do configurador oficial e cobertura dos ensaios.

**Headset**

- [A1] · [Identificação da edição Xbox/PC pela Logitech][A1] e [exibits da certificação A00087][A9], que abrangem guias dos dois consoles.
- [A2] · [Guia ASTRO A50 Gen 4 Xbox][A2], conexão, controles físicos e portas de áudio.
- [A3] · [Astro A50 Linux][A3], [device.js][A10], [protocol.js][A11], [session.js][A12] e [regra udev][A13].
- [A4] · [eh-fifty][A4], comandos, limites e implementação.
- [A5] · [Aplicativos e suporte oficial do Astro Command Center][A5].
- [A6] · [WirePlumber / wpctl][A6] e [restauração de rota/stream][A7].
- [A8] · [EasyEffects][A8], DSP via PipeWire.

[L1]: https://docs.kernel.org/hid/hidraw.html
[L2]: https://www.usb.org/sites/default/files/documents/hid1_11.pdf
[H1]: https://wiki.hypr.land/configuring/core/devices/
[M1]: https://support.logi.com/hc/en-us/articles/38358700849687-Specification-PRO-X-SUPERLIGHT-2-DEX
[M2]: https://github.com/pwr-Solaar/Solaar/issues/2836
[M3]: https://github.com/pwr-Solaar/Solaar/issues/2904
[M4]: https://github.com/hex-dump/perihub/issues/32
[M5]: https://github.com/libratbag/libratbag/issues/1870
[M6]: https://github.com/meech-io/logi-cli
[M7]: https://github.com/pwr-Solaar/Solaar/pull/2840
[M8]: https://github.com/libratbag/libratbag/pull/1676
[M9]: https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/settings_templates.py
[M10]: https://github.com/pwr-Solaar/Solaar/issues/2904#issuecomment-3042027196
[M11]: https://www.logitech.com/assets/70218/pro_x_superlight_2_dex_web_qsg_amr.pdf
[M12]: https://github.com/libratbag/libratbag/pull/1806
[M13]: https://github.com/hex-dump/perihub/blob/main/docs/protocols/logitech-onboard-profiles.md
[M14]: https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/base_usb.py
[M15]: https://github.com/pwr-Solaar/Solaar/blob/master/rules.d/42-logitech-unify-permissions.rules
[M16]: https://www.logitechg.com/en-us/shop/p/pro-x-superlight-2-dex.910-007363
[M17]: https://github.com/Logitech/cpg-docs/blob/master/hidpp20/README.rst
[K1]: https://www.redragon.com.br/vata-pro
[K2]: https://github.com/usbids/usbids/blob/master/usb.ids
[K3]: https://github.com/hex-dump/perihub/blob/main/docs/protocols/evision.md
[K4]: https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/EVisionKeyboardController/EVisionKeyboardControllerDetect.cpp
[K5]: https://github.com/dokutan/rgb_keyboard
[K6]: https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Documentation/OpenRGBSDK.md?ref_type=heads
[K7]: https://github.com/syndicalt/openrgb-reddragonk556-controller
[K8]: https://github.com/hex-dump/perihub/issues/117
[K9]: https://github.com/dokutan/rgb_keyboard/tree/master/doc
[K10]: diagnosticos/redragon/PROTOCOL.md
[K11]: diagnosticos/redragon/analise-estatica/EVIDENCIAS.md
[K12]: diagnosticos/redragon/testes/RESULTADOS.md
[K13]: diagnosticos/redragon/MATRIZ_EFEITOS.md
[A1]: https://support.logi.com/hc/en-ca/articles/15852885544983-A50-Headset-Gen-4-XB
[A2]: https://www.logitech.com/content/dam/astro/en/support/qsg/a50-gen-4/astro-webqsg-a50-gen4-xb1-amr-rev003.pdf
[A3]: https://github.com/onepushmain/astro-a50-linux
[A4]: https://github.com/tdryer/eh-fifty
[A5]: https://www.logitechg.com/en-us/software/astro-series-software
[A6]: https://pipewire.pages.freedesktop.org/wireplumber/man/wpctl.html
[A7]: https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html
[A8]: https://github.com/wwmm/easyeffects
[A9]: https://fccid.io/JNZA00087
[A10]: https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/device.js
[A11]: https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/protocol.js
[A12]: https://github.com/onepushmain/astro-a50-linux/blob/main/app/js/session.js
[A13]: https://github.com/onepushmain/astro-a50-linux/blob/main/packaging/70-astro-a50.rules

### Atualização da Etapa 05 · ASTRO

A regra de ensaio foi validada, instalada temporariamente só para a interface 06 e removida, com a ACL original verificada. A rodada GET do novo transporte confirmou o firmware da base e estado desligado. Os demais GETs ficaram condicionados ao estado do fone. A leitura de ganhos e mute Game/Chat/Microfone foi confirmada separadamente por PipeWire, sem captura nem modificação. A evidência de escrita volátil dos alertas na investigação histórica continua independente do gate de escrita do produto. O [quadro de liberação do ASTRO](ASTRO_A50.md#etapa-05--desenvolvimento-e-liberação) registra a disponibilidade efetiva.

### Etapa 05.1 · ASTRO

A bancada GET com fone ligado e a validação do leitor da Home completam a evidência da Etapa 05. A identificação por conexão permite leitura autorizada mesmo sem identidade persistente. A ACL não libera SET, alterações PipeWire ou captura por si só. O [quadro de capacidades da Etapa 05.1](ASTRO_A50.md#etapa-051--matriz-de-evidências) acompanha os gates e a liberação efetiva.

### EQ · integração 06

Leitura de memória disponível no caminho de validação por opt-in, com o estado e o slot em uso verificados em bancada. A captura do nome ativo do slot 1 confirmou uma resposta longa com dados após o terminador. Esses dados são preservados em comparações e no backup privado. A rodada corrigida confirmou os três slots, os dois bancos e o slot em uso. A escrita do nome com bytes adicionais permanece bloqueada. A tela distingue a última leitura confirmada do estado em tempo real. Erros de associação de resposta, incluindo perda de identidade após transmissão, bloqueiam a conexão observada também para telemetria e ajustes nativos. A sonda restrita confirmou a ativação 03→02→03 e as alterações independentes de ganho (0→1→0 dB), frequência (783→784→783 Hz) e Q12 (8192→8193→8192) na banda 3 do slot 01, com releitura integral e restauração em cada ensaio. A bancada da REF-013/017 confirmou a escrita volátil também no slot em uso, com mudança imediata do som. A aplicação integra ativação e edição das bandas em tempo real, com opt-in próprio e confirmação por releitura; o nome do slot é guardado só no Alloy. O indicador acompanha o botão físico após a leitura inicial na visão aberta. `SAVE_VALUES` exige opt-in próprio, combinação de firmware validada e aceite das outras alterações pendentes nos campos conhecidos. Dolby, brilho, desligamento automático e outros campos sem leitura também podem ser gravados, sem que o Alloy possa verificar. [Gravação integrada](TESTING.md#integração-da-gravação-persistente-no-alloy) O Gate 4D.2 confirmou a alteração volátil do nome ativo do slot 02 e a restauração integral na sonda restrita. A evidência vale para o slot sem extensão desconhecida em ambos os bancos. [Gate 4D.2](TESTING.md#gate-4d2--alteração-reversível-do-nome-do-slot-02) O salvamento global exige evidência do escopo de todas as mudanças nativas. A identificação de slot vazio continua sem evidência. [Gates](TESTING.md#etapa-06--gates-da-memória-astro)
