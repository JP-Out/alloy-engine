"""Simulação offline. Nunca abre hidraw."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sonda


class TestLocalizar(unittest.TestCase):
    def test_ignora_o_no_do_mouse_pareado_abaixo_da_interface(self):
        with tempfile.TemporaryDirectory() as raiz:
            usb, classe = Path(raiz) / "usb", Path(raiz) / "hidraw"
            interface = usb / "1-2:1.2"
            receptor = interface / "0003:046D:C54D.0005"
            classe.mkdir()
            for nome, pai in (("hidraw4", receptor), ("hidraw5", receptor / "0003:046D:40B8.0006")):
                no = pai / "hidraw" / nome
                no.mkdir(parents=True)
                (no / "device").symlink_to(pai)
                (classe / nome).symlink_to(no)
            for pasta, campos in ((usb / "1-2", dict(idVendor="046d", idProduct="c54d",
                                                     bcdDevice="1404", product="USB Receiver")),
                                  (interface, dict(bInterfaceNumber="02"))):
                pasta.mkdir(exist_ok=True)
                for nome, valor in campos.items():
                    (pasta / nome).write_text(valor)
            info = dict(rw_for_process=True, descriptor_sha256=(
                "d0eeed76ea11ef958a199263e9be1a5399e7365c45d5c2726d1e6778140912ee"))
            with patch("sonda.hid.USB", usb), patch("sonda.hid.HIDRAW", classe), \
                    patch("sonda.hid.raw_info", return_value=info):
                achado = sonda.localizar("c54d", "1404", "USB Receiver")
            self.assertEqual(achado[0].name, "hidraw4")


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


class TestPersistencia(unittest.TestCase):
    def simular(self, modo, inicial, acao="restaurar", troca_unidade=False):
        import hashlib
        import tempfile
        from contextlib import ExitStack
        from pathlib import Path
        from unittest.mock import Mock
        import persistencia as p

        q = Mock()
        q.identidade.return_value = b"unidade"
        respostas = {
            (3, 0): b"unidade",
            (3, 1): bytes.fromhex("004d504d37030007"),
            (0x8100, 0): bytes.fromhex("0107010501051000ff"),
            (0x8100, 4): b"\x00\x01",
        }
        atual = inicial
        comandos = []

        def get(recurso, fn=0, dados=b""):
            if (recurso, fn) == (0x8100, 2):
                return bytes([modo])
            return respostas[recurso, fn]

        def enviar(q, campo, alvo):
            nonlocal modo, atual
            comandos.append((campo, alvo))
            if campo == "modo":
                modo = alvo
            else:
                atual = alvo
            return "ACK simulado"

        q.get.side_effect = get
        with tempfile.TemporaryDirectory(dir="/tmp") as pasta, ExitStack() as pilha:
            pasta = Path(pasta)
            chave = b"outra" if troca_unidade else b"unidade"
            (pasta / "dex.sha256").write_bytes(hashlib.sha256(chave + b"perfil").digest())
            for nome, retorno in [
                ("os.geteuid", 1000), ("localizar_receptor", (Path("simulado"),)),
                ("localizar_cabo", (Path("simulado"),)), ("subprocess.run", Mock(returncode=1)), ("hid.open_hid", -1),
                ("fcntl.flock", None), ("vinculo", None), ("os.close", None),
                ("Consulta", q), ("setor", b"perfil"), ("time.sleep", None),
            ]:
                pilha.enter_context(patch("persistencia." + nome, return_value=retorno))
            pilha.enter_context(patch("persistencia.registro", side_effect=[
                bytes.fromhex("010702"), bytes.fromhex("020011")]))
            pilha.enter_context(patch("persistencia.estado", side_effect=lambda q: atual))
            pilha.enter_context(patch("persistencia.enviar", side_effect=enviar))
            if troca_unidade:
                with self.assertRaisesRegex(RuntimeError, "Unidade"):
                    p.executar(acao, pasta)
            else:
                p.executar(acao, pasta)
        return comandos

    def test_leitura_isolada(self):
        from persistencia import MARCA
        self.assertEqual(self.simular(2, MARCA, "ler"), [])

    def test_sem_reaplicacao(self):
        from persistencia import BASE
        self.assertEqual(self.simular(1, BASE), [])
        self.assertEqual(self.simular(2, BASE), [("modo", 1)])

    def test_restaurar_marcador(self):
        from persistencia import BASE, MARCA
        self.assertEqual(self.simular(2, MARCA), [(0, BASE), ("modo", 1)])

    def test_bloqueia_outra_unidade(self):
        from persistencia import MARCA
        self.assertEqual(self.simular(2, MARCA, troca_unidade=True), [])

    def test_transporte_cabo(self):
        base = (800, 800, 2, 3)
        marca = (805, 800, 2, 3)
        self.assertEqual(self.simular(2, marca, "ler-cabo"), [])
        self.assertEqual(self.simular(1, base, "restaurar-cabo"), [])
        self.assertEqual(self.simular(2, marca, "restaurar-cabo"), [(0, base), ("modo", 1)])
