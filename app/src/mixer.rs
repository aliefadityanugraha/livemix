//! Audio mixing, metering, monitoring and the mixer panel.
use super::*;

/// The reader that feeds the Master meter, the loudness meter and the limiter reduction display.
pub(crate) const SITE_METER: u8 = 1;

fn input_bus(input: &Input, bus: usize) -> bool {
    match bus {
        0 => input.bus_m,
        1 => input.bus_a,
        2 => input.bus_b,
        _ => input.extra_buses.get(bus - 3).copied().unwrap_or(false),
    }
}

pub(crate) fn input_bus_mask(input: &Input) -> u8 {
    (0..8)
        .filter(|&bus| input_bus(input, bus))
        .fold(0, |mask, bus| mask | (1 << bus))
}

pub(crate) fn mix_selected_buses<'a>(
    inputs: impl IntoIterator<
        Item = (
            &'a media::Shared,
            bool,
            f32,
            f32,
            u8,
            &'a [Option<audio::ChannelMatrix>; 4],
        ),
    >,
    mask: u8,
    master_gain: f32,
    at: Instant,
    frames: usize,
) -> audio::Packet {
    audio::mix_routed(
        inputs
            .into_iter()
            .flat_map(|(source, file, gain, delay, buses, routes)| {
                (0..8)
                    .filter(move |&bus| mask & buses & (1 << bus) != 0)
                    .map(move |bus| {
                        let matrix = if source
                            .audio_channels
                            .load(std::sync::atomic::Ordering::Relaxed)
                            > 0
                        {
                            routes.get(bus).filter(|_| bus < 3).and_then(Option::as_ref)
                        } else {
                            None
                        };
                        let gain = gain * if bus == 0 { master_gain } else { 1.0 };
                        (source, file, gain, delay, matrix)
                    })
            }),
        at,
        frames,
    )
}

impl App {
    pub(crate) fn audio_input(
        &self,
        input: &Input,
    ) -> Option<(&Arc<media::Shared>, bool, f32, f32)> {
        let (original, delay) = match input.kind {
            Kind::VideoDelay {
                source: Some(source),
                seconds,
                ..
            } => (self.s.input(source)?, seconds),
            _ => (input, 0.0),
        };
        let source = self.media.get(&original.id)?.shared.as_ref()?;
        let file = matches!(
            original.kind,
            Kind::VideoFile { .. }
                | Kind::AudioFile { .. }
                | Kind::VideoList { .. }
                | Kind::Replay { .. }
        );
        let gain = if input.audio_on {
            audio::fader_gain(input.volume)
        } else {
            0.0
        };
        Some((source, file, gain, delay))
    }

    /// Peak level of every audio input, kept for the mixer strips and the Input Settings meter.
    pub(crate) fn update_levels(&mut self) {
        let at = Instant::now();
        let levels: Vec<_> = self
            .s
            .inputs
            .iter()
            .filter(|input| input.kind.has_audio())
            .map(|input| {
                (
                    input.id,
                    self.audio_input(input)
                        .map_or([0.0; 2], |(source, file, _, delay)| {
                            audio::delayed_peaks((source, file, 1.0, delay), at)
                        }),
                    if input.audio_on {
                        audio::fader_gain(input.volume)
                    } else {
                        0.0
                    },
                )
            })
            .collect();
        for (id, level, gain) in levels {
            if let Some(input) = self.s.input_mut(id) {
                input.pre_fader_level = level;
                input.level = if input.audio_effects.meter_pre_fader {
                    level
                } else {
                    level.map(|peak| peak * gain)
                };
            }
        }
        self.update_ducking(at);
        self.sync_plugins();
        let wanted: Vec<(u32, String)> = self
            .s
            .inputs
            .iter()
            .filter_map(|input| {
                input
                    .call
                    .as_ref()
                    .filter(|call| call.control && !call.api_key.is_empty())
                    .map(|call| (input.id, call.api_key.clone()))
            })
            .collect();
        crate::video_call::sync(&wanted);
    }

    /// Makes the CLAP plug-ins that are running match the ones the inputs ask for: loads new
    /// ones, drops removed ones, hands each input's sound thread its chain and writes back the
    /// state of plug-ins whose settings changed.
    pub(crate) fn sync_plugins(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        self.clap.poll_scan();
        let wanted: std::collections::HashSet<(u32, u64)> = self
            .s
            .inputs
            .iter()
            .flat_map(|input| input.plugins.iter().map(move |slot| (input.id, slot.uid)))
            .collect();
        self.clap.hosted.retain(|key, _| wanted.contains(key));
        self.clap.failures.retain(|key, _| wanted.contains(key));
        self.clap
            .applied
            .retain(|id, _| self.s.inputs.iter().any(|input| input.id == *id));
        let save_due = self.clap.next_save.is_none_or(|at| Instant::now() >= at);
        let mut saved = false;
        for input in self
            .s
            .inputs
            .iter_mut()
            .filter(|input| input.kind.has_audio() || !input.plugins.is_empty())
        {
            let mut chain = Vec::new();
            for slot in &mut input.plugins {
                let key = (input.id, slot.uid);
                if !self.clap.hosted.contains_key(&key) && !self.clap.failures.contains_key(&key) {
                    match clap::Hosted::open(slot) {
                        Ok(hosted) => {
                            self.clap.hosted.insert(key, hosted);
                        }
                        Err(error) => {
                            self.clap.failures.insert(key, error);
                        }
                    }
                }
                let Some(hosted) = self.clap.hosted.get_mut(&key) else {
                    continue;
                };
                hosted.run.enabled.store(slot.enabled, Relaxed);
                if hosted.requests.rescan.swap(false, Relaxed) {
                    hosted.refresh();
                }
                if save_due && hosted.requests.dirty.swap(false, Relaxed) {
                    if let Some(state) = hosted.save() {
                        slot.state = state;
                        saved = true;
                    }
                }
                chain.push(Arc::clone(&hosted.run));
            }
            let Some(shared) = self
                .media
                .get(&input.id)
                .and_then(|slot| slot.shared.as_ref())
            else {
                continue;
            };
            // The chain and the audio buffer it was given to: an input that is reopened (a new
            // device, URL or restart) gets a new buffer, which has no plug-ins yet.
            let mut signature: Vec<usize> = vec![Arc::as_ptr(shared) as usize];
            signature.extend(chain.iter().map(|run| Arc::as_ptr(run) as usize));
            let nothing = chain.is_empty();
            match self.clap.applied.get(&input.id) {
                Some(applied) if *applied == signature => continue,
                None if nothing => continue,
                _ => {}
            }
            if let Ok(mut buffer) = shared.audio.lock() {
                buffer.set_plugins(chain);
                self.clap.applied.insert(input.id, signature);
            }
        }
        if saved {
            self.clap.next_save = Some(Instant::now() + std::time::Duration::from_secs(1));
        }
    }

