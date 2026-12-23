"""Leituras adicionais para o DEX formato 7. Não exibe nomes de perfis."""
import binascii
import struct

from sonda import exigir


def lista(q, eixo):
    dados = bytearray()
    valores = []
    passo = None
    for pagina in range(16):
        chave = bytes([0, eixo, pagina])
        r = q.get(0x2202, 2, chave)
        exigir(r[:3] == chave, "Página DPI divergente")
        dados.extend(r[3:])
        while len(dados) >= 2:
            n = int.from_bytes(dados[:2], "big")
            del dados[:2]
            if passo:
                exigir(n > valores[-1] and (n - valores[-1]) % passo == 0, "Faixa inconsistente")
                valores.extend(range(valores[-1] + passo, n + 1, passo))
                passo = None
            elif n == 0:
                exigir(valores, "Lista vazia")
                return valores
            elif n >= 0xe000:
                passo = n & 0x1fff
                exigir(valores and passo, "Passo inválido")
            else:
                exigir(not valores or n > valores[-1], "DPI fora de ordem")
                valores.append(n)
    raise RuntimeError("Lista sem fim")


def setor_bruto(q, numero):
    """Os 255 bytes como estão, mesmo com o CRC inválido."""
    exigir(0 <= numero <= 5, "Setor fora do ensaio")
    def bloco(offset):
        return q.get(0x8100, 5, struct.pack(">HH", numero, offset))
    dados = b"".join(bloco(i) for i in range(0, 240, 16))
    fim = bloco(239)
    exigir(dados[-1] == fim[0], "Sobreposição divergente")
    return dados + fim[1:]


def setor(q, numero):
    dados = setor_bruto(q, numero)
    exigir(binascii.crc_hqx(dados[:-2], 0xffff) == int.from_bytes(dados[-2:], "big"),
           f"CRC divergente no setor {numero}")
    return dados


def detalhes(q):
    for eixo in (0, 1):
        valores = lista(q, eixo)
        segmentos = []
        for a, b in zip(valores, valores[1:]):
            if not segmentos or segmentos[-1][2] != b-a:
                segmentos.append([a, b, b-a])
            segmentos[-1][1] = b
        print("DPI", eixo, len(valores), segmentos)
    for via in (0, 1):
        print("máscara", via, q.get(0x8061, 0, bytes([via])).hex())
    exigir(q.get(0x8100)[:9].hex() == "0107010501051000ff", "Layout divergente")
    tabela = setor(q, 0)
    for i in range(5):
        numero, ativo = struct.unpack_from(">HB", tabela, 4*i)
        print("entrada", i+1, numero, ativo)
        exigir(numero == i+1 and ativo in (0, 1), "Diretório divergente")
        p = setor(q, numero)
        if numero == 1:
            print("temporizadores brutos", struct.unpack_from("<HH", p, 44))
        print("perfil", numero, list(p[:4]), list(struct.iter_unpack("<HHB", p[4:29])),
              "botões", p[48:68].hex(" ", 4), p[112:132].hex(" ", 4))
