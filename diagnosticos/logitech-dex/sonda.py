"""Inventário e consultas HID++ do DEX. Saída privada, fora do Git."""
import argparse
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import hid_probe as hid


def exigir(ok, motivo):
    if not ok:
        raise RuntimeError(motivo)


def inventario():
    for usb in sorted(hid.USB.iterdir()):
        if hid.usb_id(usb) not in hid.DEX:
            continue
        print(hid.usb_id(usb), hid.attr(usb, "product"), hid.attr(usb, "bcdDevice"), hid.attr(usb, "speed"))
        for iface in hid.interfaces(usb):
            print("interface", hid.attr(iface, "bInterfaceNumber"), hid.attr(iface, "bInterfaceProtocol"),
                  [(ep.name, hid.attr(ep, "wMaxPacketSize"), hid.attr(ep, "bInterval"))
                   for ep in iface.glob("ep_*")])
            for raw in hid.hid_interfaces(iface):
                info = hid.raw_info(raw)
                print(raw.name, info["rw_for_process"], info["descriptor_sha256"])
                print(" ".join("{usage_page}/{usage}/{report_id}/{direction}/{bytes_with_id}".format(**r)
                               for r in info["reports"]))
                for line in hid.attr(raw / "device", "uevent").splitlines():
                    if line.startswith(("HID_ID=", "HID_NAME=")):
                        print(line)


GET = {0: {0}, 1: {0, 1}, 3: {0, 1}, 0x1004: {0, 1},
       0x2202: {0, 1, 2, 5}, 0x8061: {0, 1, 2}, 0x8100: {0, 2, 4, 5}}


class Consulta:
    def __init__(self, fd, alvo):
        self.fd, self.alvo = fd, alvo
        self.indices = {0: 0}

    def get(self, recurso, fn=0, dados=b""):
        exigir(fn in GET[recurso], "GET desconhecido")
        chave = bytes([self.alvo, self.indices[recurso], fn * 16 + 11])
        pacote = (b"\x11" + chave + dados).ljust(20, b"\0")
        erro = bytes([self.alvo, 255]) + chave[1:]
        r = hid.exchange(self.fd, pacote, lambda b: b[1:4] == chave or b[1:5] == erro)
        exigir(len(r) == 20 and r[0] == 17, "Formato inesperado")
        exigir(r[1:5] != erro, f"Erro HID++ {recurso:04x}.{fn} código {r[5]:02x}")
        return r[4:]

    def descobrir(self, recurso):
        idx = self.get(0, 0, recurso.to_bytes(2, "big"))[0]
        exigir(idx and idx not in self.indices.values(), "Índice ausente ou duplicado")
        self.indices[recurso] = idx

    def identidade(self):
        self.descobrir(3)
        d = self.get(3)
        exigir(d[6] == 12 and d[7:13].hex() == "40b8c0a00000", "Modelo divergente")
        print("DEX", d[7:13].hex(), "transportes", d[6], "entidades", d[0])
        return d

    def tabela(self):
        self.descobrir(1)
        for i in range(1, self.get(1)[0] + 1):
            item = self.get(1, 1, bytes([i]))
            f = int.from_bytes(item[:2], "big")
            exigir(self.indices.get(f, i) == i and f, "Tabela inconsistente")
            self.indices[f] = i
            print(i, item.hex())

    def leituras(self):
        d = self.identidade()
        self.tabela()
        for i in range(d[0]):
            print("firmware", i, self.get(3, 1, bytes([i])).hex())
        for f, funcoes in [(0x1004, [0, 1]), (0x2202, [0, 1, 5]),
                           (0x8061, [1, 2]), (0x8100, [0, 2, 4])]:
            if f not in self.indices:
                continue
            for fn in funcoes:
                print(f"{f:04x}.{fn}", self.get(f, fn).hex())
        from detalhes import detalhes
        detalhes(self)
        exigir(self.get(3) == d, "Identidade mudou")


def localizar_cabo(*, requer_acesso=True):
    return localizar("c0a0", "3703", "PRO X 2 DEX", requer_acesso=requer_acesso)


def localizar(pid, revisao, produto, *, requer_acesso=True):
    candidatos = [u for u in hid.USB.iterdir() if hid.usb_id(u) in hid.DEX]
    exigir(len(candidatos) == 1, "Isole um transporte do DEX")
    usb = candidatos[0]
    exigir(hid.usb_id(usb) == ("046d", pid) and hid.attr(usb, "bcdDevice") == revisao
           and hid.attr(usb, "product") == produto, "USB divergente")
    # Só o nó da própria interface. O kernel pode criar outro, abaixo dele, por mouse pareado.
    raw, = [r for i in hid.interfaces(usb) if hid.attr(i, "bInterfaceNumber") == "02"
            for r in hid.hid_interfaces(i) if (r / "device").resolve().parent == i.resolve()]
    info = hid.raw_info(raw)
    exigir(info["descriptor_sha256"] ==
           "d0eeed76ea11ef958a199263e9be1a5399e7365c45d5c2726d1e6778140912ee", "Descritor divergente")
    exigir(not requer_acesso or info["rw_for_process"], "Sem acesso à interface 02")
    return raw, raw.resolve(), hid.attr(usb, "devnum")


def consultar_cabo():
    exigir(os.geteuid() != 0, "Use usuário comum")
    alvo = localizar_cabo()
    fd = hid.open_hid(alvo[0])
    try:
        exigir(localizar_cabo() == alvo, "Reenumeração")
        Consulta(fd, 255).leituras()
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("acao", choices=["inventario", "cabo"])
    args = parser.parse_args()
    if args.acao == "inventario":
        inventario()
    else:
        consultar_cabo()
