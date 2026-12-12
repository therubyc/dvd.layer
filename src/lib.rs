//! dvd.layer: everything burned onto the disc became one plugin. The bits are
//! reordered, the effects are layers. Up to three stacks of up to four layers
//! run in parallel; inside a stack the signal goes bottom to top and every
//! layer above a DISC sits inside its echo loop. Layers bend each other's
//! values (interference), five mod sources move them, A is the call and B the
//! response, and every few bars a fill pushes everything over the edge.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

mod editor;
pub mod engine;
pub mod filter;
pub mod fx;
pub mod guard;
pub mod head;
pub mod host;
pub mod link;
pub mod px;
pub mod smear;
pub mod spiral;
pub mod state;
pub mod view;

pub use engine::{Engine, Frame, WAVE};
use state::{Snap, State, MAX_LAYERS};

#[derive(Params)]
pub struct LayerParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,
    #[persist = "disc"]
    pub state: Arc<RwLock<State>>,

    #[id = "depth"]
    pub depth: FloatParam,
    #[id = "resp"]
    pub resp_b: BoolParam,
    #[id = "fill"]
    pub fill: BoolParam,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "morphx"]
    pub morph_x: FloatParam,
    #[id = "morphy"]
    pub morph_y: FloatParam,
    /// the FREQ of the FILTER (0.3), automatable
    #[id = "ffreq"]
    pub ffreq: FloatParam,
    /// every other value of the window (0.4.2), for MIDI mapping and automation
    #[nested]
    pub host: host::HostParams,
}

