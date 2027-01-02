//! Flames, smoke and fog from a result's fields (`gas.set`; the
//! maintainer's card 7 of 2027-01-01: "ray traced, as the last stage").
//!
//! A gas is up to four parts, each made from one field of the result:
//! fire gives light in the colour of a glowing body at the temperature
//! there, glow gives light in a colour of your own, smoke takes light
//! away, and fog scatters it. How strong a part is at a place follows
//! from its field alone: 0 at `from`, 1 at `to`, the share between raised
//! to `power`. Nothing is added that the result does not hold.
//!
//! The light follows the model of emission, absorption and scattering (N.
//! Max, "Optical models for direct volume rendering", IEEE Transactions
//! on Visualization and Computer Graphics 1, 1995; J. T. Kajiya and
//! B. P. Von Herzen, "Ray tracing volume densities", SIGGRAPH 1984). The
//! colour of the fire is Planck's law seen with the eye of the standard
//! observer (C. Wyman, P.-P. Sloan, P. Shirley, "Simple analytic
//! approximations to the CIE XYZ color matching functions", JCGT 2 (2),
//! 2013). How it is drawn and the patent search of 2027-01-02:
//! docs/ray-tracing.md.
//!
//! The renderer samples a regular grid over the mesh's box
//! ([`crate::slice_preview::Voxels`]), cut down to where there is gas.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use murmel_mesh::Mesh;
use murmel_mesh::par;
use serde::{Deserialize, Serialize};

use crate::field::{FieldChoice, FieldSet, FieldValues, Location};
use crate::slice_preview::{Voxels, f16_bits};
use crate::theme::Rgb;

/// The id of the gas among the items.
pub const GAS: &str = "gas";

/// What a part of the gas does with light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Gives light, coloured by its temperature.
    Fire,
    /// Gives light in a colour of your own.
    Glow,
    /// Takes light away, and sends little of it on.
    Smoke,
    /// Sends light on in other directions, mostly ahead.
    Fog,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Fire, Kind::Glow, Kind::Smoke, Kind::Fog];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Fire => "fire",
            Kind::Glow => "glow",
            Kind::Smoke => "smoke",
            Kind::Fog => "fog",
        }
    }

    /// Whether it gives light of its own.
    pub fn shines(self) -> bool {
        matches!(self, Kind::Fire | Kind::Glow)
    }

    /// The mean cosine of the angle light is sent on by: fog's drops
    /// send it ahead, smoke's fine soot nearly every way.
    fn ahead(self) -> f32 {
        match self {
            Kind::Fog => 0.7,
            _ => 0.2,
        }
    }
}

/// One part of the gas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The field it is made from, and where it is absent and full.
    pub field: FieldChoice,
    pub from: f64,
    pub to: f64,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// How steeply it grows from `from` to `to`: above 1 it gathers near
    /// `to`.
    pub power: f64,
    /// Fire and glow: how much light a tenth of the model's longest side
    /// gives where the part is full, 1 a white sheet of paper's. Smoke
    /// and fog: how dense it is, 1 where a tenth of the longest side
    /// lets 37 % of the light through.
    pub amount: f64,
    /// Glow's light, smoke's own colour, fog's. Fire has the colour of
    /// its temperature.
    pub color: Rgb,
    /// Fire: the temperature (K) it is coloured by, when `field` is
    /// another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<String>,
}

fn yes() -> bool {
    true
}

/// How fine the grid is the gas is drawn from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    /// About 2 million grid cells over the mesh's box.
    #[default]
    Normal,
    /// About 12 million.
    Fine,
}

impl Detail {
    pub const ALL: [Detail; 2] = [Detail::Normal, Detail::Fine];

    pub fn key(self) -> &'static str {
        match self {
            Detail::Normal => "normal",
            Detail::Fine => "fine",
        }
    }

    pub(crate) fn voxels(self) -> usize {
        match self {
            Detail::Normal => crate::slice_preview::VOXELS,
            Detail::Fine => 12 << 20,
        }
    }
}

/// The gas drawn from a result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gas {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub detail: Detail,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smoke: Option<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog: Option<Part>,
}

impl Gas {
    pub fn new(detail: Detail) -> Gas {
        Gas {
            enabled: true,
            detail,
            fire: None,
            glow: None,
            smoke: None,
            fog: None,
        }
    }

    pub fn part(&self, k: Kind) -> Option<&Part> {
        match k {
            Kind::Fire => &self.fire,
            Kind::Glow => &self.glow,
            Kind::Smoke => &self.smoke,
            Kind::Fog => &self.fog,
        }
        .as_ref()
    }