    /// Advances every ducked input toward the gain its trigger input calls for. The trigger is
    /// what is audible from the source input (its level after its own fader).
    fn update_ducking(&mut self, now: Instant) {
        let dt = self
            .duck_at
            .map_or(0.0, |previous| {
                now.saturating_duration_since(previous).as_secs_f32()
            })
            .min(0.25);
        self.duck_at = Some(now);
        let audible = |input: &Input| {
            let gain = if input.audio_on {
                audio::fader_gain(input.volume)
            } else {
                0.0
            };
            input.pre_fader_level[0].max(input.pre_fader_level[1]) * gain
        };
        let steps: Vec<(u32, f32, f32, f32)> = self
            .s
            .inputs
            .iter()
            .filter(|input| input.duck_gain != 1.0 || input.audio_effects.duck_enabled)
            .map(|input| {
                let fx = &input.audio_effects;
                let trigger = fx
                    .duck_source
                    .filter(|_| fx.duck_enabled)
                    .and_then(|id| self.s.input(id))
                    .filter(|source| source.id != input.id);
                let target = trigger.map_or(1.0, |source| {
                    crate::master_audio::duck_target(
                        crate::master_audio::gain_to_db(audible(source)),
                        fx.duck_threshold_db,
                        fx.duck_depth_db,
                    )
                });
                (input.id, target, fx.duck_attack_ms, fx.duck_release_ms)
            })
            .collect();
        for (id, target, attack, release) in steps {
            if let Some(input) = self.s.input_mut(id) {
                let gain =
                    crate::master_audio::duck_step(input.duck_gain, target, dt, attack, release);
                input.duck_gain = if (gain - 1.0).abs() < 0.001 && target == 1.0 {
                    1.0
                } else {
                    gain
                };
            }
        }
    }

    pub(crate) fn mix_audio(&self, route: u32, at: Instant, frames: usize) -> audio::Packet {
        self.mix_audio_site(route, 0, at, frames)
    }

    /// `mix_audio` for one of several readers of the same route (the Master meter, a recording...),
    /// each of which has its own limiter state because each reads its own stretch of time.
    pub(crate) fn mix_audio_site(
        &self,
        route: u32,
        site: u8,
        at: Instant,
        frames: usize,
    ) -> audio::Packet {
        if route & !0xff == AUDIO_BUS_ROUTE {
            return mix_selected_buses(
                self.s.inputs.iter().filter_map(|input| {
                    let (source, file, gain, delay) = self.audio_input(input)?;
                    Some((
                        source.as_ref(),
                        file,
                        gain * self.s.automatic_audio_gain(input),
                        delay,
                        input_bus_mask(input),
                        &input.audio_effects.direct_routes,
                    ))
                }),
                route as u8,
                self.master_gain(),
                at,
                frames,
            );
        }
        let master = matches!(route, SRC_OUTPUT | SRC_MV1 | SRC_MV2);
        let selected = match route {
            SRC_PREVIEW => self.s.preview,
            _ => route.checked_sub(1),
        };
        let gain = if master { self.master_gain() } else { 1.0 };
        let cfg = &self.s.cfg;
        let limit = master && cfg.master_limiter;
        audio::mix_routed_with(
            self.s
                .inputs
                .iter()
                .filter(|input| {
                    if master {
                        input.bus_m
                    } else {
                        Some(input.id) == selected
                    }
                })
                .filter_map(|input| {
                    let (source, file, level, delay) = self.audio_input(input)?;
                    let auto = if master {
                        self.s.automatic_audio_gain(input)
                    } else {
                        1.0
                    };
                    let matrix = if master
                        && source
                            .audio_channels
                            .load(std::sync::atomic::Ordering::Relaxed)
                            > 0
                    {
                        input.audio_effects.direct_routes[0].as_ref()
                    } else {
                        None
                    };
                    Some((source.as_ref(), file, level * gain * auto, delay, matrix))
                }),
            at,
            frames,
            |mixed| {
                let mut limiters = self.master_limiters.lock().unwrap();
                if !limit {
                    limiters.remove(&(site, route));
                    return;
                }
                let limiter = limiters.entry((site, route)).or_insert_with(|| {
                    crate::master_audio::Limiter::new(
                        cfg.master_limiter_ceiling_db,
                        cfg.master_limiter_release_ms,
                    )
                });
                limiter.configure(cfg.master_limiter_ceiling_db, cfg.master_limiter_release_ms);
                limiter.process(mixed);
                let reduction = limiter.take_reduction_db();
                if site == SITE_METER {
                    self.limiter_reduction
                        .store(reduction.to_bits(), std::sync::atomic::Ordering::Relaxed);
                }
            },
        )
    }

    pub(crate) fn master_gain(&self) -> f32 {
        let fade = if self.s.ftb_audio {
            1.0 - self.s.ftb_level / FULL
        } else {
            1.0
        };
        if self.s.master_on {
            audio::fader_gain(self.s.master_volume) * fade
        } else {
            0.0
        }
    }

    pub(crate) fn mix_external_audio(
        &self,
        bus: u8,
        delay_ms: u32,
        at: Instant,
        frames: usize,
    ) -> audio::Packet {
        mix_selected_buses(
            self.s.inputs.iter().filter_map(|input| {
                let (source, file, gain, delay) = self.audio_input(input)?;
                Some((
                    source.as_ref(),
                    file,
                    gain * self.s.automatic_audio_gain(input),
                    delay + delay_ms as f32 / 1000.0,
                    input_bus_mask(input),
                    &input.audio_effects.direct_routes,
                ))
            }),
            1 << bus.min(7),
            self.master_gain(),
            at,
            frames,
        )
    }

