#!/usr/bin/bash
# Repositório local do pacman para a Stable (REF-089).
#
#   configurar [versão] [--de <pasta>]   publica a versão e declara o repositório no pacman.conf
#   atualizar  [versão] [--de <pasta>]   publica outra versão, mais nova ou mais antiga
#   estado                               somente leitura, sem root
#   remover                              tira o repositório do pacman.conf e apaga a pasta dele
#
# Sem versão, vale a última release. O pacote vem do GitHub pelo `gh` já
# autenticado do usuário, ou de uma pasta com o pacote e o SHA256SUMS (--de).
# Nada roda sozinho, e nenhum comando instala, atualiza ou remove o Alloy: isso
# é do pacman. Credenciais nunca vão para a pasta nem para o pacman.conf.
#
# A pasta fica fora do diretório pessoal porque o pacman baixa como o usuário
# `alpm`, que não entra em /home. Ela é do root porque o pacote não é assinado
# (`SigLevel = Never`): quem escreve nela instala código como root.
set -euo pipefail

repo=alloy-engine
github=JP-Out/alloy-engine
pasta=/srv/alloy-engine
conf=/etc/pacman.conf
inicio="# >>> repositório local do Alloy Engine (packaging/arch/repositorio.sh)"
fim="# <<< repositório local do Alloy Engine"

