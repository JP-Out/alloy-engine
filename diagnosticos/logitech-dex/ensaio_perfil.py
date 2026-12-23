"""Gate 6B.2. Ensaio único do setor 2 da unidade D41, nunca na conexão automática."""
import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path
import select
import stat
import subprocess
import time

from backup_perfil import DESCRITOR, PASTA, gravar_local, sha, validar
from detalhes import setor
from simular_perfil import INICIO, FIM, conferir_backup, preparar
from sonda import Consulta, exigir, hid, localizar_cabo

D41 = "af75893fd1258bc9e3795d3384106ad38f9c6bebabeb50ddc6f6d746d0afcd97"
FASES = ("ida", "volta", "final")
FW = ("01424c323803000700ab36f20898f700", "004d504d3703000701c0a0f20898f700")
CONTEXTO = (DESCRITOR, b"\x01"+bytes(15), b"\0\1"+bytes(14),
            bytes.fromhex("00032003200320032002")+bytes(6), b"\3"+bytes(15))


def sincronizar(pasta):
    fd = os.open(pasta, os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def privado(caminho, diretorio=False):
    s = caminho.lstat()
    tipo = stat.S_ISDIR if diretorio else stat.S_ISREG
    exigir(tipo(s.st_mode) and s.st_uid == os.getuid() and not s.st_mode & 0o077,
           "Permissões ou tipo inesperados na evidência local")


def referencia(pasta):
    privado(pasta, True)
    exigir(pasta.resolve().parent == PASTA.resolve(), "Backup fora da área privada")
    for nome in ("setores.bin", "manifesto.json"):
        privado(pasta / nome)
    imagem = conferir_backup(pasta, D41)
    manifesto = json.loads((pasta / "manifesto.json").read_bytes())
    candidato, _ = preparar(imagem)
    return imagem, candidato, manifesto["unidade_sha256"]


@contextmanager
def diario(raiz, fase, instancia, unidade, campo="x", fases=FASES):
    """A existência de uma fase sem conclusão bloqueia inclusive após queda do processo."""
    raiz.mkdir(mode=0o700, exist_ok=True)
    privado(raiz, True)
    sincronizar(raiz.parent)
    pos = fases.index(fase)
    for i, nome in enumerate(fases):
        caminho = raiz / (nome + ".jsonl")
        if i >= pos:
            exigir(not caminho.exists(), "Fase já iniciada. Não repetir")
            continue
        privado(caminho)
        ultimo = json.loads(caminho.read_text().splitlines()[-1])
        exigir(ultimo["evento"] == "confirmada" and ultimo["unidade"] == unidade
               and ultimo["fase"] == nome, "Quarentena ou etapa incompleta")
        if not (campo == "ativo" and nome == "ciclo" and fase == "volta"):
            exigir(ultimo["instancia"] != instancia, "Ciclo físico não demonstrado")
    caminho = raiz / (fase + ".jsonl")
    fd = os.open(caminho, os.O_WRONLY | os.O_EXCL | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w") as arq:
        sincronizar(raiz)

        def log(evento, **dados):
            linha = dict(utc=datetime.now(timezone.utc).isoformat(), evento=evento,
                         fase=fase, unidade=unidade, instancia=instancia, **dados)
            arq.write(json.dumps(linha) + "\n")
            arq.flush()
            os.fsync(arq.fileno())

        try:
            log("inicio", autorizacao=f"DEX {campo} ida e restauracao", campo=campo, referencia=D41)
            yield log
            log("confirmada")
        except BaseException as erro:
            log("quarentena", motivo=type(erro).__name__)
            raise


def contexto(q):
    atual = (q.get(0x8100), q.get(0x8100, 2), q.get(0x8100, 4),
             q.get(0x2202, 5), q.get(0x8061, 2))
    exigir(atual == CONTEXTO, "Contexto ativo divergente")
    return atual


def leitura(q, unidade, esperado, conferir):
    conferir()
    exigir(sha(q.get(3)) == unidade, "Unidade divergente")
    fw = tuple(q.get(3, 1, bytes([i])) for i in (0, 1))
    exigir(tuple(f.hex() for f in fw) == FW, "Firmware divergente")
    controle = contexto(q)
    blocos = []
    for i in range(6):
        conferir()
        exigir(sha(q.get(3)) == unidade, "Identidade mudou")
        bloco = setor(q, i)
        exigir(bloco == esperado[i*255:(i+1)*255], f"Setor {i} divergente")
        blocos.append(bloco)
    imagem = b"".join(blocos)
    validar(imagem)
    contexto(q)
    conferir()
    exigir(sha(q.get(3)) == unidade, "Identidade final divergente")
    return imagem, unidade, fw, controle


def dupla(q, unidade, esperado, conferir, log, etapa, raiz):
    a = leitura(q, unidade, esperado, conferir)
    b = leitura(q, unidade, esperado, conferir)
    pasta = gravar_local(raiz / "leituras", a, b)
    log(etapa, backup=pasta.name, sha256=sha(a[0]))
    print(etapa, "duas leituras integrais iguais", sha(a[0]), flush=True)


IMAGENS_RADIO = {
    "4e9861299c917a9bf153f65b2e1254b12c904fe8d2e7bf884386cbed8459b41a",
    "71225874c205e73c14f8e1a85a5f092e384a1562d76b22db33bbd6e6e196970b",
    "19f5c4da950af80187f883f115e3e6f40d023b5c2b9fd4157ce4bb1866b4f9a2",
    "42e8d9face1b3ac5485fbec8ecffd9f23bff4ea29d12299e8f93c24d14151c72",
    "bda71bed5756239767a759ced0b2a085e1d1b523d25c71f968af844240761648",
}


def pacotes(indice, imagem, *, ativo=False, radio=False, autorizadas=IMAGENS_RADIO):
    if radio:
        exigir(ativo and sha(imagem) in autorizadas,
               "Imagem fora dos ensaios de rádio do perfil 1")
    exigir(indice == 13, "Índice 8100 inesperado")
    validar(imagem)
    dados = imagem[255:510] if ativo else imagem[INICIO:FIM]
    partes = [(6, bytes.fromhex("0001000000ff" if ativo else "0002000000ff"))]
    partes += [(7, dados[i:i+16]) for i in range(0, 255, 16)]
    partes.append((8, b""))
    return [bytes([0x11, 1 if radio else 255, indice, fn * 16 + 11]) + p.ljust(16, b"\0")
            for fn, p in partes]


def troca(fd, pacote):
    exigir(not select.select([fd], [], [], 0)[0], "Resposta prévia pendente")
    exigir(os.write(fd, pacote) == 20, "Transmissão incompleta")
    exigir(select.select([fd], [], [], 5)[0], "Timeout sem confirmação")
    return os.read(fd, 64)


def transmitir(fd, indice, imagem, conferir, log, *, ativo=False, radio=False,
               autorizadas=IMAGENS_RADIO):
    for i, pacote in enumerate(pacotes(indice, imagem, ativo=ativo, radio=radio,
                                       autorizadas=autorizadas), 1):
        log("pendente", numero=i, funcao=pacote[3] >> 4, hash=sha(pacote))
        conferir()
        inicio = time.monotonic()
        r = troca(fd, pacote)
        if len(r) >= 6 and r[1:5] == pacote[1:2] + b"\xff" + pacote[2:4]:
            log("erro_hidpp", numero=i, codigo=r[5])
            raise RuntimeError(f"Relatório {i} recusado, erro HID++ {r[5]:02x}")
        exigir(len(r) == 20 and r[:4] == pacote[:4], f"Resposta {i} divergente")
        conferir()
        log("ack", numero=i, ms=round(1000*(time.monotonic()-inicio), 2))


def livre(no, aberto=False):
    processos = subprocess.run(["pgrep", "-xi", "solaar|piper|ratbagd|perihub|logi-cli|openrgb"],
                               stdout=subprocess.DEVNULL)
    exigir(processos.returncode == 1, "Possível escritor concorrente")
    uso = subprocess.run(["fuser", str(no)], capture_output=True, text=True)
    if aberto:
        exigir(uso.returncode == 0 and uso.stdout.split() == [str(os.getpid())],
               "Exclusividade não confirmada")
    else:
        exigir(uso.returncode == 1 and not uso.stdout and not uso.stderr, "Interface ocupada")


def executar(fase, pasta, campo="x"):
    exigir(os.geteuid() != 0, "Use usuário comum")
    raiz = PASTA / "ensaio-setor2"
    if campo == "x":
        def carregar():
            return referencia(pasta)
    else:
        from mapa_perfil import CAMPOS, referencia_nova
        exigir(campo in CAMPOS, "Campo inválido")
        raiz = PASTA / ("perfil2-" + campo) / "diario"

        def carregar():
            return referencia_nova(pasta, campo)
    original, candidato, unidade = carregar()
    alvo = localizar_cabo()
    no = Path("/dev") / alvo[0].name
    livre(no)
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"

        def conferir():
            exigir(localizar_cabo() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância ou acesso mudou")

        with diario(raiz, fase, instancia, unidade, campo) as log:
            conferir()
            q = Consulta(fd, 255)
            exigir(sha(q.identidade()) == unidade, "Unidade diferente de D41")
            for f in (0x8100, 0x2202, 0x8061, 0x1004):
                q.descobrir(f)
            exigir(q.indices[0x8100] == 13, "Índice 8100 divergente")
            bateria = q.get(0x1004, 1)
            exigir(30 <= bateria[0] <= 100 and bateria[2] in (1, 2, 3),
                   "Carga USB insuficiente ou incerta")
            log("bateria", percentual=bateria[0], estado=bateria[2])
            print("Bateria", bateria[0], "estado", bateria[2], flush=True)
            antes = candidato if fase == "volta" else original
            dupla(q, unidade, antes, conferir, log, "antes", raiz)
            if fase != "final":
                depois = candidato if fase == "ida" else original
                exigir(carregar() == (original, candidato, unidade), "Backup mudou")
                livre(no, aberto=True)
                contexto(q)
                exigir(sha(q.get(3)) == unidade, "Identidade mudou")
                log("transacao", origem=sha(antes), destino=sha(depois))
                transmitir(fd, q.indices[0x8100], depois, conferir, log)
                dupla(q, unidade, depois, conferir, log, "depois", raiz)
            conferir()
    finally:
        os.close(fd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fase", choices=FASES)
    parser.add_argument("backup", type=Path)
    parser.add_argument("--confirmacao", required=True, choices=("ida-2", "volta-2", "final-2"))
    args = parser.parse_args()
    exigir(args.confirmacao == args.fase + "-2", "Confirmação divergente")
    executar(args.fase, args.backup)
