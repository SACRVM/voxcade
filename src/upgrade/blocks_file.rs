//! "the level c.world.blocks names" (0.7.5): `c.world.blocks.file`
//! naming a file that is not there, or one beside files in `levels/`
//! (which are the game's levels, so it was never played), loaded before
//! without a word; since 0.7.5 it is a mistake as the game loads
//! (`levels::blocks_file_mistake`). The step names the line; where the
//! level belongs is the maker's to choose, so it changes nothing.

use super::*;

/// What the step says of a game whose `c.world.blocks.file` names no file
/// or a level never played. Nothing for any other game, or one whose
/// `conf.lua` does not run.
pub fn plan(dir: &Path) -> Result<Vec<String>> {
    let files = crate::files::Files::folder(dir);
    let mut cfg = crate::config::GameConfig::default();
    if crate::lua::conf::run(&files, &mut cfg).is_err() || cfg.world.size.is_some() {
        return Ok(Vec::new());
    }
    let Some(why) = crate::levels::blocks_file_mistake(&files, &cfg.world) else { return Ok(Vec::new()) };
    let conf = std::fs::read_to_string(dir.join("conf.lua")).unwrap_or_default();
    let at = conf.lines().position(|l| l.split("--").next().unwrap_or("").contains("world.blocks")).map_or("conf.lua".to_string(), |n| format!("conf.lua:{}", n + 1));
    Ok(vec![format!("{at}: {why}"), "this was taken without a word before Voxcade 0.7.5, which does not load the game so; nothing here is changed".into()])
}
