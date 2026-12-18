"""Monitor manual de inatividade do DEX. GET apenas antes e após a janela."""
import argparse
from contextlib import ExitStack
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import time

from movimento import EVENTO
from receptor import localizar_receptor, vinculo
from sonda import Consulta, exigir, hid

PASTA = Path.home() / ".local/state/alloy-engine/diagnosticos/dex"


def registrar(arq, inicio, evento, **campos):
    linha = dict(utc=datetime.now(timezone.utc).isoformat(timespec="seconds"),
                 segundos=round(time.monotonic() - inicio, 3), evento=evento, **campos)
    texto = json.dumps(linha, ensure_ascii=False)
    print(texto, file=arq, flush=True)
    print(texto, flush=True)


def avisar(log, texto):
    print(texto, flush=True)
    try:
        subprocess.run(["notify-send", "-a", "Alloy Engine · bancada", "-t", "15000",
                        "DEX · suspensão", texto], check=True, timeout=3)
    except (OSError, subprocess.SubprocessError):
        log("aviso_apenas_terminal")


def identificar_evento(alvo):
    usb = next(i for i in alvo[1].parents if (i / "idVendor").exists())
    iface, = [i for i in usb.glob("*:*") if hid.attr(i, "bInterfaceNumber") == "00"]
    evento, = [e for e in Path("/sys/class/input").glob("event*") if iface in e.resolve().parents]
    exigir(int(hid.attr(evento / "device", "capabilities/rel"), 16) & 3 == 3, "Sem X/Y")
    return evento, evento.resolve(), os.makedev(*map(int, hid.attr(evento, "dev").split(":")))


def sinal(r, indice):
    if r[:3] == b"\x10\x01\x40":
        raise RuntimeError("Vínculo alterado")
    if r[:3] == b"\x10\x01\x41":
        exigir(len(r) == 7 and r[3] not in (0, 2) and r[5:] == b"\xb8\x40",
               "Notificação de vínculo divergente")
        return "enlace_ausente" if r[4] & 0x40 else "enlace_presente"
    if (len(r), r[0]) in ((7, 16), (20, 17)) and r[1:4] == bytes([1, indice, 0]):
        return "pedido_reconfiguracao" if r[5] == 1 else "evento_1d4b"
    return None


def atividade(bloco):
    exigir(bloco and len(bloco) % EVENTO.size == 0, "Entrada interrompida")
    ativo = False
    for _, _, tipo, codigo, _ in EVENTO.iter_unpack(bloco):
        exigir((tipo, codigo) != (0, 3), "Fila evdev perdeu eventos")
        ativo |= tipo in (1, 2)
    return ativo


def retrato(fd):
    vinculo(fd)
    q = Consulta(fd, 1)
    identidade = q.identidade()
    for f in (0x1d4b, 0x8100, 0x2202, 0x8061, 0x1004):
        q.descobrir(f)
    modo = q.get(0x8100, 2)[0]
    exigir(modo in (1, 2), "Modo divergente")
    slot = int.from_bytes(q.get(0x8100, 4)[:2], "big") if modo == 1 else None
    d = q.get(0x2202, 5)
    taxa = q.get(0x8061, 2, b"\x01")[0]
    exigir(d[0] == 0 and taxa <= 6, "Leitura divergente")
    dados = dict(modo=modo, slot=slot, x=int.from_bytes(d[1:3], "big"),
                 y=int.from_bytes(d[5:7], "big"), lod=d[9], hz=125 << taxa,
                 bateria=q.get(0x1004, 1)[0])
    exigir(q.get(3) == identidade, "Identidade mudou")
    return identidade, q.indices[0x1d4b], dados


def observar(fd, entrada, indice, espera, log, conferir):
    inicio = ultimo = revisao = time.monotonic()
    suspenso = time.clock_gettime(time.CLOCK_BOOTTIME) - inicio
    aviso = None
    queda = False
    reinicios = 0
    while True:
        prontos = select.select([fd, entrada], [], [], 1)[0]
        agora = time.monotonic()
        exigir(time.clock_gettime(time.CLOCK_BOOTTIME) - agora - suspenso < 2,
               "Suspensão do computador invalidou a amostra")
        if agora - revisao >= 2:
            conferir()
            revisao = agora
        if fd in prontos:
            r = os.read(fd, 64)
            exigir(r, "Receptor removido")
            evento = sinal(r, indice)
            if evento:
                log(evento, inativo_s=round(agora - ultimo, 2))
            if evento == "enlace_ausente" and not queda:
                queda = True
                aviso = agora
                avisar(log, "O receptor indicou perda do enlace. Movimente o DEX para verificar o retorno.")
        if entrada in prontos and atividade(os.read(entrada, EVENTO.size * 256)):
            if aviso is not None:
                log("atividade_apos_aviso", inativo_s=round(agora - ultimo, 2),
                    perda_sinalizada=queda, reinicios=reinicios)
                return True
            if agora - ultimo >= 2:
                reinicios += 1
            ultimo = agora
        if aviso is None and agora - ultimo >= espera:
            aviso = agora
            log("prazo_sem_confirmacao", inativo_s=round(agora - ultimo, 2), reinicios=reinicios)
            avisar(log, "Sem confirmação de suspensão. Movimente o DEX para concluir a comparação.")
        if aviso is not None and agora - aviso >= 180:
            log("sem_retorno")
            return False
        if aviso is None and agora - inicio >= espera + 900:
            log("inatividade_insuficiente", reinicios=reinicios)
            return False


