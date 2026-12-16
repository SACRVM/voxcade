//! Models as the engine holds them (`VoxModel`: frames, or a figure's
//! parts with their joints), read from Voxcade's own text format (`.vvx`,
//! `crate::vvx`); MagicaVoxel's `.vox` comes in through `magica`.

use glam::{IVec3, Vec3};

mod magica;
pub use magica::*;

/// A model with its own colours, read from a `.vvx` (or a MagicaVoxel `.vox`
/// brought in): frame 0 stands still, frames 1.. are its other poses (a
/// walk cycle), or the model is a figure of parts (`parts`).
#[derive(Clone)]
pub struct VoxModel {
    /// Size of the largest frame.
    pub size: IVec3,
    /// Per frame: position inside the model and RGBA colour; alpha under
    /// 255 is see-through (glass).
    pub frames: Vec<Vec<(IVec3, [u8; 4])>>,
    /// Per frame and voxel (as in `frames`): how metal it is, packed as
    /// `metal::pack` (0: not metal).
    pub metal: Vec<Vec<u8>>,
    /// Per frame and voxel (as in `frames`): how much it glows, 0 to 255
    /// (MagicaVoxel's emission material, `glows`); empty for a model
    /// without a glowing colour, which is nearly all of them.
    pub glow: Vec<Vec<u8>>,
    /// Per frame and voxel: a direction it is lit by (xyz, snorm) and in w
    /// the faces that use it (bits in `mesh::DIRS` order, `ALL_FACES`: the
    /// whole voxel); the rest, and all when empty, by their own direction.
    /// See `shade`.
    pub shade: Vec<Vec<[i8; 4]>>,
    /// Per frame and voxel: the way the surface faces where a voxel of
    /// smooth glass lies (snorm xyz; zero inside and for the rest), what it
    /// mirrors and glints by: a cut stone's facets, not its voxels' faces.
    /// Empty for a model without smooth glass.
    pub facets: Vec<Vec<[i8; 3]>>,
    /// Per frame: which voxels (indices into `frames`) can be seen at all,
    /// the ones with open space or glass beside them and glass itself. The
    /// rest are never drawn (most of a big model); the simulation still
    /// bursts a body into all of them.
    pub visible: Vec<Vec<u32>>,
    /// Per frame: the visible voxels that are see-through. They are drawn
    /// as cubes every frame, sorted with the other see-through ones; the
    /// opaque ones lie on the GPU (`bank`).
    pub glass: Vec<Vec<u32>>,
    /// Per frame and visible voxel (as in `visible`): the faces another
    /// opaque voxel of the frame lies against (`covered`), never drawn.
    pub covered: Vec<Vec<u8>>,
    /// Per frame: where its opaque visible voxels lie in the game's model
    /// bank (`render::ModelBank::add`); empty until it is put there, and
    /// then the model is drawn as cubes.
    pub bank: Vec<std::ops::Range<u32>>,
    /// Per frame: its run of the bank as the faces drawn of it, once a
    /// bank was baked (`render::ModelBank::bake`), kept for the next.
    pub baked: Vec<crate::render::Baked>,
    /// A figure made of parts (the file's objects have names): each part
    /// of its one frame, turned about its joint when posed (`Part`); none
    /// for a model of frames.
    pub parts: Vec<Part>,
    /// A figure's named poses (`[pose.NAME]` in its `.vvx`).
    pub poses: Vec<crate::vvx::NamedPose>,
    /// Per part (a figure's) or frame: its opaque visible voxels as bits,
    /// made the first time a pointer looks at them (`pick_cells`).
    pick: std::sync::OnceLock<Vec<std::sync::OnceLock<Cells>>>,
}

/// A part's or a frame's opaque visible voxels as bits in the box round
/// them, measured from the model's pivot cell (`v - pivot`): what the
/// pointer's ray walks (`session::pick`). Glass is left out, as the
/// pointer looks through it.
#[derive(Clone, Debug, Default)]
pub struct Cells {
    /// The box's low corner and its cells each way.
    pub lo: IVec3,
    pub size: IVec3,
    /// A bit a cell, x fastest, then y, then z.
    bits: Vec<u64>,
}

impl Cells {
    /// The voxels `visible` (indices into `frame`) that are opaque, from
    /// `pivot`.
    fn of(frame: &[(IVec3, [u8; 4])], visible: &[u32], pivot: IVec3) -> Self {
        let cells = || visible.iter().map(|&k| &frame[k as usize]).filter(|(_, c)| c[3] == 255).map(|(v, _)| *v - pivot);
        let (lo, hi) = cells().fold((IVec3::MAX, IVec3::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)));
        if lo.x > hi.x {
            return Self::default();
        }
        let size = hi - lo + 1;
        let mut out = Self { lo, size, bits: vec![0; (size.x as usize * size.y as usize * size.z as usize).div_ceil(64)] };
        for c in cells() {
            let i = out.index(c);
            out.bits[i / 64] |= 1 << (i % 64);
        }
        out
    }

    fn index(&self, c: IVec3) -> usize {
        let d = c - self.lo;
        (d.z as usize * self.size.y as usize + d.y as usize) * self.size.x as usize + d.x as usize
    }

    /// Whether the cell `c` (from the pivot) holds an opaque visible voxel.
    pub fn has(&self, c: IVec3) -> bool {
        let d = c - self.lo;
        if d.min_element() < 0 || (self.size - d).min_element() <= 0 {
            return false;
        }
        let i = self.index(c);
        self.bits[i / 64] >> (i % 64) & 1 == 1
    }

    /// The bytes its bits take.
    pub fn bytes(&self) -> usize {
        self.bits.len() * 8
    }
}

/// A part of a figure: its name (the object's in the file), its voxels
/// (indices into frame 0, the whole figure), the part it hangs on and
/// moves with, and the joint it turns about, in voxels from the model's
/// pivot cell's minimum corner (`ModelBank`'s). The biggest part is the
/// root, turning about its own middle; every other part hangs on the one
/// it touches most (more of their faces meeting than any other's, among
/// those already hung: a forearm on its upper arm), turning about the
/// middle of where they meet; a part touching none hangs on the nearest,
/// about the middle between their nearest voxels.
///
/// The file may say otherwise, part by part (the editor's FIGURE writes
/// it): a part's `parent` (a part's name) and `joint` (from the pivot,
/// `crate::vvx`). A parent so named wins, and the joint is then worked out
/// against it (the middle of where they meet, else between their nearest
/// voxels); a joint so placed wins over the one worked out. The root is
/// the biggest part that names no parent, but for an empty part (no
/// voxels, `empty`, a node the others hang on): the first empty part
/// naming no parent is the root, turning about the middle of the cell it
/// stands in unless its joint is stated; an empty part naming no parent
/// that is not the root hangs on the root, and any part hung on an empty
/// part turns where that one turns, an empty part where it stands. Halves are a joint's steps (a
/// corner, an edge's or a face's middle, a voxel's). A MagicaVoxel figure
/// brought in may say the same as `_parent` and `_joint` on the transform
/// node that carries the object's `_name` (a joint in the space of the
/// part's own translation `_t`), as an older editor wrote them; they are
/// read, never written.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub voxels: Vec<u32>,
    pub parent: Option<usize>,
    pub joint: Vec3,
    /// The joint is the file's (`joint`), not worked out.
    pub joint_by_hand: bool,
    /// Its rest rotation about its joint, in degrees (`rotation` round,
    /// `pitch`, `roll`, as a pose entry of `frame:model` and in that sense,
    /// `session::turning`), the file's; all 0 unless set. Only the
    /// picture: the simulation, solid cells, bursts and `visible` see the
    /// part unturned. A pose turns on from it (`session::rest_turn`).
    pub rest: [f32; 3],
    /// Where it is drawn moved by less than a voxel (`offset`, from its
    /// `at`), with what hangs on it and its joint; only the picture, as
    /// `rest`. Zero unless the file sets it.
    pub offset: Vec3,
    /// Its voxels that can be seen once it moves apart from the rest (its
    /// own surface, the joint's faces too), and of those the see-through.
    pub visible: Vec<u32>,
    pub glass: Vec<u32>,
    /// Per visible voxel: the faces another opaque voxel of the part lies
    /// against (`covered`).
    pub covered: Vec<u8>,
    /// Its opaque visible voxels in the model bank, and as faces once
    /// baked (`VoxModel::baked`).
    pub bank: std::ops::Range<u32>,
    pub baked: crate::render::Baked,
    /// How it came to hang on its parent (what the editor's FIGURE tells),
    /// and the other parts it lies in the same places as (their place in
    /// the list, how many voxels): the game reads none of it.
    pub hung: Hung,
    pub overlaps: Vec<(usize, u32)>,
    /// An empty part (`vvx::Piece::empty`): no voxels, where it stands from
    /// the model's pivot. None for a part with voxels.
    pub empty: Option<IVec3>,
}

