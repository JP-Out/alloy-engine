"""Ensaio reversível de uma tripla RGB no índice 0 do VATA PRO 1.05."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from efeito_vata import get_state, locate_vata, log, on_port, port_for
from leitura_vata import exchange
from parametros_vata import with_temporary_state


SOLID = 6
CUSTOM = 20
RESTORABLE_MODES = {4, SOLID, 12, 16, CUSTOM}
PALETTE_LENGTH = 378
CHUNK = 54
CYAN = b"\x00\xff\xff"
COLORS = (b"\x00\xff\x00", b"\xff\x00\xff", CYAN)


def report(command, length=0, offset=0, data=b""):
    if command in (1, 2):
        valid = length == offset == 0 and not data
    elif command == 6:
        valid = length == len(data) == 1 and offset == 0 and data[0] in RESTORABLE_MODES
    elif command == 0x10:
        valid = length == CHUNK and offset in range(0, PALETTE_LENGTH, CHUNK) and not data
    elif command == 0x11:
        valid = length == len(data) == 3 and offset == 0
    else:
        valid = False
    if not valid:
        raise ValueError("Relatório fora do escopo do ensaio do Esc.")

    packet = bytearray(64)
    packet[0] = 4
    packet[3:5] = bytes((command, length))
    packet[5:7] = offset.to_bytes(2, "little")
    packet[8:8 + len(data)] = data
    packet[1:3] = sum(packet[3:]).to_bytes(2, "little")
    return bytes(packet)


def send(fd, packet):
    try:
        reply = exchange(fd, packet, lambda data: len(data) == 64 and data[:7] == packet[:7])
    except TimeoutError as exc:
        raise TimeoutError(f"Sem resposta ao comando 0x{packet[3]:02x}.") from exc
    if reply[7]:
        raise RuntimeError(f"Comando 0x{packet[3]:02x} retornou status 0x{reply[7]:02x}.")
    return reply


def write(fd, command, data):
    update = report(command, len(data), data=data)
    send(fd, report(1))
    try:
        send(fd, update)
    finally:
        time.sleep(0.010)
        send(fd, report(2))


def read_palette(fd):
    return b"".join(send(fd, report(0x10, CHUNK, offset))[8:8 + CHUNK]
                    for offset in range(0, PALETTE_LENGTH, CHUNK))


def rgb(value):
    return "#" + value.hex().upper()


def log_palette(label, data):
    print(json.dumps({"etapa": label, "esc_rgb": rgb(data[:3]),
                      "sha256_paleta_slot_0": hashlib.sha256(data).hexdigest()}), flush=True)


def compare_color(value, baseline):
    return sum((a - b) ** 2 for a, b in zip(value, baseline))


def test_color(port, config, original_palette, color):
    if on_port(port, read_palette) != original_palette:
        raise RuntimeError("A paleta mudou antes do teste.")
    original_rgb = original_palette[:3]
    solid = config[0][0] == SOLID
    reference = config[0][5:8] if solid else original_palette[6:9]  # Índice 2, F1.
    test_rgb = color or max(COLORS, key=lambda value: min(compare_color(value, original_rgb),
                                                          compare_color(value, reference)))
    if test_rgb == original_rgb:
        raise RuntimeError("O Esc já tem a cor solicitada na paleta.")
    expected = test_rgb + original_palette[3:]
    mode_name = f"Sólido em {rgb(reference)}" if solid else "Customizável com a paleta original"
    print(f"{mode_name}. Observe o Esc e as teclas vizinhas em 6 segundos.", flush=True)
    time.sleep(6)
    if on_port(port, get_state) != config or on_port(port, read_palette) != original_palette:
        raise RuntimeError("O efeito ou a paleta mudou durante a espera.")
    try:
        on_port(port, lambda fd: write(fd, 0x11, test_rgb))
        changed = on_port(port, read_palette)
        log_palette("esc_durante", changed)
        if changed != expected or on_port(port, get_state) != config:
            raise RuntimeError("A configuração divergiu da alteração esperada.")
        print(f"Esc gravado como {rgb(test_rgb)}. Observe por 15 segundos.", flush=True)
        time.sleep(15)
    finally:
        current = on_port(port, read_palette)
        if current == expected and on_port(port, get_state) == config:
            on_port(port, lambda fd: write(fd, 0x11, original_rgb))
            current = on_port(port, read_palette)
        log_palette("paleta_restaurada", current)
        if current != original_palette:
            raise RuntimeError("A restauração da paleta não foi confirmada.")


def trial(mode, color):
    port = port_for(locate_vata())
    initial = on_port(port, get_state)
    log("efeito_inicial", initial)
    if initial[0][0] not in RESTORABLE_MODES or initial[0][1] == 0:
        raise RuntimeError("O ensaio exige efeito restaurável e brilho ativo.")
    if mode == SOLID and not any(initial[0][5:8]):
        raise RuntimeError("A cor global precisa estar visível no Sólido.")
    palette = on_port(port, read_palette)
    log_palette("paleta_inicial", palette)
    if initial[0][0] == mode:
        test_color(port, initial, palette, color)
    else:
        with_temporary_state(port, "efeito_de_teste", initial, 0, bytes((mode,)),
                             lambda fd, data: write(fd, 6, data),
                             lambda config: test_color(port, config, palette, color))
    if on_port(port, get_state) != initial or on_port(port, read_palette) != palette:
        raise RuntimeError("O estado final divergiu do original.")
    print("Efeito, registros de iluminação e paleta originais confirmados.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executar", action="store_true")
    parser.add_argument("--modo", choices=("solido", "customizavel"), default="solido")
    parser.add_argument("--cor", choices=("ciano",))
    args = parser.parse_args()
    if args.executar:
        trial(CUSTOM if args.modo == "customizavel" else SOLID, CYAN if args.cor else None)
        return
    vectors = (
        (report(0x10, 54), "04 46 00 10 36 00 00 00"),
        (report(0x11, 3, data=COLORS[0]), "04 13 01 11 03 00 00 00 00 ff 00"),
        (report(0x11, 3, data=CYAN), "04 12 02 11 03 00 00 00 00 ff ff"),
        (report(0x10, 54, 324), "04 8b 00 10 36 44 01 00"),
    )
    for actual, expected in vectors:
        if actual != bytes.fromhex(expected).ljust(64, b"\0"):
            raise RuntimeError("Vetor diferente do esperado.")
    print(f"{len(vectors)} vetores de leitura da paleta e escrita do Esc conferidos offline.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
