mod echo;
use std::fs;
include!("processar.rs");

fn load(id: &str) -> Vec<f32> {
    let raw = fs::read(format!("{id}.pcm")).unwrap();
    raw.as_chunks::<2>()
        .0
        .iter()
        .map(|v| f32::from(i16::from_le_bytes(*v)) / 32768.)
        .collect()
}

fn save(name: &str, pcm: &[f32]) {
    let data: Vec<_> = pcm
        .iter()
        .flat_map(|&v| {
            assert!(v.is_finite() && v.abs() < 1.);
            ((v * 32768.).round() as i16).to_le_bytes()
        })
        .collect();
    fs::write(name, data).unwrap();
}

fn main() {
    let ids: Vec<_> = include_str!("ids").lines().collect();
    let tag = std::env::args().nth(1).unwrap();
    for (i, &local) in ids.iter().enumerate() {
        let voice = load(local);
        for (step, block, delay, first) in [
            (2, 320, 80, false),
            (5, 800, 937, true),
            (8, 16000, 1833, true),
            (17, 128, 3647, false),
        ] {
            let remote = ids[(i + step) % ids.len()];
            let mut output = load(remote);
            output.resize(voice.len(), 0.);
            let mic: Vec<_> = voice
                .iter()
                .enumerate()
                .map(|(k, v)| v + k.checked_sub(delay).map_or(0., |n| 0.4 * output[n]))
                .collect();
            let clean = process(&output, &mic, block, first);
            let bytes: Vec<_> = clean.iter().flat_map(|v| v.to_le_bytes()).collect();
            fs::write(format!("{local}-{remote}-{tag}.f32"), bytes).unwrap();
            if tag == "antes" {
                save(&format!("{local}-{remote}-mix.pcm"), &mic);
            }
            save(&format!("{local}-{remote}-{tag}.pcm"), &clean);
        }
    }
}
