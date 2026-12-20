"""Mede intervalos entre quadros de movimento evdev. Sem grab ou gravação de eventos."""
import argparse
import os
from pathlib import Path
import select
import struct
import time

from receptor import localizar_receptor, vinculo
from sonda import Consulta, exigir, hid, localizar_cabo

EVENTO = struct.Struct("@llHHi")


def medir(fd):
    limite = time.monotonic() + 60
    inicio = None
    anterior = None
    intervalos = []
    perdas = 0
    movimento = False
    while time.monotonic() < limite:
        if not select.select([fd], [], [], 0.1)[0]:
            continue
        bloco = os.read(fd, EVENTO.size * 256)
        exigir(bloco, "Nó desconectado")
        for s, us, tipo, codigo, _ in EVENTO.iter_unpack(bloco):
            if tipo == 2 and codigo in (0, 1):
                movimento = True
            elif tipo == 0 and codigo == 3:
                perdas += 1
                movimento = False
                anterior = None
            elif tipo == 0 and codigo == 0:
                if movimento:
                    agora = s * 1000000 + us
                    if inicio is None:
                        inicio = time.process_time()
                        limite = time.monotonic() + 5
                    if anterior is not None:
                        intervalos.append(agora - anterior)
                    anterior = agora
                movimento = False
    exigir(intervalos, "Sem movimento suficiente")
    cpu = time.process_time() - inicio
    intervalos.sort()
    n = len(intervalos)
    print("intervalos", n, "p10/50/90/99 µs", [intervalos[n*p//100] for p in (10, 50, 90, 99)],
          "até 150/300/600/1200 µs", [sum(x <= t for x in intervalos) for t in (150, 300, 600, 1200)],
          "SYN_DROPPED", perdas, "CPU s", round(cpu, 4), "média Hz", round(n*1e6/sum(intervalos)))


def executar(radio):
    exigir(os.geteuid() != 0, "Use usuário comum")
    localizar = localizar_receptor if radio else localizar_cabo
    alvo = localizar()
    usb = next(i for i in alvo[1].parents if (i / "idVendor").exists())
    iface, = [i for i in usb.glob("*:*") if hid.attr(i, "bInterfaceNumber") == "00"]
    evento, = [e for e in Path("/sys/class/input").glob("event*") if iface in e.resolve().parents]
    exigir(int(hid.attr(evento / "device", "capabilities/rel"), 16) & 3 == 3, "Sem X/Y")
    fd = hid.open_hid(alvo[0])
    try:
        exigir(localizar() == alvo, "USB mudou")
        if radio:
            vinculo(fd)
        q = Consulta(fd, 1 if radio else 255)
        identidade = q.identidade()
        for f in (0x8100, 0x8061):
            q.descobrir(f)

        def conferir():
            exigir(localizar() == alvo and q.get(3) == identidade, "Identidade mudou")
            exigir(q.get(0x8100, 2)[0] == 1 and q.get(0x8100, 4)[:2] == b"\0\1", "Modo ou slot mudou")
            exigir(q.get(0x8061, 2, bytes([int(radio)]))[0] == (6 if radio else 3), "Taxa mudou")

        conferir()
        entrada = os.open("/dev/input/" + evento.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        try:
            dev = os.makedev(*map(int, hid.attr(evento, "dev").split(":")))
            exigir(os.fstat(entrada).st_rdev == dev and iface in evento.resolve().parents, "Evento mudou")
            print("Aguardando movimento", flush=True)
            medir(entrada)
        finally:
            os.close(entrada)
        conferir()
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("transporte", choices=["radio", "cabo"])
    executar(parser.parse_args().transporte == "radio")
