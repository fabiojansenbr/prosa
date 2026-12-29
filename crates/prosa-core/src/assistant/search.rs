//! A expansão ocorre na consulta. Só o texto original, já filtrado, entra no FTS5.
use super::{
    concepts::{subjects, MAX_SUBJECTS},
    Hit, Index,
};

const MAX_HITS: usize = 5;

impl Index {
    pub fn search(&self, question: &str) -> rusqlite::Result<Vec<Hit>> {
        let terms = subjects(question);
        if terms.is_empty() {
            return Ok(vec![]);
        }

        // Os termos vêm de tokens alfanuméricos ou frases fixas. Aspas protegem
        // palavras como OR e NEAR, que não devem alterar a expressão FTS.
        let mut literal = Vec::new();
        let mut expanded = Vec::new();
        let mut prefixes = Vec::new();
        for term in &terms {
            let exact = format!("\"{}\"", term.literal);
            if term.aliases.is_empty() {
                expanded.push(exact.clone());
            } else {
                let alternatives = term
                    .aliases
                    .iter()
                    .map(|a| format!("\"{a}\""))
                    .collect::<Vec<_>>();
                expanded.push(format!("({})", alternatives.join(" OR ")));
            }
            prefixes.push(format!("{exact}*"));
            literal.push(exact);
        }

        // Aplicar o limite por nível impede que um sinônimo muito repetido
        // desloque uma fonte literal antes de ordenar os resultados.
        let mut queries = vec![(format!("body : ({})", literal.join(" AND ")), false)];
        if expanded != literal {
            queries.push((format!("body : ({})", expanded.join(" AND ")), false));
        }
        // Só código e caminhos aceitam prefixos, sem sinônimos. Assim "login"
        // encontra loginUsuario e "país" não encontra "paisagem" em um manual.
        let prefix = prefixes.join(" AND ");
        queries.push((format!("body : ({prefix})"), true));
        queries.push((format!("path : ({prefix})"), false));

        let mut hits = self.identifiers(question)?;
        if hits.len() == MAX_HITS {
            return Ok(hits);
        }
        for (query, code_only) in queries {
            for hit in self.lookup(&query, code_only, &[])? {
                if !hits
                    .iter()
                    .any(|h: &Hit| h.path == hit.path && h.first == hit.first)
                {
                    hits.push(hit);
                    if hits.len() == MAX_HITS {
                        return Ok(hits);
                    }
                }
            }
        }
        Ok(hits)
    }

    // Consultar o identificador original antes da expansão. Ele pode conter
    // partes descartadas na extração de assuntos, como o "2" em copia_2_seguranca.
    fn identifiers(&self, question: &str) -> rusqlite::Result<Vec<Hit>> {
        if !question.contains('_') {
            return Ok(vec![]);
        }
        let mut identifiers = Vec::new();
        let mut literal = Vec::new();
        for word in question.split(|c: char| !c.is_alphanumeric() && c != '_') {
            let identifier = word.contains('_') && word.chars().any(char::is_alphanumeric);
            if !identifier && super::topics(word).is_empty() {
                continue;
            }
            let quoted = format!("\"{word}\"");
            if literal.contains(&quoted) {
                continue;
            }
            // Cada assunto do vocabulário pode ter dois tópicos.
            if literal.len() == 2 * MAX_SUBJECTS {
                return Ok(vec![]);
            }
            if identifier {
                identifiers.push(word);
            }
            literal.push(quoted);
        }
        if identifiers.is_empty() {
            return Ok(vec![]);
        }
        let query = format!("body : ({})", literal.join(" AND "));
        self.lookup(&query, false, &identifiers)
    }

    pub(super) fn lookup(
        &self,
        query: &str,
        code_only: bool,
        identifiers: &[&str],
    ) -> rusqlite::Result<Vec<Hit>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT path,first,last,body FROM docs WHERE docs MATCH ?1
             AND (NOT ?3 OR (path NOT LIKE '%.md' AND path NOT LIKE '%.rst' AND path NOT LIKE '%.txt'))
             ORDER BY bm25(docs,0.4,0,0,1),rowid LIMIT ?2",
        )?;
        // O unicode61 separa palavras em "_". Conferir a grafia e as fronteiras
        // no corpo antes de limitar, para não perder o símbolo entre variantes.
        let limit = if identifiers.is_empty() {
            MAX_HITS as i64
        } else {
            -1
        };
        let rows = stmt.query_map((query, limit, code_only), |r| {
            Ok(Hit {
                path: r.get(0)?,
                first: r.get::<_, i64>(1)? as usize,
                last: r.get::<_, i64>(2)? as usize,
                body: r.get(3)?,
            })
        })?;
        rows.filter(|row| match row {
            Ok(hit) => identifiers
                .iter()
                .all(|id| crate::text::mentions(&hit.body, id)),
            Err(_) => true,
        })
        .take(MAX_HITS)
        .collect()
    }
}
