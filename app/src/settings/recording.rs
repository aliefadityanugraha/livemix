//! Recording profile, format tabs and stream route helpers.

use super::*;

pub(crate) fn stream_route(s: &Switcher, destination: &stream::Destination) -> OutputRoute {
    let configured = s.cfg.outputs[destination.source];
    if let Some(source) = destination.direct {
        if matches!(source, SRC_OUTPUT | SRC_PREVIEW | SRC_MV1 | SRC_MV2)
            || source
                .checked_sub(1)
                .is_some_and(|id| s.input(id).is_some())
        {
            return OutputRoute {
                source,
                overlays: matches!(source, SRC_OUTPUT | SRC_PREVIEW),
            };
        }
    }
    configured
}

/// The original's "New File Every" list: None, 1, 5, 10, 15, 20, 30, 60 (minutes).
pub(crate) fn new_file_every(ui: &mut egui::Ui, id: &str, v: &mut u32) -> bool {
    let none = tr(ui, "None");
    let name = |m: u32| {
        if m == 0 {
            none.to_owned()
        } else {
            m.to_string()
        }
    };
    let before = *v;
    egui::ComboBox::from_id_salt(id)
        .width(80.0)
        .selected_text(name(*v))
        .show_ui(ui, |ui| {
            for m in media::NEW_FILE_EVERY {
                ui.selectable_value(v, m, name(m));
            }
        });
    *v != before
}

pub(crate) fn recording_groups() -> &'static [(&'static str, &'static [media::RecordFormat])] {
    use media::RecordFormat::*;
    const WMV: &[media::RecordFormat] = if cfg!(windows) { &[Wmv9, Wmv] } else { &[Wmv] };
    &[
        ("AVI", &[Mjpeg, MagicYuv]),
        ("MPEG-2", &[Mpeg2Ts, Mpeg2Ps]),
        ("WMV", WMV),
        ("WMV Streaming", &[]),
        ("MP4", &[H264, Hevc]),
        ("FFmpeg", &[ProRes, DnxHr, DnxHrMxf]),
        ("VMX AVI", &[]),
        ("MKV", &[H264Mkv, HevcMkv]),
    ]
}

#[allow(dead_code)]
pub(crate) fn recording_format_tabs(ui: &mut egui::Ui, format: &mut media::RecordFormat) -> bool {
    let before = *format;
    ui.horizontal_wrapped(|ui| {
        for &(name, choices) in recording_groups() {
            let active = choices.contains(format)
                || (*format == media::RecordFormat::Wmv9 && name == "WMV" && !choices.is_empty());
            let button = egui::Button::new(name)
                .selected(active)
                .min_size(Vec2::new(48.0, 24.0));
            let response = ui.add_enabled(!choices.is_empty(), button);
            if response.clicked() && !active {
                *format = choices[0];
            }
            if choices.is_empty() {
                response.on_disabled_hover_text("LiveMix has no encoder for this profile.");
            }
        }
    });
    *format != before
}

fn recording_choices_for(format: media::RecordFormat) -> &'static [media::RecordFormat] {
    const EMPTY: &[media::RecordFormat] = &[];
    let groups = recording_groups();
    groups
        .iter()
        .find(|(_, choices)| choices.contains(&format))
        .or_else(|| {
            groups.iter().find(|(name, choices)| {
                format == media::RecordFormat::Wmv9 && *name == "WMV" && !choices.is_empty()
            })
        })
        .or_else(|| groups.iter().find(|(_, choices)| !choices.is_empty()))
        .map_or(EMPTY, |(_, choices)| *choices)
}

pub(crate) fn recording_profile(
    ui: &mut egui::Ui,
    id: &str,
    format: &mut media::RecordFormat,
) -> bool {
    let before = *format;
    let choices = recording_choices_for(*format);
    let label =
        |format: media::RecordFormat| format!("{} · .{}", format.codec(), format.extension());
    egui::ComboBox::from_id_salt(id)
        .width(176.0)
        .selected_text(label(*format))
        .show_ui(ui, |ui| {
            for &codec in choices {
                ui.selectable_value(format, codec, label(codec));
            }
        });
    *format != before
}

#[cfg(test)]
mod tests {
    #[test]
    fn recording_choices_never_panic_for_any_format() {
        use crate::media::RecordFormat::*;
        for format in [
            H264, Hevc, Wmv, Wmv9, Mjpeg, MagicYuv, Mpeg2Ts, Mpeg2Ps, H264Mkv, HevcMkv, ProRes,
            DnxHr, DnxHrMxf,
        ] {
            assert!(
                !super::recording_choices_for(format).is_empty(),
                "{format:?}"
            );
        }
    }
}
