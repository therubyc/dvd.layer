//! The disc: which layers there are, where they sit, their A and B settings,
//! the interference links between them and the mod sources. The editor owns
//! the master copy (behind a lock, saved with the project); the audio thread
//! copies it into a fixed-size `Snap` without allocating.

use serde::{Deserialize, Serialize};

pub const MAX_LAYERS: usize = 12;
pub const MAX_LINKS: usize = 12;
pub const STACKS: usize = 3;
pub const PER_STACK: usize = 4;
pub const NSRC: usize = 5;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LType {
    #[default]
    Disc,
    Pit,
    Smear,
    Loop,
    Scramble,
    Burn,
    Phase,
    /// 0.4: grabs hits and plays them back as a ratchet pattern
    Grab,
}

pub const TYPES: [LType; 8] = [LType::Disc, LType::Pit, LType::Smear, LType::Loop, LType::Scramble, LType::Burn, LType::Phase, LType::Grab];
/// GRAB: what a step of the 16 holds: 0 = rest, 1 = one hit, 2..4 = a ratchet
pub const GRAB_MAX: u8 = 4;
/// GRAB RATE: the step grid in beats (1/8, 1/16, 1/16T, 1/32)
pub const GRAB_DIVS: [&str; 4] = ["1/8", "1/16", "1/16T", "1/32"];
pub const GRAB_DIVB: [f64; 4] = [0.5, 0.25, 1.0 / 6.0, 0.125];
pub fn grab_idx(e: f32) -> usize {
    (e.clamp(0.0, 1.0) * 3.0).round() as usize
}
/// a step of the GRAB pattern as it plays (RANDOM replaces steps by chance)
pub fn grab_step(pat: &[u8; 16], st: i64, r: f32, seed: i64) -> (u8, bool) {
    let i = st.rem_euclid(16) as usize;
    if r > 0.0 && hash(st, 21, seed) < r {
        let v = if hash(st, 22, seed) < 0.45 { 0 } else { 1 + (hash(st, 23, seed) * GRAB_MAX as f32).floor().min(3.0) as u8 };
        (v, true)
    } else {
        (pat[i].min(GRAB_MAX), false)
    }
}
/// LOOP HOLD (0.5.2): how many slices replay one grab
pub const LOOP_HOLD: [u8; 5] = [1, 2, 4, 8, 16];
pub fn loop_hold_idx(v: f32) -> usize {
    qidx(v, 5)
}
/// GRAB LOCK (0.5.2): bars one grabbed hit is kept (0 = a new hit every step)
pub const GRAB_LOCK: [u8; 3] = [0, 1, 2];
pub fn grab_lock_idx(v: f32) -> usize {
    qidx(v, 3)
}
pub fn grab_pat0() -> [u8; 16] {
    [1, 0, 0, 2, 0, 0, 1, 0, 0, 0, 3, 0, 1, 0, 4, 0]
}

/// What the small display under a parameter draws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Radius,
    Echo,
    Wave,
    Scratch,
    Curve,
    Peak,
    Comb,
    Orbit,
    Tilt,
    Spectrum,
    Freeze,
    Stair,
    Blocks,
    Jitter,
    Dir,
    Dice,
    Repeat,
    Fold,
    Sample,
    Mix,
    Notch,
    Pan,
    Fade,
    Gate,
}

pub struct TypeInfo {
    pub name: &'static str,
    pub kind: &'static str,
    pub col: [u8; 3],
    pub icon: &'static str,
    pub modes: &'static [&'static str],
    pub params: [&'static str; 6],
    pub kinds: [Kind; 6],
    pub help: &'static str,
    pub phelp: [&'static str; 6],
}

use Kind as K;
static INFO: [TypeInfo; 8] = [
    TypeInfo {
        name: "DISC",
        kind: "delay",
        col: [0x55, 0x55, 0x55],
        icon: "M2 8a10 5 0 1 0 20 0a10 5 0 1 0 -20 0 M10 8h4",
        modes: &["CD-R", "DVD", "MINIDISC", "SCRATCHED", "BURNT"],
        params: ["TIME", "FEEDBACK", "WOBBLE", "WEAR", "SPREAD", "TONE"],
        kinds: [K::Radius, K::Echo, K::Wave, K::Scratch, K::Pan, K::Curve],
        help: "DISC: the delay, a spinning disc with three lasers. everything stacked above it is inside its echo loop. ADVANCED opens the lasers.",
        phelp: [
            "TIME: radius on the disc = delay time (synced; click the name for free ms). moving it makes the laser seek, echoes glide",
            "FEEDBACK: how many revolutions an echo survives",
            "WOBBLE: wow and flutter of the spindle",
            "WEAR: scratches, the laser loses repeats",
            "SPREAD: ping-pong between left and right",
            "TONE: how dark each repeat gets",
        ],
    },
    TypeInfo {
        name: "PIT",
        kind: "multimode filter",
        col: [0x00, 0xaa, 0xaa],
        icon: "M1 5 H10 Q14 5 16 13 H23",
        modes: &["LP", "BP", "COMB", "HOLLOW", "HP", "LADDER", "VOWEL", "MORPH"],
        params: ["FREQ", "RES", "DEPTH", "DRIFT", "DRIVE", "MIX"],
        kinds: [K::Curve, K::Peak, K::Comb, K::Orbit, K::Fold, K::Mix],
        help: "PIT: filter from pit phase cancellation (pits are 1/4 wavelength deep). lp, bp, comb, hollow phase notch.",
        phelp: [
            "FREQ: cutoff (comb: the pitch of the comb)",
            "RES: resonance (comb: feedback)",
            "DEPTH: how far the loudness opens the filter",
            "DRIFT: the filter wanders on its own",
            "DRIVE: saturation before the filter",
            "MIX: dry / filtered",
        ],
    },
    TypeInfo {
        name: "SMEAR",
        kind: "spectral delay",
        col: [0xaa, 0x00, 0xaa],
        icon: "M3 13 L7 3 M9 13 L13 3 M15 13 L19 3",
        modes: &["BINS", "BLUR", "SHIFT"],
        params: ["TILT", "SPREAD", "FREEZE", "FEEDBACK", "BINS", "SHIFT"],
        kinds: [K::Tilt, K::Spectrum, K::Freeze, K::Echo, K::Blocks, K::Stair],
        help: "SMEAR: spectral delay. every frequency band arrives at its own time; TILT decides if lows or highs come late.",
        phelp: [
            "TILT: left = lows arrive late, right = highs arrive late",
            "SPREAD: random extra delay per band",
            "FREEZE: bands that hang forever",
            "FEEDBACK: bands repeat",
            "BINS: how coarse the bands are",
            "SHIFT: bands slide up or down (in SHIFT mode every repeat slides further)",
        ],
    },
    TypeInfo {
        name: "LOOP",
        kind: "pitch loop",
        col: [0x00, 0xaa, 0x00],
        icon: "M7 12 A6 5 0 1 1 17 12 M17 12 L14 10 M17 12 L19 9",
        modes: &["UP", "DOWN", "OTP", "STEP"],
        params: ["PITCH", "LENGTH", "JITTER", "DIR", "FADE", "GRAIN"],
        kinds: [K::Stair, K::Blocks, K::Jitter, K::Dir, K::Fade, K::Dice],
        help: "LOOP: grabs a slice and re-reads it pitched. OTP reads backwards like layer 1 of a dual layer DVD.",
        phelp: [
            "PITCH: semitones the slice is read at (STEP: a new interval every slice)",
            "LENGTH: slice length, on the grid",
            "JITTER: slices start somewhere else",
            "DIR: chance a slice plays backwards",
            "FADE: each slice dies away",
            "GRAIN: chops the slice into pieces",
        ],
    },
    TypeInfo {
        name: "SCRAMBLE",
        kind: "glitch repeats",
        col: [0xaa, 0x55, 0x00],
        icon: "M2 3h6v4h-6z M9 9h6v4h-6z M16 3h6v4h-6z",
        modes: &["STUTTER", "SWAP", "XOR", "HOLD"],
        params: ["SLICE", "CHANCE", "REPEATS", "SPREAD", "PITCH", "GATE"],
        kinds: [K::Blocks, K::Dice, K::Repeat, K::Tilt, K::Stair, K::Gate],
        help: "SCRAMBLE: the bits get reordered. slices repeat, swap places, xor into each other or hold.",
        phelp: [
            "SLICE: slice size on the grid",
            "CHANCE: how often a slice gets scrambled",
            "REPEATS: how many times it stutters",
            "SPREAD: how far back a swapped slice comes from",
            "PITCH: speed of scrambled slices",
            "GATE: chance a slice drops out",
        ],
    },
    TypeInfo {
        name: "BURN",
        kind: "drive / crush",
        col: [0xff, 0x55, 0x55],
        icon: "M1 12 L5 3 L8 10 L11 3 L14 12 L17 4 L20 12 L23 6",
        modes: &["FOLD", "1-BIT", "SP", "CLIP"],
        params: ["DRIVE", "BITS", "RATE", "NOISE", "TONE", "MIX"],
        kinds: [K::Fold, K::Stair, K::Sample, K::Scratch, K::Curve, K::Mix],
        help: "BURN: overburned data. wavefold, 1-bit, sp-style grit, hard clip.",
        phelp: [
            "DRIVE: how hard the laser burns",
            "BITS: bit depth (left = fewer bits)",
            "RATE: sample rate (left = lower)",
            "NOISE: burn noise that follows the signal",
            "TONE: darkens the burn",
            "MIX: dry / burnt",
        ],
    },
    TypeInfo {
        name: "PHASE",
        kind: "phaser / flanger",
        col: [0x55, 0x55, 0xff],
        icon: "M1 4 Q4 14 7 4 Q10 14 13 4 Q16 14 19 4 Q22 14 23 6",
        modes: &["PHASER", "FLANGE", "BARBER", "WOBBLE"],
        params: ["RATE", "DEPTH", "STAGES", "FEEDBACK", "SPREAD", "CENTER"],
        kinds: [K::Orbit, K::Notch, K::Comb, K::Echo, K::Pan, K::Peak],
        help: "PHASE: phaser and flanger that never stand still. the red stroke on the disc is the line the laser reads.",
        phelp: [
            "RATE: speed of the sweep",
            "DEPTH: how far it sweeps",
            "STAGES: number of notches (flange: voices)",
            "FEEDBACK: sharper, ringing notches",
            "SPREAD: left and right sweep apart",
            "CENTER: where the sweep sits",
        ],
    },
    TypeInfo {
        name: "GRAB",
        kind: "hit ratchet",
        col: [0xcc, 0xaa, 0x00],
        icon: "M2 13 V3 M6 13 V6 M9 13 V6 M12 13 V6 M17 13 V3 M21 13 V9",
        modes: &["HIT", "BEAT", "LOUD"],
        params: ["SIZE", "RATE", "RANDOM", "PITCH", "DECAY", "MIX"],
        kinds: [K::Gate, K::Repeat, K::Dice, K::Stair, K::Fade, K::Mix],
        help: "GRAB: catches the last hit and plays it back in a 16 step pattern, with ratchets. ADVANCED paints the pattern.",
        phelp: [
            "SIZE: how much of each repeat sounds (left = clicks, right = gapless)",
            "RATE: the step grid: 1/8, 1/16, 1/16T, 1/32",
            "RANDOM: left = your pattern, right = the dice decide every step",
            "PITCH: every ratchet repeat goes up or down (middle = no pitch)",
            "DECAY: every ratchet repeat gets quieter",
            "MIX: how much the grabbed hits replace the signal",
        ],
    },
];

pub fn mode_icon(m: &str) -> &'static str {
    match m {
        "CLEAN" => "M2 13 H22 M5 3 V13 M10 6 V13 M15 9 V13 M20 11 V13",
        "DIGI" => "M2 12 V4 H8 V12 H14 V4 H20 V12",
        "DIRTY" => "M2 8 L5 4 L7 12 L10 5 L12 11 L15 3 L18 12 L22 7",
        "SEEK" => "M2 12 Q12 12 14 4 L22 4",
        "LP" => "M1 5 H12 Q16 5 18 13 H23",
        "BP" => "M1 13 Q8 13 12 3 Q16 13 23 13",
        "COMB" => "M1 4 L4 13 L7 4 L10 13 L13 4 L16 13 L19 4 L22 13",
        "HOLLOW" => "M1 4 H8 Q12 16 16 4 H23",
        "BINS" => "M3 13 V9 M7 13 V5 M11 13 V7 M15 13 V3 M19 13 V8",
        "BLUR" => "M2 12 Q12 0 22 12",
        "SHIFT" => "M2 13 L8 3 M9 13 L15 3 M16 13 L22 3",
        "UP" => "M2 13 H8 V9 H14 V5 H20 V2",
        "DOWN" => "M2 3 H8 V7 H14 V11 H20 V14",
        "OTP" => "M21 8 H4 M4 8 L8 4 M4 8 L8 12",
        "STEP" => "M2 12 H6 V4 H10 V10 H14 V6 H18 V12 H22",
        "STUTTER" => "M2 4h4v8h-4z M8 4h4v8h-4z M14 4h4v8h-4z M20 4h2v8h-2z",
        "SWAP" => "M3 5 H20 L17 2 M21 11 H4 L7 14",
        "XOR" => "M4 3 L20 13 M20 3 L4 13",
        "HOLD" => "M2 8 H22 M2 3 V13 M22 3 V13",
        "FOLD" => "M1 8 Q4 0 7 8 Q10 16 13 8 Q16 0 19 8 Q22 16 23 8",
        "1-BIT" => "M1 12 V4 H5 V12 H7 V4 H13 V12 H15 V4 H17 V12",
        "SP" => "M1 12 H4 V9 H8 V5 H12 V9 H16 V12 H23",
        "CLIP" => "M1 13 L6 3 H18 L23 13",
        "PHASER" => "M1 4 Q4 14 7 4 Q10 14 13 4 Q16 14 19 4",
        "FLANGE" => "M1 4 L5 12 L8 4 L10 12 L12 4 L13 12 L14 4 L15 12",
        "BARBER" => "M2 14 L8 2 M8 14 L14 2 M14 14 L20 2",
        "HIT" => "M2 13 L5 3 L7 13 M10 13 V9 M14 13 V9 M18 13 V9 M22 13 V9",
        "BEAT" => "M2 13 V4 M8 13 V4 M14 13 V4 M20 13 V4 M2 13 H22",
        "LOUD" => "M2 13 V10 M6 13 V7 M10 13 V2 M14 13 V8 M18 13 V11 M22 13 V9 M8 2 H12",
        _ => "M2 8 Q7 2 12 8 Q17 14 22 8",
    }
}

