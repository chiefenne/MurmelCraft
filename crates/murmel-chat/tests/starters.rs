//! The starter scripts, run as the chat runs them: put into scripts/,
//! judged, and behind the fence where the system has one.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::time::Duration;

use murmel_chat::conversation::Outcome;
use murmel_chat::policy::{Kind, Roots};
use murmel_chat::{files, python};
use serde_json::json;

/// A straight fin on each side of a round bar, in a slab of air, with the
/// textbook temperature: cosh(m (L - x)) / cosh(m L).
const MAKE_RESULT: &str = r#"
import h5py, numpy as np
R, L, t, m, hot, cold = 0.010, 0.020, 0.001, 60.0, 333.15, 293.15
x = np.linspace(-0.032, 0.032, 257)
y = np.linspace(-0.012, 0.012, 97)
z = np.array([0.0, 0.001])
nx, ny = len(x) - 1, len(y) - 1
P = np.array([(a, b, c) for c in z for b in y for a in x])
i, j = [a.ravel() for a in np.meshgrid(np.arange(nx), np.arange(ny))]
a = j * (nx + 1) + i
up = (nx + 1) * (ny + 1)
base = np.stack([a, a + 1, a + nx + 2, a + nx + 1], axis=1)
C = np.hstack([base, base + up])
c = P[C].mean(axis=1)
r = np.hypot(c[:, 0], c[:, 1])
solid = (r < R) | ((abs(c[:, 1]) < t / 2) & (abs(c[:, 0]) < R + L))
s = np.clip(abs(c[:, 0]) - R, 0, L)
T = np.where(solid, hot + (cold - hot) * np.cosh(m * (L - s)) / np.cosh(m * L), hot)
with h5py.File("runs/fields.vtkhdf", "w") as f:
    g = f.create_group("VTKHDF/internal")
    g["Points"], g["Connectivity"] = P, C.ravel()
    g["Offsets"], g["Types"] = np.arange(len(C) + 1) * 8, np.full(len(C), 12, "u1")
    for k, n in (("Points", len(P)), ("Cells", len(C)), ("ConnectivityIds", C.size)):
        g["NumberOf" + k] = [n]
    g["CellData/temperature"], g["CellData/zone"] = T, np.where(solid, 0, 1)
    g["FieldData/zone_names"] = [b"0=metal", b"1=air"]
print((2 * np.tanh(m * L) / m + t / np.cosh(m * L)) / (2 * L + t))
"#;

const LOOK: &str = r#"
import h5py, numpy as np
with h5py.File("runs/fins.vtkhdf") as f:
    d = f["VTKHDF/internal/CellData"]
    e, l = d["fin_efficiency"][:], d["fin_local"][:]
print(np.isfinite(e).sum(), np.unique(np.round(e[np.isfinite(e)], 4)).size, round(float(np.nanmax(l)), 1))
"#;

fn run(name: &str, args: &[&str], roots: &Roots, chosen: &str) -> Outcome {
    let j = python::judge(
        "python.run",
        &json!({"script": name, "args": args}),
        roots,
        chosen,
    );
    assert_eq!(j.kind, Kind::Python, "{}", j.why);
    let o = python::call_later("python.run", &j.input, roots, chosen)
        .outcome
        .recv_timeout(Duration::from_secs(120))
        .unwrap();
    assert!(o.ok, "{name}: {o:?}");
    o
}

fn take(name: &str, roots: &Roots) {
    let t = files::tools()
        .into_iter()
        .find(|t| t.name == files::STARTER)
        .unwrap();
    let j = files::judge(&t, &json!({"name": name}), roots);
    let o = files::call(files::STARTER, &j.input, roots);
    assert!(o.ok, "{o:?}");
}

/// Invariant: each starter script runs behind the fence as it is handed
/// out, and the fin efficiency of a fin with the textbook temperature is
/// the formula's within 1 %. Skipped unless `MURMEL_STARTER_PYTHON` names
/// a Python with numpy, h5py and build123d; run it by hand after a change
/// of a starter script or of the fence.
#[test]
fn the_starters_run_when_a_python_is_named() {
    let Ok(py) = std::env::var("MURMEL_STARTER_PYTHON") else {
        eprintln!("MURMEL_STARTER_PYTHON not set: the starter scripts are not tried");
        return;
    };
    // not in the folder for temporary files, which a fence replaces
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/fence-tests")
        .join(format!("starters-{}", std::process::id()));
    for d in ["scripts", "runs", "exports"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
    }
    let home = home.canonicalize().unwrap();
    let roots = Roots {
        home: Some(home.clone()),
        ..Default::default()
    };

    take("fin_efficiency.py", &roots);
    std::fs::write(home.join("scripts/make.py"), MAKE_RESULT).unwrap();
    std::fs::write(home.join("scripts/look.py"), LOOK).unwrap();
    let printed = |o: &Outcome| o.result["output"].as_str().unwrap().to_string();
    let exact: f64 = printed(&run("make.py", &[], &roots, &py))
        .trim()
        .parse()
        .unwrap();
    let o = run(
        "fin_efficiency.py",
        &[
            "runs/fields.vtkhdf",
            "runs/fins.vtkhdf",
            "--radius",
            "0.010",
            "--angles",
            "0",
            "180",
            "--air",
            "333.15",
        ],
        &roots,
        &py,
    );
    let text = printed(&o);
    let got: f64 = text
        .lines()
        .find_map(|l| l.strip_prefix("all 2 fins: "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        (got / exact - 1.0).abs() < 0.01,
        "{got} for {exact}\n{text}"
    );
    assert_eq!(o.result["files"], json!(["runs/fins.vtkhdf"]));
    let seen = printed(&run("look.py", &[], &roots, &py));
    // 2 fins of 80 x 4 cells, one value, and 1 at the root
    assert_eq!(seen.trim(), "640 1 1.0");

    take("finned_pipe.py", &roots);
    let o = run("finned_pipe.py", &["--length", "6"], &roots, &py);
    assert!(printed(&o).starts_with("1 solid, 1638.8 mm³"), "{o:?}");
    assert_eq!(
        o.result["files"],
        json!(["exports/finned_pipe.step", "exports/finned_pipe.stl"])
    );
    let _ = std::fs::remove_dir_all(home);
}