/// How a part came to hang where it hangs (`parts_of`), so that the editor
/// can say so: a rig built by rules nobody sees goes wrong unseen (an arm
/// hung at its hand).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hung {
    /// The biggest part naming no parent, turning about its own middle.
    Root,
    /// On the part the file names (`parent`), set by hand.
    ByHand,
    /// On the part it shares the most faces with among those hung before
    /// it (`faces`), and the next most among them, if another touches it
    /// (its place in the list and its faces).
    Touching { faces: u32, next: Option<(usize, u32)> },
    /// It shared no face with any part hung before it, so it was joined
    /// where it comes nearest: the parts it does touch (none: it touches
    /// nothing), and another hung part that comes as near.
    Nearest { touches: Vec<usize>, as_near: Option<usize> },
}

/// How a voxel mirrors, packed into a byte: metalness in the high four
/// bits, smoothness in the low four (what the shader unpacks). Smooth and
/// not metal at all is glass that mirrors a little.
pub mod metal {
    pub fn pack(metalness: f32, smoothness: f32) -> u8 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 15.0).round() as u8;
        (q(metalness) << 4) | q(smoothness)
    }
}

/// The mistake of parts hanging on each other in a ring (`ring`), the
/// file's word for a parent `key`; none without a ring.
pub(crate) fn ring_mistake(parents: &[Option<usize>], names: &[&str], key: &str) -> Option<String> {
    let chain = (0..parents.len()).find_map(|p| ring(parents, p))?;
    let named: Vec<&str> = chain.iter().map(|&p| names[p]).collect();
    Some(if chain.len() == 2 {
        format!("part '{}' hangs on itself ({key}): it must hang on another part, or on none", named[0])
    } else {
        format!("part '{}' hangs on itself by way of the others ({}): one of them must hang on another part, or on none", named[0], named.join(" on "))
    })
}

/// The parts hanging on each other in a ring by the parents the file names
/// (`parents`, by place), the first found, from part `p` round to it; none
/// if every chain ends at a part naming no parent.
pub fn ring(parents: &[Option<usize>], p: usize) -> Option<Vec<usize>> {
    let mut chain = vec![p];
    let mut at = p;
    while let Some(q) = parents[at] {
        if q == p {
            chain.push(p);
            return Some(chain);
        }
        if chain.contains(&q) || chain.len() > parents.len() {
            return None;
        }
        chain.push(q);
        at = q;
    }
    None
}

/// The parts of a figure (`Part`): `owner` says whose each voxel of `frame`
/// is, `names` the parts in order, `stated` what the file says of each
/// (its parent, its joint from the frame's low corner; no ring among the
/// parents, `ring`), `empty` which parts are empty and the cell each
/// stands in (from the frame's low corner).
pub(crate) fn parts_of(frame: &[(IVec3, [u8; 4])], owner: &[usize], names: Vec<String>, size: IVec3, stated: &[(Option<usize>, Option<Vec3>)], empty: &[Option<IVec3>]) -> Vec<Part> {
    let count = names.len();
    let empty_at = |p: usize| empty.get(p).copied().flatten();
    // Where an empty part stands: the middle of its cell.
    let point = |p: usize| empty_at(p).map(|c| c.as_vec3() + 0.5);
    let cells = crate::world::DenseCells::of(frame.iter().zip(owner).map(|((v, _), &o)| (*v, o as u32)));
    let pivot = IVec3::new(size.x / 2, size.y / 2, 0).as_vec3();
    // Faces two parts share, and the middles of those faces added up.
    let mut touch = vec![vec![(0u32, Vec3::ZERO); count]; count];
    for ((v, _), &a) in frame.iter().zip(owner) {
        for d in crate::mesh::DIRS {
            if let Some(b) = cells.get(*v + d).map(|b| b as usize).filter(|&b| b != a) {
                let (n, at) = &mut touch[a][b];
                *n += 1;
                *at += v.as_vec3() + 0.5 + d.as_vec3() * 0.5;
            }
        }
    }
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); count];
    for (k, &p) in owner.iter().enumerate().filter(|(_, p)| **p < count) {
        members[p].push(k as u32);
    }
    let middle = |p: usize| members[p].iter().map(|&k| frame[k as usize].0.as_vec3() + 0.5).sum::<Vec3>() / members[p].len().max(1) as f32;
    // The root: the first empty part naming no parent, else the biggest
    // part naming none.
    let root = (0..count)
        .find(|&p| empty_at(p).is_some() && stated[p].0.is_none())
        .or_else(|| (0..count).filter(|&p| stated[p].0.is_none()).max_by_key(|&p| (members[p].len(), std::cmp::Reverse(p))))
        .unwrap_or(0);
    let mut parent: Vec<Option<usize>> = vec![None; count];
    let mut joint: Vec<Vec3> = vec![Vec3::ZERO; count];
    joint[root] = stated[root].1.unwrap_or_else(|| point(root).unwrap_or_else(|| middle(root)));
    let mut hung = vec![false; count];
    hung[root] = true;
    // How each came to hang, for the editor to tell (read after the
    // choice, never part of it).
    let mut how = vec![Hung::Root; count];
    // Each part's box, and how near squared a point or another part's box
    // comes to it at the most: the searches below skip what cannot come
    // nearer than the nearest found (a figure of letters apart, a logo,
    // took most of a second to hang without).
    let boxes: Vec<(Vec3, Vec3)> = members.iter().map(|m| m.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), &k| (l.min(frame[k as usize].0.as_vec3()), h.max(frame[k as usize].0.as_vec3())))).collect();
    let point_gap = |v: Vec3, q: usize| (boxes[q].0 - v).max(v - boxes[q].1).max(Vec3::ZERO).length_squared();
    let box_gap = |p: usize, q: usize| (boxes[q].0 - boxes[p].1).max(boxes[p].0 - boxes[q].1).max(Vec3::ZERO).length_squared();
    // Each part's voxels made searchable the first time another comes
    // near it (`Near`): a voxel of `p` asks only the cells about it, not
    // every voxel of `q` (19 marks over a case of 300,000 voxels took a
    // second, half as many parts eleven).
    let near: Vec<std::cell::OnceCell<Near>> = (0..count).map(|_| Default::default()).collect();
    // Between the nearest voxels of `p` and `q` nearer than `bound` (the
    // first pair found of the nearest), and how near squared; `bound`
    // itself if none is.
    let nearest_pair = |p: usize, q: usize, bound: f32| {
        let mut best = (bound, Vec3::ZERO);
        let near = near[q].get_or_init(|| Near::of(members[q].iter().map(|&b| frame[b as usize].0)));
        for &a in &members[p] {
            let va = frame[a as usize].0;
            if point_gap(va.as_vec3(), q) >= best.0 {
                continue;
            }
            if let Some((d, vb)) = near.nearest(va, best.0) {
                best = (d, (va.as_vec3() + vb.as_vec3()) * 0.5 + 0.5);
            }
        }
        best
    };
    // Each part's hung part it touches most (the first of those), and the
    // part hung last, not yet looked at: the choice below asks each free
    // part once, never every pair (a figure of parts by the hundred).
    let mut most: Vec<(u32, usize)> = (0..count).map(|p| (touch[p][root].0, root)).collect();
    let mut fresh: Option<usize> = None;
    for _ in 1..count {
        if let Some(q) = fresh.take() {
            for (p, m) in most.iter_mut().enumerate() {
                let t = touch[p][q].0;
                if t > m.0 || (t == m.0 && q < m.1) {
                    *m = (t, q);
                }
            }
        }
        // A part whose parent the file names, once that one hangs: on it,
        // about the middle of where they meet, else between their nearest
        // voxels.
        if let Some(p) = (0..count).find(|&p| !hung[p] && stated[p].0.is_some_and(|q| hung[q])) {
            let q = stated[p].0.unwrap_or(root);
            // (An empty part where it stands; a part on an empty one where
            // that one turns.)
            let at = match (point(p), empty_at(q)) {
                (Some(at), _) => at,
                (None, Some(_)) => joint[q],
                _ if touch[p][q].0 > 0 => touch[p][q].1 / touch[p][q].0 as f32,
                _ => nearest_pair(p, q, f32::MAX).1,
            };
            how[p] = Hung::ByHand;
            (parent[p], joint[p], hung[p], fresh) = (Some(q), stated[p].1.unwrap_or(at), true, Some(p));
            continue;
        }
        // Of the rest, the part touching the hung ones most; touching none,
        // the nearest.
        let free = |p: usize| !hung[p] && stated[p].0.is_none();
        // An empty part naming no parent besides the root: on the root,
        // where it stands.
        if let Some(p) = (0..count).find(|&p| free(p) && empty_at(p).is_some()) {
            how[p] = Hung::Nearest { touches: Vec::new(), as_near: None };
            (parent[p], joint[p], hung[p], fresh) = (Some(root), stated[p].1.unwrap_or_else(|| point(p).unwrap_or_default()), true, Some(p));
            continue;
        }
        let touching = (0..count).filter(|&p| free(p)).map(|p| (p, most[p].1)).max_by_key(|&(p, q)| (touch[p][q].0, std::cmp::Reverse((p, q))));
        let Some((p, q)) = touching else { break };
        let (p, q, at) = if touch[p][q].0 > 0 {
            let next = (0..count).filter(|&r| hung[r] && r != q && touch[p][r].0 > 0).max_by_key(|&r| (touch[p][r].0, std::cmp::Reverse(r))).map(|r| (r, touch[p][r].0));
            how[p] = Hung::Touching { faces: touch[p][q].0, next };
            (p, q, touch[p][q].1 / touch[p][q].0 as f32)
        } else {
            let mut best = (f32::MAX, p, q, Vec3::ZERO);
            for p in (0..count).filter(|&p| free(p)) {
                for q in (0..count).filter(|&q| hung[q]) {
                    if box_gap(p, q) >= best.0 {
                        continue;
                    }
                    let (d, at) = nearest_pair(p, q, best.0);
                    if d < best.0 {
                        best = (d, p, q, at);
                    }
                }
            }
            // Nothing with voxels hung to come near (an empty root alone):
            // on the root, where it turns.
            if best.0 == f32::MAX && empty.iter().any(Option::is_some) {
                best = (best.0, best.1, root, joint[root]);
            }
            let (p, q) = (best.1, best.2);
            // (Nearer than the float after `best.0`: as near or nearer.)
            let as_near = (0..count).filter(|&r| hung[r] && r != q).find(|&r| best.0 < f32::MAX && box_gap(p, r) <= best.0 && nearest_pair(p, r, best.0.next_up()).0 <= best.0);
            how[p] = Hung::Nearest { touches: (0..count).filter(|&r| touch[p][r].0 > 0).collect(), as_near };
            (p, q, best.3)
        };
        (parent[p], joint[p], hung[p], fresh) = (Some(q), stated[p].1.unwrap_or(at), true, Some(p));
    }
    // Voxels of two parts in one place (`cells` holds the later part's).
    let mut overlap = vec![vec![0u32; count]; count];
    for ((v, _), &a) in frame.iter().zip(owner) {
        if let Some(b) = cells.get(*v).map(|b| b as usize)
            && b != a
        {
            overlap[a][b] += 1;
            overlap[b][a] += 1;
        }
    }
    (0..count)
        .map(|p| {
            let overlaps = (0..count).filter(|&q| overlap[p][q] > 0).map(|q| (q, overlap[p][q])).collect();
            let own: Vec<(IVec3, [u8; 4])> = members[p].iter().map(|&k| frame[k as usize]).collect();
            let (seen, covered) = visible_voxels(&own);
            let visible: Vec<u32> = seen.into_iter().map(|i| members[p][i as usize]).collect();
            let glass = visible.iter().copied().filter(|&k| frame[k as usize].1[3] < 255).collect();
            Part { name: names[p].clone(), voxels: members[p].clone(), parent: parent[p], joint: joint[p] - pivot, joint_by_hand: stated[p].1.is_some(), rest: [0.0; 3], offset: Vec3::ZERO, visible, glass, covered, bank: 0..0, baked: Default::default(), hung: how[p].clone(), overlaps, empty: empty_at(p).map(|c| c - pivot.as_ivec3()) }
        })
        .collect()
}

