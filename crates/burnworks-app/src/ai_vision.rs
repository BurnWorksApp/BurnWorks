//! Photo Lab's AI tools, through the service chosen for the AI chat (Settings, `prefs.ai`): the same Claude key,
//! OpenAI-style service, Ollama model or Claude Code session. Two questions are asked about a photo:
//!
//! - **Remove background**: the model traces the main subject's outline; `cutout_mask` then sharpens that edge with
//!   the photo's own colours and softens it, so it follows hair and fur better than the traced points alone.
//! - **Suggest steps**: the model chooses Photo Lab steps for the photo and the material.
//!
//! The model only sees a small JPEG of the photo and answers in words (JSON). Nothing here can change the design by
//! itself: the answer is checked, and the person sees the result before pressing Apply.

use crate::ai_chat::{AiPrefs, Http, CLAUDE_CODE};
use crate::photolab::{Img, Step};
use serde_json::{json, Value};

/// The photo is sent at most this many pixels across.
const SEND_SIDE: usize = 1024;

/// The outline of one subject: points from 0 to 1 across (x, from the left) and down (y, from the top).
pub type Poly = Vec<(f64, f64)>;

const CUTOUT_PROMPT: &str = "This photo will be engraved with a laser, without its background. Find the main subject (the people, pets or main object) and trace its outline closely, including hair, ears and fingers. Answer with JSON only, no other words: {\"polygons\": [[[x, y], [x, y], ...]]}. x and y are from 0 to 1000: x across from the left edge, y down from the top edge. Use 60 to 200 points per outline, in order round the edge. Give one outline for each separate subject (two people standing apart: two outlines).";

/// The prompt for Suggest steps: the material, and every step with its settings, as JSON examples.
fn steps_prompt(material: &str) -> String {
    let examples: Vec<Value> = Step::menu().into_iter().flat_map(|(_, s)| s).map(|s| serde_json::to_value(s).unwrap_or(Value::Null)).collect();
    format!("This photo will be engraved with a laser on {material}. Choose the image steps that will make it engrave best: usually turn it grey, fix the light, add local contrast and some sharpening, and invert it for materials where burning makes light marks (slate, anodised aluminium, glass, dark stone, black acrylic). Leave out steps that do not help. Do not dither: the laser program does that. Answer with JSON only, no other words: {{\"steps\": [ ... ], \"why\": \"one or two short sentences\"}}. Each step is one of these, with its settings changed to suit the photo:\n{}", serde_json::to_string(&examples).unwrap_or_default())
}

/// The photo as a small JPEG, ready to send.
pub fn small_jpeg(img: &Img) -> Result<Vec<u8>, String> {
    let (s, _) = img.shrink(SEND_SIDE);
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
    match &s.rgb {
        Some(c) => image::RgbImage::from_raw(s.w as u32, s.h as u32, c.clone()).ok_or("the photo could not be made smaller")?.write_with_encoder(enc),
        None => image::GrayImage::from_raw(s.w as u32, s.h as u32, s.gray.clone()).ok_or("the photo could not be made smaller")?.write_with_encoder(enc),
    }.map_err(|e| format!("the photo could not be made smaller ({e})"))?;
    Ok(out)
}

