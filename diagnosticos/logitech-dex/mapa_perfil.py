"""DEX-PERFIL-2. Mapa e referência cabeada por GET, sem edição de memória."""
import argparse
import fcntl
import os
from pathlib import Path
import struct

import ensaio_perfil as e
from backup_perfil import PASTA, gravar_local, sha, validar
from sonda import Consulta, exigir, hid, localizar_cabo


def mapa(imagem, controle):
    validar(imagem)
    _, modo, slot, sensor, taxa = controle
    exigir(modo[0] == 1 and slot[:2] == b"\0\1", "Modo ou perfil inesperado")
    atual = struct.unpack_from(">xH2xH2xB", sensor)
    perfis = []
    for i in range(1, 6):
        p = imagem[255*i:255*(i+1)]
        niveis = tuple(struct.iter_unpack("<HHB", p[4:29]))
        exigir(p[2] < len(niveis), "Índice inicial inválido")
        if i == 1:
            exigir(niveis[p[2]] == atual and p[1] == taxa[0], "Perfil e GET divergentes")
        perfis.append((i, tuple(p[:4]), niveis))
    return perfis, atual, taxa[0]


def coletar(d41, campo):
    exigir(os.geteuid() != 0, "Use usuário comum")
    original, _, unidade = e.referencia(d41)
    raiz = pasta_campo(campo)
    exigir(not raiz.exists(), "Já existe referência ou ensaio para o campo")
    alvo = localizar_cabo()
    no = Path("/dev") / alvo[0].name
    e.livre(no)
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        e.livre(no, aberto=True)

        def conferir():
            exigir(localizar_cabo() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância mudou")

        conferir()
        q = Consulta(fd, 255)
        exigir(sha(q.identidade()) == unidade, "Unidade divergente")
        for f in (0x8100, 0x2202, 0x8061):
            q.descobrir(f)
        exigir(q.indices[0x8100] == 13, "Índice 8100 divergente")
        a = e.leitura(q, unidade, original, conferir)
        b = e.leitura(q, unidade, original, conferir)
        exigir(a == b, "Duas leituras divergentes")
        perfis, atual, taxa = mapa(a[0], a[3])
        conferir()
    finally:
        os.close(fd)
    raiz.mkdir(mode=0o700)
    gravar_local(raiz, a, b)
    print("Backup duplo", sha(a[0]))
    print("2202 X/Y/LOD", atual, "8061 cabo", taxa)
    for perfil in perfis:
        print(*perfil)


ATIVOS = {
    "ativo-y": (6, 800, 805, 2),
    "ativo-lod": (8, 2, 1, 1),
    "ativo-taxa": (1, 3, 2, 1),
    "ativo-nivel": (9, 1200, 1210, 2),
    "ativo-indice": (2, 0, 1, 1),
    "ativo-radio": (4, 800, 805, 2),
}


def imagem_ativa(original, campo):
    import binascii
    validar(original)
    offset, de, para, tamanho = ATIVOS[campo]
    i = 255 + offset
    exigir(original[i:i+tamanho] == de.to_bytes(tamanho, "little"), "Original inesperado")
    imagem = bytearray(original)
    imagem[i:i+tamanho] = para.to_bytes(tamanho, "little")
    imagem[508:510] = binascii.crc_hqx(imagem[255:508], 0xffff).to_bytes(2, "big")
    validar(imagem)
    delta = [k for k in range(1530) if original[k] != imagem[k]]
    exigir(delta == [i, 508, 509], "Delta fora do campo e CRC")
    exigir(imagem[256] == (2 if campo == "ativo-taxa" else 3), "Taxa armazenada divergente")
    return bytes(imagem)


CAMPOS = {"y": (6, 32, 37), "lod": (8, 2, 1), "cabo": (1, 3, 2)}


LOTES = ("lote-a", "lote-b")


def pasta_campo(campo):
    if campo in LOTES:
        return PASTA / ("perfil-" + campo)
    exigir(campo in (*CAMPOS, "ativo", *ATIVOS), "Campo inválido")
    if campo in ATIVOS:
        return PASTA / ("perfil3-" + campo)
    return PASTA / ("perfil1-x" if campo == "ativo" else "perfil2-" + campo)


def candidato(imagem, campo):
    import binascii
    validar(imagem)
    pos, antes, novo = CAMPOS[campo]
    exigir(imagem[510:519].hex() == "030300002003200302" and imagem[510+pos] == antes,
           "Nível ou taxa inesperados")
    dados = bytearray(imagem)
    dados[510+pos] = novo
    dados[763:765] = binascii.crc_hqx(dados[510:763], 0xffff).to_bytes(2, "big")
    validar(dados)
    delta = [i for i, (a, b) in enumerate(zip(imagem, dados)) if a != b]
    exigir(delta == [510+pos, 763, 764], "Delta inesperado")
    exigir(dados[511] == (2 if campo == "cabo" else 3), "Taxa do perfil 2 divergente")
    return bytes(dados)


def backup_novo(d41, campo):
    import json
    base, _, unidade = e.referencia(d41)
    raiz = pasta_campo(campo)
    e.privado(raiz, True)
    pastas = list(raiz.glob("dex-6b1-*"))
    exigir(len(pastas) == 1, "Referência ausente ou ambígua")
    pasta = pastas[0]
    e.privado(pasta, True)
    for nome in ("manifesto.json", "setores.bin"):
        e.privado(pasta / nome)
    original = (pasta / "setores.bin").read_bytes()
    m = json.loads((pasta / "manifesto.json").read_bytes())
    exigir(original == base and sha(original) == m["sha256"] == e.D41
           and m["unidade_sha256"] == unidade and m["leituras"] == 2 and m["versao"] == 1
           and tuple(m["entidades"]) == e.FW
           and tuple(map(bytes.fromhex, m["contexto"])) == e.CONTEXTO
           and m["setores"] == [sha(original[i:i+255]) for i in range(0, 1530, 255)],
           "Backup cabeado divergente")
    return original, unidade


def referencia_nova(d41, campo):
    original, unidade = backup_novo(d41, campo)
    if campo in ATIVOS:
        return original, imagem_ativa(original, campo), unidade
    if campo == "ativo":
        from ativo import candidato_x
        return original, candidato_x(original), unidade
    return original, candidato(original, campo), unidade


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("campo", choices=(*CAMPOS, "ativo", *ATIVOS, *LOTES))
    args = parser.parse_args()
    coletar(args.d41, args.campo)
