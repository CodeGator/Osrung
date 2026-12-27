//! Collects the license notices of everything built into Osrung, from each component's own
//! package, into OUT_DIR/notices.rs for the About window.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=assets/phosphor-license.txt");
    println!("cargo:rerun-if-changed=assets/osrung.ico");
    embed_icon();
    let metadata = metadata();
    let components = shipped(&metadata);

    // The standard Apache 2.0 text, taken from a component that ships it.
    let apache = components
        .iter()
        .flat_map(|p| license_files(folder(p)))
        .find(|(_, text)| text.contains("Apache License") && text.contains("TERMS AND CONDITIONS"))
        .map(|(_, text)| text);

    let mut texts: Vec<String> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut list = String::new();
    for package in &components {
        let name = package["name"].as_str().expect("a name");
        let version = package["version"].as_str().expect("a version");
        let license = package["license"]
            .as_str()
            .unwrap_or("see its license text");
        let text = notice(package, apache.as_deref());
        let index = *known.entry(text.clone()).or_insert_with(|| {
            texts.push(text);
            texts.len() - 1
        });
        let field = |key: &str| package[key].as_str().unwrap_or_default();
        let description = field("description").trim();
        let link = match field("repository") {
            "" => field("homepage"),
            repository => repository,
        };
        writeln!(
            list,
            "    Component {{ name: {name:?}, version: {version:?}, description: {description:?}, \
             license: {license:?}, link: {link:?}, text: {index} }},"
        )
        .expect("write");
    }

    let mut out = String::from("/// Each component; `text` says which of `TEXTS` applies.\n");
    write!(out, "pub const COMPONENTS: &[Component] = &[\n{list}];\n").expect("write");
    writeln!(out, "pub const TEXTS: &[&str] = &{texts:?};").expect("write");
    let file = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("notices.rs");
    std::fs::write(file, out).expect("write the notices");
}

/// What Cargo knows about the packages of a build for this target.
fn metadata() -> Value {
    let cargo = std::env::var_os("CARGO").expect("CARGO");
    let target = std::env::var("TARGET").expect("TARGET");
    let output = Command::new(cargo)
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(["--filter-platform", &target])
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("read cargo metadata")
}

/// The packages that end up in the program: what it depends on, and what those do, leaving out
/// what is only used to build or test it. Sorted by name.
fn shipped(metadata: &Value) -> Vec<&Value> {
    let list = |v: &'_ Value| v.as_array().expect("a list").clone();
    let nodes: HashMap<String, Value> = list(&metadata["resolve"]["nodes"])
        .into_iter()
        .map(|n| (n["id"].as_str().expect("an id").to_string(), n))
        .collect();
    let root = metadata["resolve"]["root"].as_str().expect("a root");
    let mut seen = HashSet::new();
    let mut waiting = vec![root.to_string()];
    while let Some(id) = waiting.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        for dependency in list(&nodes[&id]["deps"]) {
            // A kind of null is an ordinary dependency.
            if list(&dependency["dep_kinds"])
                .iter()
                .any(|k| k["kind"].is_null())
            {
                waiting.push(dependency["pkg"].as_str().expect("an id").to_string());
            }
        }
    }
    let mut found: Vec<&Value> = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .filter(|p| {
            p["id"]
                .as_str()
                .is_some_and(|id| id != root && seen.contains(id))
        })
        .collect();
    found.sort_by_key(|p| (p["name"].as_str(), p["version"].as_str()));
    found
}

fn folder(package: &Value) -> &Path {
    Path::new(package["manifest_path"].as_str().expect("a path"))
        .parent()
        .expect("a folder")
}

/// The license files in a package, by name. Fonts keep theirs in a `fonts` folder.
fn license_files(folder: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (path, all_text) in [(folder.to_path_buf(), false), (folder.join("fonts"), true)] {
        let Ok(entries) = std::fs::read_dir(path) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let upper = name.to_ascii_uppercase();
            let wanted = [
                "LICENSE",
                "LICENCE",
                "COPYING",
                "COPYRIGHT",
                "NOTICE",
                "UNLICENSE",
            ]
            .iter()
            .any(|start| upper.starts_with(start))
                || (all_text && upper.ends_with(".TXT"));
            if wanted && let Ok(text) = std::fs::read_to_string(entry.path()) {
                files.push((name, text.replace("\r\n", "\n")));
            }
        }
    }
    files.sort();
    files
}

/// What to show for one package.
fn notice(package: &Value, apache: Option<&str>) -> String {
    let files = license_files(folder(package));
    let has_own_license = files.iter().any(|(name, _)| {
        let name = name.to_ascii_uppercase();
        name.starts_with("LICENSE") || name.starts_with("LICENCE") || name.starts_with("COPYING")
    });
    let mut parts = Vec::new();
    // No license of its own in the package: the standard text of what it names.
    if !has_own_license || files.iter().all(|(name, _)| name.ends_with("-license.txt")) {
        let license = package["license"].as_str().unwrap_or_default();
        let authors: Vec<&str> = package["authors"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let holders = if authors.is_empty() {
            format!(
                "the {} developers",
                package["name"].as_str().unwrap_or_default()
            )
        } else {
            authors.join(", ")
        };
        if license.contains("MIT") {
            parts.push(format!("MIT License\n\nCopyright (c) {holders}\n\n{MIT}"));
        }
        if license.contains("Apache-2.0")
            && let Some(apache) = apache
        {
            parts.push(apache.to_string());
        }
        if parts.is_empty() {
            parts.push(format!(
                "Licensed under {license}. The text is published at https://spdx.org/licenses/."
            ));
        }
    }
    // The icons have a license of their own, which the package that carries them leaves out.
    if package["name"] == "egui-phosphor" {
        parts.push(format!("-- Phosphor Icons --\n\n{}", PHOSPHOR.trim_end()));
    }
    for (name, text) in files {
        parts.push(format!("-- {name} --\n\n{}", text.trim_end()));
    }
    parts.join("\n\n\n")
}

const PHOSPHOR: &str = include_str!("assets/phosphor-license.txt");

const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy of \
this software and associated documentation files (the \"Software\"), to deal in the Software \
without restriction, including without limitation the rights to use, copy, modify, merge, \
publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to \
whom the Software is furnished to do so, subject to the following conditions:\n\nThe above \
copyright notice and this permission notice shall be included in all copies or substantial \
portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, \
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR \
A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE \
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR \
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS \
IN THE SOFTWARE.";

/// Gives the program its icon, which Explorer, the taskbar and the Start menu shortcut show.
#[cfg(windows)]
fn embed_icon() {
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/osrung.ico");
    resource.compile().expect("embed the icon");
}

#[cfg(not(windows))]
fn embed_icon() {}
