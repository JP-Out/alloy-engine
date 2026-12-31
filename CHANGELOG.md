# Changelog

Mudanças do Alloy Engine por release, conforme a [política de release](RELEASE_POLICY.md#6-versionamento). Versões seguem `MAJOR.MINOR.PATCH`, com tag `vX.Y.Z`. Cada release tem as seções _Adicionado_, _Corrigido_, _Incompatibilidades_, _Retorno para versões anteriores_ e _Limitações conhecidas_. Uma seção sem conteúdo diz isso explicitamente.

A seção _Não publicado_ acumula o que já está na `main`. O PR _Prepara a release vX.Y.Z_ a renomeia para `## [X.Y.Z] - AAAA-MM-DD`, e o CI recusa a tag sem essa seção (`npm run version:check`).

## [Não publicado]

## [0.6.1] - 2026-12-31

Correções da [0.6.0](#060---2026-12-31), sem função nova. Os mesmos dispositivos.

### Adicionado

Nada nesta versão.

### Corrigido

- Fluidez: o Alloy usa o motor de tela (WebKitGTK) do sistema quando ele é igual ou mais novo que o do pacote, como na 0.5.0. Nas outras máquinas, segue com o do pacote.
- Configurações: o aviso de que Importar, Exportar ou Restaurar deu certo ou falhou aparece na tela. Antes, ficava abaixo da área visível quando o botão estava perto do fim da janela.
- Bibliotecas: `serde_json` 1.0.157, com três correções de segurança na leitura de arquivos JSON.
- GNOME: com a extensão AppIndicator, fechar a janela deixa o Alloy na bandeja. Antes, encerrava.
- GNOME: abrir o Alloy de novo pelo atalho traz a janela minimizada. Quem já tem a 0.6.0 precisa rodar o instalador outra vez para receber o atalho novo.
- Instalação: avisa quando falta a biblioteca `libGLESv2`, sem a qual a janela abre em branco.

### Incompatibilidades

Nenhuma. O banco de preferências continua no schema 10, sem migração, e o acesso aos aparelhos não muda: a atualização não pede a senha.

### Retorno para versões anteriores

- **Para a 0.6.0:** retorno seguro, sem restaurar backup. Encerrar o Alloy e rodar `curl -fsSL https://github.com/JP-Out/alloy-engine/releases/download/v0.6.0/instalar.sh | sh`. O aviso de atualização vai oferecer a 0.6.1 outra vez.

### Limitações conhecidas

- GNOME e KDE foram testados em contêineres, em Wayland e sem os aparelhos. No GNOME, a bandeja depende da extensão AppIndicator; sem ela, fechar a janela encerra o Alloy.
- Valem também as limitações da [0.6.0](#060---2026-12-31).

## [0.6.0] - 2026-12-31

Sexta Stable e a primeira pública, sob a GPL 3.0. Dispositivos suportados: **ASTRO A50 Gen 4**, **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`, e **Logitech G PRO X SUPERLIGHT 2 DEX**, pelo cabo ou pelo receptor.

### Adicionado

- Instalação com um só comando em quase todas as distribuições Linux, sem gerenciador de pacotes. Precisa de glibc 2.39 ou mais nova e de PipeWire.
- Aviso **Atualização pronta** no cabeçalho: o Alloy baixa a versão nova, confere a assinatura e a aplica ao clicar em **Reiniciar e atualizar**. Se ela não abrir, a anterior volta sozinha, com os mesmos ajustes. Em Configurações, Sobre, dá para buscar na hora ou desligar a busca automática.

### Alterado

- O Alloy Engine passa a ser software livre, sob a GPL 3.0. **Sobre** mostra a licença e o endereço do repositório, e o pacote traz as licenças das bibliotecas usadas.
- Mouse DEX: quando a gravação é recusada por bateria baixa, a tela diz esse motivo e que nada foi gravado. Antes, só aparecia "Falha na gravação".

### Corrigido

- O ícone do Alloy fica do tamanho dos outros na bandeja e no menu de aplicativos. Antes, parecia maior que os vizinhos.
- ASTRO A50: pôr o headset no suporte, ou desligá-lo, enquanto o Alloy lê a tela ou os slots, ou antes de enviar uma mudança, não bloqueia mais a base. Se o comando já foi enviado e ficou sem confirmação, o bloqueio continua.
- ASTRO A50: o mesmo vale quando a base responde à leitura com uma recusa ou um dado inválido, em vez de não responder. A Home mostrava "Sem resposta", e o aviso pedia para reconectar a base. Os registros do aplicativo passam a guardar qual pergunta falhou.
- VATA PRO: ao abrir a iluminação, o painel já aparece com os controles do último efeito lido e não muda mais de altura quando a leitura chega, a não ser que o efeito tenha sido trocado fora do Alloy. Na primeira leitura depois da atualização, ele mostra só efeito e brilho, e os outros controles entram abaixo, sem tirar nada do lugar.

### Capacidades físicas liberadas

As mesmas da [0.5.0](#050---2026-12-29). Nenhuma escrita nova nos aparelhos.

### Firmwares validados

Sem mudanças em relação à [0.5.0](#050---2026-12-29).

### Incompatibilidades

- Nenhuma nos dados. O banco de preferências continua no schema 10, sem migração, e o auxiliar do VATA PRO, no protocolo 2.
- Muda o lugar da instalação: o programa fica em `~/.local/share/alloy-engine`, e o acesso aos aparelhos, em `/etc` e `/var/lib/alloy-engine`. Os ajustes pessoais continuam onde estavam. Não há pacote do Arch desta versão nas releases.

### Retorno para versões anteriores

- **Para a 0.5.0:** retorno seguro, sem restaurar backup. Encerrar o Alloy, remover esta instalação (o comando de instalação com `sh -s remover`), instalar o pacote 0.5.0 com `pacman -U` e reconectar os aparelhos.
- **Para versões anteriores à 0.5.0:** valem também as notas da [0.5.0](#050---2026-12-29).

### Instalação, atualização, retorno e remoção

- **Instalar:** com o seu usuário, sem `sudo`: `curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh`. A senha é pedida para o acesso aos aparelhos. Depois, reconecte a base do headset, o teclado e o mouse uma vez.
- **Trocar o pacote do Arch por esta instalação:** encerrar o Alloy pela bandeja (**Sair**), rodar o comando acima e só então `sudo pacman -R alloy-engine`. Os ajustes e o início automático continuam. No Hyprland, troque a linha do início automático pela que aparece em **Copiar linha**, nas Configurações: a antiga chama `alloy-engine` pelo nome, que a sessão pode não encontrar.
- **Atualizar:** desta versão em diante, pelo aviso **Atualização pronta** no próprio Alloy.
- **Remover:** `curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh -s remover`. Os ajustes ficam.

### Limitações conhecidas

- Só Linux x86_64, com glibc 2.39 ou mais nova e PipeWire. Outros sistemas não têm versão.
- Uma atualização que mude o acesso aos aparelhos pede a senha numa janela do sistema. O Hyprland só a mostra com um agente do polkit instalado; sem ele, use o comando de instalação.
- ASTRO A50: as correções da base bloqueada foram testadas só com headset simulado. O equalizador atua só no canal Game, e o headset estala ao trocar de slot, também pelo próprio botão.
- VATA PRO: a cor por tecla vale só no slot 0, os slots 1 e 2 seguem indisponíveis, e o ritmo da prévia é estimado.
- Mouse DEX: parado, o mouse dorme e não responde. Depois de repor o receptor, ele fica em **Sem resposta** até ser mexido. O aviso de bateria baixa ao gravar foi testado só com mouse simulado. Valem também as limitações da [0.4.0](#040---2026-12-27).

## [0.5.0] - 2026-12-29

Quinta Stable, de uso pessoal (_não redistribuir_). Dispositivos suportados: **ASTRO A50 Gen 4**, **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`, e **Logitech G PRO X SUPERLIGHT 2 DEX**, pelo cabo ou pelo receptor.

### Adicionado

- VATA PRO: no efeito **Customizável**, a cor de cada tecla pode ser escolhida na própria prévia, por clique, Ctrl + clique, arraste ou grupo. As mudanças ficam só na prévia até **Gravar no teclado**, que grava tudo de uma vez. Há **Desfazer**, **Descartar** e **Restaurar cores originais**.
- VATA PRO: a prévia mostra a tecla depois do AltGr como **Fn**, como no teclado, e não como uma segunda Super.
- ASTRO A50: o **Balanço Chat/Game** acompanha os botões Game e Chat do headset. Vale o último ajuste: ao apertar um botão, o balanço feito na tela volta ao neutro. Com o headset todo de um lado, a barra trava e diz qual botão apertar.
- Pesquisa nas Configurações: ao digitar, a página mostra só o que combina, já com o controle para mudar. Reconhece outras palavras para a mesma coisa, em português e em inglês, e alcança as Configurações de cada aparelho. **Ctrl+F** leva ao campo.

### Alterado

- Os painéis não pulam mais e nenhum texto pisca enquanto o Alloy lê os aparelhos: os últimos valores ficam à vista, e os novos clareiam no lugar. Ao recarregar, uma roda com o texto aparece na hora; nas leituras automáticas, só se passarem de 0,4 s. Com **Animações da interface** desligada, nada anima, e também nada pula.
- A Home não tem mais o botão de buscar dispositivos ao lado de grade e lista: os aparelhos aparecem sozinhos. Com **Detecção automática** desligada, use F5 ou **Recarregar**, no botão direito. Se a descoberta falhar, o aviso continua oferecendo a busca.
- ASTRO A50: com a base bloqueada por segurança, Controles, Configurações e o Equalizador dizem isso e pedem para reconectar o cabo USB dela. Antes, só aparecia uma falha de leitura.

### Corrigido

- Os painéis das **Configurações** e das telas dos aparelhos ficam no centro da janela. Antes, a lista de categorias e a barra lateral os empurravam para a direita.
- ASTRO A50: com a Stable e o Dev abertos juntos, uma escrita de um deles no headset não deixa mais a base bloqueada no outro até reabrir. O bloqueio de uma escrita interrompida continua.
- ASTRO A50: desligar o headset bem no meio de uma leitura da tela não bloqueia mais a base; conta como headset desligado. Se a própria base não responde, o bloqueio continua.
- Redragon VATA PRO: na iluminação, as setas do teclado trocam a direção e a paleta, e o contorno de foco da direção aparece inteiro.
- Editar dispositivo: uma foto inclinada do teclado não salta mais ao ser ajustada junto da borda.

### Capacidades físicas liberadas

Inclui as da [0.4.0](#040---2026-12-27), mais, no VATA PRO:

- Leitura e gravação da cor de cada tecla no **Customizável** do slot 0, só pelo botão **Gravar no teclado** ([evidência](TESTING.md#ref-082--cor-por-tecla-no-customizável)). Exige o auxiliar desta versão, que o pacote instala.

### Firmwares validados

Sem mudanças em relação à [0.4.0](#040---2026-12-27).

### Incompatibilidades

- Nenhuma. O banco de preferências continua no schema 10, sem migração, e o auxiliar do VATA PRO, no protocolo 2, com uma operação a mais, a das cores.

### Retorno para versões anteriores

- **Para a 0.4.0:** retorno seguro com `pacman -U` do pacote 0.4.0, sem restaurar backup. O pacman também repõe o auxiliar anterior do teclado. A 0.4.0 não lê nem muda a cor por tecla e ignora `vata-keys-original.json`. As cores gravadas permanecem no teclado: para as originais, use **Restaurar cores originais** e **Gravar no teclado** antes de voltar.
- **Para versões anteriores à 0.4.0:** valem também as notas da [0.4.0](#040---2026-12-27).

### Instalação, atualização, retorno e remoção

- **Atualizar da 0.4.0:** encerrar a Stable pela bandeja (**Sair**), conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.5.0-1-x86_64.pkg.tar.zst`. Nenhum aparelho precisa ser reconectado: as regras de acesso são as mesmas.
- **Retornar e remover:** como na 0.4.0, com as notas acima.

### Limitações conhecidas

- VATA PRO: a cor por tecla foi testada no teclado com o canal Dev. A Stable usa o mesmo código, mas só gravou em teclado simulado. Gravação interrompida no meio e gravação sem confirmação foram testadas só com teclado simulado.
- VATA PRO: a cor por tecla vale só no slot 0, os slots 1 e 2 seguem indisponíveis, e o ritmo da prévia é estimado. Na primeira visita à iluminação, o painel ainda muda de altura quando a leitura chega.
- ASTRO A50: o equalizador atua só no canal Game. O headset estala ao trocar de slot, também pelo próprio botão. A causa dos bloqueios de segurança da base é desconhecida.
- Mouse DEX: parado, o mouse dorme e não responde. Depois de repor o receptor, ele fica em **Sem resposta** até ser mexido, e a carga volta em segundos.
- Mouse DEX: valem também as limitações da [0.4.0](#040---2026-12-27).
- VATA PRO: no teclado real, as setas na direção foram conferidas só a olho: a luz mudou de sentido a cada seta, mas a leitura automática não comprovou a mudança ([registro](TESTING.md#setas-na-direção-no-vata-real-29122026)). Na paleta, foram testadas só com teclado simulado.
- A 0.5.0 foi testada fora do GitHub, com as mesmas verificações do CI, que está desativado ([exceção](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable)).
- Sem atualizador automático nem assinatura dos artefatos.

## [0.4.0] - 2026-12-27

Quarta Stable, de uso pessoal (_não redistribuir_). Dispositivos suportados: **ASTRO A50 Gen 4**, **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`, e, novo nesta versão, **Logitech G PRO X SUPERLIGHT 2 DEX**, pelo cabo ou pelo receptor.

### Adicionado

- **Logitech G PRO X SUPERLIGHT 2 DEX**, pelo cabo ou pelo receptor: identificação, bateria, níveis de DPI, LOD e taxa. O ajuste vale na hora, e **Gravar no mouse** guarda os cinco níveis, os LODs e a taxa na memória do mouse, com backup antes e releitura depois. O pacote instala a regra de acesso, restrita à interface de controle: depois de instalar, reconecte o receptor e o cabo do mouse. No canal Dev, exige `ALLOY_DEX_READ=read-only`, `ALLOY_DEX_ADJUST=enabled` e `ALLOY_DEX_SAVE=enabled`.
- Botões de minimizar, maximizar e fechar no próprio cabeçalho, no lugar da barra do sistema, em ambientes com gerenciador de janelas. O cabeçalho move a janela, e dois cliques maximizam ou restauram. No Hyprland nada muda, e em ambiente não reconhecido a barra do sistema continua.

### Alterado

- A interface ganhou movimento: cards que entram, reagem ao cursor e deslizam entre grade e lista, telas que avançam e recuam, listas, chaves e janelas animadas. **Animações da interface**, em Configurações → Aparência, desliga tudo, e desligada nada é animado, para poupar o processador.
- ASTRO A50: o balanço agora tem **Chat à esquerda e Game à direita**, e se chama **Balanço Chat/Game**. O número segue a mesma ordem: em **75 / 25**, 75 é o Chat. Só a tela muda; os volumes e o headset funcionam como antes.
- O ícone do Alloy na bandeja do sistema passa de azul para branco. O ícone do aplicativo continua azul.

### Corrigido

- O aviso de **bateria baixa**, em todos os aparelhos, só aparece depois de três leituras baixas ao longo de pelo menos cinco minutos. Antes, uma única leitura bastava, e uma oscilação da carga informada podia gerar um aviso falso ou repetido.
- ASTRO A50: ao ligar o computador, o Alloy não avisa mais que o headset **não está respondendo** antes de terminar de abrir. A leitura começa sozinha assim que ele fica pronto. O mouse DEX também espera, em vez de aparecer em uso por outro aplicativo.
- Encerrar a Waybar, ou outra barra, com o Alloy na bandeja não abre mais a janela dele. O ícone volta junto com a barra.
- O ícone da bandeja aparece logo que **Minimizar para a bandeja** é escolhido. Depois de **Iniciar minimizado**, ele podia não aparecer até a barra ser reiniciada.
- Configurações: o leitor de tela lê os dados de **Sobre**, cada rótulo com o seu valor.
- O contorno de foco só aparece ao navegar com Tab ou Shift+Tab. Antes, surgia também com o mouse, como ao cancelar **Editar dispositivo**, e ao apertar outras teclas.
- ASTRO A50: sem o USB da base, Controles e Equalizador mostram o ícone de desconexão ao lado de **Desconectado**, e a linha **Headset** das Configurações mostra **Desconectado** em vez de **Sem resposta**. O mouse DEX usa os mesmos textos e o mesmo aviso.

### Capacidades físicas liberadas

Inclui as da [0.3.0](#030---2026-12-25), mais, no mouse DEX:

- Leitura de versões, bateria, cinco níveis de DPI, LOD e taxa ([evidência](TESTING.md#resultado-no-aparelho--25122026)).
- Ajuste ao vivo de DPI, LOD e taxa, sem tocar na memória do mouse ([evidência](TESTING.md#ajuste-ao-vivo-no-aparelho--26122026)).
- Gravação dos cinco níveis, dos LODs e da taxa da conexão em uso, só no perfil 1 e só pelo botão **Gravar no mouse** ([evidência](TESTING.md#gravação-no-aparelho--26122026)).

### Firmwares validados

- ASTRO A50: sem mudanças (base `40372.43`, fone `39964.43`).
- VATA PRO: sem mudanças (revisão USB `0105`, `0c45:5004`).
- Mouse DEX: revisão USB `3703` no cabo (`046d:c0a0`), com MPM `37.03.0007` e BL2 `38.03.0007`; revisão `1404` no receptor (`046d:c54d`), com firmware `07.02.B0011`. Outras revisões USB ficam sem acesso, e a gravação exige também essas versões.

### Incompatibilidades

- O número do **Balanço Chat/Game** aparece na ordem inversa da 0.3.0: o que era **25 / 75** agora é **75 / 25**. O som não muda.
- O banco de preferências continua no schema 10, sem migração, e o auxiliar do VATA PRO, no protocolo 2.

### Retorno para versões anteriores

- **Para a 0.3.0:** retorno seguro com `pacman -U` do pacote 0.3.0, sem restaurar backup. O schema e os tipos de preferência são os mesmos. A 0.3.0 não acessa o mouse real, ignora os registros de `dex-recovery/` e respeita um bloqueio de conexão deixado pela 0.4.0. O pacman remove a regra `72-alloy-engine-dex.rules`; reconecte o receptor e o cabo do mouse para o acesso acabar. O que foi gravado no mouse permanece nele.
- **Para versões anteriores à 0.3.0:** valem também as notas da [0.3.0](#030---2026-12-25).

### Instalação, atualização, retorno e remoção

- **Atualizar da 0.3.0:** encerrar a Stable pela bandeja (**Sair**), conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.4.0-1-x86_64.pkg.tar.zst`. Reconectar o receptor e o cabo do mouse uma vez para a regra nova valer. O headset e o teclado não precisam ser reconectados.
- **Retornar e remover:** como na 0.3.0, com as notas acima.

### Limitações conhecidas

- Mouse DEX: só o perfil 1, e só se for o único habilitado. Botões, macros e firmware ficam fora. O ajuste ao vivo vale até o mouse voltar sozinho aos valores gravados, depois de minutos parado, ao religar ou ao trocar de conexão. A carga informada pelo próprio mouse oscila dezenas de pontos em minutos.
- Mouse DEX: enquanto não for reconectado depois da atualização, ele aparece com **Sem resposta** pelo cabo e não aparece pelo receptor.
- Mouse DEX: no aparelho, o ajuste e a gravação foram testados com o canal Dev, e a leitura, também com a Stable. A Stable usa o mesmo código, mas só gravou em mouse simulado.
- Mouse DEX: gravação interrompida no meio e recusa por carga baixa foram testadas só com mouse simulado. Depois de uma gravação sem confirmação, o Alloy não envia mais nada ao mouse até ele ser reconectado.
- ASTRO A50: o equalizador atua só no canal Game. O headset estala ao trocar de slot, também pelo próprio botão. A causa dos bloqueios de segurança da base é desconhecida.
- VATA PRO: a cor por tecla do **Customizável** e os slots 1 e 2 seguem indisponíveis, e o ritmo da prévia é estimado.
- Os botões da janela foram testados com os gerenciadores de janelas do GNOME, do KDE e do Xfce, sem os ambientes completos.
- A 0.4.0 foi testada fora do GitHub, com as mesmas verificações do CI, que está desativado ([exceção](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable)).
- Sem atualizador automático nem assinatura dos artefatos.

## [0.3.0] - 2026-12-25

Terceira Stable, de uso pessoal (_não redistribuir_). Dispositivos suportados: **ASTRO A50 Gen 4** e **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`.

### Adicionado

- ASTRO A50: **Balanço Game/Chat** disponível, sem o selo Experimental. Abaixa o volume do sistema de uma das saídas do headset, Game ou Chat, sem mexer na outra nem gravar no headset. Ao fechar o Alloy, o volume abaixado volta, se não tiver sido mudado fora dele. Se o Alloy cair, volta quando ele abrir de novo.
- ASTRO A50: nos 20 segundos depois de conectar a base, o Alloy mostra **Conectando…** em vez de **Sem resposta**. Na Home, **Sem Fio** só aparece com o headset conectado.
- ASTRO A50: abrir o Equalizador já lê os três slots do headset. **Ler memória** só aparece se a leitura falhar.
- ASTRO A50: Retorno de voz, Noise Gate e Volume dos alertas são gravados sozinhos no headset, 5 segundos depois da última mudança. Com um slot alterado, nada é gravado sozinho e o ajuste vai junto com **Gravar slot**. Se o headset for desligado antes da gravação e voltar com o ajuste ainda ativo, a espera recomeça. O estado aparece ao lado do título, em Controles e em Configurações.
- ASTRO A50: um clique em um preset o toca no headset, sem gravar. **Encerrar prévia**, sair da tela ou fechar o Alloy devolve o slot como estava; **Aplicar ao slot** fica com o preset. Se a conexão cair durante a prévia, **Restaurar slot** devolve as bandas.
- ASTRO A50: um clique no cartão do slot o ativa no headset e abre suas bandas no editor, que também acompanha a troca pelo botão do headset. **Aplicar ao slot** usa o slot em uso.
- ASTRO A50: menu em cada slot do headset, com **Ativar slot** e **Renomear slot** (o nome fica só no Alloy), e **Aplicar ao slot** no menu dos presets.
- ASTRO A50: edição do slot em uso em tempo real, com os estados **Em uso**, **Não gravado**, **Gravando…** e **Gravado**. **Gravar slot** vale para o slot selecionado e só pede confirmação quando o headset também gravaria outros ajustes pendentes, listados no diálogo. Ajustes e outros slots aparecem numa lista única, que diz o que será gravado e o que pode ser gravado junto.
- VATA PRO: a lista traz os 19 efeitos do teclado, cada um com seus controles de brilho, velocidade, direção e cor. A cor por tecla do **Customizável** continua indisponível.
- VATA PRO: a paleta do **Surmount** pode ser escolhida. A amostra mostra a cor com o teclado parado e a cor ao digitar, e a prévia passa de uma à outra com as teclas apertadas na janela em foco. Precisa do auxiliar desta versão.
- VATA PRO: na **Corrida das Sombras**, brilho, velocidade, direção e o interruptor da iluminação podem ser alterados.
- VATA PRO: a prévia mostra o movimento de mais 15 efeitos, com a cor, o brilho, a velocidade e a direção escolhidos. **Reativo**, **Ondular** e **Reativo (horizontal)** respondem às teclas apertadas com a janela em foco. O ritmo é estimado. **Customizável** continua **Sem prévia**.
- VATA PRO: com o Spectrum, a prévia percorre as cores do efeito no ritmo da velocidade escolhida. Segue **Animações da prévia RGB** e **Fluidez da prévia** e para quando a tela não está à vista.
- VATA PRO: a prévia do teclado esmaece ao ligar e apagar, passa de uma cor à outra sem salto e acompanha o brilho. Segue **Animações da prévia RGB** e o movimento reduzido.
- Teclados: a prévia pode ser desenhada em ABNT2, ANSI ou ISO, nos formatos Full Size, TKL, 75%, 65% e 60%. A escolha muda só o desenho.
- Teclados: **Destacar teclas pressionadas**, nas Preferências do teclado. Com a opção ligada, a tecla pressionada acende na prévia por 2 s e esmaece. Vem desligada, só funciona com a janela do Alloy em foco e não guarda o que é digitado.
- ASTRO A50: **Meus presets** mostra "Nenhum preset personalizado" quando a lista está vazia.
- VATA PRO: a lista de efeitos se divide em colunas quando passa de sete, com **←** e **→** para trocar de coluna.
- **Editar dispositivo**, nas Configurações do headset e do teclado: o botão de paleta substitui o lápis e reúne o nome e a aparência, com prévia. São 70 desenhos Alloy Core, em sete acabamentos, com ou sem fio; o headset pode ter ou não microfone, e o teclado, bloco numérico. A escolha aparece na Home e nas Configurações e não muda nada no aparelho.
- ASTRO A50: quando uma falha de comunicação bloqueia a base, o motivo fica em **Registros do aplicativo**, nas Configurações.
- **Imagem personalizada**, em **Editar dispositivo**: usa uma imagem PNG, JPEG ou WebP, selecionada ou arrastada, no lugar do desenho. O Alloy guarda uma cópia própria, sem os dados de localização da foto, e não altera o arquivo original.
- Enquadramento da **Imagem personalizada**: escala, rotação e posição, com prévia do recorte. A roda do mouse sobre a foto muda a escala. O mesmo ajuste vale na Home e nas Configurações.
- Configurações: **Iniciar com o sistema** e **Iniciar minimizado** passam a funcionar no Alloy instalado. No Hyprland que não lê a pasta de início automático, **Copiar linha** entrega o comando para colar uma vez na configuração dele.
- **Notificações do sistema**, também com a janela oculta: bateria baixa, conexão e desconexão, e erros de comunicação. Cada tipo tem o seu interruptor nas Configurações. Bateria baixa tem um limiar padrão, que cada aparelho pode seguir, trocar ou desativar.
- Nome, layout, formato e notificações de bateria podem ser mudados também nos aparelhos que não informam número de série, como o A50 e o VATA PRO. A escolha vale para o modelo. O nome escolhido aparece em todas as telas.
- ASTRO A50: estado e bateria continuam atualizados com o Equalizador aberto. Quando a saída padrão do sistema é o canal Chat, o Equalizador avisa que só atua no canal Game.
- ASTRO A50: no Equalizador, Ctrl+Z faz o mesmo que o botão **Desfazer**. Duplicar um preset sugere o nome **Cópia de** seguido do original.
- Os botões Voltar e Avançar do mouse percorrem as telas visitadas, e Esc volta à Home.
- Menu de contexto e dicas próprios do Alloy, no lugar dos nativos. Botões e imagens não abrem mais o menu de navegador.

### Alterado

- VATA PRO: brilho e velocidade aparecem em porcentagem. No Spectrum e no Sólido, o controle de brilho não chega mais a zero, e apagar é só pelo interruptor.
- ASTRO A50: a medição do microfone liga e desliga pelo interruptor **Nível de entrada**.
- O cabeçalho é o mesmo em todas as telas dos aparelhos: título à esquerda, estado e bateria à direita. O topo das Configurações dos aparelhos também foi unificado.
- Os textos de estado dos aparelhos foram padronizados, e a identificação mostra só o que foi lido ou vem do catálogo do modelo.
- Na Home, a foto de um aparelho desconectado fica esmaecida.
- VATA PRO: os painéis das Configurações ficam lado a lado, e a prévia da iluminação tem menos avisos.
- Listas suspensas, ícones de botões selecionados e cores dos botões de confirmação seguem um só padrão. O ícone da bandeja ficou um pouco menor.

### Corrigido

- ASTRO A50: **Volume Game**, **Volume Chat**, **Balanço Game/Chat** e **Sensibilidade do microfone** voltam sozinhos quando a base é conectada com o Alloy aberto. Antes ficavam em "—" até reabrir o Alloy, inclusive na v0.2.0.
- ASTRO A50: trocar de slot logo depois de voltar à janela do Alloy não falha mais por uma leitura vencida. Se o slot tiver mudado pelo botão do headset, a tela diz isso.
- ASTRO A50: tocar, encerrar ou aplicar um preset muda o som do headset no máximo duas vezes, em vez de até seis, e em menos tempo. Numa comparação às cegas no headset, essas trocas estalaram menos do que antes nas cinco rodadas. O estalo não some: o próprio headset estala ao trocar de slot pelo botão.
- VATA PRO: em **Lâmina Veloz** e **Vulto do Espectro**, os botões de direção estavam trocados em relação ao teclado. Na prévia, Lâmina Veloz mostra as fileiras de baixo no sentido contrário ao das de cima.
- VATA PRO: o bloco numérico da prévia segue o teclado real, com o **0** largo e só a tecla de ponto, que acende ao ser pressionada.
- ASTRO A50: no Equalizador, Ctrl+Z funciona também com Home, End ou uma seta pressionada em um campo de texto.
- ASTRO A50: o Equalizador não sobrepõe mais bandas, valores e controles na janela estreita.
- ASTRO A50: em duas colunas, o editor e os presets têm a mesma altura, e a visão ficou mais estreita em telas grandes. A quantidade de presets não desloca mais a memória do headset.
- A foto de um periférico não fica mais em branco em algumas aberturas do aplicativo. Se ela não carregar, ou se o periférico não tiver foto, aparece **Imagem indisponível**. A falha fica nos registros do aplicativo.
- **Recarregar** mantém a tela atual, em vez de voltar à Home.
- ASTRO A50: **Desfazer** some depois de **Restaurar**, quando não há mais o que desfazer.
- Configurações: a roda do mouse rola a página em qualquer ponto da tela, e a seção em destaque acompanha a leitura.
- Esc não acende mais o contorno de foco no último botão clicado.

### Removido

- As três ilustrações provisórias dos periféricos, substituídas pelos desenhos Alloy Core.
- ASTRO A50: seletor **Inspecionar**, **Slot de destino**, aplicação e renomeação temporárias e o aceite de riscos da gravação.
- Configurações: a opção **Controles de janela**, em **Aparência**. O Alloy segue o ambiente: no Hyprland, a janela não tem barra de título nem botão de fechar; nos outros ambientes, a barra do sistema continua. A escolha salva antes deixa de ter efeito.

### Capacidades físicas liberadas

Inclui as da [0.2.0](#020---2026-12-12), mais:

- ASTRO A50: balanço Game/Chat pelo volume do sistema ([evidência](TESTING.md#ref-018-e-ref-047--balanço-e-equalizador-por-canal)); prévia de preset, sem gravar ([evidência](TESTING.md#ref-060--ouvir-o-preset-com-um-clique)); gravação automática de Retorno de voz, Noise Gate e Volume dos alertas ([evidência](TESTING.md#ref-058--gravar-os-ajustes-do-headset-sozinho)).
- VATA PRO: seleção dos 19 efeitos, com brilho, velocidade, direção e cor global onde o efeito tem o controle, e a paleta do **Surmount**, sempre no slot 0, pelo auxiliar e só na revisão `0105` ([evidência dos efeitos](TESTING.md#ref-037-e-ref-041--efeitos-do-vata-pro) e [da paleta](TESTING.md#paleta-do-surmount)).

### Firmwares validados

- ASTRO A50: sem mudanças (base `40372.43`, fone `39964.43`).
- VATA PRO: sem mudanças (revisão USB `0105`, `0c45:5004`).

### Incompatibilidades

- O banco de preferências passa do schema 4 ao 10 na primeira abertura, com cópia automática em `backups/`.
- O auxiliar do VATA PRO continua no protocolo 2, mas um auxiliar da 0.2.0 recusa a troca de direção e a paleta do **Surmount**. O pacote atualiza o auxiliar da Stable; o do Dev é instalado à parte.
- O pacote passa a depender de `wayland`.

### Retorno para versões anteriores

- O banco de preferências passa ao schema 10. Uma versão anterior o recusa e o preserva; a cópia anterior à migração fica em `backups/`.
- Um JSON exportado com um layout ou formato de teclado novo não é importado por versões anteriores.
- **Para a 0.2.0:** exige restaurar a cópia `preferences-v4-*.sqlite3`, conforme o [procedimento](RELEASE_POLICY.md#retorno-a-uma-versão-anterior). Perdem-se as alterações feitas depois da atualização: presets criados, mudados ou excluídos, nomes, aparência, imagens e demais preferências. Para levar um preset, exporte-o antes em `.astroeq`. O que foi gravado no headset e no teclado permanece neles. Antes, desligue **Iniciar com o sistema** e apague a linha colada no Hyprland, se houver: a 0.2.0 não conhece `--autostart`. As imagens importadas ficam em `device-images/`, sem uso.

### Instalação, atualização, retorno e remoção

- **Atualizar da 0.2.0:** encerrar a Stable pela bandeja (**Sair**), conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.3.0-1-x86_64.pkg.tar.zst`. Não é preciso reconectar os aparelhos: as regras udev não mudaram.
- **Iniciar com o sistema:** ligar a chave nas Configurações. No Hyprland que não lê a pasta de início automático, usar **Copiar linha** e colar no fim do arquivo, fora de qualquer bloco.
- **Retornar e remover:** como na 0.2.0, com as notas acima.

### Limitações conhecidas

- O mouse Logitech DEX não faz parte desta versão.
- ASTRO A50: o equalizador atua só no canal Game. O headset estala ao trocar de slot, também pelo próprio botão. A causa dos bloqueios de segurança da base é desconhecida; o motivo agora fica registrado. A volta do áudio ao religar a base não foi testada em outra porta USB nem com o headset desligado.
- VATA PRO: a cor por tecla do **Customizável** e os slots 1 e 2 seguem indisponíveis. A persistência de cada campo no flash não foi caracterizada, e o ritmo da prévia é estimado.
- A 0.3.0 foi testada fora do GitHub, com as mesmas verificações do CI, que estava desativado ([exceção](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable)).
- Sem atualizador automático nem assinatura dos artefatos.

## [0.2.0] - 2026-12-12

Segunda Stable, de uso pessoal (_não redistribuir_). Dispositivos suportados: **ASTRO A50 Gen 4**, sem mudanças, e **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`.

### Adicionado

- VATA PRO na Stable, sem variáveis: Iluminação e Configurações com a leitura real do teclado (efeito, brilho, velocidade, direção bruta e cor), prévia calculada do teclado ABNT2 Full Size e representação do teclado por dispositivo.
- Escritas validadas por ação explícita, só no slot 0, com releitura: seleção de Spectrum, Sólido, Corrida das Sombras e Customizável; brilho 0–5 no Spectrum e no Sólido, e 4–5 na Passagem Dupla; velocidade 0–5 no Spectrum; e cor global do Sólido. O interruptor funciona no Spectrum e no Sólido, com bloqueio dos demais controles quando a iluminação está apagada.
- Identidade do teclado por revisão, interfaces e descritor. Antes de cada escrita, o estado lido é conferido pelo digest. Há registro `pending` durável em `vata-recovery/` (raiz de segurança comum) e quarentena da conexão após um desfecho não confirmado.
- Auxiliar `setgid alloy-hid` (`/usr/lib/alloy-engine/alloy-hid-helper`), nunca root, com gramática fixa (protocolo 2), sessão local ativa, endurecimento do processo, limites de frequência, serialização entre canais e bloqueio próprio da conexão em `/run/alloy-hid`.
- Grupo de sistema `alloy-hid` sem membros (`sysusers`), `/run/alloy-hid` (`tmpfiles`) e regra udev `71-alloy-engine-vata.rules` restrita à interface 01 do teclado, sem `uaccess`. O script de instalação resolve o GID no sistema de destino.

### Capacidades físicas liberadas

Inclui as da [0.1.0](#010---2026-12-11), sem mudanças, mais:

- Leitura da iluminação do VATA PRO (`03` e `05`) pelo auxiliar.
- As escritas acima, todas pelo auxiliar e só na revisão `0105`. Evidências: leitura real da 07.4, gates 1 a 6 da 07.5 e bancada da velocidade em [TESTING.md](TESTING.md#vata-pro--escritas-e-acesso-definitivo-075).

### Firmwares validados

- ASTRO A50: sem mudanças (base `40372.43`, fone `39964.43`).
- VATA PRO: revisão USB `0105` (`0c45:5004`), com o descritor da interface 01 conferido. Outras revisões são recusadas pela identidade, pelo auxiliar e pela regra udev.

### Corrigido

- Bloqueio do auxiliar mantido sem desfecho registrado e na reenumeração do hidraw (revisão de segurança da 07.5). Auxiliares anteriores a essa correção (protocolo 1) não são aceitos.
- Prévia de cores neutras (branco e cinza) sem matiz falso.

### Incompatibilidades

- O auxiliar do pacote usa o protocolo 2: auxiliares de bancada da 07.5 (protocolo 1) são recusados pela 0.2.0 e precisam ser reinstalados a partir do mesmo commit.
- O banco de preferências continua no schema 4, sem migração.

### Retorno para versões anteriores

- Avaliado até a **0.1.0**: retorno seguro com `pacman -U` do pacote 0.1.0, sem restaurar backup (mesmo schema e mesmos tipos de preferência). A 0.1.0 não acessa o VATA e ignora `vata-recovery/` e `vata-restore.json`. O pacman remove o auxiliar, a configuração e a regra 71. Ficam o grupo `alloy-hid`, sem membros, e `/run/alloy-hid` até o boot. Reconecte o teclado para o nó voltar a `root:root 0600`.

### Instalação, atualização, retorno e remoção

- **Atualizar da 0.1.0:** encerrar a Stable pela bandeja (**Sair**), conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.2.0-1-x86_64.pkg.tar.zst`. Reconectar o teclado uma vez para a regra 71 valer. Preferências, presets e registros são preservados.
- **Bancada do Dev da 07.5:** depois de instalar, `scripts/vata-helper-dev.sh adopt` (como root) retira de `/etc` as cópias idênticas às do pacote. `install` troca o auxiliar do Dev por um do protocolo atual. Nenhum dos dois apaga `/run/alloy-hid`.
- **Retornar e remover:** como na 0.1.0, com as notas acima. `pacman -Qkk` aponta permissão e GID diferentes no auxiliar, por projeto ([detalhes](RELEASE_POLICY.md#auxiliar-do-vata-pro-no-pacote-076)).

### Limitações conhecidas

- VATA PRO: direção, paleta, Customizável por tecla, os demais efeitos e níveis e os slots 1 e 2 seguem indisponíveis. A persistência de cada campo no flash não foi caracterizada.
- A fidelidade de cor depende de uma porta USB com alimentação suficiente: na porta original, misturas apareciam vermelhas.
- Qualquer usuário com sessão local ativa no `seat0` pode executar o auxiliar dentro dos domínios e limites. Outro programa aberto como root no mesmo nó (OpenRGB, por exemplo) só é excluído de forma cooperativa.
- As demais limitações da 0.1.0 continuam valendo: autostart, notificações reais, atualizador e assinatura dos artefatos.

## [0.1.0] - 2026-12-11

Primeira Stable, de uso pessoal (_não redistribuir_, sem licença de redistribuição). Dispositivo suportado: **ASTRO A50 Gen 4**.

### Adicionado

- Canais Stable (`com.alloyengine.desktop`) e Dev (`com.alloyengine.desktop.dev`) com dados, instância única e bandeja próprios, e raiz de segurança física comum aos dois (`~/.local/state/alloy-engine/hardware/`).
- Home, navegação e Configurações globais (tema claro/escuro, grade/lista, ordem, renomeação, importação e exportação das preferências, política de janela e bandeja, catálogos pt-BR e en).
- Inventário real passivo por udev, com A50 e VATA identificados, sem acesso nem controle do VATA.
- ASTRO A50 Gen 4, sem variáveis nem consentimento inicial: leitura HID de firmware e bateria, Retorno de voz, Noise Gate e alertas, ganhos e mute de Game, Chat e microfone pelo PipeWire, medidor de nível, e a memória do EQ.
- Equalizador de cinco bandas com Q12 exato, cinco presets de fábrica, biblioteca local, modos Básico e Avançado, histórico e intercâmbio `.astroeq` (confirmado no Command Center para quatro presets de fábrica e um local).
- Leitura, ativação, aplicação volátil, renomeação elegível e restauração da memória do EQ, e **Gravar no headset** (`SAVE_VALUES`), com releitura, backup durável e registro `pending` antes de cada escrita, quarentena em respostas ambíguas e aceite de riscos por operação.
- Regra udev `70-alloy-engine.rules` no pacote (`uaccess`, somente a interface 06 da base do ASTRO), sem ACL manual.
- Backup do banco de preferências antes de cada migração, em `backups/preferences-v<schema>-<UTC>.sqlite3`.
- Versão, commit e canal na linha _Versão do Alloy Engine_ de **Configurações › Sobre**.
- Pacote Arch `alloy-engine-0.1.0-1-x86_64.pkg.tar.zst`, `.desktop`, ícones da marca 03B e `NOTICE`.

### Capacidades físicas liberadas

Perfil da release, por canal compilado. Cada escrita é uma ação explícita do usuário. Nada é reaplicado na abertura, na reconexão nem no encerramento. Evidências em [TESTING.md](TESTING.md#gates-por-capacidade-física).

- Leitura HID (firmware, bateria, estado do fone), do medidor e da memória do EQ.
- Retorno de voz (Sidetone), Noise Gate e alertas.
- Ganhos e mute de Game, Chat e microfone.
- Escrita volátil do EQ e gravação persistente do EQ no headset.

### Firmwares validados

- Base ASTRO A50 Gen 4: `40372.43`. Fone: `39964.43`. As escritas nativas e as do EQ exigem esse par, relido antes de cada escrita. Outras versões ficam somente em leitura, com o motivo na interface.

### Corrigido

- Primeira release: não há correções em relação a uma versão anterior.

### Incompatibilidades

- Primeira release: nenhuma. O banco de preferências usa o schema 4. Nenhum dado de execuções de desenvolvimento é migrado: a primeira Stable começa com perfil limpo e os dados anteriores são preservados como backup (D6).

### Compatibilidade dos dados

- Uma versão futura migra o banco em sequência, depois do backup. Um banco de versão superior é recusado com `newer_database` e preservado intacto. Não há downgrade silencioso.
- Registros de recuperação e quarentenas ficam na raiz de segurança comum e são lidos por qualquer canal. Um registro desconhecido recusa as operações físicas.
- Presets do EQ são separados por canal. A cópia entre canais é pela exportação e importação `.astroeq`.

### Retorno para versões anteriores

- Primeira release: não há versão anterior para retornar. Procedimento geral em [Retorno a uma versão anterior](RELEASE_POLICY.md#retorno-a-uma-versão-anterior).

### Instalação, atualização, retorno e remoção

- **Instalar:** conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.1.0-1-x86_64.pkg.tar.zst`. Reconectar a base uma vez para a regra udev valer. Abrir pelo Rofi, sem root. Na primeira instalação, preparar antes o perfil limpo e a importação dos registros de segurança ([RELEASE_POLICY.md §2 e §8](RELEASE_POLICY.md#perfis-existentes-e-primeira-stable-d6)).
- **Atualizar:** encerrar a Stable pela bandeja (**Sair**) e executar `sudo pacman -U` com o novo pacote. Preferências e presets são preservados.
- **Retornar:** instalar o pacote anterior (cache do pacman ou GitHub Releases) e, se necessário, restaurar o backup de `backups/`, conforme a política.
- **Remover:** `sudo pacman -R alloy-engine`. Dados pessoais e a raiz de segurança permanecem. Apagar registros de recuperação só conforme a [retenção](DATA_MODEL.md#retenção-dos-registros-do-eq).

### Limitações conhecidas

- O balanço de áudio (Experimental) fica fora da Stable e aparece bloqueado com motivo.
- Redragon VATA PRO, Logitech DEX e outros dispositivos não fazem parte desta release. O VATA é só identificado. DEX permanece suspenso.
- A curva do EQ é calculada, sem medição do DSP. A renomeação de slots com bytes opacos após o terminador continua bloqueada. Brilho, desligamento automático, Dolby e campos fora do `SAVE_VALUES` não são cobertos.
- O acesso HID vem da regra udev do pacote. Depois de instalar, reconecte a base uma vez; o pacote não executa `udevadm`.
- **Iniciar com o sistema** e **Iniciar minimizado** estão indisponíveis: o autostart não foi implementado e o pacote não instala entrada XDG. Na sessão Hyprland de referência, `xdg-desktop-autostart.target` está inativo, e o Hyprland usa o próprio `exec`.
- Sem notificações reais de bateria, atualizador automático ou verificação de versões por rede.
- Release privada, sem assinatura dos artefatos.