/// A part's voxels as `parts_of` asks which of them lies nearest a cell:
/// the cells it holds, and its voxels on its surface (a face beside no
/// voxel of its own) in buckets `Near::SIDE` cells each way, each with its
/// place in the part's list. The nearest voxel to a cell the part does not
/// hold lies on its surface (from one inside, a step towards the cell is
/// nearer and still the part's), so the rest are never asked; a search
/// goes out from the cell's bucket ring by ring until no farther ring can
/// come as near.
struct Near {
    cells: crate::world::DenseCells<()>,
    /// The buckets' box (its low corner and size, in buckets); bucket `i`'s
    /// voxels are `surface[starts[i]..starts[i + 1]]`, in the part's order.
    low: IVec3,
    size: IVec3,
    starts: Vec<u32>,
    surface: Vec<(u32, IVec3)>,
}

impl Near {
    const SIDE: i32 = 8;

    fn of(voxels: impl Iterator<Item = IVec3> + Clone) -> Self {
        let cells = crate::world::DenseCells::of(voxels.clone().map(|v| (v, ())));
        let held = |c: IVec3| cells.get(c).is_some();
        let surface: Vec<(u32, IVec3)> = voxels.enumerate().filter(|(_, v)| crate::mesh::DIRS.iter().any(|d| !held(*v + *d))).map(|(i, v)| (i as u32, v)).collect();
        let bucket = |v: IVec3| v.div_euclid(IVec3::splat(Self::SIDE));
        let (low, high) = surface.iter().fold((IVec3::MAX, IVec3::MIN), |(l, h), (_, v)| (l.min(bucket(*v)), h.max(bucket(*v))));
        let size = if surface.is_empty() { IVec3::ZERO } else { high - low + 1 };
        let slot = |v: IVec3| {
            let d = bucket(v) - low;
            (d.x + d.y * size.x + d.z * size.x * size.y) as usize
        };
        // Counted, then laid in place in the part's order.
        let mut starts = vec![0u32; (size.x * size.y * size.z) as usize + 1];
        for (_, v) in &surface {
            starts[slot(*v) + 1] += 1;
        }
        let mut sum = 0;
        for s in &mut starts {
            sum += *s;
            *s = sum;
        }
        let mut next = starts.clone();
        let mut laid = vec![(0, IVec3::ZERO); surface.len()];
        for &(i, v) in &surface {
            let s = &mut next[slot(v)];
            laid[*s as usize] = (i, v);
            *s += 1;
        }
        Self { cells, low, size, starts, surface: laid }
    }

    /// The part's voxel nearest `a` and nearer (squared) than `bound`, the
    /// first in the part's list of the nearest, and how near squared; none
    /// if none is.
    fn nearest(&self, a: IVec3, bound: f32) -> Option<(f32, IVec3)> {
        if self.cells.get(a).is_some() {
            return (0.0 < bound).then_some((0.0, a));
        }
        if self.surface.is_empty() {
            return None;
        }
        let side = Self::SIDE;
        let (at, high) = (a.div_euclid(IVec3::splat(side)), self.low + self.size - 1);
        let reach = (at - self.low).abs().max((high - at).abs()).max_element();
        let va = a.as_vec3();
        // (How near, the place in the part's list, the voxel.)
        let mut best: Option<(f32, u32, IVec3)> = None;
        for r in 0..=reach {
            // A bucket `r` away lies `side * r - side + 1` cells away at
            // least along one axis.
            let gap = if r == 0 { 0.0 } else { (side * r - side + 1) as f32 };
            let least = gap * gap;
            if least >= bound || best.is_some_and(|(d, ..)| least > d) {
                break;
            }
            let (lo, hi) = ((at - r).max(self.low), (at + r).min(high));
            let mut visit = |x: i32, y: i32, z: i32| {
                let d = IVec3::new(x, y, z) - self.low;
                let i = (d.x + d.y * self.size.x + d.z * self.size.x * self.size.y) as usize;
                for &(k, v) in &self.surface[self.starts[i] as usize..self.starts[i + 1] as usize] {
                    let d = va.distance_squared(v.as_vec3());
                    if d < bound && best.is_none_or(|(bd, bk, _)| d < bd || (d == bd && k < bk)) {
                        best = Some((d, k, v));
                    }
                }
            };
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    // Inside the ring's shell only its two ends of a row.
                    if (z - at.z).abs() == r || (y - at.y).abs() == r {
                        (lo.x..=hi.x).for_each(|x| visit(x, y, z));
                    } else {
                        [at.x - r, at.x + r].into_iter().filter(|x| (lo.x..=hi.x).contains(x)).for_each(|x| visit(x, y, z));
                    }
                }
            }
        }
        best.map(|(d, _, v)| (d, v))
    }
}