erro() { echo "erro: $*" >&2; exit 1; }
uso() { sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//p}' "$0"; }
declarado() { grep -qxF "$inicio" "$conf"; }
oferecida() { bsdtar -tf "$pasta/$repo.db" 2>/dev/null | sed -n "s|^$repo-\(.*\)/desc\$|\1|p" || true; }

sem_outra_secao() {
  local repos
  declarado && return
  repos=$(pacman-conf --repo-list) || erro "o pacman não consegue ler $conf; corrija-o antes"
  ! grep -qxF "$repo" <<< "$repos" || erro "$conf já tem outra seção [$repo]; tire-a antes"
}

# Confere o hash e a identidade de um pacote já em lugar próprio.
conferir() { # <pacote> <sha256>
  [[ $(sha256sum < "$1" | cut -d' ' -f1) == "$2" ]] || erro "o SHA256 de ${1##*/} não confere; nada foi publicado"
  local info nome ver arq
  info=$(bsdtar -xOf "$1" .PKGINFO) || erro "${1##*/} não é um pacote do pacman"
  nome=$(sed -n 's/^pkgname = //p' <<< "$info")
  ver=$(sed -n 's/^pkgver = //p' <<< "$info")
  arq=$(sed -n 's/^arch = //p' <<< "$info")
  [[ ${1##*/} == "$nome-$ver-$arq.pkg.tar.zst" && $nome == "$repo" ]] ||
    erro "${1##*/} não corresponde ao pacote que contém ($nome $ver $arq)"
}

# --- Partes com root, chamadas só por este script via sudo ---

root_publicar() { # <pacote> <sha256>
  umask 022
  [[ ! -L $pasta ]] || erro "$pasta é um link simbólico"
  install -d -o root -g root -m 755 "$pasta"
  tmp=$(mktemp -d "$pasta/.entrada.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  # Confere a cópia do root, e não o arquivo do usuário, que ainda pode mudar.
  local novo=$tmp/${1##*/}
  install -m 644 "$1" "$novo"
  conferir "$novo" "$2"
  mv -f "$novo" "$pasta/"
  # Sem --prevent-downgrade: oferecer uma versão anterior é o caminho de volta.
  repo-add -q "$pasta/$repo.db.tar.gz" "$pasta/${1##*/}"
  # Um download interrompido ou de arquivo estragado fica no cache e impede o próximo.
  rm -f "/var/cache/pacman/pkg/$repo"-*.part
}

# Troca o pacman.conf inteiro de uma vez, com cópia do anterior ao lado.
root_trocar_conf() { # <arquivo novo>
  pacman-conf --config "$1" > /dev/null || erro "o pacman recusou a configuração nova; nada mudou"
  cp -p "$conf" "$conf.antes-do-alloy"
  mv -f "$1" "$conf"
}

root_declarar() {
  conf=$(readlink -f "$conf")
  ! declarado || return 0
  [[ -r $pasta/$repo.db ]] || erro "$pasta ainda não tem o repositório"
  sem_outra_secao
  novo=$(mktemp "$conf.XXXXXX")
  trap 'rm -f "$novo"' EXIT
  cp -p "$conf" "$novo"
  # Por último: num nome repetido, os repositórios do sistema vencem.
  cat >> "$novo" << EOF

$inicio
# Se o pacman não encontrar $repo.db, a pasta abaixo sumiu ou está vazia, e o
# pacman -Syu para. Para voltar a atualizar o sistema, apague este bloco, até a
# linha "# <<<"; o Alloy continua instalado. Para refazer a pasta, rode
# packaging/arch/repositorio.sh atualizar, no projeto do Alloy Engine.
[$repo]
SigLevel = Never
Server = file://$pasta
$fim
EOF
  root_trocar_conf "$novo"
}

root_remover() {
  conf=$(readlink -f "$conf")
  if declarado; then
    grep -qxF "$fim" "$conf" || erro "o bloco do Alloy em $conf está sem a linha final; apague-o à mão"
    novo=$(mktemp "$conf.XXXXXX")
    trap 'rm -f "$novo"' EXIT
    cp -p "$conf" "$novo"
    # Tira o bloco e a linha vazia que o precede.
    awk -v i="$inicio" -v f="$fim" '
      $0 == i { dentro = 1; vazia = 0; next }
      dentro { if ($0 == f) dentro = 0; next }
      vazia { print ""; vazia = 0 }
      $0 == "" { vazia = 1; next }
      { print }
      END { if (vazia) print "" }' "$conf" > "$novo"
    root_trocar_conf "$novo"
  fi
  rm -f "/var/lib/pacman/sync/$repo.db"
  [[ -d $pasta && ! -L $pasta ]] || return 0
  # Só o que este script criou; qualquer outro arquivo mantém a pasta.
  rm -f "$pasta/$repo".{db,files}{,.tar.gz,.tar.gz.old} "$pasta/$repo"-*.pkg.tar.zst
  rmdir "$pasta" || echo "aviso: $pasta tem outros arquivos e foi mantida" >&2
}

if [[ ${1:-} == --root ]]; then
  ((EUID == 0)) || erro "uso interno"
  "root_$2" "${@:3}"
  exit
fi

# --- Partes do usuário ---

como_root() { sudo -- /usr/bin/bash "$(readlink -f "$0")" --root "$@"; }

baixar() { # <versão ou vazio> <pasta>
  local rota=latest arquivos nome url
  [[ -z $1 ]] || rota=tags/v$1
  arquivos=$(gh api "repos/$github/releases/$rota" --jq '.assets[] | [.name, .url] | @tsv') ||
    erro "não consegui consultar a release${1:+ v$1}; confira a versão e o \`gh auth status\`"
  while IFS=$'\t' read -r nome url; do
    [[ $nome == SHA256SUMS || $nome =~ ^$repo-[0-9.]+-[0-9]+-x86_64\.pkg\.tar\.zst$ ]] || continue
    echo "Baixando $nome..."
    gh api -H 'Accept: application/octet-stream' "$url" > "$2/$nome" || erro "o download de $nome falhou"
  done <<< "$arquivos"
}

publicar() { # [versão] [--de <pasta>]
  local versao='' origem='' pacotes sha
  while (($#)); do
    case $1 in
      --de) [[ -d ${2:-} ]] || erro "--de pede uma pasta existente"; origem=$2; shift 2 ;;
      -*) erro "opção desconhecida: $1" ;;
      *) versao=${1#v}; shift ;;
    esac
  done
  [[ -z $versao || $versao =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || erro "versão inválida: $versao"
  if [[ -z $origem ]]; then
    command -v gh > /dev/null || erro "falta o github-cli (gh); sem ele, use --de <pasta>"
    origem=$(mktemp -d)
    # shellcheck disable=SC2064
    trap "rm -rf '$origem'" EXIT
    baixar "$versao" "$origem"
  fi
  shopt -s nullglob
  if [[ -n $versao ]]; then
    pacotes=("$origem/$repo-$versao"-*-x86_64.pkg.tar.zst)
  else
    pacotes=("$origem/$repo"-[0-9]*-x86_64.pkg.tar.zst)
  fi
  ((${#pacotes[@]} == 1)) || erro "esperava um pacote ${versao:+da $versao }em $origem e achei ${#pacotes[@]}; informe a versão"
  [[ -f $origem/SHA256SUMS ]] || erro "falta o SHA256SUMS em $origem"
  sha=$(awk -v n="${pacotes[0]##*/}" '$2 == n || $2 == "*" n { print $1 }' "$origem/SHA256SUMS")
  [[ $sha =~ ^[0-9a-f]{64}$ ]] || erro "o SHA256SUMS não traz um hash para ${pacotes[0]##*/}"
  conferir "${pacotes[0]}" "$sha"
  como_root publicar "$(readlink -f "${pacotes[0]}")" "$sha"
  echo "Repositório: $(oferecida)"
}

orientar() {
  local nova atual
  nova=$(oferecida)
  atual=$(pacman -Q "$repo" 2>/dev/null | cut -d' ' -f2) || true
  if [[ -z $atual ]]; then
    echo "Para instalar: sudo pacman -Syu $repo"
  elif (($(vercmp "$nova" "$atual") > 0)); then
    echo "Instalada: $atual. Feche o Alloy pela bandeja (Sair) e rode: sudo pacman -Syu"
  elif (($(vercmp "$nova" "$atual") < 0)); then
    echo "Instalada: $atual, mais nova. Antes de voltar, leia \"Retorno para versões anteriores\" no CHANGELOG.md."
    echo "Depois, feche o Alloy pela bandeja (Sair) e rode: sudo pacman -U $pasta/$repo-$nova-x86_64.pkg.tar.zst"
  else
    echo "Instalada: $atual, a mesma do repositório."
  fi
}

estado() {
  local nova
  nova=$(oferecida)
  if declarado; then echo "pacman.conf: declarado"; else echo "pacman.conf: não declarado"; fi
  if [[ -n $nova ]]; then
    echo "$pasta: oferece a $nova"
    orientar
  else
    echo "$pasta: ausente ou vazia"
    ! declarado || erro "o pacman -Syu vai parar; rode \`$0 atualizar\` ou \`$0 remover\`"
  fi
}

comando=${1:-}
[[ $# -eq 0 ]] || shift
case $comando in
  configurar | atualizar | remover) ((EUID != 0)) || erro "rode como usuário comum; o script pede o sudo quando precisa" ;;
esac
case $comando in
  configurar)
    sem_outra_secao
    publicar "$@"
    como_root declarar
    orientar
    ;;
  atualizar)
    publicar "$@"
    declarado || echo "aviso: o repositório não está no pacman.conf; rode \`$0 configurar\`" >&2
    orientar
    ;;
  estado) estado ;;
  remover)
    como_root remover
    echo "Repositório removido. O Alloy continua instalado; para tirá-lo: sudo pacman -R $repo"
    ;;
  *)
    uso
    [[ -z $comando || $comando == --help || $comando == -h ]] || exit 2
    ;;
esac
