"""Perfil 1. Candidato em RAM e validação do contexto 2202 sem alterar o mouse."""
import binascii
import struct

from backup_perfil import validar
from sonda import exigir


def candidato_x(original):
    validar(original)
    exigir(original[255:264].hex() == "060300002003200302", "Perfil 1 inesperado")
    imagem = bytearray(original)
    imagem[259:261] = (805).to_bytes(2, "little")
    imagem[508:510] = binascii.crc_hqx(imagem[255:508], 0xffff).to_bytes(2, "big")
    validar(imagem)
    exigir([i for i in range(1530) if imagem[i] != original[i]] == [259, 508, 509],
           "Delta fora do primeiro X e CRC do perfil 1")
    return bytes(imagem)


def observar_sensor(sensor):
    exigir(len(sensor) == 16 and sensor[0] == 0 and sensor[10:] == bytes(6),
           "Sensor ou extensão divergente")
    x, padrao_x, y, padrao_y, lod = struct.unpack_from(">HHHHB", sensor, 1)
    exigir(x in (800, 805) and padrao_x in (800, 805)
           and (y, padrao_y, lod) == (800, 800, 2), "Sensor fora do ensaio")
    return x, padrao_x
