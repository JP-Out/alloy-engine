# Alloy Engine — Plano de implementação

Escopo aprovado: seguir com a base e os dois periféricos estudados, sem depender do DEX. Fases propostas, sem estimativa temporal ou afirmação de código concluído. Cada fase tem critérios de saída e pode ser entregue incrementalmente.

| Fase | Entrega | Critério de saída |
| --- | --- | --- |
| 0 · Consolidação | Revisar Figma e documentação, aplicar 03B, moldura do teclado, seletores 40 px e estados de interação | Verificação real de ambos os temas e documentação coerente; relatório de divergências |
| 1 · Bootstrap | Criar repositório/app Tauri 2, React/TS, Rust, tokens, lint/test/build, lockfiles e módulos; contratos tipados e mocks | Build local no alvo, testes sem hardware, fronteira IPC restrita |
| 2 · Shell e dados | Header, rotas, Home, configurações globais, SQLite e import/export; mocks A50/VATA | Navegação/estados/ordenação e persistência testados; sem depender do mouse ou de USB |
| 3 · Núcleo Linux | Inventário udev, identidade, snapshots, filas, permissões e integrações de sessão | Hotplug, reenumeração, perda de acesso e concorrência validados; nenhum envio involuntário |
| 4 · A50 | Identificação/telemetria, controles do sistema, EQ local e preferências; HID por gate | Leitura e biblioteca funcionais; cada escrita somente após testes específicos |
| 5 · VATA | Catálogo, prévia universal estática e campos por capacidade; animações e escritas progressivas | Preservar configuração real, moldura e layouts; liberar combinações testadas, não editor Customizável |
| 6 · Integração e qualidade | Testes cruzados, desempenho, falhas, acessibilidade, pacote de teste no alvo | Critérios de TESTING atendidos, licença/assets e distribuição decididos antes de publicação |

A ordem A50/VATA pode ser paralelizada após a base; a integração simulada pode anteceder a disponibilidade de escrita. Se um gate físico falhar, manter funcionalidade em leitura ou desabilitada com motivo. Não bloquear o desenvolvimento de componentes e preferências locais por um teste de hardware pendente.

## Fundação · Etapa 01

A revisão foi aprovada. A fundação exercita shell, tokens, inventário simulado e preferência local de tema. Os contratos de identidade e capacidades, a geração Rust/TypeScript, a migração inicial e a política interna de janela preparam as etapas seguintes. A Home definitiva, o conjunto de Configurações globais e os adaptadores físicos permanecem em suas fases. Veja [PROGRESS.md](PROGRESS.md) e [TESTING.md](TESTING.md).

## Home e navegação · Etapa 02

A etapa entrega grade, lista, inventário simulado, persistência da apresentação e navegação contextual com foco restaurado. As vistas de dispositivo compartilham um destino provisório e os ajustes globais mantêm o painel de Aparência. A validação das fotos oficiais fica condicionada à autorização de uso.

## MVP mínimo e exclusões

Home e configurações aprovadas, inventário de A50/VATA, identificação e leituras seguras, biblioteca EQ local, representação RGB universal e integração de controles apenas conforme os gates. Estados pendentes de Figma não são automaticamente aceitos. Escrita nativa, animações não calibradas e persistência do hardware podem ser entregas posteriores; não simular sucesso. Fora: ajuste e gravação no DEX real, firmware, macros/remapeamento, editor por tecla, perfis globais, serviços independentes e atualização automática. Recursos globais não ganham controle físico implícito.

## Mouse DEX · escopo liberado

Liberado pelo usuário, por partes:

