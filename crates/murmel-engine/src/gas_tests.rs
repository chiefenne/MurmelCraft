use murmel_mesh::field::{Field, Results};

use super::*;
use crate::field::Component;

/// The honeycomb with a field that grows along x from 0 to 1 in its
/// cells, `heat` (300 to 2300 K), and the pressure on its boundary.
fn lit() -> (Mesh, FieldSet) {
    let mesh = murmel_mesh::synth::honeycomb(10);
    let b = mesh.bounds();
    let x: Vec<f64> = (0..mesh.cell_count())
        .map(|c| {
            let p = crate::inspect::cell_centroid(&mesh, c);
            (p[0] - b.min[0]) / (b.max[0] - b.min[0])
        })
        .collect();
    let field = |name: &str, location, values: Vec<f64>| Field {
        name: name.into(),
        location,
        components: 1,
        unit: None,
        values,
    };
    let heat = x.iter().map(|v| 300.0 + 2000.0 * v).collect();
    let wall = vec![1.0; mesh.boundary.len()];
    let set = FieldSet::new(Results {
        fields: vec![
            field("along", Location::Cell, x),
            field("Temperature", Location::Cell, heat),
            field("soot", Location::Boundary, wall),
        ],
        ..Results::default()
    });
    (mesh, set)
}

fn part(name: &str, from: f64, to: f64, amount: f64) -> Part {
    Part {
        field: FieldChoice {
            name: name.into(),
            component: Component::Magnitude,
        },
        from,
        to,
        enabled: true,
        power: 1.0,
        amount,
        color: Rgb([255, 255, 255]),
        temperature: None,
    }
}

fn f16(b: u16) -> f32 {
    let (e, m) = (i32::from(b >> 10 & 31), f32::from(b & 1023));
    if e == 0 {
        m * 2f32.powi(-24)
    } else {
        (1.0 + m / 1024.0) * 2f32.powi(e - 15)
    }
}

/// Invariant: a part is absent where its field is at `from`, full at
/// `to`, grows between as its power says, and its grid is cut to where
/// it is. Breaks when the strength is turned round, the amount is taken
/// per grid cell instead of per length, or the box is cut too far. The
/// render tests see the picture, not the grid.
#[test]
fn a_part_follows_its_field() {
    let (mesh, set) = lit();
    let mut g = Gas::new(Detail::Normal);
    g.smoke = Some(part("along", 0.5, 1.0, 2.0));
    let d = grid(&mesh, &set, &g, [0.0; 3]).unwrap();
    assert_eq!((d.emits, d.light.len()), (0.0, d.sent.len()));
    let full = (1.0 / depth(&mesh, 2.0)) as f32;
    assert!((d.loses / full - 1.0).abs() < 0.2, "{} {full}", d.loses);
    // (the empty half is left out)
    let b = mesh.bounds();
    let middle = 0.5 * (b.min[0] + b.max[0]) as f32;
    let cell = (b.max[0] - b.min[0]) as f32 / 10.0;
    assert!(
        (d.lo[0] - middle).abs() < 2.0 * cell,
        "{} {middle}",
        d.lo[0]
    );
    // along the middle row it grows
    let [nx, ny, nz] = d.dims.map(|n| n as usize);
    let row = (nz / 2 * ny + ny / 2) * nx;
    let at = |x: usize| f16(d.light[row + x][3]);
    assert!(at(nx / 4) < at(nx / 2) && at(nx / 2) < at(3 * nx / 4));
    assert!((at(nx / 2) - 0.5).abs() < 0.1, "{}", at(nx / 2));
    // steeper: less in the middle
    g.smoke.as_mut().unwrap().power = 2.0;
    let p = g.smoke.as_ref().unwrap();
    assert_eq!(p.strength(0.75), 0.25);
    assert_eq!((p.strength(0.5), p.strength(3.0)), (0.0, 1.0));
    assert_eq!(p.strength(f64::NAN), 0.0);
    // nothing anywhere: no grid
    g.smoke = Some(part("along", 5.0, 6.0, 1.0));
    assert!(grid(&mesh, &set, &g, [0.0; 3]).is_none());
}

/// Invariant: a glowing body is red at 1000 K, orange near 2000 K and
/// white near 6500 K, as tables of Planck's law under the standard
/// observer give (sRGB 1000 K: no green to speak of; 2000 K about 255,
/// 137, 14; 6500 K about 255, 249, 253). Breaks with a wrong constant or
/// matrix. No picture is compared with numbers from elsewhere.
#[test]
fn glowing_bodies_have_their_colour() {
    let srgb = |t| {
        black_body(t).map(|l| {
            let v = if l <= 0.003_130_8 {
                12.92 * l
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            };
            (255.0 * v).round() as u8
        })
    };
    let near = |a: [u8; 3], b: [u8; 3]| (0..3).all(|k| a[k].abs_diff(b[k]) <= 12);
    let red = srgb(1000.0);
    assert!(red[0] == 255 && red[1] < 70 && red[2] == 0, "{red:?}");
    assert!(near(srgb(2000.0), [255, 137, 14]), "{:?}", srgb(2000.0));
    assert!(near(srgb(6500.0), [255, 249, 253]), "{:?}", srgb(6500.0));
    let t = hue(glowing(), 2004.0);
    let (a, b) = (black_body(2000.0), black_body(2010.0));
    assert!((0..3).all(|k| (t[k] - (0.6 * a[k] + 0.4 * b[k])).abs() < 1e-5));
}

/// Invariant: fields are found by name, never one of the boundary, and
/// the same gas in the same fields is one grid (so a turn of the view
/// uploads nothing), another setting a new one.
#[test]
fn the_grid_is_made_once() {
    let (mesh, set) = lit();
    assert_eq!(find_field(&set, Kind::Fire).as_deref(), Some("Temperature"));
    assert_eq!(find_field(&set, Kind::Smoke), None);
    let (from, to) = range(Kind::Fire, 300.0, 2200.0);
    assert_eq!((from, to), (1300.0, 2200.0));
    let mut g = Gas::new(Detail::Normal);
    g.fire = Some(part("Temperature", from, to, 1.0));
    let slot = GasSlot::default();
    let a = slot.grid(&mesh, &set, &g, [0.0; 3]).unwrap();
    assert!(a.sent.is_empty() && a.loses == 0.0 && a.emits > 0.0);
    let b = slot.grid(&mesh, &set, &g, [0.0; 3]).unwrap();
    assert!(Arc::ptr_eq(&a, &b));
    g.fire.as_mut().unwrap().amount = 2.0;
    let c = slot.grid(&mesh, &set, &g, [0.0; 3]).unwrap();
    assert!((c.emits / a.emits - 2.0).abs() < 1e-3);
}
