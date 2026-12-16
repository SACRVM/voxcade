use super::*;

/// What the step says of a game whose camera looks across a corner
/// (`c.camera.yaw` off the quarter turns, 45): since Voxcade 0.7.5 a thing
/// whose way nothing states rests facing the camera (its model the quarter
/// turn clockwise of that), where it faced south before, and `c.camera.hold`
/// is measured along the screen, not the world's x and y. Nothing for a
/// game on the quarter turns or one whose `conf.lua` does not run.
pub fn plan(dir: &Path) -> Result<Vec<String>> {
    let files = crate::files::Files::folder(dir);
    let mut cfg = crate::config::GameConfig::default();
    if crate::lua::conf::run(&files, &mut cfg).is_err() || cfg.camera.yaw.rem_euclid(90.0) == 0.0 {
        return Ok(Vec::new());
    }
    let conf = std::fs::read_to_string(dir.join("conf.lua")).unwrap_or_default();
    let line = |word: &str| conf.lines().position(|l| l.split("--").next().unwrap_or("").contains(word)).map_or("conf.lua".to_string(), |n| format!("conf.lua:{}", n + 1));
    let yaw = cfg.camera.yaw;
    let mut out = vec![format!("{}: c.camera.yaw = {yaw}: a thing whose way nothing states (no facing in its kind, its level's file or level:spawn) comes in facing the camera now, its model on the quarter turn clockwise of that; it faced south before. State a facing to keep the old way", line("camera.yaw"))];
    if cfg.camera.hold.is_some() {
        out.push(format!("{}: c.camera.hold is measured along the screen now (across and deep), not along the world's x and y: players are held otherwise, and replays of several players may play otherwise (voxcade check says so)", line("camera.hold")));
    }
    out.push("nothing here is changed".into());
    Ok(out)
}
