<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/logo-escuro.png">
  <img src="docs/imagens/logo-claro.png" alt="Alloy Engine" width="380">
</picture>

**Seu headset, seu teclado e seu mouse em um só aplicativo, feito para Linux.**

[![CI](https://github.com/JP-Out/alloy-engine/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/JP-Out/alloy-engine/actions/workflows/ci.yml)
[![Licença: GPL 3.0](https://img.shields.io/badge/licen%C3%A7a-GPL%203.0-1196ff)](LICENSE)
[![Linux x86_64](https://img.shields.io/badge/Linux-x86__64-1196ff?logo=linux&logoColor=white)](#requisitos)

[Instalar](#instalar) · [O que ele faz](#o-que-ele-faz) · [Aparelhos compatíveis](#aparelhos-compatíveis) · [Problemas comuns](#problemas-comuns) · [Contribuir](#contribuir)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/home-escuro.webp">
  <img src="docs/imagens/home-claro.webp" alt="Tela inicial do Alloy Engine com um headset, um teclado e um mouse conectados" width="860">
</picture>

</div>

O Alloy Engine reúne os ajustes dos seus periféricos em uma janela só: volume e equalizador do headset, iluminação do teclado, DPI do mouse. Ele é software livre, não pede conta e guarda os seus ajustes no próprio computador.

## Instalar

> [!IMPORTANT]
> A primeira versão pública ainda está sendo preparada, e o comando abaixo só funciona depois que ela aparecer na [página de versões](https://github.com/JP-Out/alloy-engine/releases). Até lá, dá para [compilar o código](#compilar-o-código).

**1. Rode o instalador** no terminal, com o seu usuário e sem `sudo`:

```sh
curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh
```

A senha é pedida uma vez, só para liberar o acesso ao headset, ao teclado e ao mouse.

**2. Reconecte os aparelhos.** Tire e recoloque o cabo ou o receptor USB de cada um, uma única vez.

**3. Abra o Alloy Engine** pelo menu de aplicativos. Os aparelhos compatíveis aparecem sozinhos na tela inicial.

### Requisitos

| Item | O que precisa |
| --- | --- |
| **Sistema** | Linux de 64 bits (x86_64), em quase todas as distribuições |
| **glibc** | 2.39 ou mais nova. Para ver a sua: `getconf GNU_LIBC_VERSION` |
| **Som** | PipeWire |

O instalador confere os três antes de mudar qualquer coisa. Ele foi ensaiado em Arch, Debian 13, Fedora 45 e Ubuntu 26.04.

### Atualizar

O Alloy baixa a versão nova sozinho e mostra **Atualização pronta** no topo da janela. Clique em **Reiniciar e atualizar**. Se a versão nova não abrir, a anterior volta com os mesmos ajustes.

### Remover

Feche o Alloy e rode:

```sh
curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh -s remover
```

Os seus ajustes pessoais ficam em `~/.local/share/com.alloyengine.desktop`. Apague essa pasta se não quiser guardá-los.

## Veja funcionando

<div align="center">
<img src="docs/imagens/demonstracao.gif" alt="Demonstração: da tela inicial aos controles do headset, ao equalizador e aos efeitos de luz do teclado" width="860">
</div>

<sub>As imagens desta página mostram a interface real com dados de demonstração. Os desenhos dos aparelhos são ilustrações do projeto.</sub>

## O que ele faz

### 🎧 Headset

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/equalizador-escuro.webp">
  <img src="docs/imagens/equalizador-claro.webp" alt="Equalizador de cinco bandas com a curva de resposta, os presets e os três slots do headset" width="860">
</picture>
</p>

- **Equalizador de cinco bandas**, com modo básico e avançado, presets próprios e importação de arquivos `.astroeq`.
- **Prévia antes de gravar:** ouça um preset e só depois decida se ele vai para um dos três slots do headset.
- **Volumes de Game e Chat separados**, com balanço entre os dois.
- **Microfone:** sensibilidade, silenciar, nível de entrada, retorno de voz e Noise Gate.

<details>
<summary>Ver os controles de áudio e microfone</summary>
<br>
<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/headset-escuro.webp">
  <img src="docs/imagens/headset-claro.webp" alt="Controles do headset: volumes, balanço, microfone, retorno de voz e Noise Gate" width="860">
</picture>
</p>
</details>

### ⌨️ Teclado

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/teclado-escuro.webp">
  <img src="docs/imagens/teclado-claro.webp" alt="Iluminação do teclado com prévia de cada tecla e controles de efeito, brilho e velocidade" width="860">
</picture>
</p>

- **19 efeitos de luz**, com prévia na tela enquanto você escolhe.
- **Brilho, velocidade, direção e cor**, conforme o que cada efeito oferece.
- **Cor por tecla** no efeito Customizável: pinte uma tecla, várias ou um grupo inteiro.

### 🖱️ Mouse

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/mouse-escuro.webp">
  <img src="docs/imagens/mouse-claro.webp" alt="Controles do mouse: DPI, LOD, taxa de relatórios e os cinco níveis da memória" width="860">
</picture>
</p>

- **DPI, altura de corte (LOD) e taxa de relatórios**, aplicados na hora.
- **Cinco níveis de DPI** na memória do mouse, gravados só quando você clica em **Gravar no mouse**.

### ⚙️ No aplicativo todo

- Bateria e conexão de cada aparelho à vista na tela inicial.
- Avisos do sistema para bateria baixa, conexão e falhas.
- Tema claro e escuro, em português e inglês.
- Ícone na bandeja e opção de iniciar com o sistema.
- Nome e imagem próprios para cada aparelho.
- Exportação e importação das configurações.

## Aparelhos compatíveis

| Aparelho | Conexão | O que dá para ajustar |
| --- | --- | --- |
| **ASTRO A50 Wireless Gen 4** (PC/Xbox, em modo PC) | Base USB | Áudio, microfone, equalizador e slots ¹ |
| **Redragon VATA PRO** (K580RGB-PRO, ABNT2) | Cabo USB | Iluminação e cor por tecla ² |
| **Logitech G PRO X SUPERLIGHT 2 DEX** | Cabo ou receptor | DPI, LOD, taxa de relatórios e memória ³ |

- **¹** Retorno de voz, Noise Gate, alertas e mudanças no equalizador exigem os firmwares testados: base `40372.43` e fone `39964.43`. Com outros, o Alloy lê o headset, mas não altera esses itens.
- **²** Só a revisão USB `0105`, a testada.
- **³** Só nas revisões testadas, listadas em [LOGITECH_DEX.md](LOGITECH_DEX.md).

Outros modelos ainda não funcionam, mesmo os da mesma linha. O Alloy só escreve em um aparelho depois de testado no modelo real, para não arriscar o seu.

## Problemas comuns

<details>
<summary><b>O aparelho aparece, mas "Sem Permissão"</b></summary>
<br>

Desconecte e reconecte o cabo ou o receptor USB. Se continuar, rode o instalador de novo: ele repõe a permissão que faltar, sem mexer nos seus ajustes.
</details>

<details>
<summary><b>O meu aparelho não aparece</b></summary>
<br>

Confira se ele está na lista de [aparelhos compatíveis](#aparelhos-compatíveis) e aperte **F5** na tela inicial. No A50, a base precisa estar em modo PC.
</details>

<details>
<summary><b>O instalador diz que o sistema é antigo demais</b></summary>
<br>

A sua distribuição traz uma glibc anterior à 2.39. É preciso atualizar o sistema para uma versão mais nova.
</details>

<details>
<summary><b>O Alloy diz que a base do headset está bloqueada</b></summary>
<br>

É uma proteção: um comando ficou sem confirmação, e o Alloy parou de escrever no headset. Desconecte e reconecte o cabo USB da base.
</details>

Não resolveu? [Abra uma issue](https://github.com/JP-Out/alloy-engine/issues/new) com a sua distribuição, o modelo do aparelho e o que aconteceu. Em **Configurações**, **Exportar registros** gera um arquivo que ajuda a achar a causa.

## Compilar o código

Você precisa de Git, [Node.js](https://nodejs.org) 26, [rustup](https://rustup.rs) e das bibliotecas do sistema:

<details open>
<summary><b>Arch Linux</b></summary>

```sh
sudo pacman -S --needed git base-devel pkgconf clang webkit2gtk-4.1 gtk3 librsvg \
  libayatana-appindicator sqlite systemd-libs libpipewire
```
</details>

<details>
<summary><b>Ubuntu 24.04 ou mais novo e Debian 13</b></summary>

```sh
sudo apt install git build-essential pkg-config libclang-dev libwebkit2gtk-4.1-dev \
  libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libsqlite3-dev libssl-dev \
  libdbus-1-dev libxdo-dev libudev-dev libpipewire-0.3-dev
```
</details>

Depois:

```sh
git clone https://github.com/JP-Out/alloy-engine.git
cd alloy-engine
npm ci
npm run build:stable
./target/release/alloy-engine
```

Compilado assim, o Alloy não instala as permissões de acesso, e os aparelhos podem aparecer como **Sem Permissão**. Para só conhecer a interface, `npm run preview` abre uma demonstração com aparelhos simulados.

## Contribuir

Erros, ideias e código são bem-vindos. Comece por [como contribuir](CONTRIBUTING.md).

| Quero… | Leia |
| --- | --- |
| Montar o ambiente, testar e empacotar | [Guia de desenvolvimento](docs/DESENVOLVIMENTO.md) |
| Entender como o projeto é organizado | [Arquitetura](ARCHITECTURE.md) |
| Saber o que mudou em cada versão | [Changelog](CHANGELOG.md) |
| Ver os detalhes de um aparelho | [ASTRO A50](ASTRO_A50.md) · [VATA PRO](REDRAGON_VATA_PRO.md) · [SUPERLIGHT 2 DEX](LOGITECH_DEX.md) |

## Licença e marcas

Software livre sob a [GNU GPL 3.0](LICENSE), sem garantia. As bibliotecas usadas mantêm as próprias licenças, em [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

O Alloy Engine é um projeto independente. **Não é feito, patrocinado nem aprovado pela Logitech, pela ASTRO Gaming ou pela Redragon.** Os nomes dos produtos são marcas dos respectivos donos e servem só para dizer quais aparelhos funcionam.
