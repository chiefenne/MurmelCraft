//! Schlieren and shadowgraph images of a flow result (the maintainer's
//! cards of 2026-12-09; stage 1: the image on slices, walls and 2-D
//! results; stage 2, the image along the line of sight through a 3-D
//! result, is [`crate::sight`]).
//!
//! Light that crosses a flow bends where its refractive index n changes.
//! In a gas n − 1 = K ρ (Gladstone–Dale), and in a mixture
//! n − 1 = ρ Σ Kᵢ Yᵢ over the species' mass fractions Yᵢ. A ray along the
//! light direction L turns by ε = ∫ ∇⊥n dl, the gradient across the
//! light; a schlieren system shows ε (a knife edge one component of it,
//! a colour filter its direction), a shadowgraph the change of ε across
//! the image, ∫ ∇⊥²n dl (G. S. Settles, "Schlieren and Shadowgraph
//! Techniques", Springer 2001, ch. 2 and 3; W. Merzkirch, "Flow
//! Visualization", 1987). On a plane the integral is left out: each
//! point shows its own g⊥ = ∇n − (∇n·L) L and ∇⊥²n = tr H − Lᵀ H L,
//! H the Hessian of n.
//!
//! The looks (card 3), each an intensity from 0 (black) to 1 (white):
//!
//! - exponential (J. J. Quirk and S. Karni, "On the dynamics of a
//!   shock–bubble interaction", J. Fluid Mech. 318, 1996):
//!   I = exp(−k |g⊥| / g_ref);
//! - knife edge at angle θ in the image: I = ½ + ½ tanh(k g⊥·d / g_ref),
//!   d = cos θ u + sin θ v;
//! - colour: hue the direction of g⊥ in the image, brightness
//!   1 − exp(−k |g⊥| / g_ref); the field is then the vector b ĝ⊥, so the
//!   hue is found again wherever its components are;
//! - shadowgraph: I = ½ − ½ tanh(k ∇⊥²n / s_ref) (dark before a shock,
//!   bright behind it).
//!
//! g_ref and s_ref are the 99th percentile of |g⊥| and |∇⊥²n| over the
//! cells (card 4), so a few extreme cells (a corner of a shock) do not
//! wash out the rest; they are kept at least a thousandth of the
//! largest, so a field calm but for one shock still has a scale. The
//! gradients are the least-squares cell gradients of [`crate::gradient`],
//! the Hessian the gradients of those.
//!
//! n comes from the density (card 2), else from the temperature at
//! constant pressure (ρ = p₀ / (R T), a low-Mach flow), else from a
//! field named for it, taken as it is. The image is a field made from the
//! result's fields ([`crate::derive::Made::Schlieren`]), so it follows
//! the steps of a series and shows wherever fields show.

use murmel_mesh::Mesh;
use murmel_mesh::field::{Component, Field, Location};
use serde::{Deserialize, Serialize};

use crate::defaults::Kind;
use crate::derive::Refusal;
use crate::display::ColorBy;
use crate::field::{FieldChoice, FieldSet, FieldStyle, RangeMode};
use crate::session::Session;

/// The name of the field the image is.
pub const FIELD: &str = "schlieren";
/// The sensitivity k a new image starts with.
pub const DEFAULT_SENSITIVITY: f64 = 3.0;
/// The smallest and largest sensitivity.
pub const MIN_SENSITIVITY: f64 = 0.001;
pub const MAX_SENSITIVITY: f64 = 1000.0;
/// The percentile of the cells' gradients the image is scaled by.
pub const PERCENTILE: f64 = 0.99;
/// The scale is kept at least this part of the largest gradient.
const FLOOR: f64 = 1e-3;
/// Air's Gladstone–Dale constant (m³/kg), sodium D line.
pub const K_AIR: f64 = 2.263e-4;
/// The pressure of the temperature fallback (Pa) and air's gas constant
/// (J/(kg K)).
const P0: f64 = 101_325.0;
const R_AIR: f64 = 287.05;
/// The prefix of FoehnCraft's species mass fractions.
pub const SPECIES_PREFIX: &str = "Y_";

/// How the image looks (card 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// exp(−k |g⊥| / g_ref): every gradient dark, whatever its direction.
    #[default]
    Exponential,
    /// One component of the gradient, as a knife edge at an angle cuts it.
    KnifeEdge,
    /// Hue the direction of the gradient, brightness its size.
    Colour,
    /// The Laplacian across the light.
    Shadowgraph,
}

impl Look {
    pub const ALL: [Look; 4] = [
        Look::Exponential,
        Look::KnifeEdge,
        Look::Colour,
        Look::Shadowgraph,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Look::Exponential => "exponential",
            Look::KnifeEdge => "knife_edge",
            Look::Colour => "colour",
            Look::Shadowgraph => "shadowgraph",
        }
    }

    pub fn parse(s: &str) -> Option<Look> {
        Look::ALL
            .into_iter()
            .find(|l| l.key() == s || (s == "color" && *l == Look::Colour))
    }
}

/// How the image is made: its look, sensitivity and light. A session's
/// made fields keep it (`look` is what tells it from a derived
/// quantity's recipe and a formula there).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Image {
    pub look: Look,
    /// k, from [`MIN_SENSITIVITY`] to [`MAX_SENSITIVITY`].
    #[serde(default = "default_sensitivity")]
    pub sensitivity: f64,
    /// The knife edge's angle in the image (degrees): 0 shows the
    /// gradient along the image's right (a vertical edge), 90 along its
    /// up.
    #[serde(default)]
    pub angle: f64,
    /// The direction the light travels in (the view's, looking in).
    #[serde(default = "default_light")]
    pub light: [f64; 3],
    /// The image's up.
    #[serde(default = "default_up")]
    pub up: [f64; 3],
    /// The field n comes from; left out, the density, else the
    /// temperature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Show the image along the line of sight through the volume
    /// ([`crate::sight`]) instead of on the walls and slices.
    #[serde(default)]
    pub line_of_sight: bool,
}

