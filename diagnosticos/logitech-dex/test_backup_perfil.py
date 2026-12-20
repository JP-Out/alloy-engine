"""Simulações sem acesso ao dispositivo."""
import binascii
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import backup_perfil as b


def imagem():
    corpo = bytearray([255] * 253)
    for i in range(5):
        corpo[4*i:4*i+4] = bytes([0, i+1, int(i == 0), 0xa5])
    return (bytes(corpo) + binascii.crc_hqx(corpo, 0xffff).to_bytes(2, "big")) * 6


class Backup(unittest.TestCase):
    def test_vetor(self):
        self.assertEqual(binascii.crc_hqx(b"123456789", 0xffff), 0x29b1)

    def test_recusa_crc_tamanho(self):
        dados = imagem()
        for ruim in (dados[:-1], dados+b"x", dados[:777]+b"x"+dados[778:]):
            with self.assertRaises(RuntimeError):
                b.validar(ruim)

    def test_backup(self):
        with tempfile.TemporaryDirectory() as raiz:
            pasta = Path(raiz) / "privado"
            a = (imagem(), "simulada", (), ())
            with self.assertRaises(RuntimeError):
                b.gravar_local(pasta, a, (a[0], "outra", (), ()))
            self.assertFalse(pasta.exists())
            destino = b.gravar_local(pasta, a, a)
            arquivo = destino / "setores.bin"
            self.assertEqual(arquivo.read_bytes(), imagem())
            self.assertEqual(arquivo.stat().st_mode & 0o777, 0o600)
            self.assertEqual(json.loads((destino / "manifesto.json").read_bytes())["sha256"],
                             b.sha(imagem()))
            pasta.chmod(0o755)
            with self.assertRaises(RuntimeError):
                b.gravar_local(pasta, a, a)

    @patch("sonda.hid.exchange")
    def test_bloqueia_operacoes(self, troca):
        q = b.SomenteGet(None, lambda: None)
        for fn in (1, 3, 6, 7, 8, 9, 10):
            with self.assertRaises(RuntimeError):
                q.get(0x8100, fn)
        troca.assert_not_called()


class Simulacao(unittest.TestCase):
    def referencia(self):
        bruto = bytearray(imagem())
        for pos in range(510, len(bruto), 255):
            bruto[pos:pos+9] = bytes.fromhex("030300002003200302")
            crc = binascii.crc_hqx(bruto[pos:pos+253], 0xffff)
            bruto[pos+253:pos+255] = crc.to_bytes(2, "big")
        return bytes(bruto)

    def test_delta_e_restauracao(self):
        from simular_perfil import simular
        self.assertEqual(simular(self.referencia()), [514, 763, 764])

    def test_recusa_perfil_diferente_com_crc_valido(self):
        from simular_perfil import simular
        dados = bytearray(self.referencia())
        dados[-3] ^= 1
        dados[-2:] = binascii.crc_hqx(dados[-255:-2], 0xffff).to_bytes(2, "big")
        with self.assertRaisesRegex(RuntimeError, "Perfis inativos"):
            simular(dados)

    def test_manifesto_e_hash_externo(self):
        from simular_perfil import conferir_backup
        dados = self.referencia()
        referencia = (dados, "simulada", (), (b.DESCRITOR, b"\1", b"\0\1",
                      bytes.fromhex("00032003200320032002"), b"\6"))
        with tempfile.TemporaryDirectory() as raiz:
            pasta = b.gravar_local(Path(raiz), referencia, referencia)
            self.assertEqual(conferir_backup(pasta, b.sha(dados)), dados)
            with self.assertRaisesRegex(RuntimeError, "SHA-256"):
                conferir_backup(pasta, "0"*64)
