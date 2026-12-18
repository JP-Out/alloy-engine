"""Simulação offline. Nunca abre hidraw."""
import unittest
from unittest.mock import patch

import sonda


class TestConsulta(unittest.TestCase):
    @patch("sonda.hid.exchange")
    def test_get(self, troca):
        def responder(fd, pacote, aceita):
            self.assertEqual(pacote, bytes.fromhex("11ff000b0003").ljust(20, b"\0"))
            self.assertFalse(aceita(bytes.fromhex("11ff000c")))
            self.assertFalse(aceita(bytes.fromhex("1101000b")))
            return pacote[:4] + bytes([4]) + bytes(15)

        troca.side_effect = responder
        consulta = sonda.Consulta(None, 255)
        consulta.descobrir(3)
        self.assertEqual(consulta.indices[3], 4)

    @patch("sonda.hid.exchange")
    def test_bloqueia_set(self, troca):
        for recurso, fn in [(0x8100, 1), (0x8100, 3), (0x8100, 6),
                            (0x2202, 6), (0x8061, 3)]:
            with self.assertRaises(RuntimeError):
                sonda.Consulta(None, 255).get(recurso, fn)
        troca.assert_not_called()

    @patch("sonda.hid.exchange")
    def test_modelo_divergente(self, troca):
        troca.side_effect = [bytes.fromhex("11ff000b03") + bytes(15),
                             bytes.fromhex("11ff030b") + bytes(16)]
        with self.assertRaisesRegex(RuntimeError, "Modelo"):
            sonda.Consulta(None, 255).leituras()
        self.assertEqual(troca.call_count, 2)


class TestCiclo(unittest.TestCase):
    @patch("ensaio.time.sleep")
    @patch("ensaio.estado")
    @patch("ensaio.enviar")
    def test_restauracao(self, enviar, estado, pausa):
        from ensaio import ciclos
        original = (800, 800, 2, 3)
        alvo = (805, 800, 2, 3)
        estado.side_effect = [original, alvo, alvo, original]
        ciclos(None, lambda: None, original, [805])
        self.assertEqual(enviar.call_count, 2)
        enviar.assert_called_with(None, 0, original)

    @patch("ensaio.estado", side_effect=[(800, 800, 2, 3), TimeoutError()])
    @patch("ensaio.enviar")
    def test_parada(self, enviar, estado):
        from ensaio import ciclos
        with self.assertRaises(TimeoutError):
            ciclos(None, lambda: None, (800, 800, 2, 3), [805])
        self.assertEqual(enviar.call_count, 1)
