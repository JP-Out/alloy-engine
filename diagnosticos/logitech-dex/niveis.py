"""Ensaio dos níveis de DPI do perfil 1 (REF-050), em um comando só.

Grava os níveis 2 a 5 pelo cabo e pelo receptor, confere depois de religar,
escolhe níveis ao vivo e devolve a memória original. O script avisa cada ação
física, espera por ela e segue sozinho. São quatro gravações do setor 1, já
contando a restauração. Uma falha interrompe tudo. Antes de qualquer envio, basta
repetir o comando; depois, sem reenvio, só `--restaurar`, com autorização
própria, volta a gravar. `--conferir` só lê arquivos locais, sem abrir o mouse.
"""
import argparse
import binascii
from contextlib import contextmanager
import fcntl
import os
from pathlib import Path
import select
import shutil
import signal
import struct
import sys
import time
import traceback

from acesso import acesso_hid
import backup_perfil as b
from detalhes import setor_bruto
import ensaio
import ensaio_perfil as e
from lote_radio import anterior, contexto, dupla
from receptor import localizar_receptor, vinculo
from setor_radio import carga
from sonda import Consulta, exigir, hid, localizar_cabo

GRAVACOES = 4
# Pelo receptor a bancada exige 50%. O ensaio só começa se puder chegar até lá.
CARGA_INICIAL = 50
SILENCIO = 10  # Segundos com o mouse desligado, para provar o ciclo de energia.
ATRASO = 5  # Segundos à espera de uma resposta atrasada antes de seguir.
SINAIS = {signal.SIGINT, signal.SIGTERM, signal.SIGHUP}
# Minutos até o fim, contando esta fase. Estimativa para mostrar na tela.
FALTAM = {"cabo": 5, "ao-vivo": 4, "receptor": 3, "retencao": 2, "volta": 2, "final": 1}
FASES = ("cabo", "ao-vivo", "receptor", "retencao", "volta", "final")
ORIGINAL = ((800, 800, 2), (1200, 1200, 2), (1600, 1600, 2), (2400, 2400, 2), (3200, 3200, 2))
# Taxa do receptor, taxa do cabo e os níveis 2 a 5. O nível 1 não muda. Entre
# a primeira e a segunda imagem só o LOD troca, então cada nível grava os dois.
IMAGENS = {
    "cabo-1": (6, 2, ((1210, 1220, 1), (1610, 1620, 2), (2420, 2440, 1), (3220, 3240, 2))),
    "cabo-2": (6, 2, ((1210, 1220, 2), (1610, 1620, 1), (2420, 2440, 2), (3220, 3240, 1))),
    "receptor": (5, 2, ((1230, 1240, 1), (1630, 1640, 2), (2460, 2480, 1), (3260, 3280, 2))),
}
# O nível 3 com um valor que não está na memória, como um nível editado na tela.
EDITADO = (1650, 1660, 2)
RELIGAR_CABO = ("Tire o cabo do computador, desligue o mouse por 10 segundos, "
                "ligue e recoloque o cabo.")


def raiz_padrao():
    return b.PASTA / "perfil1-niveis"


def montar(base):
    """As três imagens do ensaio. Só o setor 1 muda, nos bytes previstos."""
    b.validar(base)
    exigir(b.sha(base) == e.D41, "Referência divergente")
    exigir(tuple(struct.iter_unpack("<HHB", base[259:284])) == ORIGINAL
           and base[255:259] == b"\6\3\0\0", "Perfil 1 inesperado")
    imagens = {}
    for nome, (radio, cabo, niveis) in IMAGENS.items():
        nova = bytearray(base)
        nova[255:257] = bytes((radio, cabo))
        for i, nivel in enumerate(niveis, 1):
            struct.pack_into("<HHB", nova, 259 + 5*i, *nivel)
        nova[508:510] = binascii.crc_hqx(nova[255:508], 0xffff).to_bytes(2, "big")
        b.validar(nova)
        previstos = {255, 256, *range(264, 284), 508, 509}
        exigir({i for i in range(1530) if base[i] != nova[i]} <= previstos, "Delta inesperado")
        imagens[nome] = bytes(nova)
    return imagens


def esperar(texto, pronto, limite=900):
    """Mostra uma ação física e segue assim que ela aparece."""
    print(f"\n>>> {texto}\n    Esperando você. O teste segue sozinho quando perceber.", flush=True)
    fim = time.monotonic() + limite
    while time.monotonic() < fim:
        if pronto():
            print("Certo. Agora é com o programa: não mexa em nada até o próximo aviso.", flush=True)
            return
        time.sleep(0.5)
    raise RuntimeError("A ação não foi vista a tempo")