/// For each voxel of smooth glass on the surface (open space beside it),
/// the way the surface faces there: away from the voxels about it, within
/// `SHADE_REACH`. A stone cut in steps of voxels gets its facets' slant.
fn facets(frame: &[(IVec3, [u8; 4])], metal: &[u8]) -> Vec<[i8; 3]> {
    let filled: crate::world::CellSet = frame.iter().map(|(v, _)| *v).collect();
    frame
        .iter()
        .zip(metal)
        .map(|((v, c), m)| {
            let smooth_glass = c[3] < 255 && *m != 0 && *m >> 4 == 0;
            if !smooth_glass || crate::mesh::DIRS.iter().all(|d| filled.contains(&(*v + *d))) {
                return [0; 3];
            }
            let r = SHADE_REACH;
            let mut away = Vec3::ZERO;
            for z in -r..=r {
                for y in -r..=r {
                    for x in -r..=r {
                        let d = IVec3::new(x, y, z);
                        if d.length_squared() <= r * r + 2 && !filled.contains(&(*v + d)) {
                            away += d.as_vec3();
                        }
                    }
                }
            }
            let n = away.normalize_or_zero() * 127.0;
            [n.x.round() as i8, n.y.round() as i8, n.z.round() as i8]
        })
        .collect()
}

/// How far `VoxModel::shade` looks around a voxel for the surface's
/// direction, and how far an edge voxel's faces look for smooth surface
/// to take theirs from.
const SHADE_REACH: i32 = 2;
const EDGE_REACH: i32 = 4;
/// All six faces (bits in `mesh::DIRS` order).
pub const ALL_FACES: i8 = 63;

impl VoxModel {
    pub fn new(size: IVec3, frames: Vec<Vec<(IVec3, [u8; 4])>>, metal: Vec<Vec<u8>>) -> Self {
        let (visible, covered): (Vec<Vec<u32>>, Vec<Vec<u8>>) = frames.iter().map(|frame| visible_voxels(frame)).unzip();
        let glass = visible.iter().zip(&frames).map(|(seen, frame)| seen.iter().copied().filter(|&k| frame[k as usize].1[3] < 255).collect()).collect();
        let smooth_glass = |m: &u8| *m != 0 && *m >> 4 == 0;
        let facets = if metal.iter().flatten().any(smooth_glass) { frames.iter().zip(&metal).map(|(frame, m)| facets(frame, m)).collect() } else { Vec::new() };
        Self { size, frames, metal, glow: Vec::new(), shade: Vec::new(), facets, visible, glass, covered, bank: Vec::new(), baked: Vec::new(), parts: Vec::new(), poses: Vec::new(), pick: Default::default() }
    }

    /// The opaque visible voxels of part `piece` of a figure, or of frame
    /// `piece` of a model of frames, as bits (`Cells`): made the first
    /// time they are asked for and kept with the model (a game without a
    /// pointer never makes them; a model read anew starts without).
    pub fn pick_cells(&self, piece: usize) -> &Cells {
        let pieces = self.pick.get_or_init(|| (0..if self.parts.is_empty() { self.frames.len() } else { self.parts.len() }).map(|_| Default::default()).collect());
        pieces[piece].get_or_init(|| {
            let pivot = IVec3::new(self.size.x / 2, self.size.y / 2, 0);
            match self.parts.get(piece) {
                Some(part) => Cells::of(&self.frames[0], &part.visible, pivot),
                None => Cells::of(&self.frames[piece], &self.visible[piece], pivot),
            }
        })
    }

    /// How metal voxel `k` of frame `f` is (`metal`; 0 not at all).
    pub fn metal_at(&self, f: usize, k: usize) -> u8 {
        self.metal.get(f).and_then(|m| m.get(k)).copied().unwrap_or(0)
    }

    /// How much voxel `k` of frame `f` glows (`glow`; 0 not at all).
    pub fn glow_at(&self, f: usize, k: usize) -> u8 {
        self.glow.get(f).and_then(|g| g.get(k)).copied().unwrap_or(0)
    }

    /// The direction voxel `k` of frame `f` is lit by (`shade`; none: its
    /// faces' own).
    pub fn shade_at(&self, f: usize, k: usize) -> [i8; 4] {
        self.shade.get(f).and_then(|s| s.get(k)).copied().unwrap_or([0; 4])
    }

    /// Works out how each voxel is lit (`shade`). With `Smooth` a whole
    /// voxel by the direction of the surface around it, the way round shapes
    /// shade softly in pixel art. With `Edges` the same where its
    /// surroundings are one smooth surface; where two surfaces meet (they
    /// stray more than `tolerance` voxels from one) each face takes the
    /// direction of the smooth surface nearby that it belongs to, or keeps
    /// its own: hard edges stay hard, and the faces beside them do not
    /// turn to stripes. Thin parts with open space on both sides, and
    /// glass, keep their faces.
    pub fn shade(&mut self, mode: crate::config::ModelShading, tolerance: f32) {
        use crate::config::ModelShading;
        self.shade = match mode {
            ModelShading::Faces => Vec::new(),
            _ => self.frames.iter().map(|frame| shade_frame(frame, mode == ModelShading::Edges, tolerance)).collect(),
        };
        // (Faces baked before were lit otherwise.)
        self.baked.clear();
        for part in &mut self.parts {
            part.baked = Default::default();
        }
    }
}

/// The voxels of a frame that can be seen: glass, and those with open
/// space or glass on a side.
fn visible_voxels(frame: &[(IVec3, [u8; 4])]) -> (Vec<u32>, Vec<u8>) {
    let opaque = crate::world::DenseCells::of(frame.iter().filter(|(_, c)| c[3] == 255).map(|(v, _)| (*v, ())));
    let filled = |c: IVec3| opaque.get(c).is_some();
    frame
        .iter()
        .enumerate()
        .filter(|(_, (v, c))| c[3] < 255 || crate::mesh::DIRS.iter().any(|d| !filled(*v + *d)))
        .map(|(k, (v, c))| (k as u32, if c[3] == 255 { covered_by(filled, *v) } else { 0 }))
        .unzip()
}

/// The faces of the opaque voxel at `v` that another opaque voxel (of
/// `opaque`, its model's frame or its part) lies against, as bits in
/// `mesh::DIRS` order, in the model's own directions. They are never drawn,
/// from the bank or as cubes: seen nearly edge on, such a face between two
/// voxels of a surface lies at the surface's own depth along the edge and
/// won single pixels there (dots in the neighbouring face's shade, all over
/// a turned figure, and over the level editor's pieces in shade).
pub fn covered(opaque: &crate::world::CellSet, v: IVec3) -> u8 {
    covered_by(|c| opaque.contains(&c), v)
}

/// `covered` by whatever says which cells are opaque.
fn covered_by(opaque: impl Fn(IVec3) -> bool, v: IVec3) -> u8 {
    crate::mesh::DIRS.iter().enumerate().filter(|(_, d)| opaque(v + **d)).fold(0, |bits, (bit, _)| bits | 1 << bit)
}

