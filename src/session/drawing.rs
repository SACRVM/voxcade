//! What a game draws into a frame (`Drawing`) and the cubes of one frame
//! (`Voxels`).

use super::*;

/// What a game draws into a frame (`Game::draw`): its models from the bank
/// on the GPU, cubes (bullets, grenades, anything small), and lights, on
/// the voxel grid. Models outside the view and the shadow box are left out;
/// where two things share a cell, the first drawn keeps it.
pub struct Drawing<'a> {
    pub(super) alpha: f32,
    pub(super) title: bool,
    pub(super) snap: bool,
    pub(super) chunky: i32,
    pub(super) view_proj: Mat4,
    pub(super) light_vp: Mat4,
    pub(super) models: &'a Models,
    pub(super) voxels: Voxels<'a>,
    /// What is drawn becomes see-through on top (the title's props leaving).
    pub(super) fade: f32,
    pub(super) draws: Vec<ModelDraw>,
    pub(super) lights: Vec<Light>,
    /// The daylight the game set for this picture (`frame:daylight`).
    pub(super) daylight: Option<Daylight>,
    /// The fog the game set for this picture (`frame:fog`).
    pub(super) fog: Option<FogSet>,
    /// The HUD's grid this frame, in UI voxels across and up, and the big
    /// letters' font.
    pub(super) hud: crate::ui::Layout,
    pub(super) font: Option<Arc<DisplayFont>>,
    /// How the play is seen unless the game says otherwise (None on the
    /// title: its camera is the title's), and the camera the game set for
    /// this picture (`frame:camera`).
    pub(super) viewing: Option<Viewing>,
    pub(super) camera: Option<PictureCamera>,
    /// Whether models out of view are left out as they come; else (a game
    /// that sets its camera, which comes after them) each draw's box is
    /// kept in `bounds` and they are left out once the camera is known.
    pub(super) cull: bool,
    pub(super) bounds: Vec<(Vec3, Vec3)>,
    /// What is drawn now only casts a shadow (`shadow_only`), and the top
    /// of the highest such model's box (the shadows' box reaches up to it).
    pub(super) shadow_only: bool,
    pub(super) cast_top: f32,
    /// What is drawn now is a level's piece (`piece`), and whether pieces
    /// are gathered (`pieces`), every one in view or not: what stops the
    /// picture's lamps (`FrameData::lamp_pieces`).
    pub(super) piece: bool,
    pub(super) gather: bool,
    pub(super) pieces: Vec<ModelDraw>,
    /// Whether what moves is gathered (`movers`), every model drawn in view
    /// or not but the level's pieces, with its box: what stops the lamps
    /// whose shadows are "all" (`FrameData::lamp_movers`).
    pub(super) gather_movers: bool,
    pub(super) movers: Vec<((Vec3, Vec3), crate::render::Mover)>,
    /// The thing what is drawn now is (`of_thing`), its moving draws kept
    /// with its key.
    pub(super) thing: Option<u32>,
    /// What is drawn with a thing, for the pointer to find (`pick`).
    pub(super) picks: Vec<super::Pick>,
    /// The models drawn whole on the HUD (`hud_model`), from the bank, the
    /// HUD's plane they stand on (`c.ui.depth`) and the colour of their
    /// outline unless they give one (`c.effects.outline_color`).
    pub(super) hud_models: Vec<ModelDraw>,
    pub(super) hud_depth: f32,
    pub(super) outline_color: [f32; 3],
    /// This picture's poses of things (`frame:pose`) by the key they are
    /// drawn under (`of_thing`), laid over what poses them otherwise.
    pub(super) thing_poses: Vec<(u32, Vec<PoseEntry>)>,
    /// The figures of parts drawn with a thing this picture, as they were
    /// drawn: what a held model hangs on (`held`).
    pub(super) figures: Vec<FigureDrawn>,
    /// The last figure of parts drawn whole on the HUD (`hud_model`): what
    /// a model held there hangs on (`hud_held`), its outline and opacity.
    pub(super) hud_figure: Option<(FigureDrawn, Option<[f32; 4]>, f32)>,
}

/// A figure of parts as it was drawn with a thing (`Drawing::figures`).
pub(super) struct FigureDrawn {
    thing: u32,
    model: String,
    origin: Vec3,
    look: IVec2,
    turn: Quat,
    pose: Vec<PartPose>,
    tint: Option<[u8; 4]>,
}

