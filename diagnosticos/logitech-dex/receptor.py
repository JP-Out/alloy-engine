"""Somente GET do receptor LIGHTSPEED. O vínculo não demonstra presença."""
import argparse
import os
import subprocess

from sonda import Consulta, exigir, hid, localizar


def localizar_receptor(*, requer_acesso=True):
    return localizar("c54d", "1404", "USB Receiver", requer_acesso=requer_acesso)


def registro(fd, comando, reg, sub):
    exigir((comando, reg, sub) == (0x83, 0xb5, 0x20) or
           ((comando, reg) == (0x81, 0xf1) and sub in (1, 2, 4)), "GET não previsto")
    chave = bytes([255, comando, reg, sub])
    erro = bytes([255, 0x8f, comando, reg])
    pedido = b"\x10" + chave + bytes(2)
    r = hid.exchange(fd, pedido, lambda b: b[1:5] in (chave, erro))
    exigir(r[1:5] != erro, f"Registro {reg:02x}/{sub:02x} erro {r[5]:02x}")
    tamanho = (17, 20) if comando == 0x83 else (16, 7)
    exigir((r[0], len(r)) == tamanho, "Formato de registro divergente")
    return r[4:]


def vinculo(fd):
    dados = registro(fd, 0x83, 0xb5, 0x20)
    exigir(dados[3:5].hex() == "40b8", "WPID divergente")
    print("slot 1 WPID 40b8", flush=True)


def consultar(mouse=False):
    exigir(os.geteuid() != 0, "Use usuário comum")
    alvo = localizar_receptor()
    exigir(subprocess.run(["fuser", "/dev/" + alvo[0].name]).returncode == 1, "Interface em uso")
    fd = hid.open_hid(alvo[0])
    try:
        exigir(localizar_receptor() == alvo, "Reenumeração")
        vinculo(fd)
        for sub in (1, 2, 4):
            print("F1", sub, registro(fd, 0x81, 0xf1, sub)[1:].hex(), flush=True)
        if mouse:
            q = Consulta(fd, 1)
            q.leituras()
            print("8061.2 seletor 1", q.get(0x8061, 2, b"\x01").hex())
        exigir(localizar_receptor() == alvo, "Reenumeração")
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mouse", action="store_true")
    consultar(parser.parse_args().mouse)
