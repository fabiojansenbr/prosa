#!/usr/bin/env python3
"""Item 5.2. Executa só os casos locais, inclusive as duas cargas optativas."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CASES = {
    "estabilidade": [
        "carga_continua_com_previa_historico_e_retencao",
        "rede_interrompida_cancelamento_e_repeticao_do_mesmo_wav",
        "limpeza_por_idade_e_sem_retencao_preserva_contagens",
        "migracao_da_031_reverte_falha_e_pode_ser_repetida",
        "recupera_wal_apos_saida_com_transacao_aberta",
        "versao_futura_preserva_arquivo_modo_e_diretorio",
        "exclusao_abortada_preserva_todos_os_wavs",
        "caminhos_equivalentes_preservam_audio_ate_a_ultima_referencia",
        "queda_durante_exclusao_recupera_antes_e_descarta_depois_do_commit",
        "recuperacao_nao_sobrescreve_destino_nem_escapa_da_pasta",
    ],
    "prosa_core": [
        "session::tests::cancel_discards_recording_and_processing",
        "stt::tests::refused_connection_timeout_and_cancel",
        "llm::tests::http_failures_become_errors_the_ui_knows",
        "llm::tests::cancel_does_not_wait_for_the_server",
        "store::tests::deleted_words_and_style_leave_the_disk",
        "store::tests::keeps_the_entry_when_its_audio_cannot_be_deleted",
        "store::tests::delete_removes_audio_only_inside_the_audio_dir",
        "store::tests::shared_and_replaced_audio",
        "store::tests::purge_by_age",
        "store::tests::never_keeps_only_anonymous_counts",
        "store::tests::uses_wal_and_refuses_newer_database",
        "store::tests::migrations_apply_only_what_is_missing_and_roll_back_together",
        "store::packs::tests::migration_from_six_and_failed_changes_are_recoverable",
        "store::uncertain::tests::migration_leaves_older_rows_unmarked_and_stores_only_indices",
        "store::tests::first_version_gains_the_new_columns_without_losing_items",
        "store::project::tests::failed_batch_does_not_leave_words_or_ownership_and_can_be_retried",
    ],
    "prosa_local": [
        "window::tests::two_hours",
        "window::tests::continuous_audio_is_bounded",
        "download::tests::resumes_checks_the_sum_and_renames",
        "download::tests::a_server_without_ranges_starts_over",
        "download::tests::a_login_page_does_not_erase_what_was_downloaded",
        "download::tests::a_wrong_file_never_gets_the_final_name",
        "download::tests::a_damaged_model_is_found_and_removed",
        "download::tests::cancel_does_not_wait_for_a_silent_server",
        "download::tests::cancel_keeps_the_part",
    ],
}
if os.name == "posix":
    CASES["estabilidade"].append("recuperacao_nao_segue_links")
    CASES["prosa_core"].extend([
        "store::tests::symlinked_folder_does_not_escape_the_audio_dir",
        "store::tests::files_are_private",
    ])


def compile_tests(core_only):
    args = [
        "cargo", "test", "--locked", "--offline", "--no-run",
        "-p", "prosa-core", "--lib", "--test", "estabilidade",
        "--message-format=json-render-diagnostics",
    ]
    if not core_only:
        args.extend(["-p", "prosa-local"])
    result = subprocess.run(args, cwd=ROOT, env={**os.environ, "CARGO_BUILD_JOBS": "2"},
                            check=True, stdout=subprocess.PIPE, text=True)
    binaries = {}
    for line in result.stdout.splitlines():
        msg = json.loads(line)
        if msg["reason"] == "compiler-artifact" and msg["executable"] and msg["profile"]["test"]:
            binaries[msg["target"]["name"]] = msg["executable"]
    return binaries


def limits():
    import resource

    for kind, budget in [(resource.RLIMIT_NOFILE, 64), (resource.RLIMIT_CPU, 60)]:
        soft, hard = resource.getrlimit(kind)
        limit = budget if soft == resource.RLIM_INFINITY else min(soft, budget)
        resource.setrlimit(kind, (limit, hard))


def run(binaries, core_only):
    # O download usa o cliente HTTP padrão. Retirar proxies só dos processos de teste.
    env = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy")}
    env["NO_PROXY"] = "*"
    # Simula o ambiente herdado que fazia o teste de WAL sair com código 73.
    env["PROSA_TEST_CRASH_022"] = "1"
    with tempfile.TemporaryDirectory(prefix="prosa-022-") as tmp:
        env.update(TMPDIR=tmp, TEMP=tmp, TMP=tmp)
        for target, names in CASES.items():
            if core_only and target == "prosa_local":
                continue
            cmd = [binaries[target], "--exact", "--include-ignored", "--test-threads=1", *names]
            # O libtest retorna sucesso mesmo se o filtro não encontrar teste algum.
            listing = subprocess.check_output([*cmd, "--list"], cwd=tmp, env=env, text=True, timeout=120)
            found = {line.split(": test")[0] for line in listing.splitlines() if line.endswith(": test")}
            if found != set(names):
                sys.exit(f"{target}: seleção de testes divergente: {found ^ set(names)}")
            print(f"{target} · {len(names)} testes · 120 s por binário", flush=True)
            subprocess.run([*cmd, "--nocapture"], cwd=tmp, env=env, check=True, timeout=120,
                           preexec_fn=limits if os.name == "posix" else None)
            if (Path(tmp) / "falha.db").exists():
                sys.exit("O subprocesso criou falha.db fora da pasta exclusiva")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", action="store_true", help="rodar apenas os alvos de prosa-core")
    options = parser.parse_args()
    run(compile_tests(options.core), options.core)
