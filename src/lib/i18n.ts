import { createContext, useContext } from "react";

const english = {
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
  "Resposta calculada": "Calculated response",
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
  "Isso restaura as preferências globais. Histórico, registros e preferências individuais de demonstração são preservados.":
    "This restores global preferences. History, logs, and individual demo preferences are preserved.",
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
  "Dados de demonstração": "Demo data",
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
  "Dispositivo não suportado": "Unsupported device",
  "Identificação inconclusiva": "Unconfirmed identity",
  "Sem permissão de acesso": "Access permission missing",
  "Base USB conectada": "USB base connected",
  "Layout e formato seguem o padrão global.":
    "Layout and format follow the global default.",
  "Nome e preferências individuais indisponíveis: a unidade não informa um identificador único.":
    "Name and individual preferences unavailable: the unit reports no unique identifier.",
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
  "Conexão desconhecida": "Unknown connection",
  Bateria: "Battery",
  "Falha ao ler a bateria": "Battery reading failed",
  "Bateria indisponível": "Battery unavailable",
  "Bateria desconhecida": "Battery status unknown",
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
  "A leitura do dispositivo falhou.": "Could not read the device.",
  "Carregando dados do headset…": "Loading headset data…",
  "Sem permissão para acessar o dispositivo.":
    "Permission to access the device is missing.",
  "A identidade da conexão ainda não foi confirmada.":
    "The connection identity is not confirmed.",
  "A operação ainda aguarda validação.":
    "This operation is awaiting validation.",
  "Firmware não validado para esta operação.":
    "The firmware is not validated for this operation.",
  "Firmware não validado para alterar a memória do headset.":
    "The firmware is not validated for changing the headset memory.",
  "Bloqueado pela segurança física.": "Blocked by physical safety.",
  "Indisponível nesta sessão.": "Unavailable in this session.",
  Equilíbrio: "Center",
  "Ganho externo acima de 100%.": "External gain above 100%.",
  "Nível de entrada": "Input level",
  "Medição desativada": "Meter disabled",
  "Medição indisponível": "Meter unavailable",
  "Ativar medição": "Start metering",
  "Parar medição": "Stop metering",
  "Aguardando o microfone…": "Waiting for the microphone…",
  "Microfone em uso pelo medidor": "Meter is using the microphone",
  "Pico em saturação": "Clipping detected",
  "Não disponível": "Unavailable",
  "Último valor": "Last reading",
  Transmissão: "Streaming",
  Noturno: "Night",
  Casa: "Home",
  Torneio: "Tournament",
  "Noise Gate": "Noise Gate",
  "Reduz a captação de ruídos entre as falas.":
    "Reduces background noise when you are not speaking.",
  "Ligado · Fora da base": "On · Undocked",
  "Na base": "Docked",
  Desligado: "Off",
  Desconhecido: "Unknown",
  Carregando: "Charging",
  Descarregando: "Discharging",
  "Sem indicação": "Not reported",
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
  "Balanço desativado após ajuste externo de volume.":
    "Balance reset after an external volume change.",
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
  "Conectada · Modo PC": "Connected · PC mode",
  Identificação: "Identification",
  "Firmware do headset": "Headset firmware",
  "Firmware da base": "Base station firmware",
  Conexão: "Connection",
  "USB na base · Rádio no headset": "USB base station · Wireless headset",
  "Porta USB": "USB port",
  "ID USB": "USB ID",
  "Número de série do headset": "Headset serial number",
  Preferências: "Preferences",
  "Volume dos alertas": "Alert volume",
  "Ajusta os alertas nativos do headset.":
    "Adjusts the headset’s built-in alerts.",
  Carga: "Charge",
  Carregamento: "Charging",
  "Leitura da bateria": "Battery reading",
  Disponível: "Available",
  Base: "Base station",
  Headset: "Headset",
  "Notificações de bateria": "Battery notifications",
  "Limiar individual": "Device threshold",
  "O envio está suspenso pela preferência global.":
    "Delivery is suspended by the global setting.",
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
  "Estado da iluminação desconhecido": "Lighting state unknown",
  "Estado desconhecido": "Unknown state",
  "Sem leitura do teclado nesta versão. O layout permanece neutro.":
    "The keyboard is not read in this version. The layout stays neutral.",
  "Formato: #RRGGBB.": "Format: #RRGGBB.",
  "A prévia ainda não desenha o par escolhido e usa ABNT2 Full Size.":
    "The preview cannot draw the chosen pair yet and uses ABNT2 Full Size.",
  Indisponível: "Unavailable",
  "Fabricante, modelo e layout vêm do catálogo do Alloy. ID e revisão USB só aparecem quando lidos do dispositivo.":
    "Manufacturer, model and layout come from the Alloy catalog. USB ID and revision only appear when read from the device.",
  Brilho: "Brightness",
  Velocidade: "Speed",
  "Sentido físico em validação": "Physical direction under validation",
  "Em validação": "Under validation",
  "Editor indisponível": "Editor unavailable",
  "Cor em validação para este efeito.":
    "Color under validation for this effect.",
  Efeito: "Effect",
  Direção: "Direction",
  "Paleta predefinida": "Preset palette",
  "Iluminação por tecla": "Per-key lighting",
  "Prévia calculada do teclado": "Calculated keyboard preview",
  Apagada: "Off",
  "Sem modelo visual": "No visual model",
  Ligada: "On",
  "Sobre a prévia do teclado": "About the keyboard preview",
  "Sem modelo visual para este efeito. O layout permanece neutro.":
    "No visual model for this effect. The layout stays neutral.",
  "Prévia calculada a partir dos parâmetros. Não mostra o estado instantâneo do teclado nem confirma o comportamento físico.":
    "Preview calculated from the parameters. It does not show the keyboard’s instantaneous state or confirm its physical behavior.",
  Fabricante: "Manufacturer",
  Modelo: "Model",
  "Revisão USB": "USB revision",
  Formato: "Format",
  Layout: "Layout",
  "Define só o desenho da prévia. Não altera o teclado, o layout do sistema nem as configurações do firmware.":
    "Only sets how the preview is drawn. It does not change the keyboard, the system layout or the firmware settings.",
  "O teclado não respondeu à leitura.":
    "The keyboard did not answer the reading.",
  "O teclado foi desconectado durante a leitura.":
    "The keyboard was disconnected during the reading.",
  "Sem permissão de acesso à interface de iluminação.":
    "No permission to access the lighting interface.",
  "Resposta inesperada do teclado. Nenhum valor foi exibido.":
    "Unexpected keyboard response. No value was shown.",
  "Slot ativo desconhecido. Nenhum valor foi exibido.":
    "Unknown active slot. No value was shown.",
  "A conexão mudou durante a leitura.":
    "The connection changed during the reading.",
  "Outro programa está usando a interface de iluminação.":
    "Another program is using the lighting interface.",
  "Falha de comunicação com o teclado.":
    "Communication with the keyboard failed.",
  "Identificação inconclusiva. A leitura não é permitida.":
    "Inconclusive identification. Reading is not allowed.",
  "Revisão USB incompatível com a unidade validada. A leitura não é permitida.":
    "USB revision differs from the validated unit. Reading is not allowed.",
  "Interface USB incompatível com a unidade validada. A leitura não é permitida.":
    "USB interface differs from the validated unit. Reading is not allowed.",
  "Descritor HID incompatível com a unidade validada. A leitura não é permitida.":
    "HID descriptor differs from the validated unit. Reading is not allowed.",
  "Sem permissão de acesso à interface de iluminação. A leitura física aguarda aprovação.":
    "No permission to access the lighting interface. Physical reading awaits approval.",
  "Mais de uma unidade compatível conectada. A leitura fica suspensa até restar uma.":
    "More than one compatible unit is connected. Reading is suspended until only one remains.",
  "Leitura da iluminação não habilitada nesta versão.":
    "Lighting reading is not enabled in this version.",
  "Segurança física indisponível. A leitura foi recusada.":
    "Physical safety is unavailable. The reading was refused.",
  "O teclado está em uso por outra instância do Alloy Engine.":
    "The keyboard is in use by another Alloy Engine instance.",
  "Iluminação ainda não lida.": "Lighting not read yet.",
  "Lendo a iluminação…": "Reading the lighting…",
  "Leitura simulada com a evidência de bancada (Dev). Não é o estado do teclado.":
    "Reading simulated from bench evidence (Dev). It is not the keyboard state.",
  "Unidade verificada pela revisão USB, pela interface 01 e pelo descritor da coleção de fabricante ff1c:0092.":
    "Unit verified by USB revision, interface 01 and the descriptor of vendor collection ff1c:0092.",
  "Mais de uma unidade compatível conectada, sem atributo que as distinga.":
    "More than one compatible unit is connected, with no attribute that tells them apart.",
  "Dados da última conexão verificada.":
    "Data from the last verified connection.",
  "Identificação inconclusiva ou incompatível com a unidade validada.":
    "Identification inconclusive or different from the validated unit.",
  "Ler novamente": "Read again",
  "Leitura em validação": "Reading under validation",
  "Valor bruto": "Raw value",
  "Fora do domínio documentado": "Outside the documented range",
  "Somente leitura nesta versão. A alteração da iluminação ainda não está disponível.":
    "Read-only in this version. Changing the lighting is not available yet.",
  "Prévia calculada a partir da leitura. Não reproduz a animação nem o estado instantâneo do teclado.":
    "Preview calculated from the reading. It does not reproduce the animation or the keyboard’s instantaneous state.",
  "Uma alteração não foi confirmada. Leitura e alteração ficam bloqueadas até reconectar o teclado.":
    "A change was not confirmed. Reading and changes are blocked until the keyboard is reconnected.",
  "O estado atual do teclado não pôde ser lido. Nada foi enviado.":
    "The current keyboard state could not be read. Nothing was sent.",
  "O teclado mudou desde a última leitura. Nada foi enviado; a iluminação será lida novamente.":
    "The keyboard changed since the last reading. Nothing was sent; the lighting will be read again.",
  "Alteração disponível só no perfil 1 do teclado. Nada foi enviado.":
    "Changes are only available on keyboard profile 1. Nothing was sent.",
  "Efeito atual sem evidência de alteração. Nada foi enviado.":
    "The current effect has no change evidence. Nothing was sent.",
  "Alteração não liberada para este efeito. Nada foi enviado.":
    "This change is not released for this effect. Nothing was sent.",
  "Valor não liberado para este efeito. Nada foi enviado.":
    "This value is not released for this effect. Nothing was sent.",
  "O teclado já está com esse valor. Nada foi enviado.":
    "The keyboard already has this value. Nothing was sent.",
  "Modo de cor sem evidência de alteração. Nada foi enviado.":
    "The color mode has no change evidence. Nothing was sent.",
  "A unidade não corresponde à identidade validada. Nada foi enviado.":
    "The unit does not match the validated identity. Nothing was sent.",
  "Dispositivo indisponível. Nada foi enviado.":
    "Device unavailable. Nothing was sent.",
  "Mais de uma unidade compatível conectada. Nada foi enviado.":
    "More than one compatible unit is connected. Nothing was sent.",
  "Outra operação está usando o teclado. Nada foi enviado.":
    "Another operation is using the keyboard. Nothing was sent.",
  "Limite de alterações atingido. Aguarde alguns instantes. Nada foi enviado.":
    "Change limit reached. Wait a moment. Nothing was sent.",
  "O acesso ao teclado exige uma sessão local ativa. Nada foi enviado.":
    "Keyboard access requires an active local session. Nothing was sent.",
  "O auxiliar de acesso recusou o ambiente de execução. Nada foi enviado.":
    "The access helper refused its execution environment. Nothing was sent.",
  "Pedido inválido para o auxiliar de acesso. Nada foi enviado.":
    "Invalid request for the access helper. Nothing was sent.",
  "A iluminação está desligada. Religue para alterar. Nada foi enviado.":
    "The lighting is off. Turn it back on to make changes. Nothing was sent.",
  "Sem brilho anterior confirmado para religar. Escolha um nível de brilho.":
    "No confirmed previous brightness to turn back on. Choose a brightness level.",
  "Segurança física indisponível. Nada foi enviado.":
    "Physical safety is unavailable. Nothing was sent.",
  "O teclado está em uso por outra instância do Alloy Engine. Nada foi enviado.":
    "The keyboard is in use by another Alloy Engine instance. Nothing was sent.",
  "Uma alteração anterior não foi confirmada. Reconecte o teclado para continuar.":
    "A previous change was not confirmed. Reconnect the keyboard to continue.",
  "O registro de segurança da alteração não pôde ser gravado. Nada foi enviado.":
    "The safety record of the change could not be written. Nothing was sent.",
  "O auxiliar de acesso ao teclado não está instalado. Nada foi enviado.":
    "The keyboard access helper is not installed. Nothing was sent.",
  "Outra alteração ainda está em andamento. Nada foi enviado.":
    "Another change is still in progress. Nothing was sent.",
  "Falha de comunicação durante a alteração.":
    "Communication failed during the change.",
  "Resposta inesperada do teclado durante a alteração.":
    "Unexpected keyboard response during the change.",
  "O teclado recusou parte da alteração.":
    "The keyboard rejected part of the change.",
  "A releitura após a alteração falhou.":
    "Reading back after the change failed.",
  "A releitura não corresponde à alteração pedida.":
    "The readback does not match the requested change.",
  "A alteração foi interrompida.": "The change was interrupted.",
  "Aplicando a alteração no teclado…": "Applying the change to the keyboard…",
  "Alteração simulada e confirmada pelo transporte falso (Dev). O teclado não foi alterado.":
    "Change simulated and confirmed by the fake transport (Dev). The keyboard was not changed.",
  "Alteração confirmada pela releitura do teclado.":
    "Change confirmed by reading the keyboard back.",
  "As alterações são gravadas no teclado e podem continuar valendo depois de desconectá-lo.":
    "Changes are written to the keyboard and may persist after it is disconnected.",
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