    pub(crate) fn update_bus_monitors(&mut self) {
        for bus in 0..8 {
            let slot = &mut self.bus_monitors[bus];
            let Some(device) = &self.s.cfg.bus_devices[bus] else {
                *slot = None;
                continue;
            };
            if slot.as_ref().is_none_or(|(current, _)| current != device) {
                *slot = None;
                let result = audio::Monitor::start(device);
                let error = result.as_ref().err().cloned();
                *slot = Some((device.clone(), result));
                if let Some(error) = error {
                    self.s
                        .notice(&format!("{} output: {error}", AUDIO_BUS_NAMES[bus]));
                }
            }
            if let Some((_, Ok(monitor))) = slot {
                if let Some(error) = monitor.error.lock().unwrap().take() {
                    self.s
                        .notice(&format!("{} output: {error}", AUDIO_BUS_NAMES[bus]));
                    continue;
                }
            }
            let Some((_, Ok(monitor))) = &self.bus_monitors[bus] else {
                continue;
            };
            if bus == 0 {
                let cfg = &self.s.cfg;
                *monitor.limiter.lock().unwrap() = cfg
                    .master_limiter
                    .then_some((cfg.master_limiter_ceiling_db, cfg.master_limiter_release_ms));
            }
            let bus_gain = if bus == 0 { self.master_gain() } else { 1.0 };
            let sources = self
                .s
                .inputs
                .iter()
                .filter(|input| input_bus(input, bus))
                .filter_map(|input| {
                    let (source, file, gain, delay) = self.audio_input(input)?;
                    let matrix = if bus < 3
                        && source
                            .audio_channels
                            .load(std::sync::atomic::Ordering::Relaxed)
                            > 0
                    {
                        input.audio_effects.direct_routes[bus]
                    } else {
                        None
                    };
                    Some((
                        source.clone(),
                        file,
                        gain * bus_gain * self.s.automatic_audio_gain(input),
                        delay,
                        matrix,
                    ))
                })
                .collect::<Vec<_>>()
                .into();
            *monitor.sources.lock().unwrap() = sources;
        }
    }

