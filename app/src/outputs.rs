//! Recording, scopes, DeckLink and network outputs driven from the update loop.
use super::*;

impl App {
    pub(crate) fn composed_recordings(&self) -> impl Iterator<Item = &ComposedRecording> {
        self.recordings
            .iter()
            .chain(&self.multi_outputs)
            .filter_map(Option::as_ref)
            .chain(
                self.replay
                    .current
                    .iter()
                    .filter_map(|track| track.recording.as_ref()),
            )
    }

    pub(crate) fn recording_error(&self, recording: &ComposedRecording) -> Option<String> {
        let error = recording.recorder.error.lock().unwrap();
        if !error.is_empty() {
            return Some(error.clone());
        }
        if self.program.lock().unwrap().error.is_some() && !self.can_capture_from_window(recording)
        {
            return Some(format!(
                "Output {} requires offscreen capture",
                recording.channel + 1
            ));
        }
        None
    }

    pub(crate) fn can_capture_from_window(&self, recording: &ComposedRecording) -> bool {
        recording.route(&self.s.cfg) == OutputRoute::default()
    }

    pub(crate) fn update_recording(&mut self, now: f64) {
        if self.composed_recordings().next().is_none() {
            let (w, h) = self.s.cfg.out_dims();
            let format = ([w, h], f64::from(self.s.cfg.frame_rate()));
            if self.record_format != format {
                self.record_format = format;
                self.next_record_frame = now;
            }
        }
        let ([w, h], fps) = self.record_format;
        let options = |mbps, format, hw, audio, quality: u8| media::RecOpts {
            mbps,
            size: Some((w, h)),
            fps: fps as f32,
            hw,
            format,
            audio,
            quality: (quality > 0).then_some(quality),
        };

        if self.s.rec.is_none() {
            if let Some(primary) = self.recordings[0].take() {
                self.s
                    .notice(&format!("Recording stopped: {}", primary.recorder.path));
            }
            self.recordings[1] = None;
        } else {
            let c = &self.s.cfg;
            let split = f64::from(c.rec_split_min) * 60.0;
            if self.recordings[0]
                .as_ref()
                .is_some_and(|r| split > 0.0 && now - r.started >= split)
            {
                self.recordings = Default::default();
            }
            if self.recordings[0].is_none() {
                let name = safe_name(&c.rec_name);
                self.recordings[0] = Some(ComposedRecording::new(
                    &c.rec_folder,
                    &name,
                    c.rec_source,
                    now,
                    options(
                        c.rec_mbps,
                        c.rec_codec,
                        c.hw_encoder,
                        c.record_audio[0],
                        c.rec_quality,
                    ),
                ));
                if c.rec_second {
                    self.recordings[1] = Some(ComposedRecording::new(
                        &c.rec_folder,
                        &format!("{name} - 2"),
                        c.rec_second_source,
                        now,
                        options(
                            c.rec_second_mbps,
                            c.rec_second_codec,
                            c.hw_encoder,
                            c.record_audio[1],
                            c.rec_second_quality,
                        ),
                    ));
                }
                let path = &self.recordings[0].as_ref().unwrap().recorder.path;
                self.s.notice(&format!("Recording to {path}"));
            }
            if let Some(error) = self.recordings[0]
                .as_ref()
                .and_then(|r| self.recording_error(r))
            {
                self.s.rec = None;
                self.recordings = Default::default();
                self.s.alert(&error);
            } else if let Some(error) = self.recordings[1]
                .as_ref()
                .and_then(|r| self.recording_error(r))
            {
                self.recordings[1] = None;
                self.s.alert(&format!("Recording 2: {error}"));
            }
        }

        let selected_camera = self
            .s
            .inputs
            .iter()
            .any(|i| matches!(i.kind, Kind::Device { .. }) && !self.s.mc_off.contains(&i.id));
        if self.s.multicorder.is_some()
            && !selected_camera
            && !self.s.cfg.mc_outputs.contains(&true)
        {
            self.s.multicorder = None;
            self.s.mc_setup = true;
            self.s.alert(
                "MultiCorder has no cameras or outputs selected. Choose at least one source.",
            );
        }
        let split = f64::from(self.s.cfg.mc_split_min) * 60.0;
        for channel in 0..OUTPUT_COUNT {
            if self.s.multicorder.is_none() || !self.s.cfg.mc_outputs[channel] {
                self.multi_outputs[channel] = None;
                self.multi_output_failed[channel] = false;
                continue;
            }
            if self.multi_output_failed[channel] {
                continue;
            }
            if self.multi_outputs[channel]
                .as_ref()
                .is_some_and(|r| split > 0.0 && now - r.started >= split)
            {
                self.multi_outputs[channel] = None;
            }
            if self.multi_outputs[channel].is_none() {
                let c = &self.s.cfg;
                self.multi_outputs[channel] = Some(ComposedRecording::new(
                    &c.mc_folder,
                    &format!("MultiCorder Output {}", channel + 1),
                    channel,
                    now,
                    options(c.mc_mbps, c.mc_codec, c.hw_encoder, c.record_audio[2], 0),
                ));
            }
            if let Some(recording) = &mut self.multi_outputs[channel] {
                let bus = self.s.cfg.mc_audio_bus;
                recording.audio_override = (bus != 0).then_some(AUDIO_BUS_ROUTE | u32::from(bus));
            }
            if let Some(error) = self.multi_outputs[channel]
                .as_ref()
                .and_then(|r| self.recording_error(r))
            {
                self.multi_outputs[channel] = None;
                self.multi_output_failed[channel] = true;
                self.s
                    .alert(&format!("MultiCorder Output {}: {error}", channel + 1));
            }
        }
        for (id, recorder) in &self.multi {
            let error = std::mem::take(&mut *recorder.error.lock().unwrap());
            if !error.is_empty() {
                self.s.alert(&format!(
                    "MultiCorder Input {}: {error}",
                    self.s.number_of(*id)
                ));
            }
        }
    }

