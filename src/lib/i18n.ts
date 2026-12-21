import { createContext, useContext } from "react";

const english = {
  "Sem leitura": "No reading",
  "Lendo…": "Reading…",
  "Aplicando…": "Applying…",
  "Não aplicado": "Not applied",
  "Sem prévia": "No preview",
  Desconhecida: "Unknown",
  "Apenas base": "Base only",
  "Só leitura": "Read-only",
  "Falha na leitura": "Read failed",
  "Sem permissão": "No permission",
  "Não identificado": "Unidentified",
  "Sem suporte": "Unsupported",
  Demonstração: "Demo data",
  "Carregando dados…": "Loading data…",
  "Conexão não identificada.": "Unidentified connection.",
  "Operação em validação.": "Operation under review.",
  "Falha ao ler o dispositivo.": "Could not read the device.",
  "Operação bloqueada por segurança.": "Operation blocked for safety.",
  "O medidor está usando o microfone.": "The meter is using the microphone.",
  "Ajuste externo de volume desativou o balanço.":
    "An external volume change disabled balance.",
  "Envio suspenso nas preferências globais.":
    "Sending paused in global settings.",
  "O valor está fora da faixa documentada.":
    "The value is outside the documented range.",
  "Leitura da iluminação desativada nesta versão.":
    "Lighting readings are disabled in this version.",
  "A iluminação ainda não foi lida.": "Lighting has not been read yet.",
  "Leitura bloqueada por segurança.": "Reading blocked for safety.",
  "Outra instância do Alloy Engine está usando o teclado.":
    "Another instance of Alloy Engine is using the keyboard.",
  "Alteração sem confirmação. Reconecte o teclado para ler ou alterar a iluminação.":
    "Change unconfirmed. Reconnect the keyboard to read or change lighting.",
  "Leitura simulada com dados de bancada.":
    "Simulated reading using bench data.",
  "O teclado não respondeu a tempo.": "The keyboard timed out.",
  "Teclado desconectado durante a leitura.":
    "Keyboard disconnected during the read.",
  "Sem permissão para ler a iluminação.":
    "Permission to read lighting was denied.",
  "Resposta inesperada do teclado. Nenhum valor exibido.":
    "Unexpected keyboard response. No values shown.",
  "Slot ativo desconhecido. Nenhum valor exibido.":
    "Unknown active slot. No values shown.",
  "Identificação inconclusiva. Leitura bloqueada.":
    "Identity uncertain. Reading blocked.",
  "Revisão USB incompatível. Leitura bloqueada.":
    "Incompatible USB revision. Reading blocked.",
  "Interface USB incompatível. Leitura bloqueada.":
    "Incompatible USB interface. Reading blocked.",
  "Descritor HID incompatível. Leitura bloqueada.":
    "Incompatible HID descriptor. Reading blocked.",
  "Sem permissão para ler a iluminação. Acesso físico aguarda aprovação.":
    "Permission to read lighting was denied. Hardware access is pending approval.",
  "Deixe apenas um teclado compatível conectado para liberar a leitura.":
    "Keep only one compatible keyboard connected to enable reading.",
  "Não foi possível distinguir os teclados conectados.":
    "Could not tell the connected keyboards apart.",
  "Identificação inconclusiva ou incompatível.":
    "Identity uncertain or incompatible.",
  "Falha ao ler o estado do teclado.": "Could not read the keyboard state.",
  "O estado mudou. A iluminação será lida novamente.":
    "The state changed. Lighting will be read again.",
  "Alteração disponível apenas no perfil 1.":
    "Changes are available only in profile 1.",
  "Alterações não validadas para o efeito atual.":
    "Changes are unverified for the current effect.",
  "Alteração indisponível para este efeito.":
    "Change unavailable for this effect.",
  "Valor indisponível para este efeito.": "Value unavailable for this effect.",
  "O teclado já usa esse valor.": "The keyboard already uses this value.",
  "Alterações não validadas para este modo de cor.":
    "Changes are unverified for this color mode.",
  "O teclado não corresponde à unidade validada.":
    "The keyboard does not match the verified unit.",
  "Há mais de um teclado compatível conectado.":
    "Multiple compatible keyboards are connected.",
  "Outra operação está usando o teclado.":
    "Another operation is using the keyboard.",
  "Limite de alterações atingido. Aguarde um instante.":
    "Change limit reached. Wait a moment.",
  "É preciso uma sessão local ativa.": "An active local session is required.",
  "O auxiliar de acesso recusou o ambiente de execução.":
    "The access helper rejected the runtime environment.",
  "Pedido inválido para o auxiliar de acesso.":
    "Invalid request to the access helper.",
  "Sem brilho anterior confirmado. Escolha um nível.":
    "No verified previous brightness. Choose a level.",
  "Ligue a iluminação para alterar.": "Turn on lighting to make changes.",
  "Verificação de segurança indisponível.": "Safety check unavailable.",
  "Alteração anterior sem confirmação. Reconecte o teclado.":
    "Previous change unconfirmed. Reconnect the keyboard.",
  "Falha ao gravar o registro de segurança.":
    "Could not save the safety record.",
  "Auxiliar de acesso ao teclado não instalado.":
    "Keyboard access helper is not installed.",
  "Outra alteração está em andamento.": "Another change is in progress.",
  "Alteração simulada. O teclado não foi alterado.":
    "Simulated change. The keyboard was unchanged.",
  "Resposta inesperada durante a alteração.":
    "Unexpected response during the change.",
  "Falha ao reler o teclado após a alteração.":
    "Could not read the keyboard after the change.",
  "A leitura difere do ajuste solicitado.":
    "The reading differs from the requested setting.",
  "Alteração interrompida.": "Change interrupted.",
  Conectado: "Connected",
  Desconectada: "Disconnected",
  "Sem resposta": "Not responding",
  "Fora da base": "Undocked",
  "Leitura:": "Read:",
  "Sem confirmação": "Unconfirmed",
  "Nada foi enviado.": "Nothing was sent.",
  "Combinação indisponível. A prévia usa":
    "Combination unavailable. Preview uses",

  "Slot em uso na última leitura": "Slot in use at last read",
  "Última leitura confirmada": "Last confirmed read",
  "O slot em uso pode ter mudado.": "The active slot may have changed.",
  "Rascunho de uma leitura anterior. Confirme a memória para comparar.":
    "Draft from an earlier read. Read memory again to compare.",
  "A memória mudou durante a leitura. Atualize para comparar.":
    "Memory changed during the read. Refresh to compare.",
  "Use até 11 caracteres ASCII imprimíveis.":
    "Use up to 11 printable ASCII characters.",
  "Ler memória": "Read memory",
  "Simular gravação": "Simulate saving",
  Inspecionar: "Inspect",
  Gravado: "Saved",
  Ativo: "Active",
  "Sem nome": "Unnamed",
  "Alterações voláteis": "Volatile changes",
  "Slot em uso": "Slot in use",
  "Acesso HID negado.": "HID access denied.",
  "Leitura da memória indisponível.": "Headset memory read unavailable.",
  "O slot mudou. Seu rascunho foi preservado.":
    "The slot changed. Your draft was kept.",
  "Slot de destino": "Destination slot",
  "Simular ativação": "Simulate activation",
  "Simular aplicação volátil": "Simulate volatile application",
  "Simular ciclo de energia": "Simulate power cycle",
  "Ativar slot": "Activate slot",
  "Aplicar bandas temporariamente": "Apply bands temporarily",
  "Renomear slot temporariamente": "Rename slot temporarily",
  "Restaurar alterações do Alloy": "Restore Alloy changes",
  "Confirmar operação no headset": "Confirm headset operation",
  "Selecione um slot fora de uso para editar.":
    "Select an inactive slot to edit.",
  "O nome deste slot não pode ser alterado com segurança.":
    "This slot name cannot be changed safely.",
  "Operação interrompida. Escritas confirmadas":
    "Operation interrupted. Confirmed writes",
  "O último envio ficou sem confirmação. Inspecione a memória antes de continuar.":
    "The last write remains unconfirmed. Inspect memory before continuing.",
  "O backup da operação foi preservado.": "The operation backup was kept.",
  "Alteração confirmada por releitura.": "Change confirmed by readback.",
  Rascunho: "Draft",
  "Confirmar operação simulada": "Confirm simulated operation",
  "A memória mudou entre as leituras. Nada foi gravado. Leia a memória novamente.":
    "Memory changed between reads. Nothing was saved. Read memory again.",
  "Há ajustes nativos com valor ativo diferente do gravado. Nada foi gravado.":
    "Some native settings have an active value that differs from the saved one. Nothing was saved.",
  "Escolha um slot fora de uso. Nada foi gravado.":
    "Choose an inactive slot. Nothing was saved.",
  "Outro slot tem alterações pendentes. Nada foi gravado.":
    "Another slot has pending changes. Nothing was saved.",
  "O nome deste slot tem dados adicionais protegidos. Nada foi gravado.":
    "This slot name has protected extra data. Nothing was saved.",
  "Este slot não tem alterações pendentes.":
    "This slot has no pending changes.",
  "SAVE_VALUES grava toda a configuração ativa do headset, não apenas este slot.":
    "SAVE_VALUES saves the headset's entire active configuration, not just this slot.",
  "Antes do envio, o Alloy confere os seis bancos do EQ e dez ajustes nativos e bloqueia outras alterações pendentes.":
    "Before sending, Alloy checks the six EQ banks and ten native settings and blocks other pending changes.",
  "Brilho, desligamento automático, Dolby e outros campos sem leitura podem ser afetados, e o Alloy não consegue restaurá-los.":
    "Brightness, auto power-off, Dolby and other unread fields may be affected, and Alloy cannot restore them.",
  "Validado somente no A50 Gen 4 PC/Xbox com base 40372.43 e fone 39964.43, em modo PC.":
    "Validated only on the A50 Gen 4 PC/Xbox with base 40372.43 and headset 39964.43, in PC mode.",
  "O comando é enviado uma única vez. Em caso de falha, a gravação não é repetida.":
    "The command is sent only once. If it fails, the save is not repeated.",
  "Entendo a abrangência global e aceito os riscos residuais.":
    "I understand the global scope and accept the residual risks.",
  "Gravação simulada. Nenhum comando foi enviado ao headset.":
    "Simulated save. No command was sent to the headset.",
  "Gravação confirmada por releitura. Para confirmar a persistência, desligue o headset, reconecte a base e leia a memória.":
    "Save confirmed by readback. To confirm persistence, turn off the headset, reconnect the base and read memory.",
  "A gravação não foi confirmada e o resultado no headset é indeterminado. O Alloy não repete o envio. Reconecte a base e inspecione a memória antes de qualquer nova alteração.":
    "The save was not confirmed and its result on the headset is unknown. Alloy does not resend it. Reconnect the base and inspect memory before making any other change.",
  "Não foi possível gravar o registro de recuperação no disco. Nenhum comando foi enviado ao headset.":
    "The recovery record could not be written to disk. No command was sent to the headset.",
  "O resultado da gravação não pôde ser registrado no disco. O registro pendente foi mantido. Novas alterações físicas ficam bloqueadas até reconectar a base.":
    "The save result could not be written to disk. The pending record was kept. Further physical changes stay blocked until the base is reconnected.",
  "O slot em uso mudou desde o backup da operação. Restaure o slot original antes de gravar. Nada foi gravado.":
    "The slot in use changed since the operation backup. Restore the original slot before saving. Nothing was saved.",
  "A gravação foi cancelada antes do envio, mas o cancelamento não pôde ser registrado no disco. Nenhum comando foi enviado ao headset.":
    "The save was cancelled before sending, but the cancellation could not be written to disk. No command was sent to the headset.",
  "Não foi possível ler ou gravar os bloqueios de conexão do ASTRO no disco. Alterações físicas ficam bloqueadas e as conexões afetadas continuam em quarentena. Verifique a pasta astro-usb-blocked e reconecte a base antes de reiniciar o Alloy.":
    "The ASTRO connection blocks could not be read from or written to disk. Physical changes stay blocked and the affected connections remain quarantined. Check the astro-usb-blocked folder and reconnect the base before restarting Alloy.",
  "A gravação foi cancelada antes do envio. Nenhum comando foi enviado ao headset.":
    "The save was cancelled before sending. No command was sent to the headset.",
  "A conta do usuário não tem um diretório pessoal válido.":
    "The user account has no valid home directory.",
  "O Alloy Engine não opera o hardware como administrador.":
    "Alloy Engine does not operate hardware as an administrator.",
  "Um diretório ou registro de segurança pertence a outro usuário.":
    "A safety directory or record belongs to another user.",
  "Um diretório de segurança tem permissões abertas a outros usuários.":
    "A safety directory is open to other users.",
  "Um diretório ou registro de segurança foi substituído por um link ou outro tipo de arquivo.":
    "A safety directory or record was replaced by a link or another kind of file.",
  "Não foi possível ler, gravar ou sincronizar os registros de segurança no disco.":
    "The safety records could not be read, written or synced to disk.",
  "Um registro antigo difere do registro compartilhado de mesmo nome. Inspecione as cópias marcadas como conflito.":
    "An older record differs from the shared record with the same name. Inspect the copies marked as conflicts.",
  "Há um registro de segurança que esta versão não consegue interpretar.":
    "There is a safety record this version cannot interpret.",
  "O diretório de execução do usuário para as travas de dispositivo está ausente ou inseguro.":
    "The user runtime directory for device locks is missing or unsafe.",
  "Canal de desenvolvimento": "Development channel",
  "Canal não identificado": "Unidentified channel",
  "Em uso pelo Alloy Engine.": "In use by Alloy Engine.",
  "Em uso pelo Alloy Engine Dev.": "In use by Alloy Engine Dev.",
  "Em uso por outra instância do Alloy Engine.":
    "In use by another Alloy Engine instance.",
  "Verificando os registros de segurança física. Os controles do headset ficam indisponíveis até o fim da verificação.":
    "Checking the physical safety records. Headset controls stay unavailable until the check ends.",
  "Controles físicos bloqueados. Todas as conexões continuam em quarentena.":
    "Physical controls blocked. Every connection stays quarantined.",
  "Os controles físicos ficam desabilitados. Rascunhos e a biblioteca continuam editáveis.":
    "Physical controls stay disabled. Drafts and the library remain editable.",
  "Há uma gravação pendente sem desfecho registrado nesta inicialização do sistema, feita por esta ou por outra instância do Alloy Engine. Nada foi gravado.":
    "A pending save without a recorded outcome exists for this system boot, made by this or another Alloy Engine instance. Nothing was saved.",
  "Selecionar arquivo": "Select file",
  "Criar preset": "Create preset",
  "Preset do ASTRO (.astroeq)": "ASTRO preset (.astroeq)",
  Banda: "Band",
  Ganho: "Gain",
  Frequência: "Frequency",
  "Largura de banda": "Bandwidth",
  "Como ler o gráfico do equalizador": "How to read the equalizer graph",
  "Cada ponto mostra a frequência e o ganho de uma banda. A linha mostra a resposta calculada dos cinco filtros em conjunto. Por isso, um ponto pode ficar fora da linha. O gráfico usa um modelo visual, sem medição do DSP.":
    "Each point shows the frequency and gain of one band. The line shows the calculated response of all five filters together. A point can therefore sit away from the line. The graph uses a visual model without DSP measurements.",
  "Não foi possível obter a revisão do preset. Seu rascunho foi preservado.":
    "Could not load the preset revision. Your draft was kept.",
  "Substituir as bandas da revisão": "Replace the bands in revision",
  "pelos valores do seu rascunho?": "with the values from your draft?",
  "Resposta calculada · Canal Game": "Calculated response · Game channel",
  "Menu de contexto": "Context menu",
  Recarregar: "Reload",
  Copiar: "Copy",
  Recortar: "Cut",
  Colar: "Paste",
  "Selecionar tudo": "Select all",
  "A saída padrão do sistema é o canal Chat do headset. O equalizador atua no canal Game.":
    "The system default output is the headset Chat channel. The equalizer acts on the Game channel.",
  "Não foi possível calcular a curva.": "Could not calculate the response.",
  "Valor fora da faixa ou do incremento.": "Value outside the range or step.",
  "Novo preset": "New preset",
  "Renomear preset": "Rename preset",
  "Duplicar preset": "Duplicate preset",
  "Cópia de": "Copy of",
  "Excluir preset": "Delete preset",
  "Restaurar parâmetros do preset": "Restore preset settings",
  "Edição do preset de fábrica": "Factory preset edits",
  "Importar preset": "Import preset",
  "Aplicar rascunho": "Apply draft",
  "O preset mudou. Feche a janela e recarregue o item antes de tentar novamente.":
    "The preset changed. Close this dialog and try again.",
  "O preset mudou. Seu rascunho foi preservado.":
    "The preset changed. Your draft was kept.",
  "Falha ao salvar. Seu rascunho foi preservado.":
    "Could not save. Your draft was kept.",
  "Editor do equalizador": "Equalizer editor",
  Desfazer: "Undo",
  "Modo do equalizador": "Equalizer mode",
  Básico: "Basic",
  Avançado: "Advanced",
  "Carregando presets…": "Loading presets…",
  "Não foi possível carregar os presets.": "Could not load presets.",
  Presets: "Presets",
  "Importar .astroeq": "Import .astroeq",
  "De fábrica": "Factory",
  "Meus presets": "My presets",
  "Memória do headset": "Headset memory",
  Simulação: "Simulation",
  "Gravação desabilitada nesta execução ou firmware não validado.":
    "Saving is disabled for this session or the firmware is not validated.",
  "Gravar no headset": "Write to headset",
  "Slot ativo simulado": "Simulated active slot",
  "Nome do preset": "Preset name",
  "Deseja excluir": "Delete",
  "Restaurar as bandas do snapshot carregado ao iniciar a edição?":
    "Restore the bands loaded at the start of editing?",
  "Salve uma cópia, guarde o rascunho nesta sessão ou descarte a edição.":
    "Save a copy, keep the draft for this session, or discard the edits.",
  "Estrutura compatível. A origem Gen 4 e a interoperabilidade com o Command Center ainda não foram confirmadas.":
    "Compatible file structure. Gen 4 origin and Command Center interoperability are unconfirmed.",
  "Guardar rascunho": "Keep draft",
  Descartar: "Discard",
  "Salvar cópia": "Save a copy",
  "Opções do preset": "Preset options",
  Renomear: "Rename",
  Duplicar: "Duplicate",
  Excluir: "Delete",
  Configurações: "Settings",
  Geral: "General",
  Aparência: "Appearance",
  Dispositivos: "Devices",
  Teclados: "Keyboards",
  Notificações: "Notifications",
  "Dados e diagnóstico": "Data and diagnostics",
  Sobre: "About",
  Voltar: "Back",
  "Categorias de configurações": "Settings categories",
  Idioma: "Language",
  "Idioma do sistema": "System language",
  Português: "Português",
  English: "English",
  "Iniciar com o sistema": "Start with the system",
  "Autostart indisponível nesta sessão.":
    "Autostart is unavailable in this session.",
  "Iniciar minimizado": "Start minimized",
  "Requer início automático e bandeja.": "Requires autostart and system tray.",
  "Ao fechar a janela": "When closing the window",
  Encerrar: "Quit",
  "Minimizar para a bandeja": "Minimize to system tray",
  "Bandeja indisponível. O fechamento encerra o aplicativo.":
    "System tray unavailable. Closing the window quits the app.",
  "Não foi possível preparar a bandeja.":
    "Could not initialize the system tray.",
  "Restaurar última visualização": "Restore last view",
  Tema: "Theme",
  "Acompanhar o sistema": "Follow system",
  Claro: "Light",
  Escuro: "Dark",
  "Visualização padrão da Home": "Default Home view",
  Grade: "Grid",
  Lista: "List",
  "Animações da interface": "Interface animations",
  "Controles de janela": "Window controls",
  Automático: "Automatic",
  "Sempre exibir": "Always show",
  Ocultar: "Hide",
  "O compositor gerencia a janela.": "The compositor manages the window.",
  "A decoração padrão da plataforma está em uso.":
    "The platform’s default decorations are in use.",
  "A decoração padrão foi mantida para preservar o acesso à janela.":
    "Default decorations were kept to preserve access to the window.",
  "Detecção automática": "Automatic detection",
  "Preferência para a descoberta física futura.":
    "Preference for future hardware discovery.",
  "Exibir desconectados": "Show disconnected devices",
  "Exibir identificados sem suporte": "Show identified unsupported devices",
  "Ordenação dos dispositivos": "Device order",
  "Nome (A–Z)": "Name (A–Z)",
  "Nome (Z–A)": "Name (Z–A)",
  Categoria: "Category",
  "Último acesso": "Last opened",
  "Ordem personalizada": "Custom order",
  "Detectar layout e formato": "Detect layout and form factor",
  "Layout padrão": "Default layout",
  "Formato padrão": "Default form factor",
  ABNT2: "ABNT2",
  "Full Size": "Full Size",
  "Animações da prévia RGB": "RGB preview animations",
  "Fluidez da prévia": "Preview frame rate",
  Econômica: "Economy",
  Equilibrada: "Balanced",
  Alta: "High",
  "A detecção automática é aplicada ao inventário real.":
    "Automatic discovery applies to the system inventory.",
  "A prévia visual será aplicada quando o renderer estiver disponível.":
    "These preferences apply when the visual renderer is available.",
  "Notificar bateria baixa": "Notify on low battery",
  "Limiar padrão": "Default threshold",
  "Conexão e desconexão": "Connect and disconnect",
  "Erros de comunicação": "Communication errors",
  "A política será aplicada à telemetria real. Os dados simulados não geram notificações.":
    "This policy applies to real telemetry. Simulated data sends no notifications.",
  "Exportar configurações": "Export settings",
  "Importar configurações": "Import settings",
  "Registros do aplicativo": "Application logs",
  "Exportar registros": "Export logs",
  "Restaurar padrões": "Restore defaults",
  Exportar: "Export",
  Importar: "Import",
  Consultar: "View",
  Restaurar: "Restore",
  "Configurações exportadas.": "Settings exported.",
  "Configurações importadas.": "Settings imported.",
  "Registros exportados.": "Logs exported.",
  "Preferências restauradas.": "Preferences restored.",
  "O arquivo contém as preferências globais.":
    "The file contains global preferences.",
  "Isso restaura as preferências globais e remove nomes e preferências salvos por modelo. Histórico, registros e preferências individuais de demonstração são preservados.":
    "This restores global preferences and removes names and preferences saved per model. History, logs, and individual demo preferences are preserved.",
  "O arquivo de configurações inclui os nomes personalizados fornecidos por você.":
    "The settings file includes custom names you entered.",
  "Isso restaura as preferências globais e remove nomes personalizados, exceções locais e a ordem personalizada. Histórico e registros são preservados.":
    "This restores global preferences and clears custom names, local overrides, and custom ordering. History and logs are preserved.",
  Confirmar: "Confirm",
  Cancelar: "Cancel",
  Fechar: "Close",
  "Prévia de importação": "Import preview",
  "Preferências alteradas": "Changed preferences",
  "Nenhuma preferência global será alterada.":
    "No global preferences will change.",
  "Campos ignorados": "Ignored fields",
  "Associar ao dispositivo": "Associate with a device",
  "Não importar esta exceção": "Skip this override",
  "Nome original": "Original name",
  "Nome personalizado": "Custom name",
  "Política de bateria": "Battery policy",
  "Representação do teclado": "Keyboard representation",
  "Usar padrão global": "Use global default",
  Personalizar: "Customize",
  Desativar: "Disable",
  "Intervalo de registros": "Log period",
  "Últimas 24 horas": "Last 24 hours",
  "Últimos 7 dias": "Last 7 days",
  "Últimos 30 dias": "Last 30 days",
  "Nenhum registro neste intervalo.": "No logs in this period.",
  "Versão do Alloy Engine": "Alloy Engine version",
  "Ambiente de execução": "Runtime environment",
  Licença: "License",
  Repositório: "Repository",
  Créditos: "Credits",
  "Licença não definida": "License not yet defined",
  "Repositório privado": "Private repository",
  "Bai Jamjuree e ícones Lucide": "Bai Jamjuree and Lucide icons",
  "Carregando configurações…": "Loading settings…",
  "Tentar novamente": "Try again",
  "Não foi possível acessar as preferências locais.":
    "Could not access local preferences.",
  "As preferências mudaram. Selecione o arquivo novamente para gerar uma nova prévia.":
    "Settings have changed. Select the file again to create a new preview.",
  "As preferências mudaram em outra janela. Confira os valores e tente novamente.":
    "Settings changed in another window. Review the values and try again.",
  "O valor ou arquivo informado é inválido.":
    "The supplied value or file is invalid.",
  "Esta versão do Alloy não é compatível com o esquema informado.":
    "This version of Alloy is incompatible with the supplied schema.",
  "As preferências foram gravadas por uma versão mais nova do Alloy Engine e foram preservadas sem alteração. Use essa versão ou consulte “Retorno para versões anteriores” no CHANGELOG.":
    "The preferences were written by a newer version of Alloy Engine and were kept unchanged. Use that version or see “Returning to earlier versions” in the CHANGELOG.",
  "Não foi possível criar o backup das preferências antes de atualizá-las. Nenhuma preferência foi alterada.":
    "Could not back up the preferences before upgrading them. No preference was changed.",
  "Commit não identificado": "Commit not identified",
  "Não foi possível acessar o arquivo selecionado.":
    "Could not access the selected file.",
  "Integração de plataforma indisponível.": "Platform integration unavailable.",
  "Não foi possível concluir a operação.": "Could not complete the operation.",
  "Ativar tema claro": "Switch to light theme",
  "Ativar tema escuro": "Switch to dark theme",
  conectado: "connected",
  conectados: "connected",
  "Mostrar grade": "Show grid",
  "Mostrar lista": "Show list",
  "Visualização dos dispositivos": "Device view",
  "Nenhum dispositivo encontrado.": "No devices found.",
  "Nenhum dispositivo corresponde às preferências de exibição.":
    "No devices match the display preferences.",
  "Serviço de descoberta indisponível.": "Discovery service unavailable.",
  "Monitoramento limitado. Você pode buscar dispositivos manualmente.":
    "Limited monitoring. You can scan for devices manually.",
  "Dispositivo USB": "USB device",
  "Nome e preferências indisponíveis: a unidade não foi reconhecida.":
    "Name and preferences unavailable: the unit was not recognized.",
  "Carregando dispositivos…": "Loading devices…",
  "Dispositivos desconectados estão ocultos.":
    "Disconnected devices are hidden.",
  "Nenhum dispositivo neste cenário.": "No devices in this scenario.",
  "Buscar dispositivos": "Find devices",
  "Não foi possível atualizar o inventário.": "Could not refresh inventory.",
  "Não foi possível carregar os dispositivos.": "Could not load devices.",
  "Falha simulada ao consultar o inventário.": "Simulated inventory failure.",
  "Não foi possível carregar a visualização.": "Could not load the view.",
  "Não foi possível salvar a visualização.": "Could not save the view.",
  "Sem fio": "Wireless",
  Desconectado: "Disconnected",
  Bateria: "Battery",
  "Voltar à Home": "Back to Home",
  "Navegação do dispositivo": "Device navigation",
  Controles: "Controls",
  Equalizador: "Equalizer",
  "Equalizador indisponível nesta etapa.":
    "Equalizer unavailable in this stage.",
  Iluminação: "Lighting",
  "Configurações do dispositivo": "Device settings",
  "Dispositivo indisponível.": "Device unavailable.",
  "Esta visão ainda não foi implementada.":
    "This view hasn’t been implemented yet.",
  "Editar nome": "Edit name",
  "Restaurar nome original": "Restore original name",
  "Use de 1 a 64 caracteres em uma linha.":
    "Use 1 to 64 characters on one line.",
  "Arraste os dispositivos ou use Alt + setas para reordenar.":
    "Drag devices or use Alt + arrow keys to reorder.",
  "Ordem atualizada.": "Order updated.",
  "A alteração não foi aplicada.": "The change was not applied.",
  "O estado mudou. Confira o valor atual e tente novamente.":
    "The device changed. Review the current value and try again.",
  "A alteração foi parcial. Verifique os valores atuais.":
    "The change was partially applied. Check the current values.",
  "Não foi possível confirmar a alteração.":
    "The change could not be confirmed.",
  "Sem permissão para acessar o dispositivo.":
    "Permission to access the device was denied.",
  "Firmware não validado para esta operação.":
    "Firmware unverified for this operation.",
  "Firmware não validado para alterar a memória do headset.":
    "The firmware is not validated for changing the headset memory.",
  "Indisponível nesta sessão.": "Unavailable in this session.",
  Equilíbrio: "Center",
  "Ganho externo acima de 100%.": "External gain exceeds 100%.",
  "Nível de entrada": "Input level",
  "Medição desativada": "Meter disabled",
  "Medição indisponível": "Meter unavailable",
  "Ativar medição": "Start metering",
  "Parar medição": "Stop metering",
  "Aguardando o microfone…": "Waiting for the microphone…",
  "Pico em saturação": "Clipping detected",
  "Último valor": "Last reading",
  Transmissão: "Streaming",
  Noturno: "Night",
  Casa: "Home",
  Torneio: "Tournament",
  "Noise Gate": "Noise Gate",
  "Reduz a captação de ruídos entre as falas.":
    "Reduces background noise when you are not speaking.",
  "Na base": "Docked",
  Desligado: "Off",
  Carregando: "Charging",
  Descarregando: "Discharging",
  "Balanço Game/Chat": "Game/Chat balance",
  Áudio: "Audio",
  "Áudio do sistema": "System audio",
  "Volume Game": "Game volume",
  "Volume Chat": "Chat volume",
  "Ajusta a saída Game no sistema. A roda física é independente.":
    "Adjusts the Game output in the system. The physical wheel is independent.",
  "Ajusta a saída Chat no sistema. A roda física é independente.":
    "Adjusts the Chat output in the system. The physical wheel is independent.",
  "Se as rotas não aparecerem, reabra o Alloy após o áudio estar disponível.":
    "If the routes remain missing, reopen Alloy after audio is available.",
  "Atenua uma saída do sistema preservando a referência da outra.":
    "Attenuates one system output while preserving the other’s reference level.",
  Centralizar: "Center balance",
  "Balanço do sistema": "System balance",
  Experimental: "Experimental",
  Microfone: "Microphone",
  "Entrada do sistema": "System input",
  Sensibilidade: "Sensitivity",
  "Ajusta o ganho da entrada no sistema operacional.":
    "Adjusts input gain in the operating system.",
  "Silenciar microfone": "Mute microphone",
  "O braço do microfone pode silenciar o fone separadamente.":
    "The microphone boom can mute the headset independently.",
  "Ajustes do headset": "Headset adjustments",
  "Retorno de voz": "Sidetone",
  "Valor salvo": "Saved value",
  "O modo ativo difere do modo salvo.":
    "The active mode differs from the saved mode.",
  Conectada: "Connected",
  Identificação: "Identification",
  "Firmware do headset": "Headset firmware",
  "Firmware da base": "Base station firmware",
  Conexão: "Connection",
  "Porta USB": "USB port",
  "ID USB": "USB ID",
  Preferências: "Preferences",
  "Volume dos alertas": "Alert volume",
  "Ajusta os alertas nativos do headset.":
    "Adjusts the headset’s built-in alerts.",
  Carga: "Charge",
  Carregamento: "Charging status",
  "Leitura da bateria": "Battery reading",
  Disponível: "Available",
  Base: "Base station",
  Headset: "Headset",
  "Notificações de bateria": "Battery notifications",
  "Limiar individual": "Device threshold",
  "Efeito desconhecido": "Unknown effect",
  "Cor das teclas": "Key color",
  "Saturação e valor": "Saturation and value",
  Saturação: "Saturation",
  Valor: "Value",
  Matiz: "Hue",
  "Cor selecionada": "Selected color",
  "Use seis dígitos hexadecimais, como #FF0000.":
    "Use six hexadecimal digits, such as #FF0000.",
  "Aplicar cor": "Apply color",
  "Para cima": "Up",
  "Para baixo": "Down",
  Espalhar: "Spread",
  Convergir: "Gather",
  "Para a esquerda": "Left",
  "Para a direita": "Right",
  Vermelho: "Red",
  Amarelo: "Yellow",
  Verde: "Green",
  Azul: "Blue",
  "Leitura da iluminação ainda não disponível nesta versão.":
    "Lighting readout is not available in this version yet.",
  "Formato: #RRGGBB.": "Format: #RRGGBB.",
  Indisponível: "Unavailable",
  Brilho: "Brightness",
  Velocidade: "Speed",
  "Em validação": "Unverified",
  Efeito: "Effect",
  Direção: "Direction",
  "Paleta predefinida": "Preset palette",
  "Iluminação por tecla": "Per-key lighting",
  "Prévia calculada do teclado": "Calculated keyboard preview",
  Apagada: "Off",
  Ligada: "On",
  Fabricante: "Manufacturer",
  Modelo: "Model",
  "Revisão USB": "USB revision",
  Formato: "Format",
  Layout: "Layout",
  "A conexão mudou durante a leitura.":
    "The connection changed during the read.",
  "Outro programa está usando a interface de iluminação.":
    "Another app is using the lighting interface.",
  "Falha de comunicação com o teclado.": "Keyboard communication failed.",
  "Dados da última conexão verificada.":
    "Data from the last verified connection.",
  "Ler novamente": "Read again",
  "Valor bruto": "Raw value",
  "Falha de comunicação durante a alteração.":
    "Communication failed during the change.",
  "O teclado recusou parte da alteração.":
    "The keyboard rejected part of the change.",
  "Níveis liberados": "Released levels",
} as const;

