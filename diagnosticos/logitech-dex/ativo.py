"""Ensaio individual do perfil 1. Ida e volta pelo cabo. Ciclo e final somente GET."""
import binascii
import struct

from backup_perfil import validar
from sonda import exigir


def candidato_x(original):
    validar(original)
    exigir(original[255:264].hex() == "060300002003200302", "Perfil 1 inesperado")
    imagem = bytearray(original)
    imagem[259:261] = (805).to_bytes(2, "little")
    imagem[508:510] = binascii.crc_hqx(imagem[255:508], 0xffff).to_bytes(2, "big")
    validar(imagem)
    exigir([i for i in range(1530) if imagem[i] != original[i]] == [259, 508, 509],
           "Delta fora do primeiro X e CRC do perfil 1")
    return bytes(imagem)


def observar_sensor(sensor):
    exigir(len(sensor) == 16 and sensor[0] == 0 and sensor[10:] == bytes(6),
           "Sensor ou extensão divergente")
    x, padrao_x, y, padrao_y, lod = struct.unpack_from(">HHHHB", sensor, 1)
    exigir(x in (800, 805) and padrao_x in (800, 805)
           and (y, padrao_y, lod) == (800, 800, 2), "Sensor fora do ensaio")
    return x, padrao_x


def valores(controle):
    return (*struct.unpack_from(">HHHHB", controle[3], 1), controle[4][0])


def validar_estado(controle, campo, inicial):
    import ensaio_perfil as e
    exigir(controle[:3] == e.CONTEXTO[:3] and len(controle[3]) == 16
           and controle[3][0] == 0 and controle[3][10:] == bytes(6)
           and controle[4][1:] == bytes(15), "Estado fora do formato")
    base = valores(e.CONTEXTO)
    proposto = {
        "ativo": (805, 805, 800, 800, 2, 3),
        "ativo-y": (800, 800, 805, 805, 2, 3),
        "ativo-lod": (800, 800, 800, 800, 1, 3),
        "ativo-taxa": (800, 800, 800, 800, 2, 2),
        "ativo-nivel": base,
        "ativo-indice": (1200, 1200, 1200, 1200, 2, 3),
        "ativo-radio": (805, 805, 800, 800, 2, 3),
    }[campo]
    exigir(all(v in (a, b) for v, a, b in zip(valores(controle), base, proposto)),
           "Mudança fora do campo selecionado")
    if inicial:
        exigir(controle == e.CONTEXTO, "Contexto inicial divergente")


def contexto_ativo(q, inicial=False, campo="ativo"):
    import ensaio_perfil as e
    controle = (q.get(0x8100), q.get(0x8100, 2), q.get(0x8100, 4),
                q.get(0x2202, 5), q.get(0x8061, 2))
    validar_estado(controle, campo, inicial)
    return controle


def dupla_ativa(q, unidade, esperado, conferir, log, etapa, raiz, inicial=False, campo="ativo"):
    import ensaio_perfil as e

    def ler():
        conferir()
        exigir(e.sha(q.get(3)) == unidade, "Unidade divergente")
        fw = tuple(q.get(3, 1, bytes([i])) for i in (0, 1))
        exigir(tuple(x.hex() for x in fw) == e.FW, "Firmware divergente")
        controle = contexto_ativo(q, inicial, campo)
        blocos = []
        for i in range(6):
            conferir()
            exigir(e.sha(q.get(3)) == unidade, "Identidade mudou")
            bloco = e.setor(q, i)
            exigir(bloco == esperado[255*i:255*(i+1)], f"Setor {i} divergente")
            blocos.append(bloco)
        exigir(contexto_ativo(q, inicial, campo) == controle and e.sha(q.get(3)) == unidade,
               "Contexto mudou")
        conferir()
        return b"".join(blocos), unidade, fw, controle

    a = ler()
    b = ler()
    pasta = e.gravar_local(raiz / "leituras", a, b)
    sensor = valores(a[3])
    log(etapa, backup=pasta.name, sha256=e.sha(a[0]), estado=sensor)
    print(etapa, e.sha(a[0]), "dupla X/padrão Y/padrão LOD taxa", sensor, flush=True)
    return a[3]


def executar(d41, fase, campo="ativo"):
    import fcntl
    import os
    from pathlib import Path
    import ensaio_perfil as e
    from mapa_perfil import referencia_nova, pasta_campo

    exigir(os.geteuid() != 0, "Use usuário comum")
    if campo == "ativo-radio":
        exigir(fase in ("volta", "final"), "Somente restauração cabeada após o rádio")
    original, candidato, unidade = referencia_nova(d41, campo)
    raiz = pasta_campo(campo) / "diario"
    alvo = e.localizar_cabo()
    no = Path("/dev") / alvo[0].name
    e.livre(no)
    fd = e.hid.open_hid(alvo[0])
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        instancia = f"{alvo[1]}:{alvo[2]}:{os.fstat(fd).st_ino}"

        def conferir():
            exigir(e.localizar_cabo() == alvo and os.path.samestat(os.fstat(fd), no.stat()),
                   "Instância ou acesso mudou")

        etapas = ("ida", "ciclo", "volta", "final") if campo == "ativo" else e.FASES
        exigir(fase in etapas, "Fase inválida")
        with e.diario(raiz, fase, instancia, unidade, campo, fases=etapas) as log:
            conferir()
            e.livre(no, aberto=True)
            q = e.Consulta(fd, 255)
            exigir(e.sha(q.identidade()) == unidade, "Unidade divergente")
            for f in (0x8100, 0x2202, 0x8061, 0x1004):
                q.descobrir(f)
            exigir(q.indices[0x8100] == 13, "Índice divergente")
            bateria = q.get(0x1004, 1)
            exigir(30 <= bateria[0] <= 100 and bateria[2] in (1, 2, 3), "Carga insuficiente")
            log("bateria", percentual=bateria[0], estado=bateria[2])
            print("Bateria", bateria[0], flush=True)
            inicial = fase in ("ida", "final")
            antes = original if inicial else candidato
            controle = dupla_ativa(q, unidade, antes, conferir, log, "antes", raiz, inicial, campo)
            if fase in ("ida", "volta"):
                depois = candidato if inicial else original
                exigir(referencia_nova(d41, campo) == (original, candidato, unidade),
                       "Backup mudou")
                e.livre(no, aberto=True)
                exigir(contexto_ativo(q, campo=campo) == controle and e.sha(q.get(3)) == unidade,
                       "Contexto mudou")
                log("transacao", origem=e.sha(antes), destino=e.sha(depois))
                e.transmitir(fd, 13, depois, conferir, log, ativo=True)
                dupla_ativa(q, unidade, depois, conferir, log, "depois", raiz, campo=campo)
            conferir()
    finally:
        os.close(fd)


if __name__ == "__main__":
    import argparse
    from pathlib import Path
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("fase", choices=("ida", "ciclo", "volta", "final"))
    parser.add_argument("--campo", choices=("ativo", "ativo-y", "ativo-lod", "ativo-taxa",
                                            "ativo-nivel", "ativo-indice", "ativo-radio"), default="ativo")
    parser.add_argument("--confirmacao", required=True)
    args = parser.parse_args()
    prefixo = "perfil1-x" if args.campo == "ativo" else args.campo
    exigir(args.confirmacao == prefixo + "-" + args.fase, "Confirmação divergente")
    executar(args.d41, args.fase, args.campo)
