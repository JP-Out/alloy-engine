# Changelog

Mudanças do Alloy Engine por release, conforme a [política de release](RELEASE*POLICY.md#6-versionamento). Versões seguem `MAJOR.MINOR.PATCH`, com tag `vX.Y.Z`. Cada release tem as seções *Adicionado*, *Corrigido*, *Incompatibilidades*, *Retorno para versões anteriores* e *Limitações conhecidas*. Uma seção sem conteúdo diz isso explicitamente.

A seção *Não publicado* acumula o que já está na `main`. O PR *Prepara a release vX.Y.Z* a renomeia para `## [X.Y.Z] - AAAA-MM-DD`, e o CI recusa a tag sem essa seção (`npm run version:check`).

## [Não publicado]

Rascunho da primeira Stable, `v0.1.0`. A versão e a tag só são preparadas no PR de release, depois do pacote (06.6.6) e do aceite (06.6.8). Nada abaixo está publicado.

### Adicionado

- Canais Stable (`com.alloyengine.desktop`) e Dev (`com.alloyengine.desktop.dev`) com dados, instância e bandeja próprios, e raiz de segurança física comum aos dois.
- ASTRO A50 Gen 4 na Stable, pelo perfil de capacidades da release, sem variáveis nem consentimento inicial: leitura HID, Retorno de voz, Noise Gate e alertas, ganhos e mute de áudio, medidor, leitura e escrita volátil da memória do EQ, e gravação no headset com confirmação e aceite por operação. As escritas exigem a base `40372.43` com o fone `39964.43`.
- Equalizador com cinco bandas, presets de fábrica, biblioteca local e intercâmbio `.astroeq`.
- Backup do banco de preferências antes de cada migração, em `backups/preferences-v<schema>-<UTC>.sqlite3` no diretório do canal.
- Versão, commit e canal em **Configurações › Sobre**.

### Corrigido

- Primeira release: não há correções em relação a uma versão anterior.

### Incompatibilidades

- Primeira release: nenhuma. O banco de preferências usa o schema 4.

### Retorno para versões anteriores

- Primeira release: não há versão anterior para retornar. Procedimento geral em [Retorno a uma versão anterior](RELEASE_POLICY.md#retorno-a-uma-versão-anterior).

### Limitações conhecidas

- O balanço de áudio (Experimental) continua fora da Stable e aparece bloqueado com motivo.
- O acesso HID ao ASTRO A50 vem da regra udev do pacote (`uaccess`, só a interface 06 da base). Depois de instalar, reconecte a base uma vez; a regra não é aplicada ao hardware por script (D5).
- A curva do EQ é calculada, sem medição do DSP. A renomeação de slots com bytes opacos após o terminador continua bloqueada.
- O Redragon VATA PRO e os demais dispositivos não fazem parte desta release.
- Não há atualizador automático nem verificação de versões por rede.