    pub fn part_mut(&mut self, k: Kind) -> &mut Option<Part> {
        match k {
            Kind::Fire => &mut self.fire,
            Kind::Glow => &mut self.glow,
            Kind::Smoke => &mut self.smoke,
            Kind::Fog => &mut self.fog,
        }
    }

    /// The parts there are, hidden ones too.
    pub fn parts(&self) -> impl Iterator<Item = (Kind, &Part)> {
        Kind::ALL
            .into_iter()
            .filter_map(|k| self.part(k).map(|p| (k, p)))
    }

    /// Whether anything of it is drawn.
    pub fn shown(&self) -> bool {
        self.enabled && self.parts().any(|(_, p)| p.enabled)
    }
}

/// What new parts start with (the savable defaults, `[defaults.gas]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Start {
    pub detail: Detail,
    pub fire_brightness: f64,
    pub fire_power: f64,
    pub glow_brightness: f64,
    pub glow_power: f64,
    pub glow_color: Rgb,
    pub smoke_density: f64,
    pub smoke_power: f64,
    pub smoke_color: Rgb,
    pub fog_density: f64,
    pub fog_power: f64,
    pub fog_color: Rgb,
}

impl Default for Start {
    fn default() -> Self {
        Start {
            detail: Detail::Normal,
            fire_brightness: 4.0,
            fire_power: 2.0,
            glow_brightness: 2.0,
            glow_power: 1.0,
            glow_color: Rgb([90, 160, 255]),
            smoke_density: 2.0,
            smoke_power: 1.0,
            smoke_color: Rgb([90, 88, 86]),
            fog_density: 1.0,
            fog_power: 1.0,
            fog_color: Rgb([255, 255, 255]),
        }
    }
}

impl Start {
    /// The keys, in the order of the window.
    pub const KEYS: [&'static str; 12] = [
        "detail",
        "fire_brightness",
        "fire_power",
        "glow_brightness",
        "glow_power",
        "glow_color",
        "smoke_density",
        "smoke_power",
        "smoke_color",
        "fog_density",
        "fog_power",
        "fog_color",
    ];

    /// What is wrong with it.
    pub fn check(&self) -> Result<(), String> {
        for k in Kind::ALL {
            let (amount, power, _) = self.of(k);
            check_numbers(amount, power)?;
        }
        Ok(())
    }

    /// The amount, the power and the colour part `k` starts with.
    pub fn of(&self, k: Kind) -> (f64, f64, Rgb) {
        match k {
            Kind::Fire => (self.fire_brightness, self.fire_power, Rgb([255, 170, 90])),
            Kind::Glow => (self.glow_brightness, self.glow_power, self.glow_color),
            Kind::Smoke => (self.smoke_density, self.smoke_power, self.smoke_color),
            Kind::Fog => (self.fog_density, self.fog_power, self.fog_color),
        }
    }
}

/// The most a part may be amplified by.
pub const MOST: f64 = 1000.0;
/// The powers a part may have.
pub const POWERS: std::ops::RangeInclusive<f64> = 0.1..=10.0;

fn check_numbers(amount: f64, power: f64) -> Result<(), String> {
    if !(amount > 0.0 && amount <= MOST) {
        return Err(format!(
            "the brightness or density {amount} is not above 0 and up to {MOST}"
        ));
    }
    if !POWERS.contains(&power) {
        return Err(format!(
            "the power {power} is outside {} to {}",
            POWERS.start(),
            POWERS.end()
        ));
    }
    Ok(())
}

impl Part {
    /// What is wrong with its numbers.
    pub fn check(&self) -> Result<(), String> {
        if !(self.from.is_finite() && self.to.is_finite()) || self.from == self.to {
            return Err(format!(
                "from {} to {} is no range: give two different numbers",
                self.from, self.to
            ));
        }
        check_numbers(self.amount, self.power)
    }

    /// How strong it is where its field has the value `v`, 0 to 1.
    pub fn strength(&self, v: f64) -> f64 {
        if !v.is_finite() {
            return 0.0;
        }
        ((v - self.from) / (self.to - self.from))
            .clamp(0.0, 1.0)
            .powf(self.power)
    }
}

/// Fields that hold the temperature, and that hold what `k` is made of.
fn names(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Fire => &["temperature", "t", "temp"],
        Kind::Glow => &["heat_release_rate", "heat_release", "qdot", "hrr"],
        Kind::Smoke => &[
            "soot",
            "y_soot",
            "soot_mass_fraction",
            "soot_volume_fraction",
            "smoke",
        ],
        Kind::Fog => &["fog", "mist", "y_fog", "liquid_water", "steam"],
    }
}

