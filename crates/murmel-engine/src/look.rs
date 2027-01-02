//! Render settings (the maintainer's cards of 2026-12-21): how surfaces
//! are lit and what they are made of.
//!
//! - The light ([`Environment`]): the head light (the flat look
//!   MurmelCraft always had), or a studio, a soft box or the outdoors,
//!   each a lit surround the surfaces reflect, with an exposure and
//!   lights that follow the view or stay with the model.
//! - The materials ([`Material`]): physically based, metal and
//!   roughness (Burley 2012, Karis 2013), with a clear coat and an
//!   opacity; [`Preset`] gives the usual ones (matte, satin, plastic,
//!   rubber, ceramic, chrome, steel, brushed steel, aluminium, titanium,
//!   gold, copper, brass, glass) and the liquids (water, oil, fuel,
//!   syrup, milk, liquid metal). One material is the look of every
//!   surface; any item can have its own ([`crate::display::Display::materials`]).
//! - A material with an index of refraction ([`Material::refraction`])
//!   is a clear body: the light that enters it is bent, takes on its
//!   colour on the way and is bent again where it leaves (docs/liquid.md,
//!   murmel-render's refract.rs).
//! - Results coloured by a field stay matte (card 5): the colours of a
//!   field are drawn as the colour bar says, never tinted by a
//!   reflection. Materials apply to the geometry and to surfaces in
//!   one colour.
//!
//! - Shadows ([`Shadows`], card 4: "also real shadows"): the main
//!   light is a sun that can be moved (azimuth and elevation); it casts
//!   shadows between the parts (a shadow map, Williams 1978, with soft
//!   edges by percentage-closer soft shadows, Fernando 2005), onto a
//!   ground under the model, and the surround is shaded by ambient
//!   occlusion from many directions (Pharr and Green, GPU Gems ch. 17,
//!   2004). The head light has none of them.
//!
//! The metals' colours are their reflectance at normal incidence
//! (Real-Time Rendering, 4th edition, table 9.2), stored in sRGB.

use serde::{Deserialize, Serialize};

use crate::theme::Rgb;

/// The light the surfaces are lit by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    /// One light at the eye with a fixed ambient part: the flat look,
    /// for reading meshes and results. Materials show their colour and
    /// opacity only.
    #[default]
    HeadLight,
    /// A dark studio with three soft boxes (key, fill, rim) and a strip
    /// light: metals and gloss read well.
    Studio,
    /// One large soft box above a light surround: an even product
    /// shot.
    SoftBox,
    /// A blue sky over a warm ground, with the sun.
    Outdoor,
    /// A sky of your own from a panorama file ([`crate::sky`]).
    Sky,
}

impl Environment {
    pub const ALL: [Environment; 5] = [
        Environment::HeadLight,
        Environment::Studio,
        Environment::SoftBox,
        Environment::Outdoor,
        Environment::Sky,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Environment::HeadLight => "head_light",
            Environment::Studio => "studio",
            Environment::SoftBox => "soft_box",
            Environment::Outdoor => "outdoor",
            Environment::Sky => "sky",
        }
    }

    pub fn from_key(k: &str) -> Option<Environment> {
        Environment::ALL.into_iter().find(|e| e.key() == k)
    }

    /// The shader's number for it.
    pub fn code(self) -> f32 {
        match self {
            Environment::HeadLight => 0.0,
            Environment::Studio => 1.0,
            Environment::SoftBox => 2.0,
            Environment::Outdoor => 3.0,
            Environment::Sky => 4.0,
        }
    }
}

/// The smallest and largest exposure, in stops.
pub const MIN_EXPOSURE: f32 = -3.0;
pub const MAX_EXPOSURE: f32 = 3.0;

/// The look of every surface: the light, its exposure and the material
/// of the surfaces without one of their own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub environment: Environment,
    /// Brighter or darker, in stops (-3 to 3; 0 unless changed).
    pub exposure: f32,
    /// The lights turn with the view (the default: the side you look at
    /// is always lit), or stay with the model as you orbit.
    pub follow_view: bool,
    /// The material of every surface without one of its own.
    pub material: Material,
    /// The sun, its shadows, the ground and the ambient occlusion.
    pub shadows: Shadows,
    /// Whether surfaces are shaded smoothly: a normal blended from the
    /// faces round each point (Phong shading; the maintainer's cards of
    /// 2026-12-22), with every light, the head light too.
    pub smooth: bool,
    /// Faces meeting at more than this many degrees keep a sharp edge
    /// under smooth shading, 0 to 180.
    pub crease_deg: f32,
    /// The model's up direction: the sun's elevation is measured from
    /// the plane across it, and the ground and the floor lie in that
    /// plane.
    pub up: UpAxis,
    /// A visible floor under the model (the maintainer's card of
    /// 2026-12-22).
    pub floor: Floor,
    /// Whether a sky of your own shows behind the model.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sky_behind: bool,
}

