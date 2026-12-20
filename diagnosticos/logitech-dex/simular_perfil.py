"""Gate 6B.2 offline. Compara cópias em RAM, sem abrir HID ou exportar candidato."""
import argparse
import binascii
import json
from pathlib import Path

from backup_perfil import DESCRITOR, TAMANHO, sha, validar
from sonda import exigir

INICIO = 2 * TAMANHO
FIM = INICIO + TAMANHO


def conferir_backup(pasta, esperado):
    imagem = (pasta / "setores.bin").read_bytes()
    manifesto = json.loads((pasta / "manifesto.json").read_bytes())
    exigir(manifesto["versao"] == 1 and manifesto["leituras"] == 2, "Coleta incompleta")
    exigir(sha(imagem) == esperado == manifesto["sha256"], "SHA-256 divergente")
    validar(imagem)
    hashes = [sha(imagem[i:i+TAMANHO]) for i in range(0, len(imagem), TAMANHO)]
    exigir(hashes == manifesto["setores"], "Hash de setor divergente")
    descritor, modo, slot, sensor, taxa = map(bytes.fromhex, manifesto["contexto"])
    exigir(descritor == DESCRITOR and modo[0] == 1 and slot[:2] == b"\0\1",
           "Layout, modo ou slot divergente")
    exigir(sensor[:10].hex() == "00032003200320032002" and taxa[0] == 6,
           "Referência de rádio divergente")
    return imagem


def preparar(imagem):
    validar(imagem)
    original = imagem[INICIO:FIM]
    exigir(all(imagem[i:i+TAMANHO] == original for i in range(FIM, len(imagem), TAMANHO)),
           "Perfis inativos diferentes da referência")
    exigir(original[:9].hex() == "030300002003200302", "Nível inicial inesperado")
    candidato = bytearray(imagem)
    candidato[INICIO+4:INICIO+6] = (805).to_bytes(2, "little")
    crc = binascii.crc_hqx(candidato[INICIO:FIM-2], 0xffff)
    candidato[FIM-2:FIM] = crc.to_bytes(2, "big")
    validar(candidato)
    delta = [i for i, (a, b) in enumerate(zip(imagem, candidato)) if a != b]
    exigir(delta == [INICIO+4, FIM-2, FIM-1], "Delta inesperado")
    return bytes(candidato), delta


def simular(imagem):
    alterada, delta = preparar(imagem)
    candidato = bytearray(alterada)
    candidato[INICIO:FIM] = imagem[INICIO:FIM]
    exigir(candidato == imagem, "Restauração simulada divergente")
    return delta


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pasta", type=Path)
    parser.add_argument("sha256", help="Referência integral registrada ao obter a imagem")
    args = parser.parse_args()
    dados = conferir_backup(args.pasta, args.sha256)
    print("Offsets no backup", simular(dados))
    print("Simulação em memória. Imagem original recomposta integralmente.")
