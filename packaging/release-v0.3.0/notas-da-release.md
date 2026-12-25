> **Uso pessoal, não redistribuir.** Release no repositório privado; sem licença de redistribuição. Dispositivos suportados: **ASTRO A50 Gen 4** e **Redragon VATA PRO K580RGB-PRO ABNT2** (revisão `0105`).

- **Tag:** `v0.3.0` · **Commit:** `623aebbf332c639f3ce13dee1c70b6dd2c954dd2`
- **Pacote:** `alloy-engine-0.3.0-1-x86_64.pkg.tar.zst` (5.410.861 bytes)
- **SHA256:** `b18708b2f6963ee7ad24b965ae3b798e5433abb70b458209f748656fbdd7ee2b` (veja `SHA256SUMS`)
- **Dependências de execução:** `cairo dbus gdk-pixbuf2 glib2 glibc gtk3 libayatana-appindicator libgcc libpipewire libsoup3 sqlite systemd-libs wayland webkit2gtk-4.1`
- **Firmware validado:** ASTRO base `40372.43` com fone `39964.43`; VATA PRO revisão USB `0105` (`0c45:5004`).
- **Compilação:** duas compilações da tag em chroot limpo, com os 63 itens do pacote idênticos em tipo, modo, dono e conteúdo. `.PKGINFO` e `.BUILDINFO` só diferem na data; o `.MTREE` não foi comparado.
- **Aceite:** três logins reais do início automático e dez conferências no sistema real com o candidato `f48ab79`, anterior à janela sem barra no Hyprland. Com o pacote da tag: conferência em sessão isolada, atualização da 0.2.0 e volta em chroot, instalação com `pacman -U` e conferência da versão e da janela no sistema real. Os testes do CI passaram fora do GitHub (registro em TESTING.md).

## Instalação

```
sha256sum -c SHA256SUMS
sudo pacman -U alloy-engine-0.3.0-1-x86_64.pkg.tar.zst
```

Encerre a Stable pela bandeja (**Sair**) antes de atualizar.

Terceira Stable, de uso pessoal (_não redistribuir_). Dispositivos suportados: **ASTRO A50 Gen 4** e **Redragon VATA PRO K580RGB-PRO ABNT2**, revisão `0105`.

## Adicionado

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

## Alterado

- VATA PRO: brilho e velocidade aparecem em porcentagem. No Spectrum e no Sólido, o controle de brilho não chega mais a zero, e apagar é só pelo interruptor.
- ASTRO A50: a medição do microfone liga e desliga pelo interruptor **Nível de entrada**.
- O cabeçalho é o mesmo em todas as telas dos aparelhos: título à esquerda, estado e bateria à direita. O topo das Configurações dos aparelhos também foi unificado.
- Os textos de estado dos aparelhos foram padronizados, e a identificação mostra só o que foi lido ou vem do catálogo do modelo.
- Na Home, a foto de um aparelho desconectado fica esmaecida.
- VATA PRO: os painéis das Configurações ficam lado a lado, e a prévia da iluminação tem menos avisos.
- Listas suspensas, ícones de botões selecionados e cores dos botões de confirmação seguem um só padrão. O ícone da bandeja ficou um pouco menor.

## Corrigido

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

## Removido

- As três ilustrações provisórias dos periféricos, substituídas pelos desenhos Alloy Core.
- ASTRO A50: seletor **Inspecionar**, **Slot de destino**, aplicação e renomeação temporárias e o aceite de riscos da gravação.
- Configurações: a opção **Controles de janela**, em **Aparência**. O Alloy segue o ambiente: no Hyprland, a janela não tem barra de título nem botão de fechar; nos outros ambientes, a barra do sistema continua. A escolha salva antes deixa de ter efeito.

## Capacidades físicas liberadas

