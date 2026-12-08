use gpui_kit::*;
use std::path::Path;

fn main() {
    let mut kit = Kit::new();
    let dirs = [
        "/usr/share/sigmaos/ui",
        "/usr/local/share/sigmaos/ui",
        &format!(
            "{}/.local/share/sigmaos/ui",
            std::env::var("HOME").unwrap_or_default()
        ),
    ];
    for d in dirs {
        for c in scan_dir(Path::new(d)) {
            if let Err(e) = kit.add(c) {
                eprintln!("warn: {e}");
            }
        }
    }
    println!("kit: {} components", kit.len());
    let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
    for c in kit.components.values() {
        *kinds.entry(c.kind.as_str()).or_insert(0) += 1;
    }
    for (k, n) in &kinds {
        println!("  {k}: {n}");
    }
    let f = kit.validate();
    println!("validation findings: {}", f.len());
    for x in f.iter().take(10) {
        println!("  {x}");
    }
    for c in kit.components.values().take(10) {
        println!(
            "  {} [{}] props={} slots={}",
            c.name,
            c.kind,
            c.props.len(),
            c.slots.len()
        );
    }
}
