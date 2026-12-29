---
status: done
depends: [001, 009]
---

# 013 — Revisão de palavras incertas

Item 3.6. O histórico permite conferir o que o Whisper local reconheceu com baixa confiança. A mudança vale apenas para a cópia no histórico. O texto bruto e o texto já colado ficam intactos.

- [x] **AC-013-01** Propagar a baixa probabilidade do próprio Whisper no fluxo em blocos e no arquivo inteiro. Guardar só posições da transcrição bruta com o item e respeitar a retenção. Não atribuir confiança inexistente a provedores externos ou itens antigos.
- [x] **AC-013-02** Destacar as ocorrências inequívocas, oferecer grafias locais e edição manual sem chamada adicional à IA. Não alterar termos protegidos, outros modos ou ocorrências ambíguas.
- [x] **AC-013-03** Aplicar a escolha em uma transação, preservar as estatísticas, respeitar o aprendizado por aplicativo e oferecer desfazer sem apagar alterações posteriores.
- [x] **AC-013-04** Verificar migração, concorrência, cancelamento, teclado, acessibilidade, PT/EN/ES e testes de regressão.

[Evidências e limites](../docs/evidencias/013-incertas.md)
