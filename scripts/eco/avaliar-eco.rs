#[path = "echo.rs"]
mod echo;
use std::{
    fs,
    io::{BufWriter, Write},
    time::Instant,
};

fn load(id: &str) -> Vec<f32> {
    let data = fs::read(format!("{id}.f32")).unwrap();
    assert_eq!(data.len(), 128000);
    data.as_chunks::<4>()
        .0
        .iter()
        .map(|v| f32::from_le_bytes(*v))
        .collect()
}

include!("processar.rs");

fn error(want: &[f32], got: &[f32]) -> f64 {
    want.iter()
        .zip(got)
        .map(|(&a, &b)| f64::from(a - b).powi(2))
        .sum()
}

fn main() {
    let ids: Vec<_> = include_str!("ids").lines().collect();
    let waves: Vec<_> = ids.iter().map(|id| load(id)).collect();
    let mut outputs = BufWriter::new(fs::File::create("saidas.f32").unwrap());
    let zero = vec![0f32; 32000];
    let reserve = std::env::args().nth(1).as_deref() == Some("reserva");
    println!("saida,local,bloco,atraso,mic_primeiro,grupo,erro_antes,erro_depois,reducao_db,amostras_modificadas,pico_da_mudanca,ns");
    for (i, remote) in waves.iter().enumerate() {
        for off in 1..ids.len() {
            let j = (i + off) % ids.len();
            let group = [1, 4, 9, 13].iter().position(|&k| k == off);
            if reserve != group.is_none() {
                continue;
            }
            let profile = group.unwrap_or(j % 4);
            let (block, delay, mic_first) = [
                (320, 80, false),
                (800, 937, true),
                (16000, 1833, true),
                (128, 3647, false),
            ][profile];
            for (mode, g1, g2) in [
                ("sem_eco", 0., 0.),
                ("direto", 0.4, 0.),
                ("invertido", -0.5, 0.),
                ("reflexao", 0.42, 0.09),
                ("so_eco", 0.42, 0.),
            ] {
                if reserve && mode != "sem_eco" {
                    continue;
                }
                let want = if mode == "so_eco" { &zero } else { &waves[j] };
                let step = |n: usize, d| n.checked_sub(d).map_or(0., |idx| remote[idx]);
                let mic: Vec<_> = want
                    .iter()
                    .enumerate()
                    .map(|(n, y)| y + step(n, delay) * g1 + step(n, delay + 208) * g2)
                    .collect();
                let t = Instant::now();
                let clean = process(remote, &mic, block, mic_first);
                let ns = t.elapsed().as_nanos();
                for sample in &clean {
                    outputs.write_all(&sample.to_le_bytes()).unwrap();
                }
                let before = error(want, &mic);
                let after = error(want, &clean);
                let db = if before == 0. {
                    0.
                } else {
                    10. * (before / after.max(1e-20)).log10()
                };
                let changed = mic
                    .iter()
                    .zip(&clean)
                    .filter(|(a, b)| a.to_bits() != b.to_bits())
                    .count();
                let peak = mic
                    .iter()
                    .zip(&clean)
                    .map(|(x, y)| (x - y).abs())
                    .fold(0f32, f32::max);
                println!(
                    "{},{},{block},{delay},{mic_first},{mode},{before:.14e},{after:.14e},{db:.7},{changed},{peak:.8},{ns}",
                    ids[i], ids[j]
                );
            }
        }
    }
    outputs.flush().unwrap();
}