    pub(crate) fn update_audio_monitor(&mut self) {
        if let Some(error) = self.audio_monitor.poll() {
            self.mixer.last_error = Some(error.clone());
            self.s.notice(&format!("Audio monitor: {error}"));
            return;
        }
        let Some(monitor) = self.audio_monitor.active() else {
            return;
        };
        let error = monitor.error.lock().unwrap().take();
        if let Some(error) = error {
            self.audio_monitor.stop();
            self.mixer.last_error = Some(error.clone());
            self.s.notice(&format!("Audio monitor: {error}"));
            return;
        }
        let solo = self
            .s
            .inputs
            .iter()
            .any(|input| input.solo && input.kind.has_audio());
        let bus_gain = if self.mixer.bus == 0 && self.s.cfg.headphones_post_master {
            self.master_gain()
        } else {
            1.0
        };
        // Headphone knob → gain through the fader curve (bl::v → be::e → bg::set_g → cr::set_d).
        let headphones = audio::fader_gain(self.mixer.headphones);
        let sources = self
            .s
            .inputs
            .iter()
            .filter(|input| {
                if solo {
                    return input.solo && input.kind.has_audio();
                }
                input.audio_effects.direct_routes[3].is_some()
                    || input_bus(input, usize::from(self.mixer.bus))
            })
            .filter_map(|input| {
                let (source, file, volume, delay) = self.audio_input(input)?;
                let routes = &input.audio_effects.direct_routes;
                let matrix = if source
                    .audio_channels
                    .load(std::sync::atomic::Ordering::Relaxed)
                    > 0
                {
                    routes[3].or_else(|| {
                        let bus = usize::from(self.mixer.bus);
                        if !solo && bus < 3 {
                            routes[bus]
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                if !solo && matrix.is_none() && !input_bus(input, usize::from(self.mixer.bus)) {
                    return None;
                }
                let gain = if solo {
                    if input.solo_pfl {
                        1.0
                    } else {
                        volume
                    }
                } else {
                    volume * bus_gain * self.s.automatic_audio_gain(input)
                };
                Some((source.clone(), file, gain * headphones, delay, matrix))
            })
            .collect::<Vec<_>>()
            .into();
        *monitor.sources.lock().unwrap() = sources;
    }
}

// ---------------------------------------------------------------- mixer

#[derive(Clone, Copy)]
pub(crate) enum MixerSettings {
    Master,
    Input(u32),
}

pub(crate) struct MixerControls {
    pub(crate) bus: u8,
    pub(crate) headphones: f32,
    pub(crate) statistics: bool,
    pub(crate) settings: Option<MixerSettings>,
    pub(crate) last_error: Option<String>,
}

impl Default for MixerControls {
    fn default() -> Self {
        Self {
            bus: 0,
            headphones: 100.0,
            statistics: false,
            settings: None,
            last_error: None,
        }
    }
}

impl App {
    pub(crate) fn audio_mixer_windows(&mut self, ctx: &egui::Context) {
        if self.mixer.statistics {
            let screen = ctx.screen_rect();
            egui::Window::new(locale::text(ctx, "Audio Engine"))
                .id(egui::Id::new("Audio Engine"))
                .open(&mut self.mixer.statistics)
                .collapsible(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(500.0)
                .max_size([
                    (screen.width() - 32.0).max(360.0).min(640.0),
                    (screen.height() - 48.0).max(240.0),
                ])
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Status: {}",
                        if self.audio_monitor.is_active() {
                            "Headphone monitoring active"
                        } else if self.audio_monitor.is_enabled() {
                            "Headphone monitoring starting…"
                        } else {
                            "Headphone monitoring off"
                        }
                    ));
                    ui.label(format!("Sample Rate: {} Hz (mixer)", audio::RATE));
                    ui.label(format!(
                        "Bit Rate: {} kb/s (16-bit stereo PCM)",
                        audio::RATE * 16 * 2 / 1000
                    ));
                    if let Some(error) = &self.mixer.last_error {
                        ui.label(format!("Last monitor error: {error}"));
                    }
                    ui.separator();
                    egui::ScrollArea::both().max_height(240.0).show(ui, |ui| {
                        egui::Grid::new("audio-engine-inputs")
                            .striped(true)
                            .show(ui, |ui| {
                                for label in [
                                    "Input",
                                    "Peak L",
                                    "Peak R",
                                    "Buffered",
                                    "Clock resyncs",
                                    "Clock drift",
                                ] {
                                    ui.strong(tr(ui, label));
                                }
                                ui.end_row();
                                for input in
                                    self.s.inputs.iter().filter(|input| input.kind.has_audio())
                                {
                                    ui.label(&input.title);
                                    for peak in input.level {
                                        ui.label(if peak > 0.0 {
                                            format!("{:.1} dBFS", 20.0 * peak.log10())
                                        } else {
                                            "−∞ dBFS".into()
                                        });
                                    }
                                    if let Some(buffer) = self
                                        .media
                                        .get(&input.id)
                                        .and_then(|slot| slot.shared.as_ref())
                                        .and_then(|source| source.audio.try_lock().ok())
                                    {
                                        let (frames, resyncs) = buffer.diagnostics();
                                        ui.label(format!(
                                            "{:.0} ms",
                                            frames as f32 * 1000.0 / audio::RATE as f32
                                        ));
                                        ui.label(resyncs.to_string());
                                        ui.label(
                                            buffer.drift_ppm().map_or("—".to_owned(), |ppm| {
                                                format!("{ppm:+.0} ppm")
                                            }),
                                        );
                                    } else {
                                        ui.label("—");
                                        ui.label("—");
                                        ui.label("—");
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
        }

        let Some(target) = self.mixer.settings else {
            return;
        };
        let mut open = true;
        match target {
            MixerSettings::Master => {
                use crate::ui::icons::{self, Icon};
                let screen = ctx.screen_rect();
                let win_w = (screen.width() - 32.0).clamp(520.0, 640.0);
                let body_h = (screen.height() - 160.0).clamp(260.0, 320.0);
                let tab_id = egui::Id::new("audio-master-tab");
                let mut tab = ctx.data(|d| d.get_temp::<u8>(tab_id)).unwrap_or(0);
                let mut close_clicked = false;
                egui::Window::new(locale::text(ctx, "Audio Settings — Master"))
                    .id(egui::Id::new("audio-settings-master-v2"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .constrain(true)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size([win_w, body_h + 72.0])
                    .max_size([win_w, (screen.height() - 48.0).max(280.0)])
                    .show(ctx, |ui| {
                        let nav_w = 152.0_f32;
                        let pane_w = (ui.available_width() - nav_w - 14.0).max(280.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            // Left sidebar matching Input Settings
                            egui::Frame::new()
                                .fill(crate::ui_kit::SIDEBAR_BG)
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                    ui.set_min_size(Vec2::new(nav_w - 12.0, body_h - 12.0));
                                    ui.set_max_width(nav_w - 12.0);
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    for (idx, icon, lbl) in [
                                        (0u8, Icon::Sliders, "Output"),
                                        (1u8, Icon::Gear, "Limiter"),
                                        (2u8, Icon::Clock, "Loudness"),
                                    ] {
                                        let active = tab == idx;
                                        let fg = if active { Color32::WHITE } else { TEXT_DIM };
                                        let fill = if active {
                                            crate::ui_kit::NAV_ACTIVE_BG
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(nav_w - 12.0, 28.0),
                                            Sense::click(),
                                        );
                                        let resp =
                                            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if active || resp.hovered() {
                                            ui.painter().rect_filled(
                                                r,
                                                4.0,
                                                if active {
                                                    fill
                                                } else {
                                                    Color32::from_white_alpha(12)
                                                },
                                            );
                                        }
                                        let icon_r = egui::Rect::from_center_size(
                                            egui::pos2(r.left() + 14.0, r.center().y),
                                            Vec2::splat(12.5),
                                        );
                                        icons::paint(ui.painter(), icon_r, icon, fg);
                                        ui.painter().text(
                                            egui::pos2(icon_r.right() + 8.0, r.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            tr(ui, lbl),
                                            egui::FontId::proportional(12.0),
                                            fg,
                                        );
                                        if resp.clicked() {
                                            tab = idx;
                                        }
                                    }
                                    });
                                });

                            // Right content pane
                            ui.allocate_ui_with_layout(
                                Vec2::new(pane_w, body_h),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_width(pane_w);
                                    ui.set_max_width(pane_w);
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                                    let card = egui::Frame::new()
                                        .fill(Color32::from_rgb(0x13, 0x18, 0x1f))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(0x25, 0x2e, 0x3a),
                                        ))
                                        .corner_radius(8.0)
                                        .inner_margin(egui::Margin::symmetric(14, 12));
                                    let inner_w = (pane_w - 30.0).max(200.0);
                                    match tab {
                                        0 => {
                                            icons::icon_label(
                                                ui,
                                                Icon::Sliders,
                                                tr(ui, "Master Output"),
                                                Color32::WHITE,
                                            );
                                            card.show(ui, |ui| {
                                                ui.set_min_width(inner_w);
                                                ui.set_max_width(inner_w);
                                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                                                setting_toggle(
                                                    ui,
                                                    &mut self.s.master_on,
                                                    "Master audio",
                                                );
                                                egui::Grid::new("master-out-grid")
                                                    .num_columns(2)
                                                    .spacing([14.0, 10.0])
                                                    .show(ui, |ui| {
                                                        ui.label(tr(ui, "Master volume"));
                                                        ui.spacing_mut().slider_width =
                                                            (inner_w - 190.0).max(120.0);
                                                        ui.add(
                                                            egui::Slider::new(
                                                                &mut self.s.master_volume,
                                                                0.0..=100.0,
                                                            )
                                                            .suffix("%"),
                                                        );
                                                        ui.end_row();
                                                        ui.label(tr(ui, "Headphone volume"));
                                                        ui.spacing_mut().slider_width =
                                                            (inner_w - 190.0).max(120.0);
                                                        ui.add(
                                                            egui::Slider::new(
                                                                &mut self.mixer.headphones,
                                                                0.0..=100.0,
                                                            )
                                                            .suffix("%"),
                                                        );
                                                        ui.end_row();
                                                    });
                                                if setting_toggle(
                                                    ui,
                                                    &mut self.s.cfg.headphones_post_master,
                                                    "Headphones Post Master Fader",
                                                )
                                                .changed()
                                                {
                                                    self.s.save_settings();
                                                }
                                            });
                                        }
                                        1 => {
                                            icons::icon_label(
                                                ui,
                                                Icon::Gear,
                                                tr(ui, "Master Limiter"),
                                                Color32::WHITE,
                                            );
                                            card.show(ui, |ui| {
                                                ui.set_min_width(inner_w);
                                                ui.set_max_width(inner_w);
                                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                                                let mut changed = setting_toggle(
                                                    ui,
                                                    &mut self.s.cfg.master_limiter,
                                                    "Master limiter",
                                                )
                                                .changed();
                                                ui.add_enabled_ui(
                                                    self.s.cfg.master_limiter,
                                                    |ui| {
                                                        egui::Grid::new("master-lim-grid")
                                                            .num_columns(2)
                                                            .spacing([14.0, 10.0])
                                                            .show(ui, |ui| {
                                                                ui.label(tr(ui, "Ceiling"));
                                                                ui.spacing_mut().slider_width =
                                                                    (inner_w - 190.0).max(120.0);
                                                                changed |= ui
                                                                    .add(
                                                                        egui::Slider::new(
                                                                            &mut self
                                                                                .s
                                                                                .cfg
                                                                                .master_limiter_ceiling_db,
                                                                            -24.0..=0.0,
                                                                        )
                                                                        .suffix(" dBFS"),
                                                                    )
                                                                    .changed();
                                                                ui.end_row();
                                                                ui.label(tr(ui, "Release"));
                                                                ui.spacing_mut().slider_width =
                                                                    (inner_w - 190.0).max(120.0);
                                                                changed |= ui
                                                                    .add(
                                                                        egui::Slider::new(
                                                                            &mut self
                                                                                .s
                                                                                .cfg
                                                                                .master_limiter_release_ms,
                                                                            5.0..=2000.0,
                                                                        )
                                                                        .logarithmic(true)
                                                                        .suffix(" ms"),
                                                                    )
                                                                    .changed();
                                                                ui.end_row();
                                                            });
                                                    },
                                                );
                                                if self.s.cfg.master_limiter {
                                                    let reduction = f32::from_bits(
                                                        self.limiter_reduction.load(
                                                            std::sync::atomic::Ordering::Relaxed,
                                                        ),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Gain reduction: {reduction:.1} dB"
                                                        ))
                                                        .size(11.5)
                                                        .color(TEXT_DIM),
                                                    );
                                                }
                                                if changed {
                                                    self.s.save_settings();
                                                }
                                            });
                                        }
                                        _ => {
                                            icons::icon_label(
                                                ui,
                                                Icon::Clock,
                                                tr(ui, "Loudness (ITU-R BS.1770)"),
                                                Color32::WHITE,
                                            );
                                            let reading = self.loudness_reading;
                                            let show = |value: Option<f64>, unit: &str| {
                                                value.map_or("—".to_owned(), |v| {
                                                    format!("{v:.1} {unit}")
                                                })
                                            };
                                            card.show(ui, |ui| {
                                                ui.set_min_width(inner_w);
                                                ui.set_max_width(inner_w);
                                                egui::Grid::new("master-loudness")
                                                    .num_columns(2)
                                                    .spacing([20.0, 8.0])
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new("Momentary (400 ms)")
                                                                .color(TEXT_DIM),
                                                        );
                                                        ui.label(
                                                            RichText::new(show(
                                                                reading.momentary,
                                                                "LUFS",
                                                            ))
                                                            .strong(),
                                                        );
                                                        ui.end_row();
                                                        ui.label(
                                                            RichText::new("Short-term (3 s)")
                                                                .color(TEXT_DIM),
                                                        );
                                                        ui.label(
                                                            RichText::new(show(
                                                                reading.short_term,
                                                                "LUFS",
                                                            ))
                                                            .strong(),
                                                        );
                                                        ui.end_row();
                                                        ui.label(
                                                            RichText::new("Integrated")
                                                                .color(TEXT_DIM),
                                                        );
                                                        ui.label(
                                                            RichText::new(show(
                                                                reading.integrated,
                                                                "LUFS",
                                                            ))
                                                            .strong(),
                                                        );
                                                        ui.end_row();
                                                        ui.label(
                                                            RichText::new("True peak")
                                                                .color(TEXT_DIM),
                                                        );
                                                        ui.label(
                                                            RichText::new(show(
                                                                reading.true_peak,
                                                                "dBTP",
                                                            ))
                                                            .strong(),
                                                        );
                                                        ui.end_row();
                                                    });
                                                ui.add_space(6.0);
                                                if crate::ui_kit::secondary_btn(
                                                    ui,
                                                    "Reset loudness",
                                                )
                                                .clicked()
                                                {
                                                    self.loudness.reset();
                                                    self.loudness_reading = Default::default();
                                                }
                                            });
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(
                                                        "Measured on the Master mix after the limiter. Streaming services normalise to about −14 LUFS; broadcast uses −23 LUFS.",
                                                    )
                                                    .size(10.5)
                                                    .color(TEXT_DIM),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    }
                                },
                            );
                        });
                        ctx.data_mut(|d| d.insert_temp(tab_id, tab));
                        crate::ui_kit::footer_bar(ui, 0.0, |ui| {
                            if crate::ui_kit::primary_btn(ui, "Done").clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                if close_clicked {
                    open = false;
                }
            }
            MixerSettings::Input(id) => {
                let others: Vec<(u32, String)> = self
                    .s
                    .inputs
                    .iter()
                    .filter(|input| input.kind.has_audio())
                    .map(|input| (input.id, input.title.clone()))
                    .collect();
                if let Some(input) = self.s.input_mut(id) {
                    let screen = ctx.screen_rect();
                    let mut close_clicked = false;
                    let body_h = 340.0_f32.min((screen.height() - 120.0).max(260.0));
                    egui::Window::new(format!(
                        "{} - {}",
                        locale::text(ctx, "Audio Settings"),
                        input.title
                    ))
                    .id(egui::Id::new(("mixer-audio-settings-v3", id)))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .constrain(true)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .max_size([
                        (screen.width() - 32.0).max(480.0).min(820.0),
                        (screen.height() - 48.0).max(300.0),
                    ])
                    .show(ctx, |ui| {
                        close_clicked = input_audio(ui, input, body_h, &others, &mut self.clap);
                    });
                    if close_clicked {
                        open = false;
                    }
                } else {
                    open = false;
                }
            }
        }
        if !open {
            self.mixer.settings = None;
        }
    }
}

pub(crate) fn picture_audio_meter(painter: &egui::Painter, picture: egui::Rect, levels: [f32; 2]) {
    let height = (picture.height() * 0.72).min(128.0);
    if height < 26.0 || picture.width() < 28.0 {
        return;
    }
    let width = (picture.width() * 0.035).clamp(5.0, 9.0);
    let origin = picture.right_bottom() - Vec2::new(2.0 * width + 5.0, height + 5.0);
    let backing = egui::Rect::from_min_size(
        origin - Vec2::splat(2.0),
        Vec2::new(2.0 * width + 5.0, height + 4.0),
    );
    painter.rect_filled(backing, 1.0, Color32::from_black_alpha(215));
    for (index, level) in levels.into_iter().enumerate() {
        let lane = egui::Rect::from_min_size(
            origin + Vec2::new(index as f32 * (width + 1.0), 0.0),
            Vec2::new(width, height),
        );
        render::meter(painter, lane, meter_fraction(level));
    }
}

/// Fader tooltip like the original (`bm::c` 0x0600030c @0x37594): the gain as a percentage and
/// in dB (`bm::a`: 10·log10(gain²)), e.g. position 50 → "6% -24dB".
pub(crate) fn fader_tooltip(position: f32) -> String {
    let gain = audio::fader_gain(position);
    if gain <= 0.0 {
        return "0% -∞dB".into();
    }
    format!("{:.0}% {:.0}dB", gain * 100.0, 20.0 * gain.log10())
}

pub(crate) fn meter_fraction(level: f32) -> f32 {
    ((20.0 * level.log10() + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub(crate) fn headphone_knob(ui: &mut egui::Ui, volume: &mut f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(23.0), Sense::click_and_drag());
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if response.dragged() {
        *volume = (*volume - ui.input(|input| input.pointer.delta().y)).clamp(0.0, 100.0);
    }
    if response.has_focus() {
        let step = ui.input(|input| {
            i32::from(input.key_pressed(egui::Key::ArrowUp))
                - i32::from(input.key_pressed(egui::Key::ArrowDown))
        });
        *volume = (*volume + step as f32).clamp(0.0, 100.0);
    }
    if response.double_clicked() {
        *volume = 100.0;
    }
    let center = rect.center();
    let angle = egui::lerp(0.75..=2.25, *volume / 100.0) * std::f32::consts::PI;
    let pointer = Vec2::new(angle.cos(), angle.sin());
    let style = ui.style().interact(&response);
    ui.painter()
        .circle(center, 10.0, style.bg_fill, style.bg_stroke);
    ui.painter()
        .line_segment([center, center + pointer * 7.5], Stroke::new(1.5_f32, TEXT));
    if response.dragged() {
        let label = format!("{:.0}%", *volume);
        ui.painter().text(
            rect.center_top() - Vec2::new(0.0, 2.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(10.0),
            TEXT,
        );
    }
    response.on_hover_text(format!(
        "Headphones {} · Drag up/down (double-click: 100%)",
        fader_tooltip(*volume)
    ));
}

pub(crate) fn mixer_panel(
    ctx: &egui::Context,
    s: &mut Switcher,
    master: [f32; 2],
    monitor: &mut bool,
    hp_starting: bool,
    controls: &mut MixerControls,
) {
    let width = (ctx.available_rect().width() / 3.0).clamp(260.0, 760.0);
    egui::SidePanel::right("mixer")
        .default_width(width)
        .width_range(240.0..=ctx.available_rect().width() * 0.55)
        .frame(
            egui::Frame::new()
                .fill(ctx.style().visuals.window_fill())
                .inner_margin(egui::Margin::same(3)),
        )
        .show(ctx, |ui| {
            let follow_id = ui.make_persistent_id("follow-input-category");
            let mut follow = ui
                .data(|data| data.get_temp::<bool>(follow_id))
                .unwrap_or(false);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 18.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.add(egui::Label::new(
                        RichText::new(" Audio Mixer ")
                            .strong()
                            .color(Color32::WHITE)
                            .background_color(Color32::from_rgb(0, 100, 0)),
                    ))
                    .context_menu(|ui| {
                        if ui
                            .checkbox(&mut follow, "Follow input categories")
                            .changed()
                        {
                            ui.data_mut(|data| data.insert_temp(follow_id, follow));
                            ui.close_menu();
                        }
                    });
                },
            );
            let (line, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
            ui.painter()
                .rect_filled(line, 0.0, Color32::from_rgb(0, 100, 0));
            let height = (ui.available_height() - 10.0).clamp(146.0, 190.0);
            let category = if follow { s.filter } else { None };
            let indices: Vec<usize> = s
                .inputs
                .iter()
                .enumerate()
                .filter(|(_, i)| {
                    i.kind.has_audio()
                        && !i.audio_effects.hide_in_mixer
                        && category.is_none_or(|c| i.category == Some(c))
                })
                .map(|(index, _)| index)
                .collect();
            let gap = 4.0_f32;
            let label_w = 22.0_f32;
            let master_w = 116.0_f32;
            let strip_w = 102.0_f32;
            let outputs_id = ui.make_persistent_id("OUTPUTS");
            let outputs_open = ui
                .data(|data| data.get_temp::<bool>(outputs_id))
                .unwrap_or(true);
            let inputs_id = ui.make_persistent_id("INPUTS");
            let inputs_open = ui
                .data(|data| data.get_temp::<bool>(inputs_id))
                .unwrap_or(true);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(gap, 6.0);
                    // Reserve space for a vertical scrollbar when wrapped into multiple rows.
                    let row_w = (ui.available_width() - 8.0).max(master_w + label_w + gap);
                    let out_used = label_w + if outputs_open { gap + master_w } else { 0.0 };
                    let rem_w = (row_w - out_used - gap).max(0.0);
                    let first_row_inputs = if !inputs_open || rem_w < label_w + gap + strip_w {
                        0
                    } else {
                        (((rem_w - label_w - gap) + gap) / (strip_w + gap))
                            .floor()
                            .max(0.0) as usize
                    };
                    let (first_slice, rest_slice) = if first_row_inputs == 0 {
                        (&[][..], &indices[..])
                    } else {
                        let split = first_row_inputs.min(indices.len());
                        indices.split_at(split)
                    };

                    let mut render_input = |ui: &mut egui::Ui, index: usize| -> Option<u32> {
                        let input = &mut s.inputs[index];
                        let name = format!("{} {}", index + 1, input.title);
                        let strip = MixerInputControls {
                            buses: [&mut input.bus_m, &mut input.bus_a, &mut input.bus_b],
                            solo: &mut input.solo,
                            solo_pfl: &mut input.solo_pfl,
                            auto: &mut input.auto_mix_audio,
                        };
                        mixer_strip(
                            ui,
                            &name,
                            &mut input.volume,
                            &mut input.audio_on,
                            input.level,
                            Some(strip),
                            height,
                            None,
                        )
                        .then_some(input.id)
                    };

                    // Row 1: OUTPUTS (+ Master) and as many INPUTS strips as fit in the available width.
                    let mut inputs_header_drawn = false;
                    let mut open_input_id = None;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        if mixer_section(ui, "OUTPUTS", height) {
                            let open = mixer_strip(
                                ui,
                                "Master",
                                &mut s.master_volume,
                                &mut s.master_on,
                                master,
                                None,
                                height,
                                Some((&mut *monitor, hp_starting, &mut *controls)),
                            );
                            if open {
                                controls.settings = Some(MixerSettings::Master);
                            }
                        }
                        if !inputs_open || !first_slice.is_empty() {
                            inputs_header_drawn = true;
                            if mixer_section(ui, "INPUTS", height) {
                                for &index in first_slice {
                                    if let Some(id) = render_input(ui, index) {
                                        open_input_id = Some(id);
                                    }
                                }
                            }
                        }
                    });
                    if let Some(id) = open_input_id {
                        controls.settings = Some(MixerSettings::Input(id));
                    }

                    // Subsequent rows: wrap remaining input strips downward instead of scrolling sideways.
                    if !rest_slice.is_empty() {
                        let row_cap = ((row_w + gap) / (strip_w + gap)).floor().max(1.0) as usize;
                        let mut pos = 0;
                        let mut first_wrap_row = true;
                        while pos < rest_slice.len() {
                            let show_header = first_wrap_row && !inputs_header_drawn;
                            let used_header = if show_header { label_w + gap } else { 0.0 };
                            let cols = (((row_w - used_header) + gap) / (strip_w + gap))
                                .floor()
                                .max(1.0) as usize;
                            let take = if show_header { cols } else { row_cap }
                                .min(rest_slice.len() - pos);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                if show_header {
                                    inputs_header_drawn = true;
                                    if !mixer_section(ui, "INPUTS", height) {
                                        pos = rest_slice.len();
                                        return;
                                    }
                                }
                                for &index in &rest_slice[pos..pos + take] {
                                    if let Some(id) = render_input(ui, index) {
                                        controls.settings = Some(MixerSettings::Input(id));
                                    }
                                }
                            });
                            if pos >= rest_slice.len() {
                                break;
                            }
                            pos += take;
                            first_wrap_row = false;
                        }
                    }
                });
        });
}