@contextmanager
def sem_interrupcao():
    """Fechar a janela ou apertar Ctrl+C só vale depois do envio e da conferência."""
    antes = signal.pthread_sigmask(signal.SIG_BLOCK, SINAIS)
    try:
        yield
    finally:
        signal.pthread_sigmask(signal.SIG_SETMASK, antes)


def presente(radio):
    """O transporte pedido, se for o único do DEX ligado ao computador."""
    localizar = localizar_receptor if radio else localizar_cabo
    try:
        return localizar(requer_acesso=False)
    except (RuntimeError, OSError, ValueError):
        return None


def trocar(texto, radio, instancia=None):
    """Espera o transporte aparecer. Com `instancia`, só depois de reconectado."""
    def pronto():
        alvo = presente(radio)
        return alvo and f"{alvo[1]}:{alvo[2]}:" != (instancia or "").rsplit(":", 1)[0] + ":"

    if not pronto():
        esperar(texto, pronto)
    time.sleep(1)


def descartar_atrasadas(fd):
    """Uma resposta atrasada valeria para o pedido seguinte ou cairia no meio de um envio."""
    fim = time.monotonic() + ATRASO
    while (resta := fim - time.monotonic()) > 0:
        if select.select([fd], [], [], resta)[0]:
            exigir(os.read(fd, 64), "Interface HID desconectada")


class Leitor(Consulta):
    """Repete uma leitura sem resposta. Os envios do ensaio não passam por aqui."""

    def get(self, recurso, fn=0, dados=b""):
        for _ in range(4):
            try:
                return super().get(recurso, fn, dados)
            except TimeoutError:
                descartar_atrasadas(self.fd)
        return super().get(recurso, fn, dados)


class Conexao:
    def __init__(self, fd, alvo, no, radio):
        self.fd, self.alvo, self.no, self.radio = fd, alvo, no, radio
        self.instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"
        self.q = Leitor(fd, 1 if radio else 255)

    def conferir(self):
        localizar = localizar_receptor if self.radio else localizar_cabo
        exigir(localizar() == self.alvo and os.path.samestat(os.fstat(self.fd), self.no.stat()),
               "Instância ou acesso mudou")

    def responde(self):
        self.conferir()
        try:
            Consulta(self.fd, self.q.alvo).get(0, 0, b"\0\3")
            return True
        except (RuntimeError, OSError):
            return False

    def preparar(self, unidade):
        self.conferir()
        e.livre(self.no, aberto=True)
        if self.radio:
            vinculo(self.fd)
        # Ao trocar de transporte, o mouse leva alguns segundos para responder.
        if not self.responde():
            if not any(self.responde() for _ in range(5)):
                esperar("Ligue o mouse e mexa nele.", self.responde)
            descartar_atrasadas(self.fd)
        exigir(b.sha(self.q.identidade()) == unidade, "Unidade divergente")
        for recurso in (0x8100, 0x2202, 0x8061, 0x1004):
            self.q.descobrir(recurso)
        exigir(self.q.indices[0x8100] == 13, "Índice divergente")

    def bateria(self, log, minimo=30):
        if self.radio:
            log("carga", percentual=carga(self.q))
            return
        for _ in range(10):
            lida = self.q.get(0x1004, 1)
            if lida[2] in (1, 2, 3):
                break
            time.sleep(1)  # Logo depois de ligar o cabo, o mouse ainda não indica a carga.
        exigir(minimo <= lida[0] <= 100 and lida[2] in (1, 2, 3),
               f"Carga USB insuficiente ou incerta: {lida[0]}%, mínimo {minimo}%")
        log("carga", percentual=lida[0])


@contextmanager
def conectar(radio):
    alvo = presente(radio)
    exigir(alvo, "Transporte ausente ou mais de um ligado")
    no = Path("/dev") / alvo[0].name

    def aviso(evento, **_):
        print(evento, flush=True)

    with acesso_hid(alvo, aviso):
        e.livre(no)
        fd = hid.open_hid(alvo[0])
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            yield Conexao(fd, alvo, no, radio)
        finally:
            os.close(fd)


