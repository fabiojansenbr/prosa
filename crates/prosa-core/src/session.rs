//! Máquina de estados da gravação. Não toca em áudio, rede nem janela: recebe
//! eventos com o instante em que ocorreram e devolve o que a aplicação deve fazer.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Fala vira texto revisado no campo em foco.
    Dictate,
    /// Fala é uma instrução sobre o texto selecionado, ou uma pergunta.
    Ask,
    /// Fala vira texto em outro idioma.
    Translate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    /// Tecla pressionada: ainda pode ser um toque curto ou uma fala segurada.
    Held {
        mode: Mode,
        since: u64,
    },
    /// Gravando sem segurar tecla.
    HandsFree {
        mode: Mode,
        since: u64,
    },
    Processing {
        mode: Mode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Press(Mode),
    Release(Mode),
    /// Início e fim pelo mesmo comando (interface, Waybar ou CLI).
    Toggle(Mode),
    Cancel,
    Tick,
    /// O processamento acabou, com sucesso ou erro.
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Começa a gravar. Se já havia gravação, ela mal tinha começado (ver [`SWITCH_MS`]) e o
    /// atalho completo chegou depois: esta toma o lugar dela.
    Start(Mode),
    /// Para de gravar e processa o que foi falado.
    Finish(Mode),
    /// Para de gravar e descarta, ou aborta o processamento.
    Discard,
}

/// Só neste começo um segundo atalho ainda troca o modo; depois disso, trocar jogaria fora o
/// que já foi falado.
const SWITCH_MS: u64 = 500;

#[derive(Debug)]
pub struct Session {
    pub state: State,
    /// Atalho apertado por cima do que está segurado. Quem escuta o teclado passa a
    /// acompanhar este, então é o soltar dele que vale.
    over: Option<Mode>,
    /// Abaixo disso (ms), pressionar e soltar conta como toque.
    pub tap_ms: u64,
    pub max_ms: u64,
}

impl Session {
    pub fn new(tap_ms: u64, max_ms: u64) -> Self {
        Self {
            state: State::Idle,
            over: None,
            tap_ms,
            max_ms,
        }
    }