pub(crate) fn mixer_section(ui: &mut egui::Ui, name: &str, height: f32) -> bool {
    let id = ui.make_persistent_id(name);
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(true);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(22.0, height), Sense::click());
    let hovered = response.hovered();
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response
        .on_hover_text(format!(
            "{} {name}",
            if open { "Collapse" } else { "Expand" }
        ))
        .clicked()
    {
        open = !open;
        ui.data_mut(|data| data.insert_temp(id, open));
    }
    let p = ui.painter();
    let fill = if open {
        if hovered {
            Color32::from_rgb(0x0c, 0x7b, 0xc4)
        } else {
            Color32::from_rgb(0, 103, 169)
        }
    } else if hovered {
        BTN_HOVER
    } else {
        BTN
    };
    p.rect_filled(rect, 0.0, fill);
    let galley = p.layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );
    let pos = rect.center() + Vec2::new(-galley.size().y / 2.0, galley.size().x / 2.0);
    p.add(
        egui::epaint::TextShape::new(pos, galley, Color32::WHITE)
            .with_angle(-std::f32::consts::FRAC_PI_2),
    );
    open
}

pub(crate) struct MixerInputControls<'a> {
    pub(crate) buses: [&'a mut bool; 3],
    pub(crate) solo: &'a mut bool,
    pub(crate) solo_pfl: &'a mut bool,
    pub(crate) auto: &'a mut bool,
}

