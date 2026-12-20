"""Último ensaio. Uma ida pelo enlace 1 do c54d. Restauração somente no cabo."""
import argparse
import fcntl
import os
import json
from pathlib import Path
import time

from ativo import valores
import backup_perfil as b
import ensaio_perfil as e
from mapa_perfil import pasta_campo, referencia_nova
from receptor import localizar_receptor, vinculo
from sonda import Consulta, exigir, hid

CAMPO = "ativo-radio"


def carga(q):
    a = q.get(0x1004, 1)
    time.sleep(0.5)
    exigir(a == q.get(0x1004, 1), "Indicador de carga instável")
    print("Bateria", tuple(a[:4]), flush=True)
    exigir(50 <= a[0] <= 100 and a[1] in (4, 8) and a[2] == 0, "Carga insuficiente")
    return a[0]


def dupla(fd, conferir, unidade, esperado, raiz, etapa, log, inicial):
    def ler():
        dados = b.leitura(fd, conferir)
        imagem, assinatura, fw, controle = dados
        exigir(assinatura == unidade and imagem == esperado, "Unidade ou memória divergente")
        exigir(fw[0].hex() == e.FW[0] and fw[1].hex() == e.FW[1].replace("c0a0", "40b8"),
               "Firmware por rádio divergente")
        exigir(controle[:3] == e.CONTEXTO[:3] and controle[4] == b"\6"+bytes(15),
               "Perfil ou taxa por rádio divergente")
        x, padrao, y, yp, lod, _ = valores(controle)
        opcoes = (800,) if inicial else (800, 805)
        exigir(x in opcoes and padrao in opcoes and (y, yp, lod) == (800, 800, 2)
               and controle[3][0] == 0 and controle[3][10:] == bytes(6),
               "Sensor divergente")
        return dados

    a = ler()
    segunda = ler()
    pasta = b.gravar_local(raiz / "leituras", a, segunda)
    estado = valores(a[3])
    log(etapa, backup=pasta.name, sha256=b.sha(a[0]), estado=estado)
    print(etapa, "dupla", b.sha(a[0]), estado, flush=True)


def executar(d41, fase):
    exigir(os.geteuid() != 0 and fase in ("get", "ida", "retencao"), "Etapa inválida")
    base, candidato, unidade = referencia_nova(d41, CAMPO)
    raiz = pasta_campo(CAMPO)
    if fase != "get":
        anterior = raiz / ("get/get.jsonl" if fase == "ida" else "diario/ida.jsonl")
        e.privado(anterior)
        evento = json.loads(anterior.read_text().splitlines()[-1])
        exigir(evento["evento"] == "confirmada" and evento["unidade"] == unidade
               and not (raiz / "diario/volta.jsonl").exists(), "Fase fora de ordem")
    alvo = localizar_receptor()
    no = Path("/dev") / alvo[0].name
    e.livre(no)
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        e.livre(no, aberto=True)

        def conferir():
            exigir(localizar_receptor() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância ou permissão alterada")

        def consulta(log):
            conferir()
            vinculo(fd)
            q = Consulta(fd, 1)
            exigir(b.sha(q.identidade()) == unidade, "Unidade divergente")
            for f in (0x8100, 0x1004):
                q.descobrir(f)
            exigir(q.indices[0x8100] == 13, "Índice 8100 divergente")
            antes = candidato if fase == "retencao" else base
            dupla(fd, conferir, unidade, antes, raiz, "antes", log, fase != "retencao")
            if fase != "retencao":
                log("bateria", percentual=carga(q))
            if fase == "ida":
                exigir(referencia_nova(d41, CAMPO) == (base, candidato, unidade), "Backup mudou")
                e.livre(no, aberto=True)
                vinculo(fd)
                exigir(b.sha(q.get(3)) == unidade, "Identidade alterada")
                log("transacao", origem=b.sha(base), destino=b.sha(candidato))
                e.transmitir(fd, 13, candidato, conferir, log, ativo=True, radio=True)
                dupla(fd, conferir, unidade, candidato, raiz, "depois", log, False)
            conferir()

        instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"
        if fase == "ida":
            with e.diario(raiz / "diario", fase, instancia, unidade, CAMPO) as log:
                consulta(log)
        else:
            with e.diario(raiz / fase, fase, instancia, unidade, CAMPO, (fase,)) as log:
                consulta(log)
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("fase", choices=("get", "ida", "retencao"))
    parser.add_argument("--confirmacao", required=True)
    args = parser.parse_args()
    exigir(args.confirmacao == "radio-x-" + args.fase, "Confirmação divergente")
    executar(args.d41, args.fase)