/// Per voxel: the direction it is lit by (snorm xyz) and in w the faces
/// that use it (bits in `mesh::DIRS` order; the others keep their own).
fn shade_frame(frame: &[(IVec3, [u8; 4])], edges: bool, tolerance: f32) -> Vec<[i8; 4]> {
    if frame.is_empty() {
        return Vec::new();
    }
    let pad = EDGE_REACH + 1;
    let lo = frame.iter().fold(IVec3::MAX, |a, (v, _)| a.min(*v)) - pad;
    let hi = frame.iter().fold(IVec3::MIN, |a, (v, _)| a.max(*v)) + pad;
    let size = hi - lo + 1;
    let inside = |v: IVec3| v.cmpge(lo).all() && v.cmple(hi).all();
    let index = |v: IVec3| {
        let d = v - lo;
        ((d.z * size.y + d.y) * size.x + d.x) as usize
    };
    let mut filled = vec![false; (size.x * size.y * size.z) as usize];
    for (v, _) in frame {
        filled[index(*v)] = true;
    }
    let at = |v: IVec3| inside(v) && filled[index(v)];
    let surface = |v: IVec3| at(v) && crate::mesh::DIRS.iter().any(|d| !at(v + *d));
    let weight = |d: IVec3, sigma: f32| (-(d.length_squared() as f32) / (2.0 * sigma * sigma)).exp();
    let cube = |r: i32| (-r..=r).flat_map(move |z| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| IVec3::new(x, y, z))));

    // The direction of the surface at every surface voxel (towards the open
    // space around it), and whether it lies on one smooth surface there.
    let mut normals = vec![None::<(glam::Vec3, bool)>; filled.len()];
    for (v, color) in frame {
        let v = *v;
        if color[3] < 255 || !surface(v) {
            continue;
        }
        let mut normal = glam::Vec3::ZERO;
        for d in cube(SHADE_REACH).filter(|d| !at(v + *d)) {
            normal += d.as_vec3() * weight(d, 1.5);
        }
        if normal.length() < 0.5 {
            continue;
        }
        let n = normal.normalize();
        let smooth = !edges || {
            // How far the surface voxels around stray from one surface
            // through their middle facing `n`.
            let points: Vec<_> = cube(SHADE_REACH).filter(|d| surface(v + *d)).map(|d| (d.as_vec3(), weight(d, 1.5))).collect();
            let sum: f32 = points.iter().map(|p| p.1).sum();
            let mid = points.iter().map(|(p, w)| *p * *w).sum::<glam::Vec3>() / sum;
            let spread = (points.iter().map(|(p, w)| w * (*p - mid).dot(n).powi(2)).sum::<f32>() / sum).sqrt();
            spread <= tolerance
        };
        normals[index(v)] = Some((n, smooth));
    }

    let s = |c: f32| (c * 127.0).round() as i8;
    frame
        .iter()
        .map(|&(v, _)| {
            let Some((n, smooth)) = normals[index(v)] else { return [0; 4] };
            if smooth {
                return [s(n.x), s(n.y), s(n.z), ALL_FACES];
            }
            // An edge: each open face takes the direction of the smooth
            // surface nearby that faces its way (within about 75 degrees: a
            // gentle slope's risers still belong to it, the other side of an
            // edge, at 90, does not).
            let mut faces = [None::<glam::Vec3>; 6];
            for (f, dir) in crate::mesh::DIRS.iter().enumerate() {
                if at(v + *dir) {
                    continue;
                }
                let mut sum = glam::Vec3::ZERO;
                for d in cube(EDGE_REACH) {
                    if let Some((m, true)) = inside(v + d).then(|| normals[index(v + d)]).flatten()
                        && m.dot(dir.as_vec3()) > 0.25
                    {
                        sum += m * weight(d, 2.0);
                    }
                }
                faces[f] = (sum.length() > 1e-3).then(|| sum.normalize());
            }
            // One direction a voxel carries: the face's most turned away
            // from its own; the faces close to it use it, the rest their own.
            let turned = |f: usize| faces[f].map_or(0.0, |m| 1.0 - m.dot(crate::mesh::DIRS[f].as_vec3()));
            let Some(main) = (0..6).filter(|&f| faces[f].is_some()).max_by(|&a, &b| turned(a).total_cmp(&turned(b))) else {
                return [0; 4];
            };
            let m = faces[main].unwrap();
            let mask = (0..6).filter(|&f| faces[f].is_some_and(|o| o.dot(m) > 0.9)).fold(0, |bits, f| bits | 1 << f);
            [s(m.x), s(m.y), s(m.z), mask]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// A file whose objects have names is a figure of parts: one frame of
    /// them all as they stand; the biggest part the root; each other hung
    /// on the part it touches most, about the middle of where they meet;
    /// one touching none on the nearest. Without names, models are frames.
    #[test]
    fn a_figure_hangs_each_part_on_what_it_touches() {
        let dir = crate::scratch::Scratch::new("figure");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("figure.vox");
        write_figure(&file, &[("head", IVec3::new(4, 4, 4), IVec3::new(0, 0, 8)), ("body", IVec3::new(4, 4, 8), IVec3::ZERO), ("arm", IVec3::new(1, 2, 6), IVec3::new(4, 1, 2)), ("hat", IVec3::new(2, 2, 1), IVec3::new(1, 1, 14))]);
        let m = load_model(&file).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!((m.frames.len(), m.frames[0].len(), m.size), (1, 64 + 128 + 12 + 4, IVec3::new(5, 4, 15)));
        let by = |name: &str| m.parts.iter().position(|p| p.name == name).unwrap();
        let (head, body, arm, hat) = (by("head"), by("body"), by("arm"), by("hat"));
        assert_eq!(m.parts[body].parent, None, "the biggest is the root");
        assert_eq!((m.parts[head].parent, m.parts[arm].parent, m.parts[hat].parent), (Some(body), Some(body), Some(head)));
        // Joints from the pivot cell's low corner (2, 2, 0).
        assert_eq!(m.parts[head].joint, Vec3::new(0.0, 0.0, 8.0), "the neck: the middle of the head's underside");
        assert_eq!(m.parts[arm].joint, Vec3::new(2.0, 0.0, 5.0), "the shoulder: the middle of where the arm meets the body's side");
        assert_eq!(m.parts[hat].joint.z, 13.0, "between the hat and the head's top");
        assert!(m.parts.iter().all(|p| !p.visible.is_empty()));
    }

    /// How each part came to hang is told without changing it: a part
    /// apart from the rest is joined where it comes nearest and says it
    /// touches nothing; one touching two hung parts alike says which came
    /// second; voxels of two parts in one place are counted.
    #[test]
    fn a_figure_tells_how_its_parts_hang() {
        let dir = crate::scratch::Scratch::new("hung");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("figure.vox");
        // A scarf as much on the body as on the head, a hand off by two,
        // a badge sunk one voxel into the body.
        write_figure(&file, &[("body", IVec3::new(4, 4, 8), IVec3::ZERO), ("head", IVec3::new(4, 4, 4), IVec3::new(0, 0, 8)), ("scarf", IVec3::new(1, 4, 2), IVec3::new(4, 0, 7)), ("hand", IVec3::new(1, 2, 2), IVec3::new(7, 1, 2)), ("badge", IVec3::new(2, 1, 1), IVec3::new(1, 3, 4))]);
        let m = load_model(&file).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let by = |name: &str| m.parts.iter().position(|p| p.name == name).unwrap();
        let (body, head, scarf, hand, badge) = (by("body"), by("head"), by("scarf"), by("hand"), by("badge"));
        assert_eq!(m.parts[body].hung, Hung::Root);
        assert_eq!(m.parts[head].hung, Hung::Touching { faces: 16, next: None });
        assert_eq!(m.parts[scarf].parent, Some(body), "a tie goes to the part first in the file");
        assert_eq!(m.parts[scarf].hung, Hung::Touching { faces: 4, next: Some((head, 4)) });
        assert_eq!(m.parts[hand].parent, Some(body));
        assert_eq!(m.parts[hand].hung, Hung::Nearest { touches: Vec::new(), as_near: None });
        assert_eq!(m.parts[badge].overlaps, vec![(body, 2)]);
        assert_eq!(m.parts[body].overlaps, vec![(badge, 2)]);
    }

    /// The parents and joints as they were worked out before a rig could
    /// be set by hand (kept here as it was, to hold today's against it).
    fn rig_before(frame: &[(IVec3, [u8; 4])], owner: &[usize], count: usize, size: IVec3) -> Vec<(Option<usize>, Vec3)> {
        let cells: crate::world::CellMap<usize> = frame.iter().zip(owner).map(|((v, _), &o)| (*v, o)).collect();
        let pivot = IVec3::new(size.x / 2, size.y / 2, 0).as_vec3();
        let mut touch = vec![vec![(0u32, Vec3::ZERO); count]; count];
        for ((v, _), &a) in frame.iter().zip(owner) {
            for d in crate::mesh::DIRS {
                if let Some(&b) = cells.get(&(*v + d)).filter(|&&b| b != a) {
                    let (n, at) = &mut touch[a][b];
                    *n += 1;
                    *at += v.as_vec3() + 0.5 + d.as_vec3() * 0.5;
                }
            }
        }
        let members: Vec<Vec<u32>> = (0..count).map(|p| (0..owner.len() as u32).filter(|&k| owner[k as usize] == p).collect()).collect();
        let middle = |p: usize| members[p].iter().map(|&k| frame[k as usize].0.as_vec3() + 0.5).sum::<Vec3>() / members[p].len().max(1) as f32;
        let root = (0..count).max_by_key(|&p| (members[p].len(), std::cmp::Reverse(p))).unwrap_or(0);
        let (mut parent, mut joint, mut hung) = (vec![None; count], vec![Vec3::ZERO; count], vec![false; count]);
        joint[root] = middle(root);
        hung[root] = true;
        for _ in 1..count {
            let touching = (0..count).filter(|&p| !hung[p]).flat_map(|p| (0..count).filter(|&q| hung[q]).map(move |q| (p, q))).max_by_key(|&(p, q)| (touch[p][q].0, std::cmp::Reverse((p, q))));
            let Some((p, q)) = touching else { break };
            let (p, q, at) = if touch[p][q].0 > 0 {
                (p, q, touch[p][q].1 / touch[p][q].0 as f32)
            } else {
                let mut best = (f32::MAX, p, q, Vec3::ZERO);
                for p in (0..count).filter(|&p| !hung[p]) {
                    for q in (0..count).filter(|&q| hung[q]) {
                        for &a in &members[p] {
                            for &b in &members[q] {
                                let (va, vb) = (frame[a as usize].0.as_vec3(), frame[b as usize].0.as_vec3());
                                let d = va.distance_squared(vb);
                                if d < best.0 {
                                    best = (d, p, q, (va + vb) * 0.5 + 0.5);
                                }
                            }
                        }
                    }
                }
                (best.1, best.2, best.3)
            };
            (parent[p], joint[p], hung[p]) = (Some(q), at, true);
        }
        (0..count).map(|p| (parent[p], joint[p] - pivot)).collect()
    }

    /// A figure whose file sets no rig hangs exactly as before rigs could
    /// be set: many figures of boxes, touching, apart, overlapping.
    #[test]
    fn a_figure_without_a_rig_hangs_as_before() {
        let mut seed = 0x2545_f491_u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        for _ in 0..300 {
            let count = 2 + next(6) as usize;
            let mut frame = Vec::new();
            let mut owner = Vec::new();
            for p in 0..count {
                let (size, low) = (IVec3::new(1 + next(4), 1 + next(4), 1 + next(5)), IVec3::new(next(10), next(6), next(12)));
                for z in 0..size.z {
                    for y in 0..size.y {
                        for x in 0..size.x {
                            frame.push((low + IVec3::new(x, y, z), [p as u8, 0, 0, 255]));
                            owner.push(p);
                        }
                    }
                }
            }
            let size = frame.iter().fold(IVec3::ZERO, |s, (v, _)| s.max(*v + 1));
            let names = (0..count).map(|p| format!("p{p}")).collect();
            let now: Vec<(Option<usize>, Vec3)> = parts_of(&frame, &owner, names, size, &vec![(None, None); count], &[]).iter().map(|p| (p.parent, p.joint)).collect();
            assert_eq!(now, rig_before(&frame, &owner, count, size));
        }
    }

    /// The same of parts held apart inside a hollow one (a tray, its rim
    /// round them, so every one lies within its box): what the nearest
    /// voxels decide, every voxel against every other as before.
    #[test]
    fn parts_apart_in_a_tray_hang_as_before() {
        let mut seed = 0x9e37_79b9_u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        for _ in 0..200 {
            let (mut frame, mut owner) = (Vec::new(), Vec::new());
            let tray = IVec3::new(8 + next(10), 6 + next(8), 4 + next(5));
            for z in 0..tray.z {
                for y in 0..tray.y {
                    for x in 0..tray.x {
                        if z == 0 || x == 0 || y == 0 || x == tray.x - 1 || y == tray.y - 1 {
                            frame.push((IVec3::new(x, y, z), [0, 0, 0, 255]));
                            owner.push(0);
                        }
                    }
                }
            }
            let count = 2 + next(6) as usize;
            for p in 1..count {
                // Standing on the floor or held over it, a box or its shell.
                let size = IVec3::new(1 + next(3), 1 + next(3), 1 + next(3));
                let low = IVec3::new(1 + next(tray.x - 2), 1 + next(tray.y - 2), 1 + next(3));
                let shell = next(2) == 0;
                for z in 0..size.z {
                    for y in 0..size.y {
                        for x in 0..size.x {
                            let edge = x == 0 || y == 0 || z == 0 || x == size.x - 1 || y == size.y - 1 || z == size.z - 1;
                            if !shell || edge {
                                frame.push((low + IVec3::new(x, y, z), [p as u8, 0, 0, 255]));
                                owner.push(p);
                            }
                        }
                    }
                }
            }
            let size = frame.iter().fold(IVec3::ZERO, |s, (v, _)| s.max(*v + 1));
            let names = (0..count).map(|p| format!("p{p}")).collect();
            let now: Vec<(Option<usize>, Vec3)> = parts_of(&frame, &owner, names, size, &vec![(None, None); count], &[]).iter().map(|p| (p.parent, p.joint)).collect();
            assert_eq!(now, rig_before(&frame, &owner, count, size));
        }
    }

    /// `Near` finds what looking at every voxel finds: the nearest nearer
    /// than the bound, of those the first in the list (ties are many on a
    /// grid), inside the part or far from it, on solid, hollow and
    /// scattered parts and with negative places.
    #[test]
    fn the_nearest_voxel_is_the_one_every_voxel_looked_at_finds() {
        let mut seed = 0x2545_f491_u64;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        let every = |voxels: &[IVec3], a: IVec3, bound: f32| {
            let mut best = (bound, None);
            for &b in voxels {
                let d = a.as_vec3().distance_squared(b.as_vec3());
                if d < best.0 {
                    best = (d, Some(b));
                }
            }
            best.1.map(|b| (best.0, b))
        };
        for round in 0..300 {
            let size = IVec3::new(1 + next(40), 1 + next(30), 1 + next(20));
            let low = IVec3::new(next(30) - 15, next(30) - 15, next(10) - 5);
            let mut voxels = Vec::new();
            for z in 0..size.z {
                for y in 0..size.y {
                    for x in 0..size.x {
                        let edge = x == 0 || y == 0 || z == 0 || x == size.x - 1 || y == size.y - 1 || z == size.z - 1;
                        let keep = match round % 3 {
                            0 => true,
                            1 => edge,
                            _ => next(9) == 0,
                        };
                        if keep {
                            voxels.push(low + IVec3::new(x, y, z));
                        }
                    }
                }
            }
            // Shuffled a little, so the list's order is not the buckets'.
            for i in (1..voxels.len()).rev() {
                voxels.swap(i, next(i as i32 + 1) as usize);
            }
            let near = Near::of(voxels.iter().copied());
            for _ in 0..40 {
                let a = low + IVec3::new(next(size.x + 40) - 20, next(size.y + 40) - 20, next(size.z + 30) - 15);
                for bound in [f32::MAX, 1.0 + next(200) as f32, next(6) as f32, (next(30) as f32).next_up()] {
                    assert_eq!(near.nearest(a, bound), every(&voxels, a, bound), "round {round}, from {a} under {bound}");
                }
            }
        }
    }

    /// A figure of 200 parts in a box 512 by 300 by 30 (a case, buttons on
    /// it, every tenth a mark held a voxel over it, touching nothing) is
    /// read, and a game holding it in its level loads, in a time that
    /// grows with its voxels: it took 3.4 s to read when every mark asked
    /// every voxel of the case for the nearest, under 100 ms now. Measured
    /// against the case alone as a model of one frame, read and loaded the
    /// same way on the same machine, the best of two each (a slow or busy
    /// machine is slow for both; milliseconds failed on the CI's runner):
    /// the figure within 20 times its time (here about 6 and 3), where the
    /// marks asking every voxel took some 300.
    #[test]
    fn a_big_figure_of_parts_loads_quickly() {
        use crate::game::Game as _;
        let (width, depth, parts) = (512, 300, 200);
        let (px, py) = (width / 2, depth / 2);
        let part = |name: &str, at: (i32, i32, i32), layers: &str| format!("[[part]]\nname = \"{name}\"\nat = [{}, {}, {}]\nlayers = \"\"\"\n{layers}\"\"\"\n\n", at.0 - px, at.1 - py, at.2);
        let head = format!("format = \"voxcade voxel 1\"\nsize = [{width}, {depth}, 30]\n\n[palette]\na = \"#34343a\"\nb = \"#d6d4cc\"\nc = \"#c8382a\"\n\n");
        // The case: a tray, its floor two voxels thick, its rim 24 high.
        let (full, rim) = ("a".repeat(width as usize), format!("aa{}aa", ".".repeat(width as usize - 4)));
        let case = format!("{full} *{depth}\n*2\n\n{full} *2\n{rim} *{}\n{full} *2\n*22\n", depth - 4);
        let mut text = head.clone() + &part("case", (0, 0, 0), &case);
        let cols = 18;
        for i in 0..parts {
            let (x, y) = (2 + (i % cols) * (width - 12) / cols, 6 + (i / cols) * (depth - 12) / ((parts + cols - 1) / cols));
            text += &if i % 10 == 9 { part(&format!("mark_{i}"), (x, y, 3), &format!("{} *8\n", "c".repeat(8))) } else { part(&format!("button_{i}"), (x, y, 2), &format!("{} *6\n*3\n", "b".repeat(6))) };
        }
        // The case alone, a model of one frame: the measure.
        let plain = format!("{head}[[frame]]\nlayers = \"\"\"\n{case}\"\"\"\n");
        let timed = |f: &mut dyn FnMut()| {
            (0..2).map(|_| {
                let started = std::time::Instant::now();
                f();
                started.elapsed().as_secs_f64() * 1000.0
            }).fold(f64::INFINITY, f64::min)
        };
        let mut model = None;
        let read = timed(&mut || model = Some(crate::vvx::read(&text).unwrap()));
        let read_plain = timed(&mut || drop(crate::vvx::read(&plain).unwrap()));
        let model = model.unwrap();
        assert_eq!(model.parts.len(), parts as usize + 1);
        let marks = model.parts.iter().filter(|p| p.name.starts_with("mark")).collect::<Vec<_>>();
        assert!(marks.len() == 20 && marks.iter().all(|p| p.parent == Some(0) && matches!(p.hung, Hung::Nearest { .. })), "the marks hang on the case by their nearest voxels");
        let game_of = |name: &str, text: &str| {
            let dir = crate::scratch::Scratch::new(name);
            std::fs::create_dir_all(dir.join("levels")).unwrap();
            std::fs::write(dir.join("machine.vvx"), text).unwrap();
            std::fs::write(dir.join("conf.lua"), format!("function conf(c)\n  c.voxcade = \"{}\"\n  c.world.size = nil\nend\n", env!("CARGO_PKG_VERSION"))).unwrap();
            std::fs::write(dir.join("main.lua"), "function on_level_start() end\n").unwrap();
            std::fs::write(dir.join("levels/room.toml"), "format = \"voxcade level 1\"\nsize = [580, 340, 40]\n\n[[thing]]\nname = \"machine\"\nmodel = \"machine.vvx\"\nat = [290, 170, 1]\n\n[[place]]\nname = \"start\"\nat = [290, 156, 1]\n").unwrap();
            dir
        };
        let (dir, plain_dir) = (game_of("big-figure", &text), game_of("big-figure-plain", &plain));
        let mut halted = None;
        let loaded = timed(&mut || halted = Some(crate::session::Session::<crate::Voxcade>::load(&dir).unwrap().game.halted().is_none()));
        let loaded_plain = timed(&mut || drop(crate::session::Session::<crate::Voxcade>::load(&plain_dir).unwrap()));
        assert_eq!(halted, Some(true));
        println!("a figure of {} parts, {} voxels: read in {read:.1} ms, its game loaded in {loaded:.1} ms; the case alone read in {read_plain:.1} ms, loaded in {loaded_plain:.1} ms", model.parts.len(), model.frames[0].len());
        assert!(read < 20.0 * read_plain && loaded < 20.0 * loaded_plain, "read in {read:.1} ms, loaded in {loaded:.1} ms; the case alone read in {read_plain:.1} ms, loaded in {loaded_plain:.1} ms");
    }

    /// Parents and joints set in the file win: a parent named hangs the
    /// part on it, its joint worked out against it (where they meet, else
    /// between their nearest voxels); a joint placed (in the scene, as the
    /// translations are) is where it turns. Parts the file says nothing of
    /// hang as the rules find; the root is the biggest naming no parent.
    #[test]
    fn a_rig_set_in_the_file_wins() {
        let dir = crate::scratch::Scratch::new("rig");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("figure.vox");
        // A body, a head on it, an arm held apart from the body and a hand
        // on the arm's end.
        let parts = [("body", IVec3::new(4, 4, 8), IVec3::ZERO), ("head", IVec3::new(4, 4, 4), IVec3::new(0, 0, 8)), ("arm", IVec3::new(1, 2, 5), IVec3::new(6, 1, 2)), ("hand", IVec3::new(1, 2, 1), IVec3::new(6, 1, 1))];
        write_figure_with(&file, &parts, &[("arm", "_parent", "head"), ("arm", "_joint", "6.5 2 7"), ("hand", "_joint", "6 1.5 1.5")]);
        let m = load_model(&file).unwrap();
        let by = |name: &str| m.parts.iter().position(|p| p.name == name).unwrap();
        let (body, head, arm, hand) = (by("body"), by("head"), by("arm"), by("hand"));
        assert_eq!((m.parts[body].parent, m.parts[head].parent), (None, Some(body)));
        assert_eq!((m.parts[arm].parent, m.parts[arm].hung.clone()), (Some(head), Hung::ByHand));
        // From the pivot cell's low corner (3, 2, 0); the scene's low
        // corner is the body's (0, 0, 0).
        assert_eq!((m.parts[arm].joint, m.parts[arm].joint_by_hand), (Vec3::new(3.5, 0.0, 7.0), true));
        assert_eq!(m.parts[hand].parent, Some(arm), "on the arm by the rules");
        assert_eq!(m.parts[hand].joint, Vec3::new(3.0, -0.5, 1.5));
        assert!(!m.parts[head].joint_by_hand && m.parts[head].hung != Hung::ByHand);
        // A parent named, no joint: where the two meet; touching nothing of
        // it, between their nearest voxels.
        write_figure_with(&file, &parts, &[("arm", "_parent", "head")]);
        let m = load_model(&file).unwrap();
        assert_eq!((m.parts[arm].parent, m.parts[arm].joint), (Some(head), Vec3::new(2.0, -0.5, 7.5)), "between (6, 1, 6) and (3, 1, 8), the first nearest pair");
        // The biggest part hung on another: the root is the biggest naming
        // none.
        write_figure_with(&file, &parts, &[("body", "_parent", "head")]);
        let m = load_model(&file).unwrap();
        assert_eq!((m.parts[head].parent, m.parts[body].parent, m.parts[arm].parent), (None, Some(head), Some(body)));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// What a file says of its rig that cannot be is said plainly, with
    /// the file: a parent no part is called, parts hanging on each other
    /// in a ring, a joint that is not three numbers.
    #[test]
    fn a_rig_that_cannot_be_is_said_plainly() {
        let dir = crate::scratch::Scratch::new("rig-wrong");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("figure.vox");
        let parts = [("body", IVec3::new(4, 4, 8), IVec3::ZERO), ("head", IVec3::new(4, 4, 4), IVec3::new(0, 0, 8)), ("arm", IVec3::new(1, 2, 5), IVec3::new(4, 1, 2))];
        let said = |rig: &[(&str, &str, &str)]| {
            write_figure_with(&file, &parts, rig);
            load_model(&file).err().map(|e| format!("{e:#}")).unwrap_or_default()
        };
        let e = said(&[("arm", "_parent", "leg")]);
        assert!(e.contains("figure.vox") && e.contains("part 'arm' hangs on 'leg', but no part is called so"), "{e}");
        let e = said(&[("arm", "_parent", "head"), ("head", "_parent", "arm")]);
        assert!(e.contains("figure.vox") && e.contains("hangs on itself by way of the others") && e.contains("head on arm on head"), "{e}");
        let e = said(&[("head", "_parent", "head")]);
        assert!(e.contains("part 'head' hangs on itself"), "{e}");
        let e = said(&[("arm", "_joint", "1 2")]);
        assert!(e.contains("figure.vox") && e.contains("part 'arm': its joint '1 2' is not three numbers"), "{e}");
        assert!(said(&[("arm", "_joint", "1 2.5 -3")]).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A colour with MagicaVoxel's glass material is see-through, by its
    /// transparency; the rest of the model stays opaque.
    /// A model draws only the voxels that can be seen: a solid cube its
    /// shell, and what lies behind glass.
    #[test]
    fn a_model_draws_only_what_can_be_seen() {
        let cube = |glass: bool| {
            let mut voxels = Vec::new();
            for z in 0..4 {
                for y in 0..4 {
                    for x in 0..4 {
                        let alpha = if glass && y == 0 { 120 } else { 255 };
                        voxels.push((IVec3::new(x, y, z), [200, 200, 200, alpha]));
                    }
                }
            }
            VoxModel::new(IVec3::splat(4), vec![voxels], vec![Vec::new()])
        };
        assert_eq!(cube(false).visible[0].len(), 4 * 4 * 4 - 2 * 2 * 2, "only the shell");
        // A glass front shows the four inner voxels behind it.
        assert_eq!(cube(true).visible[0].len(), 4 * 4 * 4 - 2 * 2 * 2 + 2 * 2);
    }

    /// Model shading: a sphere is lit voxel by voxel by its surface's
    /// direction; with edges a crate's corner keeps each face's own light,
    /// and a 45 degree ramp is one smooth slope, its sides included.
    #[test]
    fn smooth_shading_keeps_hard_edges() {
        use crate::config::ModelShading;
        let model = |filled: &dyn Fn(i32, i32, i32) -> bool| {
            let mut voxels = Vec::new();
            for z in 0..20 {
                for y in 0..20 {
                    for x in 0..20 {
                        if filled(x, y, z) {
                            voxels.push((IVec3::new(x, y, z), [200, 200, 200, 255]));
                        }
                    }
                }
            }
            VoxModel::new(IVec3::splat(20), vec![voxels], vec![Vec::new()])
        };
        let shade_of = |m: &VoxModel, v: IVec3| {
            let k = m.frames[0].iter().position(|(p, _)| *p == v).unwrap();
            let [x, y, z, faces] = m.shade[0][k];
            (glam::Vec3::new(x as f32, y as f32, z as f32) / 127.0, faces)
        };

        let mut sphere = model(&|x, y, z| IVec3::new(x, y, z).as_vec3().distance(glam::Vec3::splat(9.5)) < 9.0);
        sphere.shade(ModelShading::Edges, 0.5);
        let (n, faces) = shade_of(&sphere, IVec3::new(16, 9, 15));
        assert_eq!(faces, ALL_FACES, "a voxel on the sphere is not lit as a whole");
        assert!(n.x > 0.4 && n.z > 0.4, "the sphere's upper right faces {n}");

        let mut crate_ = model(&|x, y, z| (2..18).contains(&x) && (2..18).contains(&y) && (2..18).contains(&z));
        crate_.shade(ModelShading::Edges, 0.5);
        let (n, faces) = shade_of(&crate_, IVec3::new(10, 2, 17));
        assert!(faces == 0 || (n.z.abs() > 0.99 || n.y.abs() > 0.99) && faces != ALL_FACES, "the crate's top front edge went soft: {n} for faces {faces:06b}");
        crate_.shade(ModelShading::Smooth, 0.5);
        assert_eq!(shade_of(&crate_, IVec3::new(10, 2, 17)).1, ALL_FACES);

        let mut ramp = model(&|x, y, z| (2..14).contains(&x) && z <= y);
        ramp.shade(ModelShading::Edges, 0.5);
        for x in [2, 8] {
            let (n, faces) = shade_of(&ramp, IVec3::new(x, 10, 10));
            let slope = glam::Vec3::new(0.0, -1.0, 1.0).normalize();
            assert!(n.dot(slope) > 0.97, "the ramp at x {x} faces {n}");
            // Its top (+z) and front (-y) use the slope; at the side the side
            // face (-x) keeps its own.
            assert_eq!(faces & 0b01_1000, 0b01_1000, "x {x}: faces {faces:06b}");
            if x == 2 {
                assert_eq!(faces & 0b10, 0, "the side face went soft");
            }
        }
    }

    /// Glass is see-through by its transparency; written by vengi, which
    /// keeps only an alpha, by that; blend by its alpha; metal not at all.
    #[test]
    fn glass_from_magicavoxel_and_vengi_is_see_through() {
        let material = |props: &[(&str, &str)]| dot_vox::Material { id: 1, properties: props.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        assert!(opacity(&material(&[("_type", "_glass"), ("_trans", "0.6")])).is_some_and(|o| (o - 0.4).abs() < 1e-6));
        assert_eq!(opacity(&material(&[("_type", "_glass"), ("_alpha", "0.3")])), Some(0.3), "vengi's glass");
        assert_eq!(opacity(&material(&[("_type", "_glass")])), Some(0.5));
        assert_eq!(opacity(&material(&[("_type", "_blend"), ("_alpha", "0.25")])), Some(0.25));
        assert_eq!(opacity(&material(&[("_type", "_metal"), ("_alpha", "0.25")])), None);
    }

    #[test]
    fn glass_in_a_model_is_see_through() {
        let model = load_model(Path::new("games/moreblood/huey.vvx")).unwrap();
        let alphas: Vec<u8> = model.frames[0].iter().map(|(_, c)| c[3]).collect();
        let glass = alphas.iter().filter(|&&a| a < 255).count();
        assert!(glass > 20, "only {glass} glass voxels");
        assert!(alphas.iter().filter(|&&a| a < 255).all(|&a| (90..=115).contains(&a)), "the glass is not 60% see-through");
        assert!(glass < alphas.len() / 4, "too much is glass");
    }

    /// Glass mirrors by its roughness, not as metal; glass without one
    /// (More Blood's cockpit) mirrors nothing. Voxkeep's cut gem takes its
    /// facets' slant: its table faces up, its girdle out, its point down.
    #[test]
    fn smooth_glass_mirrors_by_its_facets() {
        let huey = load_model(Path::new("games/moreblood/huey.vvx")).unwrap();
        assert!(huey.frames.iter().zip(&huey.metal).all(|(f, m)| f.iter().zip(m).all(|((_, c), m)| c[3] == 255 || *m == 0)), "the cockpit mirrors");
        assert!(huey.facets.is_empty());
        let gem = load_model(Path::new("games/voxkeep/gem.vvx")).unwrap();
        assert!(gem.metal[0].iter().all(|&m| m >> 4 == 0 && m & 15 > 6), "the gem is not smooth glass");
        let facet = |v: IVec3| {
            let k = gem.frames[0].iter().position(|(p, _)| *p == v).unwrap();
            let [x, y, z] = gem.facets[0][k];
            glam::Vec3::new(x as f32, y as f32, z as f32) / 127.0
        };
        assert!(facet(IVec3::new(3, 3, 5)).z > 0.9, "the table faces {}", facet(IVec3::new(3, 3, 5)));
        assert!(facet(IVec3::new(0, 3, 3)).x < -0.7, "the girdle faces {}", facet(IVec3::new(0, 3, 3)));
        assert!(facet(IVec3::new(3, 3, 0)).z < -0.7, "the point faces {}", facet(IVec3::new(3, 3, 0)));
        let inside = gem.frames[0].iter().position(|(p, _)| *p == IVec3::new(3, 3, 3)).unwrap();
        assert_eq!(gem.facets[0][inside], [0; 3], "inside, no facet");
    }

    /// Colours with MagicaVoxel's metal material come out metal, by their
    /// metalness and roughness; the blood on More Blood's dog tags does not.
    #[test]
    fn metal_in_a_model_shines() {
        let model = load_model(Path::new("games/moreblood/dogtags.vvx")).unwrap();
        let steel = model.frames[0].iter().zip(&model.metal[0]).filter(|((_, c), _)| c[..3] == [168, 172, 176]);
        assert!(steel.clone().count() > 100);
        assert!(steel.clone().all(|(_, &m)| m >> 4 == 15 && m & 15 > 6), "steel is not shiny metal");
        let blood = model.frames[0].iter().zip(&model.metal[0]).filter(|((_, c), _)| c[..3] == [150, 20, 18]);
        assert!(blood.clone().count() > 0 && blood.clone().all(|(_, &m)| m == 0), "the blood shines like metal");
    }

    /// A model the game names that is not there is said to be missing,
    /// `.vox` or not (`model = "heart.vox"` once read "a MagicaVoxel file"
    /// and told to import a file there was none of); a `.vox` that is there
    /// is told how to come in.
    #[test]
    fn a_model_not_there_is_said_missing_and_a_vox_there_how_to_come_in() {
        let dir = crate::scratch::Scratch::new("model-missing");
        let files = crate::files::Files::folder(&dir);
        for name in ["heart.vox", "heart.png"] {
            let e = load_model_in(&files, &dir.join(name)).err().unwrap().to_string();
            assert!(e.ends_with(&format!("{name}: there is no such file (a model is a .vvx file, Voxcade's own, text)")), "{e}");
        }
        write_figure(&dir.join("heart.vox"), &[("body", IVec3::new(2, 2, 2), IVec3::ZERO)]);
        let e = load_model_in(&files, &dir.join("heart.vox")).err().unwrap().to_string();
        assert!(e.contains("heart.vox: a MagicaVoxel file") && e.contains("voxcade import <game>") && e.contains("heart.vvx"), "{e}");
    }
}
