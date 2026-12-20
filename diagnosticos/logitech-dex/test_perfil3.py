"""Candidatos sintéticos e controles do sensor, sem dispositivo."""
import binascii
import struct
import unittest

import ativo
import ensaio_perfil as e
import mapa_perfil as m
import test_backup_perfil


class Perfil3(unittest.TestCase):
    def test_deltas(self):
        a = bytearray(test_backup_perfil.Simulacao().referencia())
        a[255:510] = a[510:765]
        a[255] = 6
        a[264:266] = (1200).to_bytes(2, "little")
        a[508:510] = binascii.crc_hqx(a[255:508], 0xffff).to_bytes(2, "big")
        for nome, offset in (("y", 261), ("lod", 263), ("taxa", 256), ("nivel", 264),
                             ("indice", 257), ("radio", 259)):
            b = m.imagem_ativa(a, "ativo-" + nome)
            self.assertEqual([i for i in range(1530) if a[i] != b[i]], [offset, 508, 509])
            self.assertEqual(b[:255]+a[255:510]+b[510:], a)
            pacotes = e.pacotes(13, b, ativo=True)
            self.assertEqual(b"".join(p[4:] for p in pacotes[1:-1]), b[255:510]+b"\0")

    def test_telemetria(self):
        for nome, valores in (("y", (800, 805, 2, 3)), ("lod", (800, 800, 1, 3)),
                              ("taxa", (800, 800, 2, 2)), ("indice", (1200, 1200, 2, 3))):
            x, y, lod, taxa = valores
            sensor = struct.pack(">BHHHHB6x", 0, x, x, y, y, lod)
            c = (*e.CONTEXTO[:3], sensor, bytes([taxa])+bytes(15))
            ativo.validar_estado(c, "ativo-"+nome, False)
            with self.assertRaises(RuntimeError):
                ativo.validar_estado(c, "ativo-"+nome, True)
            with self.assertRaises(RuntimeError):
                ativo.validar_estado(c, "ativo-nivel", False)

    def test_bateria_radio(self):
        import setor_radio as r
        from unittest.mock import Mock, patch
        with patch.object(r.time, "sleep"):
            q = Mock()
            q.get.return_value = bytes([50, 4, 0, 0])
            self.assertEqual(r.carga(q), 50)
            for dados in ([49, 4, 0, 0], [60, 2, 0, 0], [70, 4, 1, 1]):
                q.get.return_value = bytes(dados)
                with self.assertRaises(RuntimeError):
                    r.carga(q)
            q.get.side_effect = [bytes([60, 4, 0, 0]), bytes([61, 4, 0, 0])]
            with self.assertRaises(RuntimeError):
                r.carga(q)

    def test_radio_restrito(self):
        from unittest.mock import Mock, patch
        base = test_backup_perfil.Simulacao().referencia()
        with self.assertRaises(RuntimeError):
            e.pacotes(13, base, ativo=True, radio=True)
        with self.assertRaises(RuntimeError):
            ativo.executar(None, "ida", "ativo-radio")
        with patch.object(e, "sha", return_value="4e9861299c917a9bf153f65b2e1254b12c904fe8d2e7bf884386cbed8459b41a"):
            pacotes = e.pacotes(13, base, ativo=True, radio=True)
            self.assertEqual(len(pacotes), 18)
            self.assertTrue(all(p[1] == 1 for p in pacotes))
            self.assertEqual(pacotes[0][4:10].hex(), "0001000000ff")
            for n in range(18):
                for falha in (TimeoutError(), bytes(4), bytes.fromhex("1101ff0d6b05"), bytes(20)):
                    respostas = [p[:4]+bytes(16) for p in pacotes[:n]]+[falha]
                    with patch.object(e, "troca", side_effect=respostas) as troca:
                        with self.assertRaises((TimeoutError, RuntimeError)):
                            e.transmitir(None, 13, base, Mock(), Mock(), ativo=True, radio=True)
                        self.assertEqual(troca.call_count, n+1)