class Ensaio:
    def __init__(self, d41, raiz=None):
        exigir(os.geteuid() != 0, "Use usuário comum")
        self.d41 = d41
        self.base, _, self.unidade = e.referencia(d41)
        self.imagens = montar(self.base)
        self.autorizadas = {b.sha(imagem) for imagem in self.imagens.values()}
        self.raiz = raiz or raiz_padrao()

    def diario(self, fase):
        return self.raiz / fase / (fase + ".jsonl")

    def eventos(self, fase, *nomes):
        """O registro de `transacao` chega ao disco antes do primeiro envio."""
        texto = self.diario(fase).read_text() if self.diario(fase).exists() else ""
        return any(f'"evento": "{nome}"' in texto for nome in nomes)

    def feita(self, fase):
        """Confirmada antes. Uma fase que enviou e não concluiu bloqueia o ensaio."""
        if not self.eventos(fase, "transacao", "confirmada"):
            return False
        anterior(self.raiz, fase, self.unidade)
        return True

    @contextmanager
    def fase(self, conexao, nome):
        self.raiz.mkdir(mode=0o700, parents=True, exist_ok=True)
        e.privado(self.raiz, True)
        self.guardar_tentativa(nome)
        with e.diario(self.raiz / nome, nome, conexao.instancia, self.unidade, "niveis",
                      (nome,)) as log:
            conexao.preparar(self.unidade)
            yield log

    def guardar_tentativa(self, fase):
        """Uma tentativa que parou antes do envio fica guardada e dá lugar a outra."""
        diario = self.diario(fase)
        if diario.exists() and not self.eventos(fase, "transacao", "confirmada"):
            e.privado(diario)
            numero = len(list(diario.parent.glob("sem-envio-*.jsonl"))) + 1
            diario.rename(diario.with_name(f"sem-envio-{numero}.jsonl"))
            e.sincronizar(diario.parent)

    def ler(self, conexao, imagem, log, etapa):
        """Duas leituras integrais iguais à imagem, guardadas na pasta privada."""
        for tentativa in range(3):
            try:
                return dupla(conexao.q, self.unidade, imagem, conexao.radio, conexao.conferir,
                             self.raiz, log, etapa)
            except TimeoutError:  # As consultas ao receptor não passam pelo `Leitor`.
                if tentativa == 2:
                    raise
                descartar_atrasadas(conexao.fd)

    def gravar(self, conexao, de, para, log, etapa):
        exigir(e.referencia(self.d41)[::2] == (self.base, self.unidade), "Backup mudou")
        e.livre(conexao.no, aberto=True)
        conexao.bateria(log)
        contexto(conexao.q, de, conexao.radio)
        exigir(b.sha(conexao.q.get(3)) == self.unidade, "Identidade mudou")
        with sem_interrupcao():
            log("transacao", etapa=etapa, origem=b.sha(de), destino=b.sha(para))
            e.transmitir(conexao.fd, 13, para, conexao.conferir, log, ativo=True,
                         radio=conexao.radio, autorizadas=self.autorizadas)
            self.ler(conexao, para, log, etapa)

    def cabo(self):
        trocar("Tire o receptor e ligue o mouse pelo cabo.", radio=False)
        with conectar(False) as c, self.fase(c, "cabo") as log:
            self.ler(c, self.base, log, "backup")
            c.bateria(log, CARGA_INICIAL)
            self.gravar(c, self.base, self.imagens["cabo-1"], log, "cabo-1")
            self.gravar(c, self.imagens["cabo-1"], self.imagens["cabo-2"], log, "cabo-2")

    def ao_vivo(self, perguntar):
        trocar(RELIGAR_CABO, radio=False, instancia=anterior(self.raiz, "cabo", self.unidade))
        with conectar(False) as c, self.fase(c, "ao-vivo") as log:
            imagem = self.imagens["cabo-2"]
            self.ler(c, imagem, log, "religado")
            niveis = tuple(struct.iter_unpack("<HHB", imagem[259:284]))
            try:
                self.enviar(c, "modo", 2)
                for numero, valores in (*enumerate(niveis, 1), (3, EDITADO)):
                    self.escolher(c, valores)
                    log("nivel", numero=numero, valores=valores)
                print("\nMexa o mouse por 15 segundos. O DPI vai alternar entre 800 e 3.220.", flush=True)
                # Termina no nível 1, que é o que a memória aplica fora do modo temporário.
                for numero in (1, 5, 1, 5, 1):
                    self.escolher(c, niveis[numero - 1])
                    print("nível", numero, flush=True)
                    time.sleep(3)
            finally:
                self.enviar(c, "modo", 1)
            self.ler(c, imagem, log, "memoria-intacta")
            log("ponteiro", mudou=perguntar(
                "\nEsperando você: digite s ou n e aperte Enter.\n"
                "O ponteiro acelerou e desacelerou junto? [s/n] "))

    @staticmethod
    def enviar(conexao, campo, valores):
        conexao.conferir()
        exigir(ensaio.enviar(conexao.q, campo, valores) == "ACK", "Ajuste ao vivo recusado")
        time.sleep(0.3)

    def escolher(self, conexao, valores):
        self.enviar(conexao, 0, valores)
        exigir(ensaio.estado(conexao.q)[:3] == valores, "O nível não ficou em uso")
        exigir(conexao.q.get(0x8100, 2)[0] == 2, "O mouse saiu do modo temporário")

    def receptor(self):
        trocar("Tire o cabo do computador e ligue o receptor, perto do mouse.", radio=True)
        with conectar(True) as c, self.fase(c, "receptor") as log:
            self.ler(c, self.imagens["cabo-2"], log, "antes")
            self.gravar(c, self.imagens["cabo-2"], self.imagens["receptor"], log, "receptor")

    def retencao(self):
        trocar("Tire o cabo do computador e ligue o receptor, perto do mouse.", radio=True)
        with conectar(True) as c:
            self.religar_pelo_interruptor(c)
            with self.fase(c, "retencao") as log:
                self.ler(c, self.imagens["receptor"], log, "religado")

    @staticmethod
    def religar_pelo_interruptor(conexao):
        """O receptor continua ligado: o ciclo aparece como 10 s de silêncio e volta."""
        while True:
            esperar("Desligue o mouse pelo interruptor e espere o próximo aviso.",
                    lambda: not any(conexao.responde() for _ in range(3)))
            print(f"Contando {SILENCIO} segundos com o mouse desligado.", flush=True)
            fim = time.monotonic() + SILENCIO
            while time.monotonic() < fim and not conexao.responde():
                time.sleep(0.2)
            if time.monotonic() >= fim:
                break
            print(f"O mouse voltou antes dos {SILENCIO} segundos.", flush=True)
        esperar("Ligue o mouse e mexa nele.", conexao.responde)
        descartar_atrasadas(conexao.fd)

    def volta(self):
        trocar("Tire o receptor e ligue o mouse pelo cabo.", radio=False)
        with conectar(False) as c, self.fase(c, "volta") as log:
            self.ler(c, self.imagens["receptor"], log, "antes")
            self.gravar(c, self.imagens["receptor"], self.base, log, "original")

    def final(self):
        trocar(RELIGAR_CABO, radio=False, instancia=anterior(self.raiz, "volta", self.unidade))
        with conectar(False) as c, self.fase(c, "final") as log:
            self.ler(c, self.base, log, "original")

    def executar(self, perguntar):
        passos = {"cabo": self.cabo, "ao-vivo": lambda: self.ao_vivo(perguntar),
                  "receptor": self.receptor, "retencao": self.retencao, "volta": self.volta,
                  "final": self.final}
        exigir(not (self.raiz / "restaurar").exists(), "Ensaio encerrado pela restauração")
        for numero, fase in enumerate(FASES, 1):
            if self.feita(fase):
                print(f"[{numero}/{len(FASES)}] {fase}: já concluída", flush=True)
                continue
            print(f"\n[{numero}/{len(FASES)}] {fase} · falta cerca de {FALTAM[fase]} min", flush=True)
            passos[fase]()
        print("\nPronto. Os 1.530 bytes do mouse são iguais aos do começo.", flush=True)

    def conferir(self):
        """Tudo o que dá para saber sem abrir o mouse: backup, programas e situação."""
        faltam = [nome for nome in ("fuser", "pgrep", "getfacl", "setfacl", "lxsudo")
                  if not shutil.which(nome)]
        exigir(not faltam, "Programas ausentes: " + ", ".join(faltam))
        print("Backup D41 íntegro e três imagens montadas.")
        exigir(not (self.raiz / "restaurar").exists(), "Ensaio encerrado pela restauração")
        feitas = [fase for fase in FASES if self.feita(fase)]
        print("Fases concluídas:", ", ".join(feitas) or "nenhuma")

    def pendente(self):
        """Uma gravação foi enviada e a fase dela não terminou."""
        return any(self.eventos(fase, "transacao") and not self.eventos(fase, "confirmada")
                   for fase in FASES)

    def explicar(self, erro):
        """O motivo da parada e o que fazer. O rastro completo fica na pasta privada."""
        if self.raiz.exists():
            fd = os.open(self.raiz / "erros.log", os.O_WRONLY | os.O_CREAT | os.O_APPEND
                         | os.O_NOFOLLOW, 0o600)
            with os.fdopen(fd, "a") as arq:
                traceback.print_exception(erro, file=arq)
        if self.eventos("restaurar", "confirmada"):
            saida = "A restauração já devolveu a memória original. Não há o que repetir."
        elif self.eventos("restaurar", "transacao"):
            saida = "A restauração foi enviada e não terminou. Não repita. Deixe o mouse no cabo."
        elif self.pendente():
            saida = ("Uma gravação começou e a fase não terminou. O ensaio não continua sozinho.\n"
                     "Deixe o mouse ligado e chame o responsável pelo ensaio.")
        else:
            saida = ("Nenhuma gravação ficou pela metade. Resolva o motivo acima, desligue e ligue "
                     "o mouse\ne repita o comando.")
        motivo = str(erro) or "interrompido"
        print(f"\nPAROU: {motivo}\n{saida}", flush=True)

    def restaurar(self):
        """Devolve o setor 1 depois de uma falha, com um envio só e pelo cabo."""
        exigir(any(self.eventos(fase, "transacao") for fase in FASES),
               "O ensaio não gravou nada. Não há o que restaurar")
        exigir(not self.eventos("restaurar", "confirmada"), "A restauração já foi feita")
        exigir(not self.eventos("restaurar", "transacao"),
               "A restauração já foi enviada e não terminou. Não repetir")
        trocar("Tire o receptor e ligue o mouse pelo cabo.", radio=False)
        with conectar(False) as c, self.fase(c, "restaurar") as log:
            fw = tuple(c.q.get(3, 1, bytes([i])).hex() for i in (0, 1))
            exigir(fw == e.FW, "Firmware divergente")
            exigir(c.q.get(0x8100, 2) == e.CONTEXTO[1],
                   "Mouse em modo temporário. Desligue, ligue e repita o comando")
            exigir((c.q.get(0x8100), c.q.get(0x8100, 4)) == (e.CONTEXTO[0], e.CONTEXTO[2]),
                   "Perfil divergente")
            atual = setor_bruto(c.q, 1)
            exigir(setor_bruto(c.q, 1) == atual, "Leituras divergentes")
            for i in (0, 2, 3, 4, 5):
                exigir(setor_bruto(c.q, i) == self.base[255*i:255*i+255], f"Setor {i} divergente")
            log("lido", setor=atual.hex())
            if atual == self.base[255:510]:
                print("A memória já é a original. Nada foi gravado.", flush=True)
            else:
                exigir(e.referencia(self.d41)[::2] == (self.base, self.unidade), "Backup mudou")
                e.livre(c.no, aberto=True)
                c.bateria(log)
                with sem_interrupcao():
                    log("transacao", etapa="restaurar", origem=b.sha(atual),
                        destino=b.sha(self.base))
                    e.transmitir(c.fd, 13, self.base, c.conferir, log, ativo=True)
                    self.ler(c, self.base, log, "original")
            self.ler(c, self.base, log, "original")
        print("\nMemória original de volta.", flush=True)