    pub fn handle(&mut self, event: Event, now: u64) -> Action {
        let (next, action) = match (self.state, event) {
            (State::Idle, Event::Press(mode)) => {
                (State::Held { mode, since: now }, Action::Start(mode))
            }
            (State::Idle, Event::Toggle(mode)) => {
                (State::HandsFree { mode, since: now }, Action::Start(mode))
            }
            (State::Held { mode, since }, Event::Release(m))
                if m == mode || self.over == Some(m) =>
            {
                if now.saturating_sub(since) < self.tap_ms {
                    (State::HandsFree { mode, since }, Action::None)
                } else {
                    (State::Processing { mode }, Action::Finish(mode))
                }
            }
            // "Fn" segurado virou "Fn+Space": vale o último atalho.
            (State::Held { mode, since }, Event::Press(m))
                if m != mode && now.saturating_sub(since) <= SWITCH_MS =>
            {
                (
                    State::Held {
                        mode: m,
                        since: now,
                    },
                    Action::Start(m),
                )
            }
            // O atalho principal encerra qualquer modo, mesmo com outro ainda segurado.
            (State::Held { mode, .. }, Event::Press(Mode::Dictate)) if mode != Mode::Dictate => {
                (State::Processing { mode }, Action::Finish(mode))
            }
            // Nas mãos livres, qualquer atalho de gravação encerra; o modo é o do início.
            (State::HandsFree { mode, .. }, Event::Press(_) | Event::Toggle(_))
            | (State::Held { mode, .. }, Event::Toggle(_)) => {
                (State::Processing { mode }, Action::Finish(mode))
            }
            (State::Held { mode, since } | State::HandsFree { mode, since }, Event::Tick)
                if now.saturating_sub(since) >= self.max_ms =>
            {
                (State::Processing { mode }, Action::Finish(mode))
            }
            (State::Idle, Event::Cancel) => (State::Idle, Action::None),
            (_, Event::Cancel) => (State::Idle, Action::Discard),
            (State::Processing { .. }, Event::Done) => (State::Idle, Action::None),
            // Inclui a repetição automática da tecla e o soltar tardio.
            (state, _) => (state, Action::None),
        };
        self.over = match (next, event) {
            (State::Held { mode, .. }, Event::Press(m)) if m != mode => Some(m),
            (State::Held { .. }, _) => self.over,
            _ => None,
        };
        self.state = next;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mode::*;

    fn session() -> Session {
        Session::new(300, 60_000)
    }

    #[test]
    fn hold_to_talk() {
        let mut s = session();
        assert_eq!(s.handle(Event::Press(Dictate), 0), Action::Start(Dictate));
        assert_eq!(s.handle(Event::Press(Dictate), 50), Action::None); // repetição
        assert_eq!(
            s.handle(Event::Release(Dictate), 2_000),
            Action::Finish(Dictate)
        );
        assert_eq!(s.handle(Event::Press(Dictate), 2_100), Action::None); // ocupado
        s.handle(Event::Done, 3_000);
        assert_eq!(s.state, State::Idle);
    }

    #[test]
    fn tap_starts_hands_free_and_second_tap_finishes() {
        let mut s = session();
        s.handle(Event::Press(Ask), 0);
        assert_eq!(s.handle(Event::Release(Ask), 120), Action::None);
        assert!(matches!(s.state, State::HandsFree { .. }));
        assert_eq!(s.handle(Event::Press(Ask), 5_000), Action::Finish(Ask));
        assert_eq!(s.handle(Event::Release(Ask), 5_100), Action::None);
        assert_eq!(s.state, State::Processing { mode: Ask });
    }

    #[test]
    fn releasing_another_shortcut_does_not_stop() {
        let mut s = session();
        s.handle(Event::Press(Translate), 0);
        assert_eq!(s.handle(Event::Release(Dictate), 900), Action::None);
        assert!(matches!(s.state, State::Held { .. }));
    }

    #[test]
    fn second_key_while_held_switches_mode() {
        let mut s = session();
        s.handle(Event::Press(Dictate), 0);
        assert_eq!(s.handle(Event::Press(Ask), 500), Action::Start(Ask));
        // O soltar atrasado do primeiro atalho não encerra o segundo.
        assert_eq!(s.handle(Event::Release(Dictate), 600), Action::None);
        assert_eq!(s.handle(Event::Release(Ask), 2_000), Action::Finish(Ask));
        // Encerrando pelas mãos livres, a segunda tecla não mexe no que já foi falado.
        assert_eq!(s.handle(Event::Press(Translate), 2_100), Action::None);
        assert_eq!(s.state, State::Processing { mode: Ask });
    }

    #[test]
    fn late_second_key_keeps_what_was_said() {
        let mut s = session();
        s.handle(Event::Press(Dictate), 0);
        assert_eq!(s.handle(Event::Press(Translate), 59_000), Action::None);
        // Nada mais avisa que a primeira tecla foi solta: o soltar da segunda encerra.
        assert_eq!(
            s.handle(Event::Release(Translate), 59_100),
            Action::Finish(Dictate)
        );
        s.handle(Event::Done, 60_000);
        s.handle(Event::Press(Dictate), 61_000);
        assert_eq!(s.handle(Event::Release(Translate), 63_000), Action::None);
    }

    #[test]
    fn main_shortcut_ends_any_mode() {
        for mode in [Ask, Translate] {
            let mut s = session();
            s.handle(Event::Press(mode), 0);
            assert_eq!(s.handle(Event::Press(Dictate), 501), Action::Finish(mode));
            assert_eq!(s.handle(Event::Release(mode), 600), Action::None);
            assert_eq!(s.handle(Event::Release(Dictate), 700), Action::None);

            let mut s = session();
            s.handle(Event::Toggle(mode), 0);
            assert_eq!(s.handle(Event::Press(Dictate), 100), Action::Finish(mode));
        }
    }

    #[test]
    fn cancel_discards_recording_and_processing() {
        let mut s = session();
        assert_eq!(s.handle(Event::Cancel, 0), Action::None);
        s.handle(Event::Toggle(Dictate), 0);
        assert_eq!(s.handle(Event::Cancel, 10), Action::Discard);
        s.handle(Event::Toggle(Dictate), 20);
        s.handle(Event::Toggle(Dictate), 30);
        assert_eq!(s.handle(Event::Cancel, 40), Action::Discard);
        assert_eq!(s.handle(Event::Done, 50), Action::None);
        assert_eq!(s.state, State::Idle);
    }

    #[test]
    fn time_limit_keeps_what_was_said() {
        let mut s = session();
        s.handle(Event::Toggle(Dictate), 1_000);
        assert_eq!(s.handle(Event::Tick, 60_999), Action::None);
        assert_eq!(s.handle(Event::Tick, 61_000), Action::Finish(Dictate));
    }
}
