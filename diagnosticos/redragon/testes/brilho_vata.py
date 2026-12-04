"""Ensaio isolado do brilho do VATA PRO 1.05. Consulte PROTOCOL.md antes de usar."""
import argparse
import hashlib
from functools import partial
import json
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from leitura_vata import close_after, exchange, locate_vata, query


HOLD_SECONDS = 12
ORIGINAL_LEVEL = 5
TEST_LEVELS = (0, 4)
OFFSETS = (0, 42, 84)


def report(command, value=None):
    if (command, value) not in {(1, None), (2, None), (6, 0), (6, 4), (6, 5)}:
        raise ValueError("Transação fora do escopo do ensaio.")
    packet = bytearray(64)
    packet[0] = 4
    packet[3] = command
    if command == 6:
        packet[4] = 1  # Um byte de dados.
        packet[5] = 1  # Offset absoluto do brilho no slot 0.
        packet[8] = value
    packet[1:3] = sum(packet[3:]).to_bytes(2, "little")
    return bytes(packet)


def send(fd, command, value=None):
    packet = report(command, value)
    reply = exchange(fd, packet, lambda data: len(data) == 64 and data[:7] == packet[:7])
    if reply[7] != 0:
        raise RuntimeError(f"Comando 0x{command:02x} com status 0x{reply[7]:02x}.")


def set_brightness(fd, value):
    send(fd, 1)
    try:
        send(fd, 6, value)
    finally:
        time.sleep(0.010)
        send(fd, 2)


def get_state(fd):
    slot = query(fd, 3, 44, 0)[10]
    if slot != 0:
        raise RuntimeError(f"Slot ativo {slot}. O ensaio exige o slot 0.")
    return tuple(query(fd, 5, 42, offset) for offset in OFFSETS)


def log(event, state):
    print(json.dumps({"etapa": event, "slot_ativo": 0,
                      "cabecalhos": [data[:8].hex(" ") for data in state],
                      "sha256_registros_42_bytes": [hashlib.sha256(data).hexdigest() for data in state]},
                     ensure_ascii=False), flush=True)


def trial(fd, level, countdown):
    if countdown:
        print(f"O brilho vai baixar em {countdown} segundos. Olhe para o teclado.", flush=True)
        time.sleep(countdown)
    original = get_state(fd)
    log("antes", original)
    if original[0][1] != ORIGINAL_LEVEL:
        raise RuntimeError(f"O ensaio exige brilho inicial {ORIGINAL_LEVEL}.")
    expected = (original[0][:1] + bytes((level,)) + original[0][2:], *original[1:])
    try:
        set_brightness(fd, level)
        restore_at = time.monotonic() + HOLD_SECONDS
        changed = get_state(fd)
        log("alterado", changed)
        if changed != expected:
            raise RuntimeError("O estado após o ajuste divergiu do esperado.")
        print(f"Observe o teclado. Restauração em {HOLD_SECONDS} segundos.", flush=True)
        time.sleep(max(0, restore_at - time.monotonic()))
    finally:
        current = get_state(fd)
        if current == expected:
            set_brightness(fd, ORIGINAL_LEVEL)
            current = get_state(fd)
        log("estado_final", current)
        if current != original:
            raise RuntimeError("Restauração inconclusiva. A sequência automática foi encerrada.")
    return {"alteracao_e_restauracao_confirmadas_por_leitura": True}


def self_test():
    vectors = (
        (1, None, "04 01 00 01 00 00 00 00 00"),
        (6, 0, "04 08 00 06 01 01 00 00 00"),
        (6, 4, "04 0c 00 06 01 01 00 00 04"),
        (6, 5, "04 0d 00 06 01 01 00 00 05"),
        (2, None, "04 02 00 02 00 00 00 00 00"),
    )
    for command, value, prefix in vectors:
        expected = bytes.fromhex(prefix).ljust(64, b"\0")
        if report(command, value) != expected:
            raise RuntimeError("Relatório diferente do vetor esperado.")
    print(f"{len(vectors)} vetores de 64 bytes conferidos offline.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executar-ensaio-autorizado", action="store_true")
    parser.add_argument("--nivel-teste", type=int, choices=TEST_LEVELS, default=4)
    parser.add_argument("--contagem-visual", action="store_true")
    args = parser.parse_args()
    if args.executar_ensaio_autorizado:
        operation = partial(trial, level=args.nivel_teste, countdown=6 if args.contagem_visual else 0)
        print(json.dumps(close_after(locate_vata(), operation), ensure_ascii=False))
    else:
        self_test()


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
