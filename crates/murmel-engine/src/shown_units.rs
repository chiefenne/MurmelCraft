//! The units field values are shown in. Files, tools and the session keep
//! the unit of the file (SI for FoehnCraft's results); only what a person
//! reads or types in the window and sees in an exported picture is
//! converted. Temperatures show in °C unless you choose another unit, every
//! other quantity as the file has it (the maintainer's ask of 2027-01-01).
//!
//! A quantity is found by the unit the file states; where one unit serves
//! two quantities (K for a temperature and for a difference of two, Pa for
//! a pressure and for a stress) the field's name decides. A field without a
//! unit is never converted.
//!
//! Factors: the International System of Units (BIPM, 9th edition, 2019) and
//! the exact definitions of the foot, the pound and the standard
//! atmosphere in NIST Special Publication 811 (2008), appendix B.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What a value measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    Temperature,
    /// A difference, a fluctuation: converted without the offset.
    TemperatureDifference,
    Pressure,
    /// Wall shear and other stresses.
    Stress,
    Velocity,
    Length,
    Time,
    Density,
    DynamicViscosity,
    KinematicViscosity,
    HeatFlux,
    HeatTransfer,
    /// Kinetic energy of turbulence, kinematic pressure, enthalpy.
    SpecificEnergy,
    Mass,
    MassFlow,
    /// Mass, mole and volume fractions.
    Fraction,
}

/// A unit: `SI value = shown × scale + offset`.
#[derive(Debug, PartialEq)]
pub struct Unit {
    /// As shown, and as settings.toml and the tools name it.
    pub symbol: &'static str,
    pub scale: f64,
    pub offset: f64,
    /// Other spellings in files and tool calls; powers, dots, brackets and
    /// spaces need none ([`plain`]).
    aliases: &'static [&'static str],
}