fn default_sensitivity() -> f64 {
    DEFAULT_SENSITIVITY
}

fn default_light() -> [f64; 3] {
    [0.0, 0.0, -1.0]
}

fn default_up() -> [f64; 3] {
    [0.0, 1.0, 0.0]
}

impl Default for Image {
    fn default() -> Self {
        Image {
            look: Look::default(),
            sensitivity: DEFAULT_SENSITIVITY,
            angle: 0.0,
            light: default_light(),
            up: default_up(),
            source: None,
            line_of_sight: false,
        }
    }
}

impl Image {
    /// Whether its values make sense: why not.
    pub fn check(&self) -> Result<(), String> {
        if !(MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&self.sensitivity) {
            return Err(format!(
                "sensitivity {} is outside {MIN_SENSITIVITY} to {MAX_SENSITIVITY}",
                self.sensitivity
            ));
        }
        if !self.angle.is_finite() || self.angle.abs() > 360.0 {
            return Err(format!("angle {} is outside -360 to 360", self.angle));
        }
        if norm(self.light) < 1e-12 || !self.light.iter().all(|x| x.is_finite()) {
            return Err("the light needs a direction".into());
        }
        if !self.up.iter().all(|x| x.is_finite()) {
            return Err("the image's up needs a direction".into());
        }
        Ok(())
    }

    /// The image's frame: the light and the image's right and up.
    pub fn frame(&self) -> Frame {
        Frame::new(self.light, self.up)
    }
}

/// The light and the image's right (u) and up (v): u × v = −L, as a
/// camera looking along L sees them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub light: [f64; 3],
    pub u: [f64; 3],
    pub v: [f64; 3],
}

impl Frame {
    pub fn new(light: [f64; 3], up: [f64; 3]) -> Frame {
        let l = unit(light).unwrap_or([0.0, 0.0, -1.0]);
        let mut v = sub(up, scale(l, dot(up, l)));
        if norm(v) < 1e-9 {
            // An up along the light: the axis least along it.
            let a = l.map(f64::abs);
            let k = (0..3).min_by(|&i, &j| a[i].total_cmp(&a[j])).unwrap_or(1);
            let mut e = [0.0; 3];
            e[k] = 1.0;
            v = sub(e, scale(l, dot(e, l)));
        }
        let v = unit(v).unwrap_or([0.0, 1.0, 0.0]);
        let u = cross(l, v);
        Frame { light: l, u, v }
    }

    /// `g` without its part along the light.
    pub fn across(&self, g: [f64; 3]) -> [f64; 3] {
        sub(g, scale(self.light, dot(g, self.light)))
    }

    /// `g`'s coordinates in the image (right, up).
    pub fn image(&self, g: [f64; 3]) -> [f64; 2] {
        [dot(g, self.u), dot(g, self.v)]
    }
}

/// The light and up a new image starts with: the view's (`forward`, from
/// the eye into the scene, and `up`); on a 2-D mesh (one far thinner than
/// long) along its thin axis, from the side the view looks from, with
/// the up the axis nearest the view's.
pub fn start_light(mesh: &Mesh, forward: [f64; 3], up: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let b = mesh.bounds();
    let e: [f64; 3] = std::array::from_fn(|k| (b.max[k] - b.min[k]).max(0.0));
    let longest = e.iter().copied().fold(0.0, f64::max);
    let thin = (0..3).min_by(|&i, &j| e[i].total_cmp(&e[j])).unwrap_or(2);
    if !(longest > 0.0 && e[thin] <= 0.1 * longest) {
        return (forward, up);
    }
    let mut l = [0.0; 3];
    l[thin] = if forward[thin] > 0.0 { 1.0 } else { -1.0 };
    // The in-plane axis nearest the view's up.
    let k = (0..3)
        .filter(|&k| k != thin)
        .max_by(|&i, &j| up[i].abs().total_cmp(&up[j].abs()))
        .unwrap_or((thin + 1) % 3);
    let mut u = [0.0; 3];
    u[k] = if up[k] < 0.0 { -1.0 } else { 1.0 };
    (l, u)
}

/// Whether `mesh` is 2-D: far thinner along one axis than it is long.
pub fn is_thin(mesh: &Mesh) -> bool {
    let b = mesh.bounds();
    let e: [f64; 3] = std::array::from_fn(|k| (b.max[k] - b.min[k]).max(0.0));
    let longest = e.iter().copied().fold(0.0, f64::max);
    let thin = e.iter().copied().fold(f64::INFINITY, f64::min);
    longest > 0.0 && thin <= 0.1 * longest
}

/// A direction by its name: `x`, `-y`, `+z`.
pub fn axis(name: &str) -> Option<[f64; 3]> {
    let (sign, rest) = match name.trim().strip_prefix('-') {
        Some(r) => (-1.0, r),
        None => (1.0, name.trim().trim_start_matches('+')),
    };
    let k = match rest.to_ascii_lowercase().as_str() {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        _ => return None,
    };
    let mut a = [0.0; 3];
    a[k] = sign;
    Some(a)
}

/// What n is made from.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// The density, by Gladstone–Dale; with the species' mass fractions
    /// when the result has them (`Y_…`).
    Density { field: String, species: Vec<String> },
    /// The temperature, ρ = p₀ / (R T) at constant pressure.
    Temperature { field: String },
    /// Another field, as it is.
    Field { field: String },
}

impl Source {
    pub fn field(&self) -> &str {
        match self {
            Source::Density { field, .. }
            | Source::Temperature { field }
            | Source::Field { field } => field,
        }
    }
}

const DENSITY: [&str; 4] = ["density", "rho", "dens", "ρ"];
const TEMPERATURE: [&str; 3] = ["temperature", "t", "temp"];

