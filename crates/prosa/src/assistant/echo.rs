//! Eco da saída escolhida no microfone da reunião. PCM mono de 16 kHz.
//! Os callbacks não têm relógio comum. O horário limita a busca e a forma
//! de onda dá o alinhamento em amostras, inclusive entre blocos.
const FRAME: usize = 320;
const DELAY: usize = 16 * 250;
const JITTER: usize = 16 * 80;
pub(super) const WAIT_MS: u64 = 80;
// Na releitura podem chegar dois blocos de um segundo do sistema antes
// de processarmos o primeiro do microfone.
const HISTORY: usize = 2 * 16_000 + DELAY + JITTER;

#[derive(Default)]
pub(super) struct Echo {
    system: Vec<f32>,
    end: u64,
    path: Option<Path>,
    mic: Vec<f32>,
    pending_since: u64,
    output_after_mic: bool,
    at: u64,
}

#[derive(Clone, Copy)]
struct Path {
    start: usize,
    gain: f32,
    age: usize,
    // Zero indica caminho confirmado. Enquanto for uma hipótese, contar
    // quadros consecutivos com ganho compatível sem tocar no microfone.
    tentative: u8,
    // Na sobreposição, a voz local pode mascarar a cópia por alguns quadros.
    overlap: bool,
}

impl Path {
    // Com duas vozes desde o início, pode não haver um quadro de eco
    // puro. Exigir o mesmo atraso por pelo menos quatro quadros e uma
    // segunda vitória na busca entre todos os atrasos possíveis.
    fn confirm(mut self, mic: &[f32], reference: &[f32], peak: usize) -> Option<Self> {
        let (score, gain) = fit(mic, reference, 1);
        if score < 0.04
            || !(0.55..=1.45).contains(&(gain / self.gain))
            || !(0.01..=1.5).contains(&gain.abs())
        {
            return None;
        }
        self.tentative += 1;
        self.gain += (gain - self.gain) / f32::from(self.tentative);
        if self.tentative >= 4 && peak == self.start {
            self.tentative = 0;
            self.age = 0;
        } else if self.tentative >= 9 {
            return None;
        }
        Some(self)
    }
}

impl Echo {
    pub(super) fn push(
        &mut self,
        mic: bool,
        at: u64,
        pcm: &[f32],
        emit: &mut impl FnMut(bool, u64, &[f32]) -> Result<(), String>,
    ) -> Result<(), String> {
        if !mic {
            if at.saturating_sub(self.end) > (pcm.len() / 16 + DELAY / 16) as u64 {
                self.finish(emit)?;
                self.system.clear();
                self.path = None;
            }
            self.end = at;
            self.output_after_mic = true;
            let tail = &pcm[pcm.len().saturating_sub(HISTORY)..];
            // Amortizar o deslocamento sem deixar crescer com a duração da sessão.
            if self.system.len() + tail.len() > HISTORY + DELAY {
                let drop = self.system.len() + tail.len() - HISTORY;
                self.system.drain(..drop);
                self.path = self.path.and_then(|mut p| {
                    p.start = p.start.checked_sub(drop)?;
                    Some(p)
                });
            }
            self.system.extend_from_slice(tail);
            // O microfone pode ter sido desligado entre callbacks.
            if at.saturating_sub(self.pending_since) >= WAIT_MS {
                self.finish(emit)?;
            }
            return emit(false, at, pcm);
        }
        // Mais de um callback do microfone pode preceder o da saída.
        // Esperar a referência até o limite de tempo ou de amostras. O
        // relógio da captura é compartilhado por todos os blocos de um lote.
        // Uma saída com o mesmo horário pode ter chegado antes do último
        // bloco do microfone. Exigir uma referência posterior na fila.
        let covered = self.output_after_mic && self.end >= self.at;
        self.output_after_mic = false;
        if (covered && self.mic.len() >= FRAME)
            || at.saturating_sub(self.pending_since) >= WAIT_MS
            || self.mic.len() + pcm.len() > WAIT_MS as usize * 16
        {
            self.finish(emit)?;
        }
        if pcm.len() > HISTORY {
            self.path = None;
            return emit(true, at, pcm);
        }
        if self.mic.is_empty() {
            self.pending_since = at;
        }
        self.mic.extend_from_slice(pcm);
        self.at = at;
        Ok(())
    }