const fn unit(symbol: &'static str, scale: f64, aliases: &'static [&'static str]) -> Unit {
    Unit {
        symbol,
        scale,
        offset: 0.0,
        aliases,
    }
}

const FAHRENHEIT: f64 = 5.0 / 9.0;

const TEMPERATURE: &[Unit] = &[
    unit("K", 1.0, &["kelvin"]),
    Unit {
        symbol: "°C",
        scale: 1.0,
        offset: 273.15,
        aliases: &["degC", "deg C", "celsius", "Celsius"],
    },
    Unit {
        symbol: "°F",
        scale: FAHRENHEIT,
        offset: 459.67 * FAHRENHEIT,
        aliases: &["degF", "deg F", "fahrenheit", "Fahrenheit"],
    },
];
const DIFFERENCE: &[Unit] = &[
    unit("K", 1.0, &["kelvin"]),
    unit("°C", 1.0, &["degC", "deg C", "celsius", "Celsius"]),
    unit(
        "°F",
        FAHRENHEIT,
        &["degF", "deg F", "fahrenheit", "Fahrenheit"],
    ),
];
const PRESSURE: &[Unit] = &[
    unit("Pa", 1.0, &["N/m2"]),
    unit("hPa", 1e2, &[]),
    unit("kPa", 1e3, &[]),
    unit("MPa", 1e6, &[]),
    unit("mbar", 1e2, &[]),
    unit("bar", 1e5, &[]),
    unit("atm", 101_325.0, &[]),
    unit("psi", 6_894.757_293_168, &[]),
];
const STRESS: &[Unit] = &[
    unit("Pa", 1.0, &["N/m2"]),
    unit("mPa", 1e-3, &[]),
    unit("kPa", 1e3, &[]),
    unit("MPa", 1e6, &["N/mm2"]),
    unit("psi", 6_894.757_293_168, &[]),
];
const VELOCITY: &[Unit] = &[
    unit("m/s", 1.0, &["m s-1"]),
    unit("cm/s", 1e-2, &[]),
    unit("mm/s", 1e-3, &[]),
    unit("km/h", 1.0 / 3.6, &["kph"]),
    unit("ft/s", 0.3048, &["fps"]),
    unit("mph", 0.447_04, &["mi/h"]),
    unit("kn", 1852.0 / 3600.0, &["kt"]),
];
const LENGTH: &[Unit] = &[
    unit("m", 1.0, &[]),
    unit("cm", 1e-2, &[]),
    unit("mm", 1e-3, &[]),
    unit("µm", 1e-6, &["micron"]),
    unit("in", 0.0254, &["inch"]),
    unit("ft", 0.3048, &[]),
];
const TIME: &[Unit] = &[
    unit("s", 1.0, &["sec"]),
    unit("ms", 1e-3, &[]),
    unit("µs", 1e-6, &[]),
    unit("min", 60.0, &[]),
    unit("h", 3600.0, &[]),
];
const DENSITY: &[Unit] = &[
    unit("kg/m³", 1.0, &["kg m-3"]),
    unit("g/cm³", 1e3, &["kg/l", "kg/L"]),
    unit("lb/ft³", 0.453_592_37 / 0.028_316_846_592, &[]),
];
const DYNAMIC: &[Unit] = &[
    unit("Pa s", 1.0, &["kg/(m s)", "kg/m/s", "N s/m2"]),
    unit("mPa s", 1e-3, &[]),
    unit("cP", 1e-3, &[]),
];
const KINEMATIC: &[Unit] = &[
    unit("m²/s", 1.0, &["m2 s-1"]),
    unit("mm²/s", 1e-6, &[]),
    unit("cSt", 1e-6, &[]),
];
const BTU: f64 = 1_055.055_852_62;
const FT2: f64 = 0.092_903_04;
const HEAT_FLUX: &[Unit] = &[
    unit("W/m²", 1.0, &["W m-2"]),
    unit("kW/m²", 1e3, &[]),
    unit("MW/m²", 1e6, &[]),
    unit("W/cm²", 1e4, &[]),
    unit("BTU/(h ft²)", BTU / 3600.0 / FT2, &["BTU/h/ft2"]),
];
const HEAT_TRANSFER: &[Unit] = &[
    unit("W/(m² K)", 1.0, &["W/m2/K", "W m-2 K-1"]),
    unit("kW/(m² K)", 1e3, &["kW/m2/K"]),
    unit(
        "BTU/(h ft² °F)",
        BTU / 3600.0 / FT2 / FAHRENHEIT,
        &["BTU/h/ft2/F"],
    ),
];
const ENERGY: &[Unit] = &[
    unit("m²/s²", 1.0, &["m2 s-2"]),
    unit("J/kg", 1.0, &[]),
    unit("kJ/kg", 1e3, &[]),
];
const MASS: &[Unit] = &[
    unit("kg", 1.0, &[]),
    unit("g", 1e-3, &[]),
    unit("mg", 1e-6, &[]),
    unit("µg", 1e-9, &[]),
    unit("lb", 0.453_592_37, &["lbm"]),
];
const MASS_FLOW: &[Unit] = &[
    unit("kg/s", 1.0, &["kg s-1"]),
    unit("g/s", 1e-3, &[]),
    unit("kg/h", 1.0 / 3600.0, &[]),
    unit("lb/s", 0.453_592_37, &["lbm/s"]),
];
const FRACTION: &[Unit] = &[
    unit("-", 1.0, &["1", "kg/kg", "mol/mol", "m3/m3"]),
    unit("%", 1e-2, &["percent"]),
    unit("ppm", 1e-6, &[]),
];

impl Quantity {
    pub const ALL: [Quantity; 16] = [
        Quantity::Temperature,
        Quantity::TemperatureDifference,
        Quantity::Pressure,
        Quantity::Stress,
        Quantity::Velocity,
        Quantity::Length,
        Quantity::Time,
        Quantity::Density,
        Quantity::DynamicViscosity,
        Quantity::KinematicViscosity,
        Quantity::HeatFlux,
        Quantity::HeatTransfer,
        Quantity::SpecificEnergy,
        Quantity::Mass,
        Quantity::MassFlow,
        Quantity::Fraction,
    ];

    /// As settings.toml, the tools and the translation keys name it.
    pub fn key(self) -> &'static str {
        match self {
            Quantity::Temperature => "temperature",
            Quantity::TemperatureDifference => "temperature_difference",
            Quantity::Pressure => "pressure",
            Quantity::Stress => "stress",
            Quantity::Velocity => "velocity",
            Quantity::Length => "length",
            Quantity::Time => "time",
            Quantity::Density => "density",
            Quantity::DynamicViscosity => "dynamic_viscosity",
            Quantity::KinematicViscosity => "kinematic_viscosity",
            Quantity::HeatFlux => "heat_flux",
            Quantity::HeatTransfer => "heat_transfer",
            Quantity::SpecificEnergy => "specific_energy",
            Quantity::Mass => "mass",
            Quantity::MassFlow => "mass_flow",
            Quantity::Fraction => "fraction",
        }
    }

    /// Its units, the SI one first.
    pub fn units(self) -> &'static [Unit] {
        match self {
            Quantity::Temperature => TEMPERATURE,
            Quantity::TemperatureDifference => DIFFERENCE,
            Quantity::Pressure => PRESSURE,
            Quantity::Stress => STRESS,
            Quantity::Velocity => VELOCITY,
            Quantity::Length => LENGTH,
            Quantity::Time => TIME,
            Quantity::Density => DENSITY,
            Quantity::DynamicViscosity => DYNAMIC,
            Quantity::KinematicViscosity => KINEMATIC,
            Quantity::HeatFlux => HEAT_FLUX,
            Quantity::HeatTransfer => HEAT_TRANSFER,
            Quantity::SpecificEnergy => ENERGY,
            Quantity::Mass => MASS,
            Quantity::MassFlow => MASS_FLOW,
            Quantity::Fraction => FRACTION,
        }
    }

    /// The unit `name` (its symbol or another spelling) of this quantity.
    pub fn unit(self, name: &str) -> Option<&'static Unit> {
        let want = plain(name);
        self.units()
            .iter()
            .find(|u| plain(u.symbol) == want || u.aliases.iter().any(|a| plain(a) == want))
    }

    /// The unit it shows in when you chose none: °C for a temperature;
    /// `None`: as the file has it.
    pub fn built_in(self) -> Option<&'static Unit> {
        match self {
            Quantity::Temperature => self.unit("°C"),
            _ => None,
        }
    }

    /// What field `name` in `unit` measures, and that unit; `None` for a
    /// unit no quantity has.
    pub fn of(name: &str, unit: &str) -> Option<(Quantity, &'static Unit)> {
        let words = words(name);
        let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
        let fits = |q: Quantity| match q {
            Quantity::Temperature => is_temperature(name, &words),
            Quantity::Stress => has(&["shear", "stress", "tau"]),
            Quantity::Fraction => has(&["fraction"]),
            _ => true,
        };
        // Those the name has a say in come first.
        let order = [Quantity::Temperature, Quantity::Stress]
            .into_iter()
            .chain(Quantity::ALL);
        order
            .filter(|&q| fits(q))
            .find_map(|q| q.unit(unit).map(|u| (q, u)))
    }
}

