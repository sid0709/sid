//! A Python of this Mac: what starts it, what its programs have to read, and which packages it has.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// What a program that works on files is helped by most, each with the module it is imported as. Of
/// two Pythons the one with more of these is taken.
const FIRST: [(&str, &str); 9] = [
    ("openpyxl", "openpyxl"),
    ("pandas", "pandas"),
    ("numpy", "numpy"),
    ("matplotlib", "matplotlib.pyplot"),
    ("pillow", "PIL.Image"),
    ("pypdf", "pypdf"),
    ("python-docx", "docx"),
    ("python-pptx", "pptx"),
    ("reportlab", "reportlab.pdfgen.canvas"),
];

/// What else is worth knowing of.
const MORE: [(&str, &str); 24] = [
    ("xlsxwriter", "xlsxwriter"),
    ("xlrd", "xlrd"),
    ("odfpy", "odf.opendocument"),
    ("pdfplumber", "pdfplumber"),
    ("pymupdf", "fitz"),
    ("pypdfium2", "pypdfium2"),
    ("fpdf2", "fpdf"),
    ("lxml", "lxml.etree"),
    ("beautifulsoup4", "bs4"),
    ("pyyaml", "yaml"),
    ("jinja2", "jinja2"),
    ("markdown", "markdown"),
    ("python-dateutil", "dateutil.parser"),
    ("scipy", "scipy.stats"),
    ("scikit-learn", "sklearn"),
    ("statsmodels", "statsmodels.api"),
    ("sympy", "sympy"),
    ("networkx", "networkx"),
    ("polars", "polars"),
    ("pyarrow", "pyarrow"),
    ("duckdb", "duckdb"),
    ("seaborn", "seaborn"),
    ("plotly", "plotly.graph_objects"),
    ("opencv-python", "cv2"),
];

/// The names of the packages a Python is asked for.
pub(super) fn wanted() -> impl Iterator<Item = &'static str> {
    FIRST.iter().chain(&MORE).map(|(name, _)| *name)
}

