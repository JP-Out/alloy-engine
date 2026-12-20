"""Simulação com setores sintéticos, sem arquivos da unidade."""
import unittest

import ensaio_perfil as e
import mapa_perfil as m
import test_backup_perfil


class Campos(unittest.TestCase):
    def test_imagens(self):
        base = test_backup_perfil.Simulacao().referencia()
        for campo, offset, valor in (("y", 516, 37), ("lod", 518, 1), ("cabo", 511, 2)):
            alterada = m.candidato(base, campo)
            self.assertEqual(alterada[offset], valor)
            self.assertEqual([i for i in range(1530) if base[i] != alterada[i]], [offset, 763, 764])
            self.assertEqual(alterada[:510]+base[510:765]+alterada[765:], base)
            for imagem in (alterada, base):
                partes = e.pacotes(13, imagem)
                self.assertEqual(b"".join(p[4:] for p in partes[1:-1]), imagem[510:765]+b"\0")

    def test_crc(self):
        base = test_backup_perfil.Simulacao().referencia()
        with self.assertRaises(RuntimeError):
            m.candidato(base[:516]+b"x"+base[517:], "y")
