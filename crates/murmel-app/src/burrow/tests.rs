//! The eggs in the real window, driven headless.

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;

fn window(dir: Option<std::path::PathBuf>, wgpu: bool) -> Harness<'static, MurmelApp> {
    let mut b = Harness::builder().with_size(egui::vec2(1440.0, 900.0));
    if wgpu {
        b = b.wgpu().with_render_cursor(false);
    }
    let mut h = b.build_eframe(move |cc| {
        let mut app = MurmelApp::new(cc, None).unwrap();
        app.session.config_dir = dir.clone();
        app.bridge_path = None;
        app.open_path(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-fixtures/channel/foehncraft.vtu"),
        );
        app
    });
    h.run_steps(3);
    h
}

fn labels(h: &Harness<'_, MurmelApp>) -> Vec<String> {
    h.root()
        .children_recursive()
        .flat_map(|n| {
            let a = n.accesskit_node();
            [a.label(), a.value()]
        })
        .flatten()
        .collect()
}

fn says(h: &Harness<'_, MurmelApp>, text: &str) -> bool {
    labels(h).iter().any(|l| l.contains(text))
}

fn tell_search(h: &mut Harness<'static, MurmelApp>, word: &str) {
    h.state_mut().open_palette(String::new());
    h.run_steps(2);
    for c in word.chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
    }
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

fn table<'a>(h: &'a mut Harness<'static, MurmelApp>) -> &'a mut Table {
    match h.state_mut().burrow.show.as_mut() {
        Some(Show::Ships(t)) => t,
        _ => panic!("no ships"),
    }
}

/// Invariant: a word opens its egg however it is written (capitals,
/// umlauts, spaces), only the whole word does, each word belongs to one
/// egg, and each egg has its riddle. Breaks if a part of a word opened
/// an egg while somebody searches for a command.
#[test]
fn only_the_whole_word_opens() {
    assert_eq!(Egg::of("  Schiffe  VERSENKEN "), Some(Egg::Ships));
    for no in ["", "schiffe", "ship", "slice z 0.3", "sinking ships 3"] {
        assert_eq!(Egg::of(no), None, "{no}");
    }
    let t = crate::i18n::I18n::english().unwrap();
    let mut seen = Vec::new();
    for e in Egg::ALL {
        assert!(t.has(&format!("burrow-riddle-{}", e.key())));
        for w in e.words() {
            assert_eq!(plain(w), *w, "written as `plain` writes it");
            assert!(!seen.contains(w), "{w} opens two eggs");
            seen.push(w);
        }
    }
}

