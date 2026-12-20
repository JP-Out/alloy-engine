"""Simulação com setores sintéticos, sem arquivos da unidade."""
import unittest

import ensaio_perfil as e
import mapa_perfil as m
import test_backup_perfil


class Campos(unittest.TestCase):
    def test_imagens(self):
        base = test_backup_perfil.Simulacao().referencia()
        for campo, offset, valor in (("y", 516, 37), ("lod", 518, 1), ("cabo", 511, 2)):
            alterada = m.candidato(base, campo)
            self.assertEqual(alterada[offset], valor)
            self.assertEqual([i for i in range(1530) if base[i] != alterada[i]], [offset, 763, 764])
            self.assertEqual(alterada[:510]+base[510:765]+alterada[765:], base)
            for imagem in (alterada, base):
                partes = e.pacotes(13, imagem)
                self.assertEqual(b"".join(p[4:] for p in partes[1:-1]), imagem[510:765]+b"\0")

    def test_crc(self):
        base = test_backup_perfil.Simulacao().referencia()
        with self.assertRaises(RuntimeError):
            m.candidato(base[:516]+b"x"+base[517:], "y")

    def test_perfil_ativo(self):
        import ativo
        import binascii
        import struct
        base = bytearray(test_backup_perfil.Simulacao().referencia())
        base[255:510] = base[510:765]
        base[255] = 6
        base[508:510] = binascii.crc_hqx(base[255:508], 0xffff).to_bytes(2, "big")
        alterada = ativo.candidato_x(bytes(base))
        self.assertEqual(alterada[:255]+base[255:510]+alterada[510:], base)
        self.assertEqual(alterada[259:264], bytes.fromhex("2503200302"))
        for x in (800, 805):
            for padrao in (800, 805):
                sensor = struct.pack(">BHHHHB6x", 0, x, padrao, 800, 800, 2)
                self.assertEqual(ativo.observar_sensor(sensor), (x, padrao))
        with self.assertRaises(RuntimeError):
            ativo.observar_sensor(bytes(16))
        for imagem in (base, alterada):
            pacotes = e.pacotes(13, imagem, ativo=True)
            self.assertEqual(pacotes[0][4:10], bytes.fromhex("0001000000ff"))
            self.assertEqual(b"".join(p[4:] for p in pacotes[1:-1]), imagem[255:510]+b"\0")

    def test_ciclos_ativo(self):
        from pathlib import Path
        import tempfile
        fases = ("ida", "ciclo", "volta", "final")
        with tempfile.TemporaryDirectory() as temp:
            raiz = Path(temp)
            for nome, usb in zip(fases, ("a", "b", "b", "c")):
                if nome in ("ciclo", "final"):
                    with self.assertRaises(RuntimeError), e.diario(
                            raiz, nome, "a", "id", "ativo", fases):
                        self.fail()
                with e.diario(raiz, nome, usb, "id", "ativo", fases):
                    pass
                with self.assertRaises(RuntimeError), e.diario(
                        raiz, nome, "x", "id", "ativo", fases):
                    self.fail()

    def test_radio_ativo(self):
        from unittest.mock import Mock, patch
        import radio_ativo as r
        imagem = test_backup_perfil.Simulacao().referencia()
        for espontaneo in (False, True):
            q = Mock()
            situacao = [1, r.ONBOARD]
            q.get.side_effect = lambda f, fn=0: {0: b"u", 2: bytes([situacao[0]]),
                                                4: b"\0\1"}[fn]

            def enviar(_, campo, valor):
                if campo == "modo":
                    situacao[0] = valor
                else:
                    situacao[1] = valor
                return "ACK"

            def aguardar():
                self.assertEqual(situacao, [2, (810, 800, 2, 6)])
                if espontaneo:
                    situacao[:] = [1, r.ONBOARD]
                return True

            with patch.object(r, "lista", return_value=[795, 800, 805, 810]), \
                    patch.object(r, "estado", side_effect=lambda _: situacao[1]), \
                    patch.object(r, "setor", return_value=imagem[255:510]), \
                    patch.object(r, "avisar"), patch.object(r.time, "sleep"), \
                    patch.object(r, "enviar", side_effect=enviar) as pedidos:
                r.teste(q, imagem, e.sha(b"u"), Mock(), aguardar, Mock())
                self.assertEqual(pedidos.call_count, 2 if espontaneo else 4)
                self.assertEqual(situacao, [1, r.ONBOARD])