/// What a Python says of itself (`ask.py`).
#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct Said {
    pub(super) version: [u32; 3],
    /// The folder it is installed in.
    base: PathBuf,
    /// Those of its packages.
    folders: Vec<PathBuf>,
    /// That of the packages the person installed for themselves.
    own: Option<PathBuf>,
    /// The version of each package it was asked for and has.
    packages: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Package {
    pub(super) name: &'static str,
    pub(super) module: &'static str,
    pub(super) version: String,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Python {
    /// What is started, by the name it has with every link followed.
    pub(super) program: PathBuf,
    /// All that it starts as, which is more than itself for one in a framework: that starts the app
    /// it holds in its own place.
    pub(super) starts: Vec<PathBuf>,
    /// Its library, its packages, and where those have the libraries they are linked with.
    pub(super) reads: Vec<PathBuf>,
    /// The folder with the packages the person installed for themselves, which an isolated Python
    /// does not look into.
    pub(super) own_packages: Option<PathBuf>,
    pub(super) version: [u32; 3],
    pub(super) packages: Vec<Package>,
    /// What a package keeps for the next time, by its name in its folder: matplotlib makes a list
    /// of the fonts, which takes it seconds.
    pub(super) kept: Vec<(PathBuf, Vec<u8>)>,
}

/// The parts of the folder a Python is installed in that its programs read. It may be one that
/// others keep their data in too, such as `/usr/local`.
const PARTS: [&str; 7] = [
    "bin",
    "lib",
    "share",
    "Resources",
    "Frameworks",
    "Python",
    "Python3",
];

/// Folders of programs and libraries that packages of a Python in the first are linked with.
const LINKED: [(&str, &[&str]); 3] = [
    ("/opt/homebrew", &["Cellar", "opt", "lib", "Frameworks"]),
    ("/usr/local", &["Cellar", "opt", "lib", "Frameworks"]),
    ("/opt/local", &["lib", "Library/Frameworks"]),
];

impl Python {
    /// The Python at `program`, by what it said; none when it is older than what programs are
    /// started with here can run on.
    pub(super) fn new(program: PathBuf, said: Said) -> Option<Self> {
        if said.version < [3, 8, 0] {
            return None;
        }
        let app = said.base.join("Resources/Python.app/Contents/MacOS/Python");
        let starts = std::iter::once(program.clone())
            .chain(app.canonicalize())
            .collect();
        let mut reads: Vec<PathBuf> = PARTS.iter().map(|part| said.base.join(part)).collect();
        for (root, parts) in LINKED {
            if program.starts_with(root) {
                reads.extend(parts.iter().map(|part| Path::new(root).join(part)));
            }
        }
        reads.extend(said.folders);
        reads.extend(said.own.clone());
        let packages = FIRST
            .iter()
            .chain(&MORE)
            .filter_map(|(name, module)| {
                let version = said.packages.get(*name)?.clone();
                Some(Package {
                    name,
                    module,
                    version,
                })
            })
            .collect();
        Some(Self {
            program,
            starts,
            reads: there(reads),
            own_packages: said.own,
            version: said.version,
            packages,
            kept: Vec::new(),
        })
    }

    /// How good it is for a program of the agent's: by its packages, then by how new it is.
    pub(super) fn worth(&self) -> (usize, usize, [u32; 3]) {
        let first = |package: &&Package| FIRST.iter().any(|(name, _)| *name == package.name);
        (
            self.packages.iter().filter(first).count(),
            self.packages.len(),
            self.version,
        )
    }

    /// What a run is told of it.
    pub(super) fn told(&self) -> String {
        let [major, minor, patch] = self.version;
        let packages: Vec<String> = self
            .packages
            .iter()
            .map(|package| {
                let short: Vec<&str> = package.version.splitn(3, '.').take(2).collect();
                format!("{} {}", package.name, short.join("."))
            })
            .collect();
        let has = if packages.is_empty() {
            "and no other packages".to_owned()
        } else {
            format!("and {}", packages.join(", "))
        };
        format!("Python {major}.{minor}.{patch} with its standard library {has}")
    }
}

/// Those of the places that are there, each by the name it was given and by the one it has with
/// every link followed: the closed-in process is allowed both.
fn there(places: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    for place in places {
        let Ok(followed) = place.canonicalize() else {
            continue;
        };
        for place in [place, followed] {
            if !all.contains(&place) {
                all.push(place);
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(version: [u32; 3], packages: &[(&str, &str)]) -> Said {
        let packages = packages
            .iter()
            .map(|(name, version)| ((*name).to_owned(), (*version).to_owned()))
            .collect();
        Said {
            version,
            packages,
            ..Said::default()
        }
    }

    fn python(version: [u32; 3], packages: &[(&str, &str)]) -> Python {
        Python::new("/x/bin/python3".into(), said(version, packages)).unwrap()
    }

    #[test]
    fn the_one_with_more_of_the_useful_packages_is_worth_more_and_then_the_newer() {
        let bare = python([3, 14, 7], &[]);
        let odds = python(
            [3, 13, 0],
            &[("lxml", "6.1"), ("jinja2", "3"), ("scipy", "1")],
        );
        let tables = python([3, 9, 6], &[("openpyxl", "3.1.5"), ("pandas", "2.2.3")]);
        let newer = python([3, 10, 0], &[("openpyxl", "3.1.5"), ("pandas", "2.2.3")]);
        let more = python(
            [3, 9, 6],
            &[("openpyxl", "3.1"), ("pandas", "2"), ("lxml", "6")],
        );
        let mut all = [&more, &bare, &newer, &tables, &odds];
        all.sort_by_key(|python| python.worth());
        let versions: Vec<_> = all
            .iter()
            .map(|python| (python.version, python.packages.len()))
            .collect();
        assert_eq!(
            versions,
            [
                ([3, 14, 7], 0),
                ([3, 13, 0], 3),
                ([3, 9, 6], 2),
                ([3, 10, 0], 2),
                ([3, 9, 6], 3)
            ]
        );
        assert!(Python::new("/x".into(), said([3, 7, 17], &[])).is_none());
    }

    #[test]
    fn a_run_is_told_the_version_and_the_packages() {
        let python = python([3, 12, 1], &[("pandas", "2.2.3"), ("lxml", "6.1.1.post2")]);
        assert_eq!(
            python.told(),
            "Python 3.12.1 with its standard library and pandas 2.2, lxml 6.1"
        );
        let bare = self::python([3, 12, 1], &[]);
        assert!(bare.told().ends_with("and no other packages"));
        let names: std::collections::HashSet<_> = wanted().collect();
        assert_eq!(names.len(), FIRST.len() + MORE.len(), "each is named once");
    }

    #[test]
    fn its_programs_read_its_library_and_not_what_else_is_in_the_folder_it_is_in() {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path().canonicalize().unwrap();
        for part in [
            "bin",
            "lib/python3.12/site-packages",
            "var/data",
            "etc",
            "own",
        ] {
            std::fs::create_dir_all(base.join(part)).unwrap();
        }
        std::os::unix::fs::symlink(base.join("own"), base.join("linked")).unwrap();
        let said = Said {
            version: [3, 12, 1],
            base: base.clone(),
            folders: vec![base.join("lib/python3.12/site-packages"), base.join("gone")],
            own: Some(base.join("linked")),
            packages: HashMap::new(),
        };
        let python = Python::new(base.join("bin/python3.12"), said).unwrap();
        let reads = [
            "bin",
            "lib",
            "lib/python3.12/site-packages",
            "linked",
            "own",
        ];
        assert_eq!(python.reads, reads.map(|part| base.join(part)));
        assert_eq!(python.starts, [base.join("bin/python3.12")]);
        assert_eq!(python.own_packages, Some(base.join("linked")));
    }

    /// The packages of one that a package manager keeps are linked with what else it keeps, and those of others are not.
    #[test]
    fn one_of_a_package_manager_reads_what_its_packages_are_linked_with() {
        let reads = |root: &str| {
            let program = Path::new(root).join("bin/python3.12");
            Python::new(program, said([3, 12, 1], &[])).unwrap().reads
        };
        for (root, parts) in LINKED {
            let places = parts.iter().map(|part| Path::new(root).join(part));
            for place in places.filter(|place| place.exists()) {
                assert!(reads(root).contains(&place), "{}", place.display());
                assert!(!reads("/somewhere/else").contains(&place));
            }
        }
    }
}