/// A direction of the model taken as up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpAxis {
    #[serde(rename = "x")]
    X,
    #[serde(rename = "y")]
    Y,
    #[default]
    #[serde(rename = "z")]
    Z,
    #[serde(rename = "-x")]
    MinusX,
    #[serde(rename = "-y")]
    MinusY,
    #[serde(rename = "-z")]
    MinusZ,
}

impl UpAxis {
    pub const ALL: [UpAxis; 6] = [
        UpAxis::X,
        UpAxis::Y,
        UpAxis::Z,
        UpAxis::MinusX,
        UpAxis::MinusY,
        UpAxis::MinusZ,
    ];

    pub fn key(self) -> &'static str {
        match self {
            UpAxis::X => "x",
            UpAxis::Y => "y",
            UpAxis::Z => "z",
            UpAxis::MinusX => "-x",
            UpAxis::MinusY => "-y",
            UpAxis::MinusZ => "-z",
        }
    }

    pub fn from_key(k: &str) -> Option<UpAxis> {
        UpAxis::ALL.into_iter().find(|u| u.key() == k)
    }

    /// The unit vector up, in the model.
    pub fn up(self) -> [f32; 3] {
        match self {
            UpAxis::X => [1.0, 0.0, 0.0],
            UpAxis::Y => [0.0, 1.0, 0.0],
            UpAxis::Z => [0.0, 0.0, 1.0],
            UpAxis::MinusX => [-1.0, 0.0, 0.0],
            UpAxis::MinusY => [0.0, -1.0, 0.0],
            UpAxis::MinusZ => [0.0, 0.0, -1.0],
        }
    }

    /// The unit vector the lights that stay with the model take as
    /// their right: +X, or +Y when X is up or down. Their third axis,
    /// towards the viewer, is right × up.
    pub fn right(self) -> [f32; 3] {
        match self {
            UpAxis::X | UpAxis::MinusX => [0.0, 1.0, 0.0],
            _ => [1.0, 0.0, 0.0],
        }
    }
}

/// A floor drawn under the model, across its up direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Floor {
    pub shown: bool,
    /// Its material; without a colour of its own, the theme's floor
    /// colour.
    pub material: Material,
    /// How far above the model's lowest point it lies, in model units
    /// (negative: below).
    pub height: f32,
}

/// The farthest a floor can be from the model's lowest point.
pub const MAX_FLOOR_HEIGHT: f32 = 1e9;

impl Floor {
    /// The floor with every value in its limits.
    pub fn checked(mut self) -> Floor {
        self.material = self.material.checked();
        self.height = if self.height.is_finite() {
            self.height.clamp(-MAX_FLOOR_HEIGHT, MAX_FLOOR_HEIGHT)
        } else {
            0.0
        };
        self
    }
}

/// The crease angle unless changed, degrees.
pub const CREASE_DEG: f32 = 30.0;

/// The sun's direction and what it and the surround darken. The sun is
/// the main light of every environment (the studio's key light, the
/// soft box, the sun outdoors).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shadows {
    /// Whether the sun casts shadows between the parts.
    pub sun: bool,
    /// Degrees round the up axis from the viewer (lights that follow
    /// the view) or from -Y (lights that stay with the model); negative
    /// to the left. -180 to 180.
    pub azimuth: f32,
    /// Degrees above the horizon, 5 to 90.
    pub elevation: f32,
    /// A shadow on a ground under the model (its lowest Z).
    pub ground: bool,
    /// How much the surround is darkened where it is hidden: 0 none, 1
    /// fully.
    pub occlusion: f32,
}

pub const MIN_ELEVATION: f32 = 5.0;

impl Default for Shadows {
    fn default() -> Self {
        Shadows {
            sun: true,
            azimuth: -45.0,
            elevation: 35.0,
            ground: true,
            occlusion: 0.6,
        }
    }
}