    pub(super) fn finish(
        &mut self,
        emit: &mut impl FnMut(bool, u64, &[f32]) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.mic.is_empty() {
            return Ok(());
        }
        let end = self.system.len() as i128 + (i128::from(self.at) - i128::from(self.end)) * 16;
        let mut rest = self.mic.as_mut_slice();
        while rest.len() >= FRAME {
            let start = end - rest.len() as i128;
            let n = if rest.len() < FRAME * 2 {
                rest.len()
            } else {
                FRAME
            };
            let (frame, next) = rest.split_at_mut(n);
            let first = (start - DELAY as i128).max(0);
            let last = (start + JITTER as i128).min(self.system.len() as i128 - n as i128);
            if first <= last {
                cancel(
                    frame,
                    &self.system,
                    first as usize,
                    last as usize,
                    &mut self.path,
                );
            } else {
                self.path = None;
            }
            rest = next;
        }
        emit(true, self.at, &self.mic)?;
        self.mic.clear();
        Ok(())
    }
}

// Fração da energia explicada pela referência e ganho por mínimos quadrados.
// Ignorar silêncio e nível constante, que não identificam um atraso.
fn fit(mic: &[f32], system: &[f32], step: usize) -> (f32, f32) {
    let (mut xx, mut yy, mut xy, mut sum) = (0., 0., 0., 0.);
    let mut i = 0;
    while i < mic.len() {
        let (x, y) = (system[i], mic[i]);
        i += step;
        xx += x * x;
        yy += y * y;
        xy += x * y;
        sum += x;
    }
    let n = mic.len().div_ceil(step) as f32;
    fit_sums(xx, yy, xy, sum, n)
}

fn fit_sums(xx: f32, yy: f32, xy: f32, sum: f32, n: f32) -> (f32, f32) {
    if xx <= n * 1e-6 || yy <= n * 1e-8 || sum * sum >= 0.95 * xx * n {
        return (0., 0.);
    }
    (xy * xy / (xx * yy), xy / xx)
}

// Acumular vários atrasos vizinhos por vez. A ordem das somas por
// atraso e o desempate pelo primeiro pico são os mesmos de fit.
fn peak(mic: &[f32], system: &[f32], first: usize, last: usize) -> usize {
    const WIDTH: usize = 16;
    const STEP: usize = 8;
    let n = mic.len().div_ceil(STEP) as f32;
    let yy = mic.iter().step_by(STEP).fold(0., |e, y| e + y * y);
    let mut best = (0., first);
    let mut start = first;
    let end = last + 1;
    while end - start >= WIDTH {
        let mut xx = [0.; WIDTH];
        let mut xy = [0.; WIDTH];
        let mut sum = [0.; WIDTH];
        for i in (0..mic.len()).step_by(STEP) {
            let xs = &system[start + i..start + i + WIDTH];
            for j in 0..WIDTH {
                xx[j] += xs[j] * xs[j];
                xy[j] += xs[j] * mic[i];
                sum[j] += xs[j];
            }
        }
        for j in 0..WIDTH {
            let score = fit_sums(xx[j], yy, xy[j], sum[j], n).0;
            if score > best.0 {
                best = (score, start + j);
            }
        }
        start += WIDTH;
    }
    for i in start..=last {
        let score = fit(mic, &system[i..i + mic.len()], STEP).0;
        if score > best.0 {
            best = (score, i);
        }
    }
    best.1
}

// Ao falar ao mesmo tempo, uma consoante aguda pode encobrir um eco
// grave. A média de 0,5 ms serve só para encontrar um possível atraso.
fn low_peak(mic: &[f32], system: &[f32], first: usize, last: usize) -> Option<(usize, f32)> {
    fn smooth<'a>(x: &[f32], dst: &'a mut [f32]) -> &'a [f32] {
        let out = &mut dst[..x.len() - 7];
        for (y, w) in out.iter_mut().zip(x.windows(8)) {
            *y = ((w[0] + w[1]) + (w[2] + w[3]) + ((w[4] + w[5]) + (w[6] + w[7]))) / 8.;
        }
        out
    }
    let mut filtered = [0.; FRAME * 2];
    let low = smooth(mic, &mut filtered);
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    if energy(low) > 0.45 * energy(mic) {
        return None;
    }
    // finish limita o quadro a menos de dois FRAME e a busca a DELAY + JITTER.
    let mut history = [0.; FRAME * 2 + DELAY + JITTER];
    let band = smooth(&system[first..last + mic.len()], &mut history);
    let offset = peak(low, band, 0, last - first);
    let (score, filtered_gain) = fit(low, &band[offset..], 1);
    if score < 0.75 {
        return None;
    }
    let start = first + offset;
    let src = &system[start..start + mic.len()];
    let (raw, gain) = fit(mic, src, 1);
    // Tons periódicos dão picos fortes até com uma nota vizinha no outro canal.
    if raw < 0.08
        || !(0.01..=1.5).contains(&gain.abs())
        || !(0.85..=1.15).contains(&(gain / filtered_gain))
        || (48..=160)
            .step_by(2)
            .any(|lag| fit(&src[lag..], src, 1).0 >= 0.98)
    {
        return None;
    }
    let (score, predicted) = whitened_fit(mic, src, gain);
    (score >= 0.6 && (0.8..=1.2).contains(&(predicted / gain))).then_some((start, gain))
}