/// The density field of `set`, by name: a scalar in the cells or at the
/// nodes.
pub fn find_density(set: &FieldSet) -> Option<String> {
    find(set, &DENSITY)
}

fn find(set: &FieldSet, names: &[&str]) -> Option<String> {
    set.fields()
        .iter()
        .filter(|f| usable(f))
        .find(|f| names.contains(&f.name.to_lowercase().as_str()))
        .map(|f| f.name.clone())
}

fn usable(f: &Field) -> bool {
    f.components == 1 && f.location != Location::Boundary && f.name != FIELD
}

/// What `image` makes n from in `set`: the field named, else the
/// density, else the temperature.
pub fn source(set: &FieldSet, image: &Image) -> Result<Source, Refusal> {
    let kind = |name: &str| {
        let lower = name.to_lowercase();
        if DENSITY.contains(&lower.as_str()) {
            Source::Density {
                field: name.into(),
                species: species(set),
            }
        } else if TEMPERATURE.contains(&lower.as_str()) {
            Source::Temperature { field: name.into() }
        } else {
            Source::Field { field: name.into() }
        }
    };
    if let Some(name) = &image.source {
        let Some(f) = set
            .fields()
            .iter()
            .find(|f| f.name == *name && f.location != Location::Boundary)
        else {
            return Err(Refusal::Source(format!(
                "no field {name} in the cells or at the nodes; the fields are {}",
                set.names().join(", ")
            )));
        };
        if f.components != 1 {
            return Err(Refusal::Source(format!(
                "{name} is a vector; the image is made from a scalar (density, temperature)"
            )));
        }
        if name == FIELD {
            return Err(Refusal::Source(
                "the image cannot be made from itself".into(),
            ));
        }
        return Ok(kind(name));
    }
    if let Some(d) = find(set, &DENSITY) {
        return Ok(kind(&d));
    }
    if let Some(t) = find(set, &TEMPERATURE) {
        return Ok(kind(&t));
    }
    Err(Refusal::Source(
        "the result has no density or temperature field; name the field the image is made from (source)"
            .into(),
    ))
}

/// The species' mass fraction fields of `set` (FoehnCraft's `Y_…`).
fn species(set: &FieldSet) -> Vec<String> {
    let mut out: Vec<String> = set
        .fields()
        .iter()
        .filter(|f| usable(f) && f.name.starts_with(SPECIES_PREFIX))
        .map(|f| f.name.clone())
        .collect();
    out.dedup();
    out
}

/// The Gladstone–Dale constant of species `name` (m³/kg) and whether it
/// is measured: from the refractivity at 0 °C and 1 atm for the sodium D
/// line (n − 1 over the density there), else estimated by
/// Lorentz–Lorenz from additive atomic refractions (K ≈ 1.5 R/M; within
/// about 5 % of the measured ones); `None` for a name read as no formula.
pub fn gladstone_dale(name: &str) -> Option<(f64, bool)> {
    let n = name.strip_prefix(SPECIES_PREFIX).unwrap_or(name);
    // Refractivity (n − 1) × 10⁶ at 0 °C and 1 atm, and the density
    // there (kg/m³).
    let measured: &[(&str, f64, f64)] = &[
        ("AIR", 292.6, 1.2929),
        ("N2", 298.0, 1.2506),
        ("O2", 272.0, 1.4290),
        ("H2", 139.0, 0.08988),
        ("HE", 35.0, 0.1786),
        ("AR", 281.0, 1.7837),
        ("CO2", 449.0, 1.977),
        ("CH4", 444.0, 0.7168),
    ];
    let upper = n.to_ascii_uppercase();
    if let Some((_, r, rho)) = measured.iter().find(|(s, _, _)| *s == upper) {
        return Some((r * 1e-6 / rho, true));
    }
    let atoms = formula(n)?;
    // Molar refraction (cm³/mol) and mass (g/mol) of each element.
    let (mut r, mut m) = (0.0, 0.0);
    for (e, count) in atoms {
        let (re, me) = match e {
            "H" => (1.100, 1.008),
            "C" => (2.418, 12.011),
            "N" => (2.322, 14.007),
            "O" => (2.0, 15.999),
            "F" => (0.95, 18.998),
            "S" => (7.8, 32.06),
            "Cl" => (5.967, 35.45),
            "He" => (0.52, 4.0026),
            "Ar" => (4.20, 39.948),
            _ => return None,
        };
        r += re * count as f64;
        m += me * count as f64;
    }
    (m > 0.0).then_some((1.5 * r / m * 1e-3, false))
}

/// The elements of chemical formula `name` and their counts: `CH4`,
/// `H2O2`, `NC7H16` (an isomer's `N`/`I` before `C` and a digit is left
/// out), `CH2(S)` (a state in brackets too), `AR`, `He`.
fn formula(name: &str) -> Option<Vec<(&'static str, u32)>> {
    let mut s: String = String::new();
    let mut depth = 0;
    for ch in name.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 && ch.is_ascii_alphanumeric() => s.push(ch),
            _ => {}
        }
    }
    let b = s.as_bytes();
    // n-heptane, iso-octane: NC7H16, IC8H18, N-C7H16.
    let s = if b.len() > 2
        && matches!(b[0], b'N' | b'I' | b'n' | b'i')
        && (b[1] == b'C' || b[1] == b'c')
        && b[2].is_ascii_digit()
    {
        &s[1..]
    } else {
        &s[..]
    };
    let two = ["He", "Ar", "Cl"];
    let one = ["H", "C", "N", "O", "F", "S"];
    let mut out: Vec<(&'static str, u32)> = Vec::new();
    let mut i = 0;
    let b = s.as_bytes();
    if b.is_empty() {
        return None;
    }
    while i < b.len() {
        let rest = &s[i..];
        let element = two
            .iter()
            .find(|e| rest.len() >= 2 && rest[..2].eq_ignore_ascii_case(e))
            .copied()
            .map(|e| (e, 2))
            .or_else(|| {
                one.iter()
                    .find(|e| rest[..1].eq_ignore_ascii_case(e))
                    .copied()
                    .map(|e| (e, 1))
            });
        let (e, len) = element?;
        i += len;
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let count = if i > start {
            s[start..i].parse().ok()?
        } else {
            1
        };
        match out.iter_mut().find(|(x, _)| *x == e) {
            Some((_, c)) => *c += count,
            None => out.push((e, count)),
        }
    }
    Some(out)
}

