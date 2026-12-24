//! Video call configuration fields and guest/director link helpers.

use super::*;
use crate::video_call;

/// The fields of a video call and the links to give out. `new_room` offers a button for a fresh
/// room, which only makes sense before the call is added.
pub(crate) fn video_call_fields(
    ui: &mut egui::Ui,
    call: &mut video_call::Call,
    new_room: bool,
    input: Option<u32>,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Guests join through VDO.Ninja, a free WebRTC service. Share the guest link; their picture and sound appear in this input. The call goes through the internet and the service's servers.")
        .size(11.0).color(TEXT_DIM));
    egui::Grid::new("video-call-fields")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Room");
            ui.horizontal(|ui| {
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut call.room).desired_width(200.0))
                    .lost_focus();
                if new_room && ui.button("New room").clicked() {
                    call.new_room();
                }
            });
            ui.end_row();
            ui.label("Password");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut call.password)
                        .desired_width(200.0)
                        .hint_text("Optional: letters and digits"),
                )
                .lost_focus();
            ui.end_row();
            ui.label("Show");
            ui.horizontal(|ui| {
                let mut all = call.guest.is_empty();
                if ui.selectable_label(all, "All guests").clicked() {
                    all = true;
                    call.guest.clear();
                    changed = true;
                }
                if ui.selectable_label(!all, "One guest").clicked() && call.guest.is_empty() {
                    call.guest = "guest1".into();
                    changed = true;
                }
                if !call.guest.is_empty() {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut call.guest)
                                .desired_width(110.0)
                                .hint_text("Stream ID"),
                        )
                        .lost_focus();
                }
            });
            ui.end_row();
            ui.label("Server");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut call.domain).desired_width(200.0))
                .lost_focus();
            ui.end_row();
        });
    match call.validate() {
        Err(error) => {
            ui.label(
                RichText::new(error)
                    .size(11.0)
                    .color(Color32::from_rgb(0xff, 0x80, 0x60)),
            );
        }
        Ok(()) => {
            for (label, link) in [
                ("Guest link", call.guest_link()),
                ("Director link", call.director_link()),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.label(RichText::new(&link).size(11.0).color(TEXT_DIM));
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(link.clone());
                    }
                });
            }
            ui.label(RichText::new("Open the director link in a browser to see who is in the room and to control them.").size(10.0).color(TEXT_DIM));
        }
    }
    if ui.checkbox(&mut call.control, "Control guests from LiveMix").on_hover_text(
        "Adds a private API key to the Director link. LiveMix then lists the guests and can mute or disconnect them through the director page, which must stay open in a browser.").changed()
    {
        call.ensure_key();
    }
    if let (true, Some(input)) = (call.control, input) {
        match video_call::state(input) {
            None => {
                ui.label(RichText::new("Starting…").size(11.0).color(TEXT_DIM));
            }
            Some(state) => {
                if !state.status.is_empty() {
                    ui.label(
                        RichText::new(&state.status)
                            .size(11.0)
                            .color(if state.connected {
                                TEXT_DIM
                            } else {
                                Color32::from_rgb(0xff, 0xc0, 0x60)
                            }),
                    );
                } else if state.guests.is_empty() {
                    ui.label(
                        RichText::new("No guests in the room yet.")
                            .size(11.0)
                            .color(TEXT_DIM),
                    );
                }
                for guest in &state.guests {
                    ui.horizontal(|ui| {
                        let name = if guest.label.is_empty() {
                            guest.id.clone()
                        } else {
                            format!("{} ({})", guest.label, guest.id)
                        };
                        ui.label(format!("{} · {name}", guest.slot));
                        let shown = call.guest == guest.id;
                        if ui
                            .selectable_label(shown, if shown { "Showing" } else { "Show only" })
                            .on_hover_text(if shown {
                                "Click to show every guest again"
                            } else {
                                "Show only this guest in the input"
                            })
                            .clicked()
                        {
                            call.guest = if shown {
                                String::new()
                            } else {
                                guest.id.clone()
                            };
                            changed = true;
                        }
                        if ui
                            .button("Mic")
                            .on_hover_text("Switches this guest's microphone on or off in the room")
                            .clicked()
                        {
                            video_call::send(
                                input,
                                video_call::Command::ToggleMic(guest.slot.clone()),
                            );
                        }
                        if ui.button("Hang up").clicked() {
                            video_call::send(
                                input,
                                video_call::Command::Hangup(guest.slot.clone()),
                            );
                        }
                    });
                }
            }
        }
    }
    changed
}