/// The words of a field's name, in lower case: `rms_temperature`,
/// `t-wall`, `wallTemperature`.
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut small = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || (small && c.is_uppercase()) {
            out.push(String::new());
        }
        small = c.is_lowercase();
        if c.is_alphanumeric()
            && let Some(w) = out.last_mut()
        {
            w.extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Whether a field of temperatures holds temperatures, not differences of
/// them. In doubt it does not: a difference shown 273 too low is wrong, a
/// temperature left in K is not.
fn is_temperature(name: &str, words: &[String]) -> bool {
    const DIFFERENCE: &[&str] = &[
        "rms",
        "std",
        "stddev",
        "sd",
        "sigma",
        "var",
        "variance",
        "diff",
        "difference",
        "delta",
        "dt",
        "fluctuation",
        "prime",
        "rise",
        "drop",
        "jump",
        "swing",
        "amplitude",
        "change",
        "excess",
        "superheat",
        "subcooling",
        "error",
        "residual",
        "uncertainty",
        "spread",
        "range",
        "gradient",
    ];
    if words.iter().any(|w| DIFFERENCE.contains(&w.as_str()))
        || words.windows(2).any(|w| w[0] == "d" && w[1] == "t")
    {
        return false;
    }
    name.to_lowercase().contains("temp")
        || words
            .iter()
            .any(|w| matches!(w.as_str(), "t" | "tw" | "tp" | "twall" | "tmean" | "tsat"))
}

/// A unit's text without what writers differ in: spaces, dots, brackets
/// and carets go, raised digits become digits, the two micro signs one.
fn plain(u: &str) -> String {
    u.chars()
        .filter_map(|c| {
            Some(match c {
                ' ' | '·' | '⋅' | '*' | '^' | '(' | ')' | '[' | ']' => return None,
                '²' => '2',
                '³' => '3',
                '⁻' | '−' => '-',
                '¹' => '1',
                'μ' => 'µ',
                c => c,
            })
        })
        .collect()
}

/// The units chosen, by quantity; a unit is its symbol.
pub type Chosen = BTreeMap<Quantity, String>;

/// The units values are shown in: your defaults, and what you chose for
/// now on a colour bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Units {
    /// `[units]` in settings.toml (`settings.set_units`).
    pub defaults: Chosen,
    /// Chosen for this session (`display.set_unit`); wins.
    pub now: Chosen,
}