/// n − 1 where it is: the location, the values there, and the values on
/// the boundary faces when the file has them.
type Index = (Location, Vec<f64>, Option<Vec<f64>>);

/// n − 1 at each cell or node of `set` from `source`: its location, its
/// values, and its values on the boundary faces when the file has them.
pub(crate) fn index(mesh: &Mesh, set: &FieldSet, source: &Source) -> Result<Index, Refusal> {
    let pick = |name: &str| -> Result<&Field, Refusal> {
        [Location::Cell, Location::Point]
            .into_iter()
            .filter_map(|l| set.at(name, l))
            .find(|f| f.components == 1 && FieldSet::fits(f, mesh))
            .ok_or_else(|| {
                Refusal::Source(format!(
                    "{name} does not have a value for every cell or node"
                ))
            })
    };
    let f = pick(source.field())?;
    let twin = || {
        set.at(source.field(), Location::Boundary)
            .filter(|b| f.location == Location::Cell && b.components == 1)
            .filter(|b| FieldSet::fits(b, mesh))
            .map(|b| b.values.clone())
    };
    match source {
        Source::Field { .. } => Ok((f.location, f.values.clone(), twin())),
        Source::Temperature { .. } => {
            let rho = |t: f64| {
                if t > 0.0 {
                    K_AIR * P0 / (R_AIR * t)
                } else {
                    f64::NAN
                }
            };
            Ok((
                f.location,
                f.values.iter().map(|&t| rho(t)).collect(),
                twin().map(|b| b.into_iter().map(rho).collect()),
            ))
        }
        Source::Density { species, .. } => {
            // The species at the density's place, each with its K.
            let mixed: Vec<(&[f64], f64)> = species
                .iter()
                .filter_map(|s| {
                    let y = set
                        .at(s, f.location)
                        .filter(|y| y.components == 1 && y.values.len() == f.values.len())?;
                    let k = gladstone_dale(s).map_or(K_AIR, |(k, _)| k);
                    Some((y.values.as_slice(), k))
                })
                .collect();
            if mixed.is_empty() {
                return Ok((
                    f.location,
                    f.values.iter().map(|r| K_AIR * r).collect(),
                    twin().map(|b| b.into_iter().map(|r| K_AIR * r).collect()),
                ));
            }
            let values = f
                .values
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let (mut k, mut sum) = (0.0, 0.0);
                    for (y, ki) in &mixed {
                        let yi = y[i].clamp(0.0, 1.0);
                        k += ki * yi;
                        sum += yi;
                    }
                    // What the species leave is taken as air.
                    k += K_AIR * (1.0 - sum).max(0.0);
                    k * r
                })
                .collect();
            Ok((f.location, values, None))
        }
    }
}

/// The gradient in every cell of scalar field `values` at `location`
/// (least squares, [`crate::gradient`]), with its values on the boundary
/// faces when given.
pub(crate) fn gradient(
    mesh: &Mesh,
    set: &FieldSet,
    location: Location,
    values: &[f64],
    boundary: Option<&[f64]>,
) -> Vec<[f64; 3]> {
    match location {
        Location::Point => set.node_fit_gradient(mesh, values),
        _ => set.cell_gradient(mesh, values, boundary),
    }
}

/// The Hessian in every cell, Hᵢⱼ = ∂gᵢ/∂xⱼ, from the cells' gradients
/// `g`.
pub(crate) fn hessian(mesh: &Mesh, set: &FieldSet, g: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    let comps: Vec<Vec<f64>> = (0..3).map(|i| g.iter().map(|x| x[i]).collect()).collect();
    let rows = set.cell_gradients_many(mesh, &[&comps[0], &comps[1], &comps[2]]);
    (0..g.len())
        .map(|c| [0, 1, 2].map(|i| rows[i].get(c).copied().unwrap_or([0.0; 3])))
        .collect()
}

/// The `p`-th quantile of the finite values of `xs` (0 when none).
pub fn percentile(xs: impl Iterator<Item = f64>, p: f64) -> f64 {
    let mut v: Vec<f64> = xs.filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    let k = (((v.len() - 1) as f64) * p.clamp(0.0, 1.0)).round() as usize;
    let (_, x, _) = v.select_nth_unstable_by(k, f64::total_cmp);
    *x
}

/// The scale an image is drawn to: the [`PERCENTILE`] of `xs` (sizes),
/// at least a thousandth of the largest; 1 for a field without a
/// gradient.
pub(crate) fn reference(xs: &[f64]) -> f64 {
    let max = xs
        .iter()
        .copied()
        .filter(|x| x.is_finite())
        .fold(0.0, f64::max);
    let r = percentile(xs.iter().copied(), PERCENTILE).max(FLOOR * max);
    if r > 0.0 { r } else { 1.0 }
}

/// What the image of `image` is made of on a mesh: the source and the
/// scales it is drawn to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Info {
    pub source: Source,
    /// g_ref (the image's), or s_ref for the shadowgraph, in n's units
    /// per metre (per square metre).
    pub reference: f64,
}

