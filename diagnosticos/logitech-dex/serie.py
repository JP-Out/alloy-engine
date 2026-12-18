"""Série autorizada de inatividade em host com marcador reversível de X."""
import signal
import time

from detalhes import lista, setor
from ensaio import enviar, estado
from persistencia import BASE, MARCA
from receptor import registro
from sonda import Consulta, exigir


class PerdaEvdev(RuntimeError):
    """Amostra de atividade inválida, independente do canal de controle."""


def comparar(fd, identidade, observar, log, avisar, conferir, prazos=(30, 60, 120, 300)):
    q = Consulta(fd, 1)
    exigir(q.identidade() == identidade, "Unidade mudou")
    for sub, versao in [(1, "0702"), (2, "0011")]:
        exigir(registro(fd, 0x81, 0xf1, sub)[1:].hex() == versao, "Receptor divergente")
    exigir(q.get(3, 1, b"\x01")[:8].hex() == "004d504d37030007", "Firmware mudou")
    for recurso in (0x2202, 0x8061, 0x8100):
        q.descobrir(recurso)
    exigir(q.get(0x8100)[:9].hex() == "0107010501051000ff", "Perfil divergente")
    dominio = lista(q, 0)
    exigir(dominio[dominio.index(800)+1] == 805, "Passo divergente")
    perfil = setor(q, 1)

    def ler():
        conferir()
        exigir(q.get(3) == identidade, "Identidade mudou")
        modo = q.get(0x8100, 2)[0]
        exigir(modo in (1, 2), "Modo inválido")
        if modo == 1:
            exigir(q.get(0x8100, 4)[:2] == b"\0\1", "Slot mudou")
        valor = estado(q)
        exigir(valor == estado(q) and valor in (BASE, MARCA), "Leitura divergente")
        return modo, valor

    for prazo in prazos:
        avisar(log, f"Etapa de {prazo} s. Deixe o DEX parado até o aviso.")
        exigir(ler() == (1, BASE) and setor(q, 1) == perfil, "Original divergente")
        log("referencia", prazo=prazo, modo=1, x=BASE[0])
        # Adiar interrupções durante a troca de modo e a restauração.
        sinais = {signal.SIGINT, signal.SIGTERM, signal.SIGHUP}
        anterior = signal.pthread_sigmask(signal.SIG_BLOCK, sinais)
        cancelado = False
        try:
            exigir(enviar(q, "modo", 2) == "ACK", "Modo host recusado")
            time.sleep(0.3)
            exigir(ler() == (2, BASE), "Estado inicial em host divergente")
            resposta = enviar(q, 0, MARCA)
            time.sleep(0.35)
            modo, valor = ler()
            marcado = (modo, valor) == (2, MARCA) and resposta == "ACK"
            log("marcador", prazo=prazo, modo=modo, x=valor[0], resposta=resposta)
            retorno = False
            if marcado:
                try:
                    signal.pthread_sigmask(signal.SIG_SETMASK, anterior)
                    retorno = observar(prazo)
                except PerdaEvdev:
                    log("perda_evdev", prazo=prazo)
                except KeyboardInterrupt:
                    cancelado = True
                finally:
                    signal.pthread_sigmask(signal.SIG_BLOCK, sinais)
            modo, valor = ler()
            exigir(setor(q, 1) == perfil, "Setor alterado")
            log("comparacao", prazo=prazo, modo=modo, x=valor[0], atividade=retorno)
            if modo == 2:
                if valor == MARCA:
                    exigir(enviar(q, 0, BASE) == "ACK" and ler() == (2, BASE),
                           "Falha ao restaurar X")
                exigir(enviar(q, "modo", 1) == "ACK", "Falha ao voltar ao onboard")
                time.sleep(0.3)
            exigir(ler() == (1, BASE) and setor(q, 1) == perfil, "Falha na restauração")
            log("original_confirmado", prazo=prazo)
            if cancelado:
                raise KeyboardInterrupt
            exigir(marcado and retorno, "Etapa inconclusiva, original confirmado")
        finally:
            signal.pthread_sigmask(signal.SIG_SETMASK, anterior)
        time.sleep(2)
