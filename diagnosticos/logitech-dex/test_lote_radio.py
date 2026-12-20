"""Lotes em memória com falhas de leitura e de transmissão simuladas."""
from contextlib import ExitStack
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

import lote_radio as l
import test_backup_perfil


class Lotes(unittest.TestCase):
    def setUp(self):
        a = bytearray(test_backup_perfil.Simulacao().referencia())
        a[255:510] = a[510:765]
        a[255] = 6
        a[508:510] = l.binascii.crc_hqx(a[255:508], 0xffff).to_bytes(2, "big")
        self.base = bytes(a)

    def preparar(self, nome):
        with patch.object(l.b, "sha", return_value=l.e.D41), patch.object(
                l.e, "IMAGENS_RADIO", {l.e.D41}):
            return l.preparar(self.base, nome)

    def test_ordem_e_taxas(self):
        a = self.preparar("lote-a")
        self.assertEqual([nome for nome, _ in a], ["original", "y", "lod", "cabo"])
        for (_, x), (_, y), pos in zip(a, a[1:], (261, 263, 256)):
            self.assertEqual([i for i in range(1530) if x[i] != y[i]], [pos, 508, 509])
        self.assertEqual(l.valores(l.esperado(a[-1][1], True)), (800, 800, 805, 805, 1, 6))
        self.assertEqual(l.valores(l.esperado(a[-1][1], False)), (800, 800, 805, 805, 1, 2))
        b = self.preparar("lote-b")
        self.assertEqual(l.valores(l.esperado(b[-1][1], True)), (800, 800, 800, 800, 2, 5))

    def test_root_recusado_antes_de_enviar(self):
        with patch.object(l.os, "geteuid", return_value=0), \
                patch.object(l.e, "transmitir") as enviar:
            with self.assertRaisesRegex(RuntimeError, "usuário comum"):
                l.executar(None, "lote-a", "ida")
        enviar.assert_not_called()

    @patch("lote_radio.os.geteuid", return_value=1000)
    def test_desvio_interrompe(self, _euid):
        for falha in range(4):
            with tempfile.TemporaryDirectory() as tmp, ExitStack() as pilha:
                q = Mock()
                q.identidade.return_value = b"id"
                q.get.return_value = b"id"
                q.indices = {0x8100: 13}
                etapas = self.preparar("lote-a")
                alvo = (Path("null"), "usb", "1")
                unidade = l.b.sha(b"id")
                for nome, valor in (("backup_novo", (self.base, unidade)), ("preparar", etapas),
                                    ("pasta_campo", Path(tmp)), ("anterior", "usb:1:fake"),
                                    ("localizar_receptor", alvo), ("Consulta", q), ("vinculo", None),
                                    ("contexto", None), ("carga", 70)):
                    pilha.enter_context(patch.object(l, nome, return_value=valor))
                pilha.enter_context(patch.object(l.os.path, "samestat", return_value=True))
                pilha.enter_context(patch.object(l.os, "fstat", return_value=Mock(st_ino="fake")))
                pilha.enter_context(patch.object(l.hid, "open_hid", side_effect=lambda x:
                                                l.os.open("/dev/null", l.os.O_RDONLY)))
                pilha.enter_context(patch.object(l.e, "livre"))
                enviar = pilha.enter_context(patch.object(l.e, "transmitir"))
                pilha.enter_context(patch.object(l, "dupla", side_effect=[None]*falha+[RuntimeError()]))
                with self.assertRaises(RuntimeError):
                    l.executar(None, "lote-a", "ida")
                self.assertEqual(enviar.call_count, falha)
                with self.assertRaises(RuntimeError):
                    l.executar(None, "lote-a", "ida")
                self.assertEqual(enviar.call_count, falha)
