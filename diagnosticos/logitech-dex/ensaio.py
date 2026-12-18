"""Ensaio manual limitado ao estado observado. Nenhuma escrita 8100."""
import fcntl
import os
import signal
import struct
import subprocess
import time

from detalhes import lista, setor
from sonda import Consulta, exigir, hid, localizar_cabo


def estado(q):
    d = q.get(0x2202, 5)
    exigir(d[0] == 0, "Sensor divergente")
    x, _, y, _, lod = struct.unpack_from(">HHHHB", d, 1)
    return x, y, lod, q.get(0x8061, 2)[0]


def enviar(q, campo, valores):
    if campo == 3:
        indice, fn = q.indices[0x8061], 3
        payload = bytes([valores[3]])
    else:
        indice, fn = q.indices[0x2202], 6
        payload = struct.pack(">BHHB", 0, *valores[:3])
    chave = bytes([q.alvo, indice, fn * 16 + 11])
    erro = bytes([q.alvo, 255]) + chave[1:]
    pacote = (b"\x11" + chave + payload).ljust(20, b"\0")
    r = hid.exchange(q.fd, pacote, lambda b: b[1:4] == chave or b[1:5] == erro)
    exigir(len(r) == 20 and r[0] == 17, "Resposta inválida")
    return f"erro {r[5]:02x}" if r[1:5] == erro else "ACK"


def ciclos(q, conferir, original, passos):
    for i, passo in enumerate(passos):
        alvo = list(original)
        alvo[i] = passo
        alvo = tuple(alvo)
        conferir()
        antes = estado(q)
        exigir(antes == original, "Estado mudou")
        print("XYLT"[i], antes, "pedido", alvo, flush=True)
        resposta = enviar(q, i, alvo)
        conferir()
        lido = estado(q)
        print(resposta, "GET", lido, flush=True)
        exigir(lido in (antes, alvo), "Mudança parcial ou externa")
        time.sleep(0.35)
        conferir()
        observado = estado(q)
        print("segunda leitura", observado, flush=True)
        exigir(observado == lido, "Leituras divergentes")
        if lido == alvo:
            print("restaurar", enviar(q, i, antes), flush=True)
            conferir()
            exigir(estado(q) == antes, "Falha ao restaurar")
        print("original confirmado", antes, flush=True)


def executar():
    exigir(os.geteuid() != 0, "Use usuário comum")
    usb = localizar_cabo()
    node = "/dev/" + usb[0].name
    exigir(subprocess.run(["fuser", node]).returncode == 1, "Interface em uso")
    fd = hid.open_hid(usb[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        exigir(localizar_cabo() == usb, "USB mudou")
        q = Consulta(fd, 255)
        identidade = q.identidade()
        exigir(q.get(3, 1, b"\x01")[:8].hex() == "004d504d37030007", "Firmware divergente")
        for f in (0x2202, 0x8061, 0x8100):
            q.descobrir(f)
        def conferir():
            exigir(localizar_cabo() == usb and q.get(3) == identidade, "Perda de identidade")
            exigir(q.get(0x8100, 2)[0] == 1 and q.get(0x8100, 4)[:2] == b"\0\1", "Modo/slot mudou")

        conferir()
        exigir(q.get(0x8100)[:9].hex() == "0107010501051000ff", "Perfil divergente")
        perfil = setor(q, 1)
        exigir(q.get(0x2202, 1)[:3].hex() == "00050f", "Sensor divergente")
        for eixo in (0, 1):
            dominio = lista(q, eixo)
            exigir(dominio[dominio.index(800)+1] == 805, "Passo mudou")
        exigir(q.get(0x8061, 1)[:2] == b"\0\x0f", "Taxas divergentes")
        ciclos(q, conferir, (800, 800, 2, 3), (805, 805, 1, 2))
        exigir(setor(q, 1) == perfil, "Perfil mudou")
        print("perfil 1 idêntico")
    finally:
        os.close(fd)


if __name__ == "__main__":
    signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGINT, signal.SIGTERM})
    executar()