export type Text = keyof typeof english;
export type Locale = "pt-BR" | "en";
export const LocaleContext = createContext<Locale>("pt-BR");

export function useText() {
  const locale = useContext(LocaleContext);
  return (label: Text): string => (locale === "en" ? english[label] : label);
}

const errors: Record<string, Text> = {
  storage_failure: "Não foi possível acessar as preferências locais.",
  stale_revision:
    "As preferências mudaram em outra janela. Confira os valores e tente novamente.",
  invalid_value: "O valor ou arquivo informado é inválido.",
  incompatible_schema:
    "Esta versão do Alloy não é compatível com o esquema informado.",
  newer_database:
    "As preferências foram gravadas por uma versão mais nova do Alloy Engine e foram preservadas sem alteração. Use essa versão ou consulte “Retorno para versões anteriores” no CHANGELOG.",
  backup_failure:
    "Não foi possível criar o backup das preferências antes de atualizá-las. Nenhuma preferência foi alterada.",
  simulation_failure: "Falha simulada ao consultar o inventário.",
  file_failure: "Não foi possível acessar o arquivo selecionado.",
  platform_unavailable: "Integração de plataforma indisponível.",
};

export function errorText(
  reason: unknown,
  fallback: Text = "Não foi possível concluir a operação.",
) {
  return typeof reason === "object" &&
    reason &&
    "code" in reason &&
    typeof reason.code === "string"
    ? (errors[reason.code] ?? fallback)
    : fallback;
}