/// The image field of `image` on `mesh` from the fields of `set`, and
/// what it was made of: a scalar intensity in every cell (0 black, 1
/// white), or for the colour look the vector b ĝ⊥.
pub fn make(mesh: &Mesh, set: &FieldSet, image: &Image) -> Result<(Field, Info), Refusal> {
    if set.is_empty() {
        return Err(Refusal::NoFields);
    }
    if set.fields().iter().any(|f| f.name == FIELD) && set.maker(FIELD).is_none() {
        return Err(Refusal::InFile(FIELD.into()));
    }
    image.check().map_err(Refusal::Source)?;
    let source = source(set, image)?;
    let (location, n, boundary) = index(mesh, set, &source)?;
    let g = gradient(mesh, set, location, &n, boundary.as_deref());
    let frame = image.frame();
    let k = image.sensitivity;
    let across: Vec<[f64; 3]> = g.iter().map(|&x| frame.across(x)).collect();
    let field = |components: usize, values: Vec<f64>| Field {
        name: FIELD.into(),
        unit: Some("-".into()),
        location: Location::Cell,
        components,
        values,
    };
    let sizes: Vec<f64> = across.iter().map(|&x| norm(x)).collect();
    let (out, reference) = match image.look {
        Look::Exponential => {
            let r = reference(&sizes);
            let v = sizes.iter().map(|m| (-k * m / r).exp()).collect();
            (field(1, v), r)
        }
        Look::KnifeEdge => {
            let r = reference(&sizes);
            let (s, c) = image.angle.to_radians().sin_cos();
            let d = add(scale(frame.u, c), scale(frame.v, s));
            let v = across
                .iter()
                .map(|&x| 0.5 + 0.5 * (k * dot(x, d) / r).tanh())
                .collect();
            (field(1, v), r)
        }
        Look::Colour => {
            let r = reference(&sizes);
            let v = across
                .iter()
                .zip(&sizes)
                .flat_map(|(&x, &m)| {
                    let b = 1.0 - (-k * m / r).exp();
                    if m > 0.0 && m.is_finite() {
                        scale(x, b / m)
                    } else {
                        [0.0; 3]
                    }
                })
                .collect();
            (field(3, v), r)
        }
        Look::Shadowgraph => {
            let h = hessian(mesh, set, &g);
            let l = frame.light;
            let lap: Vec<f64> = h
                .iter()
                .map(|h| {
                    let tr = h[0][0] + h[1][1] + h[2][2];
                    let lhl: f64 = (0..3)
                        .map(|i| (0..3).map(|j| l[i] * h[i][j] * l[j]).sum::<f64>())
                        .sum();
                    tr - lhl
                })
                .collect();
            let abs: Vec<f64> = lap.iter().map(|x| x.abs()).collect();
            let r = reference(&abs);
            let v = lap
                .iter()
                .map(|x| {
                    if x.is_finite() {
                        0.5 - 0.5 * (k * x / r).tanh()
                    } else {
                        f64::NAN
                    }
                })
                .collect();
            (field(1, v), r)
        }
    };
    Ok((out, Info { source, reference }))
}

/// The colour of the colour look where the image vector is `w` (b ĝ⊥ in
/// the world; `frame` the image's), linear RGB: the hue its direction in
/// the image (right red, up yellow-green, left cyan, down violet), its
/// saturation and brightness its size, from a dark grey where the flow
/// is even.
pub fn colour(frame: &Frame, w: [f64; 3]) -> [f32; 3] {
    let [a, b] = frame.image(w);
    hue(a, b)
}

/// [`colour`] of image coordinates `a` (right) and `b` (up).
pub fn hue(a: f64, b: f64) -> [f32; 3] {
    srgb_to_linear(hue_srgb(a, b))
}

/// [`hue`] in sRGB (0 to 1), as legends paint it.
pub fn hue_srgb(a: f64, b: f64) -> [f64; 3] {
    if !(a.is_finite() && b.is_finite()) {
        return [0.15; 3];
    }
    let size = a.hypot(b).min(1.0);
    let h = b.atan2(a).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
    let s = (1.2 * size).min(1.0);
    let v = 0.15 + 0.85 * size;
    hsv(h, s, v)
}

/// [`hue_srgb`] as an sRGB colour of the tokens' kind.
pub fn hue_rgb(a: f64, b: f64) -> crate::theme::Rgb {
    crate::theme::Rgb(hue_srgb(a, b).map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8))
}

fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h6 = (h * 6.0).rem_euclid(6.0);
    let i = h6.floor();
    let f = h6 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as u32 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn srgb_to_linear(c: [f64; 3]) -> [f32; 3] {
    c.map(|x| {
        let x = x.clamp(0.0, 1.0);
        (if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }) as f32
    })
}

/// The colouring the image took the place of while it shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colouring {
    pub color_by: ColorBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<FieldChoice>,
}

/// The schlieren image in the display: its settings (as its made field
/// holds them) and, while it shows, the colouring it took the place of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schlieren {
    pub image: Image,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Colouring>,
    /// While the line-of-sight image shows, the projection the view had
    /// before it went orthographic (card 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection_before: Option<crate::camera::Projection>,
}

/// The field's colouring when the image first shows: smooth, grey from
/// black (0) to white (1), no contour lines.
pub fn style() -> FieldStyle {
    FieldStyle {
        map: Some("grey".into()),
        reverse: false,
        lines: false,
        range: RangeMode::Fixed { min: 0.0, max: 1.0 },
        ..FieldStyle::default()
    }
}

/// The field shown while the image shows.
pub fn choice() -> FieldChoice {
    FieldChoice {
        name: FIELD.into(),
        component: Component::Magnitude,
    }
}