/// How a model drawn whole on the HUD faces you unturned: its front (+y)
/// towards the eye (the HUD's +z), its up (+z) the HUD's up (+y), its
/// right (+x) on your left, as the flat picture shows it: half a turn
/// about (0, 1, 1).
const FACING_YOU: Quat = Quat::from_xyzw(0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2, 0.0);

impl<'a> Drawing<'a> {
    /// This picture's daylight, as the game sets it.
    pub fn daylight(&mut self, day: Daylight) {
        self.daylight = Some(day);
    }

    /// This picture's fog, as the game sets it.
    pub fn fog(&mut self, fog: FogSet) {
        self.fog = Some(fog);
    }

    /// This picture's camera, as the game sets it (the play's only: the
    /// title keeps its own).
    pub fn camera(&mut self, camera: PictureCamera) {
        self.camera = Some(camera);
    }

    /// How the play is seen unless the game says otherwise (None on the
    /// title), to work out where a point shows after `camera`.
    pub fn viewing(&self) -> Option<&Viewing> {
        self.viewing.as_ref()
    }

    /// The HUD's grid this frame: UI voxels across (by the screen's shape)
    /// and up (`c.ui.height`).
    pub fn hud_size(&self) -> (f32, f32) {
        (self.hud.width, self.hud.height)
    }

    /// The game's big letters (`c.ui.display_font`), if it has them.
    pub fn font(&self) -> Option<Arc<DisplayFont>> {
        self.font.clone()
    }

    /// How far into the tick the frame is drawn (0..1).
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// The camera's projection this picture (where a point shows).
    pub fn view_proj(&self) -> Mat4 {
        self.view_proj
    }

    /// Whether moving things are drawn on the voxel grid.
    pub fn snaps(&self) -> bool {
        self.snap
    }

    /// On the title scene (the game's things in it, the player not).
    pub fn title(&self) -> bool {
        self.title
    }

    /// Between where something was a tick ago and where it is now.
    pub fn between(&self, prev: Vec3, pos: Vec3) -> Vec3 {
        between(prev, pos, self.alpha)
    }

    /// On the grid when the camera snaps (`[camera] snap`).
    pub fn snapped(&self, at: Vec3) -> Vec3 {
        if self.snap { at.floor() } else { at }
    }

    /// Where a body's feet are drawn.
    pub fn body_origin(&self, body: &Body) -> Vec3 {
        self.snapped(between(body.prev, body.pos, self.alpha))
    }

    /// Where something moving at `point` is drawn: the minimum corner of the
    /// voxel it fills. On the grid when snapping, gliding otherwise.
    pub fn corner(&self, point: Vec3) -> Vec3 {
        if self.snap { point.floor() } else { point - 0.5 }
    }

    /// How many voxels across the chunky things are (a third of a body).
    pub fn chunky(&self) -> i32 {
        self.chunky
    }

