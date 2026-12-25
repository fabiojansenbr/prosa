//! O brilho nas bordas da tela enquanto o Prosa ouve ou escreve. São quatro superfícies finas,
//! desenhadas sem o WebKit: uma página do tamanho da tela gastaria a placa que o Whisper usa.
use crate::panels::{attach_sides, layered};
use gtk::{cairo, glib, prelude::*};
use prosa_core::session::Mode;
use serde_json::Value;
use std::{
    cell::RefCell,
    f64::consts::TAU,
    time::{Duration, Instant},
};

/// Até onde a luz entra na tela, em pontos.
const DEPTH: i32 = 60;
const FRAME: Duration = Duration::from_millis(30);
const FADE: f64 = 0.18;

pub type Rgb = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pace {
    /// O microfone ainda está abrindo: falar agora é perder palavras.
    Opening,
    /// A luz acompanha a voz.
    Listening,
    /// O último minuto: ela também pulsa.
    Ending,
    /// Duas luzes correm em volta da tela.
    Working,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

struct Light {
    panes: Vec<(Side, gtk::Window, gtk::DrawingArea)>,
    colors: (Rgb, Rgb),
    pace: Pace,
    /// Volume pedido e o que está na tela, de 0 a 1.
    level: (f64, f64),
    /// Opacidade, de 0 a 1, e para onde ela vai.
    shown: (f64, bool),
    born: Instant,
    drawn: Instant,
}

thread_local! {
    static LIGHT: RefCell<Option<Light>> = const { RefCell::new(None) };
}

fn hex(color: &str) -> Option<Rgb> {
    let digits = color.strip_prefix('#').filter(|d| d.len() == 6)?;
    let part = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?].map(|v| f64::from(v) / 255.0))
}

/// Cada modo tem as suas cores: os atalhos são parecidos, e assim se vê qual deles pegou.
/// `look` é o tema em uso, como em `panels::look`.
pub fn colors(look: &Value, mode: Mode) -> (Rgb, Rgb) {
    let theme = (look["theme"] == "system").then(|| &look["system"]["colors"]);
    let pick = |names: &[&str], own: &str| {
        let found = theme.and_then(|t| names.iter().find_map(|name| hex(t[*name].as_str()?)));
        found.or_else(|| hex(own)).unwrap_or([1.0; 3])
    };
    match mode {
        Mode::Dictate => (
            pick(&["accent", "blue", "color4"], "#f4ad27"),
            pick(&["magenta", "purple", "color5"], "#ff7a59"),
        ),
        Mode::Ask => (
            pick(&["green", "color2"], "#46c08a"),
            pick(&["cyan", "color6"], "#3aa5d8"),
        ),
        Mode::Translate => (
            pick(&["orange", "yellow", "color3"], "#ff8f3f"),
            pick(&["red", "color1"], "#e2557b"),
        ),
    }
}

