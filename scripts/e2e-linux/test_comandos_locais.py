from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, call, patch

from comandos_locais import (
    acompanhar_parada, conferir_edicao, motivo_recusa, publicar_selecao, selecoes,
)


class ComandosLocais(unittest.TestCase):
    def test_selecao_invertida_e_cursor_sem_texto(self):
        campo, foco = Mock(), Mock()
        campo.get_position.return_value = 1
        campo.get_selection_bounds.return_value = (1, 8)
        foco.get_property.return_value = True
        with TemporaryDirectory() as pasta:
            destino = Path(pasta) / "gtk.json"
            publicar_selecao(campo, foco, destino)
            self.assertEqual(selecoes(Path(pasta)), [
                dict(foco=True, cursor=1, inicio=1, fim=8), None])
            campo.get_position.return_value = 8
            campo.get_selection_bounds.return_value = (0, 8)
            publicar_selecao(campo, foco, destino)
            self.assertEqual(selecoes(Path(pasta)), [
                dict(foco=True, cursor=8, inicio=0, fim=8), None])
            campo.get_selection_bounds.return_value = ()
            foco.get_property.return_value = False
            publicar_selecao(campo, foco, destino)
            self.assertEqual(selecoes(Path(pasta)), [
                dict(foco=False, cursor=8, inicio=8, fim=8), None])
            self.assertFalse(destino.with_suffix(".tmp").exists())
        campo.get_text.assert_not_called()

    def test_recusa_sem_expor_mensagem_livre(self):
        self.assertEqual(motivo_recusa("mantenha a mesma seleção e janela."),
                         "campo ou seleção não confirmados")
        self.assertEqual(motivo_recusa("campo em foco fora do terminal."),
                         "destino do atalho não confirmado")
        self.assertEqual(motivo_recusa("texto privado"), "comando recusado")
        self.assertEqual(motivo_recusa(None), "comando recusado")

    def test_registra_ate_idle_sem_consulta_adicional(self):
        fase = Mock(side_effect=["processing", "idle"])
        registrar = Mock()

        def esperar(teste, limite):
            self.assertEqual(limite, 45)
            self.assertFalse(teste())
            self.assertTrue(teste())

        with patch("comandos_locais.time.monotonic_ns", side_effect=[300, 123_456_300]):
            acompanhar_parada(esperar, fase, registrar, "editar", "campo", False)
        registrar.assert_called_once_with(espera_comando="editar", troca="campo",
                                          primeira_tentativa=False, apos_stop_ms=123.456,
                                          ultima_fase="idle")
        self.assertEqual(fase.call_count, 2)

    def test_timeout_mantem_a_falha_e_a_ultima_fase(self):
        fase = Mock(side_effect=["recording", "processing"])
        registrar = Mock()

        def esperar(teste, limite):
            self.assertEqual(limite, 45)
            self.assertFalse(teste())
            self.assertFalse(teste())
            raise TimeoutError("sem resposta em 45 s")

        with patch("comandos_locais.time.monotonic_ns", side_effect=[0, 45_010_000_000]):
            with self.assertRaisesRegex(TimeoutError, "sem resposta em 45 s"):
                acompanhar_parada(esperar, fase, registrar, "editar", None, True)
        registrar.assert_called_once_with(espera_comando="editar", troca=None,
                                          primeira_tentativa=True, apos_stop_ms=45010,
                                          ultima_fase="processing")
        self.assertEqual(fase.call_count, 2)

    def test_edicao_bem_sucedida_habilita_desfazer(self):
        caso, comando, registrar = Mock(return_value=True), Mock(), Mock()
        conferir_edicao(caso, comando, registrar)
        self.assertEqual(caso.call_args_list, [
            call("editar", comando, "editar", "Vou amanhã", primeira=True),
            call("desfazer", comando, "desfazer", "Vou hoje"),
        ])
        registrar.assert_not_called()

    def test_edicao_falhou_desfazer_nao_foi_executado(self):
        caso, comando, registrar = Mock(return_value=None), Mock(), Mock()
        conferir_edicao(caso, comando, registrar)
        caso.assert_called_once_with("editar", comando, "editar", "Vou amanhã", primeira=True)
        registrar.assert_called_once_with(caso="desfazer", passou=False, executado=False,
                                          dependencia="editar",
                                          motivo="não executado porque editar falhou")


if __name__ == "__main__":
    unittest.main()