    /// The game's model called `name` (a kept one's name, or any model
    /// file of the game: `Models::drawn`), if there is one.
    pub fn model_of(&self, name: &str) -> Option<ModelRef<'a>> {
        self.models.drawn(name)
    }

    /// The models loaded when needed (what `frame:model` asks for a file
    /// the game keeps no model of).
    pub fn needed(&self) -> Arc<Needed> {
        self.models.needed()
    }

    /// The frame of the model `name` for what a figure's body does: its
    /// kind's `sets` (idle, walk, jump), else the model's own layout
    /// (`things::figure_frame`).
    pub fn figure_frame(&self, name: &str, sets: &BTreeMap<String, Frames>, body: &Body) -> usize {
        self.models.drawn(name).map_or(0, |m| crate::sim::things::figure_frame(sets, body, m.frames.len(), m.size.z as f32))
    }

    /// The pose a set of a kind's frames gives the model `name`, a figure
    /// of parts keeping the poses it names (`set_pose`; `set` with its time
    /// and the distance walked since it began): empty where there is none.
    pub fn set_pose(&self, name: &str, set: Option<(&Frames, f32, f32)>) -> Vec<PoseEntry> {
        match (set.filter(|(f, ..)| !f.poses.is_empty()), self.models.drawn(name)) {
            (Some((f, ticks, walked)), Some(m)) => super::set_pose(&m, f, ticks, walked),
            _ => Vec::new(),
        }
    }

    /// One frame of the game's model `name` with its feet at `origin`,
    /// turned to `look` (quarter turns; the model's forward is +y),
    /// whitened by `tint`.
    pub fn model(&mut self, name: &str, frame: usize, origin: Vec3, look: IVec2, tint: Option<[u8; 4]>) {
        self.model_turned(name, frame, origin, look, Quat::IDENTITY, tint);
    }

    /// `model`, turned freely besides (the game's choice: a ship banking, a
    /// figure facing a diagonal): `turn` in the model's own directions
    /// (`turning`, `facing`), about `render::turn_centre` (the middle of
    /// the pivot cell, the voxel at half the model's height). Its voxels
    /// leave the grid then, but for quarter turns.
    pub fn model_turned(&mut self, name: &str, frame: usize, origin: Vec3, look: IVec2, turn: Quat, tint: Option<[u8; 4]>) {
        let models = self.models;
        if let Some(m) = models.drawn(name) {
            self.picked(name, frame, origin, look, turn, &[]);
            self.keep_figure(name, &m, origin, look, turn, &[], tint);
            self.put_model(&m, frame, origin, look, turn, tint);
        }
    }

    /// A model drawn with a thing (`of_thing`), kept for the pointer to
    /// find (`Session::point`): not one only casting a shadow, nor the
    /// title's.
    fn picked(&mut self, name: &str, frame: usize, origin: Vec3, look: IVec2, turn: Quat, pose: &[PartPose]) {
        if let Some(thing) = self.thing.filter(|_| !self.shadow_only && !self.title) {
            self.picks.push(super::Pick { thing, model: name.to_string(), frame, origin, look, turn, pose: pose.to_vec() });
        }
    }

    /// `model_turned`, a figure of parts posed besides: `pose` turns each
    /// part by its name about its joint (`turning`, in the model's own
    /// directions; identity: as it stands), moving what hangs on it along.
    #[allow(clippy::too_many_arguments)]
    pub fn model_posed(&mut self, name: &str, frame: usize, origin: Vec3, look: IVec2, turn: Quat, pose: &dyn Fn(&str) -> PartPose, tint: Option<[u8; 4]>) {
        let models = self.models;
        if let Some(m) = models.drawn(name) {
            let turns = self.picture_turns(&m.parts, pose);
            self.picked(name, frame, origin, look, turn, &turns);
            self.keep_figure(name, &m, origin, look, turn, &turns, tint);
            self.put_posed(&m, frame, origin, look, turn, &turns, tint);
        }
    }

    /// A figure of parts drawn with a thing (`of_thing`), kept for what it
    /// holds (`held`).
    #[allow(clippy::too_many_arguments)]
    fn keep_figure(&mut self, name: &str, m: &VoxModel, origin: Vec3, look: IVec2, turn: Quat, pose: &[PartPose], tint: Option<[u8; 4]>) {
        if let Some(thing) = self.thing.filter(|_| !m.parts.is_empty()) {
            self.figures.retain(|f| f.thing != thing);
            self.figures.push(FigureDrawn { thing, model: name.to_string(), origin, look, turn, pose: pose.to_vec(), tint });
        }
    }

    /// The model `file` (frame `frame`) held on the part `part` of the
    /// figure drawn this picture with the thing under key `thing`
    /// (`of_thing`), its pivot at the part's joint, turned as the part is
    /// and by `turn` besides (`figures::draw_held`), whitened as the figure
    /// is. Nothing where no figure of parts was drawn with the thing; a
    /// mistake naming the figure's parts where it has no such part.
    pub fn held(&mut self, thing: u32, part: &str, file: &str, frame: usize, turn: Quat) -> Result<(), String> {
        let models = self.models;
        let Some(f) = self.figures.iter().rev().find(|f| f.thing == thing) else { return Ok(()) };
        let Some(figure) = models.drawn(&f.model) else { return Ok(()) };
        let Some(on) = figure.parts.iter().position(|p| p.name == part) else {
            let parts: Vec<&str> = figure.parts.iter().map(|p| p.name.as_str()).collect();
            return Err(format!("{} has no part \"{part}\" to hold {file} (its parts: {})", f.model, parts.join(", ")));
        };
        let Some(held) = models.drawn(file) else { return Ok(()) };
        let (origin, look, free_turn, tint, pose) = (f.origin, f.look, f.turn, f.tint, f.pose.clone());
        // Its box round the figure's, as far again as the held model reaches.
        let middle = origin + Vec3::new(0.5, 0.5, figure.size.z as f32 * 0.5);
        let reach = (figure.size.as_vec3().length() + held.size.as_vec3().length() * 2.0) * 0.5 + 1.0;
        let was = self.thing;
        self.thing = Some(thing);
        self.put_drawn((middle - reach, middle + reach), &|put, on_gpu| draw_held(put, on_gpu, &figure, &pose, on, &held, frame, turn, origin, look, free_turn, tint));
        self.thing = was;
        Ok(())
    }

    /// This picture's poses of things (`frame:pose`), by the key each is
    /// drawn under; the kits' figures and `frame:model`'s take them over
    /// their own pose.
    pub fn pose_things(&mut self, poses: Vec<(u32, Vec<PoseEntry>)>) {
        self.thing_poses = poses;
    }

    /// How each of `parts` is turned: as `pose` says, with this picture's
    /// pose of the thing drawn now (`frame:pose`, `of_thing`) laid over it.
    fn picture_turns(&self, parts: &[crate::vox::Part], pose: &dyn Fn(&str) -> PartPose) -> Vec<PartPose> {
        match self.thing.and_then(|key| self.thing_poses.iter().find(|(k, _)| *k == key)) {
            Some((_, laid)) => {
                let over = posing(laid, pose);
                parts.iter().map(|p| over(&p.name)).collect()
            }
            None => parts.iter().map(|p| pose(&p.name)).collect(),
        }
    }

    /// A figure as its kind animates it: the frame for what its body does
    /// (`sets`, `things::figure_frame`), its parts swinging with its steps
    /// (`swing`), or moved by its rig's built-in movements (`rig`: its
    /// first frame; `ticks` the game's, between two too), turned `turn`.
    #[allow(clippy::too_many_arguments)]
    pub fn figure(&mut self, name: &str, sets: &BTreeMap<String, Frames>, swing: &BTreeMap<String, f32>, rig: Option<super::Rig>, ticks: f32, body: &Body, origin: Vec3, look: IVec2, turn: Quat, tint: Option<[u8; 4]>) {
        let models = self.models;
        let Some(m) = models.drawn(name) else { return };
        let frame = if rig.is_some() { 0 } else { crate::sim::things::figure_frame(sets, body, m.frames.len(), m.size.z as f32) };
        let swung = super::moving(rig, swing, body, m.size.z as f32, ticks);
        // A set of its kind's frames naming the figure's poses, for what
        // its body does, in place of what moves those parts otherwise.
        let laid = match crate::sim::things::figure_set(sets, body) {
            Some((f, age)) if !f.poses.is_empty() => super::set_pose(&m, f, age as f32 + self.alpha, body.walked),
            _ => Vec::new(),
        };
        let swung = super::replacing(&laid, swung);
        let turns = self.picture_turns(&m.parts, &swung);
        self.picked(name, frame, origin, look, turn, &turns);
        self.keep_figure(name, &m, origin, look, turn, &turns, tint);
        self.put_posed(&m, frame, origin, look, turn, &turns, tint);
    }

    /// Frame `frame` of the model `name` whole on the HUD (`frame:draw`
    /// turned by a table, or posed): its box's top left at (`x`, `y`) from
    /// the HUD's top left as it faces you unturned, turned `turn`
    /// (`turning`'s degrees) about `render::turn_centre`, which stays where
    /// the flat picture lays that voxel, on the HUD's plane; a figure posed
    /// by `pose`; outlined round it alone where `outline` says how many HUD
    /// voxels thick (and its colour: None the game's); `opacity` 0 to 1
    /// (at 0 nothing). Its opaque voxels only, from the bank (a model new
    /// to it comes the next picture, `Session::bank_fresh`).
    #[allow(clippy::too_many_arguments)]
    pub fn hud_model(&mut self, name: &str, frame: usize, (x, y): (f32, f32), [round, pitch, roll]: [f32; 3], pose: &[PoseEntry], outline: Option<(f32, Option<[f32; 3]>)>, opacity: f32) {
        let models = self.models;
        let Some(m) = models.drawn(name).filter(|_| opacity > 0.0) else { return };
        let size = m.size;
        let turn = FACING_YOU * turning(round, pitch, roll);
        // The voxel it turns about: its column and row of the flat picture
        // (the model's right on your left, its top row first).
        let middle = Vec3::new(x + (size.x - 1 - size.x / 2) as f32 + 0.5, self.hud.height - y - (size.z - size.z / 2) as f32 + 0.5, self.hud_depth);
        let posed = posing_alone(pose);
        let turns: Vec<PartPose> = m.parts.iter().map(|p| posed(&p.name)).collect();
        let from = self.hud_models.len();
        draw(&mut |_, _, _, _, _, _, _| {}, Some(&mut self.hud_models), &m, frame, middle - crate::render::turn_centre(size), IVec2::Y, turn, &turns, None);
        let outline = outline.map(|(width, color)| {
            let [r, g, b] = color.unwrap_or(self.outline_color);
            [r, g, b, width]
        });
        for d in &mut self.hud_models[from..] {
            (d.outline, d.opacity) = (outline, opacity);
        }
        if !m.parts.is_empty() {
            let drawn = FigureDrawn { thing: 0, model: name.to_string(), origin: middle - crate::render::turn_centre(size), look: IVec2::Y, turn, pose: turns, tint: None };
            self.hud_figure = Some((drawn, outline, opacity));
        }
    }

    /// The model `file` (frame `frame`) held on part `part` of the figure
    /// drawn whole on the HUD last (`hud_model`), as `held` hangs one on a
    /// thing's figure: turned `turn` more about its grip, outlined and
    /// faded as the figure. Nothing where none was drawn; a mistake naming
    /// the figure's parts where it has no such part.
    pub fn hud_held(&mut self, file: &str, frame: usize, part: &str, turn: Quat) -> Result<(), String> {
        let models = self.models;
        let Some((f, outline, opacity)) = &self.hud_figure else { return Ok(()) };
        let Some(figure) = models.drawn(&f.model) else { return Ok(()) };
        let Some(on) = figure.parts.iter().position(|p| p.name == part) else {
            let parts: Vec<&str> = figure.parts.iter().map(|p| p.name.as_str()).collect();
            return Err(format!("{} has no part \"{part}\" to hold {file} (its parts: {})", f.model, parts.join(", ")));
        };
        let Some(held) = models.drawn(file) else { return Ok(()) };
        let from = self.hud_models.len();
        draw_held(&mut |_, _, _, _, _, _, _| {}, Some(&mut self.hud_models), &figure, &f.pose, on, &held, frame, turn, f.origin, f.look, f.turn, None);
        let (outline, opacity) = (*outline, *opacity);
        for d in &mut self.hud_models[from..] {
            (d.outline, d.opacity) = (outline, opacity);
        }
        Ok(())
    }

    pub(super) fn put_model(&mut self, m: &VoxModel, frame: usize, origin: Vec3, look: IVec2, turn: Quat, tint: Option<[u8; 4]>) {
        self.put_posed(m, frame, origin, look, turn, &[], tint);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn put_posed(&mut self, m: &VoxModel, frame: usize, origin: Vec3, look: IVec2, turn: Quat, pose: &[PartPose], tint: Option<[u8; 4]>) {
        let posed = pose.iter().any(PartPose::moves) || rests_turned(m);
        let bounds = if turn == Quat::IDENTITY && !posed {
            let reach = (m.size.x.max(m.size.y) / 2 + 1) as f32;
            (origin - Vec3::new(reach, reach, 0.0), origin + Vec3::new(reach, reach, m.size.z as f32))
        } else {
            let (middle, reach) = (origin + Vec3::new(0.5, 0.5, m.size.z as f32 * 0.5), m.size.as_vec3().length() * 0.5 + 1.0);
            (middle - reach, middle + reach)
        };
        self.put_drawn(bounds, &|put, on_gpu| draw(put, on_gpu, m, frame, origin, look, turn, pose, tint));
    }

    /// What `drawn` draws (`figures::draw`, `draw_held`), within the box
    /// `lo` to `hi`: a piece's draws gathered for the lamps, a mover's,
    /// left out out of view, only casting, or its draws and cubes.
    fn put_drawn(&mut self, (lo, hi): (Vec3, Vec3), drawn: &dyn Fn(&mut Put, Option<&mut Vec<ModelDraw>>)) {
        // A piece stops lamps wherever it is, in view or not.
        if self.piece && self.gather && self.fade >= 1.0 {
            drawn(&mut |_, _, _, _, _, _, _| {}, Some(&mut self.pieces));
        }
        // What moves stops the lamps whose shadows are "all" wherever it is,
        // in view or not: its shadow may fall into the picture.
        if self.gather_movers && !self.piece && !self.shadow_only && self.fade >= 1.0 {
            let mut draws = Vec::new();
            drawn(&mut |_, _, _, _, _, _, _| {}, Some(&mut draws));
            if !draws.is_empty() {
                self.movers.push(((lo, hi), (self.thing, draws)));
            }
        }
        if !self.shadow_only && self.cull && !crate::render::on_screen(&self.view_proj, lo, hi) && !crate::render::on_screen(&self.light_vp, lo, hi) {
            return;
        }
        // Only casting: its draws from the bank marked so, no cube at all
        // (glass casts nothing; a model fading or without a bank, nothing).
        // Kept whatever the shadows' box is so far: one above the world (a
        // ceiling over a room standing higher) raises it (`cast_top`).
        if self.shadow_only {
            if self.fade < 1.0 {
                return;
            }
            self.cast_top = self.cast_top.max(hi.z);
            let from = self.draws.len();
            drawn(&mut |_, _, _, _, _, _, _| {}, Some(&mut self.draws));
            for d in &mut self.draws[from..] {
                d.shadow_only = true;
            }
            if !self.cull {
                self.bounds.resize(self.draws.len(), (lo, hi));
            }
            return;
        }
        // A model colour's alpha is how opaque it is (glass); `fade` makes
        // what is drawn see-through on top. Fading, a model is all cubes.
        let fade = self.fade;
        let voxels = &mut self.voxels;
        let cubes_before = (voxels.opaque.len(), voxels.see_through.len());
        // A model's glow is a byte (0 to 255); half a step over it keeps
        // the cube's rounding down from losing one.
        let mut put = |corner: Vec3, color: [u8; 4], metal: u8, glow: u8, shade: [i8; 4], turn: [i8; 4], covered: u8| {
            let glow = if glow == 0 { 0.0 } else { (glow as f32 + 0.5) / 255.0 };
            voxels.add(corner, color, glow, color[3] as f32 / 255.0 * fade, metal, shade, turn, covered)
        };
        drawn(&mut put, (fade >= 1.0).then_some(&mut self.draws));
        if !self.cull {
            self.bounds.resize(self.draws.len(), (lo, hi));
            let v = &mut self.voxels;
            v.boxes.push(((lo, hi), cubes_before.0..v.opaque.len(), cubes_before.1..v.see_through.len()));
        }
    }

    /// A cube with its minimum corner at `corner` (see `corner`): `glow`
    /// and `opacity` 0..1.
    pub fn cube(&mut self, corner: Vec3, color: [u8; 4], glow: f32, opacity: f32) {
        self.voxels.add(corner, color, glow, opacity, 0, [0; 4], [0; 4], 0);
    }

    /// A chunky cube of voxels (`chunky` across) around `centre`.
    pub fn blob(&mut self, centre: Vec3, color: [u8; 4], glow: f32, opacity: f32) {
        let chunky = self.chunky;
        let corner = self.corner(centre - (chunky - 1) as f32 * 0.5);
        for z in 0..chunky {
            for y in 0..chunky {
                for x in 0..chunky {
                    self.voxels.add(corner + IVec3::new(x, y, z).as_vec3(), color, glow, opacity, 0, [0; 4], [0; 4], 0);
                }
            }
        }
    }

    /// A light lighting what is around it this frame.
    pub fn light(&mut self, light: Light) {
        self.lights.push(light);
    }

    /// What is drawn while `thing` is Some is that thing (its key: a
    /// thing's raw id, or a seat's handle for a player who is no thing of
    /// the level): a light of it (`Light::of`) is not stopped by its own
    /// voxels.
    pub fn of_thing(&mut self, thing: Option<u32>) {
        self.thing = thing;
    }

    /// The models drawn while `on` only cast a shadow: their opaque voxels
    /// go into the sun's shadow map as they would drawn, and nothing of
    /// them into the picture (no outline, no glow; their glass, which casts
    /// nothing, not at all). A level's `shadow_only` piece: a ceiling the
    /// camera looks through.
    pub fn shadow_only(&mut self, on: bool) {
        self.shadow_only = on;
    }

    /// The models drawn while `on` are a level's pieces, set down where
    /// they stay: their opaque voxels stop lamps (`render::lamps`), the
    /// figures and everything else moving does not.
    pub fn piece(&mut self, on: bool) {
        self.piece = on;
    }
}

