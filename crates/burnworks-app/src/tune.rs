//! A short tune played by the motors when a job finishes (optional, ticked in the Start window).
//!
//! A stepper motor hums at the rate it steps, so a move at the right speed for the right time is a note:
//! pitch (Hz) = steps per mm x speed in mm per second. The head moves back and forth along X with the laser off,
//! a few millimetres each note, never closer than 5 mm to the bed's edges. Every tune is 15 seconds or less.
//! STOP ends it at once, like anything else the laser is doing.
//!
//! The built-in tunes are all old enough to be free for anyone to use.
//!
//! Writing a tune: notes separated by spaces. A note is a letter A to G, then # (sharp) or b (flat) if needed,
//! then the octave 2 to 6 (C4 is middle C), then /length: /1 whole, /2 half, /4 quarter (the default), /8 eighth,
//! /16 sixteenth, /12 a triplet eighth; a dot after the length makes it half as long again. R is a rest.
//! T and a number sets the speed in beats per minute (T120 is the default). Example: `T100 C4/8 E4/8 G4/4 R/8 C5/2.`

/// Longest a tune may play.
pub const MAX_SECONDS: f64 = 15.0;

/// The built-in tunes: (name, notes).
pub const TUNES: [(&str, &str); 10] = [
    ("Mars rhythm (Holst, 1914)", "T150 G3/12 G3/12 G3/12 G3/4 G3/4 G3/8 G3/8 G3/4 G3/12 G3/12 G3/12 G3/4 G3/4 G3/8 G3/8 G3/4 G4/12 G4/12 G4/12 G4/4 G4/4 G4/8 G4/8 G4/4 G3/12 G3/12 G3/12 G3/4 G3/4 G3/8 G3/8 G3/4 G3/2"),
    ("Toccata in D minor, opening (Bach)", "T70 A5/16 G5/16 A5/2 R/8 G5/32 F5/32 E5/32 D5/32 C#5/4 D5/2 R/4 A4/16 G4/16 A4/2 R/8 E4/8 F4/8 C#4/8 D4/2"),
    ("Funeral March (Chopin)", "T60 Bb3/4 Bb3/8. Bb3/16 Bb3/4 R/4 Db4/8. C4/16 C4/8. Bb3/16 Bb3/8. A3/16 Bb3/2"),
    ("In the Hall of the Mountain King (Grieg)", "T140 B3/8 C#4/8 D4/8 E4/8 F#4/8 D4/8 F#4/4 F4/8 C#4/8 F4/4 E4/8 C4/8 E4/4 B3/8 C#4/8 D4/8 E4/8 F#4/8 D4/8 F#4/8 B4/8 A4/8 F#4/8 D4/8 F#4/8 A4/2"),
    ("William Tell gallop (Rossini)", "T150 G4/16 G4/16 G4/8 G4/16 G4/16 G4/8 G4/16 G4/16 C5/8 D5/8 E5/8 G4/16 G4/16 G4/8 G4/16 G4/16 G4/8 G4/16 G4/16 C5/8 E5/8 D5/8 G4/16 G4/16 G4/8 G4/16 G4/16 G4/8 G4/16 G4/16 C5/8 D5/8 E5/8 C5/8 E5/8 G5/4"),
    ("Ode to Joy (Beethoven)", "T150 E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4. D4/8 D4/2 E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 D4. C4/8 C4/2"),
    ("Für Elise, opening (Beethoven)", "T70 E5/16 D#5/16 E5/16 D#5/16 E5/16 B4/16 D5/16 C5/16 A4/8 R/16 C4/16 E4/16 A4/16 B4/8 R/16 E4/16 G#4/16 B4/16 C5/8 R/16 E4/16 E5/16 D#5/16 E5/16 D#5/16 E5/16 B4/16 D5/16 C5/16 A4/8 R/16 C4/16 E4/16 A4/16 B4/8 R/16 E4/16 C5/16 B4/16 A4/4"),
    ("Eine kleine Nachtmusik (Mozart)", "T130 G4/4 R/8 D4/8 G4/4 R/8 D4/8 G4/8 D4/8 G4/8 B4/8 D5/4 R/4 C5/4 R/8 A4/8 C5/4 R/8 A4/8 C5/8 A4/8 F#4/8 A4/8 D4/4 R/4"),
    ("Can-can (Offenbach)", "T150 C5/4 D5/8 F5/8 E5/8 D5/8 G5/4 G5/4 G5/8 A5/8 E5/8 F5/8 D5/4 D5/4 D5/8 F5/8 E5/8 D5/8 C5/8 C6/8 B5/8 A5/8 G5/8 F5/8 E5/8 D5/8 C5/2"),
    ("Charge! (bugle call)", "T130 G4/8 C5/8 E5/8 G5/4 E5/8 G5/2"),
];

/// One note: its pitch (0 for a rest) and how long it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note { pub hz: f64, pub secs: f64 }

