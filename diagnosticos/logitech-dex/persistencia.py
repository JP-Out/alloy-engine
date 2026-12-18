"""Ensaio manual por etapas. Somente marcador X 805 em host autorizado."""
import argparse
import fcntl
import hashlib
import os
from pathlib import Path
import select
import subprocess
import time

from detalhes import lista, setor
from ensaio import enviar, estado
from receptor import localizar_receptor, registro, vinculo
from sonda import Consulta, exigir, hid, localizar_cabo

BASE = (800, 800, 2, 6)
MARCA = (805, 800, 2, 6)


def observar(fd, duracao):
    inicio = time.monotonic()
    fim = inicio + duracao
    print("Início da janela passiva", flush=True)
    while time.monotonic() < fim:
        if not select.select([fd], [], [], max(0, fim-time.monotonic()))[0]:
            break
        r = os.read(fd, 64)
        exigir(r, "Receptor desconectado")
        if len(r) == 7 and r[:3] == b"\x10\x01\x41":
            print("Notificação 41", round(time.monotonic()-inicio, 1),
                  "bit 6", (r[4] >> 6) & 1, flush=True)
    print("Fim da janela passiva", flush=True)


def executar(acao, pasta):
    exigir(os.geteuid() != 0, "Use usuário comum")
    exigir(pasta.resolve().parent == Path("/tmp") and pasta.stat().st_uid == os.getuid()
           and not pasta.stat().st_mode & 0o077, "Use diretório privado temporário")
    referencia = pasta / "dex.sha256"
    cabo = acao in ("ler-cabo", "restaurar-cabo")
    localizar = localizar_cabo if cabo else localizar_receptor
    base = (800, 800, 2, 3) if cabo else BASE
    marca = (805, 800, 2, 3) if cabo else MARCA
    alvo = localizar()
    exigir(subprocess.run(["fuser", "/dev/" + alvo[0].name]).returncode == 1, "Interface ocupada")
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        exigir(localizar() == alvo, "USB mudou")
        if not cabo:
            vinculo(fd)
            for sub, versao in [(1, "0702"), (2, "0011")]:
                exigir(registro(fd, 0x81, 0xf1, sub)[1:].hex() == versao, "Versão do receptor")
        q = Consulta(fd, 255 if cabo else 1)
        identidade = q.identidade()
        exigir(q.get(3, 1, b"\x01")[:8].hex() == "004d504d37030007", "Firmware mudou")
        for f in (0x2202, 0x8061, 0x8100):
            q.descobrir(f)
        exigir(q.get(0x8100)[:9].hex() == "0107010501051000ff", "Perfil divergente")

        def assinatura():
            return hashlib.sha256(identidade + setor(q, 1)).digest()

        def ler():
            exigir(localizar() == alvo and q.get(3) == identidade, "Identidade mudou")
            modo = q.get(0x8100, 2)[0]
            exigir(modo in (1, 2), "Modo desconhecido")
            if modo == 1:
                exigir(q.get(0x8100, 4)[:2] == b"\0\1", "Slot mudou")
            valor = estado(q)
            exigir(estado(q) == valor, "Leitura instável")
            print("modo", modo, "X Y LOD taxa", valor, flush=True)
            return modo, valor

        if acao in ("marcar", "marcar-ciclo"):
            exigir(ler() == (1, BASE), "Original divergente")
            valores = lista(q, 0)
            exigir(valores[valores.index(800)+1] == 805, "Passo mudou")
            if acao == "marcar":
                with referencia.open("xb") as arq:
                    arq.write(assinatura())
            else:
                exigir(referencia.read_bytes() == assinatura(), "Unidade ou setor 1 mudou")
            exigir(ler() == (1, BASE), "Original mudou")
            print("host", enviar(q, "modo", 2), flush=True)
            time.sleep(0.3)
            exigir(ler() == (2, BASE), "Host divergente")
            print("X", enviar(q, 0, MARCA), flush=True)
            time.sleep(0.35)
            exigir(ler() == (2, MARCA), "Marcador não confirmado")
            if acao == "marcar":
                observar(fd, 315)
            return

        exigir(referencia.read_bytes() == assinatura(), "Unidade ou setor 1 mudou")
        modo, valor = ler()
        exigir(valor in (base, marca), "Estado divergente")
        if acao in ("restaurar", "restaurar-cabo"):
            if modo == 2:
                if valor == marca:
                    print("restaurar X", enviar(q, 0, base))
                    exigir(ler() == (2, base), "X não restaurado")
                print("retorno onboard", enviar(q, "modo", 1))
                time.sleep(0.3)
            exigir(ler() == (1, base), "Original não confirmado")
            exigir(assinatura() == referencia.read_bytes(), "Perfil divergente")
            print("Slot 1 e estado original confirmados")
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("acao", choices=["marcar", "marcar-ciclo", "ler", "restaurar", "ler-cabo", "restaurar-cabo"])
    parser.add_argument("pasta", type=Path)
    args = parser.parse_args()
    executar(args.acao, args.pasta)
