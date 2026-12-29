//! Equivalências de uso no projeto. Expressões são frases inteiras, nunca uma
//! expansão de cada palavra separada (por exemplo, "segurança" não é "backup").
use std::{collections::HashMap, sync::LazyLock};

pub(super) const MAX_SUBJECTS: usize = 14;

const GROUPS: &[&[&str]] = &[
    &[
        "prazo",
        "data limite",
        "vencimento",
        "data de vencimento",
        "deadline",
        "due date",
        "plazo",
        "fecha limite",
        "fecha de vencimiento",
    ],
    &["pagamento", "payment", "pago"],
    &["entrega", "delivery"],
    &["custo", "cost", "costo", "coste"],
    &["preco", "price", "precio"],
    &["orcamento", "budget", "presupuesto"],
    &["reembolso", "ressarcimento", "refund", "reintegro"],
    &["contrato", "contract"],
    &["fatura", "invoice", "factura"],
    &["cliente", "customer", "client"],
    &["reuniao", "encontro", "meeting", "reunion"],
    &["equipe", "team", "equipo"],
    &[
        "responsavel",
        "responsible",
        "owner",
        "responsable",
        "encargado",
    ],
    &["tarefa", "task", "tarea"],
    &["decisao", "decision"],
    &["requisito", "requirement", "requerimiento"],
    &["risco", "risk", "riesgo"],
    &["lancamento", "release", "lanzamiento"],
    &["implantacao", "deploy", "deployment", "despliegue"],
    &["erro", "falha", "bug", "error", "failure", "fallo"],
    &["correcao", "fix", "correccion"],
    &[
        "autenticacao",
        "login",
        "authentication",
        "autenticacion",
        "inicio de sesion",
    ],
    &["senha", "password", "contrasena"],
    &["permissao", "permission", "permiso"],
    &["privacidade", "privacy", "privacidad"],
    &[
        "backup",
        "copia de seguranca",
        "copia de seguridad",
        "respaldo",
    ],
    &["armazenamento", "storage", "almacenamiento"],
    &["arquivo", "file", "fichero", "archivo"],
    &[
        "pasta",
        "diretorio",
        "folder",
        "directory",
        "carpeta",
        "directorio",
    ],
    &[
        "configuracao",
        "configuracoes",
        "ajustes",
        "settings",
        "configuration",
        "configuracion",
    ],
    &["atalho", "shortcut", "hotkey", "atajo"],
    &["teclado", "keyboard"],
    &["gravacao", "recording", "grabacion"],
    &["duracao", "duration", "duracion"],
    &[
        "transcricao",
        "transcript",
        "transcription",
        "transcripcion",
    ],
    &["microfone", "microphone", "microfono"],
    &["dicionario", "dictionary", "diccionario"],
    &["idioma", "lingua", "language", "lengua"],
    &["traducao", "translation", "traduccion"],
    &["resumo", "summary", "resumen"],
    &[
        "excluir", "apagar", "remover", "delete", "remove", "eliminar", "borrar",
    ],
    &["salvar", "save", "guardar"],
    &["instalar", "install"],
    &["atualizar", "update", "actualizar"],
];

#[derive(Clone, PartialEq)]
pub(super) struct Subject {
    pub literal: String,
    pub aliases: &'static [&'static str],
}

// O cartão pode passar os tópicos já filtrados, sem "de" em "cópia de segurança".
// A chave sem preposição identifica o conceito, não a grafia que foi consultada.
static PHRASES: LazyLock<HashMap<Vec<String>, Subject>> = LazyLock::new(|| {
    let mut phrases = HashMap::new();
    for &aliases in GROUPS {
        for &alias in aliases {
            phrases.insert(
                super::topics(alias),
                Subject {
                    literal: alias.into(),
                    aliases,
                },
            );
        }
    }
    phrases
});

pub(super) fn subjects(question: &str) -> Vec<Subject> {
    let topics = super::topics(question);
    let mut rest = topics.as_slice();
    let normalized = crate::text::fold(question).replace('_', " ");
    let mut subjects = Vec::new();
    while let Some(word) = rest.first() {
        // As expressões do vocabulário têm no máximo dois tópicos significativos.
        let subject = if let Some(pair) = rest.get(..2).and_then(|p| PHRASES.get(p)) {
            let mut subject = pair.clone();
            // Não inserir "de" em copia_seguranca ou nos tópicos "copia seguranca".
            if !normalized.contains(&pair.literal) {
                subject.literal = rest[..2].join(" ");
            }
            rest = &rest[2..];
            subject
        } else {
            let single = PHRASES.get(&rest[..1]);
            rest = &rest[1..];
            single.cloned().unwrap_or_else(|| Subject {
                literal: word.clone(),
                aliases: &[],
            })
        };
        if !subjects.contains(&subject) {
            // Não descartar silenciosamente qualificadores no fim da pergunta.
            if subjects.len() == MAX_SUBJECTS {
                return Vec::new();
            }
            subjects.push(subject);
        }
    }
    subjects
}

impl Subject {
    pub fn matches(&self, words: &[&str]) -> bool {
        if self.aliases.is_empty() {
            return words.contains(&self.literal.as_str());
        }
        self.aliases.iter().any(|alias| {
            let parts = alias.split_ascii_whitespace();
            words
                .windows(parts.clone().count())
                .any(|window| window.iter().copied().eq(parts.clone()))
        })
    }
}

#[cfg(test)]
#[test]
fn aliases_have_unique_keys_and_match_as_whole_phrases() {
    for &aliases in GROUPS {
        for &alias in aliases {
            let key = super::topics(alias);
            assert!((1..=2).contains(&key.len()));
            assert_eq!(PHRASES[&key].literal, alias);
            assert_eq!(PHRASES[&key].aliases, aliases);
            assert!(PHRASES[&key].matches(&alias.split_ascii_whitespace().collect::<Vec<_>>()));
        }
    }
}
