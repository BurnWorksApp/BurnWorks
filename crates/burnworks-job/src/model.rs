use burnworks_core::checker::Pt;
use burnworks_core::power::{MaxS, Power};
pub use crate::picture::{Adjust, Dither, PicSettings};

#[derive(Clone, Debug, PartialEq)]
pub struct Path { pub pts: Vec<Pt>, pub closed: bool }

/// Picture ready to burn: row 0 at the bottom, darkness 0 = leave alone, 255 = darkest.
/// The layer's picture mode turns darkness into dots or power when the job is made.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster { pub x: f64, pub y: f64, pub w_mm: f64, pub h_mm: f64, pub w: usize, pub h: usize, pub val: Vec<u8> }

#[derive(Clone, Debug, PartialEq)]
pub enum Body { Paths(Vec<Path>), Image(Raster) }

#[derive(Clone, Debug, PartialEq)]
pub struct Shape { pub body: Body, pub layer: usize, pub group: Option<u32> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grouping { AllAtOnce, Groups, Individually }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Line, Fill, OffsetFill, Image }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gaps {
    None,
    /// Cut this many mm, then skip this many.
    Perforate { cut: f64, skip: f64 },
    /// Evenly spaced bridges: how many per shape, and their length.
    Tabs { count: usize, size: f64 },
    /// Bridges about every `spacing` mm round each shape (at least one per shape), each `size` mm long.
    TabsEvery { spacing: f64, size: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub mode: Mode,
    pub output: bool,
    /// mm per minute
    pub speed: f64,
    pub power: Power,
    /// Grayscale pictures only.
    pub min_power: Power,
    pub constant_power: bool,
    pub air: bool,
    pub passes: u32,
    pub z_offset: f64,
    pub z_step: f64,
    pub interval: f64,
    pub angle: f64,
    pub angle_step: f64,
    pub bidirectional: bool,
    pub cross_hatch: bool,
    /// Fill layers: scan each separate area on its own, nearest next, instead of sweeping across the gaps.
    pub flood_fill: bool,
    /// Fill layers, Ramped edges (stamps): power rises from `ramp_min` percent at the outline to full power `ramp` mm
    /// inside it (0 mm: off).
    pub ramp: f64,
    pub ramp_min: f64,
    /// Run-up in mm, always at zero power.
    pub overscan: f64,
    /// Work the run-up out from the speed and how fast the laser speeds up; `overscan` is used when that is not known.
    pub auto_overscan: bool,
    /// Pictures burned both ways: shift the right-to-left lines this many mm to the right (-2 to 2), to line them
    /// up with the left-to-right ones. Found with a scanning offset test; 0 is off.
    pub scan_offset: f64,
    /// Pictures: the width of the burned dot (0 to 0.5 mm). Each burned stretch is shortened by half of it at each
    /// end, so dark areas do not spread. Never more than 90% of a pixel. 0 is off.
    pub dot_width: f64,
    /// Pictures: burn the rows at this angle (degrees, -90 to 90; 0 is left to right, 90 is up and down). The
    /// picture is resampled onto a turned grid with the same pixel size, so it burns the same picture.
    pub scan_angle: f64,
    /// mm, + is outward
    pub kerf: f64,
    pub gaps: Gaps,
    /// Line layers: burn this many mm past the start of each closed shape again, so the cut fully closes.
    pub overcut: f64,
    /// Line layers: start this many mm before each line, in line with its first stretch (the laser is up to
    /// speed and power when it reaches the shape). 0 is off.
    pub lead_in: f64,
    /// Line layers: carry on this many mm past the end of each line, in line with its last stretch. 0 is off.
    pub lead_out: f64,
    /// Lead-in and lead-out: turned this many degrees away from the line (-90 to 90; for closed shapes + is
    /// outside), or a quarter circle (`lead_arc`) that meets the line smoothly, on the outside.
    pub lead_angle: f64,
    pub lead_arc: bool,
    /// Tabs: none on shapes inside another shape (holes), so only the outsides of parts get bridges.
    pub tabs_skip_inner: bool,
    /// Tab Cut Power: tabs are burned at this percent of the layer's power instead of left uncut (0: left uncut).
    pub tab_power: f64,
    pub grouping: Grouping,
    pub priority: i32,
    /// Picture layers only: how shades become dots.
    pub pic: PicSettings,
}

impl Default for Layer {
    fn default() -> Self {
        Layer { name: "Layer".into(), mode: Mode::Line, output: true, speed: 1000.0, power: Power::saturating(20.0), min_power: Power::OFF, constant_power: false, air: false, passes: 1, z_offset: 0.0, z_step: 0.0, interval: 0.1, angle: 0.0, angle_step: 0.0, bidirectional: true, cross_hatch: false, flood_fill: false, ramp: 0.0, ramp_min: 0.0, overscan: 2.5, auto_overscan: false, scan_offset: 0.0, dot_width: 0.0, scan_angle: 0.0, kerf: 0.0, gaps: Gaps::None, overcut: 0.0, lead_in: 0.0, lead_out: 0.0, lead_angle: 0.0, lead_arc: false, tabs_skip_inner: false, tab_power: 0.0, grouping: Grouping::AllAtOnce, priority: 0, pic: PicSettings::default() }
    }
}

/// The longest run-up Auto gives: past this a lower speed is the better answer.
pub const MAX_AUTO_OVERSCAN: f64 = 30.0;

impl Layer {
    /// Run-up past each end of a line going along `u` (a unit direction), in mm. Auto: the distance the head needs to
    /// reach the layer speed, v^2 / 2a, and a little more. `accel`: X and Y in mm/s2, as the laser reports them.
    pub fn run_up(&self, accel: Option<[f64; 2]>, u: Pt) -> f64 {
        let Some(a) = accel.filter(|a| self.auto_overscan && a.iter().all(|v| v.is_finite() && *v > 0.0)) else { return self.overscan };
        let along = [(a[0], u.0), (a[1], u.1)].iter().filter(|x| x.1.abs() > 1e-9).map(|x| x.0 / x.1.abs()).fold(f64::INFINITY, f64::min);
        let v = self.speed / 60.0;
        (v * v / (2.0 * along) * 1.05 + 0.1).min(MAX_AUTO_OVERSCAN)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rotary {
    Off,
    /// The object turns in jaws: axis mm for one full turn, and the object's diameter.
    Chuck { axis: char, mm_per_turn: f64, diameter: f64 },
    /// The object sits on rollers: axis mm for one roller turn, and the roller's diameter.
    Roller { axis: char, mm_per_turn: f64, diameter: f64 },
}
impl Rotary {
    pub fn axis(self) -> char { match self { Rotary::Off => 'Y', Rotary::Chuck { axis, .. } | Rotary::Roller { axis, .. } => axis } }
    pub fn scale(self) -> f64 { match self { Rotary::Off => 1.0, Rotary::Chuck { mm_per_turn, diameter, .. } | Rotary::Roller { mm_per_turn, diameter, .. } => mm_per_turn / (std::f64::consts::PI * diameter) } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartFrom { Absolute, CurrentPosition(Pt), UserOrigin(Pt) }

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub max_s: MaxS,
    pub max_speed: f64,
    pub has_z: bool,
    pub min_z: f64,
    pub max_z: f64,
    /// Air assist command: 7 (M7) or 8 (M8) for lasers that switch air by command; 0 when the air pump is
    /// switched by hand (the Phecda's is a separate pump with its own dial), so no air command is sent.
    pub air_code: u8,
}

impl Machine {
    /// Starting values only, unconfirmed. The program must replace them with what the laser reports.
    pub fn phecda_10w() -> Machine {
        Machine { name: "Elegoo Phecda 10W".into(), width: 400.0, height: 400.0, max_s: MaxS::new(1000.0).unwrap(), max_speed: 6000.0, has_z: false, min_z: 0.0, max_z: 0.0, air_code: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub start: StartFrom,
    /// Job origin: 0, 0.5 or 1 across and up.
    pub anchor: Pt,
    pub rotary: Rotary,
    pub inner_first: bool,
    pub reduce_travel: bool,
    pub material: f64,
    /// Use Selection Origin: measure the job origin from this box (the selection) instead of the whole job.
    pub origin_box: Option<[f64; 4]>,
    /// How fast X and Y speed up (mm/s2), for Auto overscan. None: not known.
    pub accel: Option<[f64; 2]>,
}
impl Default for Options { fn default() -> Self { Options { start: StartFrom::Absolute, anchor: (0.0, 0.0), rotary: Rotary::Off, inner_first: true, reduce_travel: true, material: 0.0, origin_box: None, accel: None } } }
