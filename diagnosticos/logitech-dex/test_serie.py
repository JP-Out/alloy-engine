"""Simulações de ACL, interrupção e retorno espontâneo. Sem USB."""
from pathlib import Path
import unittest
from unittest.mock import Mock, patch

import acesso
import serie


class TestAcesso(unittest.TestCase):
    def setUp(self):
        self.no = Path("/dev/hidraw999")
        self.alvo = (Path("hidraw999"),)
        self.inicial = {"user::rw-", "group::---", "other::---"}
        self.aplicada = self.inicial | {"user:1000:rw-", "mask::rw-"}
        self.mudanca = (self.no, (1, 2, 3), self.inicial, "user:1000:rw-", self.aplicada)

    @patch("acesso.os.getuid", return_value=1000)
    @patch("acesso.identidade", return_value=(1, 2, 3))
    @patch("acesso.alterar")
    @patch("acesso.acl")
    def test_limpeza(self, acl, alterar, *_):
        acl.side_effect = [self.aplicada, self.inicial]
        acesso.limpar([self.mudanca], Mock())
        alterar.assert_called_once_with(["-x", "u:1000,m", str(self.no)])

    @patch("acesso.identidade", return_value=(1, 2, 3))
    @patch("acesso.alterar")
    @patch("acesso.acl")
    def test_sem_remover_alheia(self, acl, alterar, *_):
        acl.return_value = self.aplicada | {"user:2000:r--"}
        with self.assertRaises(RuntimeError):
            acesso.limpar([self.mudanca], Mock())
        alterar.assert_not_called()

    @patch("acesso.identidade", return_value=(1, 5, 3))
    @patch("acesso.alterar")
    def test_reenumeracao(self, alterar, *_):
        with self.assertRaises(RuntimeError):
            acesso.limpar([self.mudanca], Mock())
        alterar.assert_not_called()

    @patch("acesso.os.geteuid", return_value=1000)
    @patch("acesso.localizar_receptor")
    @patch("acesso.identificar_evento")
    @patch("acesso.preparar")
    @patch("acesso.alterar", side_effect=RuntimeError("cancelado"))
    @patch("acesso.limpar")
    def test_cancelamento_parcial(self, limpar, alterar, preparar, *_):
        preparar.return_value = [self.mudanca]
        log = Mock()
        with self.assertRaises(RuntimeError), acesso.acesso_temporario(log):
            self.fail()
        limpar.assert_called_once_with([self.mudanca], log)


class TestSerie(unittest.TestCase):
    @patch("serie.time.sleep")
    @patch("serie.lista", return_value=[800, 805])
    @patch("serie.setor", return_value=b"perfil")
    @patch("serie.registro", side_effect=[bytes.fromhex("010702"), bytes.fromhex("020011")])
    @patch("serie.Consulta")
    @patch("serie.enviar")
    @patch("serie.estado")
    def simular(self, cancelar, estado, enviar, consulta, *_):
        q = consulta.return_value
        q.identidade.return_value = b"dex"
        modo, valor = 1, serie.BASE
        def get(f, fn=0, dados=b""):
            return {(3, 0): b"dex", (3, 1): bytes.fromhex("004d504d37030007"),
                    (0x8100, 0): bytes.fromhex("0107010501051000ff"),
                    (0x8100, 2): bytes([modo]), (0x8100, 4): bytes([0, 1])}[f, fn]

        def pedido(q, campo, novo):
            nonlocal modo, valor
            if campo == "modo":
                modo = novo
            else:
                valor = novo
            return "ACK"

        def esperar(t):
            nonlocal modo, valor
            if cancelar:
                raise KeyboardInterrupt
            if t >= 120:
                modo, valor = 1, serie.BASE
            return True

        q.get.side_effect = get
        enviar.side_effect = pedido
        estado.side_effect = lambda _: valor
        try:
            serie.comparar(0, b"dex", esperar, Mock(), Mock(), Mock())
        finally:
            self.assertEqual((modo, valor), (1, serie.BASE))
        self.assertEqual(enviar.call_count, 12)

    def test_serie(self):
        self.simular(False)

    def test_interrupcao(self):
        with self.assertRaises(KeyboardInterrupt):
            self.simular(True)


class TestCicloACL(unittest.TestCase):
    @patch("acesso.os.geteuid", return_value=1000)
    @patch("acesso.os.getuid", return_value=1000)
    @patch("acesso.localizar_receptor")
    @patch("acesso.identificar_evento")
    @patch("acesso.preparar")
    @patch("acesso.identidade")
    @patch("acesso.acl")
    @patch("acesso.alterar")
    def test_duas_interfaces(self, alterar, acl, identidade, preparar, *_):
        a = {"user::rw-", "group::---", "other::---"}
        b = {"user::rw-", "group::rw-", "other::---"}
        aa = a | {"user:1000:rw-", "mask::rw-"}
        bb = b | {"user:1000:r--", "mask::rw-"}
        preparar.return_value = [
            (Path("/dev/hidraw999"), 7, a, "user:1000:rw-", aa),
            (Path("/dev/input/event999"), 8, b, "user:1000:r--", bb)]
        identidade.side_effect = [7, 8, 7, 8, 7, 8]
        acl.side_effect = [aa, bb, aa, bb, a, b]
        with self.assertRaises(KeyboardInterrupt), acesso.acesso_temporario(Mock()):
            raise KeyboardInterrupt
        self.assertEqual(alterar.call_count, 2)
        self.assertEqual(alterar.call_args_list[0].args[0],
                         ["-m", "user:1000:rw-", "/dev/hidraw999",
                          "-m", "user:1000:r--", "/dev/input/event999"])
        alterar.assert_called_with(["-x", "u:1000,m", "/dev/hidraw999", "/dev/input/event999"])

    @patch("acesso.os.geteuid", return_value=1000)
    @patch("acesso.localizar_receptor")
    @patch("acesso.identificar_evento")
    @patch("acesso.preparar", return_value=[])
    @patch("acesso.alterar")
    def test_nao_altera_acesso_existente(self, alterar, *_):
        with acesso.acesso_temporario(Mock()):
            pass
        alterar.assert_not_called()
