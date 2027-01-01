//! The file endings of the formats of other tools, for the dialogs of
//! File ▸ Import and the toolbar's Import button. Both cases are listed:
//! some systems' dialogs tell them apart.

pub(crate) const STEP: &[&str] = &["step", "stp", "STEP", "STP"];
pub(crate) const STL: &[&str] = &["stl", "STL"];
pub(crate) const VTK: &[&str] = &["vtu", "vtkhdf", "hdf", "h5"];
pub(crate) const FLUENT: &[&str] = &["msh", "MSH"];
/// The empty file ParaView knows an OpenFOAM case by.
pub(crate) const OPENFOAM: &[&str] = &["foam", "OpenFOAM"];

/// Every format, with the key of its filter's name.
pub(crate) const ALL: [(&str, &[&str]); 5] = [
    ("import-filter-step", STEP),
    ("import-filter-stl", STL),
    ("import-filter-vtk", VTK),
    ("import-filter-fluent", FLUENT),
    ("import-filter-openfoam", OPENFOAM),
];

/// The endings of every format, the first filter of the Import dialog.
pub(crate) fn every() -> Vec<&'static str> {
    ALL.iter().flat_map(|(_, e)| e.iter().copied()).collect()
}

/// Whether `path` is a folder without an OpenFOAM mesh.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn only_a_folder(path: &std::path::Path) -> bool {
    path.is_dir() && murmel_mesh::polymesh::polymesh_dir(path).is_err()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures")
    }

    /// Invariant: a file the Import dialog lets you pick is read, whatever
    /// its format and the case of its ending. Breaks if an ending is listed
    /// that no reader takes (the file would be offered, then refused); the
    /// readers' own tests open their fixtures under one ending each.
    #[test]
    fn every_ending_of_the_import_dialog_is_read() {
        let dir = std::env::temp_dir().join(format!("murmel-import-{}", std::process::id()));
        for (key, endings) in ALL {
            for (i, ending) in endings.iter().enumerate() {
                let case = dir.join(key).join(i.to_string());
                std::fs::create_dir_all(&case).unwrap();
                let file = case.join(format!("part.{ending}"));
                let from = match (key, *ending) {
                    ("import-filter-step", _) => "step/elbow.step",
                    ("import-filter-stl", _) => "stl/box-named.stl",
                    ("import-filter-vtk", "vtu") => "channel/foehncraft.vtu",
                    ("import-filter-vtk", _) => "vtkhdf/channel_fields.vtkhdf",
                    ("import-filter-fluent", _) => "fluent/channel_hex.msh",
                    ("import-filter-openfoam", _) => {
                        let poly = case.join("constant/polyMesh");
                        std::fs::create_dir_all(&poly).unwrap();
                        let from = fixtures().join("openfoam/channel_ascii/constant/polyMesh");
                        for f in std::fs::read_dir(from).unwrap() {
                            let f = f.unwrap();
                            std::fs::copy(f.path(), poly.join(f.file_name())).unwrap();
                        }
                        std::fs::write(&file, "").unwrap();
                        ""
                    }
                    _ => panic!("{key}: name a fixture"),
                };
                if !from.is_empty() {
                    std::fs::copy(fixtures().join(from), &file).unwrap();
                }
                let read = murmel_mesh::read(&file);
                assert!(read.is_ok(), ".{ending}: {:?}", read.err());
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: the Import dialog takes an OpenFOAM case, its `constant`
    /// and its `polyMesh` folder, and looks into any other folder. Breaks
    /// if a plain folder were opened as a mesh (an error for a click that
    /// means "go in"), or a case were only looked into.
    #[test]
    fn only_folders_without_a_mesh_are_looked_into() {
        let case = fixtures().join("openfoam/channel_ascii");
        for dir in ["", "constant", "constant/polyMesh"] {
            assert!(!only_a_folder(&case.join(dir)), "{dir}");
        }
        assert!(only_a_folder(&fixtures().join("stl")));
        assert!(!only_a_folder(&fixtures().join("stl/box-named.stl")));
    }
}