impl Shadows {
    /// The shadows with every value in its limits.
    pub fn checked(mut self) -> Shadows {
        let or = |x: f32, d: f32| if x.is_finite() { x } else { d };
        let d = Shadows::default();
        self.azimuth = or(self.azimuth, d.azimuth).clamp(-180.0, 180.0);
        self.elevation = or(self.elevation, d.elevation).clamp(MIN_ELEVATION, 90.0);
        self.occlusion = or(self.occlusion, d.occlusion).clamp(0.0, 1.0);
        self
    }

    /// The direction towards the sun in the light's frame (x right, y
    /// up, z towards the viewer), as look.wgsl's lights are placed.
    pub fn sun_dir(&self) -> [f32; 3] {
        let (a, e) = (self.azimuth.to_radians(), self.elevation.to_radians());
        [a.sin() * e.cos(), e.sin(), a.cos() * e.cos()]
    }
}

impl Default for Look {
    fn default() -> Self {
        Look {
            environment: Environment::HeadLight,
            exposure: 0.0,
            follow_view: true,
            material: Material::default(),
            shadows: Shadows::default(),
            smooth: true,
            crease_deg: CREASE_DEG,
            up: UpAxis::default(),
            floor: Floor::default(),
            sky_behind: false,
        }
    }
}

impl Look {
    /// The look with every value in its limits.
    pub fn checked(mut self) -> Look {
        self.exposure = if self.exposure.is_finite() {
            self.exposure.clamp(MIN_EXPOSURE, MAX_EXPOSURE)
        } else {
            0.0
        };
        self.material = self.material.checked();
        self.shadows = self.shadows.checked();
        self.floor = self.floor.checked();
        self.crease_deg = if self.crease_deg.is_finite() {
            self.crease_deg.clamp(0.0, 180.0)
        } else {
            CREASE_DEG
        };
        self
    }

    /// Whether surfaces are lit physically (any light but the head
    /// light): the materials' metal, roughness and clear coat show.
    pub fn physical(&self) -> bool {
        self.environment != Environment::HeadLight
    }
}

/// The lowest opacity a material takes (as a see-through result's).
pub const MIN_OPACITY: f32 = crate::geometry::MIN_OPACITY;

/// What a surface is made of.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Material {
    /// Its own colour; `None`: the item's colour (the mesh colour, the
    /// patch's, the slice's, ...). A metal's colour is what it reflects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// 0 a dielectric (plastic, paint, ceramic), 1 a metal.
    pub metallic: f32,
    /// 0 a mirror, 1 fully rough.
    pub roughness: f32,
    /// A clear lacquer over it: 0 none, 1 full.
    pub clearcoat: f32,
    pub clearcoat_roughness: f32,
    /// 1 opaque; below, see-through (blended as see-through results are).
    /// For a clear body (`refraction`) only the head light uses it.
    pub opacity: f32,
    /// The index of refraction of a clear body (water 1.333, glass 1.52):
    /// with any light but the head light it bends what lies behind it.
    /// `None`: nothing is seen through it but by its opacity. A metal
    /// has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refraction: Option<f32>,
    /// How far light goes through a clear body until white has become
    /// its colour, in the model's units; `None`: a tenth of the size of
    /// what is shown. Without a colour of its own the body is clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint_depth: Option<f32>,
}

/// The least and the largest index of refraction.
pub const MIN_REFRACTION: f32 = 1.0;
pub const MAX_REFRACTION: f32 = 2.5;
/// The largest depth a clear body's colour can take.
pub const MAX_TINT_DEPTH: f32 = 1e9;
/// The depth of a clear body's colour unless given, as a share of the
/// size of what is shown.
const TINT_SHARE: f32 = 0.1;

impl Default for Material {
    /// Matte, in the item's colour.
    fn default() -> Self {
        Preset::Matte.material()
    }
}

