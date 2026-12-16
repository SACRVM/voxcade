use super::*;

/// What the step says of a game's blocks with several frames
/// (`blocks/NAME.vvx`): a level of blocks showed only a block's first
/// frame; since Voxcade 0.7.5 its frames are its variants, shown cell by
/// cell (as its `weights` say, all alike unless said), so those cells
/// change. Each file and how to keep the old look; nothing changed.
pub fn plan(dir: &Path) -> Result<Vec<String>> {
    let Ok(entries) = std::fs::read_dir(dir.join(crate::blocks::FOLDER)) else { return Ok(Vec::new()) };
    let mut files: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| crate::vvx::is_model(p)).collect();
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok((shape, _)) = crate::vvx::read_shape(&text) else { continue };
        if !shape.parted && shape.pieces.len() > 1 {
            let name = path.strip_prefix(dir).unwrap_or(&path).display().to_string();
            out.push(format!("{name}: {} frames: a level's cells of it showed its first alone; they show each of them now, cell by cell (weights = [...] says how often each); to keep the old look, keep only its first frame, or pin the cells in the level's legend: {{ block = \"NAME\", variant = 1 }}", shape.pieces.len()));
        }
    }
    if !out.is_empty() {
        out.push("a block's frames are its variants since Voxcade 0.7.5; nothing here is changed".into());
    }
    Ok(out)
}