/// Asks the chosen service one question about the photo `jpeg`, and returns its words.
pub fn ask_about(p: &AiPrefs, http: &Http, jpeg: &[u8], question: &str) -> Result<String, String> {
    p.ready().map_err(|e| format!("The AI could not be asked: {e}."))?;
    if p.provider == CLAUDE_CODE { return ask_claude_code(p, jpeg, question); }
    let b64 = crate::netcam::base64(jpeg);
    let claude = p.provider == 1;
    let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
    if claude { headers.push(("x-api-key".into(), p.key.trim().into())); headers.push(("anthropic-version".into(), "2023-06-01".into())); }
    else if !p.key.trim().is_empty() { headers.push(("Authorization".into(), format!("Bearer {}", p.key.trim()))); }
    let body = if claude {
        json!({ "model": p.model.trim(), "max_tokens": 4096, "messages": [{ "role": "user", "content": [
            { "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": b64 } },
            { "type": "text", "text": question } ] }] })
    } else {
        json!({ "model": p.model.trim(), "max_tokens": 4096, "messages": [{ "role": "user", "content": [
            { "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{b64}") } },
            { "type": "text", "text": question } ] }] })
    };
    let (status, v) = http(&p.endpoint(), &headers, &body)?;
    if status != 200 {
        let said = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).unwrap_or("").chars().take(200).collect::<String>();
        let fix = match status {
            401 | 403 => "check the key in the AI chat set-up".to_string(),
            404 => format!("check the model name ({}) and the address in the AI chat set-up", p.model),
            400 => "choose a model that can see pictures in the AI chat set-up (for Ollama, a vision model such as llava or llama3.2-vision)".into(),
            429 => "wait a minute and try again".into(),
            _ => "try again in a little while".into(),
        };
        return Err(format!("The AI service answered {status}{}. How to fix it: {fix}.", if said.is_empty() { String::new() } else { format!(" ({said})") }));
    }
    let text = if claude { v["content"].as_array().map(|c| c.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default() }
        else { v["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string() };
    if text.trim().is_empty() { return Err("The AI gave no answer. How to fix it: try again, or choose a model that can see pictures.".into()); }
    Ok(text)
}

/// Claude Code (your own session's sign-in): the photo goes in a file, and Claude Code is asked once, reading only
/// that picture.
fn ask_claude_code(p: &AiPrefs, jpeg: &[u8], question: &str) -> Result<String, String> {
    let claude = crate::chat_link::find_claude_at(&p.claude_path).ok_or("Claude Code was not found on this PC. How to fix it: open Set up in the AI chat and choose Claude Code.")?;
    let dir = crate::data_dir().ok_or("BurnWorks has no settings folder on this PC.")?.join("photo-lab");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make the folder {}: {e}", dir.display()))?;
    let pic = dir.join("photo.jpg");
    std::fs::write(&pic, jpeg).map_err(|e| format!("Could not write {}: {e}", pic.display()))?;
    let prompt = format!("Look at the picture {} (read it with your Read tool). {question}", pic.display());
    let mut c = std::process::Command::new(claude);
    c.args(["-p", "--output-format", "text", "--allowedTools", "Read", "--tools", "Read"]).arg(prompt).current_dir(&dir);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
    let out = c.output().map_err(|e| format!("Claude Code could not be started ({e})."))?;
    let _ = std::fs::remove_file(&pic);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() || text.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr).lines().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim().chars().take(200).collect::<String>();
        return Err(format!("Claude Code did not answer ({err}). How to fix it: open Claude Code once and sign in, then try again."));
    }
    Ok(text)
}

/// The first JSON object in the model's words (it may wrap it in other words or a code block).
fn json_in(text: &str) -> Result<Value, String> {
    let (a, b) = (text.find('{'), text.rfind('}'));
    let (Some(a), Some(b)) = (a, b) else { return Err("The AI's answer had no outline in it. How to fix it: try again.".into()) };
    serde_json::from_str(&text[a..=b]).map_err(|_| "The AI's answer could not be read. How to fix it: try again.".into())
}

/// The subject outlines in the model's answer, checked: points 0 to 1, at least 3 a outline, at most 50 outlines.
pub fn read_polygons(text: &str) -> Result<Vec<Poly>, String> {
    let v = json_in(text)?;
    let polys = v["polygons"].as_array().ok_or("The AI's answer had no outline in it. How to fix it: try again.")?;
    let mut out = vec![];
    for p in polys.iter().take(50) {
        let pts: Poly = p.as_array().map(|a| a.iter().filter_map(|q| Some(((q.get(0)?.as_f64()? / 1000.0).clamp(0.0, 1.0), (q.get(1)?.as_f64()? / 1000.0).clamp(0.0, 1.0)))).collect()).unwrap_or_default();
        if pts.len() >= 3 && area(&pts) > 1e-4 { out.push(pts); }
    }
    if out.is_empty() { return Err("The AI did not find a subject to keep. How to fix it: try again, or use the Magic Wand.".into()); }
    Ok(out)
}

/// The steps in the model's answer that BurnWorks knows, and its reason. Unknown steps are left out.
pub fn read_steps(text: &str) -> Result<(Vec<Step>, String), String> {
    let v = json_in(text)?;
    let steps: Vec<Step> = v["steps"].as_array().map(|a| a.iter().filter_map(|s| serde_json::from_value::<Step>(s.clone()).ok()).take(30).collect()).unwrap_or_default();
    if steps.is_empty() { return Err("The AI suggested no steps BurnWorks knows. How to fix it: try again, or choose a material preset.".into()); }
    // Remove background needs its own outline, which this answer does not give.
    let steps = steps.into_iter().filter(|s| !matches!(s, Step::AiCutout { .. })).collect();
    Ok((steps, v["why"].as_str().unwrap_or("").chars().take(400).collect()))
}

/// Asks for the subject outlines of `img`.
pub fn cutout(p: &AiPrefs, http: &Http, img: &Img) -> Result<Vec<Poly>, String> {
    let jpg = small_jpeg(img)?;
    read_polygons(&ask_about(p, http, &jpg, CUTOUT_PROMPT)?)
}

/// Asks for Photo Lab steps for `img` on `material`.
pub fn suggest(p: &AiPrefs, http: &Http, img: &Img, material: &str) -> Result<(Vec<Step>, String), String> {
    let jpg = small_jpeg(img)?;
    read_steps(&ask_about(p, http, &jpg, &steps_prompt(material))?)
}

