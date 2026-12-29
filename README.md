# Alloy Engine

Aplicativo desktop para centralizar a identificação, a leitura e os ajustes de periféricos, com suporte declarado por modelo, revisão e transporte. Primeiro alvo: Arch Linux/Hyprland. Stack escolhida: Tauri 2, Rust, React/TypeScript, Tailwind/shadcn, Lucide e SQLite. No Linux, a Home abre com descoberta passiva de A50 e VATA PRO, grade/lista e tema persistentes. O modo de demonstração é explícito. Configurações globais têm sete categorias, suporte a português e inglês, filtros de inventário, intercâmbio JSON e registros locais. A personalização de nomes exige identidade persistente.

## Escopo corrente

Home (grade/lista), configurações globais, ASTRO A50 Gen 4 PC/Xbox, Redragon VATA PRO K580RGB-PRO ABNT2 e Logitech G PRO X SUPERLIGHT 2 DEX. Identidade visual 03B. Priorizar integração simulada e leitura; habilitar escrita somente por gate de evidência. **No DEX, a Stable lê, ajusta ao vivo e grava na memória só pelo botão "Gravar no mouse". No canal Dev, a leitura exige `ALLOY_DEX_READ=read-only`, e o ajuste, também `ALLOY_DEX_ADJUST=enabled`; a gravação, ainda `ALLOY_DEX_SAVE=enabled`.** Sem perfis globais, atualização de firmware, macros ou serviços em segundo plano independentes neste MVP.

## Desenvolvimento local

