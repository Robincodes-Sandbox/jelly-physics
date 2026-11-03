//! `jp live [geometry scale] [--px <pixel size, m>]`: the scaled dam break in a window on the GPU solver, drawn from
//! the particle buffer.
//! Drag to pour water; right-drag or shift-drag to push it; space pauses, R resets, Esc quits.
//!
//! `--check <dir>` drives the pointer from a script instead (a pour sweeping across, then a push through the
//! water), prints a line of numbers each second, writes stills into `dir` and quits after six seconds.

use jp_gpu::{Input, Live};
use jp_harness::{media, run};
use jp_render::Image;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// A world pixel of 6 mm: at scale 4 the tank is about 2.3 m tall, so a fall across the screen takes the 0.7 s a
/// hand expects. At the 0.1 m of the films it is 38 m and everything reads as slow motion.
const DEFAULT_PIXEL_M: f32 = 0.006;

/// Room for poured particles beyond the scene's own.
const POUR_CAPACITY: u32 = 2_000_000;

struct App {
    scale: String,
    px: f32,
    window: Option<Arc<Window>>,
    live: Option<Live>,
    input: Input,
    left: bool,
    right: bool,
    shift: bool,
    error: Option<String>,
    shown: Instant,
    frames: u32,
    check: Option<PathBuf>,
    tick: u32,
    started: Instant,
}

/// Ticks at which `--check` writes a still: 0.9, 2.5, 4.2 and 6 s.
const STILLS: [u32; 4] = [54, 150, 252, 360];

/// The scripted pointer at tick `t` on a surface of `w` by `h`: pour sweeping from 30% to 70% across the upper
/// part from 1 s to 3 s, then a fast push from right to left low in the tank from 3.5 s to 4.5 s.
fn script(t: u32, w: f32, h: f32) -> Input {
    let s = t as f32 / 60.0;
    if (1.0..3.0).contains(&s) {
        let f = (s - 1.0) / 2.0;
        return Input { x: w * (0.3 + 0.4 * f), y: h * 0.3, pour: true, push: false, width_px: 0, rows: None, material: 0, ..Input::default() };
    }
    if (3.5..4.5).contains(&s) {
        let f = s - 3.5;
        return Input { x: w * (0.85 - 0.5 * f), y: h * 0.75, pour: false, push: true, width_px: 0, rows: None, material: 0, ..Input::default() };
    }
    Input { x: w * 0.5, y: h * 0.5, ..Input::default() }
}

impl App {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        // A scripted check opens behind whatever is in front and never takes focus.
        let attrs = Window::default_attributes().with_title("jp live").with_inner_size(LogicalSize::new(1440.0, 640.0)).with_active(self.check.is_none());
        let window = Arc::new(el.create_window(attrs).map_err(|e| format!("{e}"))?);
        let (_, _, mut sim, sc) = crate::bench_scene(&[self.scale.clone(), "1".into()], self.px)?;
        sim.advance_with(&run::commands_at(&sc, 0), |_, _, _, _| Ok::<_, String>(Default::default()))?;
        let size = window.inner_size();
        let mut live = Live::new(window.clone(), size.width, size.height, &sim.world, &sim.table, &sim.settings, POUR_CAPACITY)?;
        live.show(&jp_harness::look::gpu_look(&sim, sc.view));
        self.live = Some(live);
        self.window = Some(window);
        Ok(())
    }

    fn fail(&mut self, el: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        el.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.open(el)
        {
            self.fail(el, e);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(live), Some(window)) = (self.live.as_mut(), self.window.as_ref()) else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => live.resize(s.width, s.height),
            WindowEvent::CursorMoved { position, .. } => (self.input.x, self.input.y) = (position.x as f32, position.y as f32),
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
            WindowEvent::MouseInput { state, button, .. } => match button {
                MouseButton::Left => self.left = state == ElementState::Pressed,
                MouseButton::Right => self.right = state == ElementState::Pressed,
                _ => {}
            },
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => match logical_key {
                Key::Named(NamedKey::Space) => live.paused = !live.paused,
                Key::Named(NamedKey::Escape) => el.exit(),
                Key::Character(c) if c.eq_ignore_ascii_case("r") => live.reset(),
                _ => {}
            },
            WindowEvent::RedrawRequested => {
                self.input.pour = self.left && !self.shift;
                self.input.push = self.right || (self.left && self.shift);
                let size = window.inner_size();
                let input = if self.check.is_some() { script(self.tick, size.width as f32, size.height as f32) } else { self.input };
                if let Err(e) = live.frame(1.0 / 60.0, input) {
                    self.fail(el, e);
                    return;
                }
                self.tick += 1;
                self.frames += 1;
                if let Some(dir) = self.check.clone() {
                    if self.tick.is_multiple_of(60) {
                        let ms = 1000.0 * self.started.elapsed().as_secs_f64() / 60.0;
                        self.started = Instant::now();
                        println!(
                            "t {:.0} s particles {} substeps {} max speed {:.2} m/s frame over the last second {ms:.1} ms",
                            f64::from(self.tick) / 60.0,
                            live.matter.particles(),
                            live.substeps,
                            live.vmax
                        );
                    }
                    if STILLS.contains(&self.tick) {
                        let r = live.capture().and_then(|(w, h, rgba)| {
                            media::png(&dir.join(format!("live-{:03}.png", self.tick)), &Image { w: w as usize, h: h as usize, rgba }, 1)
                        });
                        if let Err(e) = r {
                            self.fail(el, e);
                            return;
                        }
                    }
                    if self.tick >= STILLS[STILLS.len() - 1] {
                        el.exit();
                    }
                }
                let dt = self.shown.elapsed().as_secs_f64();
                if dt >= 0.5 {
                    let paused = if live.paused { "  paused" } else { "" };
                    window.set_title(&format!(
                        "jp live  {} particles  {:.1} ms a frame  {}{paused}",
                        live.matter.particles(),
                        1000.0 * dt / f64::from(self.frames),
                        live.matter.adapter
                    ));
                    (self.shown, self.frames) = (Instant::now(), 0);
                }
                window.request_redraw();
            }
            _ => {}
        }
    }
}

pub fn run(a: &[String]) -> Result<ExitCode, String> {
    let check = a.iter().position(|x| x == "--check").map(|i| a.get(i + 1).map(PathBuf::from).ok_or("--check needs a directory")).transpose()?;
    let px = match a.iter().position(|x| x == "--px") {
        Some(i) => a.get(i + 1).ok_or("--px needs a size in metres")?.parse().map_err(|e| format!("--px: {e}"))?,
        None => DEFAULT_PIXEL_M,
    };
    let scale = a.first().filter(|x| !x.starts_with("--")).cloned().unwrap_or_else(|| "4".into());
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "macos")]
    if check.is_some() {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory).with_activate_ignoring_other_apps(false);
    }
    let el = builder.build().map_err(|e| format!("{e}"))?;
    let mut app = App {
        scale,
        px,
        window: None,
        live: None,
        input: Input::default(),
        left: false,
        right: false,
        shift: false,
        error: None,
        shown: Instant::now(),
        frames: 0,
        check,
        tick: 0,
        started: Instant::now(),
    };
    el.run_app(&mut app).map_err(|e| format!("{e}"))?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(ExitCode::SUCCESS),
    }
}
