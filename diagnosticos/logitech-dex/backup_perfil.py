"""Gate 6B.1 do DEX. Backup somente GET, sem rota de escrita física."""
import binascii
import fcntl
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from detalhes import setor
from receptor import localizar_receptor, registro, vinculo
from sonda import Consulta, exigir, hid

PASTA = Path.home() / ".local/state/alloy-engine/diagnosticos/dex/perfis"
TAMANHO = 255
DESCRITOR = bytes.fromhex("0107010501051000ff0a040000000000")
PERMITIDAS = {0: (0,), 3: (0, 1), 0x8100: (0, 2, 4, 5), 0x2202: (5,), 0x8061: (2,)}


def sha(dados):
    return hashlib.sha256(dados).hexdigest()


class SomenteGet(Consulta):
    def __init__(self, fd, conferir):
        super().__init__(fd, 1)
        self.conferir = conferir

    def get(self, recurso, fn=0, dados=b""):
        exigir(fn in PERMITIDAS.get(recurso, ()), "Fora do gate GET")
        self.conferir()
        resposta = super().get(recurso, fn, dados)
        self.conferir()
        return resposta


def validar(imagem):
    exigir(len(imagem) == 6 * TAMANHO, "Tamanho divergente")
    for i in range(6):
        bloco = imagem[i*TAMANHO:(i+1)*TAMANHO]
        exigir(binascii.crc_hqx(bloco[:-2], 0xffff) == int.from_bytes(bloco[-2:], "big"),
               f"CRC inválido no setor {i}")
    for i in range(5):
        exigir(imagem[4*i:4*i+3] == bytes([0, i+1, int(i == 0)]), "Diretório mudou")
    exigir(imagem[20:22] == b"\xff\xff", "Diretório sem terminador esperado")


def contexto(q):
    descritor = q.get(0x8100)
    exigir(descritor == DESCRITOR, "Layout divergente")
    modo = q.get(0x8100, 2)
    ativo = q.get(0x8100, 4)
    exigir(modo[0] == 1 and ativo[:2] == b"\0\1", "Modo ou slot divergente")
    return descritor, modo, ativo, q.get(0x2202, 5), q.get(0x8061, 2, b"\x01")


def leitura(fd, conferir):
    conferir()
    vinculo(fd)
    for sub, valor in [(1, "0702"), (2, "0011"), (4, "0211")]:
        conferir()
        exigir(registro(fd, 0x81, 0xf1, sub)[1:].hex() == valor, "Firmware do receptor")
    q = SomenteGet(fd, conferir)
    unidade = q.identidade()
    fw = tuple(q.get(3, 1, bytes([i])) for i in (0, 1))
    exigir([f[:8].hex() for f in fw] == ["01424c3238030007", "004d504d37030007"],
           "Firmware do DEX mudou")
    for f in (0x8100, 0x2202, 0x8061):
        q.descobrir(f)
    antes = contexto(q)
    blocos = []
    for i in range(6):
        exigir(q.get(3) == unidade, "Unidade mudou")
        blocos.append(setor(q, i))
    imagem = b"".join(blocos)
    validar(imagem)
    exigir(antes == contexto(q) and q.get(3) == unidade, "Estado mudou durante o backup")
    vinculo(fd)
    conferir()
    return imagem, sha(unidade), fw, antes


def gravar_local(pasta, primeira, segunda):
    exigir(primeira == segunda, "Leituras diferentes. Backup recusado")
    imagem, unidade, fw, contexto_lido = primeira
    validar(imagem)
    pasta.mkdir(mode=0o700, parents=True, exist_ok=True)
    s = pasta.lstat()
    exigir(stat.S_ISDIR(s.st_mode) and s.st_uid == os.getuid() and not s.st_mode & 0o077,
           "Diretório privado inválido")
    destino = Path(tempfile.mkdtemp(prefix="dex-6b1-", dir=pasta))
    dados = {
        "versao": 1, "leituras": 2, "sha256": sha(imagem), "unidade_sha256": unidade,
        "entidades": [f.hex() for f in fw], "contexto": [c.hex() for c in contexto_lido],
        "setores": [sha(imagem[i:i+TAMANHO]) for i in range(0, len(imagem), TAMANHO)],
    }
    for nome, conteudo in [("setores.bin", imagem),
                           ("manifesto.json", json.dumps(dados, indent=2).encode())]:
        caminho = destino / nome
        with os.fdopen(os.open(caminho, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as arq:
            arq.write(conteudo)
            arq.flush()
            os.fsync(arq.fileno())
        exigir(caminho.read_bytes() == conteudo, "Falha na releitura local")
    for diretorio in (destino, pasta, pasta.parent):
        fd = os.open(diretorio, os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
    return destino


def executar():
    exigir(os.geteuid() != 0, "Use usuário comum")
    alvo = localizar_receptor()
    node = Path("/dev") / alvo[0].name
    exigir(subprocess.run(["fuser", str(node)]).returncode == 1, "HID++ ocupado")
    fd = hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

        def conferir():
            exigir(localizar_receptor() == alvo and os.path.samestat(os.fstat(fd), node.stat()),
                   "Instância mudou")

        a = leitura(fd, conferir)
        b = leitura(fd, conferir)
        conferir()
    finally:
        os.close(fd)
    destino = gravar_local(PASTA, a, b)
    print(destino)
    print("SHA-256 setores 0–5", sha(a[0]))
    print("SHA-256 perfis 1–5", sha(a[0][TAMANHO:]))
    print("Setor 2, X inicial", int.from_bytes(a[0][514:516], "little"))
    print("Setor 2 habilitado", bool(a[0][6]))


if __name__ == "__main__":
    executar()
