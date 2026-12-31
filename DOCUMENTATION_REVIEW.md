# Alloy Engine — Relatório de consolidação documental

> **Registro histórico.** As pendências listadas aqui são as da época da consolidação; o mouse DEX, por exemplo, já é suportado. A situação atual está em [PROGRESS.md](PROGRESS.md) e em [docs/NOTAS-USO.md](docs/NOTAS-USO.md).

Base desta integração: `alloy-engine-documentacao.zip` e `alloy-documentation.patch`, comparados com os documentos existentes na raiz do projeto. A integração foi feita por arquivo, preservando conteúdo técnico e decisões mais recentes que não estavam no pacote. Não foram executados scripts, modificados arquivos de diagnóstico, realizados testes físicos nem alterado o Figma nesta etapa. O estado visual do Figma não foi revalidado durante a consolidação documental.

## Alterações realizadas

| Arquivo | Alteração |
| --- | --- |
| DEVICE_CAPABILITIES | Integrado o escopo atual: DEX suspenso até investigação da unidade física; modo Customizável identificável sem liberar editor. Matrizes, evidências e diagnósticos preservados. |
| DEVICE_UI_SPEC | Rota principal específica por dispositivo; referências aos novos contratos. |
| RGB_EFFECT_PREVIEW | Alinhamento de tetos 24/30/60, fallback adaptativo, base neutra universal. |
| REDRAGON_VATA_PRO | Integração da base universal na composição. |
| DESIGN_SYSTEM | 03B, estados interativos permanentes, seletores auxiliares, restauração semântica e moldura. |
| APP_SETTINGS | Referências à arquitetura, dados, fluidez efetiva e ação destrutiva. |
| ASTRO_A50 | Mantido sem sobrescrita; a especificação existente de operações e gates permanece como referência específica do headset. |
| README, ARCHITECTURE, DATA_MODEL, HOME_SPEC, TESTING, IMPLEMENTATION_PLAN | Novos documentos de organização, contratos propostos, persistência, estados, testes e fases. |

## Pendências que permanecem

| Prioridade | Pendência | Critério |
| --- | --- | --- |
| Alta | Conferir alterações visuais no Figma atual e sincronizar documentos que o Codex tiver alterado em paralelo | 03B nas telas reais; moldura; selects 40 px; hover/pressed/foco; restauração nos dois temas |
| Alta | Criar aplicação e validar ferramentas/versões | Build, lockfiles, testes, contratos IPC e migrações concretas |
| Alta | Validar operações de escrita A50/VATA conforme gates individuais | Testes físicos registrados, leitura posterior e restauração, persistência separada |
| Alta | Identidade/permissões, hotplug e integração com sessão Linux | Testes com remoção, ACL, PipeWire, bandeja e notificações |
| Média | Medir renderer e comportamento de efeitos | Baseline real, calibragem e fallback sem extrapolar efeitos |
| Média | Limites concretos de timeout, logs/importação, polling e desempenho | Decisão de engenharia medida/testada, não estimativa apresentada como resultado |
| Antes de publicar | Licença do projeto, assets, dependências, empacotamento e pesquisa de marca | Distribuição autorizada, 03B e nome avaliados; recursos privados excluídos. Canais, pacote e tipos de release em [RELEASE_POLICY.md](RELEASE_POLICY.md) |
| Suspensa | Interface e implementação DEX | Chegada da unidade e atualização da matriz por investigação, antes de retomar design ou código |

## Resultado da integração e limites

Os documentos novos foram incorporados à raiz. Os existentes foram comparados e receberam apenas os trechos compatíveis; conflitos de `DESIGN_SYSTEM.md` e da seção da moldura em `RGB_EFFECT_PREVIEW.md` foram reconciliados manualmente, mantendo regras mais recentes e removendo duplicações. A evidência de capacidade não foi reescrita para refletir propostas de arquitetura. `diagnosticos/`, `experimentos/`, assets locais e `backup_design.fig` foram preservados.

Permanecem pendentes a revisão visual no Figma (assinatura 03B, estados, seletores, moldura e restauração) e a implementação/testes descritos em `IMPLEMENTATION_PLAN.md` e `TESTING.md`. A documentação não afirma que o aplicativo, os contratos ou as funcionalidades ainda não validadas já estejam implementados. O DEX continua suspenso até a investigação física da unidade; nenhum controle ou integração foi especificado como pronto.