// Estimar as frequências da voz local pelo resíduo da cópia proposta.
// Aplicar o mesmo preditor linear aos dois canais reduz o peso dessas
// frequências ao verificar o ganho. O áudio emitido nunca passa pelo preditor.
fn whitened_fit(mic: &[f32], system: &[f32], gain: f32) -> (f32, f32) {
    const ORDER: usize = 12;
    let n = mic.len();
    let mut residual = [0.; FRAME * 2];
    for i in 0..n {
        residual[i] = mic[i] - gain * system[i];
    }
    let mut corr = [0.; ORDER + 1];
    for lag in 0..=ORDER {
        for i in lag..n {
            corr[lag] += residual[i] * residual[i - lag];
        }
    }
    // Levinson–Durbin com regularização para tons e resíduo quase nulo.
    let mut a = [0.; ORDER + 1];
    a[0] = 1.;
    let mut error = corr[0] * 1.001;
    for k in 1..=ORDER {
        if error < 1e-8 {
            break;
        }
        let mut reflection = 0.;
        for i in 0..k {
            reflection -= corr[k - i] * a[i];
        }
        reflection /= error;
        let prev = a;
        for i in 1..=k {
            a[i] += reflection * prev[k - i];
        }
        error *= 1. - reflection * reflection;
    }
    let (mut xx, mut xy, mut yy) = (0., 0., 0.);
    for i in ORDER..n {
        let (mut x, mut y) = (0., 0.);
        for k in 0..=ORDER {
            x += system[i - k] * a[k];
            y += mic[i - k] * a[k];
        }
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    fit_sums(xx, yy, xy, 0., (n - ORDER) as f32)
}

fn cancel(mic: &mut [f32], system: &[f32], first: usize, last: usize, path: &mut Option<Path>) {
    let n = mic.len();
    let reference = |i| &system[i..i + n];
    let mut known = path
        .take()
        .filter(|p| (first..=last).contains(&p.start) && p.age < 16_000);
    let mut apply = false;
    let mut masked = false;
    if let Some(p) = known.as_mut().filter(|p| p.tentative == 0) {
        let src = reference(p.start);
        // Silêncio digital no microfone enquanto a saída continua tocando
        // pode indicar troca de dispositivo. Revalidar o atraso ao voltar.
        // Uma pausa nos dois canais preserva o alinhamento já confirmado.
        if mic.iter().all(|&y| y == 0.) && src.iter().any(|x| x.abs() > 0.001) {
            return;
        }
        let (score, gain) = fit(mic, src, 1);
        let ratio = gain / p.gain;
        let consistent = (0.65..=1.35).contains(&ratio);
        if score >= 0.9 && (0.01..=1.5).contains(&gain.abs()) {
            p.gain = gain;
            p.age = 0;
            p.overlap = false;
            apply = true;
        } else if score >= 0.04 && ratio > 0.55 && (p.overlap || consistent || score >= 0.25) {
            // Projeção compatível confirma o atraso sem aprender a voz local.
            if consistent {
                p.age = 0;
                p.overlap = true;
            }
            apply = true;
        } else {
            // Tolerar uma cópia mascarada por até 250 ms. A confirmação
            // fraca não renova o prazo nem muda o ganho aprendido.
            if p.age <= DELAY && score > 0. {
                masked = p.overlap && score >= 0.01 && (0.55..=1.45).contains(&ratio);
                if !masked {
                    let (evidence, predicted) = whitened_fit(mic, src, p.gain);
                    masked = evidence >= 0.01 && (0.5..=1.5).contains(&(predicted / p.gain));
                }
            }
            if !masked && score >= 0.01 && ratio < 0. {
                p.overlap = false;
            }
        }
    }
    if !apply
        && mic.iter().any(|v| v.abs() > 0.001)
        && system[first..last + n].iter().any(|v| v.abs() > 0.001)
    {
        // Uma nova cópia nítida tem prioridade sobre o caminho mascarado.
        let best = peak(mic, system, first, last);
        let (score, gain) = fit(mic, reference(best), 1);
        let found = if score >= 0.93 && (0.01..=1.5).contains(&gain.abs()) {
            Some((best, gain, false))
        } else if known.is_none_or(|p| p.tentative > 0) {
            low_peak(mic, system, first, last).map(|(i, g)| (i, g, true))
        } else {
            None
        };
        if let Some((start, gain, overlap)) = found {
            known = Some(Path {
                start,
                gain,
                age: 0,
                tentative: 0,
                overlap,
            });
            apply = true;
        } else if let Some(p) = known.filter(|p| p.tentative > 0) {
            known = p.confirm(mic, reference(p.start), best);
            apply = known.is_some_and(|p| p.tentative == 0);
        } else if known.is_none() && score >= 0.12 && (0.01..=1.5).contains(&gain.abs()) {
            known = Some(Path {
                start: best,
                gain,
                age: 0,
                tentative: 1,
                overlap: true,
            });
        }
    } else if known.is_some_and(|p| p.tentative > 0) {
        known = None;
    }
    if let Some(mut p) = known {
        if apply || masked {
            for (y, x) in mic.iter_mut().zip(reference(p.start)) {
                *y = (*y - p.gain * x).clamp(-1., 1.);
            }
        }
        p.start += n;
        p.age += n;
        *path = Some(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(wav: &[u8]) -> Vec<f32> {
        wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
            .collect()
    }

    fn remote() -> Vec<f32> {
        speech(include_bytes!("../../../prosa-local/tests/audio/fala3.wav"))
    }

    fn local() -> Vec<f32> {
        speech(include_bytes!("../../../prosa-local/tests/audio/fala1.wav"))
    }

    fn mix(system: &[f32], voice: &[f32], delay: usize, gain: f32) -> Vec<f32> {
        (0..voice.len())
            .map(|i| voice[i] + i.checked_sub(delay).map_or(0., |j| gain * system[j]))
            .collect()
    }

    fn process(system: &[f32], mic: &[f32], size: usize, mic_first: bool) -> Vec<f32> {
        let mut echo = Echo::default();
        let mut out = [vec![], vec![]];
        let mut feed = |is_mic: bool, at, pcm: &[f32]| {
            let data = &mut out[usize::from(is_mic)];
            data.extend_from_slice(pcm);
            assert_eq!(at, (data.len() / 16) as u64);
            Ok(())
        };
        for start in (0..mic.len()).step_by(size) {
            let end = mic.len().min(start + size);
            for channel in [mic_first, !mic_first] {
                let data = if channel { mic } else { system };
                echo.push(channel, (end / 16) as u64, &data[start..end], &mut feed)
                    .unwrap();
            }
            assert!(echo.system.len() <= HISTORY + DELAY);
        }
        echo.finish(&mut feed).unwrap();
        let [output, clean] = out;
        assert_eq!(output, &system[..mic.len()]);
        assert_eq!(clean.len(), mic.len());
        clean
    }

    fn error(a: &[f32], b: &[f32]) -> f64 {
        a.iter().zip(b).map(|(x, y)| f64::from(x - y).powi(2)).sum()
    }

    #[test]
    fn batched_search_matches_each_delay_tested_separately() {
        let signal = remote();
        let local = local();
        let compare = |mic: &[f32], system: &[f32], first, last| {
            let mut best = (0., first);
            for i in first..=last {
                let score = fit(mic, &system[i..i + mic.len()], 8).0;
                if score > best.0 {
                    best = (score, i);
                }
            }
            assert_eq!(peak(mic, system, first, last), best.1);
        };
        for len in [320, 321, 480, 639] {
            let mic = &local[18000..18000 + len];
            let system = &signal[19000..];
            for count in 1..=49 {
                compare(mic, system, 7, 7 + count - 1);
            }
            compare(mic, system, 0, DELAY + JITTER);
            // O último atraso possível e duas cópias idênticas em grupos distintos.
            let mut copies = vec![0.; len + 35];
            copies.extend_from_slice(mic);
            compare(mic, &copies, 0, len + 35);
            copies[1..1 + len].copy_from_slice(mic);
            assert_eq!(peak(mic, &copies, 0, len + 35), 1);
            compare(mic, &[0.2; 700], 2, 53);
        }
    }

    #[test]
    fn nearby_tones_are_not_delayed_copies() {
        let sine = |i: usize, f: f32| (i as f32 * std::f32::consts::TAU * f / 16000.).sin();
        let system: Vec<_> = (0..16000).map(|i| 0.08 * sine(i, 220.)).collect();
        for freq in [215., 216., 218., 222., 224., 225.] {
            let voice: Vec<_> = (0..16000)
                .map(|i| 0.04 * sine(i, freq) + 0.06 * sine(i, 4150.))
                .collect();
            assert_eq!(process(&system, &voice, FRAME, false), voice);
        }
    }

    #[test]
    fn a_masked_echo_can_be_found_during_speech() {
        let speaker = local();
        let second = speech(include_bytes!("../../../prosa-local/tests/audio/fala2.wav"));
        let third = remote();
        let system = &speaker[6400..70400];
        for voice in [&second[6400..70400], &third[6400..70400]] {
            for size in [FRAME, 800] {
                assert_eq!(process(system, voice, size, false), voice);
                for gain in [0.4, 0.7, -0.5] {
                    let mic = mix(system, voice, 960, gain);
                    let clean = process(system, &mic, size, false);
                    let db = 10. * (error(&mic, voice) / error(&clean, voice)).log10();
                    assert!(db >= 6., "bloco {size}, ganho {gain}, redução {db} dB");
                }
            }
        }
    }

    #[test]
    fn a_pause_on_both_channels_keeps_the_alignment() {
        let mut path = Some(Path {
            start: 0,
            gain: 0.4,
            age: FRAME,
            tentative: 0,
            overlap: false,
        });
        cancel(&mut [0.; FRAME], &[0.; FRAME], 0, 0, &mut path);
        assert_eq!(path.unwrap().start, FRAME);
    }

    #[test]
    fn a_muted_microphone_does_not_reuse_the_previous_echo_path() {
        // Após um quadro mudo, uma semelhança isolada entre os canais
        // não basta para subtrair o sinal aprendido antes da interrupção.
        let (system, _) = simultaneous_signals(1, 0);
        let mut mic: Vec<_> = system[..FRAME].iter().map(|x| x * 0.4).collect();
        mic.resize(2 * FRAME, 0.);
        let local: Vec<_> = system[2 * FRAME..3 * FRAME]
            .iter()
            .zip(&system[3 * FRAME..])
            .map(|(x, y)| 0.4 * x + y)
            .collect();
        mic.extend_from_slice(&local);
        let clean = process(&system, &mic, FRAME, false);
        assert!(error(&clean[..FRAME], &[0.; FRAME]) < 1e-9);
        assert_eq!(&clean[FRAME..2 * FRAME], &[0.; FRAME]);
        assert_eq!(&clean[2 * FRAME..], local);
    }

    #[test]
    fn a_fresh_copy_takes_priority_over_a_masked_path() {
        let (system, _) = simultaneous_signals(1, 0);
        let mut history = system[..2 * FRAME].to_vec();
        let mut mic = history[FRAME..].to_vec();
        for (x, y) in history[..FRAME].iter_mut().zip(&mic) {
            *x += 0.07 * y;
        }
        // O primeiro atraso ainda explica parte da energia, mas a segunda
        // referência é a cópia exata. A decisão fraca deve esperar a busca.
        let mut path = Some(Path {
            start: 0,
            gain: fit(&mic, &history, 1).1,
            age: FRAME,
            tentative: 0,
            overlap: true,
        });
        let score = fit(&mic, &history, 1).0;
        assert!((0.01..0.04).contains(&score), "{score}");
        cancel(&mut mic, &history, 0, FRAME, &mut path);
        assert_eq!(mic, [0.; FRAME]);
        assert_eq!(path.unwrap().start, 2 * FRAME);
    }

    #[test]
    fn weak_evidence_does_not_renew_a_path() {
        let (system, _) = simultaneous_signals(1, 0);
        let mut mic = system[FRAME..2 * FRAME].to_vec();
        for (y, x) in mic.iter_mut().zip(&system) {
            *y += 0.07 * x;
        }
        let mut path = Some(Path {
            start: 0,
            gain: fit(&mic, &system, 1).1,
            age: DELAY,
            tentative: 0,
            overlap: true,
        });
        let original = mic.clone();
        let score = fit(&mic, &system, 1).0;
        assert!((0.01..0.04).contains(&score), "{score}");
        cancel(&mut mic, &system, 0, 0, &mut path);
        assert_ne!(mic, original);
        let mut expired = path.unwrap();
        assert_eq!(expired.age, DELAY + FRAME);
        expired.start = 0;
        mic.copy_from_slice(&original);
        cancel(&mut mic, &system, 0, 0, &mut Some(expired));
        assert_eq!(mic, original);
    }

    #[test]
    fn delayed_speech_live_and_saved() {
        let system = remote();
        let silence = vec![0.; system.len()];
        for (size, delay, gain) in [(800, 1137, 0.42), (16000, 2703, -0.23), (128, 93, 0.6)] {
            let mic = mix(&system, &silence, delay, gain);
            let clean = process(&system, &mic, size, size != 800);
            let db = 10. * (error(&mic, &silence) / error(&clean, &silence)).log10();
            eprintln!("bloco {size}, atraso {delay}, redução {db:.2} dB");
            assert!(db > 15.);
        }
    }

    #[test]
    fn double_talk_keeps_the_local_speaker() {
        let system = remote();
        let voice = local();
        let mut local = vec![0.; system.len()];
        local[4800..4800 + voice.len()].copy_from_slice(&voice);
        let mic = mix(&system, &local, 1137, 0.42);
        let clean = process(&system, &mic, 800, true);
        let before = error(&mic, &local);
        let after = error(&clean, &local);
        let db = 10. * (before / after).log10();
        let ratio = 10. * (error(&local, &vec![0.; local.len()]) / after).log10();
        eprintln!("sobreposição, redução do erro {db:.2} dB, voz/erro {ratio:.2} dB");
        assert!(db >= 6. && ratio >= 6.);
    }

    #[test]
    fn no_matching_signal_keeps_the_microphone_intact() {
        let voice = local();
        let silence = vec![0.; voice.len()];
        for system in [silence, remote()] {
            assert_eq!(process(&system, &voice, 800, false), voice);
        }
    }

    #[test]
    fn missing_or_stale_reference_and_short_tail() {
        let mut echo = Echo::default();
        let samples = &remote()[32000..32977];
        let mut out = vec![];
        let mut feed = |mic, _, pcm: &[f32]| {
            if mic {
                out.extend_from_slice(pcm);
            }
            Ok(())
        };
        echo.push(true, 60, samples, &mut feed).unwrap();
        echo.finish(&mut feed).unwrap();
        echo.push(false, 120, samples, &mut feed).unwrap();
        echo.push(true, 900, samples, &mut feed).unwrap();
        echo.push(true, 907, &samples[..110], &mut feed).unwrap();
        // Uma nova referência forte volta a ser usada depois da lacuna.
        echo.push(false, 1500, samples, &mut feed).unwrap();
        echo.push(true, 1500, samples, &mut feed).unwrap();
        echo.finish(&mut feed).unwrap();
        assert_eq!(
            out,
            [samples, samples, &samples[..110], &[0.; 977]].concat()
        );
    }

    #[test]
    fn short_reply_reaches_the_meeting_window() {
        use prosa_local::window::Window;
        let system = remote();
        let mut voice = vec![0.; system.len()];
        let reply = 32000..36000;
        voice[reply.clone()].copy_from_slice(&local()[20000..24000]);
        let mic = mix(&system, &voice, 1137, 0.42);
        let clean = process(&system, &mic, 800, false);
        let pure = mix(&system, &vec![0.; system.len()], 1137, 0.42);
        let residual = process(&system, &pure, 800, false);
        let count = |pcm: &[f32]| {
            let mut w = Window::for_meeting();
            let clips = w.push(pcm, false);
            clips.len() + usize::from(w.finish().is_some())
        };
        assert!(count(&pure) > 0);
        assert_eq!(count(&residual), 0);
        assert_eq!(count(&clean), 1);
        let expected = &voice[reply.clone()];
        let db = 10. * (error(expected, &[0.; 4000]) / error(expected, &clean[reply])).log10();
        eprintln!("resposta de 250 ms, voz/erro {db:.2} dB");
        assert!(db > 10.);
    }

    #[test]
    fn weak_reflection_and_simultaneous_speech() {
        let system = remote();
        let voice = local();
        // A reflexão chega mais 13 ms depois do caminho direto.
        let direct = mix(&system, &voice, 1137, 0.42);
        let mic = mix(&system, &direct, 1345, 0.09);
        let clean = process(&system, &mic, 16000, true);
        let db = 10. * (error(&mic, &voice) / error(&clean, &voice)).log10();
        eprintln!("sobreposição com reflexão, redução do erro {db:.2} dB");
        assert!(db > 6.);
    }

    #[test]
    fn late_system_callback_covers_short_delay_without_holding_mic_forever() {
        let system = &remote()[20000..36000];
        let mic = mix(system, &[0.; 16000], 80, 0.4);
        let mut echo = Echo::default();
        let mut clean = vec![];
        let mut feed = |is_mic, _, pcm: &[f32]| {
            if is_mic {
                clean.extend_from_slice(pcm);
            }
            Ok(())
        };
        // O microfone de 20 ms chega antes da saída de 50 ms nos empates.
        for t in (10..=1000).step_by(10) {
            let end = t * 16;
            if t % 20 == 0 {
                echo.push(true, t as u64, &mic[end - 320..end], &mut feed)
                    .unwrap();
            }
            if t % 50 == 0 {
                echo.push(false, t as u64, &system[end - 800..end], &mut feed)
                    .unwrap();
            }
        }
        echo.finish(&mut feed).unwrap();
        assert_eq!(clean.len(), mic.len());
        // O primeiro quadro inclui os 5 ms sem referência no começo da captura.
        let residual = clean
            .as_chunks::<FRAME>()
            .0
            .iter()
            .skip(1)
            .filter(|frame| frame.iter().any(|v| v.abs() > 0.001))
            .count();
        assert_eq!(residual, 0);

        let mut missing = Echo::default();
        let mut forwarded = vec![];
        for (i, frame) in mic.as_chunks::<FRAME>().0.iter().enumerate() {
            missing
                .push(true, i as u64 * 20, frame, &mut |_, _, pcm| {
                    forwarded.extend_from_slice(pcm);
                    Ok(())
                })
                .unwrap();
            assert!((i + 1) * FRAME - forwarded.len() <= 16 * 80);
            if i < 4 {
                assert!(forwarded.is_empty());
            }
        }
        assert_eq!(forwarded, &mic[..forwarded.len()]);
    }

    #[test]
    fn equal_timestamps_do_not_mean_the_last_mic_frame_is_covered() {
        let system = &remote()[20000..36000];
        let mic = mix(system, &[0.; 16000], 80, 0.4);
        for phase in [15, 0, 5, 25, 35, 45] {
            let mut echo = Echo::default();
            let mut clean = vec![];
            let mut feed = |is_mic, _, pcm: &[f32]| {
                if is_mic {
                    clean.extend_from_slice(pcm);
                }
                Ok(())
            };
            // Retirada em lotes de 50 ms, com defasagem em relação à captura.
            for t in (10usize..=1000).step_by(10) {
                let end = t * 16;
                let at = (t.saturating_sub(phase).div_ceil(50) * 50 + phase) as u64;
                if t % 20 == 0 {
                    echo.push(true, at, &mic[end - 320..end], &mut feed)
                        .unwrap();
                }
                if t % 50 == 0 {
                    echo.push(false, at, &system[end - 800..end], &mut feed)
                        .unwrap();
                }
            }
            echo.finish(&mut feed).unwrap();
            assert_eq!(clean.len(), mic.len());
            let residual = clean
                .as_chunks::<FRAME>()
                .0
                .iter()
                .skip(1)
                .filter(|f| f.iter().any(|v| v.abs() > 0.001))
                .count();
            assert_eq!(residual, 0, "fase {phase} ms");
        }
    }

    #[test]
    fn different_callback_sizes_and_quantized_clock() {
        let system = remote();
        let silence = vec![0.; system.len()];
        let mic = mix(&system, &silence, 1137, 0.42);
        let mut clean = vec![];
        let mut echo = Echo::default();
        let mut feed = |is_mic, _, pcm: &[f32]| {
            if is_mic {
                clean.extend_from_slice(pcm);
            }
            Ok(())
        };
        // A captura drena os callbacks a cada 50 ms. Microfone de 8 ms,
        // saída de 10 ms e as duas fontes com o mesmo horário no lote.
        let mut cursor = [0; 2];
        while cursor[1] < mic.len() {
            let ch = usize::from(cursor[1] + 128 <= cursor[0] + 160 || cursor[0] == system.len());
            let data = if ch == 1 { &mic } else { &system };
            let end = (cursor[ch] + [160, 128][ch]).min(data.len());
            let at = end.div_ceil(800) as u64 * 50;
            echo.push(ch == 1, at, &data[cursor[ch]..end], &mut feed)
                .unwrap();
            cursor[ch] = end;
        }
        echo.finish(&mut feed).unwrap();
        assert_eq!(clean.len(), mic.len());
        let db = 10. * (error(&mic, &silence) / error(&clean, &silence)).log10();
        eprintln!("callbacks distintos, redução {db:.2} dB");
        assert!(db > 15.);
    }

    fn simultaneous_signals(seconds: usize, quiet: usize) -> (Vec<f32>, Vec<f32>) {
        use std::f32::consts::TAU;
        const SECOND: usize = 16_000;
        let mut state = 123456789_u32;
        let system: Vec<_> = (0..seconds * SECOND)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                0.25 * (state as i32 as f32 / 2147483648.)
            })
            .collect();
        let voice: Vec<_> = (0..system.len())
            .map(|i| {
                if i < quiet * SECOND {
                    return 0.;
                }
                let t = i as f32 / SECOND as f32;
                let phase = TAU * 173. * t;
                (0.14 + 0.06 * (TAU * 2.7 * t).sin()) * (phase.sin() + 0.35 * (2. * phase).sin())
            })
            .collect();
        (system, voice)
    }

    #[test]
    fn both_channels_start_together_without_a_clean_reference_interval() {
        let (system, voice) = simultaneous_signals(6, 0);
        for (size, delay, gain) in [(320, 960, 0.4), (800, 960, 0.4), (16000, 1137, -0.5)] {
            let mic = mix(&system, &voice, delay, gain);
            let clean = process(&system, &mic, size, true);
            let db = 10. * (error(&mic, &voice) / error(&clean, &voice)).log10();
            eprintln!("início conjunto, bloco {size}, redução do erro {db:.2} dB");
            assert!(db > 10.);
            // Até haver confirmação, preservar inclusive a fala antes do eco.
            assert_eq!(&clean[..delay + 2 * FRAME], &mic[..delay + 2 * FRAME]);
        }
    }

    #[test]
    fn speech_needs_a_repeated_delay_before_subtraction() {
        // Retirar 400 ms iniciais das duas gravações. A correlação ocasional
        // entre estes falantes também produz uma projeção estável sem eco.
        let system = speech(include_bytes!("../../../prosa-local/tests/audio/fala2.wav"));
        let voice = remote();
        let system = &system[6400..70400];
        let voice = &voice[6400..70400];
        assert_eq!(process(system, voice, FRAME, false), voice);
        let mic = mix(system, voice, 960, 0.4);
        let clean = process(system, &mic, FRAME, false);
        let db = 10. * (error(&mic, voice) / error(&clean, voice)).log10();
        eprintln!("falas desde o início, redução do erro {db:.2} dB");
        assert!(db > 6.);
    }

    #[test]
    fn sustained_double_talk_then_unrelated_playback() {
        const SECOND: usize = 16_000;
        let (system, voice) = simultaneous_signals(122, 60);
        let mut mic = mix(&system, &voice, 960, 0.4);
        let cut = 120 * SECOND;
        mic[cut..].copy_from_slice(&voice[cut..]);
        for size in [320, 800] {
            let clean = process(&system, &mic, size, false);
            for span in [0..60 * SECOND, 60 * SECOND..61 * SECOND, 61 * SECOND..cut] {
                let before = error(&mic[span.clone()], &voice[span.clone()]);
                let after = error(&clean[span.clone()], &voice[span.clone()]);
                let db = 10. * (before / after).log10();
                eprintln!("bloco {size}, {span:?}, redução do erro {db:.2} dB");
                assert!(db > 10.);
            }
            assert_eq!(&clean[cut..], &voice[cut..]);
        }
    }
}