impl Session {
    /// The image a new schlieren image starts from: the defaults' look,
    /// sensitivity and angle, and the view's light ([`start_light`]);
    /// along the line of sight on a 3-D result whose volume is open,
    /// on its walls and slices on a 2-D one, unless a default says.
    pub fn start_schlieren(&self) -> Image {
        let mut image = self.defaults.apply(Kind::Schlieren, Image::default());
        if let Some(m) = &self.mesh {
            let (_, up) = self.camera.basis();
            let forward = -self.camera.to_eye();
            let (l, u) = start_light(&m.mesh, forward.into(), up.into());
            image.light = l;
            image.up = u;
            if self
                .defaults
                .get(Kind::Schlieren, "line_of_sight")
                .is_none()
            {
                image.line_of_sight =
                    m.overview.is_none() && m.mesh.cell_count() > 0 && !is_thin(&m.mesh);
            }
        }
        image
    }

    /// Make the schlieren image of `image` (again) and show it, or keep
    /// it hidden when `show` is false; what n is made from. Refused, with
    /// nothing changed, when the result has nothing to make it from.
    pub fn set_schlieren(&mut self, image: Image, show: bool) -> Result<Source, Refusal> {
        image.check().map_err(Refusal::Source)?;
        let Some(m) = &self.mesh else {
            return Err(Refusal::NoFields);
        };
        let src = source(&m.fields, &image)?;
        // The line of sight alone changes nothing of the field on the
        // planes: it is kept, and only what shows changes.
        let same_field = m.fields.maker(FIELD).is_some()
            && self.display.schlieren.as_ref().is_some_and(|x| {
                Image {
                    line_of_sight: image.line_of_sight,
                    ..x.image.clone()
                } == image
            });
        if same_field {
            if let Some(x) = &mut self.display.schlieren {
                x.image = image;
            }
            self.display.show_schlieren(show);
            self.redraw();
            return Ok(src);
        }
        let d = &mut self.display;
        let kept = (
            d.schlieren.clone(),
            d.color_by,
            d.field.clone(),
            d.field_styles.get(FIELD).cloned(),
        );
        let before = d.schlieren.as_ref().and_then(|x| x.before.clone());
        let projection_before = d.schlieren.as_ref().and_then(|x| x.projection_before);
        d.schlieren = Some(Schlieren {
            image: image.clone(),
            before,
            projection_before,
        });
        d.field_styles.entry(FIELD.into()).or_insert_with(style);
        d.show_schlieren(show);
        if let Err(e) = self.make(crate::derive::Made::Schlieren(Box::new(image))) {
            let d = &mut self.display;
            (d.schlieren, d.color_by, d.field) = (kept.0, kept.1, kept.2);
            match kept.3 {
                Some(st) => d.field_styles.insert(FIELD.into(), st),
                None => d.field_styles.remove(FIELD),
            };
            return Err(e);
        }
        Ok(src)
    }

    /// Show or hide the schlieren image; false when there is none.
    pub fn show_schlieren(&mut self, on: bool) -> bool {
        if self.display.schlieren.is_none() {
            return false;
        }
        self.display.show_schlieren(on);
        self.redraw();
        true
    }

