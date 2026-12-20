"""Gate 6B.2 sem hardware, incluindo quarentena e falhas em cada envio."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

import ensaio_perfil as e
import test_backup_perfil


class Ensaio(unittest.TestCase):
    def setUp(self):
        self.base = test_backup_perfil.Simulacao().referencia()
        self.alterada = e.preparar(self.base)[0]

    def test_fluxo_exato(self):
        for imagem in (self.base, self.alterada):
            pacotes = e.pacotes(13, imagem)
            self.assertEqual(len(pacotes), 18)
            self.assertTrue(all(len(p) == 20 for p in pacotes))
            self.assertEqual(pacotes[0], bytes.fromhex("11ff0d6b0002000000ff")+bytes(10))
            self.assertEqual(pacotes[-1], bytes.fromhex("11ff0d8b")+bytes(16))
            self.assertTrue(all(p[:4].hex() == "11ff0d7b" for p in pacotes[1:-1]))
            self.assertEqual(b"".join(p[4:] for p in pacotes[1:-1]), imagem[510:765]+b"\0")

    def test_parada_sem_repeticao(self):
        for n in range(1, 19):
            for erro in ("timeout", "recusa", "curta", "correlacao"):
                with self.subTest(n=n, erro=erro):
                    chamadas = []

                    def troca(fd, pacote):
                        chamadas.append(pacote)
                        if len(chamadas) != n:
                            return pacote[:4]+bytes(16)
                        if erro == "timeout":
                            raise TimeoutError
                        if erro == "recusa":
                            return b"\x11\xff\xff" + pacote[2:4] + b"\x05" + bytes(14)
                        if erro == "curta":
                            return pacote[:4]
                        return bytes(20)

                    with patch.object(e, "troca", troca), self.assertRaises((TimeoutError, RuntimeError)):
                        e.transmitir(None, 13, self.alterada, Mock(), Mock())
                    self.assertEqual(len(chamadas), n)

    @patch("ensaio_perfil.troca")
    def test_diario_antes_de_envio(self, troca):
        with self.assertRaises(OSError):
            e.transmitir(None, 13, self.base, Mock(), Mock(side_effect=OSError()))
        troca.assert_not_called()

    @patch("ensaio_perfil.troca")
    def test_instancia_perdida(self, troca):
        with self.assertRaises(RuntimeError):
            e.transmitir(None, 13, self.base, Mock(side_effect=RuntimeError()), Mock())
        troca.assert_not_called()

    def test_quarentena(self):
        with tempfile.TemporaryDirectory() as pasta:
            raiz = Path(pasta) / "diario"
            with self.assertRaises(TimeoutError), e.diario(raiz, "ida", "usb1", "id") as log:
                log("pendente", numero=1)
                raise TimeoutError
            for fase in e.FASES:
                with self.assertRaises(RuntimeError), e.diario(raiz, fase, "usb2", "id"):
                    self.fail()

    def test_uma_vez_e_ciclos(self):
        with tempfile.TemporaryDirectory() as pasta:
            raiz = Path(pasta) / "diario"
            for i, fase in enumerate(e.FASES):
                if i:
                    for usb, unidade in [(str(i-1), "id"), (str(i), "outra")]:
                        with self.assertRaises(RuntimeError), e.diario(raiz, fase, usb, unidade):
                            self.fail()
                with e.diario(raiz, fase, str(i), "id"):
                    pass
                with self.assertRaises(RuntimeError), e.diario(raiz, fase, str(i), "id"):
                    self.fail()

    @patch("ensaio_perfil.setor")
    def test_perfil_alheio_alterado(self, setor):
        q = Mock()
        q.get.side_effect = lambda f, fn=0, dados=b"": (
            bytes.fromhex(e.FW[dados[0]]) if fn == 1 else b"id")
        setor.side_effect = [self.base[:255], self.alterada[510:765]]
        with patch.object(e, "contexto"), self.assertRaisesRegex(RuntimeError, "Setor 1"):
            e.leitura(q, e.sha(b"id"), self.base, Mock())
        self.assertEqual(setor.call_count, 2)

    @patch("ensaio_perfil.os.geteuid", return_value=1000)
    def test_d41_simulado_ida_ciclo_volta_ciclo(self, _euid):
        from contextlib import ExitStack
        import json
        q = Mock()
        q.identidade.return_value = b"id"
        q.indices = {0x8100: 13}
        q.get.side_effect = lambda f, fn=0, dados=b"": {
            (3, 0): b"id", (3, 1): bytes.fromhex(e.FW[dados[0]]) if dados else b"",
            (0x8100, 0): e.CONTEXTO[0], (0x8100, 2): e.CONTEXTO[1],
            (0x8100, 4): e.CONTEXTO[2], (0x2202, 5): e.CONTEXTO[3],
            (0x8061, 2): e.CONTEXTO[4], (0x1004, 1): bytes([70, 0, 1, 1])
        }[f, fn]
        memoria = bytearray(self.base)
        pacotes = []
        def responder(fd, pacote):
            pacotes.append(pacote)
            if pacote[3] == 0x8b:
                memoria[510:765] = b"".join(p[4:] for p in pacotes[-17:-1])[:255]
            return pacote[:4]+bytes(16)

        with tempfile.TemporaryDirectory() as pasta, ExitStack() as pilha:
            raiz = Path(pasta)
            pilha.enter_context(patch.object(e, "PASTA", raiz))
            pilha.enter_context(patch.object(e, "referencia", return_value=(
                self.base, self.alterada, e.sha(b"id"))))
            pilha.enter_context(patch.object(e, "Consulta", return_value=q))
            pilha.enter_context(patch.object(e, "livre"))
            pilha.enter_context(patch.object(e, "troca", side_effect=responder))
            pilha.enter_context(patch.object(e, "setor", side_effect=lambda _, i:
                                            bytes(memoria[i*255:(i+1)*255])))
            pilha.enter_context(patch.object(e.os.path, "samestat", return_value=True))
            pilha.enter_context(patch.object(e.hid, "open_hid", side_effect=lambda _:
                                            e.os.open("/dev/null", e.os.O_RDONLY)))
            localizar = pilha.enter_context(patch.object(e, "localizar_cabo"))
            for i, fase in enumerate(e.FASES):
                localizar.return_value = Path("null"), f"simulado-{i}", str(i)
                e.executar(fase, raiz)
                self.assertEqual(memoria, self.alterada if i == 0 else self.base)
                diario = (raiz / "ensaio-setor2" / (fase + ".jsonl")).read_text()
                eventos = [json.loads(l)["evento"] for l in diario.splitlines()]
                self.assertEqual(eventos[-1], "confirmada")
                self.assertEqual(eventos.count("pendente"), 0 if i == 2 else 18)
            self.assertEqual(len(pacotes), 36)
