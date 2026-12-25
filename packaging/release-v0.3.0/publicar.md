# Publicar a v0.3.0 no GitHub

Só depois de João Pedro instalar o pacote da tag, confirmar `0.3.0 · 623aebb` em Sobre e a janela sem barra, e dar o ok da publicação. Se algo falhar, não publicar: a tag não se move, e a correção sai como 0.3.1.

No computador dele, com `notas-da-release.md` copiado para a pasta do pacote:

```sh
set -eu
cd ~/alloy-engine-private/empacotamento/0.3.0-1/release
sha256sum -c SHA256SUMS
echo 'b18708b2f6963ee7ad24b965ae3b798e5433abb70b458209f748656fbdd7ee2b  alloy-engine-0.3.0-1-x86_64.pkg.tar.zst' | sha256sum -c
echo '0a33c87f4bc94c1646912772fa41b07a13fc81db813aefb3233af6e8fd19399a  notas-da-release.md' | sha256sum -c

gh release create v0.3.0 --repo JP-Out/alloy-engine --verify-tag --latest \
  --title 'Alloy Engine v0.3.0' --notes-file notas-da-release.md \
  alloy-engine-0.3.0-1-x86_64.pkg.tar.zst SHA256SUMS
```

Depois, conferir o que foi publicado:

```sh
gh release view v0.3.0 --repo JP-Out/alloy-engine --json tagName,isDraft,isPrerelease,assets,url
d=$(mktemp -d); gh release download v0.3.0 --repo JP-Out/alloy-engine --dir "$d"
(cd "$d" && sha256sum -c SHA256SUMS)
```
