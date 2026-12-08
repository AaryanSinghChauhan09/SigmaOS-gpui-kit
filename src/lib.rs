//! SigmaOS-gpui-kit — UI component kit registry.
//!
//! Parses component manifests (`.ui`/`.component` files with
//! [Component]/[Prop.*]/[Slot.*] sections), registers them,
//! validates references, and resolves prop defaults.

use std::collections::BTreeMap;
use std::path::Path;

/// A UI component definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub name: String,
    pub kind: String, // "widget" | "layout" | "input" | ...
    pub description: String,
    pub props: BTreeMap<String, Prop>,
    pub slots: Vec<String>,
}

/// A component property.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub ty: String, // "string"|"number"|"color"|"bool"|"enum"
    pub default: String,
    pub required: bool,
    pub values: Vec<String>, // enum options
}

/// Parse a component manifest (INI-ish).
pub fn parse_manifest(text: &str) -> Option<Component> {
    let mut name = None;
    let mut kind = "widget".to_string();
    let mut desc = String::new();
    let mut props: BTreeMap<String, Prop> = BTreeMap::new();
    let mut slots = Vec::new();
    let mut section = String::new();
    let mut cur_prop: Option<String> = None;

    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_string();
            cur_prop = None;
            continue;
        }
        if section == "Slot" {
            let val = l.split('=').next_back().unwrap_or(l).trim();
            if !val.is_empty() {
                slots.push(val.to_string());
            }
            continue;
        }
        let Some((k, v)) = l.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if section == "Component" {
            match k {
                "Name" => name = Some(v.to_string()),
                "Kind" => kind = v.to_string(),
                "Description" => desc = v.to_string(),
                _ => {}
            }
        } else if let Some(pn) = section.strip_prefix("Prop.") {
            let pn = pn.to_string();
            let entry = props.entry(pn.clone()).or_insert(Prop {
                ty: "string".into(),
                default: String::new(),
                required: false,
                values: vec![],
            });
            match k {
                "Type" => entry.ty = v.to_string(),
                "Default" => entry.default = v.to_string(),
                "Required" => entry.required = v == "true" || v == "1",
                "Values" => {
                    entry.values = v
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                }
                _ => {}
            }
            cur_prop = Some(pn);
        }
    }
    let _ = cur_prop;
    name.map(|n| Component {
        name: n,
        kind,
        description: desc,
        props,
        slots,
    })
}

/// Scan a dir for component manifests (.ui/.component/.json-ish txt).
pub fn scan_dir(dir: &Path) -> Vec<Component> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let fname = e.file_name().to_string_lossy().to_string();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
        if !matches!(ext, "ui" | "component") {
            continue;
        }
        if let Ok(t) = std::fs::read_to_string(&p) {
            if let Some(mut c) = parse_manifest(&t) {
                c.description = if c.description.is_empty() {
                    fname.to_string()
                } else {
                    c.description
                };
                out.push(c);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// A kit = collection of components.
#[derive(Debug, Default)]
pub struct Kit {
    pub components: BTreeMap<String, Component>,
}

impl Kit {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, c: Component) -> Result<(), String> {
        if self.components.contains_key(&c.name) {
            return Err(format!("duplicate component '{}'", c.name));
        }
        self.components.insert(c.name.clone(), c);
        Ok(())
    }
    /// Validate: required props present check is per-instance; here
    /// we validate manifest sanity (enum values non-empty, types known).
    pub fn validate(&self) -> Vec<String> {
        let mut f = Vec::new();
        let known = [
            "string", "number", "color", "bool", "enum", "length", "token",
        ];
        for c in self.components.values() {
            for (pn, p) in &c.props {
                if !known.contains(&p.ty.as_str()) {
                    f.push(format!("{}.{}: unknown type '{}'", c.name, pn, p.ty));
                }
                if p.ty == "enum" && p.values.is_empty() {
                    f.push(format!("{}.{}: enum without values", c.name, pn));
                }
                if p.required && p.default.is_empty() && p.ty != "enum" {
                    // required with no default is legal (must be provided)
                }
            }
        }
        f
    }
    pub fn by_kind(&self, kind: &str) -> Vec<&Component> {
        self.components
            .values()
            .filter(|c| c.kind == kind)
            .collect()
    }
    pub fn len(&self) -> usize {
        self.components.len()
    }
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_full() {
        let t = "[Component]\nName=Button\nKind=input\nDescription=A button\n[Prop.Label]\nType=string\nDefault=OK\n[Prop.Size]\nType=enum\nValues=sm,md,lg\nDefault=md\n[Slot]\ndefault\n";
        let c = parse_manifest(t).unwrap();
        assert_eq!(c.name, "Button");
        assert_eq!(c.props["Label"].default, "OK");
        assert_eq!(c.props["Size"].values, vec!["sm", "md", "lg"]);
        assert_eq!(c.slots, vec!["default"]);
    }

    #[test]
    fn kit_validate() {
        let mut k = Kit::new();
        k.add(Component {
            name: "A".into(),
            kind: "widget".into(),
            description: String::new(),
            props: BTreeMap::from([(
                "x".into(),
                Prop {
                    ty: "weird".into(),
                    default: String::new(),
                    required: false,
                    values: vec![],
                },
            )]),
            slots: vec![],
        })
        .unwrap();
        let f = k.validate();
        assert!(f.iter().any(|s| s.contains("unknown type")));
    }

    #[test]
    fn dup_rejected() {
        let mut k = Kit::new();
        let c = || Component {
            name: "A".into(),
            kind: "w".into(),
            description: String::new(),
            props: BTreeMap::new(),
            slots: vec![],
        };
        k.add(c()).unwrap();
        assert!(k.add(c()).is_err());
    }
}
