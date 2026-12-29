# 3.3 · Pacotes de vocabulário

[Critérios de aceite](../../specs/010-pacotes.md) · [Listas de termos](../../crates/prosa-core/src/store/packs.tsv) · [Armazenamento e testes](../../crates/prosa-core/src/store/packs.rs) · [Interface](../../ui/src/components/Pacotes.svelte)

## Uso

Em **Dicionário → Pacotes de vocabulário**, escolha o idioma, abra uma área para conferir seus termos e clique em **Instalar**. Há opções de tecnologia, medicina, direito e engenharia em português, inglês e espanhol. Cada combinação tem 24 termos. As 12 listas começam desativadas e estão incluídas no aplicativo. A escolha do idioma controla quais listas aparecem na tela. A contagem no seletor indica quantas estão instaladas em cada idioma.

- Repetir o cadastro de termos da área consome tempo → cada lista adiciona dicas ao vocabulário de transcrição e revisão em uma única operação local.
- Trocar de projeto ou idioma pode mudar os termos relevantes → é possível ativar várias listas e **Desinstalar** cada uma independentemente.
- Uma grafia pode aparecer no pacote e no dicionário → a palavra salva pelo usuário prevalece. A lista não altera palavras pessoais, aprendidas, importadas de pastas ou associações entre erros e correções. Mesmo com uma lista ativa, é possível registrar uma grafia pessoal. A exportação CSV continua contendo só o dicionário do usuário.
- Um pacote pode conter a forma que você costuma corrigir → o Prosa omite o termo conflitante do vocabulário apenas no aplicativo em que a correção foi confirmada. As palavras pessoais continuam protegidas.

## Dados e limites

A migração 7 cria a tabela `word_packs` com chave composta por área e idioma. A mesma migração inclui a coluna de histórico do item 3.6. A ativação ou remoção de uma lista leva uma única instrução SQL. Repetir a operação é seguro. A tela chama `word_packs_list` para consultar o catálogo e `word_pack_set` para gravar a escolha. O segundo comando recebe apenas área, idioma e estado desejado. Ambos são exclusivos da janela principal.

O cache do dicionário incorpora as grafias ao ser reconstruído, após as palavras salvas. As listas ativas contribuem alternadamente. As regras existentes de contexto do aplicativo, tamanho das dicas e prioridade de termos continuam valendo. Um modelo pode receber apenas parte do vocabulário. Os termos ativos podem ser enviados aos provedores de transcrição e revisão conforme as configurações. Desinstalar uma lista afeta as próximas consultas do vocabulário. Isso não altera o histórico nem uma chamada já enviada.

## Validação focada

- **SQLite** — seis testes passaram no Mac. Cobrem todas as 12 combinações, repetição, idioma ou área inválidos, palavras pessoais antes e depois da ativação, termos de projeto, correções aprendidas, reabertura e atualização entre conexões. Uma colisão de tabela forçada devolveu o banco à versão 6 sem alteração parcial. Uma falha simulada na remoção preservou a escolha e permitiu nova tentativa.
- **Correções por aplicativo** — a revisão independente identificou que instalar Tecnologia em português bloqueava a troca de “Rust” por “Rusty”, mesmo após duas confirmações no editor. Reproduzimos a falha antes da mudança. Agora a revisão leve recebe “Envie para Rusty hoje”. O teste preserva “Rust” em outro aplicativo com uma só observação e confirma que um cadastro pessoal de “Rust hoje” ou “Rust” continua protegido. Outro teste cobre termos compostos e mais de um idioma ativo.
- **Interface** — quatro fluxos passaram no Chromium e no WebKit em ambiente de desenvolvimento. Três verificaram teclado, prévia, ativação, troca de idioma, remoção e preservação de PostgreSQL no dicionário em janelas de 420 × 620. O quarto simulou falhas de leitura e gravação, verificou a recuperação e conferiu os argumentos enviados. Uma cópia temporária do teste que inverteu o estado solicitado na ponte simulada falhou conforme esperado. O axe não identificou violações WCAG A/AA nas três prévias abertas no Chromium.
- **Contrato** — os dois comandos foram conferidos no registro Rust, nas permissões geradas, na janela principal, na API TypeScript e no serviço simulado. As 15 chaves da tela foram verificadas nos catálogos inglês e espanhol, incluindo os parâmetros. A compilação do componente não emitiu avisos.
- **Limites** — os fluxos da interface usaram dados simulados. Os testes do banco e do vocabulário usaram dados sintéticos em diretórios temporários. Não houve microfone, envio a provedor nem medição de acurácia de fala por especialidade.

## Repetição

Na raiz do repositório, com as dependências da interface e navegadores de teste disponíveis, execute os testes do armazenamento e os [fluxos da interface](../../ui/scripts/fluxos.mjs). Os quatro casos dessa entrega começam com “pacotes”.

```sh
cargo test --locked -p prosa-core --lib store::packs
npm --prefix ui run build
npm --prefix ui run fluxos
MOTOR=webkit npm --prefix ui run fluxos
```