Inclui as da [0.2.0](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/CHANGELOG.md#020---2026-12-12), mais:

- ASTRO A50: balanço Game/Chat pelo volume do sistema ([evidência](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/TESTING.md#ref-018-e-ref-047--balanço-e-equalizador-por-canal)); prévia de preset, sem gravar ([evidência](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/TESTING.md#ref-060--ouvir-o-preset-com-um-clique)); gravação automática de Retorno de voz, Noise Gate e Volume dos alertas ([evidência](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/TESTING.md#ref-058--gravar-os-ajustes-do-headset-sozinho)).
- VATA PRO: seleção dos 19 efeitos, com brilho, velocidade, direção e cor global onde o efeito tem o controle, e a paleta do **Surmount**, sempre no slot 0, pelo auxiliar e só na revisão `0105` ([evidência dos efeitos](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/TESTING.md#ref-037-e-ref-041--efeitos-do-vata-pro) e [da paleta](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/TESTING.md#paleta-do-surmount)).

## Firmwares validados

- ASTRO A50: sem mudanças (base `40372.43`, fone `39964.43`).
- VATA PRO: sem mudanças (revisão USB `0105`, `0c45:5004`).

## Incompatibilidades

- O banco de preferências passa do schema 4 ao 10 na primeira abertura, com cópia automática em `backups/`.
- O auxiliar do VATA PRO continua no protocolo 2, mas um auxiliar da 0.2.0 recusa a troca de direção e a paleta do **Surmount**. O pacote atualiza o auxiliar da Stable; o do Dev é instalado à parte.
- O pacote passa a depender de `wayland`.

## Retorno para versões anteriores

- O banco de preferências passa ao schema 10. Uma versão anterior o recusa e o preserva; a cópia anterior à migração fica em `backups/`.
- Um JSON exportado com um layout ou formato de teclado novo não é importado por versões anteriores.
- **Para a 0.2.0:** exige restaurar a cópia `preferences-v4-*.sqlite3`, conforme o [procedimento](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/RELEASE_POLICY.md#retorno-a-uma-versão-anterior). Perdem-se as alterações feitas depois da atualização: presets criados, mudados ou excluídos, nomes, aparência, imagens e demais preferências. Para levar um preset, exporte-o antes em `.astroeq`. O que foi gravado no headset e no teclado permanece neles. Antes, desligue **Iniciar com o sistema** e apague a linha colada no Hyprland, se houver: a 0.2.0 não conhece `--autostart`. As imagens importadas ficam em `device-images/`, sem uso.

## Instalação, atualização, retorno e remoção

- **Atualizar da 0.2.0:** encerrar a Stable pela bandeja (**Sair**), conferir o `SHA256SUMS` e executar `sudo pacman -U alloy-engine-0.3.0-1-x86_64.pkg.tar.zst`. Não é preciso reconectar os aparelhos: as regras udev não mudaram.
- **Iniciar com o sistema:** ligar a chave nas Configurações. No Hyprland que não lê a pasta de início automático, usar **Copiar linha** e colar no fim do arquivo, fora de qualquer bloco.
- **Retornar e remover:** como na 0.2.0, com as notas acima.

## Limitações conhecidas

- O mouse Logitech DEX não faz parte desta versão.
- ASTRO A50: o equalizador atua só no canal Game. O headset estala ao trocar de slot, também pelo próprio botão. A causa dos bloqueios de segurança da base é desconhecida; o motivo agora fica registrado. A volta do áudio ao religar a base não foi testada em outra porta USB nem com o headset desligado.
- VATA PRO: a cor por tecla do **Customizável** e os slots 1 e 2 seguem indisponíveis. A persistência de cada campo no flash não foi caracterizada, e o ritmo da prévia é estimado.
- A 0.3.0 foi testada fora do GitHub, com as mesmas verificações do CI, que estava desativado ([exceção](https://github.com/JP-Out/alloy-engine/blob/v0.3.0/RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable)).
- Sem atualizador automático nem assinatura dos artefatos.