/// Invariant: the word in the Search opens the game, the keys play it
/// and reach no command, the turn passes to the marmot and back, and Esc
/// brings the view back exactly as it was; the find is kept in the
/// settings folder and the word in no history. Breaks if a game key
/// moved the model behind it (X would clip it), or an egg wrote into the
/// session.
#[test]
fn a_game_leaves_the_model_alone() {
    let dir = std::env::temp_dir().join(format!("murmel-burrow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = window(Some(dir.clone()), false);
    let state = |h: &Harness<'_, MurmelApp>| {
        let s = &h.state().session;
        (s.camera.clone(), format!("{:?}", s.display.clips))
    };
    let before = state(&h);
    tell_search(&mut h, "Schiffe versenken");
    assert!(h.state().palette.is_none(), "the search closed");
    assert!(says(&h, "Sinking ships"));
    // Enter starts; then look for water with the keyboard
    h.key_press(Key::Enter);
    h.run_steps(1);
    assert_eq!(table(&mut h).game.phase, Phase::You);
    h.key_press(Key::ArrowRight);
    h.key_press(Key::ArrowDown);
    h.key_press(Key::X);
    h.key_press(Key::H);
    h.run_steps(1);
    assert_eq!(table(&mut h).cursor, Some((5, 5)));
    assert!(says(&h, "Aiming at F6: not shot at yet."));
    let water = (0..100)
        .map(|k| (k / 10, k % 10))
        .find(|&c| table(&mut h).game.marmots.ship_at(c).is_none())
        .unwrap();
    table(&mut h).cursor = Some(water);
    h.key_press(Key::Enter);
    h.run_steps(1);
    assert_eq!(table(&mut h).game.shots, 1);
    // a frame is a quarter second here: the marmot shoots until it misses
    for _ in 0..200 {
        h.run_steps(1);
        if table(&mut h).game.phase == Phase::You {
            break;
        }
    }
    assert!(table(&mut h).game.last.unwrap().by_marmot);
    assert_eq!(h.unnamed_widgets(), Vec::<String>::new());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().burrow.show.is_none());
    assert_eq!(state(&h), before);
    assert_eq!(load(Some(&dir)).found, ["ships"]);
    let history = std::fs::read_to_string(dir.join("search-history.toml")).unwrap_or_default();
    assert!(!history.to_lowercase().contains("schiffe"), "{history}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a click on a cell of the right sea shoots at that cell, a
/// click on the left one never does, and opening a file ends the game.
/// Breaks if the picture and the click disagreed in the window's own
/// coordinates (the scene's test knows no panels beside it).
#[test]
fn a_click_shoots_where_it_points() {
    let mut h = window(None, false);
    tell_search(&mut h, "sinking ships");
    h.get_by_label("Start").click();
    h.run_steps(2);
    let rect = h.state().viewport_rect;
    let click = |h: &mut Harness<'static, MurmelApp>, yours: bool, c: ships::Cell| {
        let at = table(h).place_of(rect, yours, c).unwrap();
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerMoved(at));
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(1);
        }
    };
    click(&mut h, true, (6, 6));
    assert_eq!(table(&mut h).game.shots, 0);
    let ship = table(&mut h).game.marmots.ships[0];
    for (k, c) in ship.cells().enumerate() {
        click(&mut h, false, c);
        assert_eq!(table(&mut h).game.last.unwrap().cell, c);
        assert_eq!(table(&mut h).game.shots as usize, k + 1);
    }
    assert!(table(&mut h).game.marmots.is_sunk(0));
    h.state_mut().open_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu"),
    );
    h.run_steps(2);
    assert!(h.state().burrow.show.is_none(), "work comes first");
}

/// Invariant: a click on the marmot in About tells the riddle of an egg
/// not found yet with the count, and once all are found it says so.
/// Breaks if the hunt had no beginning (the word is nowhere else).
#[test]
fn the_marmot_tells_a_riddle() {
    let mut h = window(None, false);
    h.state_mut().about_open = true;
    h.run_steps(2);
    let none = format!("0 of {} found", Egg::ALL.len());
    assert!(!says(&h, &none), "it says nothing by itself");
    h.get_by_label("The marmot").click();
    h.run_steps(2);
    assert!(says(&h, "Squared paper") && says(&h, &none));
    h.state_mut().finds().found = Egg::ALL.iter().map(|e| e.key().into()).collect();
    h.get_by_label("The marmot").click();
    h.run_steps(2);
    assert!(says(&h, "every corner of my burrow"));
}

fn hill<'a>(h: &'a mut Harness<'static, MurmelApp>) -> &'a mut jump_view::Hill {
    match h.state_mut().burrow.show.as_mut() {
        Some(Show::Jump(j)) => j,
        _ => panic!("no hill"),
    }
}