fn area(p: &[(f64, f64)]) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>().abs() / 2.0 }

/// How much of each pixel to keep (0 to 1) for the outlines `polys` (0 to 1 across and down). With `refine`, pixels
/// near the traced edge go to whichever side their colour is nearer, comparing with the sure parts close by; then
/// the edge is softened by `feather` pixels.
pub fn cutout_mask(img: &Img, polys: &[Poly], refine: bool, feather: f64) -> Vec<f32> {
    let (w, h) = (img.w, img.h);
    let mut m = vec![0f32; w * h];
    // Inside any outline (even-odd within each, joined across outlines), one row at a time.
    for y in 0..h {
        let fy = (y as f64 + 0.5) / h as f64;
        for p in polys {
            let mut xs: Vec<f64> = vec![];
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.1 <= fy) != (b.1 <= fy) { xs.push(a.0 + (fy - a.1) / (b.1 - a.1) * (b.0 - a.0)); }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x0 = ((pair[0] * w as f64) - 0.5).ceil().max(0.0) as isize;
                let x1 = (((pair[1] * w as f64) - 0.5).floor() as isize).min(w as isize - 1);
                for x in x0..=x1 { m[y * w + x as usize] = 1.0; }
            }
        }
    }
    if refine {
        // The band either side of the traced edge where the AI's points may be off: about 2% of the picture.
        let band = ((w.min(h) as f64 * 0.02).round() as usize).clamp(2, 60);
        let inside: Vec<f64> = m.iter().map(|&v| v as f64).collect();
        let near_in = erode(&inside, w, h, band);
        let near_out: Vec<f64> = dilate(&inside, w, h, band).iter().map(|v| 1.0 - v).collect();
        // Local average colour of the sure-inside and sure-outside parts, in a window a little wider than the band.
        let r = band * 2;
        let chans: Vec<Vec<f64>> = match &img.rgb { Some(c) => (0..3).map(|k| c.iter().skip(k).step_by(3).map(|&v| v as f64).collect()).collect(), None => vec![img.gray.iter().map(|&v| v as f64).collect()] };
        let box_sum = |v: &[f64]| -> Vec<f64> { box_mean(v, w, h, r) };
        let (cin, cout) = (box_sum(&near_in), box_sum(&near_out));
        let means: Vec<(Vec<f64>, Vec<f64>)> = chans.iter().map(|ch| {
            let a: Vec<f64> = ch.iter().zip(&near_in).map(|(v, k)| v * k).collect();
            let b: Vec<f64> = ch.iter().zip(&near_out).map(|(v, k)| v * k).collect();
            (box_sum(&a), box_sum(&b))
        }).collect();
        for i in 0..w * h {
            // Only the band: pixels neither surely in nor surely out.
            if near_in[i] > 0.5 || near_out[i] > 0.5 || cin[i] < 1e-6 || cout[i] < 1e-6 { continue; }
            let (mut di, mut dout) = (0.0, 0.0);
            for (k, (a, b)) in means.iter().enumerate() {
                let v = chans[k][i];
                di += (v - a[i] / cin[i]).powi(2);
                dout += (v - b[i] / cout[i]).powi(2);
            }
            m[i] = if di <= dout { 1.0 } else { 0.0 };
        }
    }
    if feather > 0.0 {
        let f: Vec<f32> = m.clone();
        m = burnworks_job::picture::blur(&f, w, h, ((feather * 0.6).round() as usize).clamp(1, 200));
    }
    m
}

fn box_mean(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> {
    let f: Vec<f32> = v.iter().map(|&x| x as f32).collect();
    // One pass of the job crate's blur is three box blurs; for a plain local average that is close enough.
    burnworks_job::picture::blur(&f, w, h, (r / 2).max(1)).into_iter().map(|x| x as f64).collect()
}
fn erode(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> { extreme(v, w, h, r, false) }
fn dilate(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> { extreme(v, w, h, r, true) }
fn extreme(v: &[f64], w: usize, h: usize, r: usize, max: bool) -> Vec<f64> {
    let pick = |a: f64, b: f64| if max { a.max(b) } else { a.min(b) };
    let mut a = v.to_vec();
    let mut b = vec![0.0; v.len()];
    for y in 0..h { for x in 0..w { let mut e = a[y * w + x]; for k in x.saturating_sub(r)..=(x + r).min(w - 1) { e = pick(e, a[y * w + k]); } b[y * w + x] = e; } }
    for y in 0..h { for x in 0..w { let mut e = b[y * w + x]; for k in y.saturating_sub(r)..=(y + r).min(h - 1) { e = pick(e, b[k * w + x]); } a[y * w + x] = e; } }
    a
}
