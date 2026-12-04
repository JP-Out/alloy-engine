"""Ensaios autorizados de velocidade, cor fixa e direção no VATA PRO."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from efeito_vata import get_state, locate_vata, log, on_port, port_for, set_mode
from leitura_vata import exchange


BASE_HEADER = bytes.fromhex("04 05 03 ff 00 ff 00 00")
RED = bytes.fromhex("ff 00 00")
BLUE = bytes.fromhex("00 00 ff")


def report(command, offset=0, data=b""):
    allowed = {
        (1, 0, b""), (2, 0, b""),
        (6, 0, b"\x04"), (6, 0, b"\x0c"),
        (6, 2, b"\x03"), (6, 2, b"\x04"),
        (6, 3, b"\xff"), (6, 3, b"\x00"),
        (6, 4, b"\x00"), (6, 5, RED), (6, 5, BLUE),
    }
    if (command, offset, data) not in allowed:
        raise ValueError("Relatório fora do escopo do ensaio.")
    packet = bytearray(64)
    packet[0] = 4
    packet[3:6] = bytes((command, len(data), offset))
    packet[8:8 + len(data)] = data
    packet[1:3] = sum(packet[3:]).to_bytes(2, "little")
    return bytes(packet)


def send(fd, packet):
    response = exchange(fd, packet, lambda data: len(data) == 64 and data[:7] == packet[:7])
    if response[7] != 0:
        raise RuntimeError(f"Comando 0x{packet[3]:02x} com status 0x{response[7]:02x}.")


def set_parameter(fd, offset, data):
    update = report(6, offset, data)
    send(fd, report(1))
    try:
        if offset == 5:
            # O seletor oficial de cor fixa envia o flag 0 antes da tripla.
            send(fd, report(6, 4, b"\x00"))
        send(fd, update)
    finally:
        time.sleep(0.010)
        send(fd, report(2))


def changed_state(state, offset, data):
    slot, *others = state
    return (slot[:offset] + data + slot[offset + len(data):], *others)


def with_temporary_state(port, label, original, offset, data, action, callback):
    previous = original[0][offset:offset + len(data)]
    expected = changed_state(original, offset, data)
    if on_port(port, get_state) != original:
        raise RuntimeError(f"O estado antes de {label} divergiu do original.")
    try:
        on_port(port, lambda fd: action(fd, data))
        during = on_port(port, get_state)
        log(f"{label}_durante", during)
        if during != expected:
            raise RuntimeError(f"Leitura divergente durante {label}.")
        callback(expected)
    finally:
        current = on_port(port, get_state)
        if current == expected:
            on_port(port, lambda fd: action(fd, previous))
            current = on_port(port, get_state)
        log(f"{label}_apos_restauracao", current)
        if current != original:
            raise RuntimeError(f"Restauração inconclusiva após {label}.")


def observe(message, seconds=12):
    print(message, flush=True)
    time.sleep(seconds)


def baseline():
    port = port_for(locate_vata())
    original = on_port(port, get_state)
    log("antes", original)
    if original[0][:8] != BASE_HEADER:
        raise RuntimeError("O cabeçalho ativo mudou. Compare a leitura antes de executar.")
    return port, original


def trial(include_color):
    port, original = baseline()
    observe("Observe o Spectrum atual. Ensaio de velocidade em 6 segundos.", 6)
    with_temporary_state(port, "velocidade", original, 2, b"\x04",
                         lambda fd, data: set_parameter(fd, 2, data),
                         lambda _: observe("Velocidade 4 confirmada por leitura. Observe o ritmo."))
    if not include_color:
        return
    observe("Ensaio de cor em 6 segundos. Observe também as laterais.", 6)

    def try_color(solid):
        observe("Sólido vermelho. Em 5 segundos, ficará azul por 12 segundos.", 5)
        with_temporary_state(port, "cor", solid, 5, BLUE,
                             lambda fd, data: set_parameter(fd, 5, data),
                             lambda _: observe("Cor azul confirmada por leitura. Observe teclas e laterais."))
        observe("Cor vermelha restaurada. Retorno a Spectrum em 4 segundos.", 4)

    with_temporary_state(port, "modo", original, 0, b"\x06",
                         lambda fd, data: set_mode(fd, data[0]), try_color)


def trial_direction():
    port, original = baseline()
    observe("Corrida das Sombras será aplicado em 6 segundos.", 6)

    def try_direction(animated):
        observe("Direção original FF. Observe o sentido por 8 segundos.", 8)
        with_temporary_state(port, "direcao", animated, 3, b"\x00",
                             lambda fd, data: set_parameter(fd, 3, data),
                             lambda _: observe("Direção 00 confirmada por leitura. Compare o sentido."))
        observe("Direção FF restaurada. Spectrum volta em 4 segundos.", 4)

    with_temporary_state(port, "modo", original, 0, b"\x0c",
                         lambda fd, data: set_parameter(fd, 0, data), try_direction)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executar", choices=("velocidade", "velocidade-e-cor", "direcao"))
    args = parser.parse_args()
    if args.executar == "direcao":
        trial_direction()
        return
    if args.executar:
        trial(args.executar == "velocidade-e-cor")
        return
    vectors = (
        (2, b"\x04", "04 0d 00 06 01 02 00 00 04"),
        (2, b"\x03", "04 0c 00 06 01 02 00 00 03"),
        (4, b"\x00", "04 0b 00 06 01 04 00 00 00"),
        (0, b"\x0c", "04 13 00 06 01 00 00 00 0c"),
        (3, b"\x00", "04 0a 00 06 01 03 00 00 00"),
        (3, b"\xff", "04 09 01 06 01 03 00 00 ff"),
        (5, BLUE, "04 0d 01 06 03 05 00 00 00 00 ff"),
        (5, RED, "04 0d 01 06 03 05 00 00 ff 00 00"),
    )
    for offset, data, prefix in vectors:
        if report(6, offset, data) != bytes.fromhex(prefix).ljust(64, b"\0"):
            raise RuntimeError("Vetor fora do esperado.")
    print(f"{len(vectors)} vetores de parâmetros conferidos offline.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as exc:
        sys.exit(str(exc) or "Ensaio interrompido.")
