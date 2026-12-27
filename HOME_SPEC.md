# Alloy Engine — Home e inventário

Complementa DEVICE_UI_SPEC e APP_SETTINGS, preservando o dashboard aprovado. Figma: Home (referência interna). Grade e lista exibem o mesmo inventário, identidade, informações e ordem; não introduzir sidebar global, perfis globais ou ações rápidas. Estados novos abaixo são requisitos funcionais propostos; não significam que já existam frames.

## Composição e navegação

A especificação prevê Header compartilhado com símbolo 03B, marca, alternância de tema, configurações e ações da janela; a aplicação visual deve ser validada no Figma. Área Dispositivos com seletor grade/lista, cards de foto real autorizada, nome, conexão e bateria quando aplicável. Toda área do card suportado é acionável com hover/pressed/foco, sem botões aninhados. Rota principal A50 Controles; VATA Iluminação. Dispositivo conhecido desconectado pode abrir contexto de consulta e preferências locais; escritas bloqueadas. Candidato sem suporte é informativo, sem rota física. DEX: não criar card navegável com controles ou rota enquanto suspenso; se houver elemento histórico no Figma, não interpretá-lo como capacidade de produção.

Ao voltar, restaurar apresentação, posição e foco do card; se ausente, foco em título ou controle próximo. Alternar tema preserva contexto. Grade adapta quantidade de colunas; lista não corta o estado. Usar regras de responsividade compartilhadas. Ordem e filtros obedecem APP_SETTINGS; mostrar atualização de inventário sem reordenar sob o cursor ou durante gesto. Ordem personalizada tem arraste e alternativa por teclado. A busca manual aparece só para recuperação de descoberta (REF-085); com a detecção automática desativada, **Recarregar** ou F5 incluem os aparelhos novos; não acrescentar ações de configuração rápida.

A implementação usa margens de até 48 px, largura de conteúdo de até 1344 px e intervalo de 16 px entre cards. A grade dá mais espaço à imagem do teclado e reorganiza as colunas conforme a largura útil. A lista preserva o espaço de miniatura. Nas duas visões, o nome ocupa uma linha, com reticências quando não couber. Ambos os modos usam a ordem padrão A–Z com colação pt-BR e desempate por identidade. A ordem dos exemplos no Figma representa dados de demonstração.

A imagem de cada card é o desenho Alloy Core escolhido em **Editar dispositivo** ou, sem escolha, o desenho petróleo do modelo (REF-065, aprovada em 24/12/2026). Os desenhos são originais do Alloy e não reproduzem o SKU. Com **Imagem personalizada**, o cartão mostra a imagem do usuário num quadrado, com o enquadramento escolhido (REF-067); no cartão largo do teclado, o recorte tem a mesma altura e o dobro da largura. Arrastar um arquivo não reordena os cartões. A mudança aparece na grade e na lista logo depois de confirmada. A Home indica dados de demonstração quando a origem é simulada. Ambos os modos usam o mesmo layout. Candidatos sem suporte têm apresentação neutra e sem rota. A Home usa o inventário do sistema por padrão no Linux.

## Estados funcionais

| Estado | Apresentação e ação |
| --- | --- |
| Descoberta inicial | Estrutura estável e indicação de carregamento; sem bateria fictícia |
| Nenhum dispositivo visível | Mensagem clara; se filtros ocultam conhecidos, indicar e oferecer acesso às preferências; caso contrário orientar conexão |
| Conectado | Card com dados válidos; leitura parcial mostra indisponibilidade por campo |
| Base A50 presente, fone desligado | **Desligado**. Excluir o fone da contagem de conectados |
| Base A50 presente, fone sem resposta | **Sem Resposta**. Excluir o fone da contagem de conectados |
| A50 respondendo | **Carregando** com carga atual confirmada ou **Conectado** nos demais casos. Contar o fone em ambos |
| Conexão desconhecida | **Desconhecida**, sem tipo de conexão. Preservar a indicação de bateria quando aplicável |
| Desconectado conhecido | Visível somente com preferência; o card mostra só a conexão (Desconectado) e a foto esmaecida, sem bateria nem último valor (REF-024, decisão do usuário em 16/12/2026) |
| Identificado sem suporte | Visível somente se preferência e classe relevante; não oferecer escrita |
| Permissão insuficiente | Estado próprio, instrução específica de recuperação, não confundir com incompatível |
| Falha de descoberta | Manter inventário conhecido com indicação de estado; oferecer nova busca sem escrita |
| Identidade ambígua | Indicar limitação; não mesclar unidades nem persistir exceções individuais |

