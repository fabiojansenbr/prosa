//! Uma permissão por abertura. Retomar nunca reativa callbacks de uma abertura antiga.
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc::{Receiver, SyncSender},
    Arc,
};

const MIC_OPEN: u8 = 0;
const MIC_MUTED: u8 = 1;
const MIC_FAILED: u8 = 2;

#[derive(Default)]
pub struct Access {
    mic: AtomicU8,
    stopped: AtomicBool,
}

impl Access {
    pub fn mute(&self) {
        // Revogar também descarta um erro que a sessão ainda não consumiu.
        self.mic.store(MIC_MUTED, Ordering::Release);
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
    }
}

type Samples = (bool, Vec<f32>);

#[derive(Clone)]
pub struct Sink {
    tx: SyncSender<Samples>,
    access: Arc<Access>,
    pub mic: bool,
    pub broken: Arc<AtomicBool>,
    pub locked: Arc<AtomicBool>,
    pub gap: Arc<AtomicBool>,
}

impl Sink {
    pub fn new(tx: SyncSender<Samples>, access: Arc<Access>) -> Self {
        Self {
            tx,
            access,
            mic: false,
            broken: Arc::default(),
            locked: Arc::default(),
            gap: Arc::default(),
        }
    }

    pub fn microphone(&self) -> Self {
        Self {
            mic: true,
            ..self.clone()
        }
    }

    fn allowed(&self, mic: bool) -> bool {
        !self.access.stopped.load(Ordering::Acquire)
            && (!mic || self.access.mic.load(Ordering::Acquire) == MIC_OPEN)
            && !self.broken.load(Ordering::Acquire)
            && !self.locked.load(Ordering::Acquire)
    }

    pub fn active(&self) -> bool {
        self.allowed(self.mic)
    }

    pub fn fail(&self) {
        if !self.active() {
            return;
        }
        if self.mic {
            // Se mute() venceu a corrida durante o callback, a falha fica sem efeito.
            let _ = self.access.mic.compare_exchange(
                MIC_OPEN,
                MIC_FAILED,
                Ordering::Release,
                Ordering::Relaxed,
            );
        } else {
            self.broken.store(true, Ordering::Release);
        }
    }

    pub fn microphone_failed(&self) -> bool {
        self.access.mic.load(Ordering::Acquire) == MIC_FAILED
            && !self.access.stopped.load(Ordering::Acquire)
    }

    pub fn push(&self, samples: Vec<f32>) {
        if self.active() && self.tx.try_send((self.mic, samples)).is_err() {
            self.gap.store(true, Ordering::Release);
        }
    }

    // Uma revogação pode ocorrer durante o callback ou entre dois blocos da mesma rodada.
    // A decisão vale para ambos os destinos, antes da gravação e do envio ao Whisper.
    pub fn pending<'a>(&'a self, rx: &'a Receiver<Samples>) -> impl Iterator<Item = Samples> + 'a {
        rx.try_iter().filter(|(mic, _)| self.allowed(*mic))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn mute_rejects_backlog_and_late_mic_but_preserves_output() {
        let (tx, rx) = mpsc::sync_channel(8);
        let access = Arc::<Access>::default();
        let sink = Sink::new(tx, access.clone());
        let mic = sink.microphone();
        mic.push(vec![1.]);
        mic.push(vec![2.]);
        sink.push(vec![3.]);
        let mut pending = sink.pending(&rx);
        let first = pending.next().unwrap();
        access.mute();
        mic.push(vec![4.]);
        assert_eq!(pending.collect::<Vec<_>>(), [(false, vec![3.])]);
        assert_eq!(first, (true, vec![1.]));
        mic.push(vec![5.]);
        assert!(rx.try_recv().is_err());
        assert!(!sink.gap.load(Ordering::Acquire));
    }

    #[test]
    fn muting_discards_both_pending_and_late_microphone_errors() {
        for error_first in [false, true] {
            let (tx, rx) = mpsc::sync_channel(8);
            let access = Arc::<Access>::default();
            let sink = Sink::new(tx, access.clone());
            let mic = sink.microphone();
            mic.push(vec![1.]);
            sink.push(vec![2.]);
            if error_first {
                mic.fail();
                assert!(sink.microphone_failed());
                assert!(!mic.active());
            }
            access.mute();
            mic.fail();
            mic.push(vec![3.]);
            sink.push(vec![4.]);
            assert!(!sink.microphone_failed());
            assert!(!sink.broken.load(Ordering::Acquire));
            assert_eq!(
                sink.pending(&rx).collect::<Vec<_>>(),
                [(false, vec![2.]), (false, vec![4.])]
            );
        }
    }

    #[test]
    fn ignoring_microphone_errors_cannot_clear_an_output_failure() {
        let (tx, rx) = mpsc::sync_channel(8);
        let access = Arc::<Access>::default();
        let sink = Sink::new(tx, access.clone());
        let mic = sink.microphone();
        sink.push(vec![1.]);
        mic.fail();
        sink.fail();
        access.mute();
        assert!(!sink.microphone_failed());
        assert!(sink.broken.load(Ordering::Acquire));
        assert_eq!(sink.pending(&rx).next(), None);
    }

    #[test]
    fn stop_failure_and_lock_revoke_both_inputs_during_drain() {
        for reason in ["stop", "broken", "locked"] {
            let (tx, rx) = mpsc::sync_channel(8);
            let access = Arc::<Access>::default();
            let sink = Sink::new(tx, access.clone());
            let mic = sink.microphone();
            sink.push(vec![1.]);
            sink.push(vec![2.]);
            mic.push(vec![3.]);
            let mut pending = sink.pending(&rx);
            assert_eq!(pending.next(), Some((false, vec![1.])));
            match reason {
                "stop" => access.stop(),
                "broken" => sink.broken.store(true, Ordering::Release),
                _ => sink.locked.store(true, Ordering::Release),
            }
            assert_eq!(pending.next(), None, "{reason}");
            sink.push(vec![4.]);
            mic.push(vec![5.]);
            assert!(rx.try_recv().is_err(), "{reason}");
        }
    }
}
