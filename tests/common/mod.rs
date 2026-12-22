#![allow(dead_code)]
use std::fs;

use anchor_mcp::ops::{self, Answer, EditParams};
use anchor_mcp::store::Workspace;
use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Bed {
    pub dir: TempDir,
    pub ws: Workspace,
}

impl Bed {
    pub fn new(files: &[(&str, &str)]) -> Bed {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(dir.path().join(name), text).unwrap();
        }
        let ws = Workspace::new(dir.path(), &[dir.path().into()]).unwrap();
        Bed { dir, ws }
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.dir.path().join(name), text).unwrap();
    }

    pub fn text(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    pub fn read(&self, targets: Value) -> String {
        ops::read(&self.ws, &from(json!({ "targets": targets }))).unwrap()
    }

    /// Reads the file, so that the server knows it, and returns the version.
    pub fn version(&self, name: &str) -> String {
        let text = self.read(json!([name]));
        text.split_once(" @").unwrap().1[..8].to_string()
    }

    /// The `42:ab` anchor of a 1-based line of the current file.
    pub fn at(&self, name: &str, line: usize) -> String {
        let text = self.read(json!([format!("{name}:{line}")]));
        let row = text.lines().last().unwrap();
        row.split_once('|').unwrap().0.to_string()
    }

    pub fn edit(&self, params: Value) -> Answer {
        ops::edit(&self.ws, &one_file(params))
    }
}

/// `{path, version, edits, restore, dry_run, ...}` as a call for one file.
pub fn one_file(mut p: Value) -> EditParams {
    if let Some(all) = p.as_object_mut().filter(|p| !p.contains_key("files")) {
        let keys = [
            "path",
            "version",
            "edits",
            "restore",
            "create",
            "remove",
            "rename_to",
        ];
        let file: serde_json::Map<_, _> =
            keys.iter().filter_map(|k| all.remove_entry(*k)).collect();
        all.insert("files".into(), json!([file]));
    }
    from(p)
}

pub fn from<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}