impl Material {
    /// The material with every value in its limits.
    pub fn checked(mut self) -> Material {
        let unit = |x: f32, or: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { or };
        self.metallic = unit(self.metallic, 0.0);
        self.roughness = unit(self.roughness, 1.0);
        self.clearcoat = unit(self.clearcoat, 0.0);
        self.clearcoat_roughness = unit(self.clearcoat_roughness, 0.1);
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(MIN_OPACITY, 1.0)
        } else {
            1.0
        };
        self.refraction = self
            .refraction
            .filter(|n| n.is_finite())
            .map(|n| n.clamp(MIN_REFRACTION, MAX_REFRACTION));
        self.tint_depth = self
            .tint_depth
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(|d| d.min(MAX_TINT_DEPTH));
        self
    }

    /// The index of refraction it draws with: a clear body's, no metal's.
    pub fn bends(&self) -> Option<f32> {
        self.refraction.filter(|_| self.metallic < 0.5)
    }

    /// The preset this material is, if it is one unchanged.
    pub fn preset(&self) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.material() == *self)
    }

    /// The colour drawn from the item's own `item` (linear) and whether
    /// the surface is see-through.
    pub fn base(&self, item: [f32; 3]) -> [f32; 3] {
        self.color.map_or(item, Rgb::linear)
    }

    /// As the shader takes it: three vectors, rgb the own colour (or -1
    /// in r for the item's) with the metal in w, then roughness, clear
    /// coat, its roughness and the opacity, then the index of refraction
    /// (0 without) and one over the depth of its colour, for a scene
    /// `size` large.
    pub fn uniform(&self, size: f32) -> [[f32; 4]; 3] {
        let c = self.color.map_or([-1.0, 0.0, 0.0], Rgb::linear);
        [
            [c[0], c[1], c[2], self.metallic],
            [
                self.roughness,
                self.clearcoat,
                self.clearcoat_roughness,
                self.opacity,
            ],
            [
                self.bends().unwrap_or(0.0),
                1.0 / self.tint_depth.unwrap_or(TINT_SHARE * size).max(1e-30),
                0.0,
                0.0,
            ],
        ]
    }
}

/// The usual materials, one click each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Matte,
    Satin,
    Plastic,
    Rubber,
    Ceramic,
    Chrome,
    Steel,
    BrushedSteel,
    Aluminium,
    Titanium,
    Gold,
    Copper,
    Brass,
    Glass,
    Water,
    Oil,
    Fuel,
    Syrup,
    Milk,
    LiquidMetal,
}

impl Preset {
    pub const ALL: [Preset; 20] = [
        Preset::Matte,
        Preset::Satin,
        Preset::Plastic,
        Preset::Rubber,
        Preset::Ceramic,
        Preset::Chrome,
        Preset::Steel,
        Preset::BrushedSteel,
        Preset::Aluminium,
        Preset::Titanium,
        Preset::Gold,
        Preset::Copper,
        Preset::Brass,
        Preset::Glass,
        Preset::Water,
        Preset::Oil,
        Preset::Fuel,
        Preset::Syrup,
        Preset::Milk,
        Preset::LiquidMetal,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Preset::Matte => "matte",
            Preset::Satin => "satin",
            Preset::Plastic => "plastic",
            Preset::Rubber => "rubber",
            Preset::Ceramic => "ceramic",
            Preset::Chrome => "chrome",
            Preset::Steel => "steel",
            Preset::BrushedSteel => "brushed_steel",
            Preset::Aluminium => "aluminium",
            Preset::Titanium => "titanium",
            Preset::Gold => "gold",
            Preset::Copper => "copper",
            Preset::Brass => "brass",
            Preset::Glass => "glass",
            Preset::Water => "water",
            Preset::Oil => "oil",
            Preset::Fuel => "fuel",
            Preset::Syrup => "syrup",
            Preset::Milk => "milk",
            Preset::LiquidMetal => "liquid_metal",
        }
    }

    pub fn from_key(k: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == k)
    }

    /// Whether it is a metal (it brings its own colour).
    pub fn metal(self) -> bool {
        self.material().metallic > 0.5
    }

    pub fn material(self) -> Material {
        // dielectrics in the item's colour, metals in their own
        let d = |roughness: f32, clearcoat: f32, clearcoat_roughness: f32| Material {
            color: None,
            metallic: 0.0,
            roughness,
            clearcoat,
            clearcoat_roughness,
            opacity: 1.0,
            refraction: None,
            tint_depth: None,
        };
        let m = |hex: [u8; 3], roughness: f32| Material {
            color: Some(Rgb(hex)),
            metallic: 1.0,
            roughness,
            clearcoat: 0.0,
            clearcoat_roughness: 0.1,
            opacity: 1.0,
            refraction: None,
            tint_depth: None,
        };
        // clear liquids: their colour is what white light becomes on the
        // way through, their index at 20 °C in yellow light
        let clear = |hex: [u8; 3], index: f32, opacity: f32| Material {
            color: Some(Rgb(hex)),
            opacity,
            refraction: Some(index),
            ..d(0.03, 0.0, 0.1)
        };
        match self {
            Preset::Matte => d(0.9, 0.0, 0.1),
            Preset::Satin => d(0.5, 0.0, 0.1),
            Preset::Plastic => d(0.3, 0.3, 0.1),
            Preset::Rubber => d(0.8, 0.0, 0.1),
            Preset::Ceramic => d(0.6, 0.0, 0.1),
            Preset::Chrome => m([0xC4, 0xC5, 0xC4], 0.05),
            Preset::Steel => m([0xC6, 0xC6, 0xC8], 0.25),
            Preset::BrushedSteel => m([0xC6, 0xC6, 0xC8], 0.45),
            Preset::Aluminium => m([0xF5, 0xF6, 0xF6], 0.3),
            Preset::Titanium => m([0xC2, 0xBB, 0xB3], 0.35),
            Preset::Gold => m([0xFF, 0xE3, 0x9D], 0.15),
            Preset::Copper => m([0xFA, 0xD1, 0xC2], 0.25),
            Preset::Brass => m([0xF5, 0xE4, 0xAE], 0.2),
            Preset::Glass => Material {
                opacity: 0.3,
                refraction: Some(1.52),
                ..d(0.03, 0.0, 0.02)
            },
            Preset::Water => clear([0xC9, 0xE8, 0xF4], 1.333, 0.45),
            Preset::Oil => clear([0xF0, 0xC8, 0x48], 1.47, 0.6),
            Preset::Fuel => clear([0xF6, 0xEE, 0xB0], 1.44, 0.45),
            Preset::Syrup => clear([0xA8, 0x4A, 0x10], 1.49, 0.8),
            Preset::Milk => Material {
                color: Some(Rgb([0xF8, 0xF4, 0xEA])),
                ..d(0.35, 0.4, 0.05)
            },
            Preset::LiquidMetal => m([0xE2, 0xE3, 0xE6], 0.02),
        }
    }
}