impl Units {
    /// The default unit of `q`: yours, else the built-in one; `None`: as
    /// the file has it.
    pub fn default_of(&self, q: Quantity) -> Option<&'static Unit> {
        self.defaults
            .get(&q)
            .and_then(|u| q.unit(u))
            .or_else(|| q.built_in())
    }

    /// How values of field `name` in `unit` are shown.
    pub fn show(&self, name: &str, unit: Option<&str>) -> Shown {
        let as_it_is = |quantity| Shown {
            quantity,
            unit: unit.map(str::to_string),
            factor: 1.0,
            offset: 0.0,
        };
        let Some((q, file)) = unit.and_then(|u| Quantity::of(name, u)) else {
            return as_it_is(None);
        };
        let chosen = self.now.get(&q).and_then(|u| q.unit(u));
        match chosen.or_else(|| self.default_of(q)) {
            Some(u) if u != file => Shown {
                quantity: Some(q),
                unit: Some(u.symbol.to_string()),
                factor: file.scale / u.scale,
                offset: (file.offset - u.offset) / u.scale,
            },
            _ => as_it_is(Some(q)),
        }
    }
}

/// Check choices typed in a file or a call: every unit must be one of its
/// quantity; spellings become symbols.
pub fn checked(chosen: &Chosen) -> Result<Chosen, String> {
    chosen
        .iter()
        .map(|(&q, u)| {
            let known = q.unit(u).ok_or_else(|| {
                let all: Vec<&str> = q.units().iter().map(|u| u.symbol).collect();
                format!("{} has no unit {u}; there are {}", q.key(), all.join(", "))
            })?;
            Ok((q, known.symbol.to_string()))
        })
        .collect()
}

/// How the values of one field are shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub quantity: Option<Quantity>,
    /// The unit shown: the one chosen, or the file's own text.
    pub unit: Option<String>,
    factor: f64,
    offset: f64,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            quantity: None,
            unit: None,
            factor: 1.0,
            offset: 0.0,
        }
    }
}

impl Shown {
    /// The value shown for `v` of the file.
    pub fn to(&self, v: f64) -> f64 {
        v * self.factor + self.offset
    }

    /// The value of the file for `v` as shown (typed, or clicked on a
    /// colour bar).
    pub fn from(&self, v: f64) -> f64 {
        (v - self.offset) / self.factor
    }

