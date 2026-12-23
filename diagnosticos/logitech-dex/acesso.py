"""ACL temporária exclusivamente para o monitor do receptor confirmado."""
from contextlib import contextmanager
import os
from pathlib import Path
import stat
import subprocess

from receptor import localizar_receptor
from sonda import exigir, hid


def identificar_evento(alvo):
    usb = next(i for i in alvo[1].parents if (i / "idVendor").exists())
    iface, = [i for i in usb.glob("*:*") if hid.attr(i, "bInterfaceNumber") == "00"]
    evento, = [e for e in Path("/sys/class/input").glob("event*") if iface in e.resolve().parents]
    exigir(int(hid.attr(evento / "device", "capabilities/rel"), 16) & 3 == 3, "Sem X/Y")
    return evento, evento.resolve(), os.makedev(*map(int, hid.attr(evento, "dev").split(":")))


def identidade(no):
    s = no.lstat()
    exigir(stat.S_ISCHR(s.st_mode) and s.st_uid == 0, "Nó inesperado")
    return s.st_dev, s.st_ino, s.st_rdev


def acl(no):
    texto = subprocess.check_output(["/usr/bin/getfacl", "-cpn", str(no)], text=True)
    return frozenset(linha.strip() for linha in texto.splitlines() if linha.strip())


def alterar(args):
    comando = ["/usr/bin/lxsudo", "/usr/bin/setfacl", *args]
    print(" ".join(comando), flush=True)
    resultado = subprocess.run(comando, stdin=subprocess.DEVNULL,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    exigir(resultado.returncode == 0, "Ajuste de ACL cancelado ou recusado")


def preparar(alvo, evento=None):
    raw = alvo[0]
    dev = os.makedev(*map(int, hid.attr(raw, "dev").split(":")))
    nos = [(Path("/dev") / raw.name, dev, os.R_OK | os.W_OK, "rw-")]
    if evento:
        nos.append((Path("/dev/input") / evento[0].name, evento[2], os.R_OK, "r--"))
    mudancas = []
    for no, esperado, acesso, perm in nos:
        chave = identidade(no)
        exigir(chave[2] == esperado, "Dispositivo mudou")
        if os.access(no, acesso):
            continue
        anterior = acl(no)
        grupo, = [a[7:] for a in anterior if a.startswith("group::")]
        exigir(anterior == {"user::rw-", "group::" + grupo, "other::---"}
               and grupo in ("---", "r--", "rw-"), "ACL preexistente, preservada")
        entrada = f"user:{os.getuid()}:{perm}"
        mascara = "rw-" if "w" in grupo + perm else "r--"
        mudancas.append((no, chave, anterior, entrada, anterior | {entrada, "mask::" + mascara}))
    return mudancas


def limpar(mudancas, log):
    remover = []
    divergente = False
    for no, chave, anterior, _, aplicada in mudancas:
        try:
            if identidade(no) != chave:
                divergente = True
                continue
            atual = acl(no)
        except FileNotFoundError:
            log("no_removido")
            continue
        if atual == aplicada:
            remover.append((no, chave, anterior))
        elif atual != anterior:
            divergente = True
    if remover:
        log("removendo_acl")
        alterar(["-x", f"u:{os.getuid()},m", *[str(no) for no, _, _ in remover]])
        for no, chave, anterior in remover:
            exigir(identidade(no) == chave and acl(no) == anterior, "Verifique ACL residual")
        log("acl_restaurada", quantidade=len(remover))
    exigir(not divergente, "Nó ou ACL mudou externamente. Confira as permissões.")


@contextmanager
def acesso_hid(alvo, log):
    """ACL temporária só para a interface HID++ já localizada, no cabo ou no receptor."""
    exigir(os.geteuid() != 0, "Execute como usuário comum")
    mudancas = preparar(alvo)
    try:
        for no, chave, _, entrada, aplicada in mudancas:
            alterar(["-m", entrada, str(no)])
            log("acl_temporaria", quantidade=1)
            exigir(identidade(no) == chave and acl(no) == aplicada, "ACL divergente")
        yield
    finally:
        limpar(mudancas, log)


@contextmanager
def acesso_temporario(log):
    exigir(os.geteuid() != 0, "Execute como usuário comum")
    alvo = localizar_receptor(requer_acesso=False)
    evento = identificar_evento(alvo)
    mudancas = preparar(alvo, evento)
    args = []
    for no, _, _, entrada, _ in mudancas:
        args.extend(["-m", entrada, str(no)])
    try:
        if args:
            exigir(localizar_receptor(requer_acesso=False) == alvo
                   and identificar_evento(alvo) == evento, "USB mudou")
            alterar(args)
            log("acl_temporaria", quantidade=len(mudancas))
        exigir(localizar_receptor() == alvo and identificar_evento(alvo) == evento, "USB mudou")
        for no, chave, _, _, aplicada in mudancas:
            exigir(identidade(no) == chave and acl(no) == aplicada, "ACL divergente")
        yield alvo
    finally:
        limpar(mudancas, log)