/// A change of a material (`render.material`): a preset first, then
/// each value given over it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialChange {
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    /// A colour (#rrggbb), or `"item"` for the item's own.
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub metallic: Option<f32>,
    #[serde(default)]
    pub roughness: Option<f32>,
    #[serde(default)]
    pub clearcoat: Option<f32>,
    #[serde(default)]
    pub clearcoat_roughness: Option<f32>,
    #[serde(default)]
    pub opacity: Option<f32>,
    /// The index of refraction; 0: none.
    #[serde(default)]
    pub refraction: Option<f32>,
    /// The depth of a clear body's colour; 0: by the size of what is
    /// shown.
    #[serde(default)]
    pub tint_depth: Option<f32>,
    /// Back to the look of every surface (an item) or to matte (all).
    #[serde(default)]
    pub reset: bool,
}

impl MaterialChange {
    /// `m` changed, or why not.
    pub fn apply(&self, m: Material) -> Result<Material, String> {
        let mut m = m;
        if let Some(p) = &self.preset {
            m = Preset::from_key(p)
                .ok_or_else(|| {
                    format!(
                        "no preset {p}; there are {}",
                        Preset::ALL.map(Preset::key).join(", ")
                    )
                })?
                .material();
        }
        if let Some(c) = &self.color {
            m.color = if c == "item" {
                None
            } else {
                Some(
                    Rgb::parse(c)
                        .ok_or_else(|| format!("color {c}: a colour is #rrggbb, or item"))?,
                )
            };
        }
        let unit = |name: &str, v: Option<f32>, into: &mut f32| -> Result<(), String> {
            if let Some(v) = v {
                if !(0.0..=1.0).contains(&v) {
                    return Err(format!("{name} {v} is outside 0 to 1"));
                }
                *into = v;
            }
            Ok(())
        };
        unit("metallic", self.metallic, &mut m.metallic)?;
        unit("roughness", self.roughness, &mut m.roughness)?;
        unit("clearcoat", self.clearcoat, &mut m.clearcoat)?;
        unit(
            "clearcoat_roughness",
            self.clearcoat_roughness,
            &mut m.clearcoat_roughness,
        )?;
        if let Some(a) = self.opacity {
            if !(MIN_OPACITY..=1.0).contains(&a) {
                return Err(format!("opacity {a} is outside {MIN_OPACITY} to 1"));
            }
            m.opacity = a;
        }
        if let Some(n) = self.refraction {
            if n != 0.0 && !(MIN_REFRACTION..=MAX_REFRACTION).contains(&n) {
                return Err(format!(
                    "refraction {n} is outside {MIN_REFRACTION} to {MAX_REFRACTION} (0: none)"
                ));
            }
            m.refraction = (n != 0.0).then_some(n);
        }
        if let Some(d) = self.tint_depth {
            if !(0.0..=MAX_TINT_DEPTH).contains(&d) {
                return Err(format!(
                    "tint_depth {d} is outside 0 (by the size of what is shown) to {MAX_TINT_DEPTH}"
                ));
            }
            m.tint_depth = (d > 0.0).then_some(d);
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: each preset is its own (no two alike, so the panel
    /// can name the preset a material is), metals and liquids bring their
    /// colour and the other dielectrics take the item's. Breaks when a
    /// preset is copied without changing it.
    #[test]
    fn presets_are_distinct_and_metals_have_colours() {
        for (i, a) in Preset::ALL.iter().enumerate() {
            assert_eq!(a.material().preset(), Some(*a), "{a:?}");
            for b in &Preset::ALL[i + 1..] {
                assert_ne!(a.material(), b.material(), "{a:?} {b:?}");
            }
            let liquid = Preset::ALL[14..].contains(a);
            assert_eq!(a.metal() || liquid, a.material().color.is_some(), "{a:?}");
            assert_eq!(Preset::from_key(a.key()), Some(*a));
        }
        assert_eq!(Material::default().preset(), Some(Preset::Matte));
    }

    /// Invariant: a change takes the preset first and each value over
    /// it, refuses values outside their limits and names the presets.
    #[test]
    fn a_change_takes_the_preset_then_the_values() {
        let c = MaterialChange {
            preset: Some("chrome".into()),
            roughness: Some(0.4),
            ..Default::default()
        };
        let m = c.apply(Material::default()).unwrap();
        assert_eq!(m.metallic, 1.0);
        assert_eq!(m.roughness, 0.4);
        assert_eq!(m.preset(), None);
        let item = MaterialChange {
            color: Some("item".into()),
            ..Default::default()
        };
        assert_eq!(item.apply(m).unwrap().color, None);
        let bad = MaterialChange {
            metallic: Some(2.0),
            ..Default::default()
        };
        assert!(bad.apply(m).unwrap_err().contains("outside"));
        let none = MaterialChange {
            preset: Some("wood".into()),
            ..Default::default()
        };
        assert!(none.apply(m).unwrap_err().contains("brushed_steel"));
        // a clear body: the index within its limits, 0 takes it off, and
        // a metal bends nothing
        let bend = |n: f32| MaterialChange {
            refraction: Some(n),
            ..Default::default()
        };
        let clear = bend(1.4).apply(Material::default()).unwrap();
        assert_eq!(clear.bends(), Some(1.4));
        assert_eq!(bend(0.0).apply(clear).unwrap().bends(), None);
        assert!(bend(0.5).apply(clear).unwrap_err().contains("outside"));
        assert_eq!(bend(1.4).apply(m).unwrap().bends(), None);
        let look = Look {
            exposure: 9.0,
            ..Look::default()
        }
        .checked();
        assert_eq!(look.exposure, MAX_EXPOSURE);
        assert!(!Look::default().physical());
        let low = Look {
            shadows: Shadows {
                elevation: -10.0,
                occlusion: f32::NAN,
                ..Shadows::default()
            },
            ..Look::default()
        }
        .checked();
        assert_eq!(low.shadows.elevation, MIN_ELEVATION);
        assert_eq!(low.shadows.occlusion, Shadows::default().occlusion);
        // straight up at 90 degrees; from the viewer at azimuth 0
        let up = Shadows {
            elevation: 90.0,
            ..Shadows::default()
        };
        assert!((up.sun_dir()[1] - 1.0).abs() < 1e-6);
        let front = Shadows {
            azimuth: 0.0,
            elevation: 5.0,
            ..Shadows::default()
        };
        assert!(front.sun_dir()[2] > 0.99);
    }
}
