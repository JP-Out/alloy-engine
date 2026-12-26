"""O ensaio inteiro dos níveis contra um DEX em memória, sem acesso ao dispositivo."""
import binascii
from contextlib import nullcontext
import io
import json
import os
from pathlib import Path
import select
import signal
import socket
import struct
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import ensaio_perfil as e
import niveis as n
import test_backup_perfil

INDICES = {0: 0, 3: 3, 0x1004: 5, 0x2202: 9, 0x8061: 11, 0x8100: 13}
IDENTIDADE = bytes([2, 0, 0, 0, 0, 0, 12]) + bytes.fromhex("40b8c0a00000") + bytes(3)


def referencia():
    imagem = bytearray(test_backup_perfil.imagem())
    for pos in range(255, 1530, 255):
        imagem[pos:pos+4] = b"\6\3\0\0"
        for i, nivel in enumerate(n.ORIGINAL):
            struct.pack_into("<HHB", imagem, pos + 4 + 5*i, *nivel)
        imagem[pos+253:pos+255] = binascii.crc_hqx(imagem[pos:pos+253], 0xffff).to_bytes(2, "big")
    return bytes(imagem)


class Dex:
    """Responde HID++ e segue a pessoa que obedece aos avisos do script."""

    def __init__(self, imagem):
        self.imagem = bytearray(imagem)
        self.radio, self.instancia, self.ligado = False, 1, True
        self.gravacoes, self.avisos, self.ajustes = 0, [], []
        self.falha, self.carga, self.mudos = None, 80, 0
        self.recebidos = None
        self.partir()

    def partir(self):
        self.modo = 1
        self.sensor = struct.unpack_from("<HHB", self.imagem, 259)

    def localizar(self, radio):
        def buscar(requer_acesso=True):
            if radio != self.radio:
                raise RuntimeError("Isole um transporte do DEX")
            return Path("hidraw9"), "usb", str(self.instancia)
        return buscar

    def obedecer(self, texto, pronto, limite=None):
        self.avisos.append(texto)
        if "interruptor" in texto:
            self.ligado = False
        elif texto.startswith("Ligue o mouse"):
            self.ligado = True
            self.partir()
        else:
            self.radio = "ligue o receptor" in texto
            self.instancia += 1
            self.partir()
        if not pronto():
            raise AssertionError(texto)

    def exchange(self, _fd, pacote, aceita, **_):
        if pacote[0] == 0x10:
            if pacote[3] == 0xb5:
                resposta = b"\x11" + pacote[1:5] + b"\0\0\x40\xb8" + bytes(11)
            else:
                versao = {1: b"\7\2", 2: b"\0\x11", 4: b"\2\x11"}[pacote[4]]
                resposta = b"\x10" + pacote[1:5] + versao
        else:
            if not self.ligado or self.mudos:
                self.mudos -= bool(self.mudos)
                raise TimeoutError
            recurso = next(r for r, i in INDICES.items() if i == pacote[2])
            dados = self.responder(recurso, pacote[3] >> 4, pacote[4:])
            resposta = pacote[:4] + dados.ljust(16, b"\0")
        assert aceita(resposta)
        return resposta

    def responder(self, recurso, fn, dados):
        match recurso, fn:
            case 0, 0:
                return bytes([INDICES[int.from_bytes(dados[:2], "big")]])
            case 3, 0:
                return IDENTIDADE
            case 3, 1:
                fw = e.FW[dados[0]]
                return bytes.fromhex(fw.replace("c0a0", "40b8") if self.radio else fw)
            case 0x1004, 1:
                return bytes([self.carga, 8, 0 if self.radio else 1])
            case 0x2202, 5:
                x, y, lod = self.sensor
                return struct.pack(">BHHHHB", 0, x, x, y, y, lod)
            case 0x2202, 6:
                assert self.modo == 2, "ajuste fora do modo temporário"
                self.sensor = struct.unpack_from(">HHB", dados, 1)
                self.ajustes.append(self.sensor)
                return b""
            case 0x8061, 2:
                return self.imagem[256 - dados[0]:][:1]
            case 0x8100, 0:
                return e.CONTEXTO[0]
            case 0x8100, 1:
                self.partir()
                self.modo = dados[0]
                return b""
            case 0x8100, 2:
                return bytes([self.modo])
            case 0x8100, 4:
                return e.CONTEXTO[2]
            case 0x8100, 5:
                setor, offset = struct.unpack_from(">HH", dados)
                return bytes(self.imagem[255*setor + offset:][:16])
        raise AssertionError((recurso, fn))

    def troca(self, _fd, pacote):
        """Uma parte da gravação do setor 1."""
        fn = pacote[3] >> 4
        assert self.modo == 1 and pacote[2] == 13
        if fn == 6:
            assert pacote[4:10] == bytes.fromhex("0001000000ff")
            self.recebidos = b""
        elif fn == 7:
            if self.falha == (self.gravacoes, len(self.recebidos) // 16):
                self.imagem[255:255+len(self.recebidos)] = self.recebidos
                raise RuntimeError("Timeout sem confirmação")
            self.recebidos += pacote[4:]
        else:
            self.imagem[255:510] = self.recebidos[:255]
            self.gravacoes += 1
            self.partir()
        return pacote


class Niveis(unittest.TestCase):
    def setUp(self):
        self.base = referencia()
        self.dex = Dex(self.base)
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name) / "privado" / "niveis"
        self.raiz.parent.mkdir(mode=0o700)
        self.unidade = n.b.sha(IDENTIDADE)
        abrir = n.os.open
        for alvo, nome, valor in (
                (n.os, "geteuid", lambda: 1000),
                (n.Conexao, "conferir", self.conferir), (n.e, "D41", n.b.sha(self.base)),
                (n.e, "referencia", lambda _: (self.base, b"", self.unidade)),
                (n.e, "livre", Mock()), (n.e, "troca", self.dex.troca),
                (n, "acesso_hid", lambda *_: nullcontext()),
                (n, "localizar_cabo", self.dex.localizar(False)),
                (n, "localizar_receptor", self.dex.localizar(True)),
                (n, "esperar", self.dex.obedecer), (n.time, "sleep", Mock()),
                (n, "SILENCIO", 0), (n, "ATRASO", 0),
                (n.hid, "exchange", self.dex.exchange),
                (n.hid, "open_hid", lambda _: abrir("/dev/null", n.os.O_RDONLY)),
                (sys, "stdout", io.StringIO())):
            troca = patch.object(alvo, nome, valor)
            troca.start()
            self.addCleanup(troca.stop)

    @staticmethod
    def conferir(conexao):
        """Como a original, sem o nó em /dev."""
        n.exigir(n.presente(conexao.radio) == conexao.alvo, "Instância mudou")

    def executar(self):
        n.Ensaio(None, self.raiz).executar(lambda _: True)

    def eventos(self, fase):
        linhas = (self.raiz / fase / (fase + ".jsonl")).read_text().splitlines()
        return [json.loads(linha) for linha in linhas]

    def test_imagens_mudam_so_o_previsto_e_gravam_os_dois_lod_em_cada_nivel(self):
        imagens = n.montar(self.base)
        lidos = {nome: tuple(struct.iter_unpack("<HHB", imagem[259:284]))
                 for nome, imagem in imagens.items()}
        for niveis in lidos.values():
            self.assertEqual(niveis[0], n.ORIGINAL[0])
            for (x, y, _), (ox, oy, _) in zip(niveis[1:], n.ORIGINAL[1:]):
                self.assertEqual(len({x, y, ox}), 3)
                self.assertEqual(ox, oy)
        for i in range(1, 5):
            self.assertEqual({lidos["cabo-1"][i][2], lidos["cabo-2"][i][2]}, {1, 2})
            self.assertEqual(lidos["cabo-1"][i][:2], lidos["cabo-2"][i][:2])
        self.assertEqual(imagens["receptor"][255:257], b"\5\2")
        with self.assertRaises(RuntimeError):
            n.montar(imagens["cabo-1"])

    def test_ensaio_completo_devolve_a_memoria_original(self):
        self.executar()
        self.assertEqual(bytes(self.dex.imagem), self.base)
        self.assertEqual((self.dex.gravacoes, self.dex.modo), (n.GRAVACOES, 1))
        self.assertIn(n.EDITADO, self.dex.ajustes)
        # O modo temporário termina no nível que a memória aplica ao ligar.
        self.assertEqual(self.dex.ajustes[-1], n.ORIGINAL[0])
        self.assertEqual(len(self.dex.avisos), 6)
        for fase in n.FASES:
            self.assertEqual(self.eventos(fase)[-1]["evento"], "confirmada")
        # O backup do começo vem antes da primeira gravação.
        nomes = [evento["evento"] for evento in self.eventos("cabo")]
        self.assertLess(nomes.index("backup"), nomes.index("transacao"))
        self.assertTrue(self.eventos("ao-vivo")[-2]["mudou"])
        # Repetir o comando não grava de novo.
        self.executar()
        self.assertEqual(self.dex.gravacoes, n.GRAVACOES)

    def test_falha_no_meio_para_sem_reenvio_e_a_restauracao_recupera(self):
        for gravacao, parte in ((0, 0), (1, 3), (2, 15)):
            with self.subTest(gravacao=gravacao):
                self.setUp()
                self.dex.falha = (gravacao, parte)
                with self.assertRaises(RuntimeError):
                    self.executar()
                self.dex.falha = None
                with self.assertRaisesRegex(RuntimeError, "Quarentena"):
                    self.executar()
                self.assertEqual(self.dex.gravacoes, gravacao)
                n.Ensaio(None, self.raiz).restaurar()
                self.assertEqual(bytes(self.dex.imagem), self.base)
                for repetir in (self.executar, n.Ensaio(None, self.raiz).restaurar):
                    with self.assertRaises(RuntimeError):
                        repetir()

    def parar_na_segunda_gravacao(self):
        self.dex.falha = (1, 3)
        with self.assertRaises(RuntimeError):
            self.executar()
        self.dex.falha = None

    def test_restauracao_que_nao_enviou_pode_ser_repetida(self):
        self.parar_na_segunda_gravacao()
        restaurar = n.Ensaio(None, self.raiz).restaurar
        self.dex.carga = 20
        with self.assertRaisesRegex(RuntimeError, "Carga"):
            restaurar()
        self.dex.carga, self.dex.modo = 80, 2
        with self.assertRaisesRegex(RuntimeError, "temporário"):
            restaurar()
        self.assertEqual(self.dex.gravacoes, 1)
        self.dex.partir()
        restaurar()
        self.assertEqual(bytes(self.dex.imagem), self.base)
        # As tentativas sem envio continuam guardadas.
        self.assertEqual(len(list((self.raiz / "restaurar").glob("sem-envio-*"))), 2)

    def test_restauracao_que_caiu_no_envio_nao_se_repete(self):
        self.parar_na_segunda_gravacao()
        self.dex.falha = (1, 5)
        with self.assertRaisesRegex(RuntimeError, "Timeout"):
            n.Ensaio(None, self.raiz).restaurar()
        self.dex.falha = None
        with self.assertRaisesRegex(RuntimeError, "Não repetir"):
            n.Ensaio(None, self.raiz).restaurar()
        self.assertEqual(self.dex.gravacoes, 1)

    def test_fase_que_parou_antes_do_envio_recomeca(self):
        self.dex.carga = 20
        with self.assertRaisesRegex(RuntimeError, "Carga"):
            self.executar()
        self.dex.carga = 80
        with self.assertRaisesRegex(RuntimeError, "não gravou nada"):
            n.Ensaio(None, self.raiz).restaurar()
        self.assertEqual(self.dex.gravacoes, 0)
        self.executar()
        self.assertEqual((bytes(self.dex.imagem), self.dex.gravacoes), (self.base, n.GRAVACOES))

    def test_so_comeca_com_carga_para_a_gravacao_pelo_receptor(self):
        self.dex.carga = 49
        with self.assertRaisesRegex(RuntimeError, "mínimo 50%"):
            self.executar()
        self.assertEqual(self.dex.gravacoes, 0)

    def test_leitura_sem_resposta_depois_de_gravar_se_repete_sem_novo_envio(self):
        troca = self.dex.troca

        def calar(fd, pacote):
            resposta = troca(fd, pacote)
            if pacote[3] >> 4 == 8:
                self.dex.mudos = 1
            return resposta

        with patch.object(n.e, "troca", calar):
            self.executar()
        self.assertEqual((bytes(self.dex.imagem), self.dex.gravacoes), (self.base, n.GRAVACOES))

    def test_receptor_sem_resposta_depois_de_gravar_repete_a_conferencia(self):
        registro, falhas = n.vinculo, []

        def calar(fd):
            if self.dex.gravacoes == 3 and not falhas:
                falhas.append(fd)
                raise TimeoutError
            registro(fd)

        with patch("lote_radio.vinculo", calar):
            self.executar()
        self.assertEqual((len(falhas), self.dex.gravacoes), (1, n.GRAVACOES))
        self.assertEqual(bytes(self.dex.imagem), self.base)

    def test_resposta_atrasada_nao_vale_para_o_pedido_seguinte_nem_sobra(self):
        nosso, dele = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        self.addCleanup(nosso.close)
        self.addCleanup(dele.close)
        pedidos = []

        def trocar(fd, pacote, aceita, **_):
            pedidos.append(pacote)
            if len(pedidos) == 1:
                dele.send(pacote[:4] + b"atrasada".ljust(16, b"\0"))
                raise TimeoutError
            self.assertFalse(select.select([fd], [], [], 0)[0])
            return pacote[:4] + b"certa".ljust(16, b"\0")

        with patch.object(n, "ATRASO", 0.05), patch.object(n.hid, "exchange", trocar):
            lida = n.Leitor(nosso.fileno(), 255).get(0)
        self.assertEqual((lida[:5], len(pedidos)), (b"certa", 2))

    def test_interrupcao_so_vale_depois_do_envio_e_da_conferencia(self):
        troca = self.dex.troca

        def interromper(fd, pacote):
            if self.dex.gravacoes == 0 and pacote[3] >> 4 == 7:
                os.kill(os.getpid(), signal.SIGINT)
            return troca(fd, pacote)

        with patch.object(n.e, "troca", interromper), self.assertRaises(KeyboardInterrupt):
            self.executar()
        self.assertEqual(self.dex.gravacoes, 1)
        self.assertEqual(bytes(self.dex.imagem), n.montar(self.base)["cabo-1"])
        self.assertIn("cabo-1", [evento["evento"] for evento in self.eventos("cabo")])

    def test_ciclo_curto_do_interruptor_pede_outro(self):
        respostas = iter([False, False, False, True, False, False, False, True])
        conexao = Mock(responde=lambda: next(respostas), fd=-1)
        avisos = []

        def esperar(texto, pronto):
            avisos.append(texto)
            self.assertTrue(pronto())

        with patch.object(n, "esperar", esperar), patch.object(n, "SILENCIO", 10), \
                patch.object(n, "descartar_atrasadas"), \
                patch.object(n.time, "monotonic", Mock(side_effect=[0, 1, 2, 20, 31, 32])):
            n.Ensaio.religar_pelo_interruptor(conexao)
        self.assertEqual(len([a for a in avisos if "interruptor" in a]), 2)

    def test_parada_explica_se_ficou_gravacao_pela_metade(self):
        ensaio = n.Ensaio(None, self.raiz)
        ensaio.explicar(KeyboardInterrupt())
        self.assertIn("PAROU: interrompido", sys.stdout.getvalue())
        self.assertIn("Nenhuma gravação", sys.stdout.getvalue())
        self.parar_na_segunda_gravacao()
        ensaio.explicar(RuntimeError("depois"))
        self.assertIn("não continua sozinho", sys.stdout.getvalue())
        self.assertEqual((self.raiz / "erros.log").stat().st_mode & 0o777, 0o600)

    def test_memoria_diferente_da_referencia_nao_recebe_nada(self):
        self.dex.imagem[300] ^= 1
        crc = binascii.crc_hqx(self.dex.imagem[255:508], 0xffff)
        self.dex.imagem[508:510] = crc.to_bytes(2, "big")
        with self.assertRaisesRegex(RuntimeError, "Setor 1 divergente"):
            self.executar()
        self.assertEqual((self.dex.gravacoes, self.dex.ajustes), (0, []))

    def test_pelo_receptor_so_as_imagens_do_ensaio(self):
        imagem = n.montar(self.base)["receptor"]
        with self.assertRaisesRegex(RuntimeError, "Imagem fora"):
            e.pacotes(13, imagem, ativo=True, radio=True)
        self.assertEqual(len(e.pacotes(13, imagem, ativo=True, radio=True,
                                       autorizadas={n.b.sha(imagem)})), 18)


if __name__ == "__main__":
    unittest.main()
