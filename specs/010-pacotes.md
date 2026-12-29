---
status: done
depends: [001, 004, 009]
---

# 010 — Pacotes opcionais de vocabulário

Item 3.3. Em Dicionário, oferecer listas locais de tecnologia, medicina, direito e engenharia. A escolha explícita da área e do idioma independe da língua da interface. As palavras podem ser enviadas aos provedores configurados pelas mesmas rotas que o dicionário geral.

## Critérios de aceite

- [x] AC-010-01. Oferecer quatro áreas em português, inglês e espanhol, inicialmente desligadas. Exibir termos e permitir ativar e remover cada combinação de forma independente. Uma escolha deve sobreviver à reabertura e à mudança do idioma da interface.
- [x] AC-010-02. Aceitar apenas identificadores do catálogo local. Repetir a mesma operação não deve duplicar dados. Diagnosticar falhas e permitir nova tentativa. Testar migração e reversão de falha em banco temporário.
- [x] AC-010-03. Incorporar os termos ao vocabulário do ditado, preservando a grafia e a prioridade das palavras salvas em caso de conflito. Uma correção confirmada prevalece sobre o pacote apenas no aplicativo em que foi aprendida. Não misturar as listas com as palavras exportadas em CSV. A remoção não apaga termos pessoais, aprendidos, de projetos nem correções. Atualizar o cache inclusive entre conexões.
- [x] AC-010-04. Validar comandos e permissões da janela principal, navegação por teclado, rótulos PT/EN/ES, prévia e ações de instalação e remoção.

[Resultados da validação focada e limites](../docs/evidencias/010-pacotes.md)