No Arch Linux, os pacotes de sistema usados são `rustup`, `nodejs`, `npm`, `base-devel`, `pkgconf`, `webkit2gtk-4.1`, `gtk3` e `sqlite`. A bandeja Linux usa biblioteca AppIndicator compatível e um host StatusNotifier da sessão. Instale somente os pacotes ausentes com aprovação para a transação local. A integração Linux também requer `systemd-libs` (libudev), `libpipewire` e cabeçalhos PipeWire/SPA, além de Clang/libclang durante o build. Confira com `pkg-config --modversion libudev libpipewire-0.3 libspa-0.2`. O `npm test` também executa `git` (2.32 ou mais recente) e `python3`, usados pelo classificador do CI. O arquivo `rust-toolchain.toml` fixa Rust, rustfmt e Clippy. `package.json` registra a versão de Node/npm e as dependências diretas. A resolução transitiva fica em `Cargo.lock` e `package-lock.json`. Use a ferramenta de pacotes da distribuição para as dependências nativas e execute os comandos do aplicativo como usuário comum. [Pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/)

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
npm ci
npm run tauri dev
```

Conjunto validado no Arch x86_64 com Hyprland 0.57.2:

| Camada | Versões |
| --- | --- |
| Toolchain | Rust e Cargo 1.100.1, Node.js 26.13.1, npm 12.2.0 |
| Desktop | Tauri, API JS e CLI 2.13.0, WRY 0.58.2, GTK crate 0.19.0, WebKitGTK 2.54.3 |
| Interface | React 19.3.1, TypeScript 6.0.3, Vite 8.4.1, Tailwind 4.3.5, Lucide 1.87.0, Bai Jamjuree via Fontsource 5.3.0 |
| Descoberta Linux | udev 0.9.3/libudev 262, pipewire-rs 0.10.1/PipeWire 1.6.12, rustix 1.1.6, sha2 0.11.3, uuid 1.29.3 |
| Contratos e dados | Serde 1.0.229, ts-rs 12.0.1, rusqlite 0.43.0, SQLite do sistema 3.54.1 |

Nesta máquina, o navegador nativo foi instalado com o rustup e suas dependências de sistema. O pacote WebKitGTK veio do Arch Linux Archive, com a assinatura verificada e instalação pelo Pacman usando o banco local. Nenhuma atualização geral foi aplicada.

`npm run tauri dev` abre o canal **Alloy Engine Dev** (`com.alloyengine.desktop.dev`), com distintivo `DEV` e perfil próprio. Para o ciclo de desenvolvimento com a configuração Stable, use `npm run tauri dev -- --channel stable`.

Para gerar e executar os binários locais de release no Linux:

| Canal | Build | Execução |
| --- | --- | --- |
| Stable (`com.alloyengine.desktop`) | `npm run tauri build -- --no-bundle` ou `npm run build:stable` | `./target/release/alloy-engine` |
| Dev (`com.alloyengine.desktop.dev`) | `npm run build:dev` | `./target/channel-dev/release/alloy-engine` |

`npm run tauri dev` compila o Dev em `target/channel-dev/debug/`. Com `CARGO_TARGET_DIR` definido, a Stable usa esse diretório e o Dev, `<CARGO_TARGET_DIR>/channel-dev`.

Os dois podem ficar abertos ao mesmo tempo, com dados, WebKit, bandeja e classe de janela separados. Cada canal tem uma única instância por usuário: abrir de novo traz a janela existente para a frente, inclusive da bandeja. O canal vem só da configuração compilada; não há variável que o altere. A Stable instalada vem somente de uma release versionada. Canais, pacote e versões seguem a [política de release](RELEASE_POLICY.md#identificação-do-canal).

No primeiro `tauri dev`, a CLI 2.13 pode baixar um auxiliar GStreamer para o cache de ferramentas, com validação de hash feita pela própria CLI. A fundação usa a WebView local e mantém o protocolo de arquivos Tauri desativado.

O Vite de desenvolvimento escuta em `127.0.0.1:1420` e pode ser recarregado manualmente. A WebView de release usa os arquivos locais empacotados. Em Linux, as preferências e os registros são gravados em `preferences.sqlite3` no diretório de dados local de `com.alloyengine.desktop` resolvido pelo Tauri. Use um diretório `XDG_DATA_HOME` descartável para ensaios de persistência sem afetar o perfil usual.

```sh
cargo fmt --all -- --check
cargo test --locked -p alloy-core
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
npm run contracts:check
npm test
npm run typecheck
npm run lint
npm run format:check
npm run build
```

A execução padrão no Linux usa o inventário do sistema. **Recarregar**, ou F5, reconcilia metadados passivos, inclusive quando a preferência de inclusão automática estiver desativada. Falha de descoberta aparece na Home, com **Buscar dispositivos**. A base USB do A50 pode estar presente enquanto o estado do fone continua desconhecido.

O ASTRO publica ganho e mute confirmados pelo PipeWire em modo real. A leitura HID pode ser habilitada com `ALLOY_ASTRO_HID_READ=read-only` em uma execução autorizada com a ACL específica da interface 06. Os gates de escrita e captura têm validação independente. [Capacidades do ASTRO](ASTRO_A50.md#etapa-051--matriz-de-evidências) · [Procedimentos e resultados](TESTING.md#etapa-051--integração-física-do-astro)

Com `ALLOY_ASTRO_EQ_WRITE=enabled`, o opt-in `ALLOY_ASTRO_EQ_SAVE=enabled` libera **Gravar no headset** na memória do equalizador e, com `ALLOY_ASTRO_HID_NATIVE=enabled`, a gravação automática do Retorno de voz, do Noise Gate e do Volume dos alertas. A gravação persistente só é enviada para a base `40372.43` e o fone `39964.43`, depois da confirmação dos riscos, das verificações de pendências e do registro privado da intenção. [Gravação integrada](TESTING.md#integração-da-gravação-persistente-no-alloy)

O opt-in adicional `ALLOY_ASTRO_HID_NATIVE=enabled` libera Sidetone, Noise Gate e volume dos alertas na mesma execução com acesso HID autorizado. Cada gesto concluído altera somente o valor ativo e depende de confirmação por releitura. A execução padrão inicia sem esse opt-in. A regra udev permanece uma configuração opcional do ambiente, sob autorização própria.

No inventário real, `ALLOY_ASTRO_AUDIO_WRITE=enabled` habilita volumes Game e Chat, sensibilidade e mute do microfone e balanço para a execução atual. A escrita PipeWire é independente do HID e depende de gesto explícito e confirmação dos valores na instância verificada.

`ALLOY_ASTRO_METER=enabled` disponibiliza o interruptor **Nível de entrada** nos Controles do ASTRO quando o microfone verificado está disponível. Ligá-lo inicia captura local de nível e clipping. A captura termina ao desativar, sair da tela, abrir Configurações, perder visibilidade ou foco, silenciar ou perder a fonte. A aplicação não grava nem transmite amostras.

Para ver o checkout atual em demonstração no canal Dev, use `npm run preview`. Ele mostra o último commit e o que a branch muda, compila o Dev e abre o app com um perfil descartável em `$XDG_CACHE_HOME/alloy-engine-preview` (padrão `~/.cache/`). Funcionamento e limites:

- Não troca de branch, não altera arquivos e preserva alterações locais e não rastreadas. Alterações rastreadas não commitadas entram na compilação e são avisadas. Para ver outro PR, use um worktree próprio (`npm run preview -- 17` imprime os comandos) ou faça o checkout você mesmo.
- O ambiente do app é montado do zero: toda variável `ALLOY_*` herdada é descartada e `ALLOY_SIMULATION_SCENARIO=present` é fixo. Nenhuma habilitação física chega ao preview, e não há como escolher outro cenário por este comando.
- `--fresh` só apaga o perfil de preview, e apenas se ele tiver o marcador criado pelo script, o nome esperado e não for um link. Em qualquer dúvida, recusa. Stable e Dev têm perfis próprios, que o preview não usa.
- `--no-build` reaproveita o binário somente se o registro da compilação (commit e hash das alterações rastreadas) bater com o estado atual. Caso contrário, recusa e pede a compilação. Arquivos não rastreados não entram nesse registro.
- Limite: o preview ainda é o canal Dev e divide com ele a instância única do usuário. Com o Dev aberto, o preview ativa a janela existente em vez de abrir outra. Feche o Dev antes. Não há empacotamento Dev nem workflow para isso.

Para iniciar em demonstração, use `ALLOY_SIMULATION_SCENARIO=present npm run tauri dev`. Até a 06.6.3, o release Stable aceita a mesma variável. Depois dela, a simulação de dispositivos fica restrita ao canal Dev ([política de release](RELEASE_POLICY.md#stable-e-development-abertas-ao-mesmo-tempo)). Os cenários são `present`, `absent`, `unavailable`, `communication_failure` e `failure`. Valor inválido entra em falha simulada. Nesse modo, os workers udev e PipeWire ficam desligados. Use um perfil XDG descartável para ensaios que gravem preferências. [Validação e gates](TESTING.md#integração-linux--etapa-04)

Alterações nos DTOs do núcleo pedem `npm run contracts:generate` e revisão do TypeScript gerado. O núcleo pode ser testado sem GTK, WebKitGTK ou hardware. Consulte [PROGRESS.md](PROGRESS.md) para continuidade.

## Pacote Arch Linux

A Stable é distribuída por um pacote pacman gerado a partir de um commit ou tag, em chroot limpo (requer `devtools`):

```sh
packaging/arch/make-source.sh <tag-ou-commit> <diretório-de-build>   # origem identificada e PKGBUILD com sha256sums
cd <diretório-de-build> && makechrootpkg -c -r <chroot>               # chroot criado com mkarchroot
sudo pacman -U alloy-engine-0.5.0-1-x86_64.pkg.tar.zst                # instalação, por decisão do responsável
```

### Instalar e atualizar pelo nome

`packaging/arch/repositorio.sh` cria um repositório do pacman em `/srv/alloy-engine`, com o pacote de uma release, e o declara no `pacman.conf`. Ele precisa do `github-cli` autenticado numa conta com acesso ao projeto. Rode como usuário comum: o script pede o `sudo`.

```sh
packaging/arch/repositorio.sh configurar   # uma vez, com a última release
sudo pacman -Syu alloy-engine              # instala junto com a atualização do sistema