/// A model's box (low and high corner) and the ranges of its opaque and
/// see-through cubes among a frame's (`Voxels::leave_out`).
pub(super) type ModelCubes = ((Vec3, Vec3), std::ops::Range<usize>, std::ops::Range<usize>);

/// The cubes of one frame: opaque ones, and see-through ones that are drawn
/// after them, far to near.
pub(super) struct Voxels<'a> {
    pub(super) world: &'a crate::world::World,
    /// Where the eye is (the see-through cubes far to near from it), and
    /// whether it moved after they came (a picture's camera).
    pub(super) eye: Vec3,
    pub(super) moved: bool,
    /// The cubes of each model drawn while what is out of view is not yet
    /// known (`Drawing::cull`): its box, its opaque and see-through ones.
    pub(super) boxes: Vec<ModelCubes>,
    pub(super) taken: crate::world::CellSet,
    pub(super) opaque: Vec<Instance>,
    pub(super) see_through: Vec<(f32, Instance)>,
}

impl Voxels<'_> {
    /// Claims the voxel with its minimum corner at `corner`, unless the
    /// world or something drawn earlier fills it; one turned freely
    /// (`turn`, `render::snorm_turn`) lies on no cell and claims none.
    /// An opaque cube leaves out the faces `covered` names (a model's own
    /// voxels lying against them, `vox::covered`); a see-through one keeps
    /// them, for `render::join_see_through`'s skins.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add(&mut self, corner: Vec3, color: [u8; 4], glow: f32, opacity: f32, metal: u8, shade: [i8; 4], turn: [i8; 4], covered: u8) {
        if turn == [0; 4] {
            let cell = (corner + 0.5).floor().as_ivec3();
            if self.world.get(cell) != 0 || !self.taken.insert(cell) {
                return;
            }
        }
        let centre = corner + 0.5;
        let opaque = opacity >= 0.99;
        let fx = [(glow.clamp(0.0, 1.0) * 255.0) as u8, (opacity.clamp(0.0, 1.0) * 255.0) as u8, if opaque { covered } else { 0 }, metal];
        let instance = Instance { pos_size: centre.extend(1.0).to_array(), color, fx, shade, turn };
        if !opaque {
            self.see_through.push((centre.distance_squared(self.eye), instance));
        } else {
            self.opaque.push(instance);
        }
    }

    /// Leaves out the cubes of the models whose box `shows` does not show.
    pub(super) fn leave_out(&mut self, shows: impl Fn(&(Vec3, Vec3)) -> bool) {
        let (mut opaque, mut see_through) = (vec![true; self.opaque.len()], vec![true; self.see_through.len()]);
        for (bounds, o, s) in std::mem::take(&mut self.boxes) {
            if !shows(&bounds) {
                opaque[o].fill(false);
                see_through[s].fill(false);
            }
        }
        let mut keep = opaque.into_iter();
        self.opaque.retain(|_| keep.next().unwrap_or(true));
        let mut keep = see_through.into_iter();
        self.see_through.retain(|_| keep.next().unwrap_or(true));
    }

    pub(super) fn finish(mut self) -> Vec<Instance> {
        if self.moved {
            for (far, cube) in &mut self.see_through {
                *far = Vec3::from_slice(&cube.pos_size[..3]).distance_squared(self.eye);
            }
        }
        self.see_through.sort_by(|a, b| b.0.total_cmp(&a.0));
        let from = self.opaque.len();
        self.opaque.extend(self.see_through.into_iter().map(|(_, i)| i));
        // Water and glass are one body: the faces between their cubes go,
        // but for the one towards the eye, a skin a layer.
        let cubes = &mut self.opaque[from..];
        if !cubes.is_empty() {
            let middle = cubes.iter().map(|i| Vec3::from_slice(&i.pos_size[..3])).sum::<Vec3>() / cubes.len() as f32;
            crate::render::join_see_through(cubes, self.eye - middle);
        }
        self.opaque
    }
}
