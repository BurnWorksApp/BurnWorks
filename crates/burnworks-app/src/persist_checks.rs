//! Everything you change is kept when BurnWorks closes and opens again. Each check uses a settings folder of its
//! own (never yours), changes something, starts a new BurnWorks (`App::default()`, as at start) and looks.

use super::*;
use crate::test_data;

/// One frame in which a mouse button is let go (that is when sizes and layer settings are saved).
fn let_go(ctx: &egui::Context, f: impl FnOnce(&egui::Context)) {
    let mut i = egui::RawInput::default();
    i.events.push(egui::Event::PointerMoved(Pos2::new(5.0, 5.0)));
    i.events.push(egui::Event::PointerButton { pos: Pos2::new(5.0, 5.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    ctx.begin_pass(i);
    f(ctx);
    let mut out = ctx.end_pass();
    out.textures_delta.clear();
}

#[test]
fn settings_are_kept_after_a_restart() {
    let _g = test_data::fresh("settings");
    let mut a = App::default();
    a.prefs.jog = 3.5; a.prefs.theme = 1; a.prefs.move_small = 0.25;
    panels::save_json("settings.json", &a.prefs);
    let b = App::default();
    assert_eq!((b.prefs.jog, b.prefs.theme, b.prefs.move_small), (3.5, 1, 0.25));
    assert_eq!(b.jog, 3.5, "and they are in use");
}

#[test]
fn one_bad_setting_does_not_lose_the_others() {
    let _g = test_data::fresh("badsetting");
    let mut p = serde_json::to_value(panels::Prefs::default()).unwrap();
    p["jog"] = serde_json::json!(3.5);
    p["theme"] = serde_json::json!(1);
    p["jog_speed"] = serde_json::json!(9_999_999.0);
    p["no_such_setting"] = serde_json::json!("x");
    panels::save_json("settings.json", &p);
    let b = App::default();
    assert_eq!((b.prefs.jog, b.prefs.theme), (3.5, 1), "the good ones are kept");
    assert_eq!(b.prefs.jog_speed, panels::Prefs::default().jog_speed, "the bad one is the usual value again");
}

#[test]
fn layer_speed_and_power_are_kept_after_a_restart() {
    let _g = test_data::fresh("layers");
    let ctx = egui::Context::default();
    let mut a = App::default();
    let before = a.ed.doc.layers.clone();
    a.ed.doc.layers[2].speed = 3300.0;
    a.ed.doc.layers[2].power = burnworks_core::power::Power::saturating(50.0);
    let_go(&ctx, |c| a.remember_layers(&before, c));
    let b = App::default();
    assert_eq!(b.ed.doc.layers[2].speed, 3300.0);
    assert_eq!(b.ed.doc.layers[2].power.percent(), 50.0);
    assert_eq!(b.ed.doc.layers[1].speed, a.ed.doc.layers[1].speed, "others as they were");
}

#[test]
fn open_panels_toolbars_and_side_width_are_kept_after_a_restart() {
    let _g = test_data::fresh("panels");
    let ctx = egui::Context::default();
    let mut a = App::default();
    let (p, t) = (a.panels.iter().position(|x| !x).unwrap(), a.bars.iter().position(|x| *x).unwrap());
    a.panels[p] = true; a.bars[t] = false;
    a.keep_open_state();
    let_go(&ctx, |c| a.keep_side_width(512.0, c));
    a.set_side_left(true);
    let b = App::default();
    assert!(b.panels[p], "the panel opened stays open");
    assert!(!b.bars[t], "the toolbar turned off stays off");
    assert_eq!(b.side_width, 512.0);
    assert!(b.side_left);
}

#[test]
fn the_window_comes_back_the_same_size_and_place() {
    let _g = test_data::fresh("window");
    let p = crate::window_place::Place { size: [1500.0, 950.0], pos: Some([40.0, 30.0]), maximized: false };
    panels::save_json(crate::window_place::FILE, &p);
    assert_eq!(crate::window_place::load(), Some(p));
    panels::save_json(crate::window_place::FILE, &crate::window_place::Place { size: [20.0, 10.0], pos: None, maximized: false });
    assert_eq!(crate::window_place::load(), None, "a window too small to use is not brought back");
}

#[test]
fn reset_to_default_puts_settings_back_and_keeps_your_things() {
    let _g = test_data::fresh("reset");
    let ctx = egui::Context::default();
    let mut a = App::default();
    a.prefs.jog = 3.5; a.prefs.ai.key = "my-key".into(); a.prefs.tool_order = vec![vec!["x".into()]]; a.prefs.main_order = vec!["Preview".into()];
    panels::save_json("settings.json", &a.prefs);
    panels::save_json("materials.json", &vec![panels::MatEntry { material: "Plywood".into(), thickness: 3.0, title: "Cut".into(), layer: serde_json::Value::Null }]);
    let (p, t) = (a.panels.iter().position(|x| !x).unwrap(), a.bars.iter().position(|x| *x).unwrap());
    a.panels[p] = true; a.bars[t] = false; a.keep_open_state();
    let_go(&ctx, |c| a.keep_side_width(512.0, c));
    let before = a.ed.doc.layers.clone();
    a.ed.doc.layers[2].speed = 3300.0;
    let_go(&ctx, |c| a.remember_layers(&before, c));
    // Help > Reset to Default, then Reset on the confirm screen.
    let_go(&ctx, |c| a.reset_all(c));
    assert_eq!(a.prefs.jog, panels::Prefs::default().jog);
    assert_eq!(a.prefs.ai.key, "my-key", "the AI set-up is kept");
    let b = App::default();
    assert_eq!(b.prefs.jog, panels::Prefs::default().jog);
    assert!(b.prefs.tool_order.is_empty() && b.prefs.main_order.is_empty());
    assert!(!b.panels[p] && b.bars[t], "panels and toolbars as usual");
    assert_eq!(feel::side_width_or_default(b.side_width), feel::SIDE_WIDTH);
    assert_ne!(b.ed.doc.layers[2].speed, 3300.0, "layers start as usual");
    assert_eq!(b.library.len(), 1, "the Material Library is kept");
    assert_eq!(b.prefs.ai.key, "my-key");
}