def monitorar(espera, log):
    alvo = localizar_receptor()
    evento = identificar_evento(alvo)
    node = Path("/dev/input") / evento[0].name
    exigir(subprocess.run(["fuser", "/dev/" + alvo[0].name]).returncode == 1, "HID++ ocupado")
    with ExitStack() as pilha:
        fd = hid.open_hid(alvo[0])
        pilha.callback(os.close, fd)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        entrada = os.open(node, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
        pilha.callback(os.close, entrada)

        def conferir():
            exigir(localizar_receptor() == alvo and identificar_evento(alvo) == evento,
                   "Reenumeração")
            exigir(os.fstat(entrada).st_rdev == evento[2] and os.access(node, os.R_OK),
                   "Nó de atividade indisponível")

        conferir()
        identidade, indice, antes = retrato(fd)
        log("inicio", espera_s=espera, **antes)
        avisar(log, "Monitor ativo. Deixe o DEX parado até o próximo aviso.")
        if not observar(fd, entrada, indice, espera, log, conferir):
            avisar(log, "Ensaio inconclusivo. Monitor encerrado.")
            return
        conferir()
        outra, novo_indice, depois = retrato(fd)
        exigir((outra, novo_indice) == (identidade, indice), "DEX divergente")
        log("retorno_confirmado", **depois)
        avisar(log, "DEX respondeu. Comparação salva. Monitor encerrado.")


def interpretar(linhas):
    tipos = [r["evento"] for r in linhas]
    if not tipos or tipos[-1] == "interrompido":
        return "Registro incompleto ou interrompido."
    if "retorno_confirmado" not in tipos:
        if "sem_retorno" in tipos or "inatividade_insuficiente" in tipos:
            return "Inconclusivo. Sem comparação após atividade."
        return "Aguardando conclusão do ensaio."
    antes = next(r for r in linhas if r["evento"] == "inicio")
    depois = next(r for r in linhas if r["evento"] == "retorno_confirmado")
    mudancas = [f"{k} {antes[k]} → {depois[k]}" for k in
                ("modo", "slot", "x", "y", "lod", "hz", "bateria") if antes[k] != depois[k]]
    if "enlace_ausente" in tipos:
        resultado = "Perda do enlace sinalizada e retorno confirmado por GET. Causa indeterminada."
    else:
        resultado = "Sem indicação de perda do enlace. Suspensão não confirmada."
    return resultado + " " + (", ".join(mudancas) if mudancas else "Leituras iguais.")


def resumo():
    ultimo = max(PASTA.glob("suspensao-*.jsonl"), default=None)
    exigir(ultimo, "Nenhum ensaio registrado")
    print(ultimo)
    with ultimo.open() as arq:
        linhas = [json.loads(linha) for linha in arq]
    for linha in linhas:
        print(linha)
    print(interpretar(linhas))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("acao", choices=["monitorar", "resumo"])
    parser.add_argument("--espera", type=int, default=330)
    args = parser.parse_args()
    if args.acao == "resumo":
        resumo()
        return
    exigir(os.geteuid() != 0 and 60 <= args.espera <= 3600, "Use usuário comum e 60–3600 s")
    PASTA.mkdir(mode=0o700, parents=True, exist_ok=True)
    exigir(not PASTA.is_symlink() and PASTA.stat().st_uid == os.getuid()
           and not PASTA.stat().st_mode & 0o077, "Diretório local não privado")
    caminho = PASTA / f"suspensao-{time.time_ns()}.jsonl"
    inicio = time.monotonic()
    with os.fdopen(os.open(caminho, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as arq:
        def log(evento, **campos):
            registrar(arq, inicio, evento, **campos)

        print(caminho, flush=True)
        try:
            monitorar(args.espera, log)
        except (OSError, RuntimeError, ValueError, KeyboardInterrupt) as erro:
            log("interrompido", motivo=type(erro).__name__)
            avisar(log, "Monitor interrompido. Consulte o terminal.")
            sys.exit(str(erro) or "Cancelado")


if __name__ == "__main__":
    main()