pub(crate) fn mixer_strip(
    ui: &mut egui::Ui,
    name: &str,
    volume: &mut f32,
    on: &mut bool,
    levels: [f32; 2],
    input: Option<MixerInputControls<'_>>,
    height: f32,
    monitor: Option<(&mut bool, bool, &mut MixerControls)>,
) -> bool {
    let master = input.is_none();
    let mut input = input;
    let mut monitor = monitor;
    let width = if master { 112.0 } else { 98.0 };
    egui::Frame::new()
        .fill(Color32::from_rgb(13, 18, 23))
        .inner_margin(2)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
                let header = if master {
                    Color32::from_rgb(0, 100, 0)
                } else {
                    BTN
                };
                let (title, _) = ui.allocate_exact_size(Vec2::new(width, 17.0), Sense::hover());
                ui.painter().rect_filled(title, 0.0, header);
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(title).layout(
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    ),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(name)
                                    .size(11.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .truncate(),
                        )
                        .on_hover_text(name);
                    },
                );
                let meter_height = height - 48.0;
                let mut settings = false;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.add_space(13.0);
                        settings = ui
                            .add_sized([24.0, 24.0], egui::Button::new("⚙"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Audio settings")
                            .clicked();
                        if let Some((_, _, controls)) = monitor.as_mut() {
                            ui.add_space((meter_height - 90.0).max(0.0));
                            if ui
                                .add_sized([24.0, 24.0], egui::Button::new("i"))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Audio Engine statistics")
                                .clicked()
                            {
                                controls.statistics = true;
                            }
                        } else if let Some(input) = input.as_mut() {
                            ui.add_space((meter_height - 113.0).max(0.0));
                            let solo_on = *input.solo;
                            let solo_fill = if solo_on {
                                Color32::from_rgb(0xf5, 0x9e, 0x0b)
                            } else {
                                BTN
                            };
                            let solo_text = if solo_on {
                                Color32::from_rgb(0x18, 0x18, 0x1b)
                            } else {
                                TEXT
                            };
                            let solo = ui
                                .add_sized(
                                    [24.0, 19.0],
                                    egui::Button::new(RichText::new("S").strong().color(solo_text))
                                        .fill(solo_fill)
                                        .stroke(if solo_on {
                                            Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(0xfb, 0xbf, 0x24),
                                            )
                                        } else {
                                            Stroke::NONE
                                        }),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Solo in headphones (right-click for PFL)");
                            solo.context_menu(|ui| {
                                if ui
                                    .checkbox(input.solo_pfl, "Solo PFL (pre-fader)")
                                    .changed()
                                {
                                    ui.close_menu();
                                }
                            });
                            if solo.clicked() {
                                *input.solo = !*input.solo;
                            }
                            if ui
                                .add_sized(
                                    [24.0, 19.0],
                                    egui::Button::new("↔").selected(*input.auto),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Automatically mix audio with Program transitions")
                                .clicked()
                            {
                                *input.auto = !*input.auto;
                            }
                        }
                        let muted = !*on;
                        let mute_fill = if muted {
                            ACTIVE_RED
                        } else {
                            Color32::from_rgb(0x16, 0x65, 0x34)
                        };
                        let mute_stroke = if muted {
                            Stroke::new(1.0_f32, Color32::from_rgb(0xf8, 0x71, 0x71))
                        } else {
                            Stroke::NONE
                        };
                        let mute_resp = ui
                            .add_sized(
                                [24.0, 24.0],
                                egui::Button::new("").fill(mute_fill).stroke(mute_stroke),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if muted {
                                "Unmute audio (currently muted)"
                            } else {
                                "Mute audio"
                            });
                        draw_mute_icon(ui.painter(), mute_resp.rect, muted);
                        if mute_resp.clicked() {
                            *on = !*on;
                        }
                    });
                    let (scale, _) =
                        ui.allocate_exact_size(Vec2::new(8.0, meter_height), Sense::hover());
                    let p = ui.painter();
                    for tick in 0..=10 {
                        let y = egui::lerp(
                            (scale.top() + 6.0)..=(scale.bottom() - 6.0),
                            tick as f32 / 10.0,
                        );
                        let length = if tick % 5 == 0 { 6.0 } else { 3.0 };
                        p.hline(
                            (scale.right() - length)..=scale.right(),
                            y,
                            Stroke::new(1.0_f32, TEXT_DIM),
                        );
                    }
                    ui.spacing_mut().slider_width = meter_height;
                    ui.spacing_mut().slider_rail_height = 3.0;
                    ui.add(
                        egui::Slider::new(volume, 0.0..=100.0)
                            .vertical()
                            .show_value(false)
                            .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.48 }),
                    )
                    .on_hover_text(fader_tooltip(*volume));
                    for (label, level) in ["Left", "Right"].into_iter().zip(levels) {
                        let (r, hover) =
                            ui.allocate_exact_size(Vec2::new(10.0, meter_height), Sense::hover());
                        let db = 20.0 * level.log10();
                        render::meter(ui.painter(), r, meter_fraction(level));
                        hover.on_hover_text(if level > 0.0 {
                            format!("{label} {db:.1} dBFS")
                        } else {
                            format!("{label} −∞ dBFS")
                        });
                    }
                });
                ui.horizontal(|ui| {
                    if let Some(input) = input {
                        for ((name, bus), enabled) in
                            [("M", "Master"), ("A", "Bus A"), ("B", "Bus B")]
                                .into_iter()
                                .zip(input.buses)
                        {
                            if ui
                                .add_sized([25.0, 18.0], egui::Button::new(name).selected(*enabled))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!("Route to {bus}"))
                                .clicked()
                            {
                                *enabled = !*enabled;
                            }
                        }
                    } else if let Some((monitor, hp_starting, controls)) = monitor {
                        let mut btn = egui::Button::new("HP").selected(*monitor);
                        if hp_starting {
                            btn = btn.fill(Color32::from_rgb(0xb4, 0x78, 0x18));
                        }
                        let tip = if hp_starting {
                            "Starting headphone monitoring…"
                        } else if *monitor {
                            "Headphone monitoring active (click to stop)"
                        } else {
                            "Headphone monitoring through the system output"
                        };
                        if ui
                            .add_sized([25.0, 18.0], btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            *monitor = !*monitor;
                        }
                        headphone_knob(ui, &mut controls.headphones);
                        egui::ComboBox::from_id_salt("audio-monitor-bus")
                            .width(35.0)
                            .selected_text(AUDIO_BUS_NAMES[usize::from(controls.bus)])
                            .show_ui(ui, |ui| {
                                for (index, label) in AUDIO_BUS_NAMES.into_iter().enumerate() {
                                    ui.selectable_value(&mut controls.bus, index as u8, label);
                                }
                            });
                    }
                });
                settings
            })
            .inner
        })
        .inner
}

