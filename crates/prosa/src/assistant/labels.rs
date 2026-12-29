//! A correção é local à transcrição. Não altera os grupos acústicos.
use super::*;

impl Session {
    pub(super) fn set_voice(&mut self, line: usize, voice: usize) -> Result<(), String> {
        if self.view.phase != Phase::Review
            || !self.view.record.voices
            || voice > speaker::MAX_VOICES
            || self
                .content
                .lines
                .get(line)
                .is_none_or(|l| l.kind != "system")
        {
            return Err(t!("Assistente indisponível.").into());
        }
        if voice == 0 {
            self.content.speakers.remove(&line);
        } else {
            self.content.speakers.insert(line, voice);
        }
        self.changed();
        Ok(())
    }

    pub(super) fn name_voice(&mut self, voice: usize, name: &str) -> Result<(), String> {
        if self.view.phase != Phase::Review
            || !self.view.record.voices
            || !(1..=speaker::MAX_VOICES).contains(&voice)
        {
            return Err(t!("Assistente indisponível.").into());
        }
        let name = name.trim();
        if name.is_empty() {
            self.content.names.remove(&voice);
        } else {
            self.content
                .names
                .insert(voice, name.chars().take(60).collect());
        }
        self.changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_labels_survive_review_without_reordering_or_changing_speech() {
        let mut s = Session::default();
        for (at, kind) in [
            (4000, "system"),
            (500, "mic"),
            (900, "pause"),
            (1200, "system"),
        ] {
            s.content.lines.push(notes::Line {
                at,
                kind: kind.into(),
                text: at.to_string(),
            });
        }
        s.content.speakers.insert(0, 1);
        s.content.speakers.insert(3, 1);
        s.view.record.voices = true;
        assert!(s.set_voice(0, 2).is_err());
        assert!(s.name_voice(1, "X").is_err());
        s.view.phase = Phase::Review;
        s.view.record.voices = false;
        assert!(s.set_voice(0, 2).is_err());
        assert!(s.name_voice(1, "X").is_err());
        s.view.record.voices = true;
        for (line, voice) in [(1, 2), (2, 1), (4, 1), (0, 9)] {
            assert!(s.set_voice(line, voice).is_err());
        }
        assert!(s.name_voice(0, "X").is_err());
        assert!(s.name_voice(9, "X").is_err());
        assert_eq!(s.view.revision, 0);
        s.set_voice(3, 8).unwrap();
        s.name_voice(8, "  Equipe B  ").unwrap();
        s.name_voice(1, &"á".repeat(61)).unwrap();
        assert_eq!(s.view.revision, 3);
        let saved = serde_json::to_vec(&s.content).unwrap();
        s.content = serde_json::from_slice(&saved).unwrap();
        assert_eq!(s.content.speakers[&0], 1);
        assert_eq!(s.content.speakers[&3], 8);
        assert_eq!(s.content.names[&8], "Equipe B");
        assert_eq!(s.content.names[&1].chars().count(), 60);
        s.name_voice(8, " ").unwrap();
        assert!(!s.content.names.contains_key(&8));
        assert_eq!(s.content.speakers[&3], 8);
        s.set_voice(3, 0).unwrap();
        assert!(!s.content.speakers.contains_key(&3));
        assert_eq!(s.content.speakers[&0], 1);
        assert_eq!(s.content.lines[3].at, 1200);
        assert_eq!(s.content.lines[3].text, "1200");
    }
}