    pub(crate) fn advance_record_clock(&mut self, now: f64) {
        let fps = self.record_format.1;
        let elapsed = ((now - self.next_record_frame) * fps).floor() as u64;
        self.next_record_frame += (elapsed + 1) as f64 / fps;
        for recording in self.composed_recordings() {
            recording.recorder.note_dropped_frames(elapsed);
        }
    }

    pub(crate) fn update_scopes(&mut self, ctx: &egui::Context, now: f64) {
        let key = (self.s.preview, self.s.cfg.wave_type, self.s.cfg.vs_zoom);
        if key != self.scope_key {
            self.scope_key = key;
            self.next_wave = now;
            self.scopes.clear();
            self.s.scope_tex = model::scope_layout(key.1)
                .1
                .into_iter()
                .map(|(kind, _)| {
                    let texture = ctx.load_texture(
                        format!("scope-{kind}"),
                        egui::ColorImage::new(scopes::dimensions(kind), Color32::TRANSPARENT),
                        egui::TextureOptions::LINEAR,
                    );
                    let id = texture.id();
                    self.scopes.insert(kind, texture);
                    (kind, id)
                })
                .collect();
        }
        let frame = self.scope_frame.lock().unwrap().take();
        if let Some(frame) = frame.filter(|frame| frame.key == key && key.1 != 0) {
            let _ = self.scope_jobs.try_send(frame);
        }
        let images = self.scope_images.lock().unwrap().take();
        if let Some((_, images)) = images.filter(|(frame_key, _)| *frame_key == key && key.1 != 0) {
            let mut ids = Vec::new();
            for (kind, image) in images {
                let tex = self.scopes.entry(kind).or_insert_with(|| {
                    ctx.load_texture(
                        format!("scope-{kind}"),
                        egui::ColorImage::new([1, 1], Color32::TRANSPARENT),
                        egui::TextureOptions::LINEAR,
                    )
                });
                tex.set(image, egui::TextureOptions::LINEAR);
                ids.push((kind, tex.id()));
            }
            self.s.scope_tex = ids;
        }
    }

