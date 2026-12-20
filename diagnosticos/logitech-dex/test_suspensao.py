"""Eventos simulados. Não abre dispositivos nem envia avisos reais."""
import io
import json
import unittest
from unittest.mock import Mock, patch

import suspensao as s


class TestSuspensao(unittest.TestCase):
    def test_notificacoes(self):
        self.assertEqual(s.sinal(bytes.fromhex("1001410342b840"), 4), "enlace_ausente")
        self.assertEqual(s.sinal(bytes.fromhex("1001410302b840"), 4), "enlace_presente")
        self.assertIsNone(s.sinal(bytes.fromhex("1002410342b840"), 4))
        self.assertEqual(s.sinal(bytes.fromhex("10010400000100"), 4), "pedido_reconfiguracao")
        self.assertIsNone(s.sinal(bytes.fromhex("1001040b000100"), 4))

    def test_recusa_vinculo_incorreto(self):
        for pacote in ("1001410342a940", "10014002000000", "100141"):
            with self.assertRaises(RuntimeError):
                s.sinal(bytes.fromhex(pacote), 4)

    def test_entrada(self):
        self.assertFalse(s.atividade(s.EVENTO.pack(0, 0, 0, 0, 0)))
        self.assertTrue(s.atividade(s.EVENTO.pack(0, 0, 2, 0, -12)))
        for bloco in (b"", b"\x01", s.EVENTO.pack(0, 0, 0, 3, 0)):
            with self.assertRaises(RuntimeError):
                s.atividade(bloco)

    def janela(self, roteiro):
        agora = 0
        pacotes = []
        log = Mock()

        def aguardar(*args):
            nonlocal agora
            agora, fd, pacote = next(roteiro)
            if fd is not None:
                pacotes.append(pacote)
            return ([fd] if fd is not None else [], [], [])

        with (patch.object(s, "time") as tempo, patch.object(s, "avisar"),
              patch.object(s.select, "select", side_effect=aguardar),
              patch.object(s.os, "read", side_effect=lambda *_: pacotes.pop(0))):
            tempo.monotonic.side_effect = lambda: agora
            tempo.clock_gettime.side_effect = lambda _: agora
            resultado = s.observar(7, 8, 4, 330, log, Mock())
        return resultado, [(c.args[0], c.kwargs) for c in log.call_args_list]

    def test_reinicio_e_prazo(self):
        mover = s.EVENTO.pack(0, 0, 2, 1, 1234)
        ok, registros = self.janela(iter([(320, 8, mover), (330, None, None),
                                        (650, None, None), (653, 8, mover)]))
        self.assertTrue(ok)
        self.assertEqual(registros[0], ("prazo_sem_confirmacao", dict(inativo_s=330, reinicios=1)))
        self.assertFalse(registros[-1][1]["perda_sinalizada"])
        self.assertNotIn("1234", str(registros))

    def test_queda_e_retorno(self):
        ok, registros = self.janela(iter([
            (290, 7, bytes.fromhex("1001410342b840")),
            (296, 7, bytes.fromhex("1001410302b840")),
            (297, 8, s.EVENTO.pack(0, 0, 2, 1, 1)),
        ]))
        self.assertTrue(ok)
        self.assertEqual([r[0] for r in registros],
                         ["enlace_ausente", "enlace_presente", "atividade_apos_aviso"])

    def test_sem_retorno(self):
        ok, registros = self.janela(iter([(330, None, None), (510, None, None)]))
        self.assertFalse(ok)
        self.assertEqual(registros[-1][0], "sem_retorno")

    def test_registro(self):
        arq = io.StringIO()
        s.registrar(arq, s.time.monotonic(), "inicio", espera_s=330)
        self.assertEqual(set(json.loads(arq.getvalue())), {"utc", "segundos", "evento", "espera_s"})

    def test_resumo_nao_presume_sono(self):
        valores = dict(modo=1, slot=1, x=800, y=800, lod=2, hz=8000, bateria=50)
        linhas = [dict(evento="inicio", **valores), dict(evento="prazo_sem_confirmacao"),
                  dict(evento="retorno_confirmado", **valores)]
        self.assertIn("Suspensão não confirmada", s.interpretar(linhas))
        linhas[1]["evento"] = "enlace_ausente"
        linhas[2]["x"] = 805
        self.assertIn("Causa indeterminada", s.interpretar(linhas))
        self.assertIn("800 → 805", s.interpretar(linhas))

    def test_resumo_da_serie(self):
        linhas = [
            dict(evento="referencia"),
            dict(evento="atividade_apos_aviso", inativo_s=34.18),
            dict(evento="comparacao", prazo=30, atividade=True, modo=2, x=805),
            dict(evento="referencia"),
            dict(evento="comparacao", prazo=60, atividade=False, modo=1, x=800),
        ]
        self.assertEqual(list(s.etapas(linhas)), [
            "30 s · inatividade 34.18 s · host · X 805 DPI",
            "60 s · amostra inconclusiva",
        ])
