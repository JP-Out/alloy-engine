#!/usr/bin/env python3
"""Geometrias do protótipo da REF-025 (referência, sem uso pelo aplicativo).

Escreve na saída padrão, em JSON, os 15 pares de layout e formato na mesma
estrutura do contrato KeyboardGeometry (crates/alloy-core/src/keyboard.rs).
`--conferir` valida os pares e os compara com o contrato gerado do Rust.
"""

import json
import sys
from pathlib import Path

CONTRATO = Path(__file__).resolve().parents[2] / "src/lib/contracts.ts"
PASSO, VAO, QUARTO = 36, 4, 9
LAYOUTS = ("abnt2", "ansi", "iso")
FORMATOS = ("full_size", "tkl", "75", "65", "60")
SETAS = {
    "up": ("arrow_up", "Seta para cima", "↑"),
    "left": ("arrow_left", "Seta para a esquerda", "←"),
    "down": ("arrow_down", "Seta para baixo", "↓"),
    "right": ("arrow_right", "Seta para a direita", "→"),
}
NAV = {
    "print": ("print_screen", "Print Screen", "Prt", "Sc"),
    "scroll": ("scroll_lock", "Scroll Lock", "Scr", "Lk"),
    "pause": ("pause", "Pause", "Pause"),
    "insert": ("insert", "Insert", "Ins"),
    "home": ("home", "Home", "Home"),
    "pgup": ("page_up", "Page Up", "Pg", "Up"),
    "delete": ("delete", "Delete", "Del"),
    "end": ("end", "End", "End"),
    "pgdn": ("page_down", "Page Down", "Pg", "Dn"),
}
ESC = ("escape", "Esc", "Esc")
FN = ("fn", "Fn", "Fn")
VIRGULA = ("comma", "Vírgula", ",", "<")
PONTO = ("period", "Ponto", ".", ">")
PONTO_VIRGULA = ("semicolon", "Ponto e vírgula", ";", ":")
BARRA = ("slash", "Barra e interrogação", "/", "?")
INVERTIDA = ("backslash", "Barra invertida", "\\", "|")
ABRE = ("bracket_open", "Abre colchete", "[", "{")
FECHA = ("bracket_close", "Fecha colchete", "]", "}")

# Legendas por layout. ISO usa as do Reino Unido.
PRIMEIRA = {
    "abnt2": ("quote", "Aspas", "'", '"'),
    "ansi": ("grave", "Acento grave", "`", "~"),
    "iso": ("grave", "Acento grave", "`", "¬"),
}
SIMBOLOS = {"abnt2": "!@#$%¨&*()", "ansi": "!@#$%^&*()", "iso": '!"£$%^&*()'}
APOS_P = {
    "abnt2": [("acute", "Acento agudo", "´", "`"), ABRE],
    "ansi": [ABRE, FECHA],
    "iso": [ABRE, FECHA],
}
APOS_L = {
    "abnt2": [("c_cedilla", "Ç", "Ç"), ("tilde", "Til", "~", "^"), FECHA],
    "ansi": [PONTO_VIRGULA, ("apostrophe", "Apóstrofo", "'", '"')],
    "iso": [
        PONTO_VIRGULA,
        ("apostrophe", "Apóstrofo", "'", "@"),
        ("hash", "Cerquilha", "#", "~"),
    ],
}


def letra(c):
    return (f"letra_{c.lower()}", c, c)