Bateria só para dispositivo com capacidade; teclado cabeado sem bateria fictícia. Não usar 0 como fallback. Notificações e ordem por acesso seguem APP_SETTINGS. Validar troca de grade/lista, teclado, tema, filtros, conexão/remoção, retorno de configurações, restauração de sessão e recuperação de erro com snapshots simulados antes de hardware.

## Nome de exibição

Grade e lista mostram o nome efetivo da mesma unidade e recebem a atualização assim que a [edição for confirmada](DEVICE_UI_SPEC.md#nome-de-exibição-do-dispositivo). Preservar foco, rota, seleção e histórico pelo ID estável. Limitar o texto à área disponível, com reticências quando necessário e nome completo disponível por foco e ponteiro. Nomes iguais são válidos. Quando for necessário distinguir as unidades, mostrar informação de identificação adicional disponível, como a conexão. Unidades idênticas conectadas ao mesmo tempo que compartilham as preferências do modelo recebem numeração temporária, na ordem de conexão da sessão, por exemplo "Fone (1)" e "Fone (2)".

Usar o nome efetivo na colação do idioma em A–Z, Z–A e nos desempates por nome dos demais modos. Em nomes equivalentes, usar categoria onde prevista e chave estável como desempate final. Atualizar o texto de imediato e reconciliar a posição na próxima entrada na Home ou no primeiro momento ocioso, preservando foco e rolagem. Conservar a sequência por ID na ordem personalizada.


## Descoberta em execução

O cabeçalho e as regras de grade/lista da Home são compartilhados. A busca manual do inventário real aparece só no painel de recuperação, quando a descoberta falha ou está degradada. A busca só reconcilia metadados. A base USB do A50 pode estar presente sem leitura do fone. A bateria real permanece indisponível. A falta de permissão do nó é indicada separadamente. Cards reconhecidos permitem navegação informativa, com preferência individual condicionada a identidade verificável. Remoções preservam o foco nos cards ainda disponíveis ou voltam ao título; o contexto de dispositivo fica indisponível ou retorna à Home se a entrada for retirada.


Após perda de continuidade, um card conhecido cuja presença não pôde ser revalidada exibe **Desconhecida** e a Home oferece busca manual. O filtro de desconectados continua restrito a remoções confirmadas. A recuperação automática de conexões já conhecidas respeita a preferência de não incluir candidatos novos.

A Home encaminha o A50 identificado para Controles na Etapa 05. A bateria da demonstração segue o cenário do headset. No inventário real, a presença da base e a leitura dos nós de áudio não comprovam bateria ou conexão do fone. A Home só apresenta percentual atual quando o snapshot confirma a validade da amostra.

## Estados do inventário (REF-055)

A [linha de estado](DESIGN_SYSTEM.md#grade-e-lista-da-home) é igual na grade e na lista. A conexão com o computador tem prioridade. **Sem Fio** ou **USB** só aparece ao lado de **Conectado** ou **Carregando** (REF-064). O VATA PRO não exibe bateria.

Para o A50, a Home e os cabeçalhos de Controles e Equalizador usam `inventoryStatus` até chegar o detalhe do headset. A Home continua usando o inventário. O contrato `DeviceSnapshot.batteryPower` transporta a leitura existente, sem consulta extra ao hardware. Uma leitura vencida não confirma carga. Sem percentual válido, distinguir **Sem Leitura** de **Falha Na Leitura** quando houver indicador de bateria. Enquanto a base recém-conectada não responde, `DeviceSnapshot.connecting` mostra **Conectando…**, sem bateria (REF-064). Ver [roteiro de validação](TESTING.md#ref-055).