impl LType {
    pub fn info(self) -> &'static TypeInfo {
        &INFO[self as usize]
    }
    pub fn nmodes(self) -> usize {
        self.info().modes.len()
    }
    pub fn from_name(s: &str) -> LType {
        TYPES.iter().copied().find(|t| t.info().name == s).unwrap_or(LType::Disc)
    }
}

/// 0 FOLLOW bends a value by loudness; the others work on the audio itself
pub const OPS: [&str; 10] = ["FOLLOW", "RING", "DUCK", "BITS", "BEND", "VOCODE", "CATCH", "MULT", "AND", "XOR"];
/// the ops you can pick; 7..9 are the value ops of 0.1.3, kept so old projects sound the same
pub const NOPS: u8 = 7;
pub const NOPS_ALL: u8 = 10;
/// a link that moves a value (FOLLOW and the old 0.1.3 ops) instead of the audio
pub fn is_val(op: u8) -> bool {
    op == 0 || op >= NOPS
}
/// how the three stacks are wired
pub const ROUTES: [&str; 5] = ["PARALLEL", "SERIAL", "RING", "BANDS", "SWITCH"];
/// morph path cells: 4 bars of 1/32
pub const MPN: usize = 128;
pub const MSHAPES: [&str; 4] = ["CIRCLE", "EIGHT", "ZIGZAG", "WALK"];
pub const SRCS: [&str; 5] = ["LFO1", "LFO2", "STEP", "FOLLOW", "DICE"];
pub const SHAPES: [&str; 5] = ["SINE", "TRI", "SAW", "SQUARE", "RAMP"];
/// delay times in beats for the synced TIME
pub const DIVS: [&str; 11] = ["1/32", "1/16T", "1/16", "1/8T", "1/16D", "1/8", "1/4T", "1/8D", "1/4", "1/2", "1 BAR"];
pub const DIVB: [f64; 11] = [0.125, 1.0 / 6.0, 0.25, 1.0 / 3.0, 0.375, 0.5, 2.0 / 3.0, 0.75, 1.0, 2.0, 4.0];
pub const LFO_DIVS: [&str; 8] = ["4 BAR", "2 BAR", "1 BAR", "1/2", "1/4", "1/8", "1/16", "1/32"];
pub const LFO_DIVB: [f64; 8] = [16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25, 0.125];
pub const STEP_DIVS: [&str; 4] = ["1/4", "1/8", "1/16", "1/32"];
pub const STEP_DIVB: [f64; 4] = [1.0, 0.5, 0.25, 0.125];
pub const DICE_DIVS: [&str; 6] = ["1 BAR", "1/2", "1/4", "1/8", "1/16", "1/32"];
pub const DICE_DIVB: [f64; 6] = [4.0, 2.0, 1.0, 0.5, 0.25, 0.125];
pub const FORMS: [&str; 8] = ["AB", "AAAB", "AABB", "ABBA", "ABAB", "AAAAAAAB", "AAABAABB", "ABBB"];
pub const FILLS: [u8; 5] = [0, 1, 2, 4, 8];

