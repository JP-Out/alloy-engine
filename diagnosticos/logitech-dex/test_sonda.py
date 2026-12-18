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


class TestHost(unittest.TestCase):
    @patch("ensaio.time.sleep")
    @patch("ensaio.estado", return_value=(800, 800, 2, 6))
    @patch("ensaio.enviar", return_value="erro simulado")
    def test_volta_onboard(self, enviar, estado, pausa):
        from unittest.mock import Mock, call
        from ensaio import testar_host
        q = Mock()
        q.get.return_value = bytes([2])
        testar_host(q, Mock(), [[800, 805], [800, 805]], 6)
        self.assertEqual(enviar.call_args_list[0], call(q, "modo", 2))
        self.assertEqual(enviar.call_args_list[-1], call(q, "modo", 1))
        self.assertEqual(enviar.call_count, 6)


class TestRadio(unittest.TestCase):
    @patch("sonda.hid.exchange")
    def test_vinculo_divergente(self, troca):
        from receptor import vinculo
        troca.return_value = bytes.fromhex("11ff83b520000040a9") + bytes(11)
        with self.assertRaisesRegex(RuntimeError, "WPID"):
            vinculo(None)
        self.assertEqual(troca.call_count, 1)

    def test_seletor_da_taxa(self):
        from unittest.mock import Mock
        from ensaio import estado
        for destino, seletor, indice in [(1, 1, 6), (255, 0, 3)]:
            q = Mock(alvo=destino)
            q.get.side_effect = [bytes.fromhex("00032003200320032002"), bytes([indice])]
            self.assertEqual(estado(q), (800, 800, 2, indice))
            q.get.assert_called_with(0x8061, 2, bytes([seletor]))

    def test_dpi_dividido(self):
        from unittest.mock import Mock
        from detalhes import lista
        q = Mock()
        q.get.side_effect = [bytes.fromhex("000000006400650066006700680069e0"),
                             bytes.fromhex("00000102006d0000") + bytes(8)]
        self.assertEqual(lista(q, 0), [100, 101, 102, 103, 104, 105, 107, 109])
