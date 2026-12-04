"""Confere o protocolo do VATA PRO 1.05 com as consultas 03 e 05 do configurador."""
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from hid_probe import VATA, close_after, exchange, locate


DESCRIPTOR_SHA256 = "ea2e204fc946eb7e438460da1c3405768fe9cf83f94cc0592bb6dc6e843b0762"
QUERIES = {(0x03, 0x2C, 0), *((0x05, length, offset)
                             for length in (8, 42) for offset in (0, 42, 84))}


def query(fd, command, length, offset):
    if (command, length, offset) not in QUERIES:
        raise ValueError("Consulta fora da lista de leituras do ensaio.")
    request = bytearray(64)
    request[0] = 4
    request[3:5] = bytes((command, length))
    request[5:7] = offset.to_bytes(2, "little")
    request[1:3] = sum(request[3:]).to_bytes(2, "little")
    response = exchange(fd, request, lambda data: len(data) == 64 and data[:7] == request[:7])
    if response[7] != 0:
        raise RuntimeError(f"Resposta EVision com status 0x{response[7]:02x}.")
    return response[8:8 + length]


def read_configuration(fd):
    result = {}
    try:
        capabilities = query(fd, 0x03, 0x2C, 0)
        result["03"] = {
            "magic_aa55": capabilities[:2] == b"\xaa\x55",
            "slot_reportado_byte_10": capabilities[10],
        }
    except (OSError, RuntimeError) as exc:
        result["03"] = {"erro": str(exc)}
    for offset in (0, 42, 84):
        try:
            result[f"05@{offset:04x}"] = query(fd, 0x05, 8, offset).hex(" ")
        except (OSError, RuntimeError) as exc:
            result[f"05@{offset:04x}"] = {"erro": str(exc)}
    return result


def locate_vata():
    raw = locate(VATA, "01", "ff1c", 4)
    descriptor = (raw / "device/report_descriptor").read_bytes()
    if hashlib.sha256(descriptor).hexdigest() != DESCRIPTOR_SHA256:
        raise RuntimeError("Descritor diferente da unidade usada no ensaio.")
    return raw


def main():
    print(json.dumps(close_after(locate_vata(), read_configuration), indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError) as exc:
        sys.exit(str(exc))