/// Whether field `name` of `set` can be a part, or a temperature with
/// `scalar`.
pub fn usable(set: &FieldSet, name: &str, scalar: bool) -> bool {
    set.get(name)
        .is_some_and(|f| f.location != Location::Boundary && (!scalar || f.components == 1))
}

/// The field of `set` part `k` is made from when none is named.
pub fn find_field(set: &FieldSet, k: Kind) -> Option<String> {
    names(k).iter().find_map(|n| {
        set.names()
            .into_iter()
            .find(|f| f.to_lowercase() == *n && usable(set, f, true))
            .map(str::to_string)
    })
}

/// Where a part made from values between `lo` and `hi` starts and is
/// full, when nothing else is said: fire where a gas begins to glow
/// brightly (1300 K), if it gets well above, the others over all values.
pub fn range(k: Kind, lo: f64, hi: f64) -> (f64, f64) {
    let (lo, hi) = if hi > lo { (lo, hi) } else { (lo, lo + 1.0) };
    match k {
        Kind::Fire if hi > 1500.0 && lo < 1300.0 => (1300.0, hi),
        Kind::Fire => (0.5 * (lo + hi), hi),
        _ => (lo, hi),
    }
}

/// The gas on its grid, as the renderer takes it: by grid cell (x
/// fastest), half floats.
#[derive(Debug, PartialEq)]
pub struct GasGrid {
    /// Names this grid (a renderer uploads each once).
    pub id: u64,
    pub dims: [u32; 3],
    /// Where grid cell (0, 0, 0) starts and the size of a grid cell,
    /// relative to the surface's origin.
    pub lo: [f32; 3],
    pub side: [f32; 3],
    /// The light given (linear sRGB) as a share of `emits`, and the
    /// light lost as a share of `loses`.
    pub light: Vec<[u16; 4]>,
    /// The light sent on (linear sRGB) as a share of `loses`, and how
    /// far ahead: that share's mean times the mean cosine. Empty when
    /// nothing is sent on.
    pub sent: Vec<[u16; 4]>,
    /// The most light given and lost, each per unit of length.
    pub emits: f32,
    pub loses: f32,
}

/// What the view draws of the gas.
#[derive(Clone, Debug)]
pub struct GasDraw {
    pub grid: Arc<GasGrid>,
    /// The planes that cut it, as `dot(n, p) + d > 0` taken away.
    pub clips: Vec<[f32; 4]>,
}

/// The last grid made, with what it was made from.
#[derive(Clone, Debug, Default)]
pub(crate) struct GasSlot(Arc<Mutex<Option<Kept>>>);

#[derive(Debug)]
struct Kept {
    gas: Gas,
    origin: [f64; 3],
    /// (kept from being freed, so new values never take their address)
    values: Vec<Weak<FieldValues>>,
    grid: Option<Arc<GasGrid>>,
}

impl GasSlot {
    /// The grid of `gas` in `set`, relative to `origin`; `None` when
    /// there is no gas anywhere, or its fields are gone.
    pub(crate) fn grid(
        &self,
        mesh: &Mesh,
        set: &FieldSet,
        gas: &Gas,
        origin: [f64; 3],
    ) -> Option<Arc<GasGrid>> {
        let values = values(mesh, set, gas);
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let same = slot.as_ref().is_some_and(|k| {
            k.gas == *gas
                && k.origin == origin
                && k.values.len() == values.len()
                && (k.values.iter().zip(&values))
                    .all(|(a, b)| std::ptr::eq(a.as_ptr(), Arc::as_ptr(b)))
        });
        if !same {
            *slot = Some(Kept {
                gas: gas.clone(),
                origin,
                grid: grid(mesh, set, gas, origin).map(Arc::new),
                values: values.iter().map(Arc::downgrade).collect(),
            });
        }
        slot.as_ref()?.grid.clone()
    }
}

fn temperature(p: &Part) -> Option<FieldChoice> {
    p.temperature.as_ref().map(|n| FieldChoice {
        name: n.clone(),
        component: crate::field::Component::Magnitude,
    })
}

/// The values the drawn parts are made from.
fn values(mesh: &Mesh, set: &FieldSet, gas: &Gas) -> Vec<Arc<FieldValues>> {
    gas.parts()
        .filter(|(_, p)| p.enabled)
        .flat_map(|(_, p)| [Some(p.field.clone()), temperature(p)])
        .flatten()
        .filter_map(|c| set.values_cached(mesh, &c))
        .collect()
}

/// The longest side of the box of `mesh`.
fn longest(mesh: &Mesh) -> f64 {
    let b = mesh.bounds();
    (0..3).map(|k| b.max[k] - b.min[k]).fold(0.0, f64::max)
}

