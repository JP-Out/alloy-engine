# Changelog

Mudanças do Alloy Engine por release, conforme a [política de release](RELEASE*POLICY.md#6-versionamento). Versões seguem `MAJOR.MINOR.PATCH`, com tag `vX.Y.Z`. Cada release tem as seções _Adicionado_, _Corrigido_, _Incompatibilidades_, _Retorno para versões anteriores_ e _Limitações conhecidas_. Uma seção sem conteúdo diz isso explicitamente.

A seção _Não publicado_ acumula o que já está na `main`. O PR _Prepara a release vX.Y.Z_ a renomeia para `## [X.Y.Z] - AAAA-MM-DD`, e o CI recusa a tag sem essa seção (`npm run version:check`).

## [Não publicado]

### Adicionado

- VATA PRO, só no canal Dev e em demonstração: Iluminação e Configurações com prévia calculada do teclado ABNT2 Full Size, catálogo dos 19 efeitos e preferência de representação do teclado. Nenhuma operação no teclado real.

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