    /// Take the schlieren image away: its colouring goes back to what it
    /// was, its field goes. Refused while an iso-surface, the arrows or
    /// a streamline set is made from its field.
    pub fn clear_schlieren(&mut self) -> Result<(), Refusal> {
        if self.display.schlieren.is_none() {
            return Err(Refusal::NotDerived(FIELD.into()));
        }
        let shown = self.display.schlieren_shown();
        self.display.show_schlieren(false);
        self.settle_sight();
        let made = self.fields().is_some_and(|f| f.maker(FIELD).is_some());
        if made && let Err(e) = self.unmake(FIELD) {
            self.display.show_schlieren(shown);
            return Err(e);
        }
        self.display.schlieren = None;
        self.display
            .selection
            .retain(|&i| i != crate::display::Item::Schlieren);
        if !made {
            self.redraw();
        }
        Ok(())
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|x| x * s)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let n = norm(a);
    (n > 1e-300 && n.is_finite()).then(|| scale(a, 1.0 / n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Tokens;

    fn shock() -> Session {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/vtkhdf/shock_fields.vtkhdf");
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&path).unwrap();
        s
    }

    /// The fixture's oblique shock (test-fixtures/vtkhdf/make_vtkhdf.py):
    /// signed distance from the shock line, positive downstream.
    fn behind(c: [f64; 3]) -> f64 {
        let beta = 39.31_f64.to_radians();
        (c[0] - 0.5) * beta.sin() - c[1] * beta.cos()
    }

    /// The light across the fixture's plane, the image's right +x and up +y.
    fn across_plane(look: Look) -> Image {
        Image {
            look,
            light: [0.0, 0.0, -1.0],
            up: [0.0, 1.0, 0.0],
            ..Image::default()
        }
    }

    /// Invariant: the measured Gladstone–Dale constants are refractivity
    /// over density (air's is K_AIR), the others come from the atoms of
    /// the species' formula, FoehnCraft's names (`Y_…`, isomer prefixes,
    /// states in brackets) read as formulas, and a name that is no formula
    /// has none. Breaks when an element's refraction or mass is mixed up,
    /// or the parser drops or doubles an element; no other test reads
    /// species names.
    #[test]
    fn gladstone_dale_constants() {
        let (air, measured) = gladstone_dale("air").unwrap();
        assert!(measured && (air - K_AIR).abs() < 1e-7, "{air}");
        let (h2, measured) = gladstone_dale("Y_H2").unwrap();
        assert!(measured && (h2 - 1.547e-3).abs() < 1e-5, "{h2}");
        // Water vapour, estimated: 1.5 (2 × 1.100 + 2.0) / 18.015 × 10⁻³;
        // measured about 3.2 × 10⁻⁴ m³/kg.
        let (h2o, measured) = gladstone_dale("Y_H2O").unwrap();
        assert!(!measured && (h2o - 3.497e-4).abs() < 1e-6, "{h2o}");
        assert!((h2o / 3.2e-4 - 1.0).abs() < 0.1);
        assert_eq!(formula("NC7H16"), Some(vec![("C", 7), ("H", 16)]));
        assert_eq!(formula("CH2(S)"), Some(vec![("C", 1), ("H", 2)]));
        assert_eq!(formula("HO2"), Some(vec![("H", 1), ("O", 2)]));
        assert_eq!(formula("CH3OH"), Some(vec![("C", 1), ("H", 4), ("O", 1)]));
        assert!(gladstone_dale("Y_AR").is_some_and(|(_, m)| m));
        assert_eq!(gladstone_dale("Y_XYZ"), None);
        assert_eq!(gladstone_dale("Y_"), None);
    }

    /// Invariant: the image's scale is the 99th percentile of the sizes,
    /// at least a thousandth of the largest, and 1 for a field without a
    /// gradient; the frame's right and up are across the light, up kept
    /// as near the given one as it can be. Breaks when the percentile
    /// rounds to the largest value (one hot corner washes out the image)
    /// or the frame turns the image over.
    #[test]
    fn scale_and_frame() {
        let xs: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!(percentile(xs.iter().copied(), 0.99), 99.0);
        assert_eq!(reference(&xs), 99.0);
        let mut calm = vec![0.0; 1000];
        calm.push(1000.0);
        assert_eq!(reference(&calm), 1.0, "a thousandth of the largest");
        assert_eq!(reference(&[0.0, 0.0]), 1.0);
        assert_eq!(reference(&[f64::NAN, 2.0]), 2.0);

        let f = Frame::new([0.0, 0.0, -2.0], [0.0, 1.0, 1.0]);
        assert_eq!(f.light, [0.0, 0.0, -1.0]);
        assert_eq!(f.v, [0.0, 1.0, 0.0]);
        assert_eq!(f.u, [1.0, 0.0, 0.0]);
        assert_eq!(f.across([1.0, 2.0, 3.0]), [1.0, 2.0, 0.0]);
        assert_eq!(f.image([1.0, 2.0, 3.0]), [1.0, 2.0]);
        // An up along the light still gives a frame.
        let f = Frame::new([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]);
        assert!(norm(f.u) > 0.99 && norm(f.v) > 0.99 && dot(f.u, f.v).abs() < 1e-12);
        assert_eq!(axis("-y"), Some([0.0, -1.0, 0.0]));
        assert_eq!(axis("+Z"), Some([0.0, 0.0, 1.0]));
        assert_eq!(axis("w"), None);
    }

    /// Invariant, on an analytic oblique shock with a hot bubble behind
    /// it: the exponential image is white in the calm inflow and darkest
    /// on the shock; knife edges at θ and θ + 180° are each other's
    /// negatives; the colour image's vector on the shock points along the
    /// shock's normal downstream, as the image sees it; the shadowgraph is
    /// dark just before the shock and bright just behind it. Breaks when
    /// the gradient is taken across the wrong axis, the frame turns the
    /// image, a look's sign flips, or the Laplacian loses its light part.
    #[test]
    fn images_of_an_oblique_shock() {
        let s = shock();
        let m = s.mesh.as_ref().unwrap();
        let (mesh, set) = (&m.mesh, &m.fields);
        let centres: Vec<[f64; 3]> = (0..mesh.cell_count())
            .map(|c| set.centroid(mesh, c))
            .collect();
        let far = (0..centres.len())
            .min_by(|&a, &b| {
                let d = |c: [f64; 3]| (c[0] - 0.1).powi(2) + (c[1] - 0.9).powi(2);
                d(centres[a]).total_cmp(&d(centres[b]))
            })
            .unwrap();

        let (img, info) = make(mesh, set, &across_plane(Look::Exponential)).unwrap();
        assert_eq!(
            info.source,
            Source::Density {
                field: "density".into(),
                species: vec![]
            }
        );
        assert_eq!((img.name.as_str(), img.components), (FIELD, 1));
        assert!(img.values.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(img.values[far] > 0.999, "{}", img.values[far]);
        let darkest = (0..centres.len())
            .min_by(|&a, &b| img.values[a].total_cmp(&img.values[b]))
            .unwrap();
        assert!(
            behind(centres[darkest]).abs() < 0.05,
            "{:?}",
            centres[darkest]
        );
        assert!(img.values[darkest] < 0.05);

        let knife = |angle: f64| {
            let mut i = across_plane(Look::KnifeEdge);
            i.angle = angle;
            make(mesh, set, &i).unwrap().0.values
        };
        let (a, b) = (knife(30.0), knife(210.0));
        assert!(a.iter().zip(&b).all(|(x, y)| (x + y - 1.0).abs() < 1e-9));
        assert!((a[far] - 0.5).abs() < 1e-3);

        let (colour, _) = make(mesh, set, &across_plane(Look::Colour)).unwrap();
        assert_eq!(colour.components, 3);
        let w = |c: usize| [0, 1, 2].map(|k| colour.values[3 * c + k]);
        let strongest = (0..centres.len())
            .max_by(|&a, &b| norm(w(a)).total_cmp(&norm(w(b))))
            .unwrap();
        let [x, y, _] = w(strongest);
        let beta = 39.31_f64.to_radians();
        let normal = (-beta.cos()).atan2(beta.sin());
        assert!((y.atan2(x) - normal).abs() < 5_f64.to_radians(), "{x} {y}");
        assert!(norm(w(far)) < 1e-3);

        let (shadow, info) = make(mesh, set, &across_plane(Look::Shadowgraph)).unwrap();
        assert!(info.reference > 0.0);
        let near = |d: f64| {
            (0..centres.len())
                .filter(|&c| (centres[c][0] - 1.0).abs() < 0.3)
                .min_by(|&a, &b| {
                    (behind(centres[a]) - d)
                        .abs()
                        .total_cmp(&(behind(centres[b]) - d).abs())
                })
                .unwrap()
        };
        assert!(
            shadow.values[near(-0.03)] < 0.4,
            "{}",
            shadow.values[near(-0.03)]
        );
        assert!(
            shadow.values[near(0.03)] > 0.6,
            "{}",
            shadow.values[near(0.03)]
        );
    }

    /// Invariant: n follows the source: the temperature makes the image
    /// without a density, a named vector or missing field is refused, and
    /// species shares change K but not the image of a uniform mixture
    /// (its scale grows by K_H₂ / K_air). Breaks when the species' K is
    /// not mixed in, or a refusal names the wrong reason.
    #[test]
    fn sources_of_the_index() {
        let s = shock();
        let m = s.mesh.as_ref().unwrap();
        let (mesh, set) = (&m.mesh, &m.fields);
        let image = across_plane(Look::Exponential);
        let (air_img, air) = make(mesh, set, &image).unwrap();

        let mut t = image.clone();
        t.source = Some("temperature".into());
        let (_, info) = make(mesh, set, &t).unwrap();
        assert!(matches!(info.source, Source::Temperature { .. }));

        let mut v = image.clone();
        v.source = Some("velocity".into());
        let e = make(mesh, set, &v).unwrap_err();
        assert!(e.message().contains("vector"), "{}", e.message());
        assert_eq!(e.code(), "SCHL001");
        v.source = Some("nothing".into());
        assert!(
            make(mesh, set, &v)
                .unwrap_err()
                .message()
                .contains("no field nothing")
        );
        v.source = Some(FIELD.into());
        assert_eq!(make(mesh, set, &v).unwrap_err().code(), "SCHL001");

        // Pure hydrogen everywhere.
        let mut fields = set.fields().to_vec();
        let n = mesh.cell_count();
        fields.push(Field {
            name: "Y_H2".into(),
            unit: None,
            location: Location::Cell,
            components: 1,
            values: vec![1.0; n],
        });
        let h2 = FieldSet::new(murmel_mesh::field::Results {
            fields,
            time: None,
            step: None,
            iteration: None,
            attrs: Default::default(),
        });
        let (h2_img, info) = make(mesh, &h2, &image).unwrap();
        assert!(matches!(&info.source, Source::Density { species, .. } if species == &["Y_H2"]));
        let ratio = info.reference / air.reference;
        let want = gladstone_dale("H2").unwrap().0 / K_AIR;
        assert!((ratio / want - 1.0).abs() < 1e-9, "{ratio} {want}");
        let same = air_img
            .values
            .iter()
            .zip(&h2_img.values)
            .all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(same);
    }

    /// Invariant: the image is a field of the result that shows in place
    /// of the colouring and gives it back when hidden or removed, follows
    /// a change of look, and a session file makes it again as it was.
    /// Breaks when hiding loses the colouring it replaced, the made field
    /// keeps an old look, or loading drops the image.
    #[test]
    fn image_in_the_session() {
        let mut s = shock();
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        });
        s.redraw();
        let image = across_plane(Look::KnifeEdge);
        assert!(matches!(
            s.set_schlieren(image.clone(), true),
            Ok(Source::Density { .. })
        ));
        assert!(s.display.schlieren_shown());
        assert_eq!(s.display.field.as_ref().unwrap().name, FIELD);
        assert!(s.field_values().is_some());
        assert!(matches!(
            s.fields().unwrap().maker(FIELD),
            Some(crate::derive::Made::Schlieren(i)) if **i == image
        ));
        // Hidden: the pressure again; shown: the image.
        assert!(s.show_schlieren(false));
        assert_eq!(s.display.field.as_ref().unwrap().name, "pressure");
        assert!(s.show_schlieren(true));
        let mut colour = image.clone();
        colour.look = Look::Colour;
        s.set_schlieren(colour.clone(), true).unwrap();
        assert_eq!(s.fields().unwrap().get(FIELD).unwrap().components, 3);
        assert!(s.display.schlieren_hue().is_some());

        let file =
            std::env::temp_dir().join(format!("murmel-schlieren-{}.murmel", std::process::id()));
        let text = crate::session_file::SessionFile::of(&s, &file).to_json();
        let mut t = shock();
        let missing = t.restore(crate::session_file::SessionFile::parse(&text).unwrap());
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(t.display.schlieren, s.display.schlieren);
        assert_eq!(
            t.fields().unwrap().get(FIELD).map(|f| &f.values),
            s.fields().unwrap().get(FIELD).map(|f| &f.values)
        );

        assert_eq!(s.clear_schlieren(), Ok(()));
        assert!(s.display.schlieren.is_none());
        assert!(s.fields().unwrap().get(FIELD).is_none());
        assert_eq!(s.display.field.as_ref().unwrap().name, "pressure");
        assert!(s.clear_schlieren().is_err());
    }

    /// Invariant: a schlieren image's settings in the made list read back
    /// as the image, never as a derived quantity or a formula, and theirs
    /// never as an image (the list is untagged). Breaks when a field of
    /// Image is renamed to one a Recipe or Formula has, or Image loses
    /// deny_unknown_fields.
    #[test]
    fn made_list_tells_images_apart() {
        use crate::derive::{Made, Quantity, Recipe};
        let image = Made::Schlieren(Box::default());
        let back: Made = serde_json::from_str(&serde_json::to_string(&image).unwrap()).unwrap();
        assert_eq!(back, image);
        let recipe = Made::Quantity(Box::new(Recipe::new(Quantity::DensityGradient)));
        let back: Made = serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);
        let formula = Made::Formula(crate::calc::Formula {
            name: "f".into(),
            formula: "2 * density".into(),
            unit: None,
        });
        let back: Made = serde_json::from_str(&serde_json::to_string(&formula).unwrap()).unwrap();
        assert_eq!(back, formula);
    }
}