def geometria(layout, formato):
    teclas = []
    funcao = formato in ("full_size", "tkl", "75")
    bloco_nav = formato in ("full_size", "tkl")
    # Só Full Size e TKL afastam a linha de função (8 px).
    afastamento = 8 if bloco_nav else 0

    def y(linha):  # linha 0 = função; 1 a 5 = bloco principal
        if funcao:
            return linha * PASSO + (afastamento if linha else 0)
        return (linha - 1) * PASSO

    def ret(linha, quarto, largura, altura=1):
        return {
            "x": quarto * QUARTO,
            "y": y(linha),
            "w": largura * QUARTO - VAO,
            "h": altura * PASSO - VAO,
        }

    def tecla(dados, bloco, linha, quarto, largura=4, altura=1, rects=None):
        id_, nome, legenda, *segunda = dados
        teclas.append(
            {
                "id": f"key.{id_}",
                "name": nome,
                "legend": legenda,
                "legendSecondary": segunda[0] if segunda else None,
                "block": bloco,
                "rects": rects or [ret(linha, quarto, largura, altura)],
            }
        )

    def fila(itens, linha, quarto, largura=4, bloco="main"):
        for i, item in enumerate(itens):
            tecla(item, bloco, linha, quarto + i * largura, largura)

    if funcao:
        tecla(ESC, "main", 0, 0)
        for i in range(12):
            q = 8 + (i // 4) * 18 + (i % 4) * 4 if bloco_nav else 4 + i * 4
            tecla((f"f{i + 1}", f"F{i + 1}", f"F{i + 1}"), "main", 0, q)

    numeros = [
        (f"numero_{n}", n, n, s) for n, s in zip("1234567890", SIMBOLOS[layout])
    ] + [("menos", "Hífen", "-", "_"), ("igual", "Igual", "=", "+")]
    tecla(PRIMEIRA[layout] if funcao else ESC, "main", 1, 0)
    fila(numeros, 1, 4)
    tecla(("backspace", "Backspace", "⌫"), "main", 1, 52, 8)

    tecla(("tab", "Tab", "Tab"), "main", 2, 0, 6)
    fila([letra(c) for c in "QWERTYUIOP"] + APOS_P[layout], 2, 6)
    enter = ("enter", "Enter", "Enter")
    if layout == "ansi":
        tecla(INVERTIDA, "main", 2, 54, 6)
    else:
        baixo = ret(3, 55, 5)
        emenda = {**baixo, "y": y(2) + PASSO - VAO, "h": VAO}
        tecla(enter, "main", 2, 54, rects=[ret(2, 54, 6), emenda, baixo])

    tecla(("caps_lock", "Caps Lock", "Caps", "Lock"), "main", 3, 0, 7)
    fila([letra(c) for c in "ASDFGHJKL"] + APOS_L[layout], 3, 7)
    if layout == "ansi":
        tecla(enter, "main", 3, 51, 9)

    # Formatos com seta para cima na linha do Shift: 14u antes da seta.
    setas_embutidas = formato in ("75", "65")
    tecla(("shift_left", "Shift esquerdo", "Shift"), "main", 4, 0,
          9 if layout == "ansi" else 5)
    if layout != "ansi":
        tecla(INVERTIDA, "main", 4, 5)
    fila([letra(c) for c in "ZXCVBNM"], 4, 9)
    if layout == "abnt2":
        fim = [VIRGULA, PONTO, PONTO_VIRGULA]
        if not setas_embutidas:  # sem espaço para a tecla extra nos dois
            fim.append(("slash_abnt2", *BARRA[1:]))
    else:
        fim = [VIRGULA, PONTO, BARRA]
    fila(fim, 4, 37)
    q = 37 + 4 * len(fim)
    tecla(("shift_right", "Shift direito", "Shift"), "main", 4, q,
          (56 if setas_embutidas else 60) - q)

    fila([("control_left", "Ctrl esquerdo", "Ctrl"),
          ("super_left", "Super esquerdo", "Super"),
          ("alt_left", "Alt esquerdo", "Alt")], 5, 0, 5)
    tecla(("space", "Barra de espaço", ""), "main", 5, 15, 25)
    alt = ("alt_right", "Alt direito", "Alt") if layout == "ansi" else (
        "alt_gr", "AltGr", "AltGr")
    menu, ctrl = ("menu", "Menu", "Menu"), ("control_right", "Ctrl direito", "Ctrl")
    if formato == "75":
        fila([alt, FN, ctrl], 5, 40)
    elif formato == "65":
        fila([alt, FN], 5, 40, 5)
    elif formato == "60":
        fila([alt, FN, menu, ctrl], 5, 40, 5)
    else:
        fila([alt, ("super_right", "Super direito", "Super"), menu, ctrl], 5, 40, 5)

    def nav(nomes, linha, quarto):
        fila([NAV[n] for n in nomes], linha, quarto, bloco="navigation")

    base = 62 if bloco_nav else 52
    if bloco_nav:
        nav(("print", "scroll", "pause"), 0, 62)
        nav(("insert", "home", "pgup"), 1, 62)
        nav(("delete", "end", "pgdn"), 2, 62)
    elif formato == "75":
        nav(("print", "pause", "delete"), 0, 52)
        for linha, nome in enumerate(("home", "pgup", "pgdn", "end"), 1):
            nav((nome,), linha, 60)
    elif formato == "65":
        for linha, nome in enumerate(("delete", "pgup", "pgdn", "end"), 1):
            nav((nome,), linha, 60)
    if formato != "60":
        tecla(SETAS["up"], "navigation", 4, base + 4)
        fila([SETAS[s] for s in ("left", "down", "right")], 5, base,
             bloco="navigation")

    if formato == "full_size":
        def num(id_, nome, legenda, linha, quarto, largura=4, altura=1, segunda=None):
            dados = (f"num_{id_}", nome, legenda) + ((segunda,) if segunda else ())
            tecla(dados, "numpad", linha, quarto, largura, altura)

        num("lock", "Num Lock", "Num", 1, 76, segunda="Lk")
        num("divide", "Dividir (numérico)", "/", 1, 80)
        num("multiply", "Multiplicar (numérico)", "*", 1, 84)
        num("minus", "Subtrair (numérico)", "-", 1, 88)
        num("plus", "Somar (numérico)", "+", 2, 88, altura=2)
        num("enter", "Enter (numérico)", "Enter", 4, 88, altura=2)
        for linha, digitos in ((2, "789"), (3, "456"), (4, "123")):
            for i, d in enumerate(digitos):
                num(d, f"{d} (numérico)", d, linha, 76 + 4 * i)
        zero = 4 if layout == "abnt2" else 8
        num("0", "0 (numérico)", "0", 5, 76, zero)
        if layout == "abnt2":
            num("period", "Ponto (numérico)", ".", 5, 80)
            num("comma", "Vírgula (numérico)", ",", 5, 84)
        else:
            num("period", "Ponto (numérico)", ".", 5, 84)

    rects = [r for t in teclas for r in t["rects"]]
    return {
        "id": f"{layout}-{formato.replace('_', '-')}",
        "revision": 1,
        "layout": layout,
        "format": formato if formato.isalpha() or "_" in formato else f"percent{formato}",
        "width": max(r["x"] + r["w"] for r in rects),
        "height": max(r["y"] + r["h"] for r in rects),
        "paddingX": 20,
        "paddingY": 19,
        "keys": teclas,
    }


# Teclas por par, para comparar com os layouts padrão do QMK (README).
TOTAIS = {
    "abnt2": (107, 89, 85, 68, 63),
    "ansi": (104, 87, 84, 67, 61),
    "iso": (105, 88, 85, 68, 62),
}
LARGURAS = (824, 662, 572, 572, 536)
ALTURAS = (220, 220, 212, 176, 176)


def conferir(todas):
    for g in todas:
        layout, formato = g["layout"], g["format"].removeprefix("percent")
        i = FORMATOS.index(formato)
        ids = [t["id"] for t in g["keys"]]
        assert len(ids) == len(set(ids)), (g["id"], "ids repetidos")
        assert len(ids) == TOTAIS[layout][i], (g["id"], len(ids))
        assert (g["width"], g["height"]) == (LARGURAS[i], ALTURAS[i]), g["id"]
        rs = [(t["id"], r) for t in g["keys"] for r in t["rects"]]
        for n, (a, p) in enumerate(rs):
            for b, q in rs[n + 1 :]:
                separadas = (
                    p["x"] + p["w"] <= q["x"] or q["x"] + q["w"] <= p["x"]
                    or p["y"] + p["h"] <= q["y"] or q["y"] + q["h"] <= p["y"]
                )
                assert a == b or separadas, (g["id"], a, b)
    texto = CONTRATO.read_text(encoding="utf-8")
    inicio = texto.index("[\n", texto.index("const KEYBOARD_GEOMETRIES")) + 2
    linhas = texto[inicio : texto.index("\n];", inicio)].splitlines()
    atuais = [json.loads(linha.strip().removesuffix(",")) for linha in linhas]
    chave = lambda t: t["id"]
    assert len(atuais) == len(todas)
    for atual, novo in zip(atuais, todas):
        assert {**atual, "keys": 0} == {**novo, "keys": 0}, novo["id"]
        assert sorted(atual["keys"], key=chave) == sorted(novo["keys"], key=chave)


if __name__ == "__main__":
    todas = [geometria(l, f) for l in LAYOUTS for f in FORMATOS]
    if "--conferir" in sys.argv:
        conferir(todas)
        print(f"{len(todas)} pares conferidos e iguais aos do contrato")
    else:
        print(json.dumps(todas, ensure_ascii=False, indent=2))
