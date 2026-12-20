"""Bancada manual. Cada campo exige backup novo e autorização individual."""
import argparse
from pathlib import Path

from ensaio_perfil import FASES, executar
from mapa_perfil import CAMPOS
from sonda import exigir


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("d41", type=Path)
    parser.add_argument("campo", choices=CAMPOS)
    parser.add_argument("fase", choices=FASES)
    parser.add_argument("--confirmacao", required=True)
    args = parser.parse_args()
    exigir(args.confirmacao == f"{args.fase}-2-{args.campo}", "Confirmação divergente")
    executar(args.fase, args.d41, args.campo)