def perguntar(texto):
    while True:
        resposta = input(texto).strip().lower()
        if resposta in ("s", "n"):
            return resposta == "s"


def encerrar(*_):
    """Fechar a janela passa pelo mesmo caminho do Ctrl+C e devolve o modo do mouse."""
    raise KeyboardInterrupt


def principal():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path, help="pasta do backup de referência")
    acao = parser.add_mutually_exclusive_group()
    acao.add_argument("--restaurar", action="store_true")
    acao.add_argument("--conferir", action="store_true")
    parser.add_argument("--confirmacao",
                        help="niveis-4-gravacoes, ou niveis-restaurar com --restaurar")
    args = parser.parse_args()
    if args.conferir:
        Ensaio(args.d41).conferir()
        return 0
    esperada = "niveis-restaurar" if args.restaurar else f"niveis-{GRAVACOES}-gravacoes"
    exigir(args.confirmacao == esperada, "Confirmação divergente")
    for sinal in SINAIS:
        signal.signal(sinal, encerrar)
    ensaio_niveis = Ensaio(args.d41)
    try:
        if args.restaurar:
            ensaio_niveis.restaurar()
        else:
            ensaio_niveis.executar(perguntar)
        return 0
    except (Exception, KeyboardInterrupt) as erro:
        ensaio_niveis.explicar(erro)
        return 1


if __name__ == "__main__":
    sys.exit(principal())
