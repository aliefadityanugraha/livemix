//! Settings → About page (runtime status, FFmpeg, NDI Runtime and license notices).

use super::*;

pub(crate) fn show(ui: &mut egui::Ui, s: &Switcher) {
    ui.label(RichText::new("LiveMix").strong().size(16.0));
    ui.label(tr(ui, "A live video production switcher."));
    ui.add_space(4.0);
    ui.label(format!("Inputs: {}", s.inputs.len()));
    let backend = if cfg!(windows) {
        "Media Foundation"
    } else {
        "AVFoundation"
    };
    ui.label(format!(
        "Video devices: {backend} · Blackmagic driver {}",
        if media::blackmagic_driver_installed() {
            "available"
        } else {
            "not found"
        }
    ));
    ui.label(format!("FFmpeg: {}", crate::stream::ffmpeg_location()));
    ui.label(format!(
        "NDI Runtime: {}",
        crate::ndi::runtime_location().unwrap_or_else(|| "not found".into())
    ));
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(RichText::new("NDI® License & Attribution").strong());
    ui.label(
        RichText::new("NDI® is a registered trademark of Vizrt NDI AB.")
            .size(11.5)
            .color(TEXT_DIM),
    );
    ui.horizontal(|ui| {
        ui.hyperlink_to("ndi.video", "https://ndi.video/");
        ui.label("·");
        ui.hyperlink_to("NDI Legal / License", "https://ndi.video/legal/");
        ui.label("·");
        ui.hyperlink_to("NDI SDK Download", "https://ndi.video/download-ndi-sdk/");
    });
    ui.add_space(4.0);
    egui::CollapsingHeader::new(tr(ui, "View NDI Runtime Notice (NDI-LICENSE.txt)"))
        .default_open(false)
        .show(ui, |ui| {
            let mut notice = include_str!("../../../docs/NDI-LICENSE.txt");
            ui.add(
                egui::TextEdit::multiline(&mut notice)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(10)
                    .desired_width(f32::INFINITY)
                    .interactive(true),
            );
        });
}