fn unit(name: &str, def: f32) -> FloatParam {
    FloatParam::new(name, def, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
        .with_unit("%")
}

impl Default for LayerParams {
    fn default() -> Self {
        LayerParams {
            editor_state: EguiState::from_size(editor::WIDTH, editor::HEIGHT),
            state: Arc::new(RwLock::new(State::default())),
            depth: unit("Depth", 0.55),
            resp_b: BoolParam::new("Response B", false),
            fill: BoolParam::new("Fill", false),
            mix: unit("Mix", 1.0),
            gain: FloatParam::new(
                "Output",
                util::db_to_gain(0.0),
                FloatRange::Skewed { min: util::db_to_gain(-24.0), max: util::db_to_gain(12.0), factor: FloatRange::gain_skew_factor(-24.0, 12.0) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            morph_x: unit("Morph X", 0.5),
            morph_y: unit("Morph Y", 0.5),
            ffreq: FloatParam::new("Filter Freq", 0.6, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_value_to_string(Arc::new(|v| {
                    let hz = crate::filter::Filt::hz(v);
                    if hz >= 1000.0 { format!("{:.1} kHz", hz / 1000.0) } else { format!("{:.0} Hz", hz) }
                }))
                .with_string_to_value(Arc::new(|t| {
                    let t = t.trim().to_ascii_lowercase();
                    let (n, k) = if let Some(n) = t.strip_suffix("khz") { (n, 1000.0) } else { (t.trim_end_matches("hz"), 1.0) };
                    let hz = n.trim().parse::<f32>().ok()? * k;
                    Some(((hz.max(40.0) / 40.0).ln() / 500f32.ln()).clamp(0.0, 1.0))
                })),
            host: host::HostParams::default(),
        }
    }
}

/// What the audio thread tells the window.
pub struct Vis {
    pub ids: Vec<AtomicU32>,
    pub eff: Vec<AtomicF32>,
    pub lvl: Vec<AtomicF32>,
    pub modv: Vec<AtomicF32>,
    pub beat: AtomicU64,
    pub ab: AtomicUsize,
    pub filling: AtomicBool,
    pub step: AtomicUsize,
    pub wave_in: Vec<AtomicF32>,
    pub wave_out: Vec<AtomicF32>,
    pub bands: Vec<AtomicF32>,
    pub ver: AtomicU64,
    pub tempo: AtomicF32,
    pub playing: AtomicBool,
    pub hurt: Vec<AtomicF32>,
    pub mpos: [AtomicF32; 2],
    pub sw_on: AtomicUsize,
    /// THE DISC: input hits (beat) and how loud, what each laser reads, the output
    pub d_hits: Vec<AtomicU64>,
    pub d_hlv: Vec<AtomicF32>,
    pub d_glow: [AtomicF32; 3],
    pub d_lv: AtomicF32,
    /// host parameters the audio thread took over: the value and a counter,
    /// so the window does not overwrite them with its older copy
    pub hv: Vec<AtomicF32>,
    pub hgen: Vec<AtomicU32>,
}

impl Default for Vis {
    fn default() -> Self {
        Vis {
            ids: (0..MAX_LAYERS).map(|_| AtomicU32::new(0)).collect(),
            eff: (0..MAX_LAYERS * 6).map(|_| AtomicF32::new(0.5)).collect(),
            lvl: (0..MAX_LAYERS).map(|_| AtomicF32::new(0.0)).collect(),
            modv: (0..5).map(|_| AtomicF32::new(0.0)).collect(),
            beat: AtomicU64::new(0),
            ab: AtomicUsize::new(0),
            filling: AtomicBool::new(false),
            step: AtomicUsize::new(0),
            wave_in: (0..WAVE).map(|_| AtomicF32::new(0.0)).collect(),
            wave_out: (0..WAVE).map(|_| AtomicF32::new(0.0)).collect(),
            bands: (0..16).map(|_| AtomicF32::new(0.0)).collect(),
            ver: AtomicU64::new(0),
            tempo: AtomicF32::new(120.0),
            playing: AtomicBool::new(false),
            hurt: (0..MAX_LAYERS).map(|_| AtomicF32::new(0.0)).collect(),
            mpos: [AtomicF32::new(0.5), AtomicF32::new(0.5)],
            sw_on: AtomicUsize::new(0),
            d_hits: (0..spiral::NH).map(|_| AtomicU64::new((-1e9f64).to_bits())).collect(),
            d_hlv: (0..spiral::NH).map(|_| AtomicF32::new(0.0)).collect(),
            d_glow: std::array::from_fn(|_| AtomicF32::new(0.0)),
            d_lv: AtomicF32::new(0.0),
            hv: (0..NHOST.load(Ordering::Relaxed)).map(|_| AtomicF32::new(0.0)).collect(),
            hgen: (0..NHOST.load(Ordering::Relaxed)).map(|_| AtomicU32::new(0)).collect(),
        }
    }
}

impl Vis {
    pub fn beat(&self) -> f64 {
        f64::from_bits(self.beat.load(Ordering::Relaxed))
    }
    /// effective value of a layer's parameter (by layer id)
    pub fn eff_of(&self, id: u32) -> Option<[f32; 6]> {
        let i = self.ids.iter().position(|a| a.load(Ordering::Relaxed) == id)?;
        Some(std::array::from_fn(|j| self.eff[i * 6 + j].load(Ordering::Relaxed)))
    }
    pub fn hurt_of(&self, id: u32) -> f32 {
        self.ids.iter().position(|a| a.load(Ordering::Relaxed) == id).map(|i| self.hurt[i].load(Ordering::Relaxed)).unwrap_or(0.0)
    }
    pub fn lvl_of(&self, id: u32) -> f32 {
        self.ids.iter().position(|a| a.load(Ordering::Relaxed) == id).map(|i| self.lvl[i].load(Ordering::Relaxed)).unwrap_or(0.0)
    }
}

pub struct DvdLayer {
    params: Arc<LayerParams>,
    vis: Arc<Vis>,
    engine: Box<Engine>,
    snap: Box<Snap>,
    sr: f32,
    free_beat: f64,
    /// 0 = playing, 1 = bypassed (glides)
    byp: f32,
    /// host parameters: the last value seen, and which still wait for the State
    hlast: Vec<f32>,
    hpend: Vec<bool>,
    hany: bool,
}

impl Default for DvdLayer {
    fn default() -> Self {
        let params = Arc::new(LayerParams::default());
        let n = params.host.ps.len();
        NHOST.store(n, Ordering::Relaxed);
        DvdLayer {
            hlast: params.host.ps.iter().map(|p| p.plain()).collect(),
            params,
            vis: Arc::new(Vis::default()),
            hpend: vec![false; n],
            hany: false,
            engine: Box::new(Engine::new(48000.0)),
            snap: Box::default(),
            sr: 48000.0,
            free_beat: 0.0,
            byp: 0.0,
        }
    }
}

impl Plugin for DvdLayer {
    // the "next" build installs next to the normal one (own name and IDs), so an
    // old version can stay in place: cargo xtask bundle dvd_layer --features next
    #[cfg(not(feature = "next"))]
    const NAME: &'static str = "dvd.layer";
    #[cfg(feature = "next")]
    const NAME: &'static str = "dvd.layer next";
    const VENDOR: &'static str = "DVD";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.vis.clone())
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        self.sr = config.sample_rate;
        let ab = self.engine.ab;
        self.engine = Box::new(Engine::new(config.sample_rate));
        if let Ok(mut s) = self.params.state.write() {
            // host parameters that moved while the plugin was asleep
            if !s.loaded {
                for (i, p) in self.params.host.ps.iter().enumerate() {
                    let v = p.plain();
                    if v != self.hlast[i] || self.hpend[i] {
                        host::set(&mut *s, &self.params.host.ds[i], ab, v);
                    }
                }
            }
            s.loaded = false;
            s.sanitize();
            self.snap.copy_from(&s);
        }
        self.engine.load(&self.snap);
        // what the host holds now is in the State. After loading a project
        // or preset the values that came with it are not moves either
        for (l, p) in self.hlast.iter_mut().zip(&self.params.host.ps) {
            *l = p.plain();
        }
        self.hpend.iter_mut().for_each(|b| *b = false);
        self.hany = false;
        true
    }

    fn reset(&mut self) {}

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        self.host_sync();
        if let Ok(s) = self.params.state.try_read() {
            if s.ver != self.snap.ver {
                self.snap.copy_from(&s);
                self.engine.load(&self.snap);
            }
        }
        let tr = context.transport();
        let tempo = tr.tempo.unwrap_or(120.0).clamp(20.0, 999.0);
        let playing = tr.playing;
        let mut beat = if playing { tr.pos_beats().unwrap_or(self.free_beat) } else { self.free_beat };
        let inc = tempo / 60.0 / f64::from(self.sr);
        let p = &self.params;
        let mut f = Frame { beat, spb: f64::from(self.sr) * 60.0 / tempo, depth: p.depth.value(), resp_b: p.resp_b.value(), fill_hold: p.fill.value(), mx: p.morph_x.value(), my: p.morph_y.value(), ff: p.ffreq.value() };
        let byp_t = if p.bypass.value() { 1.0 } else { 0.0 };
        let byp_step = 1.0 / (0.02 * self.sr);
        for mut frame in buffer.iter_samples() {
            self.byp += (byp_t - self.byp).clamp(-byp_step, byp_step);
            let mix = p.mix.smoothed.next() * (1.0 - self.byp);
            let gain = 1.0 + (p.gain.smoothed.next() - 1.0) * (1.0 - self.byp);
            f.mx = p.morph_x.smoothed.next();
            f.ff = p.ffreq.smoothed.next();
            f.my = p.morph_y.smoothed.next();
            let mut it = frame.iter_mut();
            let (Some(l), Some(r)) = (it.next(), it.next()) else { continue };
            #[cfg(feature = "demo")]
            let x = demo_beat(beat, tempo, self.sr);
            #[cfg(not(feature = "demo"))]
            let x = [*l, *r];
            f.beat = beat;
            let y = self.engine.tick(x, &f, beat);
            *l = (x[0] * (1.0 - mix) + y[0] * mix) * gain;
            *r = (x[1] * (1.0 - mix) + y[1] * mix) * gain;
            beat += inc;
        }
        self.free_beat = if playing { beat } else { self.free_beat + inc * buffer.samples() as f64 };

        // tell the window
        let e = &self.engine;
        let v = &self.vis;
        for i in 0..MAX_LAYERS {
            let id = if i < e.snap.n { e.snap.layers[i].id } else { 0 };
            v.ids[i].store(id, Ordering::Relaxed);
            if i < e.snap.n {
                for j in 0..6 {
                    v.eff[i * 6 + j].store(e.eff[i][j], Ordering::Relaxed);
                }
                v.lvl[i].store(e.lvl[i], Ordering::Relaxed);
                v.hurt[i].store(e.hurt(i), Ordering::Relaxed);
            }
        }
        for k in 0..5 {
            v.modv[k].store(e.modv[k], Ordering::Relaxed);
        }
        v.beat.store(beat.to_bits(), Ordering::Relaxed);
        v.ab.store(e.ab, Ordering::Relaxed);
        v.filling.store(e.filling, Ordering::Relaxed);
        v.step.store(e.step_i, Ordering::Relaxed);
        v.ver.store(e.snap.ver, Ordering::Relaxed);
        v.tempo.store(tempo as f32, Ordering::Relaxed);
        v.playing.store(playing, Ordering::Relaxed);
        v.mpos[0].store(e.mpos[0], Ordering::Relaxed);
        v.mpos[1].store(e.mpos[1], Ordering::Relaxed);
        v.sw_on.store(e.sw_on, Ordering::Relaxed);
        if let Some(sp) = e.vis_spiral() {
            for k in 0..spiral::NH {
                v.d_hits[k].store(sp.hits[k].to_bits(), Ordering::Relaxed);
                v.d_hlv[k].store(sp.hit_lv[k], Ordering::Relaxed);
            }
            for k in 0..3 {
                v.d_glow[k].store(sp.glow[k], Ordering::Relaxed);
            }
            v.d_lv.store(sp.out_lv, Ordering::Relaxed);
        }
        for k in 0..WAVE {
            v.wave_in[k].store(e.wave_in[k], Ordering::Relaxed);
            v.wave_out[k].store(e.wave_out[k], Ordering::Relaxed);
        }
        if let Some(i) = e.snap.idx(e.snap.sel) {
            if let Some(pr) = e.proc_of(i) {
                for k in 0..16 {
                    v.bands[k].store(pr.smear.bands[k], Ordering::Relaxed);
                }
            }
        }
        ProcessStatus::Normal
    }
}

/// how many host parameters there are (for Vis)
static NHOST: AtomicUsize = AtomicUsize::new(0);

impl DvdLayer {
    /// host parameters that moved go into the engine right away and into the
    /// State as soon as the window is not writing it
    fn host_sync(&mut self) {
        let ab = self.engine.ab;
        let h = &self.params.host;
        for i in 0..h.ps.len() {
            let v = h.ps[i].plain();
            if v != self.hlast[i] {
                self.hlast[i] = v;
                host::set(&mut self.engine.snap, &h.ds[i], ab, v);
                if let Some(a) = self.vis.hv.get(i) {
                    a.store(v, Ordering::Relaxed);
                    self.vis.hgen[i].fetch_add(1, Ordering::Release);
                }
                self.hpend[i] = true;
                self.hany = true;
            }
        }
        if self.hany {
            if let Ok(mut g) = self.params.state.try_write() {
                for i in 0..h.ps.len() {
                    if self.hpend[i] {
                        host::set(&mut *g, &h.ds[i], ab, self.hlast[i]);
                        self.hpend[i] = false;
                    }
                }
                self.hany = false;
            }
        }
    }
}

/// A small loop for the standalone screenshots: kick, snare, hats and a
/// stab, so every layer has something to chew on.
pub fn demo_beat(beat: f64, _tempo: f64, sr: f32) -> [f32; 2] {
    let _ = sr;
    let b = beat.rem_euclid(4.0);
    let st = beat.rem_euclid(0.25) as f32; // position in the 1/16
    let six = (beat * 4.0).floor() as i64;
    let mut s = 0.0f32;
    // kick on 1 and the "and" of 3
    for k in [0.0, 2.5] {
        let d = (b - k) as f32;
        if (0.0..0.5).contains(&d) {
            let t = d * 0.5;
            s += (std::f32::consts::TAU * (50.0 * t + 90.0 * (1.0 - (-t * 30.0).exp()) / 30.0)).sin() * (-t * 9.0).exp() * 0.8;
        }
    }
    // snare on 2 and 4
    for k in [1.0, 3.0] {
        let d = (b - k) as f32;
        if (0.0..0.4).contains(&d) {
            let n = state::hash((beat * 9600.0) as i64, 1, 2) * 2.0 - 1.0;
            s += (n * 0.5 + (std::f32::consts::TAU * 190.0 * d).sin() * 0.3) * (-d * 18.0).exp() * 0.6;
        }
    }
    // hats on the 1/16
    let n = state::hash((beat * 24000.0) as i64, 7, 3) * 2.0 - 1.0;
    s += n * (-st * 60.0).exp() * if six % 2 == 1 { 0.18 } else { 0.08 };
    // a stab every bar on the "e" of 1 and on 3
    for (k, f0) in [(0.25, 220.0), (2.0, 196.0)] {
        let d = (b - k) as f32;
        if (0.0..0.6).contains(&d) {
            let env = (-d * 6.0).exp();
            let mut v = 0.0;
            for (m, h) in [1.0f32, 1.19, 1.5, 2.0].iter().enumerate() {
                v += ((std::f32::consts::TAU * f0 * h * d * 2.0) % std::f32::consts::TAU / std::f32::consts::PI - 1.0) * 0.12 / (m as f32 + 1.0).sqrt();
            }
            s += v * env;
        }
    }
    [s, s * 0.96]
}

impl ClapPlugin for DvdLayer {
    #[cfg(not(feature = "next"))]
    const CLAP_ID: &'static str = "audio.dvd.dvd-layer";
    #[cfg(feature = "next")]
    const CLAP_ID: &'static str = "audio.dvd.dvd-layer-next";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Delay-centred layer toy: disc delay, filters, spectral delay, pitch loops, glitch repeats, burn, phase");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo, ClapFeature::Delay, ClapFeature::Filter, ClapFeature::Glitch, ClapFeature::Distortion];
}

impl Vst3Plugin for DvdLayer {
    #[cfg(not(feature = "next"))]
    const VST3_CLASS_ID: [u8; 16] = *b"dvdlayer.disc.01";
    #[cfg(feature = "next")]
    const VST3_CLASS_ID: [u8; 16] = *b"dvdlayer.next.01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Delay, Vst3SubCategory::Filter, Vst3SubCategory::Stereo];
}

nih_export_clap!(DvdLayer);
nih_export_vst3!(DvdLayer);