    /// The unit of the quantity the values are shown in now.
    pub fn now(&self) -> Option<&'static Unit> {
        self.quantity?.unit(self.unit.as_deref()?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    /// Invariant: without a choice a temperature shows in °C and every
    /// other quantity as the file has it, unit text included; a unit
    /// nobody knows, and a field without one, stay as they are.
    #[test]
    fn temperature_is_celsius_by_default_the_rest_as_in_the_file() {
        let u = Units::default();
        let t = u.show("temperature", Some("K"));
        assert_eq!(t.unit.as_deref(), Some("°C"));
        near(t.to(293.15), 20.0);
        near(t.from(20.0), 293.15);
        for (name, unit) in [
            ("pressure", "Pa"),
            ("k", "m2/s2"),
            ("velocity", "m/s"),
            ("vorticity", "1/s"),
            ("turbulent_heat_flux", "K m/s"),
        ] {
            let s = u.show(name, Some(unit));
            assert_eq!((s.unit.as_deref(), s.to(3.7)), (Some(unit), 3.7), "{name}");
        }
        let none = u.show("temperature", None);
        assert_eq!((none.unit.clone(), none.to(300.0)), (None, 300.0));
        // A file already in °C is not converted twice.
        near(u.show("temperature", Some("degC")).to(20.0), 20.0);
    }

    /// Invariant: a difference of temperatures never gets the offset, in
    /// whatever unit; breaks when a name of FoehnCraft's moves to the
    /// other side.
    #[test]
    fn differences_get_no_offset() {
        for n in [
            "temperature",
            "T",
            "mean_temperature",
            "wall_temperature",
            "part_mean_T",
            "t_wall",
            "wallTemperature",
            "inlet.temperature_mass",
        ] {
            assert_eq!(
                Quantity::of(n, "K").unwrap().0,
                Quantity::Temperature,
                "{n}"
            );
        }
        for n in [
            "rms_temperature",
            "temperature_rms",
            "temperature_rise",
            "delta_T",
            "dT",
            "swing_max",
            "march_jump",
        ] {
            let q = Quantity::of(n, "K").unwrap().0;
            assert_eq!(q, Quantity::TemperatureDifference, "{n}");
        }
        let mut u = Units::default();
        u.now.insert(Quantity::TemperatureDifference, "°F".into());
        near(u.show("rms_temperature", Some("K")).to(5.0), 9.0);
        assert_eq!(
            Quantity::of("wall_shear", "Pa").unwrap().0,
            Quantity::Stress
        );
        assert_eq!(
            Quantity::of("pressure", "Pa").unwrap().0,
            Quantity::Pressure
        );
        assert_eq!(Quantity::of("y_plus", "-"), None);
    }

    /// Invariant: the choice for now wins over your default, your default
    /// over the built-in one; known conversions come out right.
    #[test]
    fn choices_and_factors() {
        let mut u = Units::default();
        u.defaults.insert(Quantity::Pressure, "bar".into());
        near(u.show("pressure", Some("Pa")).to(250_000.0), 2.5);
        u.now.insert(Quantity::Pressure, "psi".into());
        near(u.show("pressure", Some("Pa")).to(6_894.757_293_168), 1.0);
        for (q, unit, si, shown) in [
            (Quantity::Temperature, "°F", 373.15, 212.0),
            (Quantity::Temperature, "°F", 273.15, 32.0),
            (Quantity::Velocity, "km/h", 10.0, 36.0),
            (Quantity::Velocity, "mph", 0.44704, 1.0),
            (Quantity::Length, "µm", 5e-5, 50.0),
            (Quantity::Density, "g/cm³", 998.0, 0.998),
            (Quantity::HeatFlux, "BTU/(h ft²)", 3.154_590_745, 1.0),
            (Quantity::HeatTransfer, "BTU/(h ft² °F)", 5.678_263_341, 1.0),
            (Quantity::Fraction, "%", 0.25, 25.0),
        ] {
            let x = q.unit(unit).unwrap();
            let got = (si - x.offset) / x.scale;
            assert!(
                (got - shown).abs() < 1e-8 * shown.abs().max(1.0),
                "{unit}: {got}"
            );
        }
    }

    /// Invariant: spellings of one unit are one unit, whole and part are
    /// not (mPa is not MPa), no two units of a quantity share a spelling,
    /// and a wrong unit is refused with the list.
    #[test]
    fn spellings() {
        for (q, a, b) in [
            (Quantity::HeatTransfer, "W/(m^2*K)", "W/(m² K)"),
            (Quantity::HeatTransfer, "W/m²/K", "W/(m² K)"),
            (Quantity::KinematicViscosity, "m^2/s", "m²/s"),
            (Quantity::DynamicViscosity, "Pa·s", "Pa s"),
            (Quantity::Length, "μm", "µm"),
            (Quantity::Density, "kg/m3", "kg/m³"),
        ] {
            assert_eq!(q.unit(a).map(|u| u.symbol), Some(b));
        }
        near(Quantity::Stress.unit("mPa").unwrap().scale, 1e-3);
        for q in Quantity::ALL {
            let mut all: Vec<String> = q
                .units()
                .iter()
                .flat_map(|u| {
                    let own = std::iter::once(&u.symbol).chain(u.aliases);
                    own.map(|n| plain(n)).collect::<BTreeSet<_>>()
                })
                .collect();
            let n = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), n, "{}", q.key());
            assert!(q.units()[0].scale == 1.0 && q.units()[0].offset == 0.0);
        }
        let wrong = Chosen::from([(Quantity::Temperature, "bar".to_string())]);
        assert!(checked(&wrong).unwrap_err().contains("K, °C, °F"));
        let c = checked(&Chosen::from([(Quantity::Temperature, "degF".into())])).unwrap();
        assert_eq!(c[&Quantity::Temperature], "°F");
    }
}
