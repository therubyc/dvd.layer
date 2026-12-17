# dvd.layer

A delay toy made of stacked layers. Each layer is one effect (delay, filter,
spectral delay, pitch loop, glitch, burn, phase). Layers stack on top of each
other in up to three parallel stacks, and their output levels interfere with
each other like Permut8 bit operations. Every bar can play the A or the B side
of the sound (call and response), and a fill breaks things up at the end of a
phrase.

Part of the DVD release. Sister of dvd.fx, dvd.read and dvd.vox. Rust +
[nih-plug](https://github.com/robbert-vdh/nih-plug). Formats: VST3 and CLAP,
Windows x64 (Linux/macOS build from source). No latency except SMEAR (spectral,
about 23 ms at 44.1 kHz, not reported to the host).

## Install the VST3 on macOS

1. Quit your DAW and unzip the macOS download. In Finder, press **Shift–Command–G** (Go to Folder), paste `~/Library/Audio/Plug-Ins/VST3`, and press Return. If `VST3` does not exist yet, run `mkdir -p "$HOME/Library/Audio/Plug-Ins/VST3"` in Terminal and try again.
2. Copy the whole `dvd.layer.vst3` bundle into `VST3`.
3. If macOS blocks your trusted dvd.layer build, open **Terminal** and run these commands on the installed copy. `xattr` removes the download quarantine from that bundle, and `codesign` gives it a local ad-hoc signature.

   ```sh
   plugin="$HOME/Library/Audio/Plug-Ins/VST3/dvd.layer.vst3"
   xattr -dr com.apple.quarantine "$plugin"
   codesign --force --sign - "$plugin"
   codesign --verify --deep --verbose "$plugin"
   ```

   If `xattr` reports that `com.apple.quarantine` is missing, continue with `codesign`.
4. Open your DAW and rescan plug-ins if needed. In Ableton Live, enable **VST3 System Folders** in **Settings → Plug-Ins**.

The path with `~` is for your account. The shared VST3 folder is `/Library/Audio/Plug-Ins/VST3`. If you installed there, use the shared path in the `plugin` line. Changes there can require administrator privileges.

**Pin the folder for next time.** In Finder, press **Shift–Command–G** and open `~/Library/Audio/Plug-Ins`. Drag the `VST3` folder from the window into **Favorites** in the left sidebar. [Apple’s Finder sidebar guide](https://support.apple.com/en-euro/guide/mac-help/mchl83c9e8b8/mac)

## Layers

| Layer | Modes | Values | What it is |
|---|---|---|---|
| DISC | CLEAN, DIGI, DIRTY, SEEK | TIME, FEEDBACK, WOBBLE, WEAR, SPREAD, TONE | the delay. synced or free time, SEEK glides to new times |
| PIT | LP, BP, COMB, HOLLOW | FREQ, RES, DEPTH, DRIFT, DRIVE, MIX | multimode filter, envelope depth, slow drift |
| SMEAR | BINS, BLUR, SHIFT | TILT, SPREAD, FREEZE, FEEDBACK, BINS, SHIFT | spectral delay: every band arrives at its own time |
| LOOP | UP, DOWN, OTP, STEP | PITCH, LENGTH, JITTER, DIR, FADE, GRAIN | grabs a beat-locked slice and re-reads it pitched |
| SCRAMBLE | STUTTER, SWAP, XOR, HOLD | SLICE, CHANCE, REPEATS, SPREAD, PITCH, GATE | beat slices repeat, swap, xor into each other or hold |
| BURN | FOLD, 1-BIT, SP, CLIP | DRIVE, BITS, RATE, NOISE, TONE, MIX | overburned data: fold, 1-bit, sampler grit, clip |
| PHASE | PHASER, FLANGE, BARBER, WOBBLE | RATE, DEPTH, STAGES, FEEDBACK, SPREAD, CENTER | phaser and flanger, barber pole never stops rising |
| GRAB | HIT, BEAT, LOUD | SIZE, RATE, RANDOM, PITCH, DECAY, MIX | catches a hit and plays it on 16 steps, with ratchets |

Every layer has an A and a B side: its own mode and six values for each.

**The DISC rule.** Layers inside a stack run bottom to top. A DISC layer puts
everything stacked above it inside its echo loop, so every repeat goes through
those layers again (a PIT above a DISC makes each repeat darker, a LOOP above
it makes each repeat climb). Stacks run in parallel and are mixed at the end.

**Interference.** A link takes the output level of one layer and changes a value
of another one, like Permut8:

| Op | What happens |
|---|---|
| `+` | the louder the source, the higher the value |
| `×` | the source scales the value: quiet pulls it down, loud pushes it up |
| `AND` | value and level as 4-bit numbers: only bits that are on in both stay (the value gets holes) |
| `XOR` | wherever the source has a bit on, that bit of the value flips (the value jumps around) |

The INTERFERENCE strip shows each link live: the source LEVEL, the value, and the
RESULT (as bars for + and ×, as four bits for AND and XOR), plus one sentence that
says what is happening. In the overview every link is a thick cable with packets
running from source to target and a tag like `XOR TIME`; click a tag to open the
target. DEPTH on the top bar scales all links, and a fill pushes them further.

**Mods.** Each value can take one source: LFO 1, LFO 2, STEP (16 steps), FOLLOW
(input envelope) or DICE (random per beat). Click a matrix cell to cycle
50% / 100% / -50% / off. The LINKS row of the matrix adds a link to that value
(+, then ×, AND, XOR, off). Every display says what moves it (`LFO1`, `L3 XOR`),
and hovering a source draws a cable to the values it moves. All rates sync to
the host tempo.

## New in 0.5.2: GRAB and LOOP play on the grid

Measured with `examples/behave.rs` (fixed test sounds at 126 BPM, see the comment
at the top of that file). Projects from 0.1.3 keep the old LOOP bit for bit.

- **LOOP** slices now start on the grid (JITTER and REACH move them by whole
  1/16 steps), the slice before crossfades out instead of leaving a 4 ms hole,
  and the first hit of a slice keeps its attack. Replayed clicks on the 1/16
  grid: 0 % before, 100 % now. Presets with a LOOP sound a little different.
- **LOOP HOLD** (ADVANCED, host param "Extra 3"): one grab replays for 2, 4, 8
  or 16 slices, so a loop really loops. OFF = a new grab every slice (as before).
- **GRAB** listens for hits below about 1.5 kHz, so it stops catching hi-hats
  (45 % of the strikes before, 0 % now), finds where a hit really starts (up to
  10 ms back), no longer triggers twice inside one long kick, and works the same
  on quiet tracks (-24 dB) as on loud ones.
- **GRAB LOCK** (ADVANCED, next to GRABS, host param "Extra 1"): keep one hit for
  a bar or two bars instead of taking the latest hit on every step.

## New in 0.5.1: tamer resonance, LAYER MIX, 50 new presets

- **Resonance**: RES on PIT and on the global FILTER rises slower and stops well
  before the filter whistles by itself; the peak is trimmed a little. Projects
  from 0.1.3 keep the old curve. Projects from 0.2 to 0.5.0 with a PIT or FILTER
  sound a bit tamer where RES was high.
- **LAYER MIX**: every layer has a MIX slider on its title band (also on the
  ADVANCED pages). 100 = as before, 0 = the layer steps aside. A disc keeps the
  dry sound and only its echoes get quieter. Host parameter "N-N Mix" (id `sNNmix`).
- **Presets**: 79 now, about eight more for each category (delay, motion, space,
  glitch, destroy, grab), some using the ADVANCED extras and LAYER MIX.

## New in 0.5.0: ADVANCED for every layer

Every layer type now has its ADVANCED page (the big red button on the layer's band).
All pages share one layout: the artwork you play in, the modes as picture chips,
the extras that only live here, and the six values as drag tiles. All extras start
at 0, and at 0 a layer sounds exactly as before (null test: every preset,
bit-identical to 0.4.2).

- **? HOW IT WORKS** (title band of every ADVANCED page): a card explains the
  principle in four numbered steps, and the same numbers sit on the artwork and
  on the controls that change that step. On the spiral disc one hit is traced in
  slow motion: it is burned in at IN, rides the spiral and stops at every laser
  that reads it, while a playhead runs through the ECHOES.
- **SCRAMBLE**: the 16 slices of this cycle as data blocks (live, stutter, swap,
  xor, hold, gate). Paint your own 16 steps; PATTERN slides from the dice to your
  pattern. KEEP DICE copies what the dice just did. REVERSE: scrambled slices
  play backwards.
- **LOOP**: the past as a track with the grabbed slice and the read head, the
  notes of the next 8 slices. Paint 8 notes (semitones); NOTES slides from the
  mode to your notes. REACH grabs the slice up to two beats further back.
- **BURN**: the burn curve big (the mode, your curve, what you hear), a sine
  through it. Draw your own curve (or SOFT, HARD, FOLD, STAIRS, BREAK); OWN CURVE
  blends it in. PRE CUT takes the lows out before the burn.
- **PHASE**: the notches over the spectrum (left black, right red) and the sweep
  over time. SHAPE: SINE, TRIANGLE, DICE, STEPS. SYNC: FREE or locked to the bar
  (4 BAR .. 1/8).
- **SMEAR**: the 16 bands as bars, as long as they are late. Draw each band's
  delay; DRAWN blends from TILT/SPREAD to yours. Click a band's name to freeze
  just that band.
- **CLASSIC DISC**: the disc with its laser and the echoes left and right.
  GLIDE (your own glide time), DIGI GRIT (fewer bits, lower rate in DIGI), PING
  (every repeat jumps sides).
- Painting a pattern turns its slider up, so you hear it right away.
- The extras are host parameters too: `1-1 Extra 1..4` .. `3-4 Extra 1..4`, in the
  order of the page (SCRAMBLE: PATTERN, REVERSE · LOOP: NOTES, REACH · BURN: OWN
  CURVE, PRE CUT · PHASE: SHAPE, SYNC · SMEAR: DRAWN · CLASSIC: GLIDE, DIGI GRIT, PING).

## New in 0.4.1: tame feedback

- **LOOP GUARD.** Layers inside a disc's echo loop (a resonant PIT, DRIVE, a VOWEL or LADDER peak) colour the echo but can no longer make it louder turn after turn. Before, a PIT above a DISC ran away even at FEEDBACK 50.
- **RING** no longer howls by itself: what goes round again may not be louder than what went in.
- Projects saved with 0.1.3 sound exactly as before (the guard stays off for their CLASSIC discs). Intended howl (FEEDBACK past 85 on a SPIRAL disc, past 95 on a CLASSIC one) is still there.
- **BANDS** shows LOW / MID / HIGH with the crossover big on top of each stack instead of under the discs; RING's return is labelled bigger.
- `examples/runaway.rs`: stress test (presets x routes, DISC + PIT in all modes): input stops after 8 bars, the tail must die.

## New in 0.4.0: GRAB

- **GRAB**, the eighth layer: it catches a hit and plays it back on **16 steps**. Every step is a rest, one hit, or a **ratchet** of 2, 3 or 4. Put it above a DISC and the ratchets fall into the echo.
- Three ways to grab: **HIT** (every new hit that matters, a live hit on the step plays itself first), **BEAT** (the beat before, on the grid: pads and drones work too), **LOUD** (keeps the loudest hit of the last bars: one sound, repeated, like a stuck disc).
- Values: SIZE (clicks to gapless), RATE (1/8, 1/16, 1/16T, 1/32), **RANDOM** (a slider from your pattern to the dice), PITCH (every repeat climbs or falls), DECAY, MIX.
- **GRAB ADVANCED**: the 16 steps big. Click a box for 1 to 4 strikes, drag to paint, CLEAR / FOUR / ROLLS / DICE ▸ PATTERN / shift. Under each step: what really plays this round (a red dot = the dice took it). The disc shows the 16 steps as sectors under the laser.
- 12 new presets in the new category **GRAB**.
- Old projects sound as before (null tested against 0.1.3, 0.1.5 and 0.2.0 states).

## New in 0.3.1

- **Every DISC layer is CLASSIC or SPIRAL**, switched right on its disc. CLASSIC is the first delay with its modes CLEAN, DIGI, DIRTY and SEEK; SPIRAL is the disc with three lasers. Character and time are carried over when you switch.
- **ADVANCED** is a big red button on the disc (SPIRAL discs and PIT layers), and only one way to look at it: the normal view stays.
- The ADVANCED disc wears the same coating as the main window, moving with the values.
- **FEEDBACK** (the old TURNS) goes past 100: the loop builds up and howls into the disc's saturation, like a tape echo. Up to 85 nothing changed.

## New in 0.3.0: the filter

- **FILTER** in the overview title bar: one filter for the whole sound. **PRE** (before everything), **LOOP** (inside every disc's echo loop: each repeat passes it again, so it sings, thins out or talks more every turn) or **POST** (after everything). FREQ is the automatable host parameter "Filter Freq". Off in old projects.
- Four new filter characters, for the FILTER and for PIT layers: **HP**, **LADDER** (fat, resonant, whistles past RES 90), **VOWEL** (FREQ walks A E I O U), **MORPH** (LP > BP > HP, moved by DEPTH and DRIFT). LP, BP, COMB and HOLLOW sound exactly as before.
- **FILTER laser** for the disc: every turn the echo goes one step further through a singing filter (CHANGE: darker, a band, or thinner).
- **Filter ADVANCED** (EDIT on the FILTER, ADVANCED on a PIT layer): a cut through the disc whose outline is the real filter curve. Drag the red peak (FREQ across, RES up). The laser shows where the filter is right now, DRIVE glows where it hits, DRIFT leaves a trail. Below: the eight characters, the six values as pictures, and where the filter sits.
- The mode tray slides when a layer has more than five modes.

## New in 0.2.3

- Projects from 0.1.3: DEPTH past 70 no longer cracks their discs (0.1.3 did not), so they also sound the same with DEPTH high. Loading a preset turns the cracks back on.

## New in 0.2.2

- **Projects from 0.1.3 and older sound exactly as before.** 0.1.4 gave the link numbers of ×, AND and XOR to the new audio links, so old links changed their sound. They now load as MULT, AND and XOR, the value links of 0.1.3 (checked sample for sample against 0.1.3, 0.1.5 and 0.2.0 states).
- An old DISC layer (from before 0.2) shows its old modes CLEAN, DIGI, DIRTY, SEEK again.
- **dvd.layer next**: a second Windows zip with its own name and plugin IDs. It installs next to the normal dvd.layer, so an older version can stay in your projects.

## New in 0.2.1

The spiral is now the DISC layer: every DISC in the stacks runs the new disc with three lasers, and
whatever is stacked above it sits inside its echo loop. Its mode is the disc type. TIME is the turn length.
ADVANCED (in the DISC title band) opens the disc full size: the disc reacts to every setting
(AGE crumbles the outer windings, WOW makes it wobble, TONE is the shine, SWING moves the lasers,
every laser leaves its own trace on the track), and all controls are instrument displays you drag,
with the number and a meter for how hard it is set. Hover a control and its part of the disc lights up red.
Sessions from 0.1.x keep the old delay.

## New in 0.2.0 (preview)

THE DISC: the delay is now a spinning disc with a spiral track, on its own page (DISC | LAYERS tabs).
What you play is burned on the inside and wanders outward one winding per turn (one repeat).
Three lasers sit on the track; every echo that passes one is read and changed:
CLEAN, WORN, SCRATCH (sticks at one spot of the turn), PITCH (an interval per pass), REVERSE, SMEAR.
Disc types CD-R, DVD, MINIDISC, SCRATCHED, BURNT decide how a turn ages the echo (AGE, WOW, TONE).
GROOVE: SWING, FEEL (early/late per turn, it adds up), L/R (SAME, PING, OFFSET, 3/4).
10 disc presets. The layers still play, before the disc. Sessions from 0.1.x load with the disc off.

## New in 0.1.5

- **Interference, more musical.** FOLLOW (bends a value), RING (ring mod), DUCK (sidechain pump), BITS (a crush that breathes with the source), BEND (the source's swells bend the pitch like slow tape), VOCODE (the source's sound colour printed onto the target, 8 bands), CATCH (on every hit of the source the target sticks and stutters in time). AND / XOR are gone (BITS replaces them).
- **MORPH is visible:** values the pad moves carry a red MORPH tag, the pad says ON / OFF and snaps to the middle.

## New in 0.1.4

- **Interference works on the audio.** FOLLOW (the old +) still bends a value by loudness. RING: the source becomes the carrier of a ring mod. AND / XOR: the 16 bits of both signals are combined, sample by sample (gated crunch / digital noise that follows the source). READ: the source audio moves where the target's laser reads (scratches, pitch warble, Permut8 style).
- **ROUTE** in the overview title: PARALLEL, SERIAL (1 → 2 → 3), RING (serial, the end feeds the start an 1/8 later), BANDS (low / mid / high per stack), SWITCH (the input jumps to the next stack every beat, tails ring on).
- **MIX** knob and **BYPASS** (host bypass, glides) at the right of the overview.
- **DEPTH past 70 breaks the discs**: they stick, skip back and drop out (crossfaded), and you see cracks and missing pieces.
- **ARRANGE**: the top bar shows the next eight bars, A / B per bar and the fills as red tails. Click it for the big schematic, the A / B forms and when fills come.
- **MORPH** pad: the middle is your sound, three random corners and a CRAZY corner. Your moves are recorded all the time; 2 BAR / 4 BAR loops them, SHAPE runs a circle, eight, zigzag or random walk. ⚄ CORNERS rolls new corners. Morph X / Y are automatable.
- **EDIT MODS** opens the mod sources big: LFO shapes, rate and phase, 16 paintable steps with LENGTH, FOLLOW sensitivity and fall, DICE rate and glide.

## New in 0.1.3

- The row under the overview has three boxes: LAYER (each type as a tiny display),
  MODE (a disc changer: the chosen mode's disc pops up and spins) and INTERFERENCE.
- INTERFERENCE shows the links of this disc in one line each; click it for the
  detail view: all discs side by side with numbered arcs, and one lane per link
  over a bar (source loudness, the value you set, what it becomes, the bits for
  AND / XOR or the push for + / ×), the operation big, amount to drag.
- Mods like Serum: drag a source's grip onto a value; the red range under the
  display is the amount (drag it, also negative). Chips next to each source show
  where it goes: drag = amount, double click = remove.
- RE-BURN A / B have a burning-disc symbol (A the whole disc, B the outer ring).

## New in 0.1.1

- Clicks fixed: the delay's soft clipper jumped at 0.6 (CLEAN, DIGI, SEEK and the
  phaser feedback), DIGI time changes now crossfade instead of a fast glide,
  CLEAN crossfades big time jumps, SCRAMBLE slices fade at their edges, flanger
  voices and phaser stages morph instead of switching, mod and link steps glide
  over about 3 ms. `cargo run --release --example clicks` measures all of it.
- Big LAYER and MODE tiles, the mode icon next to the type name.
- Interference and mods made readable (see above).

## The window

640x410 pixel grid at 2x, Debian-installer colours, like the other dvd plugins.

- Top bar: presets (16, in 5 groups), A / B and the bar pattern (which bar plays
  which side), RE-BURN A or B (new random values for the selected layer), FILL
  (hold or every 1/2/4/8 bars), DEPTH.
- Stage: the stacks. Click a layer to select it, × removes it, the ghosts add
  one. Arcs are interference links.
- Big disc: the selected layer, seen from the side, close up or from the top.
- Settings: the real waveform of one bar going in and out of the selected layer,
  the red band is what the layer changes. Six displays, drag up/down (shift =
  fine, double click = middle). Click TIME on DISC to switch SYNC / MS.
- Bottom line: what you are hovering.

Host parameters: Depth, Response B, Fill (hold), Mix, Output, Bypass, Morph X/Y,
Filter Freq, and since 0.4.2 every other value of the window, so all of it can
be MIDI mapped and automated (in Ableton: Configure, then touch the value in the
window, or MIDI Map on the device):

- **Layer slots** `1-1` .. `3-4`: stack 1..3, position 1..4 counted from the
  bottom. Whatever layer sits there: `Knob 1..6` (the six displays, in the order
  of the window: on a SMEAR `Knob 4` is FEEDBACK, on a DISC `Knob 2`), `Mode`,
  `Mod 1..6` (mod amount per value), and for a DISC with ADVANCED `Disc Swing`,
  `Disc Feel`, `Disc Stereo`, `Laser 1..3 Pos / Kind / Level / Amount`, and
  since 0.5.0 `Extra 1..4` (the extras of the layer's ADVANCED page).
  A knob edits the side that plays right now (A or B), like the window.
- **Global**: Filter On / Position / Mode / Res / Depth / Drift / Drive / Mix,
  Route, Fill Every, A/B Pattern, LFO1/2 Rate / Shape / Phase, Step Rate / Length,
  Follow Gain / Release, Dice Rate / Glide, Interference 1..12 Amount.

The project keeps its own values: a host parameter only acts when it moves, so
old projects load exactly as before. The layers and links are saved with the
project.

## Build

    cargo xtask bundle dvd_layer --release                                   # this machine
    cargo xtask bundle dvd_layer --release --target x86_64-pc-windows-gnu    # Windows from Linux (mingw)
    ./release.sh                                                             # Windows zips into the project folder

Offline checks: `cargo run --release --example render -- outdir [in.wav]`
renders all presets for 8 bars (B from bar 5), `--example check` runs every
layer and mode alone.

## License

GPL-3.0-or-later. Fonts: see FONTS.txt (SIL OFL).