- **Telas Controles e Configurações** (REFs 050 e 048), conforme os protótipos aprovados.
- **Encontrar e ler o mouse real, só leitura** (23/12/2026): identificação, bateria e níveis de DPI, pelo cabo e pelo receptor. No Dev, com `ALLOY_DEX_READ=read-only`. A leitura [passou no aparelho](TESTING.md#resultado-no-aparelho--25122026) em 25/12/2026.
- **Código do ajuste ao vivo** (25/12/2026, escopo da v0.4.0): DPI, LOD e taxa, sem tocar na memória do mouse. No Dev, desligado sem `ALLOY_DEX_ADJUST=enabled`. [Passou no aparelho](TESTING.md#ajuste-ao-vivo-no-aparelho--26122026) em 26/12/2026.
- **Código da gravação** (26/12/2026, escopo da v0.4.0): os cinco níveis e a taxa, só pelo botão **Gravar no mouse**, nunca automática. Só no Dev, desligado sem `ALLOY_DEX_SAVE=enabled`. [Testado só com mouse simulado](TESTING.md#gravação-no-mouse-dex-pelo-app).
- **Leitura e ajuste na Stable, com a regra udev no pacote** (último passo da Onda 7): sem variável de ambiente. Só entra depois do aceite da gravação no aparelho. [Validação](TESTING.md#mouse-dex-na-stable-e-no-pacote).

Continuam bloqueados, cada um com autorização própria: instalar a regra de acesso ou testar no computador do usuário, usar o ajuste no mouse real de novo, gravar pelo app na memória dele e ligar a gravação na Stable. O [ensaio dos níveis](diagnosticos/logitech-dex/PERFIL.md#ensaio-dos-níveis-de-dpi--ref-050), de que a gravação pelo app depende, passou em 26/12/2026.

O suporte futuro deve reutilizar contratos comuns, sem pressupor capacidades do DEX.

## Configurações globais · Etapa 03

A página global, a internacionalização e a migração 003 consolidam as preferências, a sessão e o intercâmbio local. A configuração de dispositivos continua enxuta e permite renomeação local por identidade. Descoberta física, emissão de notificações, renderização RGB e autostart validado com pacote instalado ficam nas etapas de integração correspondentes. Consulte [APP_SETTINGS.md](APP_SETTINGS.md) e [TESTING.md](TESTING.md).

## Núcleo de integração Linux · Etapa 04

Inventário por udev/sysfs, supervisão de conexões e IPC v3 no caminho padrão Linux. Demonstração explícita e independência do núcleo preservadas. PipeWire observacional associa os destinos de áudio à geração USB confirmada. Sem operações HID, alterações de áudio, integração de notificações reais ou permissões adicionais. Identificação da unidade física persistente permanece condicionada a evidência individual. [Arquitetura](ARCHITECTURE.md#integração-linux--etapa-04) · [Testes](TESTING.md#integração-linux--etapa-04)

## Decisões de engenharia a confirmar no bootstrap

Versões concretas e compatibilidade da stack; estrutura do repositório; biblioteca SQLite e binding de áudio; geração/validação dos tipos IPC; ferramenta de testes; estratégia de empacotamento, licença, distribuição e assets; limites de logs/importações, timeout/polling e orçamento de desempenho medido. São decisões propostas, não pretextos para preencher capacidades desconhecidas. Registrar decisão, motivo, alternativa e consequência no documento correspondente. Empacotamento, versionamento, canais e distribuição seguem [RELEASE_POLICY.md](RELEASE_POLICY.md). Licença, assets e distribuição pública continuam pendentes.

## Definition of Done

Cada entrega inclui código/revisão (quando houver), testes reproduzíveis, critérios de aceite, atualização dos documentos afetados e relatório de limitações. Para escrita física, referenciar evidência e gate por recurso. Para UI, conferir tela principal nos dois temas. Não declarar finalização de operação não executada.

## ASTRO A50 · Etapa 05

O plano histórico acima reúne a família A50 em uma fase. A Etapa 05 corrente entrega apenas Controles e Configurações, com simulação, leitura observacional PipeWire e integração HID progressiva. Escrita e captura são liberadas individualmente. O Equalizador, biblioteca, slots e persistência física ficam na etapa de equalização, sujeitos a validação própria. Consulte [ASTRO_A50.md](ASTRO_A50.md) e [TESTING.md](TESTING.md).

## Etapa 05.1 · Consolidação física do ASTRO

A Etapa 05, integrada pelo PR #4, estabeleceu interface, simulação e observação do PipeWire. A 05.1 liga o transporte restrito e a telemetria ao aplicativo e valida, capacidade por capacidade, o escritor do sistema, ajustes nativos, recuperação e medição. Cada gate tem autorização e evidência próprias. O Equalizador permanece na Etapa 06.

### Etapa 06 · Equalizador ASTRO A50 Gen 4

| Incremento | Entrega |
| --- | --- |
| 06.1 | Núcleo de cinco bandas, curva calculada, catálogo de fábrica, biblioteca SQLite, intercâmbio `.astroeq` e IPC local. |
| 06.2 | Interface dos modos Básico e Avançado, edição, curva, histórico de edição e biblioteca com seleção de arquivo e confirmação. |
| Incrementos posteriores | Leitura e comparação dos slots. Ativação, pré-escuta e gravação física em entregas separadas, conforme evidências e autorizações. |

### Memória do ASTRO · incrementos 06.3 a 06.5

| Incremento | Entrega preparada offline | Liberação física |
| --- | --- | --- |
| 06.3 | Leitura tipada de três slots, dois bancos e slot em uso pelo worker existente. Atualização sob demanda na visão Equalizador, com rascunhos locais separados da inspeção. | Somente ensaio GET autorizado em processo de validação. |
| 06.4 | Relatórios tipados e lote volátil verificável por releitura, política de restauração e simulação de ativação, aplicação, gravação e ciclo de energia. | Escrita bloqueada no transporte. A gravação exige comprovar o escopo global de SAVE_VALUES. |
| 06.5 | Validações offline, fluxos simulados e roteiro de bancada e interoperabilidade. | Cada operação requer autorização, evidência e decisão de liberação próprias. |
| 06 · Integração dos Gates 1 a 5 | Ações explícitas de ativação, aplicação volátil, renomeação elegível, atualização do slot em uso e recuperação por releitura na interface real. | Opt-in separado no processo e ACL específica. A gravação física permanece bloqueada. |
| Gate 6A | Inventário dos campos, checagem offline de diferenças, backup de recuperação durável e condições de reversibilidade. | Operação física `SAVE_VALUES` bloqueada até delimitar o escopo por firmware. |
| Gate 6B.1 | Backup nativo completo dos campos conhecidos por GET e preflight sobre a evidência real. | Preparação isolada. O ensaio controlado depende de baseline contemporâneo, contenção do risco residual e autorização específica. |
| Gate 6B.2 | Ensaio persistente controlado de uma banda, com restauração e dois ciclos de energia confirmados. | Evidência de bancada para o firmware observado. Gravação de produção bloqueada. |
| 06 · Integração da gravação | **Gravar no headset** com preflight dos seis bancos e dez pares nativos, registro durável da intenção, envio único com timeout próprio e confirmação por releitura. | Opt-in `ALLOY_ASTRO_EQ_SAVE=enabled`, combinação de firmware do Gate 6B.2 e confirmação com aceite de riscos residuais. |
| Gate 7 | Comparação final somente GET com o backup original, falhas dos registros duráveis visíveis na interface e validação em 800 × 600. | Bancada exclusivamente GET. Interoperabilidade `.astroeq` confirmada depois no Command Center, exceto STUDIO individualmente. |

## Etapa 06.6 · Empacotamento e primeira Release Stable

Posicionada depois da integração da Etapa 06 (PR #6) e antes da Etapa 07. Entrega a primeira Stable, `v0.1.0`, com o ASTRO A50, e os canais Stable e Development definidos em [RELEASE_POLICY.md](RELEASE_POLICY.md). Não acrescenta capacidades físicas. Libera na Stable apenas as que já têm gate e evidência.

**Dependências.** Etapa 06 integrada. Decisões D1 a D6 registradas na [política](RELEASE_POLICY.md#11-decisões-registradas-e-pendências). Autorização de uso dos ícones para a release pessoal. Confirmação das fontes da importação dos registros de segurança antes da primeira execução física. Gate autorizado próprio antes de ativar qualquer regra udev (D5). CI da `main` verde.

**Ordem de implementação.** 06.6.2 → 06.6.1 → 06.6.3 → 06.6.4 → 06.6.5 → 06.6.6 → (06.6.7, opcional) → 06.6.8. A segurança física compartilhada vem antes do canal Dev, porque um identifier novo sem a raiz comum deixaria as quarentenas de um canal invisíveis para o outro.

| Incremento | Entrega | Critério de aceite |
| --- | --- | --- |
| 06.6.2 · Segurança física compartilhada | Raiz `~/.local/state/alloy-engine/hardware/` resolvida pela base de contas (D2), com validação de dono, permissões, links e falhas. Leitura dos diretórios legados e importação por cópia verificada a partir de fontes explícitas (D6), repetida a cada abertura e aquisição de trava, com operações físicas bloqueadas até concluí-la. Trava de dispositivo entre processos para HID, memória do EQ, escritas PipeWire e medidor, com arquivo nunca removido e releitura dos registros depois de obtê-la. Espelhamento das quarentenas no diretório legado durante a transição | Regressões com transporte falso: quarentena de um canal bloqueia o outro, `pending` de um canal bloqueia a gravação no outro, variáveis XDG e `HOME` alteradas não mudam a raiz, dono ou permissão incorretos e links simbólicos são recusados, falhas de E/S fecham as operações físicas e chegam à interface, segunda instância recebe dispositivo em uso, trava liberada após encerramento forçado, conflito de importação coloca tudo em quarentena sem sobrescrever, nenhuma capacidade física é liberada antes da importação, registro legado gravado depois dela é encontrado na releitura após a trava, a trava nunca é apagada nem substituída e simulação não toca a raiz. As regressões das Etapas 05.1 e 06 continuam passando |
| 06.6.1 · Canal e isolamento | Sobreposição `tauri.dev.conf.json` com identifier (D1), nome e título Dev. Canal derivado da configuração, distintivo Dev, ID de bandeja por canal, `enableGTKAppId` avaliado, instância única por canal e scripts de desenvolvimento usando o canal Dev | Dois canais abertos ao mesmo tempo com diretórios, bancos, WebKit, bandeja e classes de janela distintos, e o comportamento simultâneo da política verificado. Nenhum acesso ao perfil do outro canal. Distintivo validado nos dois temas no WebKitGTK real |
| 06.6.3 · Capacidades sem variáveis | Perfil de capacidades por release (D7), disponível automaticamente na Stable quando os requisitos técnicos e de segurança forem satisfeitos. Sem consentimento inicial ou novos controles de autorização; escritas comuns por ação explícita e avisos contextuais. Variáveis de validação, bancada e simulação de dispositivos ignoradas ou fora da compilação na Stable (D3) e aceitas no Dev. Prévias calculadas identificadas como tal | Stable instalada não habilita capacidade fora do perfil nem entra em simulação de dispositivos, mesmo com variáveis no ambiente. A prévia RGB e a curva do EQ aparecem identificadas como calculadas. Capacidades elegíveis disponíveis sem opt-in ou consentimento na Stable; operações fora do perfil ou sem requisitos são recusadas pelo backend. A gravação persistente mantém a confirmação, o aceite por operação e as condições de firmware. Nenhuma reaplicação na abertura ou reconexão |
| 06.6.4 · Dados entre versões | Backup do SQLite antes de cada migração, mensagem de banco incompatível na interface, registros físicos desconhecidos tratados como quarentena e procedimento de retorno | Migração recusada se o backup falhar. Banco mais novo preservado intacto com aviso. Retorno documentado e exercitado com perfil descartável |
| 06.6.5 · Versão e metadados | Verificação de versão no CI, versão, commit e canal em **Sobre**, e `CHANGELOG.md` com *Retorno para versões anteriores* | CI falha com versões divergentes ou com tag diferente da versão. Changelog com as seções da política |
| 06.6.6 · Pacote Arch | `packaging/arch/PKGBUILD` alimentado pelo checkout da tag (D4), `.desktop`, ícones, documentação e regra udev como exemplo inativo | `makepkg` em chroot limpo a partir da tag, sem credenciais nas fontes, no ambiente e no pacote. Conteúdo do pacote conferido, `namcap` sem erros não justificados, dependências confirmadas por `ldd`, duas compilações comparadas e `SHA256SUMS` gerado |
| 06.6.7 · Gate da regra udev (opcional para `v0.1.0`) | Regra mínima para o hidraw da interface 06 da base A50 (D5) | Executado só com autorização própria: correspondência exclusiva, ACLs antes e depois, remoção restaurando o estado original e nenhum efeito no VATA |
| 06.6.8 · Candidata e release | PR *Prepara a release v0.1.0* e tag. Perfil limpo da Stable com backup do perfil anterior e importação dos registros de segurança (D6), autorizados nesse momento. Pacote, instalação no Arch/Hyprland, aceite e GitHub Release | Todos os critérios de [RELEASE_POLICY.md](RELEASE_POLICY.md#9-critérios-de-aceite-de-uma-stable) registrados em [TESTING.md](TESTING.md#aceite-da-release-stable--etapa-066). `~/.local/share/alloy-stable/` intacto. Tag e release criadas pelo responsável |

**Entrega sugerida em PRs.** Um PR com 06.6.2, outro com 06.6.1 e 06.6.3 a 06.6.5 (código e testes), um com 06.6.6 (empacotamento) e o PR de preparação da release. O 06.6.7 é independente e só ocorre com autorização.

**Conclusão.** A etapa termina quando a `v0.1.0` estiver publicada no GitHub Releases como Stable pessoal, instalada pelo pacman no desktop, coexistindo com o canal Dev, e com os documentos afetados atualizados. A Etapa 07 continua dependendo de autorização própria.

## Etapa 07 · Redragon VATA PRO

Desdobramento aprovado pelo responsável em 2026-12-11. Cada incremento fecha com testes, revisão independente e PR próprio, salvo a agregação indicada. Nenhum toca o hardware antes do gate correspondente. A Stable instalada permanece intocada e o desenvolvimento usa o canal Dev.

| Incremento | Entrega | Hardware |
| --- | --- | --- |
| 07.1 · Núcleo e representação | Catálogo dos 19 efeitos (IDs 1 a 18 e 20), contratos Rust/TypeScript, `fieldsFor(mode)` com compatibilidade, domínio, leitura e validação de escrita independentes, tratamento de efeitos e valores desconhecidos e modelo universal ABNT2 Full Size (geometria, legendas, emissão e parâmetros separados) | Nenhum. Sem transporte HID |
| 07.2 · Interface em demonstração | Iluminação e Configurações conforme o Figma, nos dois temas: prévia estática calculada, toggle, catálogo, brilho, velocidade, direção, seletor HSV/HEX, paleta do Surmount e Customizável com editor indisponível. Simulação restrita ao canal Dev | Nenhum. Sem relatórios HID, ACL ou udev |
| 07.3 · Identidade e acesso seguro | Fingerprint do descritor, revisão `0105`, correlação por udev e acesso restrito à interface 01. Estudo de isolamento e proposta de regra para aprovação antes de qualquer instalação | Somente metadados, com autorização |
| 07.4 · Leitura real | Leitura de `03` e `05`, snapshot com geração e revisão, exclusão por trava e observação esparsa. Sem escrita | Leituras autorizadas |
| 07.5 · Escritas validadas e acesso definitivo | Efeito, brilho, velocidade 0–5 do Spectrum e cor do Sólido, um gate por campo, com releitura, registro `pending` durável e restauração. Interruptor no Spectrum e no Sólido. **Antecipado da 07.6:** auxiliar `setgid` `alloy-hid` com regra udev restrita, preparado sem instalação | Instalação do auxiliar e gates físicos autorizados um a um |
| 07.6 · Fechamento | Toggle global real, persistência, auxiliar `setgid` `alloy-hid` e regra udev **no pacote** (implementados na 07.5; [condições](REDRAGON_VATA_PRO.md#decisão-auxiliar-setgid-alternativa-b-aprovada-em-12122026)), instalação, atualização e remoção pelo pacman, pacote `v0.2.0` e aceite | Conforme gate |

A 07.1 e a 07.2 foram integradas juntas (PR #17, merge `733262d`). A 07.3 e a 07.4 seguem agrupadas, com autorização, em `feat/vata-secure-read`: identidade, análise de isolamento e leitura offline implementadas. O ensaio de leitura real depende de autorização específica de permissões e comunicação HID. A 07.5 foi autorizada em 12/12/2026 com a antecipação do auxiliar `setgid`, que deixa de ser trabalho da 07.6: a 07.6 passa a integrar o auxiliar ao pacote e validá-lo pelo pacman. A 07.5 foi encerrada em 12/12/2026 e integrada pelo PR #21 (merge `4521817`), após os gates 1 a 6. A velocidade, que ficou pendente no encerramento, foi ampliada para 0–5 no Spectrum com base no firmware e validada a olho numa bancada própria, também em 12/12/2026. A perda de cor física foi atribuída à porta USB original. A 07.6 começou em 12/12/2026 na branch `feat/vata-release-v0.2.0`. Ela integra o auxiliar ao pacote, libera na Stable as capacidades da 07.5 pelo perfil da release, separa o protocolo 2 do auxiliar corrigido e prepara a `v0.2.0`. Os ensaios de pacman ficam para autorização. Detalhes em [PROGRESS.md](PROGRESS.md).

## Sequência das próximas etapas

A numeração corrente substitui, a partir daqui, as fases históricas 5 e 6 da tabela inicial.

| Etapa | Escopo | Condição de início |
| --- | --- | --- |
| 06.6 · Empacotamento e primeira Stable | Canais, segurança física compartilhada, pacote Arch e `v0.1.0` | Autorização após a integração da Etapa 06 |
| 07 · Redragon VATA PRO | Catálogo, prévia universal estática e campos por capacidade, com animações e escritas progressivas por gate ([REDRAGON_VATA_PRO.md](REDRAGON_VATA_PRO.md)). Release prevista: `v0.2.0` | Integração da 06.6 e autorização própria |
| 08 · Integração e qualidade geral | Testes cruzados, desempenho, falhas, acessibilidade, pacote no alvo e decisões de licença, assets e distribuição pública ([TESTING.md](TESTING.md)) | Integração da Etapa 07 e autorização própria |

Nenhuma etapa obriga uma release. Os critérios de saída das fases históricas 5 e 6 continuam valendo para as Etapas 07 e 08.
