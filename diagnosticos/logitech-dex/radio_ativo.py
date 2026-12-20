"""Perfil 1 marcado por cabo. Apenas GET de memória pelo rádio e X temporário host."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import time

from acesso import identificar_evento
import backup_perfil as backup
from detalhes import lista, setor
from ensaio import enviar, estado
import ensaio_perfil as e
from mapa_perfil import pasta_campo, referencia_nova
from receptor import localizar_receptor
from sonda import Consulta, exigir, hid
from suspensao import avisar, observar

ONBOARD = (805, 800, 2, 6)


def dupla_radio(fd, conferir, unidade, candidato, raiz, log, etapa):
    def ler():
        dados = backup.leitura(fd, conferir)
        imagem, assinatura, fw, controle = dados
        exigir(assinatura == unidade and imagem == candidato, "Unidade ou setores divergentes")
        sensor = controle[3]
        exigir(sensor == bytes.fromhex("00032503250320032002")+bytes(6)
               and controle[4][0] == 6, "Sensor ou taxa divergente")
        return dados
    a = ler()
    b = ler()
    destino = backup.gravar_local(raiz / "leituras", a, b)
    log(etapa, sha256=e.sha(a[0]), backup=destino.name)
    print(etapa, "dupla integral", e.sha(a[0]), "X 805 Y 800 LOD 2 8000 Hz", flush=True)


def marcador(host, dominio):
    exigir(host in (ONBOARD, (800, 800, 2, 6)), "Valor inicial host inesperado")
    x = host[0]
    novo = x + 5 if x == 805 else x - 5
    exigir(abs(dominio.index(novo) - dominio.index(x)) == 1, "Passo inesperado")
    return (novo, *host[1:])


def teste(q, candidato, unidade, conferir, aguardar, log):
    def ler():
        conferir()
        exigir(e.sha(q.get(3)) == unidade, "Identidade divergente")
        modo = q.get(0x8100, 2)[0]
        exigir(modo in (1, 2), "Modo desconhecido")
        if modo == 1:
            exigir(q.get(0x8100, 4)[:2] == b"\0\1", "Slot divergente")
        valor = estado(q)
        exigir(estado(q) == valor, "Duas leituras divergentes")
        return modo, valor

    dominio = lista(q, 0)
    exigir(ler() == (1, ONBOARD) and setor(q, 1) == candidato[255:510], "Original divergente")
    exigir(enviar(q, "modo", 2) == "ACK", "Modo host recusado")
    time.sleep(0.3)
    modo, host = ler()
    exigir(modo == 2, "Modo divergente")
    marca = marcador(host, dominio)
    exigir(enviar(q, 0, marca) == "ACK", "Marcador recusado")
    time.sleep(0.35)
    exigir(ler() == (2, marca), "Marcador divergente")
    log("marcador", original=host[0], temporario=marca[0])
    print("Host", host[0], "→", marca[0], flush=True)
    avisar(log, "Deixe o DEX parado por 342 s. Aguarde o aviso para mover.")
    retorno = aguardar()
    modo, valor = ler()
    exigir(setor(q, 1) == candidato[255:510], "Perfil alterado")
    log("retorno", modo=modo, x=valor[0], atividade=retorno)
    print("Retorno observado", retorno, modo, valor, flush=True)
    if modo == 2:
        exigir(valor == marca, "Marcador inesperado")
        exigir(enviar(q, 0, host) == "ACK" and ler() == (2, host), "Falha ao restaurar X")
        exigir(enviar(q, "modo", 1) == "ACK", "Falha ao voltar ao onboard")
        time.sleep(0.3)
    else:
        exigir(valor == ONBOARD, "Valor onboard divergente")
    exigir(ler() == (1, ONBOARD), "Onboard divergente")


def executar(d41):
    exigir(os.geteuid() != 0, "Use usuário comum")
    _, candidato, unidade = referencia_nova(d41, "ativo")
    raiz = pasta_campo("ativo")
    anterior = json.loads((raiz / "diario/ciclo.jsonl").read_text().splitlines()[-1])
    exigir(anterior["evento"] == "confirmada" and anterior["unidade"] == unidade
           and not (raiz / "diario/volta.jsonl").exists(), "Fora da etapa de rádio")
    alvo = localizar_receptor()
    evento = identificar_evento(alvo)
    node = Path("/dev/input") / evento[0].name
    raw = Path("/dev") / alvo[0].name
    e.livre(raw)
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        e.livre(raw, aberto=True)

        def conferir():
            exigir(localizar_receptor() == alvo and identificar_evento(alvo) == evento
                   and os.path.samestat(os.fstat(fd), raw.stat())
                   and node.stat().st_rdev == evento[2] and os.access(node, os.R_OK),
                   "Dispositivo ou acesso mudou")

        with e.diario(raiz / "radio", "radio", str(alvo[2]), unidade,
                      "host temporario", fases=("radio",)) as log:
            conferir()
            dupla_radio(fd, conferir, unidade, candidato, raiz, log, "antes")
            q = Consulta(fd, 1)
            exigir(e.sha(q.identidade()) == unidade, "Unidade divergente")
            for f in (0x8100, 0x2202, 0x8061, 0x1d4b):
                q.descobrir(f)

            def aguardar():
                entrada = os.open(node, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
                try:
                    exigir(os.fstat(entrada).st_rdev == evento[2], "Evento mudou")
                    return observar(fd, entrada, q.indices[0x1d4b], 342, log, conferir)
                finally:
                    os.close(entrada)

            teste(q, candidato, unidade, conferir, aguardar, log)
            dupla_radio(fd, conferir, unidade, candidato, raiz, log, "depois")
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("--confirmacao", choices=["host-342"], required=True)
    executar(parser.parse_args().d41)