/// O volume como a pessoa o percebe; o mesmo `loudness` da interface.
fn loudness(rms: f32) -> f64 {
    if rms > 0.0 {
        ((20.0 * f64::from(rms).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Cor e força num ponto da volta da tela, de 0 a 1 em sentido horário.
fn at(light: &Light, turn: f64, time: f64) -> (Rgb, f64) {
    let (a, b) = light.colors;
    let color = mix(a, b, 0.5 + 0.5 * (TAU * (turn * 2.0 - time * 0.12)).sin());
    match light.pace {
        Pace::Opening => {
            let grey = color.iter().sum::<f64>() / 3.0;
            let breath = 0.5 + 0.5 * (TAU * time * 0.8).sin();
            (mix(color, [grey; 3], 0.8), 0.12 + 0.12 * breath)
        }
        Pace::Listening | Pace::Ending => {
            let wave = 0.5 + 0.5 * (TAU * (turn * 3.0 + time * 0.25)).sin();
            let force = 0.3 + 0.07 * wave + 0.27 * light.level.1;
            let pulse = 0.6 + 0.4 * (TAU * time).cos();
            let ending = light.pace == Pace::Ending;
            (color, if ending { force * pulse } else { force })
        }
        Pace::Working => {
            // Distância até a mais próxima das duas luzes, de 0 a 0,25.
            let away = ((turn - time * 0.45).rem_euclid(0.5) - 0.25).abs();
            (color, 0.14 + 0.6 * (1.0 - away / 0.25).powi(3))
        }
    }
}

fn draw(light: &Light, side: Side, area: &gtk::DrawingArea, cr: &cairo::Context) {
    let (width, height) = (
        f64::from(area.allocated_width()),
        f64::from(area.allocated_height()),
    );
    cr.set_operator(cairo::Operator::Source);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    let _ = cr.paint();
    cr.set_operator(cairo::Operator::Over);

    // Quem desligou as animações do sistema vê a luz parada, que só segue a voz.
    let moves = gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_animations());
    let time = if moves {
        light.born.elapsed().as_secs_f64()
    } else {
        0.0
    };
    let long = matches!(side, Side::Top | Side::Bottom);
    let length = if long { width } else { height };
    // Os lados se cobrem nos cantos, e a luz deles se soma ali.
    let along = if long {
        cairo::LinearGradient::new(0.0, 0.0, width, 0.0)
    } else {
        cairo::LinearGradient::new(0.0, 0.0, 0.0, height)
    };
    // Cada lado vale um quarto da volta, qualquer que seja o formato da tela.
    let turn = |x: f64| match side {
        Side::Top => x / 4.0,
        Side::Right => 0.25 + x / 4.0,
        Side::Bottom => 0.75 - x / 4.0,
        Side::Left => 1.0 - x / 4.0,
    };
    let stops = (length / 60.0).clamp(12.0, 48.0) as i32;
    for i in 0..=stops {
        let x = f64::from(i) / f64::from(stops);
        let ([r, g, b], force) = at(light, turn(x), time);
        along.add_color_stop_rgba(x, r, g, b, (force * light.shown.0).clamp(0.0, 1.0));
    }
    let reach = f64::from(DEPTH)
        * match light.pace {
            Pace::Opening => 0.45,
            Pace::Listening | Pace::Ending => 0.45 + 0.55 * light.level.1,
            Pace::Working => 0.7,
        };
    let across = match side {
        Side::Top => cairo::LinearGradient::new(0.0, 0.0, 0.0, reach),
        Side::Bottom => cairo::LinearGradient::new(0.0, height, 0.0, height - reach),
        Side::Left => cairo::LinearGradient::new(0.0, 0.0, reach, 0.0),
        Side::Right => cairo::LinearGradient::new(width, 0.0, width - reach, 0.0),
    };
    for i in 0..=8 {
        let x = f64::from(i) / 8.0;
        across.add_color_stop_rgba(x, 0.0, 0.0, 0.0, (1.0 - x).powi(2));
    }
    let _ = cr.set_source(&along);
    let _ = cr.mask(&across);
}

/// Um passo da animação. `false` quando a luz terminou de apagar.
fn step(light: &mut Light, seconds: f64) -> bool {
    // Sobe depressa com a voz e desce devagar, para não piscar entre as sílabas.
    let (wanted, now) = light.level;
    let rate = if wanted > now { 14.0 } else { 4.0 };
    light.level.1 += (wanted - now) * (seconds * rate).min(1.0);
    let (opacity, on) = &mut light.shown;
    let change = seconds / FADE;
    *opacity = (*opacity + if *on { change } else { -change }).clamp(0.0, 1.0);
    *on || *opacity > 0.0
}

fn pane(side: Side) -> Option<(Side, gtk::Window, gtk::DrawingArea)> {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let screen = WidgetExt::screen(&window)?;
    window.set_visual(Some(&screen.rgba_visual()?));
    window.set_app_paintable(true);
    window.set_decorated(false);
    window.set_accept_focus(false);
    let area = gtk::DrawingArea::new();
    area.connect_draw(move |area, cr| {
        LIGHT.with_borrow(|light| {
            if let Some(light) = light {
                draw(light, side, area, cr);
            }
        });
        glib::Propagation::Stop
    });
    window.add(&area);
    let (sides, size) = match side {
        // [cima, direita, baixo, esquerda]
        Side::Top => ([true, true, false, true], (1, DEPTH)),
        Side::Right => ([true, true, true, false], (DEPTH, 1)),
        Side::Bottom => ([false, true, true, true], (1, DEPTH)),
        Side::Left => ([true, false, true, true], (DEPTH, 1)),
    };
    window.set_size_request(size.0, size.1);
    // O Hyprland liga o Esc pela presença de `prosa-faixa`; uma basta.
    let name = if side == Side::Top {
        c"prosa-faixa"
    } else {
        c"prosa-brilho"
    };
    attach_sides(&window, name, sides);
    // Nenhum clique é da luz. A cada vez que aparece, ela é uma superfície nova, que o compositor
    // cria aceitando todos: pedir isto só uma vez valeria só para o primeiro ditado.
    window.connect_map(|window| {
        window.input_shape_combine_region(Some(&cairo::Region::create()));
    });
    Some((side, window, area))
}

fn create() -> Option<Light> {
    let sides = [Side::Top, Side::Right, Side::Bottom, Side::Left];
    let panes = sides.into_iter().map(pane).collect::<Option<Vec<_>>>()?;
    let light = Light {
        panes,
        colors: ([1.0; 3], [1.0; 3]),
        pace: Pace::Opening,
        level: (0.0, 0.0),
        shown: (0.0, false),
        born: Instant::now(),
        drawn: Instant::now(),
    };
    Some(light)
}

fn animate() {
    glib::timeout_add_local(FRAME, || {
        let (areas, alive) = LIGHT.with_borrow_mut(|light| {
            let Some(light) = light else {
                return (vec![], false);
            };
            let seconds = light.drawn.elapsed().as_secs_f64().min(0.2);
            light.drawn = Instant::now();
            let alive = step(light, seconds);
            let panes = light.panes.iter();
            (panes.map(|p| (p.1.clone(), p.2.clone())).collect(), alive)
        });
        // Fora do empréstimo: esconder uma janela pode pedir um desenho na hora.
        for (window, area) in &areas {
            if alive {
                area.queue_draw();
            } else {
                window.hide();
            }
        }
        if alive {
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
}

/// Acende. `false` se este ambiente não tem superfícies sobre a tela, e vale a cápsula.
pub fn show(colors: (Rgb, Rgb)) -> bool {
    if !layered() {
        return false;
    }
    let windows = LIGHT.with_borrow_mut(|light| {
        if light.is_none() {
            *light = create();
        }
        let light = light.as_mut()?;
        let resting = light.shown == (0.0, false);
        light.colors = colors;
        light.pace = Pace::Opening;
        light.level = (0.0, 0.0);
        light.shown.1 = true;
        if !resting {
            return Some(vec![]);
        }
        (light.born, light.drawn) = (Instant::now(), Instant::now());
        Some(light.panes.iter().map(|p| p.1.clone()).collect::<Vec<_>>())
    });
    let Some(windows) = windows else { return false };
    if !windows.is_empty() {
        windows.iter().for_each(gtk::Window::show_all);
        animate();
    }
    true
}

pub fn hear(rms: f32, open: bool, ending: bool) {
    LIGHT.with_borrow_mut(|light| {
        if let Some(light) = light.as_mut().filter(|l| l.pace != Pace::Working) {
            light.level.0 = loudness(rms);
            light.pace = match (open, ending) {
                (false, _) => Pace::Opening,
                (true, false) => Pace::Listening,
                (true, true) => Pace::Ending,
            };
        }
    });
}

pub fn work() {
    LIGHT.with_borrow_mut(|light| {
        if let Some(light) = light {
            light.pace = Pace::Working;
        }
    });
}

pub fn hide() {
    LIGHT.with_borrow_mut(|light| {
        if let Some(light) = light {
            light.shown.1 = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn light(pace: Pace) -> Light {
        Light {
            panes: vec![],
            colors: ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            pace,
            level: (0.0, 0.0),
            shown: (0.0, true),
            born: Instant::now(),
            drawn: Instant::now(),
        }
    }

    #[test]
    fn cores_seguem_o_tema_e_mudam_com_o_modo() {
        let look = json!({"theme": "system", "system": {"colors": {"accent": "#ff0000", "green": "#00ff00"}}});
        assert_eq!(colors(&look, Mode::Dictate).0, [1.0, 0.0, 0.0]);
        assert_eq!(colors(&look, Mode::Ask).0, [0.0, 1.0, 0.0]);
        // Um tema próprio não usa as cores do sistema, e sem tema valem as do Prosa.
        for look in [
            json!({"theme": "dark", "system": look["system"]}),
            json!({"theme": "system", "system": null}),
        ] {
            assert_eq!(Some(colors(&look, Mode::Dictate).0), hex("#f4ad27"));
        }
        assert_eq!(hex("#ação1"), None);
    }

    #[test]
    fn a_luz_sobe_com_a_voz_e_apaga_ao_terminar() {
        let mut l = light(Pace::Listening);
        let quiet = at(&l, 0.1, 0.0).1;
        l.level.0 = loudness(0.1);
        for _ in 0..20 {
            assert!(step(&mut l, 0.03));
        }
        assert!(at(&l, 0.1, 0.0).1 > quiet + 0.2);
        assert_eq!(l.shown.0, 1.0);
        l.shown.1 = false;
        let steps = (0..100).take_while(|_| step(&mut l, 0.03)).count();
        assert!((3..12).contains(&steps), "{steps}");
        assert_eq!((loudness(0.0), loudness(1.0)), (0.0, 1.0));
    }

    #[test]
    fn a_volta_da_tela_fecha_sem_emenda() {
        for pace in [Pace::Opening, Pace::Listening, Pace::Ending, Pace::Working] {
            let l = light(pace);
            for time in [0.0, 0.7, 3.1] {
                let (first, last) = (at(&l, 0.0, time), at(&l, 1.0, time));
                assert!((first.1 - last.1).abs() < 1e-6, "{pace:?}");
                assert!((first.0[0] - last.0[0]).abs() < 1e-6, "{pace:?}");
            }
        }
    }
}