pub(crate) fn draw_mute_icon(p: &egui::Painter, rect: egui::Rect, muted: bool) {
    let c = rect.center();
    let fg = Color32::WHITE;
    let body = egui::Rect::from_center_size(c + Vec2::new(-4.5, 0.0), Vec2::new(3.6, 5.2));
    p.rect_filled(body, 0.5, fg);
    let cone = vec![
        egui::pos2(body.right() - 0.5, body.top()),
        egui::pos2(c.x + 0.8, c.y - 5.6),
        egui::pos2(c.x + 0.8, c.y + 5.6),
        egui::pos2(body.right() - 0.5, body.bottom()),
    ];
    p.add(egui::Shape::convex_polygon(cone, fg, Stroke::NONE));
    if muted {
        // Crisp diagonal slash + small muted mark (speaker off).
        p.line_segment(
            [c + Vec2::new(2.8, -2.5), c + Vec2::new(6.8, 2.5)],
            Stroke::new(1.6_f32, fg),
        );
        p.line_segment(
            [c + Vec2::new(6.8, -2.5), c + Vec2::new(2.8, 2.5)],
            Stroke::new(1.6_f32, fg),
        );
    } else {
        // Two sound wave arcs indicating audio is active.
        let s = Stroke::new(1.4_f32, fg);
        for (dx, h) in [(3.0_f32, 3.0_f32), (5.5_f32, 5.2_f32)] {
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(c.x + dx - 0.6, c.y - h),
                    egui::pos2(c.x + dx + 0.8, c.y - h * 0.45),
                    egui::pos2(c.x + dx + 0.8, c.y + h * 0.45),
                    egui::pos2(c.x + dx - 0.6, c.y + h),
                ],
                s,
            ));
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn mixer_strip_does_not_overlap_section_labels() {
        for theme in InterfaceTheme::ALL {
            let ctx = egui::Context::default();
            crate::apply_style(&ctx, theme);
            let mut s = Switcher::demo();
            if let Some(inp) = s.inputs.first_mut() {
                inp.kind = Kind::AudioFile {
                    path: "test.wav".into(),
                };
            }
            let mut monitor = false;
            let mut controls = MixerControls::default();
            let mut outputs_rect = egui::Rect::NOTHING;
            let mut master_rect = egui::Rect::NOTHING;
            let mut inputs_rect = egui::Rect::NOTHING;
            let mut input1_rect = egui::Rect::NOTHING;

            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(600.0, 260.0),
                )),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let height = 180.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(22.0, height), Sense::click());
                        outputs_rect = r;
                        let before = ui.cursor().min.x;
                        let _ = mixer_strip(
                            ui,
                            "Master",
                            &mut s.master_volume,
                            &mut s.master_on,
                            [0.0, 0.0],
                            None,
                            height,
                            Some((&mut monitor, false, &mut controls)),
                        );
                        let after = ui.cursor().min.x;
                        master_rect = egui::Rect::from_min_max(
                            egui::pos2(before, 0.0),
                            egui::pos2(after, height),
                        );
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(22.0, height), Sense::click());
                        inputs_rect = r;
                        if let Some(input) = s.inputs.iter_mut().find(|i| i.kind.has_audio()) {
                            let strip = MixerInputControls {
                                buses: [&mut input.bus_m, &mut input.bus_a, &mut input.bus_b],
                                solo: &mut input.solo,
                                solo_pfl: &mut input.solo_pfl,
                                auto: &mut input.auto_mix_audio,
                            };
                            let before = ui.cursor().min.x;
                            let _ = mixer_strip(
                                ui,
                                "1 LAUNCHING LOG..",
                                &mut input.volume,
                                &mut input.audio_on,
                                [0.0, 0.0],
                                Some(strip),
                                height,
                                None,
                            );
                            let after = ui.cursor().min.x;
                            input1_rect = egui::Rect::from_min_max(
                                egui::pos2(before, 0.0),
                                egui::pos2(after, height),
                            );
                        }
                    });
                });
            });
            eprintln!(
                "theme={}: outputs=[{:.1}..{:.1}] master=[{:.1}..{:.1}] inputs=[{:.1}..{:.1}] input1=[{:.1}..{:.1}]",
                theme.label(),
                outputs_rect.left(), outputs_rect.right(),
                master_rect.left(), master_rect.right(),
                inputs_rect.left(), inputs_rect.right(),
                input1_rect.left(), input1_rect.right(),
            );
            assert!(
                master_rect.left() >= outputs_rect.right(),
                "theme={}: master overlaps OUTPUTS",
                theme.label()
            );
            assert!(
                inputs_rect.left() >= master_rect.right(),
                "theme={}: INPUTS overlaps master",
                theme.label()
            );
            assert!(
                input1_rect.left() >= inputs_rect.right(),
                "theme={}: input1 overlaps INPUTS",
                theme.label()
            );
        }
    }
}