pub fn lfo_idx(r: f32) -> usize {
    (r.clamp(0.0, 1.0) * 7.0).round() as usize
}
pub fn step_idx(r: f32) -> usize {
    (r.clamp(0.0, 1.0) * 3.0).round() as usize
}
pub fn dice_idx(r: f32) -> usize {
    (r.clamp(0.0, 1.0) * 5.0).round() as usize
}
pub fn div_idx(e: f32) -> usize {
    (e.clamp(0.0, 1.0) * 10.0).round() as usize
}
/// free delay time in ms (TIME 0..1)
pub fn free_ms(e: f32) -> f32 {
    5.0 * 400f32.powf(e.clamp(0.0, 1.0))
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub struct Route {
    /// 0 = none, 1..=5 = LFO1 LFO2 STEP FOLLOW DICE
    pub src: u8,
    pub d: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Layer {
    pub id: u32,
    pub ty: LType,
    pub stack: u8,
    /// mode for A and for B
    pub mode: [u8; 2],
    /// the six values for A and for B
    pub p: [[f32; 6]; 2],
    pub mods: [Route; 6],
    pub seed: u32,
    /// DISC: TIME on the grid (true) or free ms
    #[serde(default = "yes")]
    pub sync: bool,
    /// the four morph corners (3 = CRAZY)
    #[serde(default)]
    pub mc: [[f32; 6]; 4],
    /// DISC (0.2): the spiral with its lasers. `on` false = the old delay (sessions from 0.1)
    #[serde(default = "DiscP::old")]
    pub dk: DiscP,
    /// GRAB (0.4): the 16 steps (0 rest, 1 hit, 2..4 ratchet)
    #[serde(default = "grab_pat0")]
    pub gp: [u8; 16],
    /// ADVANCED extras (0.5), what they mean depends on the type (see XTRA).
    /// 0 everywhere = the layer sounds exactly as before 0.5
    #[serde(default)]
    pub xa: [f32; 4],
    /// ADVANCED patterns (0.5): SCRAMBLE steps, LOOP notes, BURN curve, SMEAR delays (+ 16..31 freeze)
    #[serde(default = "xp0")]
    pub xp: [i8; 32],
    /// LAYER MIX (0.5.1): how much of this layer you hear, 0 = dry, 1 = full (as before)
    #[serde(default = "one")]
    pub mix: f32,
}

pub fn one() -> f32 {
    1.0
}

pub fn xp0() -> [i8; 32] {
    [0; 32]
}

/// the extras of each type on its ADVANCED page: (name, help). Empty = none
pub fn xtra(l: &Layer) -> &'static [(&'static str, &'static str)] {
    match l.ty {
        LType::Scramble => &[
            ("PATTERN", "PATTERN: left = the dice decide every slice (as before), right = your 16 step pattern plays"),
            ("REVERSE", "REVERSE: chance a scrambled slice plays backwards"),
        ],
        LType::Loop => &[
            ("NOTES", "NOTES: left = the mode picks the pitch (as before), right = your 8 notes play, one per slice"),
            ("REACH", "REACH: how far back the slice is grabbed (up to two beats more)"),
            ("HOLD", "HOLD: one grab replays for 2, 4, 8 or 16 slices (OFF = a new grab every slice)"),
        ],
        LType::Grab => &[("LOCK", "LOCK: keep one grabbed hit for a bar or two (OFF = every step takes the latest hit)")],
        LType::Burn => &[
            ("OWN CURVE", "OWN CURVE: left = the mode's curve, right = the curve you drew"),
            ("PRE CUT", "PRE CUT: cuts the lows before the burn, so it stays tight"),
        ],
        LType::Phase => &[
            ("SHAPE", "SHAPE: how the sweep moves: SINE (as before), TRIANGLE, DICE (random glides), STEPS"),
            ("SYNC", "SYNC: FREE uses RATE, or the sweep locks to the bar"),
        ],
        LType::Smear => &[
            ("DRAWN", "DRAWN: left = TILT and SPREAD set each band's delay (as before), right = the delays you drew"),
        ],
        LType::Disc if !l.dk.on => &[
            ("GLIDE", "GLIDE: how slowly a new TIME is reached. left = the mode decides (as before), right = up to two seconds of tape slide"),
            ("DIGI GRIT", "DIGI GRIT: DIGI only: fewer bits and a lower rate on every repeat"),
            ("PING", "PING: every repeat jumps to the other side"),
        ],
        _ => &[],
    }
}
pub const PHASE_SHAPES: [&str; 4] = ["SINE", "TRIANGLE", "DICE", "STEPS"];
pub const PHASE_SYNC: [&str; 7] = ["FREE", "4 BAR", "2 BAR", "1 BAR", "1/2", "1/4", "1/8"];
pub const PHASE_SYNCB: [f64; 7] = [0.0, 16.0, 8.0, 4.0, 2.0, 1.0, 0.5];
pub fn qidx(v: f32, n: usize) -> usize {
    (v.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize
}
/// SCRAMBLE: the slice lengths in beats
pub const SCR_SLICES: [f64; 6] = [1.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125];
pub const SCR_SLICE_N: [&str; 6] = ["1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32"];
/// SCRAMBLE: what slice `sl` does: (scrambled, the way 0..3 = STUTTER SWAP XOR HOLD, gate, from your pattern).
/// The same for the sound, the page and the disc
pub fn scr_step(sl: i64, e: &[f32; 6], mode: u8, xa: &[f32; 4], xp: &[i8; 32], id: u32) -> (bool, u8, bool, bool) {
    let sd = id as i64 * 17 + 3;
    let gate = hash(sl, 9, sd) < e[5] * 0.5;
    if xa[0] > 0.0 && hash(sl, 31, sd) < xa[0] {
        let v = xp[sl.rem_euclid(16) as usize].clamp(0, 4) as u8;
        return (v > 0, v.max(1) - 1, gate, true);
    }
    (hash(sl, 1, sd) < e[1] + 0.1, mode, gate, false)
}
/// LOOP: the semitones of slice `seg` (and if it came from your notes)
pub fn loop_semis(seg: i64, e: &[f32; 6], mode: u8, xa: &[f32; 4], xp: &[i8; 32], id: u32) -> (f32, bool) {
    let sd = id as i64 * 31 + 7;
    if xa[0] > 0.0 && hash(seg, 32, sd) < xa[0] {
        return (xp[seg.rem_euclid(8) as usize].clamp(-24, 24) as f32, true);
    }
    let h3 = hash(seg, 5, sd);
    let semis = match mode {
        0 => (e[0] * 24.0).round(),
        1 => -(e[0] * 24.0).round(),
        2 => ((e[0] - 0.5) * 24.0).round(),
        _ => {
            let cc = [0.0, 1.0, 0.5, -0.5, 0.25, -1.0, 0.75, -0.25][((h3 * 8.0) as usize).min(7)];
            (e[0] * 24.0 * cc).round()
        }
    };
    (semis, false)
}
/// BURN: the own curve at |x| (0..1), from 8 points (0..127) through the origin
pub fn burn_curve(xp: &[i8; 32], x: f32) -> f32 {
    let a = x.abs().min(1.0) * 8.0;
    let i = (a.floor() as usize).min(7);
    let y0 = if i == 0 { 0.0 } else { xp[i - 1].max(0) as f32 / 127.0 };
    let y1 = xp[i].max(0) as f32 / 127.0;
    let y = y0 + (y1 - y0) * (a - i as f32);
    y.copysign(x)
}
/// SMEAR: which of the 16 drawn bands an FFT bin belongs to (log spaced)
pub fn smear_band(k: usize, nb: usize) -> usize {
    let q = ((k.max(1) as f32).ln() / (nb as f32).ln()).clamp(0.0, 0.9999);
    (q * 16.0) as usize
}

fn yes() -> bool {
    true
}

impl Default for Layer {
    fn default() -> Self {
        Layer { id: 0, ty: LType::Disc, stack: 0, mode: [0; 2], p: [[0.5; 6]; 2], mods: [Route::default(); 6], seed: 1, sync: true, mc: [[0.5; 6]; 4], dk: DiscP::old(), gp: grab_pat0(), xa: [0.0; 4], xp: xp0(), mix: 1.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub struct Link {
    pub src: u32,
    pub op: u8,
    pub dst: u32,
    pub pi: u8,
    pub amt: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Lfo {
    pub shape: u8,
    pub rate: f32,
    /// start point in the cycle, 0..1
    #[serde(default)]
    pub phase: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Mods {
    pub lfo: [Lfo; 2],
    pub step_rate: f32,
    pub steps: [f32; 16],
    pub follow: f32,
    pub dice_rate: f32,
    pub dice_seed: u32,
    /// STEP plays the first n steps
    #[serde(default = "sixteen")]
    pub step_len: u8,
    /// FOLLOW: how slowly it falls back, 0..1
    #[serde(default = "half")]
    pub follow_rel: f32,
    /// DICE: glide from one value to the next, 0..1
    #[serde(default)]
    pub dice_glide: f32,
}

fn sixteen() -> u8 {
    16
}
fn half() -> f32 {
    0.5
}

impl Default for Mods {
    fn default() -> Self {
        let mut m = Mods { lfo: [Lfo { shape: 0, rate: 0.3, phase: 0.0 }, Lfo { shape: 2, rate: 0.65, phase: 0.0 }], step_rate: 0.5, steps: [0.0; 16], follow: 0.5, dice_rate: 0.4, dice_seed: 5, step_len: 16, follow_rel: 0.5, dice_glide: 0.0 };
        m.reseed(1);
        m
    }
}

impl Mods {
    pub fn reseed(&mut self, seed: u32) {
        let mut r = Rng::new(seed.wrapping_mul(7).wrapping_add(3));
        for s in self.steps.iter_mut() {
            *s = r.f() * 2.0 - 1.0;
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct State {
    pub layers: Vec<Layer>,
    pub links: Vec<Link>,
    /// play the A/B bar pattern
    pub pat_on: bool,
    /// 0 = off, 1 = A, 2 = B
    pub pat: [u8; 8],
    pub fill_every: u8,
    pub preset: usize,
    pub seed: u32,
    pub nid: u32,
    pub ms: Mods,
    pub view: u8,
    pub sel: u32,
    /// 0 PARALLEL, 1 SERIAL, 2 RING, 3 BANDS, 4 SWITCH
    #[serde(default)]
    pub route: u8,
    /// a project from 0.1.3 or older: DEPTH past 70 does not crack the discs (they did not then)
    #[serde(default)]
    pub nocrack: bool,
    /// THE FILTER (0.3), off in old projects
    #[serde(default)]
    pub filt: FiltP,
    #[serde(default = "Morph::from013")]
    pub morph: Morph,
    #[serde(default = "DiscP::old")]
    pub disc: DiscP,
    /// the disc preset shown in the disc window
    #[serde(default)]
    pub dpre: u8,
    /// which page is open: 0 the disc, 1 the layers
    #[serde(default)]
    pub page: u8,
    /// bumped by the editor on every change; the audio thread copies on change
    #[serde(skip)]
    pub ver: u64,
    /// FILL button presses
    #[serde(skip)]
    pub fill_tick: u32,
    /// just read from a saved project or preset: the host parameter values
    /// that came with it are not moves (the plugin clears this)
    #[serde(skip, default = "yes")]
    pub loaded: bool,
}

impl Default for State {
    fn default() -> Self {
        let mut s = State {
            layers: Vec::new(),
            links: Vec::new(),
            pat_on: false,
            pat: [1, 1, 1, 2, 0, 0, 0, 0],
            fill_every: 4,
            preset: 0,
            seed: 1,
            nid: 1,
            ms: Mods::default(),
            view: 1,
            sel: 0,
            route: 0,
            nocrack: false,
            filt: FiltP::default(),
            morph: Morph::default(),
            disc: DiscP::old(),
            dpre: 0,
            page: 0,
            ver: 1,
            fill_tick: 0,
            loaded: false,
        };
        s.build_preset(DEFAULT_PRESET);
        s
    }
}

/// The morph loop: a path over 2 or 4 bars the pad follows by itself.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Morph {
    /// 0 = the pad stays where you put it, 2 or 4 = loop over that many bars
    pub bars: u8,
    /// one point per 1/32 (absolute position in a 4 bar cycle)
    pub path: Vec<[f32; 2]>,
    /// the shape that made the path (255 = recorded by hand)
    pub shape: u8,
    /// corners were rolled for this state
    pub rolled: bool,
}

impl Default for Morph {
    fn default() -> Self {
        Morph { bars: 0, path: vec![[0.5, 0.5]; MPN], shape: 255, rolled: false }
    }
}

impl Morph {
    /// a state without a morph was saved by 0.1.3 or older (sanitize upgrades it)
    pub fn from013() -> Self {
        Morph { shape: 254, ..Morph::default() }
    }

    /// a drawn shape over `bars` bars
    pub fn shape(&mut self, k: u8, bars: u8, seed: u32) {
        let n = bars as usize * 32;
        let mut r = Rng::new(seed.wrapping_mul(31).wrapping_add(k as u32));
        let (mut wx, mut wy) = (0.5f32, 0.5f32);
        let mut walk = vec![[0.5f32; 2]; n];
        for p in walk.iter_mut() {
            wx = (wx + (r.f() - 0.5) * 0.12).clamp(0.05, 0.95);
            wy = (wy + (r.f() - 0.5) * 0.12).clamp(0.05, 0.95);
            *p = [wx, wy];
        }
        let tau = std::f32::consts::TAU;
        self.path.resize(MPN, [0.5, 0.5]);
        for i in 0..MPN {
            let ph = (i % n) as f32 / n as f32;
            self.path[i] = match k {
                0 => [0.5 + 0.42 * (ph * tau).cos(), 0.5 + 0.42 * (ph * tau).sin()],
                1 => [0.5 + 0.42 * (ph * tau).sin(), 0.5 + 0.4 * (2.0 * ph * tau).sin()],
                2 => {
                    let z = (ph * 8.0).fract();
                    [if z < 0.5 { 0.08 + z * 1.68 } else { 0.92 - (z - 0.5) * 1.68 }, 0.08 + 0.84 * ph]
                }
                _ => {
                    // the walk closes on itself over the last quarter
                    let j = i % n;
                    let p = walk[j];
                    let e = ((ph - 0.75) / 0.25).clamp(0.0, 1.0);
                    [p[0] + (walk[0][0] - p[0]) * e, p[1] + (walk[0][1] - p[1]) * e]
                }
            };
        }
        self.bars = bars;
        self.shape = k;
    }
}

// ------------------------------------------------------------------ random

pub fn hash(a: i64, b: i64, c: i64) -> f32 {
    let mut h = (a as i32).wrapping_mul(374761393).wrapping_add((b as i32).wrapping_mul(668265263)).wrapping_add((c as i32).wrapping_mul(1442695041));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f32 / 4294967296.0
}

/// mulberry32
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    pub fn n(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

fn cl(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

// ------------------------------------------------------------------ presets

pub struct PreL {
    pub stack: u8,
    pub ty: &'static str,
    pub mode: u8,
    pub p: &'static [f32],
    /// GRAB: its 16 steps (empty = the default pattern)
    pub g: &'static [u8],
    /// ADVANCED extras (0.5.1 presets; empty = 0)
    pub x: &'static [f32],
    /// LAYER MIX
    pub mix: f32,
}
pub struct Preset {
    pub cat: usize,
    pub name: &'static str,
    pub l: &'static [PreL],
    /// src, op, dst, param, amount
    pub k: &'static [(usize, u8, usize, u8, f32)],
}
pub struct Cat {
    pub name: &'static str,
    pub sub: &'static str,
}
pub const CATS: [Cat; 6] = [
    Cat { name: "DELAY", sub: "clean to dirty echoes" },
    Cat { name: "MOTION", sub: "chorus, flange, phase" },
    Cat { name: "SPACE", sub: "filters and smears" },
    Cat { name: "GLITCH", sub: "repeats and reorders" },
    Cat { name: "DESTROY", sub: "unrecognisable" },
    Cat { name: "GRAB", sub: "hits as ratchet patterns" },
];

macro_rules! l {
    ($s:expr, $t:expr, $m:expr, [$($p:expr),*]) => {
        PreL { stack: $s, ty: $t, mode: $m, p: &[$($p),*], g: &[], x: &[], mix: 1.0 }
    };
    ($s:expr, $t:expr, $m:expr, [$($p:expr),*], [$($g:expr),*]) => {
        PreL { stack: $s, ty: $t, mode: $m, p: &[$($p),*], g: &[$($g),*], x: &[], mix: 1.0 }
    };
    // 0.5.1: extras and LAYER MIX
    ($s:expr, $t:expr, $m:expr, [$($p:expr),*], x [$($x:expr),*], mix $mx:expr) => {
        PreL { stack: $s, ty: $t, mode: $m, p: &[$($p),*], g: &[], x: &[$($x),*], mix: $mx }
    };
    ($s:expr, $t:expr, $m:expr, [$($p:expr),*], mix $mx:expr) => {
        PreL { stack: $s, ty: $t, mode: $m, p: &[$($p),*], g: &[], x: &[], mix: $mx }
    };
    ($s:expr, $t:expr, $m:expr, [$($p:expr),*], [$($g:expr),*], mix $mx:expr) => {
        PreL { stack: $s, ty: $t, mode: $m, p: &[$($p),*], g: &[$($g),*], x: &[], mix: $mx }
    };
}
pub const NPRESETS: usize = 79;
// ops: 0 FOLLOW, 1 RING, 2 DUCK, 3 BITS, 4 BEND, 5 VOCODE, 6 CATCH
pub static PRESETS: [Preset; NPRESETS] = [
    Preset { cat: 0, name: "DISC ECHO", l: &[l!(0, "DISC", 0, [0.5, 0.55, 0.1, 0.05])], k: &[] },
    Preset { cat: 0, name: "DIRTY DOTTED", l: &[l!(0, "DISC", 2, [0.7, 0.6, 0.25, 0.5]), l!(0, "PIT", 0, [0.45, 0.3, 0.2, 0.3])], k: &[(1, 0, 0, 2, 0.3)] },
    Preset { cat: 0, name: "SEEK GLIDE", l: &[l!(0, "DISC", 3, [0.45, 0.65, 0.4, 0.1]), l!(0, "PHASE", 3, [0.2, 0.3, 0.3, 0.2])], k: &[(1, 0, 0, 0, 0.5)] },
    Preset { cat: 0, name: "PING STACK", l: &[l!(0, "DISC", 0, [0.35, 0.5, 0.1, 0.1, 0.9]), l!(1, "DISC", 1, [0.8, 0.45, 0.1, 0.2, 0.2])], k: &[(0, 1, 1, 1, 0.3)] },
    Preset { cat: 1, name: "DISC CHORUS", l: &[l!(0, "DISC", 0, [0.02, 0.1, 0.6, 0.1]), l!(1, "PHASE", 1, [0.3, 0.4, 0.2, 0.2])], k: &[(1, 0, 0, 2, 0.5)] },
    Preset { cat: 1, name: "FLANGE SPIN", l: &[l!(0, "PHASE", 1, [0.25, 0.7, 0.4, 0.6])], k: &[] },
    Preset { cat: 1, name: "BARBER POLE", l: &[l!(0, "PHASE", 2, [0.4, 0.6, 0.6, 0.5]), l!(0, "DISC", 0, [0.3, 0.3, 0.1, 0.05])], k: &[(1, 1, 0, 0, 0.3)] },
    Preset { cat: 2, name: "PIT CHOIR", l: &[l!(0, "DISC", 0, [0.55, 0.62, 0.2, 0.15]), l!(0, "PIT", 2, [0.4, 0.6, 0.5, 0.3]), l!(1, "SMEAR", 0, [0.5, 0.45, 0.1, 0.5])], k: &[(2, 0, 1, 0, 0.6)] },
    Preset { cat: 2, name: "SPECTRAL HALL", l: &[l!(0, "SMEAR", 1, [0.7, 0.6, 0.3, 0.7]), l!(0, "PIT", 0, [0.6, 0.2, 0.2, 0.2]), l!(1, "DISC", 0, [0.85, 0.7, 0.2, 0.1])], k: &[(2, 1, 0, 1, 0.4)] },
    Preset { cat: 2, name: "HOLLOW ROOM", l: &[l!(0, "DISC", 1, [0.45, 0.6, 0.2, 0.2]), l!(0, "PIT", 3, [0.5, 0.5, 0.7, 0.4])], k: &[(0, 0, 1, 0, 0.4)] },
    Preset {
        cat: 3,
        name: "GLASS ECHO",
        l: &[
            l!(0, "DISC", 0, [0.55, 0.62, 0.2, 0.15]),
            l!(0, "PIT", 2, [0.4, 0.6, 0.5, 0.3]),
            l!(0, "SCRAMBLE", 0, [0.35, 0.3, 0.5, 0.2]),
            l!(1, "LOOP", 2, [0.6, 0.5, 0.25, 0.2]),
            l!(1, "SMEAR", 0, [0.5, 0.45, 0.1, 0.5]),
            l!(2, "PHASE", 2, [0.3, 0.6, 0.5, 0.4]),
        ],
        k: &[(3, 0, 1, 0, 0.6), (4, 5, 0, 1, 0.6), (2, 4, 5, 0, 0.6), (5, 0, 4, 0, 0.6)],
    },
    Preset { cat: 3, name: "STUTTER READ", l: &[l!(0, "DISC", 0, [0.5, 0.4, 0.1, 0.1]), l!(0, "SCRAMBLE", 0, [0.4, 0.4, 0.5, 0.2])], k: &[(1, 6, 0, 0, 0.6)] },
    Preset { cat: 3, name: "OTP MIRROR", l: &[l!(0, "LOOP", 2, [0.5, 0.4, 0.2, 0.6]), l!(1, "DISC", 0, [0.5, 0.5, 0.1, 0.1]), l!(1, "SCRAMBLE", 1, [0.3, 0.3, 0.4, 0.3])], k: &[(2, 2, 0, 0, 0.6)] },
    Preset {
        cat: 4,
        name: "BURNT CALL",
        l: &[l!(0, "DISC", 2, [0.5, 0.7, 0.3, 0.8]), l!(0, "BURN", 0, [0.7, 0.4, 0.5, 0.8]), l!(1, "SCRAMBLE", 2, [0.6, 0.6, 0.7, 0.5]), l!(1, "LOOP", 3, [0.7, 0.3, 0.6, 0.4])],
        k: &[(2, 3, 1, 0, 0.7), (3, 1, 0, 1, 0.5)],
    },
    Preset {
        cat: 4,
        name: "FULL WRECK",
        l: &[
            l!(0, "DISC", 2, [0.6, 0.8, 0.5, 0.9]),
            l!(0, "BURN", 3, [0.8, 0.6, 0.4, 0.9]),
            l!(0, "SCRAMBLE", 2, [0.7, 0.7, 0.8, 0.7]),
            l!(1, "LOOP", 1, [0.8, 0.4, 0.7, 0.5]),
            l!(1, "SMEAR", 2, [0.2, 0.9, 0.4, 0.8]),
            l!(2, "PHASE", 2, [0.8, 0.9, 0.9, 0.8]),
            l!(2, "PIT", 2, [0.3, 0.9, 0.8, 0.7]),
        ],
        k: &[(2, 3, 0, 0, 0.8), (4, 1, 1, 0, 0.7), (5, 2, 3, 0, 0.7), (6, 0, 4, 1, 0.6), (0, 3, 6, 0, 0.6)],
    },
    Preset { cat: 0, name: "WARM COLOR", l: &[l!(0, "PIT", 0, [0.8, 0.1, 0.15, 0.1, 0.2, 0.35])], k: &[] },
    Preset { cat: 4, name: "1-BIT RAIN", l: &[l!(0, "BURN", 1, [0.5, 0.8, 0.6, 0.9]), l!(0, "SMEAR", 2, [0.3, 0.7, 0.2, 0.6]), l!(1, "SCRAMBLE", 3, [0.7, 0.7, 0.8, 0.6])], k: &[(2, 2, 0, 0, 0.8), (0, 0, 1, 0, 0.5)] },
    // 0.4: GRAB. params SIZE RATE RANDOM PITCH DECAY MIX; steps 0 rest, 1 hit, 2..4 ratchet
    Preset { cat: 5, name: "RATCHET HITS", l: &[l!(0, "GRAB", 0, [0.55, 0.33, 0.0, 0.5, 0.3, 0.8])], k: &[] },
    Preset { cat: 5, name: "GRAB ECHO", l: &[l!(0, "GRAB", 0, [0.7, 0.33, 0.15, 0.5, 0.4, 0.7], [1, 0, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0]), l!(0, "DISC", 0, [0.5, 0.5, 0.1, 0.05, 0.4, 0.6])], k: &[] },
    Preset { cat: 5, name: "TRAP ROLLS", l: &[l!(0, "GRAB", 0, [0.6, 1.0, 0.1, 0.5, 0.2, 0.9], [1, 0, 2, 0, 1, 0, 4, 0, 1, 0, 2, 0, 3, 0, 4, 4])], k: &[] },
    Preset { cat: 5, name: "PITCH LADDER", l: &[l!(0, "GRAB", 0, [0.8, 0.33, 0.0, 0.85, 0.25, 0.85], [4, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 3, 0, 4, 0]), l!(1, "DISC", 0, [0.45, 0.4, 0.1, 0.1, 0.6, 0.5])], k: &[] },
    Preset { cat: 5, name: "FALLING CLICKS", l: &[l!(0, "GRAB", 0, [0.15, 0.66, 0.2, 0.2, 0.5, 0.9], [3, 0, 3, 0, 0, 2, 0, 0, 4, 0, 0, 2, 0, 3, 0, 0])], k: &[] },
    Preset { cat: 5, name: "DICE GRABBER", l: &[l!(0, "GRAB", 1, [0.6, 0.33, 0.75, 0.5, 0.35, 0.85]), l!(0, "DISC", 0, [0.55, 0.45, 0.15, 0.1, 0.3, 0.5])], k: &[] },
    Preset { cat: 5, name: "BEAT REPEATER", l: &[l!(0, "GRAB", 1, [0.92, 0.0, 0.0, 0.5, 0.1, 0.8], [1, 1, 0, 1, 2, 0, 1, 1, 0, 0, 2, 2, 1, 0, 4, 0])], k: &[] },
    Preset { cat: 5, name: "STUCK DISC", l: &[l!(0, "GRAB", 2, [0.95, 0.33, 0.05, 0.5, 0.0, 1.0], [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 4]), l!(0, "PIT", 0, [0.6, 0.3, 0.2, 0.2, 0.2, 0.6])], k: &[] },
    Preset { cat: 5, name: "GRAB INTO SPACE", l: &[l!(0, "GRAB", 0, [0.5, 0.33, 0.2, 0.6, 0.4, 0.75]), l!(0, "DISC", 0, [0.6, 0.6, 0.2, 0.1, 0.7, 0.4]), l!(0, "SMEAR", 1, [0.6, 0.5, 0.2, 0.5, 0.5, 0.5])], k: &[] },
    Preset { cat: 5, name: "BURNT ROLLS", l: &[l!(0, "GRAB", 0, [0.5, 0.66, 0.3, 0.4, 0.3, 0.9], [2, 0, 1, 0, 4, 0, 0, 1, 2, 0, 1, 0, 3, 3, 0, 0]), l!(0, "BURN", 1, [0.5, 0.6, 0.5, 0.4, 0.5, 0.6])], k: &[(0, 3, 1, 1, 0.5)] },
    Preset { cat: 5, name: "GRAB FLANGE", l: &[l!(0, "GRAB", 0, [0.75, 0.33, 0.1, 0.55, 0.2, 0.8], [1, 0, 2, 0, 1, 0, 0, 3, 1, 0, 2, 0, 0, 0, 4, 0]), l!(0, "PHASE", 1, [0.35, 0.7, 0.4, 0.6, 0.4, 0.5])], k: &[(0, 0, 1, 1, 0.5)] },
    Preset { cat: 5, name: "TALKING ROLLS", l: &[l!(0, "GRAB", 0, [0.65, 0.33, 0.25, 0.5, 0.25, 0.85]), l!(0, "PIT", 6, [0.3, 0.6, 0.7, 0.4, 0.2, 0.9]), l!(1, "DISC", 0, [0.5, 0.45, 0.1, 0.1, 0.5, 0.5])], k: &[(0, 0, 1, 0, 0.6)] },
    // ---- 0.5.1: more presets for every type (old ones keep their place)
    // DELAY
    Preset { cat: 0, name: "TAPE QUARTER", l: &[l!(0, "DISC", 0, [0.6, 0.5, 0.25, 0.3, 0.3, 0.4]), l!(0, "PIT", 0, [0.7, 0.15, 0.1, 0.2, 0.3, 0.5])], k: &[] },
    Preset { cat: 0, name: "DUB SEND", l: &[l!(0, "DISC", 2, [0.7, 0.7, 0.2, 0.4, 0.6, 0.3], mix 0.6), l!(0, "PIT", 4, [0.25, 0.2, 0.1, 0.1, 0.1, 0.8])], k: &[] },
    Preset { cat: 0, name: "SLAPBACK", l: &[l!(0, "DISC", 1, [0.1, 0.15, 0.05, 0.05, 0.2, 0.7])], k: &[] },
    Preset { cat: 0, name: "MINIDISC MEMORY", l: &[l!(0, "DISC", 1, [0.55, 0.6, 0.15, 0.35, 0.5, 0.55]), l!(0, "SMEAR", 1, [0.5, 0.3, 0.1, 0.3, 0.5, 0.5], mix 0.4)], k: &[] },
    Preset { cat: 0, name: "OCTAVE ECHO", l: &[l!(0, "DISC", 0, [0.5, 0.55, 0.1, 0.1, 0.5, 0.5]), l!(0, "LOOP", 1, [0.3, 0.4, 0.1, 0.2, 0.5, 0.4], mix 0.6)], k: &[] },
    Preset { cat: 0, name: "ROOM TAPS", l: &[l!(0, "DISC", 0, [0.25, 0.35, 0.1, 0.1, 0.8, 0.6]), l!(1, "DISC", 0, [0.65, 0.35, 0.1, 0.15, 0.3, 0.4], mix 0.7)], k: &[] },
    Preset { cat: 0, name: "LO-FI SPLASH", l: &[l!(0, "DISC", 2, [0.45, 0.6, 0.35, 0.7, 0.5, 0.25]), l!(0, "BURN", 2, [0.3, 0.5, 0.4, 0.3, 0.4, 0.4], mix 0.5)], k: &[] },
    Preset { cat: 0, name: "FROZEN TAIL", l: &[l!(0, "DISC", 0, [0.8, 0.85, 0.1, 0.2, 0.6, 0.4]), l!(0, "SMEAR", 0, [0.5, 0.5, 0.6, 0.5, 0.5, 0.5], mix 0.5)], k: &[] },
    Preset { cat: 0, name: "DUCKED ECHO", l: &[l!(0, "PIT", 0, [0.9, 0.1, 0.1, 0.1, 0.1, 0.2]), l!(1, "DISC", 0, [0.55, 0.6, 0.1, 0.15, 0.5, 0.5])], k: &[(0, 2, 1, 1, 0.7)] },
    // MOTION
    Preset { cat: 1, name: "SLOW PHASER", l: &[l!(0, "PHASE", 0, [0.15, 0.6, 0.5, 0.4, 0.3, 0.5])], k: &[] },
    Preset { cat: 1, name: "TRIANGLE FLANGE", l: &[l!(0, "PHASE", 1, [0.3, 0.65, 0.4, 0.6, 0.4, 0.5], x [0.333, 0.0], mix 1.0)], k: &[] },
    Preset { cat: 1, name: "BAR SWEEP", l: &[l!(0, "PHASE", 0, [0.5, 0.7, 0.6, 0.5, 0.4, 0.5], x [0.0, 0.5], mix 1.0)], k: &[] },
    Preset { cat: 1, name: "DICE WOBBLE", l: &[l!(0, "PHASE", 3, [0.4, 0.6, 0.4, 0.3, 0.6, 0.5], x [0.667, 0.0], mix 1.0)], k: &[] },
    Preset { cat: 1, name: "STEP PHASER", l: &[l!(0, "PHASE", 0, [0.5, 0.7, 0.6, 0.6, 0.5, 0.5], x [1.0, 0.833], mix 1.0)], k: &[] },
    Preset { cat: 1, name: "AUTO WAH", l: &[l!(0, "PIT", 1, [0.35, 0.45, 0.7, 0.1, 0.75, 0.85])], k: &[] },
    Preset { cat: 1, name: "TALK BOX", l: &[l!(0, "PIT", 6, [0.4, 0.5, 0.6, 0.5, 0.8, 0.8]), l!(0, "PHASE", 3, [0.2, 0.3, 0.3, 0.2, 0.3, 0.5], mix 0.5)], k: &[] },
    Preset { cat: 1, name: "WIDE CHORUS", l: &[l!(0, "DISC", 0, [0.02, 0.05, 0.7, 0.05, 0.9, 0.6], mix 0.7), l!(1, "PHASE", 1, [0.2, 0.3, 0.2, 0.1, 0.9, 0.4], mix 0.6)], k: &[] },
    Preset { cat: 1, name: "SWIRL ECHO", l: &[l!(0, "DISC", 0, [0.45, 0.55, 0.15, 0.1, 0.6, 0.5]), l!(0, "PHASE", 2, [0.3, 0.6, 0.5, 0.4, 0.6, 0.5])], k: &[] },
    // SPACE
    Preset { cat: 2, name: "LADDER SWEEP", l: &[l!(0, "PIT", 5, [0.3, 0.6, 0.5, 0.6, 0.6, 0.9])], k: &[] },
    Preset { cat: 2, name: "VOWEL DRIFT", l: &[l!(0, "PIT", 6, [0.5, 0.6, 0.2, 0.8, 0.7, 0.8])], k: &[] },
    Preset { cat: 2, name: "MORPH FILTER", l: &[l!(0, "PIT", 7, [0.5, 0.55, 0.6, 0.5, 0.8, 0.8])], k: &[] },
    Preset { cat: 2, name: "SHIMMER", l: &[l!(0, "DISC", 0, [0.7, 0.7, 0.2, 0.1, 0.7, 0.6]), l!(0, "LOOP", 0, [0.8, 0.6, 0.1, 0.2, 0.6, 0.6], mix 0.4), l!(1, "SMEAR", 1, [0.6, 0.6, 0.3, 0.5, 0.5, 0.5], mix 0.6)], k: &[] },
    Preset { cat: 2, name: "FROZEN CLOUD", l: &[l!(0, "SMEAR", 1, [0.5, 0.8, 0.85, 0.6, 0.5, 0.5])], k: &[] },
    Preset { cat: 2, name: "SPECTRAL SHIFT", l: &[l!(0, "SMEAR", 2, [0.5, 0.5, 0.2, 0.5, 0.6, 0.7])], k: &[] },
    Preset { cat: 2, name: "COMB TUNNEL", l: &[l!(0, "DISC", 0, [0.6, 0.55, 0.15, 0.1, 0.5, 0.5]), l!(0, "PIT", 2, [0.45, 0.7, 0.3, 0.3, 0.2, 0.7])], k: &[] },
    Preset { cat: 2, name: "DARK HALL", l: &[l!(0, "SMEAR", 0, [0.25, 0.7, 0.4, 0.6, 0.5, 0.5]), l!(0, "PIT", 0, [0.45, 0.1, 0.1, 0.2, 0.1, 1.0]), l!(1, "DISC", 0, [0.9, 0.7, 0.15, 0.2, 0.7, 0.2], mix 0.7)], k: &[] },
    Preset { cat: 2, name: "THIN AIR", l: &[l!(0, "PIT", 4, [0.4, 0.3, 0.2, 0.3, 0.6, 0.8]), l!(0, "SMEAR", 1, [0.7, 0.7, 0.4, 0.5, 0.6, 0.5], mix 0.5)], k: &[] },
    // GLITCH
    Preset { cat: 3, name: "OCTAVE DROP", l: &[l!(0, "LOOP", 1, [0.1, 0.3, 0.0, 0.2, 0.3, 0.3], mix 0.8)], k: &[] },
    Preset { cat: 3, name: "REVERSE SLICES", l: &[l!(0, "SCRAMBLE", 1, [0.4, 0.5, 0.3, 0.4, 0.5, 0.2], x [0.0, 0.7], mix 1.0)], k: &[] },
    Preset { cat: 3, name: "HOLD AND SKIP", l: &[l!(0, "SCRAMBLE", 3, [0.5, 0.4, 0.4, 0.2, 0.5, 0.3])], k: &[] },
    Preset { cat: 3, name: "XOR CHOPS", l: &[l!(0, "DISC", 0, [0.5, 0.45, 0.1, 0.1, 0.5, 0.5]), l!(0, "SCRAMBLE", 2, [0.35, 0.5, 0.4, 0.3, 0.5, 0.4])], k: &[] },
    Preset { cat: 3, name: "PITCH STEPS", l: &[l!(0, "LOOP", 3, [0.5, 0.4, 0.2, 0.3, 0.4, 0.4], x [0.0, 0.3], mix 1.0)], k: &[] },
    Preset { cat: 3, name: "STUTTER GATE", l: &[l!(0, "SCRAMBLE", 0, [0.3, 0.5, 0.7, 0.2, 0.5, 0.8])], k: &[] },
    Preset {
        cat: 3,
        name: "BROKEN PLAYER",
        l: &[l!(0, "SCRAMBLE", 1, [0.5, 0.4, 0.4, 0.5, 0.4, 0.3], x [0.0, 0.4], mix 1.0), l!(0, "LOOP", 2, [0.5, 0.4, 0.3, 0.4, 0.4, 0.4], mix 0.6), l!(1, "DISC", 2, [0.4, 0.45, 0.3, 0.4, 0.5, 0.4])],
        k: &[(0, 6, 2, 0, 0.5)],
    },
    Preset { cat: 3, name: "SKIP ECHO", l: &[l!(0, "DISC", 0, [0.5, 0.55, 0.1, 0.1, 0.5, 0.5]), l!(0, "SCRAMBLE", 0, [0.4, 0.35, 0.4, 0.2, 0.5, 0.2], mix 0.7)], k: &[] },
    // DESTROY
    Preset { cat: 4, name: "FOLD DRIVE", l: &[l!(0, "BURN", 0, [0.6, 0.1, 0.1, 0.1, 0.5, 0.7], x [0.0, 0.3], mix 1.0)], k: &[] },
    Preset { cat: 4, name: "8-BIT SAMPLER", l: &[l!(0, "BURN", 2, [0.3, 0.6, 0.6, 0.2, 0.4, 0.9])], k: &[] },
    Preset { cat: 4, name: "CLIP CRUSH", l: &[l!(0, "BURN", 3, [0.75, 0.3, 0.3, 0.3, 0.4, 0.8], x [0.0, 0.5], mix 1.0), l!(0, "PIT", 5, [0.5, 0.4, 0.3, 0.2, 0.3, 0.8])], k: &[] },
    Preset {
        cat: 4,
        name: "MELT DOWN",
        l: &[l!(0, "BURN", 0, [0.6, 0.4, 0.4, 0.6, 0.4, 0.7]), l!(0, "SMEAR", 2, [0.3, 0.8, 0.4, 0.7, 0.5, 0.6]), l!(1, "LOOP", 1, [0.6, 0.5, 0.5, 0.6, 0.5, 0.5], mix 0.7)],
        k: &[(0, 0, 1, 2, 0.6), (2, 4, 0, 0, 0.5)],
    },
    Preset { cat: 4, name: "BURNT TAPE", l: &[l!(0, "DISC", 2, [0.55, 0.75, 0.4, 0.85, 0.5, 0.3]), l!(0, "BURN", 3, [0.5, 0.3, 0.2, 0.5, 0.4, 0.5], mix 0.6)], k: &[] },
    Preset { cat: 4, name: "NOISE WALL", l: &[l!(0, "BURN", 1, [0.8, 0.8, 0.7, 0.9, 0.5, 0.6]), l!(0, "SMEAR", 1, [0.5, 0.9, 0.7, 0.8, 0.5, 0.5])], k: &[] },
    Preset {
        cat: 4,
        name: "CORRUPT FILE",
        l: &[l!(0, "SCRAMBLE", 2, [0.7, 0.7, 0.6, 0.7, 0.6, 0.5], x [0.0, 0.5], mix 1.0), l!(0, "BURN", 1, [0.5, 0.7, 0.6, 0.5, 0.5, 0.6]), l!(1, "LOOP", 3, [0.6, 0.4, 0.6, 0.5, 0.4, 0.6])],
        k: &[(2, 3, 0, 1, 0.6)],
    },
    Preset { cat: 4, name: "PARALLEL DIRT", l: &[l!(0, "BURN", 0, [0.8, 0.3, 0.2, 0.4, 0.5, 1.0], mix 0.4)], k: &[] },
    // GRAB
    Preset { cat: 5, name: "OFFBEAT GRAB", l: &[l!(0, "GRAB", 0, [0.6, 0.33, 0.1, 0.5, 0.3, 0.8], [0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0])], k: &[] },
    Preset { cat: 5, name: "LOUD CATCHER", l: &[l!(0, "GRAB", 2, [0.7, 0.33, 0.2, 0.5, 0.35, 0.8])], k: &[] },
    Preset { cat: 5, name: "GRAB SCRAMBLE", l: &[l!(0, "GRAB", 0, [0.6, 0.33, 0.2, 0.5, 0.3, 0.8], [1, 0, 1, 0, 2, 0, 0, 1, 1, 0, 3, 0, 1, 0, 0, 2]), l!(0, "SCRAMBLE", 1, [0.4, 0.4, 0.3, 0.4, 0.5, 0.3], mix 0.6)], k: &[] },
    Preset { cat: 5, name: "OCTAVE GRAB", l: &[l!(0, "GRAB", 0, [0.6, 0.33, 0.1, 0.25, 0.3, 0.85], [1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 2, 0, 1, 0, 0, 0])], k: &[] },
    Preset { cat: 5, name: "GHOST NOTES", l: &[l!(0, "GRAB", 1, [0.4, 0.66, 0.4, 0.5, 0.6, 0.5], mix 0.5)], k: &[] },
    Preset { cat: 5, name: "CRUSHED ROLLS", l: &[l!(0, "GRAB", 0, [0.55, 0.66, 0.2, 0.5, 0.3, 0.85], [2, 0, 0, 2, 0, 0, 2, 0, 3, 0, 0, 3, 0, 4, 0, 0]), l!(0, "BURN", 2, [0.3, 0.6, 0.6, 0.2, 0.4, 0.7], mix 0.7)], k: &[] },
    Preset { cat: 5, name: "GRAB WAH", l: &[l!(0, "GRAB", 0, [0.65, 0.33, 0.15, 0.5, 0.3, 0.85]), l!(0, "PIT", 1, [0.35, 0.45, 0.7, 0.1, 0.75, 0.85])], k: &[(0, 0, 1, 0, 0.6)] },
];
pub const DEFAULT_PRESET: usize = 0;

/// some presets show off a wiring
fn preset_route(name: &str) -> u8 {
    match name {
        "PING STACK" | "OTP MIRROR" => 1,
        "BURNT CALL" | "GLASS ECHO" => 2,
        "SPECTRAL HALL" | "PIT CHOIR" => 3,
        "FULL WRECK" | "1-BIT RAIN" => 4,
        _ => 0,
    }
}

fn r_ref(r: &mut Rng) -> &mut Rng {
    r
}

impl State {
    pub fn touch(&mut self) {
        self.ver = self.ver.wrapping_add(1);
    }
    pub fn find(&self, id: u32) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    pub fn find_mut(&mut self, id: u32) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }
    pub fn sel_layer(&mut self) -> Option<Layer> {
        if self.find(self.sel).is_none() {
            self.sel = self.layers.first().map(|l| l.id).unwrap_or(0);
        }
        self.find(self.sel).copied()
    }
    /// layer ids per stack, bottom (first in the signal) to top
    pub fn stacks(&self) -> [Vec<u32>; STACKS] {
        let mut out: [Vec<u32>; STACKS] = Default::default();
        for l in &self.layers {
            out[(l.stack as usize).min(STACKS - 1)].push(l.id);
        }
        out
    }
    pub fn stack_len(&self, s: u8) -> usize {
        self.layers.iter().filter(|l| l.stack == s).count()
    }

    /// random values, but a MIX never ends up (almost) dry
    fn fresh(ty: LType, r: &mut Rng) -> [f32; 6] {
        let mut p: [f32; 6] = std::array::from_fn(|_| r.f());
        for (i, n) in ty.info().params.iter().enumerate() {
            if *n == "MIX" {
                p[i] = 0.35 + p[i] * 0.65;
            }
        }
        p
    }

    /// three random corners and a CRAZY one (everything to an extreme)
    pub fn corners(r: &mut Rng) -> [[f32; 6]; 4] {
        let mut c = [[0.5f32; 6]; 4];
        for k in 0..3 {
            for v in c[k].iter_mut() {
                *v = r.f();
            }
        }
        for v in c[3].iter_mut() {
            *v = if r.f() < 0.5 { r.f() * 0.08 } else { 0.92 + r.f() * 0.08 };
        }
        c
    }

    /// new corners for every disc
    pub fn roll_corners(&mut self) {
        let mut r = self.next_seed();
        for l in self.layers.iter_mut() {
            l.mc = Self::corners(&mut r);
        }
        self.morph.rolled = true;
        self.touch();
    }

    fn mutate(p: &[f32; 6], r: &mut Rng) -> [f32; 6] {
        let mut o = *p;
        for v in o.iter_mut() {
            *v = cl(*v + (r.f() - 0.5) * 0.7);
        }
        o
    }

    pub fn mk(&mut self, ty: LType, stack: u8, p: Option<&[f32]>, mode: u8) -> Option<u32> {
        if self.layers.len() >= MAX_LAYERS || self.stack_len(stack) >= PER_STACK {
            return None;
        }
        let mut r = Rng::new(self.nid.wrapping_mul(97).wrapping_add(self.seed));
        let mut pa = [0.0; 6];
        match p {
            Some(given) => {
                for (i, v) in pa.iter_mut().enumerate() {
                    *v = if i < given.len() { given[i] } else { r.f() };
                }
            }
            None => pa = Self::fresh(ty, &mut r),
        }
        let id = self.nid;
        self.nid += 1;
        let pb = Self::mutate(&pa, &mut r);
        let _rot = r.f();
        let seed = (r.f() * 9999.0) as u32;
        let mb = if r.f() < 0.4 { r.n(ty.nmodes()) as u8 } else { mode };
        let mc = Self::corners(&mut r);
        self.layers.push(Layer { id, ty, stack, mode: [mode.min(ty.nmodes() as u8 - 1), mb], p: [pa, pb], mods: [Route::default(); 6], seed, sync: true, mc, dk: DiscP::default(), gp: grab_pat0(), xa: [0.0; 4], xp: xp0(), mix: 1.0 });
        Some(id)
    }

    pub fn build_preset(&mut self, i: usize) {
        let i = i.min(PRESETS.len() - 1);
        let pr = &PRESETS[i];
        self.nocrack = false;
        self.layers.clear();
        self.links.clear();
        self.nid = 1;
        self.seed = 11 + i as u32 * 31;
        self.preset = i;
        let ids: Vec<u32> = pr
            .l
            .iter()
            .filter_map(|d| {
                let ty = LType::from_name(d.ty);
                // old DISC modes CLEAN DIGI DIRTY SEEK become disc types
                let mode = if ty == LType::Disc { [0, 1, 3, 0][d.mode as usize & 3] } else { d.mode };
                let id = self.mk(ty, d.stack, Some(d.p), mode)?;
                if ty == LType::Disc {
                    // the layer keeps the preset's TIME, FEEDBACK... and gets the lasers of a disc preset
                    let dp = DISC_PRESETS[[0, 2, 5, 0][d.mode as usize & 3]].1;
                    let l = self.find_mut(id)?;
                    l.dk = dp;
                    l.mode = [mode, mode];
                    // TIME was a delay time on DIVS, now it is the turn length on SPINS
                    for ab in 0..2 {
                        let b = DIVB[div_idx(l.p[ab][0])];
                        let k = (0..SPINB.len()).min_by(|&a, &c| (SPINB[a] - b).abs().total_cmp(&(SPINB[c] - b).abs())).unwrap_or(0);
                        l.p[ab][0] = k as f32 / (SPINS.len() - 1) as f32;
                    }
                }
                Some(id)
            })
            .collect();
        for &(s, op, d, pi, amt) in pr.k {
            if s < ids.len() && d < ids.len() {
                self.links.push(Link { src: ids[s], op, dst: ids[d], pi, amt });
            }
        }
        for (j, id) in ids.iter().enumerate() {
            let l = self.find_mut(*id).unwrap();
            for (k, v) in pr.l[j].x.iter().enumerate().take(4) {
                l.xa[k] = *v;
            }
            l.mix = pr.l[j].mix;
            if l.ty == LType::Grab {
                let g = pr.l[j].g;
                if g.len() == 16 {
                    l.gp.copy_from_slice(g);
                }
            }
            if j % 2 == 0 {
                l.mods[2] = Route { src: (j % 5) as u8 + 1, d: 0.4 };
            }
            if j == 1 {
                l.mods[0] = Route { src: 3, d: 0.5 };
            }
            if j == 0 {
                l.mods[4] = Route { src: 2, d: 0.3 };
            }
            if l.ty == LType::Grab {
                // RANDOM is the player's choice: no mod on it
                l.mods[2] = Route::default();
            }
        }
        self.sel = if ids.len() > 1 { ids[1] } else { ids.first().copied().unwrap_or(0) };
        self.route = preset_route(pr.name);
        self.morph = Morph { rolled: true, ..Morph::default() };
        self.touch();
    }

    pub fn next_seed(&mut self) -> Rng {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        Rng::new(self.seed)
    }

    fn rand_links(&mut self, r: &mut Rng) {
        self.links.clear();
        let n = 2 + r.n(3);
        for _ in 0..n {
            if self.layers.len() < 2 {
                break;
            }
            let s = self.layers[r.n(self.layers.len())].id;
            let d = self.layers[r.n(self.layers.len())].id;
            if s == d {
                continue;
            }
            self.links.push(Link { src: s, op: r.n(NOPS as usize) as u8, dst: d, pi: r.n(6) as u8, amt: 0.3 + r.f() * 0.6 });
        }
    }

    pub fn rand_links_mode(&mut self, wild: bool) {
        let mut r = self.next_seed();
        self.links.clear();
        if self.layers.len() >= 2 {
            let n = if wild { 4 + r.n(4) } else { 1 + r.n(3) };
            for _ in 0..n {
                let s = self.layers[r.n(self.layers.len())].id;
                let d = self.layers[r.n(self.layers.len())].id;
                if s == d {
                    continue;
                }
                let op = if wild { [1, 3, 6, 6, 4, 5][r.n(6)] } else { [0, 2, 4, 5][r.n(4)] };
                let amt = if wild { 0.6 + r.f() * 0.4 } else { 0.15 + r.f() * 0.35 };
                self.links.push(Link { src: s, op, dst: d, pi: r.n(6) as u8, amt });
            }
        }
        self.links.truncate(MAX_LINKS);
        self.touch();
    }

    /// RE-BURN A: a new call (and a new response from it)
    pub fn burn_a(&mut self) {
        let mut r = self.next_seed();
        for l in self.layers.iter_mut() {
            let pa = Self::fresh(l.ty, r_ref(&mut r));
            l.p[0] = pa;
            l.mode[0] = r.n(l.modes().len()) as u8;
            l.p[1] = Self::mutate(&pa, &mut r);
            l.seed = (r.f() * 9999.0) as u32;
        }
        self.rand_links(&mut r);
        self.touch();
    }

    /// RE-BURN B: a new response to the same call
    pub fn burn_b(&mut self) {
        let mut r = self.next_seed();
        for l in self.layers.iter_mut() {
            l.p[1] = Self::mutate(&l.p[0], &mut r);
            l.mode[1] = if r.f() < 0.5 { r.n(l.modes().len()) as u8 } else { l.mode[0] };
        }
        self.touch();
    }

    fn rand_one(l: &mut Layer, ab: usize, r: &mut Rng) {
        l.p[ab] = Self::fresh(l.ty, r);
        l.mode[ab] = r.n(l.modes().len()) as u8;
        for m in l.mods.iter_mut() {
            *m = if r.f() < 0.3 { Route { src: r.n(5) as u8 + 1, d: [0.25, 0.5, 0.75, -0.5][r.n(4)] } } else { Route::default() };
        }
        l.seed = (r.f() * 9999.0) as u32;
        if ab == 0 {
            l.p[1] = Self::mutate(&l.p[0], r);
        }
    }

    pub fn rand_layer(&mut self, id: u32, ab: usize) {
        let mut r = self.next_seed();
        if let Some(l) = self.find_mut(id) {
            Self::rand_one(l, ab, &mut r);
        }
        self.touch();
    }

    pub fn rand_all(&mut self, ab: usize) {
        let mut r = self.next_seed();
        for l in self.layers.iter_mut() {
            Self::rand_one(l, ab, &mut r);
        }
        self.rand_links(&mut r);
        self.touch();
    }

    pub fn remove(&mut self, id: u32) {
        if self.layers.len() < 2 {
            return;
        }
        self.layers.retain(|l| l.id != id);
        self.links.retain(|c| c.src != id && c.dst != id);
        if self.sel == id {
            self.sel = self.layers[0].id;
        }
        self.touch();
    }

    /// a new layer on top of a stack, of a type not used yet if possible
    pub fn add(&mut self, stack: u8) -> Option<u32> {
        let t = TYPES.iter().copied().find(|t| !self.layers.iter().any(|l| l.ty == *t)).unwrap_or(LType::Burn);
        let id = self.mk(t, stack, None, 0)?;
        self.sel = id;
        self.touch();
        Some(id)
    }

    pub fn move_stack(&mut self, id: u32, d: i32) {
        let Some(i) = self.layers.iter().position(|l| l.id == id) else { return };
        let ns = self.layers[i].stack as i32 + d;
        if !(0..STACKS as i32).contains(&ns) || self.stack_len(ns as u8) >= PER_STACK {
            return;
        }
        let mut l = self.layers.remove(i);
        l.stack = ns as u8;
        self.layers.push(l);
        self.touch();
    }

    /// one step earlier (-1) or later (+1) in its stack
    pub fn shift(&mut self, id: u32, d: i32) {
        let Some(l) = self.find(id) else { return };
        let st = l.stack;
        let idx: Vec<usize> = self.layers.iter().enumerate().filter(|(_, l)| l.stack == st).map(|(i, _)| i).collect();
        let Some(k) = idx.iter().position(|&i| self.layers[i].id == id) else { return };
        let j = k as i32 + d;
        if j < 0 || j as usize >= idx.len() {
            return;
        }
        self.layers.swap(idx[k], idx[j as usize]);
        self.touch();
    }

    pub fn set_type(&mut self, id: u32, t: LType) {
        if let Some(l) = self.find_mut(id) {
            if l.ty != t {
                l.ty = t;
                l.mode = [0, 0];
                // the extras belong to the old type
                l.xa = [0.0; 4];
                l.xp = xp0();
                if t == LType::Disc && !l.dk.on {
                    l.dk = DiscP::default();
                }
            }
        }
        self.touch();
    }

    /// a DISC layer switches between CLASSIC (the 0.1 delay) and SPIRAL; the
    /// character and the time are carried over as close as they go
    pub fn set_disc_engine(&mut self, id: u32, spiral: bool) {
        if let Some(l) = self.find_mut(id) {
            if l.ty != LType::Disc || l.dk.on == spiral {
                return;
            }
            l.xa = [0.0; 4];
            for ab in 0..2 {
                let m = l.mode[ab] as usize;
                if spiral {
                    // CLEAN > DVD, DIGI > MINIDISC, DIRTY > CD-R, SEEK > SCRATCHED
                    l.mode[ab] = [1, 2, 0, 3][m.min(3)];
                    let b = DIVB[div_idx(l.p[ab][0])];
                    let k = (0..SPINB.len()).min_by(|&a, &c| (SPINB[a] - b).abs().total_cmp(&(SPINB[c] - b).abs())).unwrap_or(0);
                    if l.sync {
                        l.p[ab][0] = k as f32 / (SPINS.len() - 1) as f32;
                    }
                } else {
                    // CD-R > DIRTY, DVD > CLEAN, MINIDISC > DIGI, SCRATCHED > SEEK, BURNT > DIRTY
                    l.mode[ab] = [2, 0, 1, 3, 2][m.min(4)];
                    let b = SPINB[spin_idx(l.p[ab][0])];
                    let k = (0..DIVB.len()).min_by(|&a, &c| (DIVB[a] - b).abs().total_cmp(&(DIVB[c] - b).abs())).unwrap_or(0);
                    if l.sync {
                        l.p[ab][0] = k as f32 / (DIVS.len() - 1) as f32;
                    }
                }
            }
            if spiral {
                if l.dk.las == DiscP::old().las && l.dk.turns == DiscP::old().turns && !l.dk.on {
                    l.dk = DiscP::default();
                }
                l.dk.on = true;
                l.dk.kind = l.mode[0];
            } else {
                l.dk.on = false;
            }
        }
        self.touch();
    }

    pub fn pat_len(&self) -> usize {
        self.pat.iter().filter(|&&v| v != 0).count()
    }

    pub fn sanitize(&mut self) {
        self.layers.truncate(MAX_LAYERS);
        for l in self.layers.iter_mut() {
            l.stack = l.stack.min(STACKS as u8 - 1);
            for ab in 0..2 {
                l.mode[ab] = l.mode[ab].min(l.modes().len() as u8 - 1);
                for v in l.p[ab].iter_mut() {
                    *v = if v.is_finite() { cl(*v) } else { 0.5 };
                }
            }
            for v in l.xa.iter_mut() {
                *v = if v.is_finite() { cl(*v) } else { 0.0 };
            }
            l.mix = if l.mix.is_finite() { cl(l.mix) } else { 1.0 };
            for m in l.mods.iter_mut() {
                if m.src as usize > NSRC {
                    m.src = 0;
                }
            }
        }
        // no stack holds more than four
        let mut cnt = [0usize; STACKS];
        let mut keep = Vec::with_capacity(self.layers.len());
        for l in self.layers.iter() {
            let s = l.stack as usize;
            if cnt[s] < PER_STACK {
                cnt[s] += 1;
                keep.push(*l);
            }
        }
        self.layers = keep;
        if self.layers.is_empty() {
            self.build_preset(DEFAULT_PRESET);
        }
        // 0.1.3 and older: × AND XOR moved values; 0.1.4 gave those numbers to audio ops
        if self.morph.shape == 254 {
            self.morph.shape = 255;
            self.nocrack = true;
            for c in self.links.iter_mut() {
                if (1..=3).contains(&c.op) {
                    c.op += NOPS - 1;
                }
            }
        }
        let ids: Vec<u32> = self.layers.iter().map(|l| l.id).collect();
        self.links.retain(|c| ids.contains(&c.src) && ids.contains(&c.dst) && c.op < NOPS_ALL && c.pi < 6);
        self.route = self.route.min(ROUTES.len() as u8 - 1);
        self.filt.pos = self.filt.pos.min(2);
        self.filt.mode = self.filt.mode.min(7);
        for v in self.filt.p.iter_mut() {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        }
        self.morph.path.resize(MPN, [0.5, 0.5]);
        for p in self.morph.path.iter_mut() {
            for v in p.iter_mut() {
                *v = if v.is_finite() { cl(*v) } else { 0.5 };
            }
        }
        if !matches!(self.morph.bars, 0 | 2 | 4) {
            self.morph.bars = 0;
        }
        if !self.morph.rolled {
            self.roll_corners();
        }
        self.links.truncate(MAX_LINKS);
        self.nid = self.nid.max(ids.iter().copied().max().unwrap_or(0) + 1);
        if self.pat_len() == 0 {
            self.pat[0] = 1;
        }
        self.ms.step_len = self.ms.step_len.clamp(1, 16);
        self.touch();
    }
}

/// The fixed-size copy the audio thread works from.
#[derive(Clone, Copy)]
pub struct Snap {
    pub layers: [Layer; MAX_LAYERS],
    pub n: usize,
    pub links: [Link; MAX_LINKS],
    pub nl: usize,
    pub pat_on: bool,
    pub pat: [u8; 8],
    pub fill_every: u8,
    pub fill_tick: u32,
    pub ms: Mods,
    pub sel: u32,
    pub ver: u64,
    pub filt: FiltP,
    pub nocrack: bool,
    pub route: u8,
    pub mbars: u8,
    pub mpath: [[f32; 2]; MPN],
    pub disc: DiscP,
}

impl Default for Snap {
    fn default() -> Self {
        Snap {
            layers: [Layer::default(); MAX_LAYERS],
            n: 0,
            links: [Link::default(); MAX_LINKS],
            nl: 0,
            pat_on: false,
            pat: [1, 0, 0, 0, 0, 0, 0, 0],
            fill_every: 0,
            fill_tick: 0,
            ms: Mods::default(),
            sel: 0,
            ver: 0,
            route: 0,
            nocrack: false,
            filt: FiltP::default(),
            mbars: 0,
            mpath: [[0.5; 2]; MPN],
            disc: DiscP::old(),
        }
    }
}

impl Snap {
    pub fn copy_from(&mut self, s: &State) {
        self.n = s.layers.len().min(MAX_LAYERS);
        self.layers[..self.n].copy_from_slice(&s.layers[..self.n]);
        self.nl = s.links.len().min(MAX_LINKS);
        self.links[..self.nl].copy_from_slice(&s.links[..self.nl]);
        self.pat_on = s.pat_on;
        self.pat = s.pat;
        self.fill_every = s.fill_every;
        self.fill_tick = s.fill_tick;
        self.ms = s.ms;
        self.sel = s.sel;
        self.ver = s.ver;
        self.route = s.route;
        self.nocrack = s.nocrack;
        self.filt = s.filt;
        self.mbars = s.morph.bars;
        self.disc = s.disc;
        for (d, p) in self.mpath.iter_mut().zip(s.morph.path.iter()) {
            *d = *p;
        }
    }
    pub fn idx(&self, id: u32) -> Option<usize> {
        self.layers[..self.n].iter().position(|l| l.id == id)
    }
}

// ------------------------------------------------------------------ the disc (0.2)

pub const DISC_KINDS: [&str; 5] = ["CD-R", "DVD", "MINIDISC", "SCRATCHED", "BURNT"];
pub const LASER_KINDS: [&str; 7] = ["CLEAN", "WORN", "SCRATCH", "PITCH", "REVERSE", "SMEAR", "FILTER"];
/// how long one turn of the disc takes
pub const SPINS: [&str; 8] = ["1/8", "1/8D", "1/4", "1/4D", "1/2", "1/2D", "1 BAR", "2 BAR"];
pub const SPINB: [f64; 8] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0];
pub const LRS: [&str; 4] = ["SAME", "PING", "OFFSET", "3/4"];
/// a spiral DISC layer's TIME: which turn length
pub fn spin_idx(e: f32) -> usize {
    (e.clamp(0.0, 1.0) * (SPINS.len() - 1) as f32).round() as usize
}

/// set a DISC layer to a disc preset (both A and B)
pub fn apply_disc(l: &mut Layer, dp: &DiscP) {
    l.dk = *dp;
    l.dk.on = true;
    l.sync = true;
    l.mode = [dp.kind, dp.kind];
    for ab in 0..2 {
        l.p[ab] = [dp.spin as f32 / (SPINS.len() - 1) as f32, dp.turns, dp.wow, dp.age, 0.5, dp.tone];
    }
}

/// PITCH: the interval per pass, picked by CHANGE
/// the modes of a DISC layer from before 0.2 (it keeps the old delay)
pub const OLD_DISC_MODES: [&str; 4] = ["CLEAN", "DIGI", "DIRTY", "SEEK"];

impl Layer {
    /// the modes this layer can pick: an old DISC layer keeps its old four
    pub fn modes(&self) -> &'static [&'static str] {
        if self.ty == LType::Disc && !self.dk.on {
            &OLD_DISC_MODES
        } else {
            self.ty.info().modes
        }
    }
}

/// THE FILTER (0.3): one filter for the whole plugin, before everything (PRE),
/// inside every disc's echo loop (LOOP) or after everything (POST).
/// FREQ is the host parameter "Filter Freq"; p[0] is not used.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct FiltP {
    pub on: bool,
    pub pos: u8,
    pub mode: u8,
    pub p: [f32; 6],
}

impl Default for FiltP {
    fn default() -> Self {
        FiltP { on: false, pos: 1, mode: 5, p: [0.6, 0.55, 0.15, 0.1, 0.25, 1.0] }
    }
}

pub const PITCH_SEMIS: [f32; 8] = [-12.0, -7.0, -5.0, -0.5, 0.5, 5.0, 7.0, 12.0];

/// One laser on the disc: where it sits (in 16ths of a turn), how it reads.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct LaserP {
    /// 1..=16, sixteenths of one turn
    pub pos: u8,
    pub kind: u8,
    /// how loud you hear what it reads (it still changes the echo at 0)
    pub lvl: f32,
    /// how much it changes the echo on every pass
    pub amt: f32,
}

/// THE DISC: the delay. Echoes wander outward one turn per repeat and every
/// laser they pass reads them and changes them.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct DiscP {
    pub on: bool,
    pub kind: u8,
    pub spin: u8,
    /// feedback: how many turns an echo survives
    pub turns: f32,
    pub age: f32,
    pub wow: f32,
    pub tone: f32,
    pub swing: f32,
    /// 0.5 = on the beat, below rushes, above drags (adds up every turn)
    pub feel: f32,
    pub lr: u8,
    pub mix: f32,
    pub las: [LaserP; 3],
}

impl Default for DiscP {
    fn default() -> Self {
        DISC_PRESETS[0].1
    }
}

impl DiscP {
    /// sessions saved before 0.2 had no disc: they keep sounding the same
    pub fn old() -> Self {
        DiscP { on: false, ..DiscP::default() }
    }
    /// about how many turns until an echo is gone (for the display)
    pub fn turns_n(&self) -> f32 {
        let fb = Self::fb(self.turns);
        if fb >= 0.995 {
            return 99.0;
        }
        // to -34 dB, with the loss of the disc and AGE
        let g = fb * (0.97 - self.age * 0.12);
        (0.02f32.ln() / g.max(0.01).ln()).clamp(1.0, 99.0)
    }
    /// the feedback gain. past 85 it goes over 1: the loop builds up and
    /// runs into the disc's saturation (like a tape echo that starts to howl)
    pub fn fb(turns: f32) -> f32 {
        let t = turns.clamp(0.0, 1.0);
        let k = 0.85f32;
        if t <= k {
            t.powf(0.6) * 1.02
        } else {
            let a = k.powf(0.6) * 1.02;
            a + (1.22 - a) * ((t - k) / (1.0 - k)).powf(1.3)
        }
    }
}

const fn lz(pos: u8, kind: u8, lvl: f32, amt: f32) -> LaserP {
    LaserP { pos, kind, lvl, amt }
}

#[allow(clippy::too_many_arguments)]
const fn dz(kind: u8, spin: u8, turns: f32, age: f32, wow: f32, tone: f32, swing: f32, feel: f32, lr: u8, mix: f32, las: [LaserP; 3]) -> DiscP {
    DiscP { on: true, kind, spin, turns, age, wow, tone, swing, feel, lr, mix, las }
}

// lasers: 0 CLEAN, 1 WORN, 2 SCRATCH, 3 PITCH, 4 REVERSE, 5 SMEAR
// PITCH CHANGE: 0 = -12, .14 = -7, .29 = -5, .43 = -1/4, .57 = +1/4, .71 = +5, .86 = +7, 1 = +12
pub static DISC_PRESETS: [(&str, DiscP); 10] = [
    ("CD-R TAPE", dz(0, 4, 0.55, 0.4, 0.25, 0.65, 0.0, 0.5, 0, 0.4, [lz(6, 0, 0.6, 0.4), lz(12, 5, 0.45, 0.3), lz(16, 1, 0.8, 0.45)])),
    ("DUB SPACE", dz(0, 3, 0.78, 0.6, 0.45, 0.5, 0.0, 0.55, 1, 0.45, [lz(8, 1, 0.5, 0.5), lz(12, 5, 0.35, 0.6), lz(16, 1, 0.85, 0.6)])),
    ("OCTAVE STAIRS", dz(1, 4, 0.62, 0.3, 0.15, 0.7, 0.0, 0.5, 0, 0.42, [lz(6, 0, 0.55, 0.2), lz(12, 0, 0.0, 0.2), lz(16, 3, 0.8, 0.0)])),
    ("SHIMMER", dz(1, 4, 0.72, 0.25, 0.2, 0.85, 0.0, 0.5, 2, 0.4, [lz(4, 0, 0.4, 0.2), lz(10, 3, 0.55, 1.0), lz(16, 5, 0.75, 0.6)])),
    ("REVERSE GARDEN", dz(0, 6, 0.55, 0.45, 0.3, 0.6, 0.0, 0.5, 0, 0.45, [lz(4, 0, 0.5, 0.3), lz(8, 4, 0.8, 0.4), lz(16, 1, 0.6, 0.4)])),
    ("BROKEN RECORD", dz(3, 4, 0.6, 0.45, 0.4, 0.6, 0.0, 0.5, 0, 0.42, [lz(4, 2, 0.65, 0.6), lz(10, 2, 0.5, 0.3), lz(16, 1, 0.75, 0.5)])),
    ("MINIDISC PUMP", dz(2, 1, 0.65, 0.35, 0.1, 0.7, 0.4, 0.5, 2, 0.42, [lz(8, 0, 0.6, 0.3), lz(11, 0, 0.45, 0.3), lz(16, 5, 0.7, 0.4)])),
    ("SWING PING", dz(0, 3, 0.6, 0.35, 0.2, 0.7, 0.7, 0.45, 1, 0.36, [lz(5, 0, 0.6, 0.3), lz(11, 1, 0.55, 0.4), lz(16, 1, 0.7, 0.4)])),
    ("FIFTH WALK", dz(1, 5, 0.6, 0.3, 0.2, 0.75, 0.0, 0.5, 3, 0.4, [lz(6, 3, 0.55, 0.86), lz(12, 3, 0.45, 0.29), lz(16, 0, 0.6, 0.3)])),
    ("BURNT LOOP", dz(4, 4, 0.72, 0.55, 0.3, 0.55, 0.0, 0.5, 0, 0.34, [lz(4, 2, 0.6, 0.6), lz(10, 1, 0.55, 0.7), lz(16, 3, 0.7, 0.29)])),
];