    pub(crate) fn update_decklink_outputs(&mut self) {
        for channel in 0..OUTPUT_COUNT {
            let route = self.s.cfg.decklink_outputs[channel];
            let wanted = route
                .device
                .filter(|_| self.s.decklink_active[channel])
                .map(|device| decklink::OutputConfig {
                    device,
                    mode: route.mode,
                    port: route.port,
                    key_fill: route.key_fill,
                    ten_bit: route.ten_bit && !route.key_fill,
                    audio_channels: if route.multichannel_audio && !route.key_fill {
                        16
                    } else {
                        2
                    },
                    size: self.s.cfg.out_dims(),
                    fps: self.s.cfg.frame_rate(),
                    target_size: route
                        .format_size
                        .and_then(|index| OUTPUT_SIZES.get(usize::from(index)))
                        .copied()
                        .unwrap_or_else(|| self.s.cfg.out_dims()),
                    target_fps: route
                        .format_rate
                        .and_then(|index| FRAME_RATES.get(usize::from(index)))
                        .map_or_else(|| self.s.cfg.frame_rate(), |(_, fps)| *fps),
                    interlaced: route
                        .format_rate
                        .map_or(self.s.cfg.interlaced, |_| route.format_interlaced),
                });
            let slot = &mut self.decklink_outputs[channel];
            if slot.as_ref().map(|(cfg, _)| *cfg) != wanted {
                if let Some((_, sink)) = slot {
                    sink.stop();
                    if !sink.finished() {
                        continue;
                    }
                }
                *slot = None;
                if let Some(cfg) = wanted {
                    *slot = Some((cfg, decklink::OutputSink::start(cfg)));
                }
            }
            if let Some((_, sink)) = slot {
                if let Some(error) = sink.error() {
                    self.s.decklink_status[channel] = error.clone();
                    self.s.decklink_active[channel] = false;
                    self.s
                        .alert(&format!("DeckLink Output {}: {error}", channel + 1));
                } else {
                    self.s.decklink_status[channel] = if sink.frames() > 0 {
                        if wanted.is_some_and(|config| config.key_fill) {
                            "Sending DeckLink Key + Fill".into()
                        } else {
                            "Sending DeckLink output".into()
                        }
                    } else {
                        "Starting DeckLink output…".into()
                    };
                }
            } else if self.s.decklink_active[channel] {
                self.s.decklink_active[channel] = false;
            }
        }
    }