/// Reads a tune. Anything past 15 seconds is left off (the bool says so).
pub fn parse(text: &str) -> Result<(Vec<Note>, bool), String> {
    let (mut bpm, mut out, mut total, mut cut) = (120.0f64, Vec::new(), 0.0f64, false);
    for tok in text.split_whitespace() {
        if let Some(t) = tok.strip_prefix(['T', 't']) {
            bpm = t.parse().ok().filter(|v: &f64| (30.0..=300.0).contains(v)).ok_or(format!("'{tok}': the speed must be T30 to T300 (beats per minute)."))?;
            continue;
        }
        // E4 is a quarter note, E4. a dotted quarter, E4/8 an eighth, E4/8. a dotted eighth.
        let (pitch, len) = match tok.split_once('/') { Some(pl) => pl, None => match tok.strip_suffix('.') { Some(p) => (p, "4."), None => (tok, "4") } };
        let dotted = len.ends_with('.');
        let n: f64 = len.trim_end_matches('.').parse().ok().filter(|v: &f64| (1.0..=32.0).contains(v)).ok_or(format!("'{tok}': the length after / must be 1 to 32 (4 is a quarter note)."))?;
        let secs = 240.0 / bpm / n * if dotted { 1.5 } else { 1.0 };
        let hz = if pitch.eq_ignore_ascii_case("R") { 0.0 } else { note_hz(pitch).ok_or(format!("'{tok}' is not a note. Write a letter A to G, then # or b if needed, then the octave 2 to 6, like C4 or F#5."))? };
        if total + secs > MAX_SECONDS + 1e-9 { cut = true; break; }
        total += secs;
        out.push(Note { hz, secs });
    }
    if !out.iter().any(|n| n.hz > 0.0) { return Err("The tune has no notes.".into()); }
    Ok((out, cut))
}

/// How long the notes play, in seconds.
pub fn seconds(notes: &[Note]) -> f64 { notes.iter().map(|n| n.secs).sum() }

/// A note's pitch in Hz: A4 is 440.
fn note_hz(p: &str) -> Option<f64> {
    let mut c = p.chars();
    let semi = match c.next()?.to_ascii_uppercase() { 'C' => 0, 'D' => 2, 'E' => 4, 'F' => 5, 'G' => 7, 'A' => 9, 'B' => 11, _ => return None };
    let rest: String = c.collect();
    let (acc, oct) = if let Some(o) = rest.strip_prefix('#') { (1, o) } else if let Some(o) = rest.strip_prefix('b') { (-1, o) } else { (0, rest.as_str()) };
    let oct: i32 = oct.parse().ok().filter(|o| (2..=6).contains(o))?;
    let midi = (oct + 1) * 12 + semi + acc;
    Some(440.0 * 2f64.powf((midi as f64 - 69.0) / 12.0))
}

/// The laser-off moves that play `notes`, starting at `at` on a `bed` (mm), for a laser with `steps_per_mm` on X.
/// Each note moves back and forth along X, staying 5 mm inside the bed; a rest is a wait (G4).
pub fn gcode(notes: &[Note], steps_per_mm: f64, at: (f64, f64), bed: (f64, f64)) -> Result<Vec<String>, String> {
    const MARGIN: f64 = 5.0;
    if !(steps_per_mm.is_finite() && steps_per_mm > 0.0) { return Err("The laser has not reported its steps per mm ($100), so the notes' speeds are unknown.\n\nHow to fix it: connect the laser and wait for it to report its settings, then try again.".into()); }
    let room = bed.0 - 2.0 * MARGIN;
    if room < 20.0 { return Err("The bed is too small to play a tune on.".into()); }
    let mut x = at.0.clamp(MARGIN, bed.0 - MARGIN);
    let y = at.1.clamp(0.0, bed.1.max(0.0));
    let mut lines = vec!["M5 S0".to_string(), "G90 G21".to_string()];
    if (x - at.0).abs() > 1e-6 || (y - at.1).abs() > 1e-6 { lines.push(format!("G0 X{x:.3} Y{y:.3}")); }
    let mut dir = if x > bed.0 / 2.0 { -1.0 } else { 1.0 };
    for n in notes {
        if n.hz <= 0.0 { lines.push(format!("G4 P{:.3}", n.secs)); continue; }
        let f = n.hz / steps_per_mm * 60.0;
        let d = f / 60.0 * n.secs;
        if d > room { return Err(format!("A note of {:.0} Hz for {:.2} s would need {d:.0} mm of travel, more than the bed has.\n\nHow to fix it: use shorter or lower notes.", n.hz, n.secs)); }
        if !(MARGIN..=bed.0 - MARGIN).contains(&(x + dir * d)) { dir = -dir; }
        x += dir * d;
        lines.push(format!("G1 X{x:.3} F{f:.1}"));
        dir = -dir;
    }
    Ok(lines)
}
