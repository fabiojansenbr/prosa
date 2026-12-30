---
status: done
depends: [008]
---

# 012 — Atalhos locais de texto

Item 3.5. A pessoa cria atalhos em Estilo. Cada atalho tem um nome falado e um texto que pode ser uma assinatura, endereço, resposta, link ou outro trecho. O prefixo é reservado para evitar enviar nomes de atalhos à revisão, mesmo sem correspondência.

## Critérios de aceite

- **AC-012-01** Criar, editar, confirmar exclusão e reabrir os atalhos no perfil local. Impedir nomes ambíguos após normalizar caixa, acentos e espaços. Rejeitar campos vazios, caracteres de controle e entradas excessivas. Preservar o último estado válido após falha de gravação.
- **AC-012-02** Expandir somente a frase explícita completa “inserir meu atalho de texto” seguida de um nome cadastrado, ou os equivalentes em inglês e espanhol. Manter local uma tentativa com prefixo pontuado, incompleto no nome ou longo demais, sem expandir nem enviar o nome à revisão. Preservar frases comuns, o modo Literal, as exceções por aplicativo e o limite sem revisão.
- **AC-012-03** Entregar texto simples sem abrir links, executar comandos, revisar por IA ou aprender o conteúdo. Impedir expansão no terminal, sem destino identificado, após troca de foco ou edição durante a captura e ao repetir o histórico. O histórico segue a retenção configurada.
- **AC-012-04** Cobrir a interface em português, inglês e espanhol, teclado, privacidade e falhas com dados temporários.

## Checklist

- [x] Persistência, edição e colisões.
- [x] Frase exata, bloqueios e integração com o ditado.
- [x] Interface e traduções.
- [x] Testes focados e evidências.

[Resultados dos testes focados e limites](../docs/evidencias/012-atalhos.md)