/// How deep a full part of amount `amount` lets 37 % of the light
/// through, or gives the light of white paper.
pub fn depth(mesh: &Mesh, amount: f64) -> f64 {
    0.1 * longest(mesh) / amount
}

/// A drawn part with the values of its field, and of its temperature, by
/// grid cell.
struct Source<'a> {
    kind: Kind,
    part: &'a Part,
    /// What it gives or loses per length where it is full.
    full: f64,
    color: [f32; 3],
    at: &'a [f32],
    heat: &'a [f32],
}

fn grid(mesh: &Mesh, set: &FieldSet, gas: &Gas, origin: [f64; 3]) -> Option<GasGrid> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let _phase = murmel_mesh::profile::span("gas.grid");
    if !gas.shown() || mesh.cell_count() == 0 {
        return None;
    }
    let voxels = set.voxels_of(mesh, gas.detail);
    let mut kept = Vec::new();
    for (kind, part) in gas.parts().filter(|(_, p)| p.enabled) {
        let at = set.values_cached(mesh, &part.field)?;
        let heat = match temperature(part) {
            Some(c) if kind == Kind::Fire => set.values_cached(mesh, &c)?,
            _ => at.clone(),
        };
        kept.push((kind, part, at, heat));
    }
    let smooth = |v: &Arc<FieldValues>| -> Arc<Vec<f32>> {
        v.smooth[usize::from(gas.detail == Detail::Fine)]
            .get_or_init(|| Arc::new(voxels.smooth(v, mesh, set)))
            .clone()
    };
    let grids: Vec<_> = kept
        .iter()
        .map(|(_, _, a, h)| (smooth(a), smooth(h)))
        .collect();
    let sources: Vec<Source<'_>> = kept
        .iter()
        .zip(&grids)
        .map(|((kind, part, ..), (at, heat))| Source {
            kind: *kind,
            part,
            full: 1.0 / depth(mesh, part.amount),
            color: part.color.linear(),
            at,
            heat,
        })
        .collect();
    let strong = |i: usize| {
        sources
            .iter()
            .any(|s| s.part.strength(f64::from(s.at[i])) > 1e-4)
    };
    // The part of the box that holds gas, a grid cell wider.
    let d = voxels.dims;
    let none = ([usize::MAX; 3], [0usize; 3]);
    let boxed = par::collect(d[2], 1, |r| {
        r.map(|z| {
            let (mut a, mut b) = none;
            for y in 0..d[1] {
                for x in 0..d[0] {
                    if strong((z * d[1] + y) * d[0] + x) {
                        for (k, v) in [x, y, z].into_iter().enumerate() {
                            a[k] = a[k].min(v);
                            b[k] = b[k].max(v);
                        }
                    }
                }
            }
            (a, b)
        })
        .collect()
    });
    let (a, b) = boxed.into_iter().fold(none, |(a, b), (c, e)| {
        (
            std::array::from_fn(|k| a[k].min(c[k])),
            std::array::from_fn(|k| b[k].max(e[k])),
        )
    });
    if a[0] == usize::MAX {
        return None;
    }
    let a = a.map(|x| x.saturating_sub(1));
    let b: [usize; 3] = std::array::from_fn(|k| (b[k] + 1).min(d[k] - 1));
    let n: [usize; 3] = std::array::from_fn(|k| b[k] - a[k] + 1);
    // What the gas does at each of them, per unit of length.
    let glowing = glowing();
    let all: Vec<([f32; 4], [f32; 4])> = par::collect(n[0] * n[1] * n[2], 1 << 14, |r| {
        r.map(|i| {
            let (x, y, z) = (i % n[0], (i / n[0]) % n[1], i / (n[0] * n[1]));
            let i = ((z + a[2]) * d[1] + y + a[1]) * d[0] + x + a[0];
            let (mut light, mut sent) = ([0.0f32; 4], [0.0f32; 4]);
            for s in &sources {
                let much = (s.part.strength(f64::from(s.at[i])) * s.full) as f32;
                if much <= 0.0 {
                    continue;
                }
                let color = match s.kind {
                    Kind::Fire => hue(glowing, s.heat[i]),
                    _ => s.color,
                };
                if s.kind.shines() {
                    for k in 0..3 {
                        light[k] += much * color[k];
                    }
                } else {
                    light[3] += much;
                    for k in 0..3 {
                        sent[k] += much * color[k];
                    }
                    let mean = (color[0] + color[1] + color[2]) / 3.0;
                    sent[3] += much * mean * s.kind.ahead();
                }
            }
            (light, sent)
        })
        .collect()
    });
    let (emits, loses) = all.iter().fold((0.0f32, 0.0f32), |(e, l), (v, _)| {
        (e.max(v[0]).max(v[1]).max(v[2]), l.max(v[3]))
    });
    let share = |v: f32, of: f32| f16_bits(if of > 0.0 { v / of } else { 0.0 });
    let light = par::collect(all.len(), 1 << 15, |r| {
        all[r]
            .iter()
            .map(|(v, _)| {
                [
                    share(v[0], emits),
                    share(v[1], emits),
                    share(v[2], emits),
                    share(v[3], loses),
                ]
            })
            .collect()
    });
    let sent = if loses > 0.0 {
        par::collect(all.len(), 1 << 15, |r| {
            all[r]
                .iter()
                .map(|(_, v)| v.map(|x| share(x, loses)))
                .collect()
        })
    } else {
        Vec::new()
    };
    Some(GasGrid {
        id: NEXT.fetch_add(1, Ordering::Relaxed),
        dims: n.map(|x| x as u32),
        lo: std::array::from_fn(|k| {
            (voxels.lo[k] + a[k] as f64 * voxels.side[k] - origin[k]) as f32
        }),
        side: voxels.side.map(|s| s as f32),
        light,
        sent,
        emits,
        loses,
    })
}

