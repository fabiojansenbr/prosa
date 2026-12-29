//! cargo test -p prosa-core --test project_words_volume -- --ignored --nocapture
use prosa_core::{
    project_words::scan,
    store::{Store, WordFilter, WordSource},
};
use std::{fs, time::Instant};

#[test]
#[ignore = "ensaio de volume com arquivos sintéticos em pasta temporária"]
fn volume_do_vocabulario_de_projeto() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("projeto");
    fs::create_dir(&project).unwrap();
    for i in 0..1801 {
        let code = format!(
            "export class Classe{i:04} {{}}\nimport React from 'react';\nexport function listarItens() {{}}\n"
        );
        fs::write(project.join(format!("item{i:04}.ts")), code).unwrap();
    }

    let db = tmp.path().join("dados/prosa.db");
    let store = Store::open(&db).unwrap();
    store.word_add("TermoManual", WordSource::Manual).unwrap();
    for batch in 1..=2 {
        let start = Instant::now();
        let preview = scan(&project, &store.project_known().unwrap()).unwrap();
        println!("Prévia {batch} de 1.801 arquivos em {:?}", start.elapsed());
        assert_eq!(preview.files, 1800);
        assert!(preview.limited);
        assert_eq!(preview.terms.len(), 300);
        assert_eq!(preview.existing, (batch - 1) * 300);
        if batch == 1 {
            assert_eq!(preview.terms[0].count, 1800);
        }
        assert_eq!(
            store.words(WordFilter::All, "").unwrap().len(),
            1 + preview.existing
        );

        let terms: Vec<_> = preview.terms.into_iter().map(|term| term.word).collect();
        let start = Instant::now();
        let imported = store.project_import(&terms).unwrap();
        println!("Importação do lote {batch} em {:?}", start.elapsed());
        assert_eq!((imported.added, imported.skipped), (300, 0));
    }

    let edited = store.words(WordFilter::Project, "").unwrap()[0].id;
    assert!(store.word_update(edited, "TermoEditado").unwrap());
    let batches = store.project_batches().unwrap();
    assert_eq!(batches.len(), 2);
    assert_eq!((batches[0].count, batches[1].count), (299, 300));
    drop(store);

    let start = Instant::now();
    let store = Store::open(&db).unwrap();
    assert_eq!(store.project_batches().unwrap(), batches);
    assert_eq!(store.vocabulary("", "").unwrap().words.len(), 601);
    println!(
        "Reabertura e leitura do vocabulário em {:?}",
        start.elapsed()
    );

    let start = Instant::now();
    assert_eq!(store.project_remove(batches[1].id).unwrap(), 300);
    assert_eq!(store.vocabulary("", "").unwrap().words.len(), 301);
    assert_eq!(store.project_remove(batches[0].id).unwrap(), 299);
    assert!(store.project_batches().unwrap().is_empty());
    assert_eq!(
        store.vocabulary("", "").unwrap().words,
        ["TermoEditado", "TermoManual"]
    );
    println!(
        "Remoção dos dois lotes e releitura em {:?}",
        start.elapsed()
    );

    // Os primeiros 64 arquivos somam exatamente 16 MiB. O seguinte excede o limite por um byte.
    let large = tmp.path().join("volume");
    fs::create_dir(&large).unwrap();
    let mut data = b"export class Amostra {}\n".to_vec();
    data.resize(256 * 1024, b' ');
    for i in 0..64 {
        fs::write(large.join(format!("amostra{i:02}.ts")), &data).unwrap();
    }
    fs::write(large.join("amostra64.ts"), " ").unwrap();
    let start = Instant::now();
    let preview = scan(&large, &store.project_known().unwrap()).unwrap();
    println!("Prévia de 16 MiB em {:?}", start.elapsed());
    assert_eq!(preview.files, 64);
    assert!(preview.limited);
    assert_eq!(preview.terms.len(), 1);
    assert_eq!(preview.terms[0].count, 64);
}