    pub(crate) fn update_network_outputs(&mut self) {
        let offscreen_error = self.program.lock().unwrap().error.clone();
        let mut pending_alerts: Vec<String> = Vec::new();
        for (channel, slot) in self.ndi_outputs.iter_mut().enumerate() {
            let active = &mut self.s.cfg.ndi_outputs[channel];
            let status = &mut self.s.ndi_status[channel];
            if let Some(error) = offscreen_error.as_ref().filter(|_| *active) {
                *status = format!("NDI requires offscreen video: {error}");
                *active = false;
                pending_alerts.push(format!("NDI Output {}: {status}", channel + 1));
            }
            let fps = self.record_format.1;
            if slot
                .as_ref()
                .is_some_and(|(rate, _)| !*active || *rate != fps)
            {
                slot.take().unwrap().1.stop();
            }
            if *active {
                let (_, sender) = slot.get_or_insert_with(|| {
                    (
                        fps,
                        ndi::Sender::start(format!("LiveMix Output {}", channel + 1), fps),
                    )
                });
                let (message, failed) = sender.status();
                *status = message.clone();
                if failed {
                    *active = false;
                    pending_alerts.push(format!("NDI Output {}: {message}", channel + 1));
                }
            } else if status.starts_with("Sending")
                || status.starts_with("Starting")
                || status.starts_with("Waiting")
            {
                status.clear();
            }
        }
        for (channel, slot) in self.omt_outputs.iter_mut().enumerate() {
            let active = &mut self.s.cfg.omt_outputs[channel];
            let status = &mut self.s.omt_status[channel];
            let config = (self.record_format.1, self.s.cfg.omt_quality[channel]);
            if let Some(error) = offscreen_error.as_ref().filter(|_| *active) {
                *status = format!("OMT requires offscreen video: {error}");
                *active = false;
                pending_alerts.push(format!("OMT Output {}: {status}", channel + 1));
            }
            if slot
                .as_ref()
                .is_some_and(|(previous, _)| !*active || *previous != config)
            {
                slot.take().unwrap().1.stop();
            }
            if *active {
                let (_, sender) = slot.get_or_insert_with(|| {
                    (
                        config,
                        omt::Sender::start(
                            format!("LiveMix Output {}", channel + 1),
                            config.0,
                            config.1,
                        ),
                    )
                });
                let (message, failed) = sender.status();
                *status = message.clone();
                if failed {
                    *active = false;
                    pending_alerts.push(format!("OMT Output {}: {message}", channel + 1));
                }
            }
        }
        let now = std::time::Instant::now();
        for (channel, slot) in self.srt_outputs.iter_mut().enumerate() {
            let active = &mut self.s.srt_active[channel];
            let status = &mut self.s.srt_status[channel];
            let retry = &mut self.srt_retry[channel];
            if let Some(error) = offscreen_error.as_ref().filter(|_| *active) {
                *status = format!("SRT requires offscreen video: {error}");
                *active = false;
                pending_alerts.push(format!("SRT Output {}: {status}", channel + 1));
            }
            if slot
                .as_ref()
                .is_some_and(|(format, _)| !*active || *format != self.record_format)
            {
                let (_, output) = slot.take().unwrap();
                self.s.srt_logs[channel] = output.diagnostics();
                output.stop();
                retry.reset();
            }
            if !*active {
                retry.reset();
            }
            if *active && slot.is_none() {
                // A connection that dropped is retried after a pause, until the operator stops it.
                if let Some(left) = retry.remaining(now) {
                    *status = reconnect::waiting_text(left, retry.attempts());
                    continue;
                }
                let (size, fps) = self.record_format;
                if retry.attempts() == 0 {
                    self.s.srt_logs[channel].clear();
                }
                match stream::Output::start_srt(&self.s.cfg.srt_outputs[channel], size, fps) {
                    Ok(output) => {
                        *slot = Some((self.record_format, output));
                        retry.connected(now);
                    }
                    Err(error) => {
                        *status = error.clone();
                        *active = false;
                        pending_alerts.push(format!("SRT Output {}: {error}", channel + 1));
                    }
                }
            }
            if let Some((_, output)) = slot.as_ref() {
                let (message, failed) = output.status();
                let log =
                    (self.s.srt_setup == Some(channel) || failed).then(|| output.diagnostics());
                *status = message.clone();
                if let Some(log) = &log {
                    self.s.srt_logs[channel].clone_from(log);
                }
                if failed {
                    let wait = retry.failed(now);
                    *status = reconnect::waiting_text(wait, retry.attempts());
                    pending_alerts.push(friendly_stream_failure(
                        &format!("SRT Output {}", channel + 1),
                        &message,
                        log.as_deref(),
                        retry.attempts(),
                    ));
                    if let Some((_, output)) = slot.take() {
                        output.stop();
                    }
                }
            }
        }
        let mut groups: [Vec<(usize, stream::Destination)>; stream::COUNT] = Default::default();
        for (index, destination) in self.s.cfg.streams.iter().enumerate() {
            let status = &mut self.s.stream_status[index];
            if !self.s.stream_active[index] {
                if status.starts_with("Live") || status.starts_with("Connecting") {
                    status.clear();
                }
                continue;
            }
            let error = offscreen_error
                .as_ref()
                .map(|error| format!("Streaming requires offscreen video: {error}"))
                .or_else(|| stream::publish_url(destination).err());
            if let Some(error) = error {
                *status = error.clone();
                self.s.stream_active[index] = false;
                pending_alerts.push(format!("Stream {}: {error}", index + 1));
                continue;
            }
            let leader = groups
                .iter()
                .position(|group| {
                    group.first().is_some_and(|(_, first)| {
                        !first.is_srt()
                            && !destination.is_srt()
                            && (
                                first.source,
                                first.direct,
                                first.quality,
                                first.bitrate,
                                first.hardware,
                                first.hevc,
                                first.source_audio,
                                first.audio_rate(),
                                first.vertical,
                                first.vertical_fit,
                                first.crop_x,
                                first.custom_vertical,
                            ) == (
                                destination.source,
                                destination.direct,
                                destination.quality,
                                destination.bitrate,
                                destination.hardware,
                                destination.hevc,
                                destination.source_audio,
                                destination.audio_rate(),
                                destination.vertical,
                                destination.vertical_fit,
                                destination.crop_x,
                                destination.custom_vertical,
                            )
                    })
                })
                .unwrap_or(index);
            groups[leader].push((index, destination.clone()));
        }
        let mut agg_health: Option<stream::StreamHealth> = None;
        for (slot_index, (slot, group)) in self.stream_outputs.iter_mut().zip(groups).enumerate() {
            let retry = &mut self.stream_retry[slot_index];
            if slot.as_ref().is_some_and(|(format, previous, _)| {
                *format != self.record_format || *previous != group
            }) {
                let (_, previous, output) = slot.take().unwrap();
                let log = output.diagnostics();
                for (index, _) in previous {
                    self.s.stream_logs[index].clone_from(&log);
                }
                output.stop();
                retry.reset();
                self.stream_drop_alert[slot_index] = (0, None);
            }
            if group.is_empty() {
                retry.reset();
                self.stream_drop_alert[slot_index] = (0, None);
                continue;
            }
            if slot.is_none() {
                // A stream that lost its connection goes back on air by itself, after a pause that
                // grows from 2 to 10 seconds, until the operator stops it.
                if let Some(left) = retry.remaining(now) {
                    let text = reconnect::waiting_text(left, retry.attempts());
                    for (index, _) in &group {
                        self.s.stream_status[*index] = text.clone();
                    }
                    continue;
                }
                let (proj_size, fps) = self.record_format;
                let destinations: Vec<_> =
                    group.iter().map(|(_, destination)| destination).collect();
                let size = destinations
                    .first()
                    .filter(|d| d.vertical && d.custom_vertical)
                    .map(|_| {
                        let (vw, vh) = self.s.cfg.vertical_layout.dims();
                        [vw, vh]
                    })
                    .unwrap_or(proj_size);
                if retry.attempts() == 0 {
                    for (index, _) in &group {
                        self.s.stream_logs[*index].clear();
                    }
                }
                match stream::Output::start_group(&destinations, size, fps) {
                    Ok(output) => {
                        *slot = Some((self.record_format, group.clone(), output));
                        retry.connected(now);
                    }
                    Err(error) => {
                        let first_idx = group.first().map(|(i, _)| *i + 1).unwrap_or(1);
                        for (index, _) in group {
                            self.s.stream_status[index] = error.clone();
                            self.s.stream_active[index] = false;
                        }
                        pending_alerts.push(format!("Stream {first_idx}: {error}"));
                        continue;
                    }
                }
            }
            if let Some((_, _, output)) = slot.as_ref() {
                let (message, failed) = output.status();
                let log = (self.s.stream_setup || failed).then(|| output.diagnostics());
                let group_size = group.len();
                let first_idx = group.first().map(|(i, _)| *i + 1).unwrap_or(1);
                let wait = failed.then(|| retry.failed(now));
                for (index, _) in group {
                    self.s.stream_status[index] = if let Some(wait) = wait {
                        reconnect::waiting_text(wait, retry.attempts())
                    } else if group_size > 1 {
                        format!("{message} · shared encoder ({group_size} destinations)")
                    } else {
                        message.clone()
                    };
                    if let Some(log) = &log {
                        self.s.stream_logs[index].clone_from(log);
                    }
                }
                if failed {
                    self.stream_drop_alert[slot_index] = (0, None);
                    pending_alerts.push(friendly_stream_failure(
                        &format!("Stream {first_idx}"),
                        &message,
                        log.as_deref(),
                        retry.attempts(),
                    ));
                    if let Some((_, _, output)) = slot.take() {
                        output.stop();
                    }
                } else {
                    let h = output.health();
                    agg_health = Some(match agg_health {
                        None => h,
                        Some(mut cur) => {
                            cur.bitrate_kbps = match (cur.bitrate_kbps, h.bitrate_kbps) {
                                (Some(a), Some(b)) => Some(a + b),
                                (Some(a), None) | (None, Some(a)) => Some(a),
                                (None, None) => None,
                            };
                            cur.target_kbps += h.target_kbps;
                            cur.speed = match (cur.speed, h.speed) {
                                (Some(a), Some(b)) => Some(a.min(b)),
                                (Some(a), None) | (None, Some(a)) => Some(a),
                                (None, None) => None,
                            };
                            cur.dropped += h.dropped;
                            cur.recent_drops += h.recent_drops;
                            cur.stable &= h.stable;
                            cur
                        }
                    });
                    let drops = output.dropped();
                    let (last_drops, last_at) = self.stream_drop_alert[slot_index];
                    let delta = drops.saturating_sub(last_drops);
                    let cooled_down =
                        last_at.is_none_or(|prev| now.duration_since(prev).as_secs() >= 20);
                    if delta >= 15 && cooled_down {
                        self.stream_drop_alert[slot_index] = (drops, Some(now));
                        let cause = if message.contains("speed") {
                            "encoding or upload is falling behind"
                        } else {
                            "check your internet connection or lower the bitrate"
                        };
                        pending_alerts.push(format!(
                            "Stream {first_idx}: {delta} frames dropped (total: {drops}) — {cause}."
                        ));
                    }
                }
            }
        }
        self.s.stream_health = agg_health;
        if let Some(h) = agg_health {
            let should_sample = self
                .s
                .stream_history_at
                .is_none_or(|prev| now.duration_since(prev) >= std::time::Duration::from_secs(1));
            if should_sample {
                if self.s.stream_history.len() >= 60 {
                    self.s.stream_history.pop_front();
                }
                self.s.stream_history.push_back((
                    h.bitrate_kbps.unwrap_or(0),
                    h.target_kbps,
                    h.recent_drops,
                ));
                self.s.stream_history_at = Some(now);
            }
        } else {
            self.s.stream_history.clear();
            self.s.stream_history_at = None;
        }
        for alert in pending_alerts {
            self.s.alert(&alert);
        }
        // Windows Virtual Camera (shared-memory NV12 output for livemix_vcam.dll)
        if !self.s.vcam_active {
            if self.vcam_sender.take().is_some() {
                self.s.vcam_status.clear();
            }
        } else if let Some(error) = offscreen_error.as_ref() {
            self.vcam_sender = None;
            self.s.vcam_active = false;
            self.s.vcam_status = format!("Virtual Camera requires offscreen video: {error}");
            self.s.alert(&self.s.vcam_status.clone());
        } else {
            if self.vcam_sender.is_none() {
                let (size, fps) = self.record_format;
                match vcam::Sender::start(size, fps) {
                    Ok(sender) => {
                        self.vcam_sender = Some(sender);
                    }
                    Err(error) => {
                        self.s.vcam_active = false;
                        self.s.vcam_status = error.clone();
                        self.s.alert(&error);
                    }
                }
            }
            if let Some(sender) = &self.vcam_sender {
                let (w, h) = (
                    self.record_format.0[0].min(vcam::VCAM_MAX_WIDTH),
                    self.record_format.0[1].min(vcam::VCAM_MAX_HEIGHT),
                );
                let frames = sender.frames();
                self.s.vcam_status = if vcam::dll_registered() {
                    format!("Active · {w}×{h} NV12 · {frames} frames")
                } else {
                    format!(
                        "Shared memory active ({frames} frames) · Register livemix_vcam.dll to show in Zoom/Meet"
                    )
                };
            }
        }
    }
}

