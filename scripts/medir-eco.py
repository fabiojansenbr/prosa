"""Mede o filtro de eco isolado com os quatro WAVs públicos do Prosa em Unix."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import resource
import statistics
import subprocess
from tempfile import TemporaryDirectory

# A mesma implementação da fila, sem abrir o aplicativo nem usar o microfone.
RUNNER = r"""
use std::{env, fs, io::Write, path::Path, time::Instant};

fn process(output: &[f32], mic: &[f32], size: usize) -> Vec<f32> {
    let mut echo = echo::Echo::default();
    let mut clean = Vec::with_capacity(mic.len());
    let mut position = 0;
    let mut emit = |channel: bool, _, data: &[f32]| {
        if channel {
            clean.extend_from_slice(data);
        } else {
            assert_eq!(data, &output[position..position+data.len()]);
            position += data.len();
        }
        Ok(())
    };
    for start in (0..mic.len()).step_by(size) {
        let end = mic.len().min(start + size);
        let at = (end / 16) as u64;
        echo.push(false, at, &output[start..end], &mut emit).unwrap();
        echo.push(true, at, &mic[start..end], &mut emit).unwrap();
    }
    echo.finish(&mut emit).unwrap();
    assert_eq!(clean.len(), mic.len());
    assert_eq!(position, output.len());
    clean
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    let mut save = args.get(2).map(|p| fs::File::create(p).unwrap());
    let voices: Vec<Vec<_>> = (1..=4).map(|i| {
        let wav = fs::read(Path::new(&args[1]).join(format!("fala{i}.wav"))).unwrap();
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(&wav[20..28], &[1, 0, 1, 0, 128, 62, 0, 0]);
        assert_eq!(&wav[34..36], &[16, 0]);
        wav[44..].as_chunks::<2>().0[6400..70400].iter()
            .map(|v| f32::from(i16::from_le_bytes(*v)) / 32768.).collect()
    }).collect();
    for size in [320, 800] {
        for gain in [0., 0.4, 0.7, -0.5] {
            let mut secs = 0.;
            let mut hits = 0;
            for (i, system) in voices.iter().enumerate() {
                for (j, voice) in voices.iter().enumerate() {
                    if i == j { continue; }
                    let mic: Vec<_> = (0..voice.len()).map(|k|
                        voice[k] + k.checked_sub(960).map_or(0., |n| gain * system[n])
                    ).collect();
                    let start = Instant::now();
                    let clean = process(system, &mic, size);
                    secs += start.elapsed().as_secs_f64();
                    assert!(clean.iter().all(|x| x.is_finite()));
                    if gain == 0. {
                        assert!(mic.iter().zip(&clean).all(|(x,y)| x.to_bits() == y.to_bits()));
                        hits += 1;
                    } else {
                        let error = |x: &[f32]| -> f64 {
                            x.iter().zip(voice).map(|(a,b)| f64::from(a-b).powi(2)).sum()
                        };
                        if 10. * (error(&mic) / error(&clean)).log10() >= 6. { hits += 1; }
                    }
                    if let Some(file) = save.as_mut() {
                        let bytes: Vec<_> = clean.iter().flat_map(|x| x.to_le_bytes()).collect();
                        file.write_all(&bytes).unwrap();
                    }
                }
            }
            println!("{size} {gain} {secs} {hits}");
        }
    }
}
"""


def cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def compare(before, after, root):
    audio = root / "crates/prosa-local/tests/audio"
    with TemporaryDirectory(prefix="prosa-eco-") as temp:
        folder = Path(temp)
        versions = {"antes": before, "depois": after}
        hashes, runs = {}, []
        for name, path in versions.items():
            driver = folder / f"{name}.rs"
            source = path.read_bytes()
            module = json.dumps(str(path.resolve(strict=True)), ensure_ascii=False)
            driver.write_text(f"#[path={module}] mod echo;\n" + RUNNER, encoding="utf-8")
            binary, samples = folder / name, folder / "amostras.f32"
            subprocess.run(["rustc", "--edition=2021", "-O", driver, "-o", binary], check=True)
            # Verificar fora das medições para não contar o custo de escrita.
            subprocess.check_output([binary, audio, samples], timeout=120)
            if path.read_bytes() != source:
                raise ValueError(f"Filtro alterado durante a compilação de {name}")
            hashes[name] = dict(fonte=sha256(source).hexdigest(),
                                saidas_pcm_f32le=sha256(samples.read_bytes()).hexdigest())
        for name in ["antes", "depois", "depois", "antes"] * 4:
            start = cpu()
            result = subprocess.check_output([folder / name, audio], text=True, timeout=120)
            elapsed = cpu() - start
            times, scores = {}, {}
            for line in result.splitlines():
                size, gain, seconds, hits = line.split()
                key = size + ("_sem_eco" if gain == "0" else "_sobreposicao")
                times[key] = times.get(key, 0.) + float(seconds)
                scores[key] = scores.get(key, 0) + int(hits)
            runs.append(dict(versao=name, cpu_s=elapsed, tempos_s=times, aprovados=scores))
        medians = {}
        for name in versions:
            rows = [r for r in runs if r["versao"] == name]
            if any(row["aprovados"] != rows[0]["aprovados"] for row in rows[1:]):
                raise ValueError(f"Contagem instável em {name}")
            medians[name] = {k: statistics.median(r["tempos_s"][k] for r in rows)
                             for k in rows[0]["tempos_s"]}
            medians[name]["cpu_s"] = statistics.median(r["cpu_s"] for r in rows)
        return dict(hashes=hashes, saidas_identicas=hashes["antes"]["saidas_pcm_f32le"] ==
                    hashes["depois"]["saidas_pcm_f32le"], medianas_s=medians, rodadas=runs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    root = Path(__file__).resolve().parents[1]
    parser.add_argument("antes", type=Path)
    parser.add_argument("depois", type=Path, nargs="?",
                        default=root / "crates/prosa/src/assistant/echo.rs")
    args = parser.parse_args()
    print(json.dumps(compare(args.antes, args.depois, root), indent=2))
