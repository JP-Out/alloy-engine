"""Ensaio manual limitado ao estado observado. Modo temporário exige autorização específica."""
import argparse
import fcntl
import os
import signal
import struct
import subprocess
import time

from receptor import localizar_receptor, registro, vinculo
from detalhes import lista, setor
from sonda import Consulta, exigir, hid, localizar_cabo


def estado(q):
    d = q.get(0x2202, 5)
    exigir(d[0] == 0, "Sensor divergente")
    x, _, y, _, lod = struct.unpack_from(">HHHHB", d, 1)
    return x, y, lod, q.get(0x8061, 2, bytes([int(q.alvo == 1)]))[0]


def enviar(q, campo, valores):
    if campo == "modo":
        exigir(valores in (1, 2), "Modo inválido")
        indice, fn = q.indices[0x8100], 1
        payload = bytes([valores])
    elif campo == 3:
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


def testar_host(q, conferir, dominios, taxa):
    conferir()
    antes = estado(q)
    exigir(antes == (800, 800, 2, taxa), "Original divergente")
    print("onboard", antes, "pedido host", enviar(q, "modo", 2), flush=True)
    time.sleep(0.3)
    modo = q.get(0x8100, 2)[0]
    print("modo lido", modo, flush=True)
    if modo == 2:
        def host():
            conferir(2)

        host()
        original = estado(q)
        print("original host", original, flush=True)
        exigir(estado(q) == original, "Estado host instável")
        x, y, lod, indice = original
        if (x in dominios[0] and y in dominios[1] and lod in (0, 1, 2)
                and 0 <= indice <= taxa):
            passos = []
            for dominio, valor in zip(dominios, (x, y)):
                pos = dominio.index(valor)
                passos.append(dominio[pos+1 if pos+1 < len(dominio) else pos-1])
            passos.extend([lod-1 if lod else 1, indice-1 if indice else 1])
            ciclos(q, host, original, passos)
        else:
            print("Sem domínio para ensaiar ajustes")
        host()
        exigir(estado(q) == original, "Estado host divergente")
        print("retorno onboard", enviar(q, "modo", 1), flush=True)
        time.sleep(0.3)
    conferir()
    exigir(estado(q) == antes, "Estado onboard divergente")
    print("onboard restaurado, slot 1", antes)


def executar(radio, temporario):
    exigir(os.geteuid() != 0, "Use usuário comum")
    localizar = localizar_receptor if radio else localizar_cabo
    usb = localizar()
    node = "/dev/" + usb[0].name
    exigir(subprocess.run(["fuser", node]).returncode == 1, "Interface em uso")
    fd = hid.open_hid(usb[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        exigir(localizar() == usb, "USB mudou")
        if radio:
            vinculo(fd)
            for sub, versao in [(1, "0702"), (2, "0011")]:
                exigir(registro(fd, 0x81, 0xf1, sub)[1:].hex() == versao, "Receptor divergente")
        q = Consulta(fd, 1 if radio else 255)
        identidade = q.identidade()
        exigir(q.get(3, 1, b"\x01")[:8].hex() == "004d504d37030007", "Firmware divergente")
        for f in (0x2202, 0x8061, 0x8100):
            q.descobrir(f)
        def conferir(modo=1):
            exigir(localizar() == usb and q.get(3) == identidade, "Perda de identidade")
            exigir(q.get(0x8100, 2)[0] == modo, "Modo mudou")
            if modo == 1:
                exigir(q.get(0x8100, 4)[:2] == b"\0\1", "Slot mudou")

        conferir()
        exigir(q.get(0x8100)[:9].hex() == "0107010501051000ff", "Perfil divergente")
        perfil = setor(q, 1)
        exigir(q.get(0x2202, 1)[:3].hex() == "00050f", "Sensor divergente")
        dominios = []
        for eixo in (0, 1):
            dominio = lista(q, eixo)
            dominios.append(dominio)
            exigir(dominio[dominio.index(800)+1] == 805, "Passo mudou")
        mascara = 127 if radio else 15
        exigir(q.get(0x8061, 1)[:2] == bytes([0, mascara]), "Taxas divergentes")
        taxa = 6 if radio else 3
        if temporario:
            testar_host(q, conferir, dominios, taxa)
        else:
            ciclos(q, conferir, (800, 800, 2, taxa), (805, 805, 1, taxa-1))
        exigir(setor(q, 1) == perfil, "Perfil mudou")
        print("perfil 1 idêntico")
    finally:
        os.close(fd)


if __name__ == "__main__":
    signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGINT, signal.SIGTERM})
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("transporte", choices=["cabo", "radio"])
    parser.add_argument("--host-temporario", action="store_true")
    args = parser.parse_args()
    executar(args.transporte == "radio", args.host_temporario)