/// Invariant: the word opens the hill, Space alone takes the marmot off
/// the bar, off the table and forward in the air, letting go stands it
/// up, and a jump that was stood is kept as the best. Breaks if the held
/// key did not reach the jump (the burrow takes the key events away from
/// the commands) or a fall counted as a best.
#[test]
fn one_key_jumps_from_bergisel() {
    let dir = std::env::temp_dir().join(format!("murmel-burrow-jump-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = window(Some(dir.clone()), false);
    tell_search(&mut h, "Bergisel");
    assert!(says(&h, "The Bergisel ski jump"));
    let phase = |h: &mut Harness<'static, MurmelApp>| hill(h).jump.phase;
    assert_eq!(phase(&mut h), jump::Phase::Gate);
    h.key_down(Key::Space);
    h.run_steps(1);
    h.key_up(Key::Space);
    h.run_steps(2);
    assert_eq!(phase(&mut h), jump::Phase::InRun);
    h.key_down(Key::Space);
    for _ in 0..40 {
        h.run_steps(1);
        if phase(&mut h) == jump::Phase::Flight {
            break;
        }
    }
    let before = hill(&mut h).jump.lean;
    h.run_steps(1);
    assert!(hill(&mut h).jump.lean > before, "held: it leans forward");
    h.key_up(Key::Space);
    for _ in 0..60 {
        h.run_steps(1);
    }
    let r = hill(&mut h).jump.result.expect("it landed");
    assert_ne!(r.landing, jump::Landing::Fall);
    assert_eq!(load(Some(&dir)).best_jump, r.length);
    assert_eq!(h.unnamed_widgets(), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a visit runs over the view as it is, ends by itself or with
/// Esc, and leaves the session as it was. Breaks if a visit took the
/// viewport's place or wrote into the session (an undo step, a camera, a
/// surface built again).
#[test]
fn a_visit_passes_and_changes_nothing() {
    let mut h = window(None, false);
    let state = |h: &Harness<'static, MurmelApp>| {
        let s = &h.state().session;
        format!(
            "{:?} {} {:?}",
            s.camera, s.surface_revision, s.display.selection
        )
    };
    let before = state(&h);
    for (word, stays) in [("marmot", 8.5), ("Föhnsturm", 8.0), ("Schnee", 20.0)] {
        tell_search(&mut h, word);
        h.run_steps(3);
        assert!(h.state().burrow.show.is_none());
        let visit = h.state_mut().burrow.visit.as_mut().expect(word);
        visit.skip(4.0);
        h.run_steps(3);
        assert!(h.state().burrow.visit.is_some(), "{word}");
        h.state_mut().burrow.visit.as_mut().unwrap().skip(stays);
        h.run_steps(3);
        assert!(h.state().burrow.visit.is_none(), "{word} is over");
        assert_eq!(state(&h), before, "{word}");
        tell_search(&mut h, word);
        h.run_steps(1);
        h.key_press(Key::Escape);
        h.run_steps(2);
        assert!(h.state().burrow.visit.is_none(), "Esc ends {word}");
    }
    tell_search(&mut h, "snow");
    h.run_steps(2);
    h.state_mut().burrow.visit.as_mut().unwrap().skip(3.0);
    h.run_steps(10);
    let lies = h.state().burrow.visit.as_ref().unwrap().lies();
    assert!(lies > 20, "snow lies on the model: {lies}");
}

/// Invariant: the cow gets simpler until it is a point and starts again,
/// the air comes and goes, and its buttons are told by name. Breaks if a
/// stage had no words or no way back.
#[test]
fn the_cow_can_be_simplified() {
    let mut h = window(None, false);
    tell_search(&mut h, "Kugelförmige Kuh");
    assert!(says(&h, "A spherical cow in a vacuum"));
    for words in ["Without legs", "Head and tail", "A point mass", "Assume a"] {
        let press = if words == "Assume a" {
            "Back to nature"
        } else {
            "Simplify"
        };
        h.get_by_label(press).click();
        h.run_steps(2);
        assert!(says(&h, words), "{words}");
    }
    h.get_by_label("Let in the air").click();
    h.run_steps(2);
    assert!(says(&h, "about 103 N"));
    h.key_press(Key::Space);
    h.run_steps(2);
    assert!(says(&h, "Muuuuh!"));
    assert_eq!(h.unnamed_widgets(), Vec::<String>::new());
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().burrow.show.is_none());
}

/// Invariant: the duck sits beside the model, which stays in place, asks
/// back, and leaves when thanked. Breaks if it took the viewport or a key
/// typed to it fired a command.
#[test]
fn the_duck_listens_beside_the_model() {
    let mut h = window(None, false);
    tell_search(&mut h, "Gummiente");
    assert!(h.state().burrow.show.is_none());
    assert!(says(&h, "I know nothing about any of this"));
    let camera = h.state().session.camera.clone();
    let field = h.get_by_role(egui::accesskit::Role::MultilineTextInput);
    field.focus();
    h.run_steps(1);
    h.get_by_role(egui::accesskit::Role::MultilineTextInput)
        .type_text("the residual zzz");
    h.run_steps(2);
    h.get_by_label("Go on").click();
    h.run_steps(2);
    assert!(says(&h, "or only the residual?"));
    assert_eq!(h.state().session.camera, camera);
    assert_eq!(h.unnamed_widgets(), Vec::<String>::new());
    h.get_by_label("I found it!").click();
    h.run_steps(2);
    h.get_by_label("Thank you, duck").click();
    h.run_steps(2);
    assert!(h.state().burrow.duck.is_none());
}

/// Pictures to look at, not a check.
#[test]
#[ignore = "pictures: needs MURMEL_BURROW_OUT and a GPU or lavapipe"]
fn pictures() {
    let out = std::path::PathBuf::from(std::env::var("MURMEL_BURROW_OUT").unwrap());
    let shot = |h: &mut Harness<'static, MurmelApp>, name: &str| {
        h.render().unwrap().save(out.join(name)).unwrap();
    };
    let mut h = window(None, true);
    h.state_mut().about_open = true;
    h.run_steps(2);
    h.get_by_label("The marmot").click();
    h.run_steps(2);
    shot(&mut h, "about.png");
    h.state_mut().open_palette("schiffe versenken".into());
    h.run_steps(2);
    shot(&mut h, "search.png");
    h.key_press(Key::Enter);
    h.run_steps(3);
    shot(&mut h, "ships-setup.png");
    let now = h.state().now;
    let g = &mut table(&mut h).game;
    *g = ships::Game::new(11);
    g.start();
    let mut rng = ships::Rng::new(5);
    let mut t = now - 60.0;
    while g.shots < 34 && matches!(g.phase, Phase::You | Phase::Marmot) {
        t += 1.2;
        g.tick(t);
        if g.phase == Phase::You {
            let left = g.marmots.afloat();
            let c = ships::marmot_aims(|c| g.marmots.seen(c), &left, &mut rng).unwrap();
            g.shoot(c, t);
        }
    }
    h.run_steps(4);
    shot(&mut h, "ships-game.png");
    h.state_mut().close_egg();
    tell_search(&mut h, "bergisel");
    shot(&mut h, "jump-gate.png");
    // a robot's jump in small steps, stopped for the pictures
    let j = &mut hill(&mut h).jump;
    j.wind = 1.0;
    j.run(0.01, true);
    let step = |h: &mut Harness<'static, MurmelApp>, until: &dyn Fn(&jump::Jump) -> bool| {
        let j = &mut hill(h).jump;
        for _ in 0..4000 {
            let held = match j.phase {
                jump::Phase::InRun => j.to_edge_s() < 0.03,
                jump::Phase::Flight => (j.x < 60.0 || j.height() > 2.3) && j.lean < jump::BEST_LEAN,
                _ => false,
            };
            j.run(0.01, held);
            if until(j) {
                break;
            }
        }
        hill(h).pause();
        h.step();
    };
    step(&mut h, &|j| {
        j.phase == jump::Phase::InRun && j.to_edge_s() < 0.35
    });
    shot(&mut h, "jump-inrun.png");
    step(&mut h, &|j| j.x > 70.0);
    shot(&mut h, "jump-flight.png");
    step(&mut h, &|j| j.phase == jump::Phase::Down && j.speed() < 9.0);
    shot(&mut h, "jump-down.png");
    for (word, moments) in [
        ("marmot", vec![1.6, 4.2]),
        ("foehnsturm", vec![1.5, 0.6]),
        ("snow", vec![2.0, 1.0, 10.5]),
    ] {
        tell_search(&mut h, word);
        h.run_steps(2);
        for (k, m) in moments.into_iter().enumerate() {
            h.state_mut().burrow.visit.as_mut().unwrap().skip(m);
            for _ in 0..if word == "snow" && k == 1 { 110 } else { 1 } {
                // a slower clock: snow gathers frame by frame
                let visit = h.state_mut().burrow.visit.as_mut().unwrap();
                visit.skip(-0.17);
                h.run_steps(1);
            }
            shot(&mut h, &format!("{word}-{k}.png"));
        }
        h.state_mut().close_egg();
    }
    tell_search(&mut h, "cow");
    shot(&mut h, "cow-0.png");
    h.get_by_label("Let in the air").click();
    h.run_steps(3);
    h.get_by_label("Simplify").click();
    h.run_steps(3);
    shot(&mut h, "cow-1.png");
    h.state_mut().close_egg();
    tell_search(&mut h, "duck");
    h.run_steps(5);
    shot(&mut h, "duck.png");
}