fn friendly_stream_failure(label: &str, status: &str, log: Option<&str>, attempts: u32) -> String {
    let stderr_line = log
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|line| line.strip_prefix("FFmpeg:"))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .next_back();
    let lower = stderr_line.unwrap_or(status).to_ascii_lowercase();
    let attempt_note = if attempts > 1 {
        format!(" Reconnecting (attempt {attempts}).")
    } else {
        " Retrying automatically.".into()
    };
    let rejected = [
        "refused",
        "rejected",
        "403",
        "401",
        "forbidden",
        "unauthorized",
        "invalid argument",
        "server returned",
        "handshake",
        "stream key",
        "not authorized",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
    if rejected {
        return format!("{label}: Server rejected the connection. Check your Stream URL and Stream Key.{attempt_note}");
    }
    let network = [
        "timed out",
        "timeout",
        "broken pipe",
        "reset by peer",
        "unreachable",
        "failed to resolve",
        "name or service",
        "i/o error",
        "connection closed",
        "end of file",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
    if network {
        return format!("{label}: Connection lost. Check your internet connection or lower the bitrate.{attempt_note}");
    }
    let detail = status.trim();
    if detail.is_empty() {
        format!("{label}: Stream disconnected.{attempt_note}")
    } else {
        format!("{label}: {detail}{attempt_note}")
    }
}

#[cfg(test)]
mod tests {
    use super::friendly_stream_failure;

    #[test]
    fn friendly_stream_failure_classifies_handshake_and_network_errors() {
        let auth = friendly_stream_failure(
            "Stream 1",
            "Stream disconnected.",
            Some("FFmpeg: rtmp://a.rtmp.youtube.com/live2: Server returned 403 Forbidden"),
            1,
        );
        assert!(auth.contains("Server rejected the connection"));
        assert!(auth.contains("Stream Key"));

        let net = friendly_stream_failure(
            "Stream 1",
            "Stream disconnected.",
            Some("FFmpeg: av_interleaved_write_frame(): Broken pipe"),
            3,
        );
        assert!(net.contains("Connection lost"));
        assert!(net.contains("attempt 3"));
    }
}