const COLDEST: f32 = 500.0;
const KELVIN_STEP: f32 = 10.0;

/// The hues of glowing bodies from [`COLDEST`] on, a step of
/// [`KELVIN_STEP`] apart.
fn glowing() -> &'static [[f32; 3]] {
    static ONCE: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
    ONCE.get_or_init(|| {
        (0..=1150)
            .map(|k| black_body(f64::from(COLDEST) + f64::from(KELVIN_STEP) * f64::from(k)))
            .collect()
    })
}

fn hue(table: &[[f32; 3]], t: f32) -> [f32; 3] {
    let last = table.len() - 1;
    let x = if t.is_finite() {
        ((t - COLDEST) / KELVIN_STEP).clamp(0.0, last as f32)
    } else {
        0.0
    };
    let i = (x as usize).min(last - 1);
    let f = x - i as f32;
    std::array::from_fn(|k| table[i][k] * (1.0 - f) + table[i + 1][k] * f)
}

/// The hue of a glowing body at `t` kelvin in linear sRGB, its largest
/// channel 1: Planck's law under the colour matching functions of Wyman,
/// Sloan and Shirley 2013 (the fit with several lobes). What sRGB cannot
/// show is cut off.
pub fn black_body(t: f64) -> [f32; 3] {
    let lobe = |l: f64, mid: f64, below: f64, above: f64| {
        let x = (l - mid) * if l < mid { below } else { above };
        (-0.5 * x * x).exp()
    };
    let mut xyz = [0.0f64; 3];
    for k in 0..=90 {
        let l = 380.0 + 5.0 * f64::from(k);
        let m = l * 1e-9;
        // (the constant before it drops out)
        let light = (1.438_776_9e-2 / (560e-9 * t) - 1.438_776_9e-2 / (m * t)).exp()
            / (m * 1e6).powi(5)
            / (1.0 - (-1.438_776_9e-2 / (m * t)).exp());
        xyz[0] += light
            * (0.362 * lobe(l, 442.0, 0.0624, 0.0374) + 1.056 * lobe(l, 599.8, 0.0264, 0.0323)
                - 0.065 * lobe(l, 501.1, 0.0490, 0.0382));
        xyz[1] += light
            * (0.821 * lobe(l, 568.8, 0.0213, 0.0247) + 0.286 * lobe(l, 530.9, 0.0613, 0.0322));
        xyz[2] += light
            * (1.217 * lobe(l, 437.0, 0.0845, 0.0278) + 0.681 * lobe(l, 459.0, 0.0385, 0.0725));
    }
    let [x, y, z] = xyz;
    let rgb = [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266_0 * x + 1.876_010_8 * y + 0.041_556_0 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
    .map(|c| c.max(0.0));
    let most = rgb[0].max(rgb[1]).max(rgb[2]).max(f64::MIN_POSITIVE);
    rgb.map(|c| (c / most) as f32)
}

impl Voxels {
    /// The values smooth colours show at the centre of each grid cell;
    /// NaN where there is none.
    pub(crate) fn smooth(&self, values: &FieldValues, mesh: &Mesh, set: &FieldSet) -> Vec<f32> {
        self.smooth_values(values, mesh, set, |v| v as f32)
    }
}

#[cfg(test)]
#[path = "gas_tests.rs"]
mod tests;
