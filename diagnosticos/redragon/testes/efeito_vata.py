"""Ensaio autorizado entre Spectrum e Sólido, com restauração no VATA PRO."""
import argparse
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from brilho_vata import get_state, log
from leitura_vata import exchange, locate_vata
from hid_probe import open_hid


MODES = {4: "Spectrum", 6: "Sólido"}


def report(command, mode=None):
    if (command, mode) not in {(1, None), (2, None), (6, 4), (6, 6)}:
        raise ValueError("Comando fora do escopo do ensaio.")
    packet = bytearray(64)
    packet[0] = 4
    packet[3] = command
    if command == 6:
        packet[4] = 1  # Um byte no offset zero, efeito do slot ativo 0.
        packet[8] = mode
    packet[1:3] = sum(packet[3:]).to_bytes(2, "little")
    return bytes(packet)


def send(fd, command, mode=None):
    packet = report(command, mode)
    reply = exchange(fd, packet, lambda data: len(data) == 64 and data[:7] == packet[:7])
    if reply[7]:
        raise RuntimeError(f"Comando 0x{command:02x} com status 0x{reply[7]:02x}.")


def set_mode(fd, mode):
    send(fd, 1)
    try:
        send(fd, 6, mode)
    finally:
        time.sleep(0.010)
        send(fd, 2)


def port_for(raw):
    return next(parent for parent in (raw / "device").resolve().parents
                if (parent / "bcdDevice").is_file())


def enumeration_number(port):
    try:
        return (port / "devnum").read_text().strip()
    except FileNotFoundError:
        return None


def on_port(port, operation):
    raw = locate_vata()
    if port_for(raw) != port:
        raise RuntimeError("A unidade deve voltar à mesma porta USB para restaurar.")
    fd = open_hid(raw)
    try:
        return operation(fd)
    finally:
        os.close(fd)


def observe_reconnect(port, previous):
    deadline = time.monotonic() + 90
    print("Desconecte agora o VATA PRO. Aguarde 5 segundos e reconecte na mesma porta.", flush=True)
    while time.monotonic() < deadline:
        current = enumeration_number(port)
        if current is not None and current != previous:
            # O USB é enumerado antes da publicação do nó hidraw.
            time.sleep(2)
            print(json.dumps({"devnum_original": previous, "devnum_reconectado": current}), flush=True)
            return
        time.sleep(0.2)
    raise TimeoutError("Reconexão USB não foi confirmada na janela de 90 segundos.")


def trial(reconnect):
    print("Observe a iluminação. A alteração será aplicada em 6 segundos.", flush=True)
    time.sleep(6)
    raw = locate_vata()
    port = port_for(raw)
    bus_generation = enumeration_number(port)
    if bus_generation is None:
        raise RuntimeError("Identidade da enumeração USB indisponível.")
    original = on_port(port, get_state)
    log("antes", original)
    mode = original[0][0]
    if mode not in MODES or original[0][1] == 0:
        raise RuntimeError("É necessário Spectrum ou Sólido ativo no slot 0, com brilho acima de zero.")
    alternate = 6 if mode == 4 else 4
    expected = (bytes((alternate,)) + original[0][1:], *original[1:])
    persistent = None
    try:
        on_port(port, lambda fd: set_mode(fd, alternate))
        changed = on_port(port, get_state)
        log("durante", changed)
        if changed != expected:
            raise RuntimeError("A leitura divergiu do único campo esperado.")
        print(f"Efeito {MODES[alternate]} aplicado. Observe teclas e laterais.", flush=True)
        time.sleep(12)
        if reconnect:
            observe_reconnect(port, bus_generation)
            cold = on_port(port, get_state)
            log("apos_reconectar", cold)
            if cold not in (original, expected):
                raise RuntimeError("Estado inesperado após reconectar.")
            persistent = cold == expected
    finally:
        current = on_port(port, get_state)
        if current == expected:
            on_port(port, lambda fd: set_mode(fd, mode))
            current = on_port(port, get_state)
        log("restaurado", current)
        if current != original:
            raise RuntimeError("Não foi possível confirmar a restauração.")
    print(json.dumps({"escrita_confirmada": True, "restauracao_confirmada": True,
                      "efeito_persistiu_apos_reconexao": persistent}), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executar", choices=("troca", "troca-e-reconexao"))
    args = parser.parse_args()
    if args.executar:
        trial(args.executar == "troca-e-reconexao")
        return
    for mode, prefix in ((4, "04 0b 00 06 01 00 00 00 04"),
                         (6, "04 0d 00 06 01 00 00 00 06")):
        if report(6, mode) != bytes.fromhex(prefix).ljust(64, b"\0"):
            raise RuntimeError("Vetor fora do esperado.")
    print("Dois vetores de escrita de efeito conferidos offline.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
