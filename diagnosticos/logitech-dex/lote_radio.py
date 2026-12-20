"""DEX. Lotes A e B, um ciclo físico separado por lote, volta somente via cabo."""
import argparse
import binascii
import fcntl
import json
import os
from pathlib import Path
import struct

import backup_perfil as b
import ensaio_perfil as e
from ativo import valores
from mapa_perfil import backup_novo, pasta_campo
from receptor import localizar_receptor, registro, vinculo
from setor_radio import carga
from sonda import Consulta, exigir, hid

PLANOS = {
    "lote-a": (("y", 261, 32, 37), ("lod", 263, 2, 1), ("cabo", 256, 3, 2)),
    "lote-b": (("radio", 255, 6, 5),),
}
FASES = ("get", "ida", "retencao", "volta", "final")


def preparar(base, lote):
    b.validar(base)
    exigir(b.sha(base) == e.D41, "Referência divergente")
    etapas = [("original", base)]
    for nome, pos, de, para in PLANOS[lote]:
        anterior = etapas[-1][1]
        exigir(anterior[pos] == de, "Campo original divergente")
        novo = bytearray(anterior)
        novo[pos] = para
        novo[508:510] = binascii.crc_hqx(novo[255:508], 0xffff).to_bytes(2, "big")
        b.validar(novo)
        exigir([i for i in range(1530) if anterior[i] != novo[i]] == [pos, 508, 509]
               and b.sha(novo) in e.IMAGENS_RADIO, "Delta inesperado")
        etapas.append((nome, bytes(novo)))
    return etapas


def esperado(imagem, radio):
    x, y, lod = struct.unpack_from("<HHB", imagem, 259)
    sensor = struct.pack(">BHHHHB6x", 0, x, x, y, y, lod)
    taxa = imagem[255 if radio else 256]
    return (*e.CONTEXTO[:3], sensor, bytes([taxa])+bytes(15))


def contexto(q, imagem, radio):
    atual = (q.get(0x8100), q.get(0x8100, 2), q.get(0x8100, 4),
             q.get(0x2202, 5), q.get(0x8061, 2, bytes([int(radio)])))
    exigir(atual == esperado(imagem, radio), f"Estado divergente {valores(atual)}")
    return atual


def dupla(q, unidade, imagem, radio, conferir, pasta, log, etapa):
    def ler():
        conferir()
        if radio:
            vinculo(q.fd)
            for sub, valor in [(1, "0702"), (2, "0011"), (4, "0211")]:
                exigir(registro(q.fd, 0x81, 0xf1, sub)[1:].hex() == valor, "FW receptor")
        exigir(b.sha(q.get(3)) == unidade, "Identidade divergente")
        fw = tuple(q.get(3, 1, bytes([i])) for i in (0, 1))
        esperado_fw = (e.FW[0], e.FW[1].replace("c0a0", "40b8")) if radio else e.FW
        exigir(tuple(x.hex() for x in fw) == esperado_fw, "FW mouse")
        estado = contexto(q, imagem, radio)
        blocos = []
        for i in range(6):
            conferir()
            exigir(b.sha(q.get(3)) == unidade, "Identidade mudou")
            bloco = e.setor(q, i)
            exigir(bloco == imagem[i*255:i*255+255], f"Setor {i} divergente")
            blocos.append(bloco)
        exigir(contexto(q, imagem, radio) == estado and b.sha(q.get(3)) == unidade,
               "Contexto mudou")
        conferir()
        return b"".join(blocos), unidade, fw, estado

    a = ler()
    segunda = ler()
    destino = b.gravar_local(pasta / "leituras", a, segunda)
    estado = valores(a[3])
    log(etapa, backup=destino.name, sha256=b.sha(a[0]), estado=estado)
    print(etapa, "dupla", b.sha(a[0]), estado, flush=True)


def anterior(raiz, fase, unidade):
    caminho = raiz / fase / (fase + ".jsonl")
    e.privado(caminho)
    ultimo = json.loads(caminho.read_text().splitlines()[-1])
    exigir(ultimo["evento"] == "confirmada" and ultimo["fase"] == fase
           and ultimo["unidade"] == unidade, "Quarentena ou fase incompleta")
    return ultimo["instancia"]


def executar(d41, lote, fase):
    exigir(os.geteuid() != 0, "Use usuário comum")
    base, unidade = backup_novo(d41, lote)
    etapas = preparar(base, lote)
    raiz = pasta_campo(lote)
    if lote == "lote-b":
        anterior(pasta_campo("lote-a"), "volta", unidade)
    instancias = [anterior(raiz, f, unidade) for f in FASES[:FASES.index(fase)]]
    radio = fase in ("get", "ida", "retencao")
    localizar = localizar_receptor if radio else e.localizar_cabo
    alvo = localizar()
    no = Path("/dev") / alvo[0].name
    e.livre(no)
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"
        if radio:
            exigir(all(x == instancia for x in instancias), "Receptor reenumerado")
        else:
            exigir(instancia not in instancias, "Troca física não confirmada")

        def conferir():
            exigir(localizar() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância ou acesso mudou")

        with e.diario(raiz / fase, fase, instancia, unidade, lote, (fase,)) as log:
            conferir()
            e.livre(no, aberto=True)
            if radio:
                vinculo(fd)
            q = Consulta(fd, 1 if radio else 255)
            exigir(b.sha(q.identidade()) == unidade, "Unidade divergente")
            for f in (0x8100, 0x2202, 0x8061, 0x1004):
                q.descobrir(f)
            exigir(q.indices[0x8100] == 13, "Índice divergente")
            atual = etapas[-1][1] if fase in ("retencao", "volta") else base
            dupla(q, unidade, atual, radio, conferir, raiz, log, "antes")
            if fase == "get":
                log("carga", percentual=carga(q))
            envios = {"ida": etapas[1:], "volta": [("original", base)]}.get(fase, [])
            for nome, imagem in envios:
                exigir(backup_novo(d41, lote) == (base, unidade), "Backup mudou")
                e.livre(no, aberto=True)
                if radio:
                    log("carga", percentual=carga(q))
                    vinculo(fd)
                else:
                    bat = q.get(0x1004, 1)
                    exigir(30 <= bat[0] <= 100 and bat[2] in (1, 2, 3), "Carga USB")
                contexto(q, atual, radio)
                exigir(b.sha(q.get(3)) == unidade, "Identidade mudou")
                log("transacao", campo=nome, origem=b.sha(atual), destino=b.sha(imagem))
                e.transmitir(fd, 13, imagem, conferir, log, ativo=True, radio=radio)
                dupla(q, unidade, imagem, radio, conferir, raiz, log, nome)
                atual = imagem
            conferir()
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("lote", choices=PLANOS)
    parser.add_argument("fase", choices=FASES)
    parser.add_argument("--confirmacao", required=True)
    args = parser.parse_args()
    exigir(args.confirmacao == args.lote + "-" + args.fase, "Confirmação divergente")
    executar(args.d41, args.lote, args.fase)