packaging/arch/repositorio.sh atualizar    # quando sair uma versão nova
sudo pacman -Syu                           # traz a versão nova com o sistema
```

Uma versão só entra no repositório por esse comando; o `-Syu` sozinho não consulta o GitHub. `atualizar 0.4.0` oferece uma versão anterior e mostra como voltar a ela, `estado` diz o que está configurado, e `remover` desfaz tudo sem desinstalar o Alloy. Em outro computador com Arch, clone o projeto e siga os mesmos passos. Sem o `gh`, use `--de <pasta>`, com o pacote e o `SHA256SUMS` da release. Um pacote refeito com a mesma versão pede apagar antes o antigo de `/var/cache/pacman/pkg/`, senão o pacman acusa soma errada e para.

Se o `pacman -Syu` parar dizendo que não encontrou `alloy-engine.db`, a pasta sumiu ou está vazia. Rode `atualizar` para refazê-la ou `remover` para tirar o repositório. Sem o projeto à mão, apague do `/etc/pacman.conf` o bloco entre `# >>>` e `# <<<`. [Regras e limites](RELEASE_POLICY.md#repositório-local-do-pacman)

Detalhes, dependências e limites em [RELEASE_POLICY.md](RELEASE_POLICY.md#5-empacotamento-inicial-para-arch-linux). O pacote instala a regra udev validada (`/usr/lib/udev/rules.d/70-alloy-engine.rules`), que concede acesso só ao hidraw da interface 06 do ASTRO A50 ao usuário da sessão ativa. Desde a 0.2.0, ele também instala o auxiliar `setgid alloy-hid` do VATA PRO (`/usr/lib/alloy-engine/alloy-hid-helper`), o grupo `alloy-hid` sem membros (`sysusers`), `/run/alloy-hid` (`tmpfiles`) e a regra `71-alloy-engine-vata.rules`, restrita à interface 01 do teclado e sem `uaccess`. A partir da 0.4.0, instala também a `72-alloy-engine-dex.rules`, que concede acesso só à interface de controle do mouse DEX e do receptor dele. Depois de instalar, reconecte o cabo USB da base, do teclado e do mouse, e o receptor. Para reverter, remova o pacote e reconecte todos ([detalhes](RELEASE_POLICY.md#4-capacidades-físicas-na-stable) e [auxiliar do VATA PRO no pacote](RELEASE_POLICY.md#auxiliar-do-vata-pro-no-pacote-076)).

## Fluxo de desenvolvimento

1. Após a integração e a autorização da etapa anterior, atualize sua `main` com `git pull --ff-only` e crie uma branch com nome semântico, como `feat/etapa-03-configuracoes`, `fix/descricao-do-defeito` ou `chore/github-ci`. Use commits que descrevam a alteração, por exemplo `Corrige a restauração da visualização da Home`.
2. Abra um PR contra `main` quando a entrega estiver revisável. Preencha o [template](.github/pull_request_template.md) com resultados reais, critérios de aceite, limitações e capturas quando pertinentes. Envie os ajustes de revisão na própria branch.
3. Faça merge manual pelo PR após `rust-core`, `frontend` e `desktop-linux` passarem e a revisão independente estar registrada. Se o plano oferecer proteção para repositórios privados, exija o PR e os três checks, sem configurar um quórum obrigatório de revisores. Caso contrário, aplique os mesmos requisitos como política manual e preserve `main` de pushes diretos. Deixe a próxima etapa pendente de autorização após o merge.
4. Um merge não gera release. A preparação, a tag, o pacote e a publicação de uma Stable seguem a [política de release](RELEASE_POLICY.md#7-fluxo-de-desenvolvimento-e-publicação).

O [workflow do GitHub Actions](.github/workflows/ci.yml) executa em Ubuntu 24.04, em PRs para `main` e pushes decorrentes da integração. Verifica formatação Rust e do frontend, Clippy, testes de núcleo, workspace e frontend, ESLint, tipos TypeScript, contratos gerados e builds de frontend e desktop Linux. Os testes usam simulação e persistência de teste. O build desktop gera um binário de release sem empacotamento ou execução. As evidências de uso real do WebKitGTK, do Hyprland, dos temas e de responsividade são obtidas no Arch Linux e registradas no PR. Validações de hardware seguem os gates de [TESTING.md](TESTING.md) em bancada autorizada.

## Ordem de leitura

| Documento | Fonte de verdade |
| --- | --- |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | Escopo, fases e condições de entrega |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Camadas, contratos, concorrência e segurança |
| [DATA_MODEL.md](DATA_MODEL.md) | Persistência local, migração e portabilidade |
| [DEVICE_CAPABILITIES.md](DEVICE_CAPABILITIES.md) | Evidência de leitura, escrita, persistência e restrições |
| [HOME_SPEC.md](HOME_SPEC.md) | Inventário, navegação e estados Home |
| [DEVICE_UI_SPEC.md](DEVICE_UI_SPEC.md) | Regras comuns dos dispositivos |
| [APP_SETTINGS.md](APP_SETTINGS.md) | Preferências, comportamento da janela e notificações |
| [ASTRO_A50.md](ASTRO_A50.md) | Contratos específicos do headset |
| [REDRAGON_VATA_PRO.md](REDRAGON_VATA_PRO.md) | Contratos específicos do teclado |
| [RGB_EFFECT_PREVIEW.md](RGB_EFFECT_PREVIEW.md) | Renderer e simulação RGB |
| [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) | Identidade, componentes e estados |
| [docs/ANIMACOES.md](docs/ANIMACOES.md) | Animações: catálogo, durações e regra para função nova |
| [TESTING.md](TESTING.md) | Testes, gates e critérios de aceite |
| [RELEASE_POLICY.md](RELEASE_POLICY.md) | Canais Stable e Development, versionamento, pacote e releases |
| [DOCUMENTATION_REVIEW.md](DOCUMENTATION_REVIEW.md) | Registro de revisão e lacunas |

Notion do projeto (referência interna) · Figma (referência interna)

## Regras de manutenção

- Decisões aprovadas de produto regem o comportamento; evidência técnica limita a liberação real. Um protótipo não comprova suporte de hardware. Se houver conflito, bloquear escrita e registrar divergência até resolvê-la; especificações particulares complementam as regras comuns.
- Contratos novos neste pacote são propostas de engenharia para validação no início da implementação, não resultados de bancada. Registrar alterações de contrato e atualizar links e testes correspondentes.
- `diagnosticos/` contém scripts e evidências; `experimentos/` conserva exploração histórica; `backup_design.fig` é um retrato, não a versão atual do Figma. Não executar scripts automaticamente. Recursos privados do configurador, capturas, credenciais e dados locais ficam fora do Git e de builds. Não copiar binários ou assets de terceiros sem autorização.
- Não presumir licença do projeto ou versões das dependências. A distribuição segue [RELEASE_POLICY.md](RELEASE_POLICY.md). Licença e distribuição pública devem ser formalizadas antes de publicar. Fixar lockfiles quando existir código e verificar licenças transitivas.

### Demonstração do ASTRO A50

Para abrir a demonstração com bateria baixa, use `ALLOY_SIMULATION_SCENARIO=present ALLOY_ASTRO_DEMO=low_battery npm run tauri dev`. A variável adicional só vale no inventário explicitamente simulado e aceita os cenários listados em [TESTING.md](TESTING.md#etapa-05--astro-a50-gen-4). No inventário padrão, o PipeWire é consultado em leitura e a interface mantém as operações físicas sem gate bloqueadas.

### Leitura física do ASTRO A50

A leitura de produção no Linux exige opt-in de lançamento por `ALLOY_ASTRO_HID_READ=read-only` e uma ACL na interface 06 validada e autorizada pelo responsável. Quarentenas e registros de recuperação ficam em `~/.local/state/alloy-engine/hardware/`, comum aos canais, e a trava de dispositivo em `/run/user/<UID>/alloy-engine/`. **Binários anteriores à 06.6.2** (branches antigas, `./target/release/alloy-engine` antigos e testes de bancada) não respeitam essa trava nem essa raiz: rode-os só sem opt-ins físicos ou em simulação, e nunca junto com um binário novo que tenha opt-in físico ([política](RELEASE_POLICY.md#transição-dos-binários-antigos)). Use a política temporária antes de considerar uma instalação persistente. O gate de escrita é independente. [Procedimento, revogação e evidências](TESTING.md#etapa-051--integração-física-do-astro)

### Espaço em disco e caches locais

O Cargo não descarta artefatos antigos: cada mudança de dependência, feature, perfil ou toolchain acrescenta compilações em `target/`, que crescem até várias vezes o tamanho de um build limpo. Um build limpo do workspace (`cargo build --workspace --all-targets`) ocupa cerca de 2,4 GB. O canal Dev (`target/channel-dev/`) e cada worktree mantêm seus próprios artefatos.

- Quando houver acúmulo significativo, rode `cargo clean` no checkout ou na worktree. Ele apaga só o diretório de artefatos (`target/` ou o `CARGO_TARGET_DIR` definido, com Stable e Dev), e o build seguinte refaz as dependências. Não é necessário após cada PR.
- `cargo clean` não afeta o binário instalado pelo pacote pacman, os perfis de dados, `node_modules` nem as evidências privadas. Os binários locais de `target/release/` e `target/channel-dev/release/` precisam ser gerados de novo.
- Worktrees descartáveis são removidas após o merge da etapa, depois de verificadas alterações, commits locais e arquivos relevantes ([AGENTS.md](AGENTS.md)). As criadas por agentes ficam em `.claude/worktrees/`, fora do Git.

### Escopo e cache do CI

Os três checks são publicados em todo PR e push para a `main`. Em PRs, mudanças limitadas a Markdown na raiz, ao template de PR ou a `docs/NOTAS-USO.md` recebem um resumo documental em cada check. Alterações mistas, arquivos não auditados (inclusive novos arquivos em `docs/`) e diffs indisponíveis acionam a validação completa. Pushes para a `main` e tags de versão sempre rodam a suíte completa, para que um push documental não apareça verde sobre um anterior que a quebrou. O teste do classificador roda sempre, no check `frontend`, para que um erro nele não dispense os próprios testes. Cada novo commit cancela a execução anterior do mesmo PR.

O classificador é `scripts/ci-scope.py`, testado por `tests/ci-scope.test.mjs`. Um caminho só entra na lista depois de auditado quanto a build, contratos, empacotamento e testes. O `PKGBUILD` instala `README.md`, `CHANGELOG.md`, `APP_SETTINGS.md`, `ASTRO_A50.md`, `REDRAGON_VATA_PRO.md` e `LOGITECH_DEX.md`, e o CI não executa o empacotamento: renomear ou remover um deles não é detectado aqui. Os Markdown ficam fora da varredura do Tailwind (`src/styles/alloy.css`), que de outro modo geraria CSS a partir de palavras da documentação.

O cache Rust, usado só no `desktop-linux`, restaura dependências e seus artefatos, com chave por toolchain, plataforma, perfis e manifests/lockfile. A chave também considera a versão do GCC e as versões upstream dos pacotes nativos pedidos e de todos os pacotes `-dev` instalados (inclusive GLib e libclang), listadas no log; uma revisão do Ubuntu sobre a mesma versão upstream não descarta o cache. No `rust-core`, o cache não compensava o tempo de restaurar e salvar. Clippy, testes e release compartilham o diretório Cargo do job, com artefatos separados quando o perfil ou o tipo de compilação exige. O Tauri gera o frontend localmente. Os runners mantêm o cache npm e instalam as versões declaradas no lockfile.

Nas execuções de referência `47838189198` e `47865663333`, o desktop levou 11m22s e 10m52s. Clippy, testes Rust e release representaram 10m26s e 9m59s, respectivamente. A comparação usa tempos de jobs e etapas, sem incluir espera na fila. O build web isolado levou cerca de 1 s na segunda execução, de modo que permaneceu local em cada job.
