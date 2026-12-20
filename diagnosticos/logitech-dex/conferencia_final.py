"""DEX. Conferência final somente GET após um ciclo natural, pelo cabo ou pelo receptor."""
import argparse
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path

import backup_perfil as b
import ensaio_perfil as e
from lote_radio import dupla
from mapa_perfil import backup_novo
from receptor import localizar_receptor, vinculo
from setor_radio import carga
from sonda import Consulta, exigir, hid

RAIZ = b.PASTA / "conferencia-final"


def executar(d41, transporte):
    exigir(os.geteuid() != 0, "Use usuário comum")
    base, unidade = backup_novo(d41, "lote-b")
    exigir(b.sha(base) == e.D41, "Referência divergente")
    radio = transporte == "radio"
    localizar = localizar_receptor if radio else e.localizar_cabo
    alvo = localizar()
    no = Path("/dev") / alvo[0].name
    e.livre(no)
    e.privado(RAIZ, True) if RAIZ.exists() else RAIZ.mkdir(mode=0o700)
    diario = RAIZ / (transporte + ".jsonl")
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"

        def conferir():
            exigir(localizar() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância ou acesso mudou")

        def log(evento, **dados):
            linha = {"utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                     "evento": evento, "transporte": transporte, "instancia": instancia, **dados}
            with os.fdopen(os.open(diario, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600),
                           "a") as arq:
                arq.write(json.dumps(linha) + "\n")
                arq.flush()
                os.fsync(arq.fileno())

        conferir()
        e.livre(no, aberto=True)
        if radio:
            vinculo(fd)
        q = Consulta(fd, 1 if radio else 255)
        exigir(b.sha(q.identidade()) == unidade, "Unidade divergente")
        for f in (0x8100, 0x2202, 0x8061, 0x1004):
            q.descobrir(f)
        exigir(q.indices[0x8100] == 13, "Índice divergente")
        dupla(q, unidade, base, radio, conferir, RAIZ, log, "final")
        if radio:
            log("carga", percentual=carga(q))
        conferir()
        log("confirmada", sha256=e.D41)
        print("Conferência final confirmada", flush=True)
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("transporte", choices=("cabo", "radio"))
    args = parser.parse_args()
    executar(args.d41, args.transporte)
