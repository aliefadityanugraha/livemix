//! Shared widgets and the application dialogs.
use super::*;

mod audio_check;
mod caption;
mod categories;
pub(crate) mod gradients;
pub(crate) mod icons;
mod livedata;
mod setup;
pub(crate) mod theme;
mod vertical_editor;
mod video_call;
pub(crate) mod widgets;

pub(crate) use caption::draw_caption_overlay;
pub(crate) use setup::setup_windows;
use vertical_editor::vertical_layout_window;
pub(crate) use video_call::video_call_fields;
use widgets::alert_toast;
pub(crate) use widgets::{gear_btn, gear_icon, setting_toggle};

/// The New button's two windows: "save changes?" (frmCloseConfirm without closing: Save,
/// Discard changes, Cancel) and "New Preset" (frmNewPreset: Resolution and Frame Rate set to the
/// current format — frmNewPreset::d @0x259698 — then OK / Cancel).
pub(crate) fn new_preset_windows(
    ctx: &egui::Context,
    s: &mut Switcher,
    last_autosave: &mut LastAutosave,
) {
    match s.new_step {
        NewStep::Idle | NewStep::WaitingForSave => {}
        NewStep::SaveChanges => {
            let mut next = None;
            egui::Window::new("LiveMix")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    // sr::c passes the preset's name ("Untitled" when never saved) to the question.
                    ui.label(RichText::new(s.preset_name.clone()).strong());
                    ui.label(tr(ui, "Do you wish to save changes to the current preset?"));
                    crate::ui_kit::footer_bar(ui, 0.0, |ui| {
                        if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                            next = Some(0);
                        }
                        if crate::ui_kit::secondary_btn(ui, "Discard changes").clicked() {
                            next = Some(2);
                        }
                        if crate::ui_kit::primary_btn(ui, "Save").clicked() {
                            next = Some(1);
                        }
                    });
                });
            match next {
                Some(1) => {
                    // Go on only when the preset was saved (sr::c → sr::zw).
                    s.new_step = if s.save_preset() {
                        NewStep::Format
                    } else if s.browse_req == Some(media::PickKind::PresetSave) {
                        NewStep::WaitingForSave
                    } else {
                        NewStep::Idle
                    };
                }
                Some(2) => s.new_step = NewStep::Format,
                Some(_) => s.new_step = NewStep::Idle,
                None => {}
            }
        }
        NewStep::Format => {
            let mut ok = false;
            let mut cancel = false;
            egui::Window::new(locale::text(ctx, "New Preset"))
                .id(egui::Id::new("New Preset"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.label(tr(
                        ui,
                        "Create a new blank preset with the following video format",
                    ));
                    ui.add_space(8.0);
                    let (size, rate, il) = s.new_format;
                    egui::Grid::new("new-preset")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(ui, "Resolution"));
                            let (w, h) = OUTPUT_SIZES[(size as usize).min(OUTPUT_SIZES.len() - 1)];
                            egui::ComboBox::from_id_salt("np-res")
                                .width(160.0)
                                .selected_text(format!("{w} x {h}"))
                                .show_ui(ui, |ui| {
                                    // The original's New Preset sizes (ss::e @0x1c9128).
                                    for k in NEW_PRESET_SIZES {
                                        let (w, h) = OUTPUT_SIZES[k as usize];
                                        if ui
                                            .selectable_label(k == size, format!("{w} x {h}"))
                                            .clicked()
                                        {
                                            s.new_format.0 = k;
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label(tr(ui, "Frame Rate"));
                            let cur = NEW_PRESET_RATES
                                .iter()
                                .find(|r| r.1 == rate && r.2 == il)
                                .map(|r| r.0)
                                .unwrap_or("59.94i");
                            egui::ComboBox::from_id_salt("np-rate")
                                .width(160.0)
                                .selected_text(cur)
                                .show_ui(ui, |ui| {
                                    for (name, r, i) in NEW_PRESET_RATES {
                                        if ui.selectable_label(r == rate && i == il, name).clicked()
                                        {
                                            s.new_format.1 = r;
                                            s.new_format.2 = i;
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                    crate::ui_kit::footer_bar(ui, 0.0, |ui| {
                        if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                            cancel = true;
                        }
                        if crate::ui_kit::primary_btn(ui, "OK").clicked() {
                            ok = true;
                        }
                    });
                });
            if ok {
                let (size, rate, il) = s.new_format;
                s.new_step = NewStep::Idle;
                last_autosave.flush(s);
                s.new_preset_with(size, rate, il);
            } else if cancel {
                s.new_step = NewStep::Idle;
            }
        }
    }
}

pub(crate) fn dialogs(
    ctx: &egui::Context,
    s: &mut Switcher,
    graphics_adapter: &str,
    encoder: &str,
    program_path: &str,
    mixer: &mut MixerControls,
    controls: &mut controls::Controls,
    last_autosave: &mut LastAutosave,
) {
    let t = ctx.input(|input| input.time);
    replay_windows(ctx, s, t);
    cammatch::window(ctx, s);
    crate::gt::editor::title_editor_window(ctx, s);
    if let Some(report) = &s.import_report {
        let mut open = true;
        let mut close = false;
        let screen = ctx.screen_rect();
        egui::Window::new(locale::text(ctx, "Project Import Report"))
            .id(egui::Id::new("Project Import Report"))
            .open(&mut open)
            .collapsible(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(560.0)
            .max_size([
                (screen.width() - 32.0).max(380.0).min(640.0),
                (screen.height() - 48.0).max(260.0),
            ])
            .show(ctx, |ui| {
                ui.label(report.path.display().to_string());
                ui.label(format!(
                    "{} input slots · {} unsupported types · {} missing asset references",
                    report.inputs,
                    report.unsupported.len(),
                    report.missing.len()
                ));
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        if !report.unsupported.is_empty() {
                            ui.heading("Unsupported inputs replaced by blanks");
                            for input in &report.unsupported {
                                ui.label(input);
                            }
                        }
                        if !report.missing.is_empty() {
                            ui.heading("Missing assets");
                            for (input, asset) in &report.missing {
                                ui.label(RichText::new(input).strong());
                                ui.label(asset);
                            }
                        }
                    });
                crate::ui_kit::footer_bar(ui, 0.0, |ui| {
                    close = crate::ui_kit::primary_btn(ui, "Done").clicked();
                });
            });
        if !open || close {
            s.import_report = None;
        }
    }
    srt_output_dialog(ctx, s);
    new_preset_windows(ctx, s, last_autosave);
    setup_windows(ctx, s);
    // RecordingConfirm (config default True): "Stop Recording?" Yes / No (ConfirmRecording @0x250d10).
    if let Some(kind) = s.confirm_stop {
        egui::Window::new(locale::text(ctx, "Confirm"))
            .id(egui::Id::new("Confirm"))
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .max_size([460.0, (ctx.screen_rect().height() - 48.0).max(160.0)])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Stop {kind}?"))
                        .size(15.0)
                        .color(Color32::WHITE),
                );
                crate::ui_kit::footer_bar(ui, 0.0, |ui| {
                    if crate::ui_kit::secondary_btn(ui, "No").clicked() {
                        s.confirm_stop = None;
                    }
                    if crate::ui_kit::primary_btn(ui, "Yes").clicked() {
                        if kind == "Recording" {
                            s.rec = None;
                        } else {
                            s.multicorder = None;
                        }
                        s.confirm_stop = None;
                    }
                });
            });
    }
    if s.add_dialog.open {
        let mut open = true;
        let mut done = false;
        let add_w = (ctx.screen_rect().width() - 32.0).clamp(680.0, 960.0);
        let nav_w = 188.0_f32;
        let body_height = (ctx.screen_rect().height() - 150.0).clamp(360.0, 560.0);
        egui::Window::new(locale::text(ctx, "Add Input"))
            .id(egui::Id::new("Input Select-v3"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .max_size([add_w, (ctx.screen_rect().height() - 48.0).max(300.0)])
            .show(ctx, |ui| {
            ui.set_width(add_w);
            ui.set_max_width(add_w);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.horizontal_top(|ui| {
                // Left dark sidebar with Search box + flat full-width rows
                crate::ui_kit::sidebar_pane(ui, nav_w, body_height, |ui, nav_h| {
                    let search_id = egui::Id::new("add-input-search");
                    let mut query = ui
                        .ctx()
                        .data(|d| d.get_temp::<String>(search_id))
                        .unwrap_or_default();
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        let box_w = if query.is_empty() {
                            nav_w - 16.0
                        } else {
                            nav_w - 38.0
                        };
                        ui.add_sized(
                            [box_w, 22.0],
                            egui::TextEdit::singleline(&mut query)
                                .hint_text(tr(ui, "Search inputs...")),
                        );
                        if !query.is_empty()
                            && ui
                                .add_sized([18.0, 22.0], egui::Button::new("x"))
                                .on_hover_text(tr(ui, "Clear search"))
                                .clicked()
                        {
                            query.clear();
                        }
                    });
                    ui.add_space(4.0);
                    crate::ui_kit::divider(ui);
                    let q_lower = query.trim().to_ascii_lowercase();
                    ui.ctx().data_mut(|d| d.insert_temp(search_id, query));

                    egui::ScrollArea::vertical()
                        .id_salt("input-select-types")
                        .auto_shrink([false, false])
                        .max_height((nav_h - 38.0).max(120.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                            let mut shown = 0usize;
                            for (n, k) in ADD_KINDS.into_iter().enumerate() {
                                if !k.available() {
                                    continue;
                                }
                                if !q_lower.is_empty() {
                                    let hay_label = k.label().to_ascii_lowercase();
                                    let hay_help = k.help().to_ascii_lowercase();
                                    if !hay_label.contains(&q_lower) && !hay_help.contains(&q_lower)
                                    {
                                        continue;
                                    }
                                } else if n == ORIGINAL_ADD_KINDS {
                                    ui.add_space(6.0);
                                    crate::ui_kit::divider(ui);
                                    ui.horizontal(|ui| {
                                        ui.add_space(14.0);
                                        ui.label(
                                            RichText::new(tr(ui, "Extras"))
                                                .size(10.0)
                                                .color(TEXT_DIM),
                                        );
                                    });
                                    ui.add_space(2.0);
                                }
                                shown += 1;
                                let active = s.add_dialog.kind == k;
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(nav_w, 28.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if active {
                                    ui.painter()
                                        .rect_filled(rect, 0.0, crate::ui_kit::NAV_ACTIVE_BG);
                                } else if resp.hovered() {
                                    ui.painter()
                                        .rect_filled(rect, 0.0, Color32::from_white_alpha(18));
                                }
                                let fg = if active {
                                    Color32::WHITE
                                } else if k.available() {
                                    ui.visuals().text_color()
                                } else {
                                    TEXT_DIM.gamma_multiply(0.65)
                                };
                                let mut text = RichText::new(tr(ui, k.label()))
                                    .size(12.5)
                                    .color(fg);
                                if active {
                                    text = text.strong();
                                }
                                if !k.available() {
                                    text = text.italics();
                                }
                                let icon = match k {
                                    AddKind::VideoFile
                                    | AddKind::Dvd
                                    | AddKind::List
                                    | AddKind::PowerPoint
                                    | AddKind::TestVideo => crate::ui::icons::Icon::Playlist,
                                    AddKind::Camera | AddKind::TestCamera => {
                                        crate::ui::icons::Icon::Camera
                                    }
                                    AddKind::AudioFile | AddKind::AudioInput => {
                                        crate::ui::icons::Icon::Sliders
                                    }
                                    AddKind::ImageFile
                                    | AddKind::ImageSequence
                                    | AddKind::Photos
                                    | AddKind::Colour
                                    | AddKind::TestImage => crate::ui::icons::Icon::Palette,
                                    AddKind::Title | AddKind::Teleprompter => {
                                        crate::ui::icons::Icon::Title
                                    }
                                    AddKind::WebBrowser
                                    | AddKind::VideoCall
                                    | AddKind::Zoom
                                    | AddKind::Telestrator => crate::ui::icons::Icon::External,
                                    AddKind::StreamSrt | AddKind::SonySrt => {
                                        crate::ui::icons::Icon::Stream
                                    }
                                    AddKind::Desktop => crate::ui::icons::Icon::Maximize,
                                    AddKind::VirtualSet | AddKind::Mix => {
                                        crate::ui::icons::Icon::MultiCam
                                    }
                                    AddKind::Replay | AddKind::VideoDelay => {
                                        crate::ui::icons::Icon::Replay
                                    }
                                    AddKind::Clock => crate::ui::icons::Icon::Clock,
                                    AddKind::HyperDeck => crate::ui::icons::Icon::Record,
                                };
                                let icon_r = egui::Rect::from_center_size(
                                    egui::pos2(rect.left() + 14.0, rect.center().y),
                                    Vec2::splat(12.0),
                                );
                                crate::ui::icons::paint(ui.painter(), icon_r, icon, fg);
                                let galley = egui::WidgetText::from(text).into_galley(
                                    ui,
                                    Some(egui::TextWrapMode::Truncate),
                                    (nav_w - 38.0).max(40.0),
                                    egui::TextStyle::Button,
                                );
                                ui.painter().galley(
                                    egui::pos2(
                                        rect.left() + 26.0,
                                        rect.center().y - galley.size().y / 2.0,
                                    ),
                                    galley,
                                    fg,
                                );
                                if resp.clicked() {
                                    s.add_dialog.device = 0;
                                    s.add_dialog.kind = k;
                                    if k == AddKind::Desktop {
                                        s.add_dialog.ndi_scan = true;
                                    }
                                    s.dialog_error.clear();
                                }
                            }
                            if shown == 0 {
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new(tr(ui, "No matching input"))
                                            .size(11.5)
                                            .color(TEXT_DIM),
                                    );
                                });
                            }
                        });
                });
                crate::ui_kit::vertical_divider(ui, body_height);
                let right_pane_w = (add_w - nav_w - 33.0).max(420.0);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(right_pane_w);
                    ui.set_max_width(right_pane_w);
                    ui.set_height((body_height - 24.0).max(200.0));
                    ui.spacing_mut().item_spacing = Vec2::splat(7.0);
                    // Header help banner matching screenshot
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x16, 0x1a, 0x22))
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width((right_pane_w - 24.0).max(200.0));
                            ui.label(
                                RichText::new(tr(ui, s.add_dialog.kind.label()))
                                    .strong()
                                    .size(14.0)
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new(s.add_dialog.kind.help())
                                    .color(TEXT_DIM)
                                    .size(11.5),
                            );
                        });
                    ui.horizontal(|ui| {
                        ui.label(tr(ui, "Name"));
                        ui.add(
                            egui::TextEdit::singleline(&mut s.add_dialog.name)
                                .desired_width((right_pane_w - 56.0).max(160.0)),
                        );
                    });
                    match s.add_dialog.kind {
                        AddKind::Title => {
                            let cat_id = egui::Id::new("title-browser-category");
                            let prev_title_id = egui::Id::new("title-browser-preview-title");
                            let prev_sub_id = egui::Id::new("title-browser-preview-sub");
                            let doc_cache_id = egui::Id::new("title-browser-doc-cache");
                            let user_cache_id = egui::Id::new("user-titles-cache");

                            let mut cat: usize = ui.ctx().data(|d| d.get_temp(cat_id)).unwrap_or(0);
                            let mut prev_title: String = ui
                                .ctx()
                                .data(|d| d.get_temp(prev_title_id))
                                .unwrap_or_default();
                            let mut prev_sub: String = ui
                                .ctx()
                                .data(|d| d.get_temp(prev_sub_id))
                                .unwrap_or_default();
                            let mut user_titles: Vec<std::path::PathBuf> =
                                ui.ctx().data_mut(|d| {
                                    d.get_temp_mut_or_insert_with(
                                        user_cache_id,
                                        crate::gt::list_user_titles,
                                    )
                                    .clone()
                                });
                            let user_dir = crate::gt::user_titles_dir();

                            // Top live-preview text fields (updates every thumbnail card live!)
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Title:"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut prev_title)
                                        .desired_width(180.0)
                                        .hint_text("Selamat Datang"),
                                );
                                ui.add_space(10.0);
                                ui.label(tr(ui, "Subtitle:"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut prev_sub)
                                        .desired_width(160.0)
                                        .hint_text("Subtitle"),
                                );
                            });

                            // Category filter bar
                            ui.add_space(4.0);
                            const CATS: [&str; 5] = [
                                "All",
                                "Basic",
                                "News",
                                "Event",
                                "My Templates",
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for (i, name) in CATS.iter().enumerate() {
                                    let active = cat == i;
                                    let fill = if active {
                                        crate::ui_kit::NAV_ACTIVE_BG
                                    } else {
                                        ui.visuals().widgets.inactive.weak_bg_fill
                                    };
                                    let fg = if active {
                                        Color32::WHITE
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, name)).size(11.5).color(fg),
                                            )
                                            .fill(fill)
                                            .min_size(Vec2::new(56.0, 22.0))
                                            .corner_radius(2.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        cat = i;
                                    }
                                }
                                ui.add_space(6.0);
                                if ui
                                    .small_button(tr(ui, "Refresh"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    user_titles = crate::gt::list_user_titles();
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(user_cache_id, user_titles.clone());
                                        d.remove::<std::collections::HashMap<
                                            String,
                                            Option<std::sync::Arc<crate::gt::Document>>,
                                        >>(doc_cache_id);
                                    });
                                }
                                if ui
                                    .small_button(tr(ui, "Open Folder"))
                                    .on_hover_text(user_dir.display().to_string())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    let _ = std::fs::create_dir_all(&user_dir);
                                    #[cfg(windows)]
                                    {
                                        let _ = std::process::Command::new("explorer")
                                            .arg(&user_dir)
                                            .spawn();
                                    }
                                    #[cfg(target_os = "macos")]
                                    {
                                        let _ = std::process::Command::new("open")
                                            .arg(&user_dir)
                                            .spawn();
                                    }
                                    #[cfg(target_os = "linux")]
                                    {
                                        let _ = std::process::Command::new("xdg-open")
                                            .arg(&user_dir)
                                            .spawn();
                                    }
                                }
                            });

                            // Collect items matching the selected category
                            let builtin_cat = |id: &str| -> usize {
                                match id {
                                    "builtin:lower-third-clean" | "builtin:minimal-headline" => 1,
                                    "builtin:breaking-banner" => 2,
                                    "builtin:lower-third-gold" => 3,
                                    _ => 1,
                                }
                            };
                            let mut items: Vec<(String, String)> = Vec::new();
                            if cat != 4 {
                                for (id, label, _) in crate::gt::BUILTIN_TITLES {
                                    if cat == 0 || builtin_cat(id) == cat {
                                        items.push((id.to_owned(), label.to_owned()));
                                    }
                                }
                            }
                            if cat == 0 || cat == 4 {
                                for p in &user_titles {
                                    let full = p.to_string_lossy().into_owned();
                                    let stem = p
                                        .file_stem()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned();
                                    items.push((full, stem));
                                }
                            }

                            // Cache parsed Documents so thumbnails render smoothly without re-parsing every frame
                            let mut cache: std::collections::HashMap<
                                String,
                                Option<std::sync::Arc<crate::gt::Document>>,
                            > = ui
                                .ctx()
                                .data(|d| d.get_temp(doc_cache_id))
                                .unwrap_or_default();

                            // Build preview text override map
                            let mut preview_texts = std::collections::BTreeMap::new();
                            if !prev_title.trim().is_empty() {
                                preview_texts.insert("Title".to_owned(), prev_title.clone());
                                preview_texts.insert("Headline".to_owned(), prev_title.clone());
                            }
                            if !prev_sub.trim().is_empty() {
                                preview_texts.insert("Subtitle".to_owned(), prev_sub.clone());
                            }

                            // Scrollable 3-column thumbnail grid filling the full right pane width
                            ui.add_space(4.0);
                            let grid_outer_w = right_pane_w - 4.0;
                            egui::Frame::new()
                                .fill(Color32::from_rgb(0x11, 0x14, 0x1a))
                                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                                .corner_radius(3.0)
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    let avail_w = (grid_outer_w - 20.0).max(420.0);
                                    ui.set_width(avail_w);
                                    let cols = if avail_w >= 540.0 { 3 } else { 2 };
                                    let gap = 12.0_f32;
                                    let card_w =
                                        ((avail_w - gap * (cols as f32 - 1.0) - 14.0) / cols as f32)
                                            .clamp(165.0, 260.0);
                                    let thumb_h = (card_w * 9.0 / 16.0).round();

                                    egui::ScrollArea::vertical()
                                        .id_salt("title-thumb-grid-scroll")
                                        .auto_shrink([false, false])
                                        .max_width(avail_w)
                                        .max_height((body_height - 150.0).clamp(280.0, 420.0))
                                        .show(ui, |ui| {
                                            if items.is_empty() {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "No templates here yet. Drop .json or .gtzip files into {}",
                                                        user_dir.display()
                                                    ))
                                                    .size(11.5)
                                                    .color(TEXT_DIM),
                                                );
                                            } else {
                                                egui::Grid::new("title-thumb-grid")
                                                    .num_columns(cols)
                                                    .spacing([gap, 10.0])
                                                    .show(ui, |ui| {
                                                        for (idx, (path_key, label)) in
                                                            items.iter().enumerate()
                                                        {
                                                            let selected =
                                                                s.add_dialog.path == *path_key;
                                                            let doc = cache
                                                                .entry(path_key.clone())
                                                                .or_insert_with(|| {
                                                                    crate::gt::Document::load(
                                                                        std::path::Path::new(
                                                                            path_key,
                                                                        ),
                                                                    )
                                                                    .ok()
                                                                    .map(std::sync::Arc::new)
                                                                })
                                                                .clone();

                                                            let (cell, resp) = ui
                                                                .allocate_exact_size(
                                                                    Vec2::new(
                                                                        card_w,
                                                                        thumb_h + 22.0,
                                                                    ),
                                                                    Sense::click(),
                                                                );
                                                            let resp = resp.on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            );
                                                            let thumb_rect =
                                                                egui::Rect::from_min_size(
                                                                    cell.min,
                                                                    Vec2::new(card_w, thumb_h),
                                                                );
                                                            let p = ui.painter();
                                                            // Slate studio preview backdrop
                                                            p.rect_filled(
                                                                thumb_rect,
                                                                3.0,
                                                                Color32::from_rgb(0x3a, 0x41, 0x4e),
                                                            );
                                                            if let Some(d) = doc {
                                                                let clipped =
                                                                    ui.painter_at(thumb_rect);
                                                                d.draw_with(
                                                                    &clipped,
                                                                    thumb_rect,
                                                                    1.0,
                                                                    &preview_texts,
                                                                    crate::gt::Cue::Rest,
                                                                    &[],
                                                                    &std::collections::HashMap::new(),
                                                                    0.0,
                                                                );
                                                            } else {
                                                                p.text(
                                                                    thumb_rect.center(),
                                                                    egui::Align2::CENTER_CENTER,
                                                                    "Preview unavailable",
                                                                    egui::FontId::proportional(
                                                                        10.5,
                                                                    ),
                                                                    TEXT_DIM,
                                                                );
                                                            }
                                                            let stroke = if selected {
                                                                Stroke::new(
                                                                    2.0_f32,
                                                                    Color32::from_rgb(
                                                                        0x3b, 0x82, 0xf6,
                                                                    ),
                                                                )
                                                            } else if resp.hovered() {
                                                                Stroke::new(
                                                                    1.5_f32,
                                                                    Color32::from_white_alpha(140),
                                                                )
                                                            } else {
                                                                Stroke::new(
                                                                    1.0_f32,
                                                                    Color32::from_white_alpha(30),
                                                                )
                                                            };
                                                            p.rect_stroke(
                                                                thumb_rect,
                                                                3.0,
                                                                stroke,
                                                                egui::StrokeKind::Inside,
                                                            );
                                                            p.text(
                                                                egui::pos2(
                                                                    cell.center().x,
                                                                    thumb_rect.bottom() + 11.0,
                                                                ),
                                                                egui::Align2::CENTER_CENTER,
                                                                label,
                                                                egui::FontId::proportional(11.5),
                                                                if selected {
                                                                    Color32::WHITE
                                                                } else {
                                                                    ui.visuals().text_color()
                                                                },
                                                            );
                                                            if resp.clicked() {
                                                                s.add_dialog.path =
                                                                    path_key.clone();
                                                                if s.add_dialog
                                                                    .name
                                                                    .trim()
                                                                    .is_empty()
                                                                {
                                                                    s.add_dialog.name =
                                                                        label.clone();
                                                                }
                                                            }
                                                            if (idx + 1) % cols == 0 {
                                                                ui.end_row();
                                                            }
                                                        }
                                                    });
                                            }
                                        });
                                });

                            ui.ctx().data_mut(|d| {
                                d.insert_temp(cat_id, cat);
                                d.insert_temp(prev_title_id, prev_title);
                                d.insert_temp(prev_sub_id, prev_sub);
                                d.insert_temp(doc_cache_id, cache);
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Custom File"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut s.add_dialog.path)
                                        .desired_width(240.0)
                                        .hint_text(".gtzip or .json"),
                                );
                                if ui
                                    .button("Browse…")
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    s.browse_req = Some(media::PickKind::Title);
                                }
                                if ui
                                    .button(tr(ui, "New Title…"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Create a new JSON title template in the visual editor"))
                                    .clicked()
                                {
                                    crate::gt::editor::open_new(ui.ctx());
                                }
                                let sel_path = s.add_dialog.path.trim().to_owned();
                                if !sel_path.is_empty()
                                    && ui
                                        .button(tr(ui, "Edit Design…"))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                {
                                    crate::gt::editor::open_from_source(ui.ctx(), &sel_path, None);
                                }
                            });
                        }
                        AddKind::VirtualSet => {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr(ui, "Choose a Virtual Set Layout"))
                                    .strong()
                                    .size(12.5)
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(4.0);

                            struct VsPreset {
                                name: &'static str,
                                desc: &'static str,
                                bg_top: Color32,
                                bg_bot: Color32,
                                accent: Color32,
                                l1: [f32; 4], // normalized x, y, w, h
                                l2: [f32; 4],
                                desk_h: f32,
                            }
                            let presets: [VsPreset; 6] = [
                                VsPreset {
                                    name: "Dual Talk Show",
                                    desc: "2 presenters · Studio desk",
                                    bg_top: Color32::from_rgb(0x16, 0x24, 0x3b),
                                    bg_bot: Color32::from_rgb(0x0b, 0x11, 0x1c),
                                    accent: Color32::from_rgb(0x3b, 0x82, 0xf6),
                                    l1: [0.06, 0.24, 0.40, 0.56],
                                    l2: [0.54, 0.24, 0.40, 0.56],
                                    desk_h: 0.20,
                                },
                                VsPreset {
                                    name: "News Anchor Desk",
                                    desc: "Center anchor + side screen",
                                    bg_top: Color32::from_rgb(0x1e, 0x29, 0x45),
                                    bg_bot: Color32::from_rgb(0x0c, 0x12, 0x20),
                                    accent: Color32::from_rgb(0xef, 0x44, 0x44),
                                    l1: [0.22, 0.18, 0.46, 0.62],
                                    l2: [0.66, 0.16, 0.28, 0.34],
                                    desk_h: 0.22,
                                },
                                VsPreset {
                                    name: "Interview Split",
                                    desc: "Host left + guest right",
                                    bg_top: Color32::from_rgb(0x1f, 0x22, 0x33),
                                    bg_bot: Color32::from_rgb(0x0e, 0x10, 0x18),
                                    accent: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                                    l1: [0.05, 0.20, 0.46, 0.62],
                                    l2: [0.55, 0.25, 0.39, 0.54],
                                    desk_h: 0.16,
                                },
                                VsPreset {
                                    name: "Podcast Studio",
                                    desc: "Balanced dual camera seats",
                                    bg_top: Color32::from_rgb(0x2a, 0x1f, 0x19),
                                    bg_bot: Color32::from_rgb(0x12, 0x0e, 0x0c),
                                    accent: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                                    l1: [0.08, 0.22, 0.39, 0.58],
                                    l2: [0.53, 0.22, 0.39, 0.58],
                                    desk_h: 0.18,
                                },
                                VsPreset {
                                    name: "Solo + Wall Screen",
                                    desc: "Presenter + presentation wall",
                                    bg_top: Color32::from_rgb(0x12, 0x2a, 0x2e),
                                    bg_bot: Color32::from_rgb(0x0a, 0x15, 0x18),
                                    accent: Color32::from_rgb(0x10, 0xb9, 0x81),
                                    l1: [0.06, 0.22, 0.42, 0.62],
                                    l2: [0.52, 0.16, 0.42, 0.46],
                                    desk_h: 0.14,
                                },
                                VsPreset {
                                    name: "Stage Panel",
                                    desc: "Wide event stage · 2 boxes",
                                    bg_top: Color32::from_rgb(0x22, 0x1a, 0x35),
                                    bg_bot: Color32::from_rgb(0x0d, 0x0a, 0x16),
                                    accent: Color32::from_rgb(0x06, 0xb6, 0xd4),
                                    l1: [0.04, 0.24, 0.38, 0.54],
                                    l2: [0.58, 0.24, 0.38, 0.54],
                                    desk_h: 0.18,
                                },
                            ];

                            let avail_w = ui.available_width().max(360.0);
                            let cols = 3usize;
                            let gap = 10.0_f32;
                            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
                                .clamp(120.0, 210.0);
                            let preview_h = (card_w * 9.0 / 16.0).round();

                            for row in 0..2 {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for col in 0..cols {
                                        let idx = row * cols + col;
                                        let p = &presets[idx];
                                        let selected = s.add_dialog.virtual_set_preset == idx;
                                        let card_h = preview_h + 44.0;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(card_w, card_h),
                                            Sense::click(),
                                        );
                                        let resp =
                                            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                        let painter = ui.painter();

                                        // Card background
                                        painter.rect_filled(
                                            rect,
                                            6.0,
                                            if selected {
                                                Color32::from_rgb(0x1b, 0x2a, 0x42)
                                            } else {
                                                Color32::from_rgb(0x14, 0x18, 0x20)
                                            },
                                        );
                                        let stroke = if selected {
                                            Stroke::new(2.0_f32, Color32::from_rgb(0x3b, 0x82, 0xf6))
                                        } else if resp.hovered() {
                                            Stroke::new(1.5_f32, Color32::from_rgb(0x47, 0x55, 0x69))
                                        } else {
                                            Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d))
                                        };
                                        painter.rect_stroke(
                                            rect,
                                            6.0,
                                            stroke,
                                            egui::StrokeKind::Inside,
                                        );

                                        // 16:9 Preview canvas
                                        let pr = egui::Rect::from_min_size(
                                            rect.min + Vec2::new(4.0, 4.0),
                                            Vec2::new(card_w - 8.0, preview_h - 4.0),
                                        );
                                        let mut mesh = egui::epaint::Mesh::default();
                                        mesh.colored_vertex(pr.left_top(), p.bg_top);
                                        mesh.colored_vertex(pr.right_top(), p.bg_top);
                                        mesh.colored_vertex(pr.right_bottom(), p.bg_bot);
                                        mesh.colored_vertex(pr.left_bottom(), p.bg_bot);
                                        mesh.add_triangle(0, 1, 2);
                                        mesh.add_triangle(0, 2, 3);
                                        painter.add(egui::Shape::mesh(mesh));

                                        // Subtle accent glow strip on horizon
                                        let hy = pr.top() + pr.height() * 0.68;
                                        painter.line_segment(
                                            [egui::pos2(pr.left(), hy), egui::pos2(pr.right(), hy)],
                                            Stroke::new(
                                                1.5_f32,
                                                Color32::from_rgba_unmultiplied(
                                                    p.accent.r(),
                                                    p.accent.g(),
                                                    p.accent.b(),
                                                    120,
                                                ),
                                            ),
                                        );

                                        // Presenter / Layer boxes
                                        let draw_layer = |coords: [f32; 4], lbl: &str| {
                                            let lr = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    pr.left() + coords[0] * pr.width(),
                                                    pr.top() + coords[1] * pr.height(),
                                                ),
                                                Vec2::new(
                                                    coords[2] * pr.width(),
                                                    coords[3] * pr.height(),
                                                ),
                                            );
                                            painter.rect_filled(
                                                lr,
                                                3.0,
                                                Color32::from_rgba_unmultiplied(
                                                    0x0f, 0x17, 0x2a, 210,
                                                ),
                                            );
                                            painter.rect_stroke(
                                                lr,
                                                3.0,
                                                Stroke::new(1.0_f32, p.accent),
                                                egui::StrokeKind::Inside,
                                            );
                                            painter.text(
                                                lr.center(),
                                                egui::Align2::CENTER_CENTER,
                                                lbl,
                                                egui::FontId::proportional(9.5),
                                                Color32::from_white_alpha(200),
                                            );
                                        };
                                        draw_layer(p.l1, "Cam A");
                                        draw_layer(p.l2, if idx == 1 || idx == 4 { "Screen" } else { "Cam B" });

                                        // Foreground desk bar
                                        let dh = p.desk_h * pr.height();
                                        let dr = egui::Rect::from_min_size(
                                            egui::pos2(pr.left() + 2.0, pr.bottom() - dh),
                                            Vec2::new(pr.width() - 4.0, dh),
                                        );
                                        painter.rect_filled(
                                            dr,
                                            2.0,
                                            Color32::from_rgba_unmultiplied(0x1f, 0x29, 0x37, 235),
                                        );

                                        // Title & subtitle
                                        painter.text(
                                            egui::pos2(rect.left() + 8.0, pr.bottom() + 14.0),
                                            egui::Align2::LEFT_CENTER,
                                            tr(ui, p.name),
                                            egui::FontId::proportional(11.5),
                                            Color32::WHITE,
                                        );
                                        painter.text(
                                            egui::pos2(rect.left() + 8.0, pr.bottom() + 29.0),
                                            egui::Align2::LEFT_CENTER,
                                            tr(ui, p.desc),
                                            egui::FontId::proportional(9.5),
                                            TEXT_DIM,
                                        );

                                        if resp.clicked() {
                                            s.add_dialog.virtual_set_preset = idx;
                                            if s.add_dialog.name.trim().is_empty()
                                                || presets
                                                    .iter()
                                                    .any(|x| x.name == s.add_dialog.name.trim())
                                            {
                                                s.add_dialog.name = p.name.to_owned();
                                            }
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }

                            ui.label(
                                RichText::new(tr(
                                    ui,
                                    "After adding, open Input Settings → Layers to assign your cameras, backdrop, and foreground.",
                                ))
                                .size(11.0)
                                .color(TEXT_DIM),
                            );
                        }
                        AddKind::Colour => {
                            // The original's Colour tab: Colour / Transparent / Colour Bars.
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut s.add_dialog.colour_mode, 0, "Colour");
                                ui.radio_value(&mut s.add_dialog.colour_mode, 1, "Transparent");
                                ui.radio_value(&mut s.add_dialog.colour_mode, 2, "Colour Bars");
                            });
                            if s.add_dialog.colour_mode == 0 {
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Colour"));
                                    ui.color_edit_button_srgba(&mut s.add_dialog.colour);
                                });
                            }
                        }
                        AddKind::List => {
                            ui.horizontal(|ui| {
                                if ui.button("Add…").clicked() {
                                    s.browse_req = Some(media::PickKind::VideoMany);
                                }
                                if ui.button("Shuffle").clicked() {
                                    // simple shuffle (the original's "Shuffle" button)
                                    let n = s.add_dialog.list.len();
                                    let mut seed = (ui.input(|i| i.time) * 1000.0) as u64 | 1;
                                    for i in (1..n).rev() {
                                        seed ^= seed << 13;
                                        seed ^= seed >> 7;
                                        seed ^= seed << 17;
                                        s.add_dialog.list.swap(i, (seed % (i as u64 + 1)) as usize);
                                    }
                                }
                                if ui.button("Clear").clicked() {
                                    s.add_dialog.list.clear();
                                }
                            });
                            let mut remove = None;
                            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                                for (k, p) in s.add_dialog.list.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.small_button("Remove").clicked() {
                                            remove = Some(k);
                                        }
                                        let name = std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                                        ui.label(RichText::new(format!("{}. {}", k + 1, name)).size(11.0));
                                    });
                                }
                            });
                            if let Some(k) = remove {
                                s.add_dialog.list.remove(k);
                            }
                            if s.add_dialog.list.is_empty() {
                                ui.label(RichText::new("No videos yet — press Add…").size(11.0).color(TEXT_DIM));
                            }
                        }
                        AddKind::ImageSequence | AddKind::Photos => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Folder"));
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.folder).desired_width(190.0));
                                if ui.button("Browse…").clicked() {
                                    s.browse_req = Some(media::PickKind::Folder);
                                }
                            });
                        }
                        AddKind::Desktop => {
                            let d = &mut s.add_dialog;
                            let tab_id = egui::Id::new("desktop-capture-tab");
                            let grid_id = egui::Id::new("desktop-capture-grid");
                            let thumbs_id = egui::Id::new("desktop-capture-thumbs");
                            let attempted_id = egui::Id::new("desktop-capture-attempted");
                            let rx_id = egui::Id::new("desktop-capture-thumb-rx");

                            let mut tab: u8 = ui.ctx().data(|data| data.get_temp(tab_id)).unwrap_or(1);
                            let mut grid_mode: bool = ui.ctx().data(|data| data.get_temp(grid_id)).unwrap_or(true);
                            let mut thumbs: std::collections::HashMap<String, egui::TextureHandle> =
                                ui.ctx().data(|data| data.get_temp(thumbs_id)).unwrap_or_default();
                            let mut attempted: std::collections::HashSet<String> =
                                ui.ctx().data(|data| data.get_temp(attempted_id)).unwrap_or_default();

                            // Poll background thumbnail worker without blocking the UI thread.
                            type ThumbMsg = (String, Option<(usize, usize, Vec<u8>)>);
                            type ThumbRx = std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<ThumbMsg>>>;
                            let existing_rx: Option<ThumbRx> = ui.ctx().data(|data| data.get_temp(rx_id));
                            let mut rx_done = false;
                            if let Some(rx) = &existing_rx {
                                if let Ok(guard) = rx.lock() {
                                    loop {
                                        match guard.try_recv() {
                                            Ok((key, Some((w, h, rgba)))) => {
                                                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                                                let tex = ui.ctx().load_texture(
                                                    format!("desk-thumb-{key}"),
                                                    img,
                                                    egui::TextureOptions::LINEAR,
                                                );
                                                thumbs.insert(key, tex);
                                                ui.ctx().request_repaint();
                                            }
                                            Ok((key, None)) => {
                                                attempted.insert(key);
                                            }
                                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                                rx_done = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            if rx_done {
                                ui.ctx().data_mut(|data| data.remove::<ThumbRx>(rx_id));
                            }

                            // Collect local monitor & window entries
                            let mut local_entries: Vec<(Option<String>, String, String, String)> = Vec::new();
                            if d.desktop_monitors.is_empty() {
                                local_entries.push((
                                    None,
                                    crate::media_common::desktop_monitor_target(0),
                                    "Monitor 1 (Primary)".into(),
                                    "DISPLAY".into(),
                                ));
                            } else {
                                for (idx, &[_, _, w, h]) in d.desktop_monitors.iter().enumerate() {
                                    let target = crate::media_common::desktop_monitor_target(idx);
                                    let label = if idx == 0 {
                                        format!("Display 1 ({w}×{h})")
                                    } else {
                                        format!("Display {} ({w}×{h})", idx + 1)
                                    };
                                    local_entries.push((
                                        if idx == 0 { None } else { Some(target.clone()) },
                                        target,
                                        label,
                                        "DISPLAY".into(),
                                    ));
                                }
                            }
                            for win in &d.desktop_windows {
                                let target = crate::media_common::desktop_window_target(win);
                                local_entries.push((
                                    Some(target.clone()),
                                    target,
                                    win.title.clone(),
                                    "WINDOW".into(),
                                ));
                            }

                            // Capture each local thumbnail at most once per open/Refresh (prevents 60 fps spawn loop).
                            if tab == 1 && (existing_rx.is_none() || rx_done) {
                                let missing: Vec<String> = local_entries
                                    .iter()
                                    .map(|(_, key, _, _)| key.clone())
                                    .filter(|key| !thumbs.contains_key(key) && !attempted.contains(key))
                                    .collect();
                                if !missing.is_empty() {
                                    for key in &missing {
                                        attempted.insert(key.clone());
                                    }
                                    let (tx, rx) = std::sync::mpsc::channel::<ThumbMsg>();
                                    let ctx_clone = ui.ctx().clone();
                                    std::thread::spawn(move || {
                                        for key in missing {
                                            let res = media::desktop_target_thumbnail(&key);
                                            if tx.send((key, res)).is_err() {
                                                break;
                                            }
                                            ctx_clone.request_repaint();
                                        }
                                    });
                                    ui.ctx().data_mut(|data| {
                                        data.insert_temp(rx_id, std::sync::Arc::new(std::sync::Mutex::new(rx)));
                                    });
                                }
                            }

                            // Top bar: Network | Local Desktop Capture + Grid/List toggles
                            let active_green = Color32::from_rgb(0x1b, 0x7f, 0x4b);
                            let inactive_tab = Color32::from_rgb(0x23, 0x28, 0x31);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (idx, label, min_w) in [
                                    (0u8, "Network", 120.0),
                                    (1u8, "Local Desktop Capture", 168.0),
                                ] {
                                    let sel = tab == idx;
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, label))
                                                    .strong()
                                                    .size(12.0)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(if sel { active_green } else { inactive_tab })
                                            .min_size(Vec2::new(min_w, 30.0))
                                            .corner_radius(2.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        tab = idx;
                                    }
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    for (is_grid, tip) in [(false, "List view"), (true, "Grid view")] {
                                        let sel = grid_mode == is_grid;
                                        let (r, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
                                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(ui, tip));
                                        ui.painter().rect_filled(r, 2.0, if sel { active_green } else { inactive_tab });
                                        let st = Stroke::new(1.2_f32, Color32::WHITE);
                                        if is_grid {
                                            for c in 0..3 {
                                                let sq = egui::Rect::from_min_size(
                                                    egui::pos2(r.left() + 6.0 + c as f32 * 6.5, r.center().y - 3.5),
                                                    Vec2::new(5.0, 7.0),
                                                );
                                                ui.painter().rect_stroke(sq, 0.5, st, egui::StrokeKind::Inside);
                                            }
                                        } else {
                                            for row in 0..3 {
                                                let y = r.top() + 8.0 + row as f32 * 6.0;
                                                ui.painter().line_segment([egui::pos2(r.left() + 7.0, y), egui::pos2(r.right() - 7.0, y)], st);
                                            }
                                        }
                                        if resp.clicked() {
                                            grid_mode = is_grid;
                                        }
                                    }
                                });
                            });

                            // Bordered scrollable preview gallery
                            let gallery_h = (ui.available_height() - 36.0).max(180.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(0x10, 0x13, 0x18))
                                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                                .corner_radius(2.0)
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.set_min_height(gallery_h - 20.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt(("desktop-gallery-scroll", tab, grid_mode))
                                        .auto_shrink([false, false])
                                        .max_height((gallery_h - 20.0).max(140.0))
                                        .show(ui, |ui| {
                                            if tab == 1 {
                                                // Local Desktop Capture: Displays & Windows with live snapshots
                                                if grid_mode {
                                                    let avail_w = ui.available_width();
                                                    let cols = ((avail_w / 146.0).floor() as usize).clamp(2, 5);
                                                    let gap = 8.0;
                                                    let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).max(108.0);
                                                    let img_h = (card_w * 9.0 / 16.0).round();
                                                    for chunk in local_entries.chunks(cols) {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = gap;
                                                            for (val, key, label, badge) in chunk {
                                                                let selected = d.ndi_source == *val;
                                                                let card_h = img_h + 26.0;
                                                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(label);
                                                                let p = ui.painter();
                                                                if selected {
                                                                    p.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(0x25, 0x63, 0xeb, 60));
                                                                    p.rect_stroke(rect, 3.0, Stroke::new(1.5_f32, Color32::from_rgb(0x60, 0xa5, 0xfa)), egui::StrokeKind::Inside);
                                                                } else if resp.hovered() {
                                                                    p.rect_filled(rect, 3.0, Color32::from_white_alpha(14));
                                                                }
                                                                let img_r = egui::Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::new(card_w - 8.0, img_h - 4.0));
                                                                p.rect_filled(img_r, 1.0, Color32::BLACK);
                                                                if let Some(tex) = thumbs.get(key) {
                                                                    p.image(tex.id(), img_r, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                                                                }
                                                                // Bottom-left badge
                                                                let badge_r = egui::Rect::from_min_size(egui::pos2(img_r.left() + 3.0, img_r.bottom() - 15.0), Vec2::new(48.0, 13.0));
                                                                p.rect_filled(badge_r, 1.0, Color32::from_black_alpha(200));
                                                                p.text(badge_r.center(), egui::Align2::CENTER_CENTER, badge, egui::FontId::proportional(8.5), Color32::WHITE);
                                                                // Caption
                                                                let caption = if label.chars().count() > 22 {
                                                                    format!("{}…", label.chars().take(21).collect::<String>())
                                                                } else {
                                                                    label.clone()
                                                                };
                                                                p.text(egui::pos2(rect.center().x, rect.bottom() - 11.0), egui::Align2::CENTER_CENTER, caption, egui::FontId::proportional(10.5), Color32::WHITE);
                                                                if resp.clicked() {
                                                                    d.ndi_source = val.clone();
                                                                }
                                                            }
                                                        });
                                                        ui.add_space(8.0);
                                                    }
                                                } else {
                                                    for (val, key, label, badge) in &local_entries {
                                                        let selected = d.ndi_source == *val;
                                                        ui.horizontal(|ui| {
                                                            let row_resp = ui.allocate_exact_size(Vec2::new(96.0, 54.0), Sense::click()).1;
                                                            let img_r = row_resp.rect;
                                                            ui.painter().rect_filled(img_r, 1.0, Color32::BLACK);
                                                            if let Some(tex) = thumbs.get(key) {
                                                                ui.painter().image(tex.id(), img_r, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                                                            }
                                                            if row_resp.clicked() || ui.selectable_label(selected, format!("[{badge}] {label}")).clicked() {
                                                                d.ndi_source = val.clone();
                                                            }
                                                        });
                                                        ui.add_space(4.0);
                                                    }
                                                }
                                            } else {
                                                // Network tab: NDI & OMT sources with thumbnails
                                                if crate::ndi::runtime_location().is_none() {
                                                    egui::Frame::new()
                                                        .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 22))
                                                        .stroke(egui::Stroke::new(
                                                            1.0_f32,
                                                            Color32::from_rgba_unmultiplied(245, 158, 11, 95),
                                                        ))
                                                        .corner_radius(6.0_f32)
                                                        .inner_margin(egui::Margin::symmetric(10, 7))
                                                        .show(ui, |ui| {
                                                            ui.set_max_width(ui.available_width());
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(tr(
                                                                        ui,
                                                                        "NDI Runtime is not installed. To receive NDI sources, download and install the free NDI Tools / Runtime, then restart LiveMix.",
                                                                    ))
                                                                    .size(11.5)
                                                                    .color(Color32::from_rgb(252, 211, 77)),
                                                                )
                                                                .wrap(),
                                                            );
                                                            ui.add_space(2.0);
                                                            ui.hyperlink_to(
                                                                RichText::new(tr(
                                                                    ui,
                                                                    "Download NDI Tools / Runtime (ndi.video/tools)",
                                                                ))
                                                                .size(11.5),
                                                                crate::ndi::NDI_DOWNLOAD_URL,
                                                            );
                                                        });
                                                    ui.add_space(6.0);
                                                }
                                                let net_rows: Vec<(&str, &String)> = d
                                                    .ndi_sources
                                                    .iter()
                                                    .map(|n| ("NDI", n))
                                                    .chain(d.omt_sources.iter().map(|n| ("OMT", n)))
                                                    .collect();
                                                if net_rows.is_empty() {
                                                    ui.add_space(20.0);
                                                    ui.vertical_centered(|ui| {
                                                        ui.label(RichText::new(tr(ui, "No NDI or OMT sources found yet.")).size(12.5).color(TEXT_DIM));
                                                        if !d.ndi_status.is_empty() {
                                                            ui.label(RichText::new(&d.ndi_status).size(11.0).color(TEXT_DIM));
                                                        }
                                                        if !d.omt_status.is_empty() {
                                                            ui.label(RichText::new(&d.omt_status).size(11.0).color(TEXT_DIM));
                                                        }
                                                    });
                                                } else if grid_mode {
                                                    let avail_w = ui.available_width();
                                                    let cols = ((avail_w / 146.0).floor() as usize).clamp(2, 5);
                                                    let gap = 8.0;
                                                    let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).max(108.0);
                                                    let img_h = (card_w * 9.0 / 16.0).round();
                                                    for chunk in net_rows.chunks(cols) {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = gap;
                                                            for (proto, name) in chunk {
                                                                let key = format!("{}:{}", proto.to_ascii_lowercase(), name);
                                                                let selected = d.ndi_source.as_ref() == Some(&key);
                                                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, img_h + 26.0), Sense::click());
                                                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*name);
                                                                let p = ui.painter();
                                                                if selected {
                                                                    p.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(0x25, 0x63, 0xeb, 60));
                                                                    p.rect_stroke(rect, 3.0, Stroke::new(1.5_f32, Color32::from_rgb(0x60, 0xa5, 0xfa)), egui::StrokeKind::Inside);
                                                                } else if resp.hovered() {
                                                                    p.rect_filled(rect, 3.0, Color32::from_white_alpha(14));
                                                                }
                                                                let img_r = egui::Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::new(card_w - 8.0, img_h - 4.0));
                                                                p.rect_filled(img_r, 1.0, Color32::BLACK);
                                                                if let Some(tex) = d.thumbnails.get(&key) {
                                                                    p.image(tex.id(), img_r, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                                                                }
                                                                let badge_r = egui::Rect::from_min_size(egui::pos2(img_r.left() + 3.0, img_r.bottom() - 15.0), Vec2::new(36.0, 13.0));
                                                                p.rect_filled(badge_r, 1.0, Color32::from_black_alpha(200));
                                                                p.text(badge_r.center(), egui::Align2::CENTER_CENTER, *proto, egui::FontId::proportional(8.5), Color32::WHITE);
                                                                let caption = if name.chars().count() > 22 {
                                                                    format!("{}…", name.chars().take(21).collect::<String>())
                                                                } else {
                                                                    (*name).clone()
                                                                };
                                                                p.text(egui::pos2(rect.center().x, rect.bottom() - 11.0), egui::Align2::CENTER_CENTER, caption, egui::FontId::proportional(10.5), Color32::WHITE);
                                                                if resp.clicked() {
                                                                    d.ndi_source = Some(key);
                                                                }
                                                            }
                                                        });
                                                        ui.add_space(8.0);
                                                    }
                                                } else {
                                                    network_thumbnail_grid(ui, d);
                                                }
                                            }
                                        });
                                });

                            // Bottom bar: source counts | Refresh
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                let info = if tab == 1 {
                                    format!("{} screen(s) · {} window(s)", d.desktop_monitors.len(), d.desktop_windows.len())
                                } else {
                                    format!("{} NDI · {} OMT source(s)", d.ndi_sources.len(), d.omt_sources.len())
                                };
                                ui.label(RichText::new(info).size(11.0).color(TEXT_DIM));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(egui::Button::new(tr(ui, "Refresh")).min_size(Vec2::new(82.0, 24.0)))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        d.ndi_scan = true;
                                        thumbs.clear();
                                        attempted.clear();
                                        ui.ctx().data_mut(|data| data.remove::<ThumbRx>(rx_id));
                                    }
                                });
                            });

                            ui.ctx().data_mut(|data| {
                                data.insert_temp(tab_id, tab);
                                data.insert_temp(grid_id, grid_mode);
                                data.insert_temp(thumbs_id, thumbs);
                                data.insert_temp(attempted_id, attempted);
                            });
                        }
                        AddKind::SonySrt => {
                            ui.label("Set the camera to SRT Caller. Enter this computer’s LAN IP as the destination and use the same UDP port.");
                            s.add_dialog.sony_srt.listen = true;
                            egui::Grid::new("sony-srt-input").spacing([12.0, 6.0]).show(ui, |ui| {
                                srt_listener_rows(ui, &mut s.add_dialog.sony_srt, &[16, 32]);
                            });
                        }
                        AddKind::StreamSrt => {
                            ui.label(
                                RichText::new(tr(
                                    ui,
                                    "Enter an RTSP / RTMP / HLS (.m3u8) URL below, or leave it empty to configure an SRT connection.",
                                ))
                                .size(11.0)
                                .color(TEXT_DIM),
                            );
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Stream URL"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut s.add_dialog.path)
                                        .desired_width(340.0)
                                        .hint_text("rtsp://... | rtmp://... | https://.../stream.m3u8"),
                                );
                            });
                            if s.add_dialog.path.trim().is_empty() {
                                ui.add_space(6.0);
                                crate::ui_kit::divider(ui);
                                ui.add_space(6.0);
                                egui::Grid::new("srt-input-connection")
                                    .spacing([12.0, 6.0])
                                    .show(ui, |ui| {
                                        srt_connection_rows(ui, &mut s.add_dialog.srt);
                                    });
                            }
                        }
                        AddKind::TestVideo => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Length (s)"));
                                ui.add(egui::DragValue::new(&mut s.add_dialog.length).range(1.0..=3600.0));
                            });
                        }
                        AddKind::VideoDelay => {
                            // frmInput tVideoDelay: Source, buffer Seconds, Resolution.
                            let choices: Vec<(u32, usize, String)> = s.inputs.iter().enumerate()
                                .map(|(n, i)| (i.id, n + 1, i.title.clone())).collect();
                            let d = &mut s.add_dialog;
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Source"));
                                let current = d.delay_source.and_then(|id| choices.iter().find(|c| c.0 == id))
                                    .map(|c| format!("{} {}", c.1, c.2)).unwrap_or_else(|| "Choose an input".into());
                                egui::ComboBox::from_id_salt("delay-source").width(240.0).selected_text(current)
                                    .show_ui(ui, |ui| {
                                        for (id, number, title) in &choices {
                                            ui.selectable_value(&mut d.delay_source, Some(*id),
                                                format!("{number} {title}"));
                                        }
                                    });
                            });
                            if choices.is_empty() {
                                ui.label(RichText::new("Add the input the delay should copy first.").size(11.0)
                                    .color(Color32::from_rgb(0xff, 0xc8, 0x60)));
                            }
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Seconds"));
                                ui.add(egui::Slider::new(&mut d.delay_seconds, 1.0..=120.0).suffix(" s"));
                            });
                            let [w, h] = DELAY_RESOLUTIONS[d.delay_resolution.min(DELAY_RESOLUTIONS.len() - 1)];
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Resolution"));
                                egui::ComboBox::from_id_salt("delay-resolution").width(140.0)
                                    .selected_text(format!("{w}x{h}")).show_ui(ui, |ui| {
                                        for (index, [w, h]) in DELAY_RESOLUTIONS.into_iter().enumerate() {
                                            ui.selectable_value(&mut d.delay_resolution, index, format!("{w}x{h}"));
                                        }
                                    });
                            });
                            ui.label(RichText::new("The source picture is stored in memory at the chosen resolution, so longer delays and higher resolutions use more RAM.")
                                .size(11.0).color(TEXT_DIM));
                            if let Some(source) = d.delay_source {
                                ui.label(RichText::new(format!("Buffer: {:.1} s at {w}x{h} (about {:.0} MB).",
                                    d.delay_seconds, f64::from(w * h * 4) * f64::from(d.delay_seconds) / 1_048_576.0))
                                    .size(11.0).color(TEXT_DIM));
                                let _ = source;
                            }
                        }
                        AddKind::Teleprompter => {
                            ui.horizontal(|ui| {
                                ui.label("Script");
                                if ui.button("Load text file…").clicked() {
                                    s.browse_req = Some(media::PickKind::Script(None));
                                }
                            });
                            ui.add(egui::TextEdit::multiline(&mut s.add_dialog.script).desired_rows(8)
                                .desired_width(f32::INFINITY).hint_text("Paste the script here (it can be edited later in Input Settings)"));
                            ui.label(RichText::new("The text scrolls while the input plays. Speed, size and mirroring are in Input Settings → Teleprompter.")
                                .size(11.0).color(TEXT_DIM));
                        }
                        AddKind::Telestrator => {
                            if s.remote.is_some() {
                                ui.label(RichText::new(format!("Web Controller: enabled at http://{}/telestrator/",
                                    automation::WEB_ADDRESS)).size(11.0).color(Color32::from_rgb(0x7c, 0xe0, 0x8a)));
                            } else {
                                ui.label(RichText::new("Please enable Telestrator under Settings - Web Controller first")
                                    .size(11.0).color(Color32::from_rgb(0xff, 0x9a, 0x9a)));
                            }
                            ui.label(" Click OK to add a Telestrator input.");
                            ui.label(RichText::new("The Telestrator is a transparent drawing layer. Add it as an Overlay over Program; draw from the Web Controller page or from Input Settings.")
                                .size(11.0).color(TEXT_DIM));
                        }
                        AddKind::Camera | AddKind::HyperDeck | AddKind::AudioInput => {
                            if s.add_dialog.kind == AddKind::HyperDeck {
                                ui.label("HyperDeck IP address");
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).char_limit(45));
                            }
                            let list = s.dialog_devices();
                            if s.add_dialog.kind == AddKind::Camera && list.iter().any(|device| device.blackmagic) {
                                let ok = media::blackmagic_driver_installed();
                                ui.label(
                                    RichText::new(if ok { "Blackmagic Desktop Video driver: installed" } else { "Blackmagic Desktop Video driver: not found (needed for DeckLink / Intensity / UltraStudio)" })
                                        .size(11.0)
                                        .color(if ok { Color32::from_rgb(0x7c, 0xe0, 0x8a) } else { Color32::from_rgb(0xff, 0xc8, 0x60) }),
                                );
                                if cfg!(target_os = "macos") {
                                    ui.label("DeckLink requires a DeckLink-enabled FFmpeg build (LIVEMIX_DECKLINK_FFMPEG).");
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Device"));
                                let previous = s.add_dialog.device;
                                let sel = list.get(s.add_dialog.device).map(|d| d.name.clone()).unwrap_or_else(|| "— none found —".into());
                                egui::ComboBox::from_id_salt("device").width(220.0).selected_text(sel).show_ui(ui, |ui| {
                                    for (k, d) in list.iter().enumerate() {
                                        let dup = (s.add_dialog.kind == AddKind::Camera)
                                            .then(|| {
                                                s.inputs.iter().position(|inp| {
                                                    matches!(&inp.kind, Kind::Device { link, .. } if link == &d.link)
                                                })
                                            })
                                            .flatten();
                                        let base = if decklink::device_index(&d.link).is_some() {
                                            format!("{}  (DeckLink)", d.name)
                                        } else {
                                            d.name.clone()
                                        };
                                        let label = if let Some(idx) = dup {
                                            RichText::new(format!("{base}  [In use · Input {}]", idx + 1))
                                                .color(TEXT_DIM)
                                        } else {
                                            RichText::new(base)
                                        };
                                        ui.selectable_value(&mut s.add_dialog.device, k, label);
                                    }
                                });
                                if previous != s.add_dialog.device {
                                    s.add_dialog.decklink_mode = 0;
                                    s.add_dialog.decklink_port = 0;
                                }
                                if ui.button(tr(ui, "Refresh")).clicked() {
                                    s.refresh_devices = true;
                                }
                            });
                            if s.add_dialog.kind == AddKind::Camera {
                                if let Some(dev) = list.get(s.add_dialog.device) {
                                    if let Some((idx, existing)) = s.inputs.iter().enumerate().find(|(_, inp)| {
                                        matches!(&inp.kind, Kind::Device { link, .. } if link == &dev.link)
                                    }) {
                                        ui.label(
                                            RichText::new(format!(
                                                "⚠ Already added as Input {} ({}). Reuse that input in Layers, MultiView, or Virtual Layout.",
                                                idx + 1,
                                                existing.title
                                            ))
                                            .size(11.0)
                                            .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                                        );
                                    }
                                }
                            }
                            if let Some(device) = list.get(s.add_dialog.device).and_then(|d| decklink::device_index(&d.link)) {
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Connector"));
                                    decklink_connector(ui, "add-decklink-connector", &mut s.add_dialog.decklink_port);
                                });
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Video format"));
                                    decklink_mode_picker(ui, "add-decklink-mode", device, false, &mut s.add_dialog.decklink_mode);
                                });
                            }
                            if matches!(s.add_dialog.kind, AddKind::Camera | AddKind::HyperDeck) {
                                let link = list.get(s.add_dialog.device).map(|d| d.link.clone())
                                    .filter(|link| decklink::device_index(link).is_none());
                                camera_mode_section(ui, &mut s.add_dialog, link);
                            }
                            if s.add_dialog.kind == AddKind::AudioInput {
                                let link = list.get(s.add_dialog.device).map(|d| d.link.as_str());
                                audio_check::draw_audio_precheck(ui, link);
                            }
                            if s.add_dialog.devices_loaded {
                                ui.label(RichText::new(format!("{} device(s) found on this computer", list.len())).size(11.0).color(TEXT_DIM));
                            }
                        }
                        AddKind::WebBrowser => {
                            ui.label(tr(ui, "Page URL"));
                            ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).hint_text("https://").desired_width(320.0));
                        }
                        AddKind::VideoCall => { video_call_fields(ui, &mut s.add_dialog.call, true, None); }
                        AddKind::VideoFile | AddKind::ImageFile | AddKind::AudioFile | AddKind::PowerPoint => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "File"));
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).desired_width(190.0));
                                if ui.button("Browse…").clicked() {
                                    s.browse_req = Some(match s.add_dialog.kind {
                                        AddKind::VideoFile => media::PickKind::Video,
                                        AddKind::AudioFile => media::PickKind::Audio,
                                        AddKind::PowerPoint => media::PickKind::Presentation,
                                        _ => media::PickKind::Image,
                                    });
                                }
                            });
                        }
                        _ => {}
                    }
                    if let Some(index) = s.add_dialog.kind.history_group() {
                        if !s.cfg.recent_media[index].is_empty() {
                            egui::ComboBox::from_id_salt(("recent-media", index)).width(270.0)
                                .selected_text("Recent media").show_ui(ui, |ui| {
                                    for path in &s.cfg.recent_media[index] {
                                        let name = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy();
                                        if ui.selectable_label(false, name).on_hover_text(path).clicked() {
                                            if index == 2 { s.add_dialog.folder = path.clone(); }
                                            else { s.add_dialog.path = path.clone(); }
                                        }
                                    }
                                });
                        }
                    }
                    if !s.dialog_error.is_empty() {
                        ui.label(RichText::new(&s.dialog_error).size(11.0).color(Color32::from_rgb(0xff, 0x9a, 0x9a)));
                    }
                });
                    });
            });
            crate::ui_kit::footer_bar(ui, add_w, |ui| {
                if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                    s.add_dialog.open = false;
                    s.dialog_error.clear();
                }
                if ui
                    .add_enabled(
                        s.add_dialog.kind.available(),
                        egui::Button::new(
                            RichText::new("OK")
                                .size(12.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(crate::ui_kit::ACCENT_BLUE)
                        .min_size(Vec2::new(82.0, 26.0))
                        .corner_radius(3.0),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    done = true;
                }
            });
        });
        if done {
            match s.add_from_dialog() {
                Ok(()) => {
                    if s.add_dialog.kind == AddKind::Replay {
                        s.replay_open = true;
                    }
                    if let Some(index) = s.add_dialog.kind.history_group() {
                        let path = if index == 2 {
                            &s.add_dialog.folder
                        } else {
                            &s.add_dialog.path
                        };
                        let path = path.trim();
                        if !path.is_empty() {
                            let history = &mut s.cfg.recent_media[index];
                            history.retain(|entry| entry != path);
                            history.insert(0, path.to_owned());
                            history.truncate(16);
                            s.save_settings();
                        }
                    }
                    s.add_dialog.open = false;
                    s.dialog_error.clear();
                    s.add_dialog.path.clear();
                }
                Err(e) => s.dialog_error = e,
            }
        }
        if !open {
            s.add_dialog.open = false;
            s.dialog_error.clear();
        }
    }

    // Input Settings: the original's sections (frmInputSettings.tMenu.*). Opened by the input's
    // Set button, its right-click menu, or a double-click on its title or picture.
    if let Some(id) = s.settings_input {
        let mut open = true;
        let mut close = false;
        // Other inputs, for the Layers section (number, id, title).
        let others: Vec<(usize, u32, String)> = s
            .inputs
            .iter()
            .enumerate()
            .filter(|(_, i)| i.id != id)
            .map(|(n, i)| (n + 1, i.id, i.title.clone()))
            .collect();
        let number = s.number_of(id);
        let mut page = s.cfg.input_page.min(INPUT_PAGES.len() - 1);
        // Snapshot of the input list for the Layers preview (draw_source resolves the layers).
        let all: Vec<Input> = s.inputs.clone();
        let t = ctx.input(|i| i.time);
        let clip = s.position_clipboard;
        let output = s.output;
        let project = {
            let (w, h) = s.cfg.out_dims();
            ([w, h], s.cfg.frame_rate())
        };
        let web = s.remote.is_some();
        let mut copy_pos = None;
        let mut browse_lut = false;
        let mut browse_script = false;
        let mut browse_relink = false;
        let mut open_replay_setup = false;
        let cats_snapshot = s.categories.clone();
        if let Some(inp) = s.input_mut(id) {
            let nav_width = 168.0_f32;
            let show_preview = matches!(page, 0 | 1 | 2 | 3 | 5 | 6);
            let body_h = (ctx.screen_rect().height() - 180.0).clamp(380.0, 520.0);
            let win_w = (ctx.screen_rect().width() - 48.0).clamp(620.0, 780.0);
            egui::Window::new(format!("{} — {} {}", locale::text(ctx, "Input Settings"), number, inp.title))
                .id(egui::Id::new("input-settings-v4"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .max_size([win_w, (ctx.screen_rect().height() - 48.0).max(280.0)])
                .show(ctx, |ui| {
                    ui.set_width(win_w);
                    ui.set_max_width(win_w);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.horizontal_top(|ui| {
                        crate::ui_kit::sidebar_pane(ui, nav_width, body_h, |ui, nav_h| {
                            settings_navigation(
                                ui,
                                &INPUT_PAGES,
                                &INPUT_PAGES_BUILT,
                                &[
                                    ("Source", &[0, 12, 13]),
                                    ("Picture", &[1, 2, 3, 5, 6, 7]),
                                    ("Sound", &[4]),
                                    ("Automation", &[8, 9, 10, 11]),
                                ],
                                &mut page,
                                nav_h,
                            );
                        });
                        crate::ui_kit::vertical_divider(ui, body_h);
                        crate::ui_kit::content_pane(
                            ui,
                            win_w,
                            nav_width,
                            body_h,
                            |ui, scroll_w, scroll_h| {
                            let mut used_top = 8.0_f32;
                            if show_preview {
                                let preview_h = 204.0_f32;
                                let preview_w = (preview_h * 16.0 / 9.0).round();
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(0x0f, 0x13, 0x1a))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgb(0x28, 0x30, 0x3d),
                                    ))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width((scroll_w - 14.0).max(200.0));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 12.0;
                                            let (pr, _) = ui.allocate_exact_size(
                                                Vec2::new(preview_w, preview_h),
                                                Sense::hover(),
                                            );
                                            let pp = ui.painter_at(pr);
                                            // Subtle checkerboard so transparent titles / keyed inputs are visible.
                                            let tile = 8.0_f32;
                                            let cols = (pr.width() / tile).ceil() as i32;
                                            let rows = (pr.height() / tile).ceil() as i32;
                                            for ry in 0..rows {
                                                for cx in 0..cols {
                                                    let col = if (cx + ry) % 2 == 0 {
                                                        Color32::from_rgb(0x1b, 0x1f, 0x26)
                                                    } else {
                                                        Color32::from_rgb(0x13, 0x16, 0x1c)
                                                    };
                                                    pp.rect_filled(
                                                        egui::Rect::from_min_size(
                                                            egui::pos2(
                                                                pr.left() + cx as f32 * tile,
                                                                pr.top() + ry as f32 * tile,
                                                            ),
                                                            Vec2::splat(tile),
                                                        ),
                                                        0.0,
                                                        col,
                                                    );
                                                }
                                            }
                                            render::draw_source(&pp, pr, inp, 1.0, t, &all);
                                            pp.rect_stroke(
                                                pr,
                                                0.0,
                                                Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgb(0x33, 0x41, 0x55),
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                ui.label(
                                                    RichText::new(tr(ui, "LIVE PREVIEW"))
                                                        .strong()
                                                        .size(10.5)
                                                        .color(Color32::from_rgb(0x60, 0xa5, 0xfa)),
                                                );
                                                ui.label(
                                                    RichText::new(format!("#{number}  {}", inp.title))
                                                        .strong()
                                                        .size(12.5)
                                                        .color(Color32::WHITE),
                                                );
                                                let [pw, ph] = project.0;
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{pw} × {ph} · {:.2} fps",
                                                        project.1
                                                    ))
                                                    .size(11.0)
                                                    .color(TEXT_DIM),
                                                );
                                                let state_txt = if !inp.status.is_empty() {
                                                    inp.status.as_str()
                                                } else {
                                                    "Changes apply in real time"
                                                };
                                                ui.label(
                                                    RichText::new(state_txt)
                                                        .size(10.5)
                                                        .color(TEXT_DIM),
                                                );
                                            });
                                        });
                                    });
                                ui.add_space(8.0);
                                used_top += preview_h + 28.0;
                            }
                            let height = (scroll_h - used_top).max(120.0);
                            egui::ScrollArea::vertical()
                                .id_salt(("input-properties", id, page))
                                .auto_shrink([false, false])
                                .max_width(scroll_w)
                                .max_height(height)
                                .show(ui, |ui| {
                                    ui.set_max_width((scroll_w - 14.0).max(200.0));
                                    match page {
                                        0 => input_general(
                                            ui,
                                            inp,
                                            &others,
                                            &mut page,
                                            project,
                                            &mut browse_relink,
                                            &mut open_replay_setup,
                                            &cats_snapshot,
                                        ),
                                        1 => input_colour_adjust(ui, inp),
                                        2 => input_colour_key(ui, inp),
                                        3 => input_colour_correction(ui, inp, &mut browse_lut),
                                        4 => {
                                            if inp.kind.has_audio()
                                                && ui.button("Audio Settings…").clicked()
                                            {
                                                mixer.settings = Some(MixerSettings::Input(inp.id));
                                            }
                                            input_audio_general(ui, inp);
                                        }
                                        5 => input_effects(ui, inp, &mut page),
                                        6 => {
                                            position_editor(ui, "pos", &mut inp.place);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button("Copy")
                                                    .on_hover_text("Copy this position")
                                                    .clicked()
                                                {
                                                    copy_pos = Some(inp.place);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        clip.is_some(),
                                                        egui::Button::new("Paste"),
                                                    )
                                                    .clicked()
                                                {
                                                    if let Some(p) = clip {
                                                        inp.place = p;
                                                    }
                                                }
                                                if ui.button("Reset All").clicked() {
                                                    inp.place = Position::default();
                                                }
                                            });
                                        }
                                        7 => layers_editor(ui, inp, &others, &all, t),
                                        8 => {
                                            ui.label(tr(ui, "Run when this input goes to Program"));
                                            ui.add(
                                                egui::TextEdit::multiline(&mut inp.on_program)
                                                    .code_editor()
                                                    .desired_rows(6),
                                            );
                                            ui.label(
                                                "Commands: Preview 2, Cut, Fade 500, Wait 1000.",
                                            );
                                        }
                                        9 => input_tally(ui, inp, number),
                                        10 => input_ptz(ui, inp),
                                        11 => input_advanced(ui, inp, number),
                                        12 => input_telestrator(ui, inp, &all, t, output, web),
                                        13 => input_teleprompter(ui, inp, &all, &mut browse_script),
                                        _ => {
                                            ui.label(
                                                RichText::new(
                                                    "This section of the original is not available in this version yet.",
                                                )
                                                .color(TEXT_DIM),
                                            );
                                        }
                                    }
                                });
                            },
                        );
                    });
                    crate::ui_kit::footer_bar(ui, win_w, |ui| {
                        if crate::ui_kit::primary_btn(ui, "Close").clicked() {
                            close = true;
                        }
                    });
                });
        } else {
            open = false;
        }
        s.cfg.input_page = page;
        if browse_lut {
            s.browse_req = Some(media::PickKind::Lut(id));
        }
        if browse_relink {
            s.browse_req = Some(media::PickKind::Relink(id));
        }
        if open_replay_setup {
            s.replay_setup_open = true;
        }
        if browse_script {
            s.browse_req = Some(media::PickKind::Script(Some(id)));
        }
        if let Some(p) = copy_pos {
            s.position_clipboard = Some(p);
        }
        if !open || close {
            s.settings_input = None;
        }
    }

    if s.settings_open {
        let mut open = true;
        let mut close = false;
        let mut cancel = false;
        let screen = ctx.screen_rect();
        let nav_width = 168.0_f32;
        let content_target_w = match s.cfg.page {
            0 => 600.0_f32, // Display (2 columns)
            1 => 620.0_f32, // Outputs / NDI / OMT / SRT table
            9 => 620.0_f32, // Web Controller + QR code card
            _ => 500.0_f32, // Single-column settings pages
        };
        let win_w = (nav_width + 1.0 + content_target_w).min((screen.width() - 48.0).max(520.0));
        let body_h = (screen.height() - 160.0).clamp(360.0, 560.0);
        let nav_bar_h = 40.0_f32;

        // Keep the native window frame so the "Settings" title bar retains proper top/bottom padding.
        egui::Window::new(locale::text(ctx, "Settings"))
            .id(egui::Id::new("Settings-v3"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .max_size([win_w, (screen.height() - 48.0).max(320.0)])
            .show(ctx, |ui| {
                ui.set_width(win_w);
                ui.set_max_width(win_w);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.horizontal_top(|ui| {
                    crate::ui_kit::sidebar_pane(ui, nav_width, body_h, |ui, nav_total_h| {
                        settings_navigation(
                            ui,
                            &SETTINGS_PAGES,
                            &SETTINGS_BUILT,
                            &[("", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])],
                            &mut s.cfg.page,
                            (nav_total_h - nav_bar_h - 4.0).max(120.0),
                        );
                        crate::ui_kit::divider(ui);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(8, 8))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let bw = ((nav_width - 26.0) / 3.0).max(46.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, "Import")).size(11.5),
                                            )
                                            .min_size(Vec2::new(bw, 26.0))
                                            .corner_radius(3.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        s.browse_req = Some(media::PickKind::SettingsOpen);
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, "Export")).size(11.5),
                                            )
                                            .min_size(Vec2::new(bw, 26.0))
                                            .corner_radius(3.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        s.browse_req = Some(media::PickKind::SettingsSave);
                                    }
                                    ui.menu_button(
                                        RichText::new(tr(ui, "Default")).size(11.5),
                                        |ui| {
                                            ui.label(tr(
                                                ui,
                                                "Restore the original LiveMix settings?",
                                            ));
                                            if ui.button(tr(ui, "Restore defaults")).clicked() {
                                                let result = s.reset_settings();
                                                s.notice(&result.map_or_else(
                                                    |error| error,
                                                    |_| "Default settings restored".into(),
                                                ));
                                                ui.close_menu();
                                            }
                                        },
                                    );
                                });
                            });
                    });
                    crate::ui_kit::vertical_divider(ui, body_h);
                    crate::ui_kit::content_pane(
                        ui,
                        win_w,
                        nav_width,
                        body_h,
                        |ui, max_w, max_h| {
                            egui::ScrollArea::vertical()
                                .id_salt("settings-page")
                                .auto_shrink([false, false])
                                .max_width(max_w)
                                .max_height(max_h)
                                .show(ui, |ui| {
                                    ui.set_max_width((max_w - 14.0).max(200.0));
                                    settings_page(
                                        ui,
                                        s,
                                        graphics_adapter,
                                        encoder,
                                        program_path,
                                        controls,
                                    );
                                });
                        },
                    );
                });
                crate::ui_kit::footer_bar(ui, win_w, |ui| {
                    if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                        cancel = true;
                    }
                    if crate::ui_kit::primary_btn(ui, "OK").clicked() {
                        close = true;
                    }
                });
            });
        if !open || close || cancel {
            s.settings_open = false;
            if close || !cancel {
                s.save_settings();
            }
        }
    }

    if s.overlay_dialog {
        let mut open = true;
        let mut close_clicked = false;
        let mut reset_all = false;
        let screen = ctx.screen_rect();
        let win_w = (screen.width() - 48.0).clamp(520.0, 680.0);
        let max_h = (screen.height() - 60.0).max(320.0);
        let live_count = s.overlays.iter().filter(|o| o.on && !o.on_preview).count();
        let pvw_count = s.overlays.iter().filter(|o| o.on && o.on_preview).count();
        let assigned_count = s
            .overlays
            .iter()
            .filter(|o| o.assigned.is_some() || o.input.is_some())
            .count();

        egui::Window::new(locale::text(ctx, "Overlay Settings"))
            .id(egui::Id::new("Overlay Settings"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size([win_w, 0.0_f32])
            .max_size([win_w, max_h])
            .show(ctx, |ui| {
                let inner_w = (win_w - 28.0).max(460.0);
                ui.set_width(inner_w);
                ui.add_space(2.0);

                // Summary bar
                let (badge_txt, badge_col) = if live_count > 0 {
                    (format!("{live_count} LIVE"), ACTIVE_RED)
                } else if pvw_count > 0 {
                    (
                        format!("{pvw_count} PVW"),
                        Color32::from_rgb(0x10, 0xb9, 0x81),
                    )
                } else {
                    ("ALL IDLE".to_owned(), Color32::from_rgb(0x94, 0xa3, 0xb8))
                };
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        badge_col.r(),
                        badge_col.g(),
                        badge_col.b(),
                        22,
                    ))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            badge_col.r(),
                            badge_col.g(),
                            badge_col.b(),
                            90,
                        ),
                    ))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(badge_txt)
                                    .strong()
                                    .size(11.0)
                                    .color(badge_col),
                            );
                            ui.label(RichText::new("·").color(TEXT_DIM));
                            ui.label(
                                RichText::new(format!(
                                    "{assigned_count} / {OVERLAY_CHANNELS} assigned"
                                ))
                                .size(11.5)
                                .color(TEXT),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(tr(
                                            ui,
                                            "Right-click an overlay button to send to Preview",
                                        ))
                                        .size(11.0)
                                        .color(TEXT_DIM),
                                    );
                                },
                            );
                        });
                    });
                ui.add_space(10.0);

                // Table card
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x14, 0x18, 0x20))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(0, 0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        // Header row
                        let col_gap = 12.0_f32;
                        let col_ch = 34.0_f32;
                        let col_status = 56.0_f32;
                        let col_effect = 140.0_f32;
                        let col_dur = 88.0_f32;
                        let col_action = 56.0_f32;
                        let pad_x = 12.0_f32;
                        let gaps_total = col_gap * 5.0;
                        let col_input = (inner_w - pad_x * 2.0 - gaps_total - col_ch - col_status - col_effect - col_dur - col_action)
                            .max(110.0);

                        egui::Frame::new()
                            .fill(Color32::from_rgb(0x1c, 0x22, 0x2d))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    for (w, title) in [
                                        (col_ch, tr(ui, "CH")),
                                        (col_status, tr(ui, "Status")),
                                        (col_effect, tr(ui, "Effect")),
                                        (col_dur, tr(ui, "Duration")),
                                        (col_input, tr(ui, "Assigned Input")),
                                        (col_action, ""),
                                    ] {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 16.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(w);
                                                ui.set_max_width(w);
                                                ui.label(
                                                    RichText::new(title)
                                                        .strong()
                                                        .size(11.0)
                                                        .color(TEXT_DIM),
                                                );
                                            },
                                        );
                                    }
                                });
                            });

                        let mut clear_idx: Option<usize> = None;
                        for c in 0..OVERLAY_CHANNELS {
                            let row_bg = if c % 2 == 0 {
                                Color32::from_rgb(0x14, 0x18, 0x20)
                            } else {
                                Color32::from_rgb(0x18, 0x1d, 0x26)
                            };
                            let is_live = s.overlays[c].on && !s.overlays[c].on_preview;
                            let is_pvw = s.overlays[c].on && s.overlays[c].on_preview;
                            let assigned_id = s.overlays[c]
                                .assigned
                                .map(|src| src.input)
                                .or(s.overlays[c].input);
                            let input_name = assigned_id
                                .and_then(|id| s.input(id))
                                .map(|i| i.title.clone());

                            egui::Frame::new()
                                .fill(row_bg)
                                .inner_margin(egui::Margin::symmetric(12, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = col_gap;
                                        // Channel pill
                                        let ch_bg = if is_live {
                                            ACTIVE_RED
                                        } else if is_pvw {
                                            Color32::from_rgb(0x10, 0xb9, 0x81)
                                        } else {
                                            Color32::from_rgb(0x2a, 0x33, 0x42)
                                        };
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_ch, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_ch);
                                                ui.set_max_width(col_ch);
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::new(26.0, 22.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(r, 4.0, ch_bg);
                                                ui.painter().text(
                                                    r.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    format!("{}", c + 1),
                                                    egui::FontId::proportional(12.0),
                                                    Color32::WHITE,
                                                );
                                            },
                                        );

                                        // Status badge
                                        let (st_txt, st_col) = if is_live {
                                            ("LIVE", ACTIVE_RED)
                                        } else if is_pvw {
                                            ("PVW", Color32::from_rgb(0x10, 0xb9, 0x81))
                                        } else if input_name.is_some() {
                                            ("Ready", Color32::from_rgb(0x60, 0xa5, 0xfa))
                                        } else {
                                            ("Empty", TEXT_DIM)
                                        };
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_status, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_status);
                                                ui.set_max_width(col_status);
                                                ui.label(
                                                    RichText::new(tr(ui, st_txt))
                                                        .strong()
                                                        .size(11.0)
                                                        .color(st_col),
                                                );
                                            },
                                        );

                                        // Effect dropdown
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_effect, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_effect);
                                                ui.set_max_width(col_effect);
                                                egui::ComboBox::from_id_salt(("ovfx", c))
                                                    .width(col_effect)
                                                    .selected_text(s.overlays[c].effect.name())
                                                    .show_ui(ui, |ui| {
                                                        for e in OVERLAY_EFFECTS {
                                                            ui.selectable_value(
                                                                &mut s.overlays[c].effect,
                                                                e,
                                                                e.name(),
                                                            );
                                                        }
                                                    });
                                            },
                                        );

                                        // Duration DragValue
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_dur, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_dur);
                                                ui.set_max_width(col_dur);
                                                ui.add_sized(
                                                    [col_dur, 22.0],
                                                    egui::DragValue::new(&mut s.overlays[c].ms)
                                                        .range(1..=9999)
                                                        .speed(10.0)
                                                        .suffix(" ms"),
                                                );
                                            },
                                        );

                                        // Assigned Input label
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_input, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_input);
                                                ui.set_max_width(col_input);
                                                let txt = input_name
                                                    .as_deref()
                                                    .unwrap_or("—");
                                                let lbl = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(txt).size(12.0).color(
                                                            if input_name.is_some() {
                                                                TEXT
                                                            } else {
                                                                TEXT_DIM
                                                            },
                                                        ),
                                                    )
                                                    .truncate(),
                                                );
                                                if let Some(full) = &input_name {
                                                    lbl.on_hover_text(full);
                                                }
                                            },
                                        );

                                        // Clear action
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_action, 24.0),
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.set_min_width(col_action);
                                                ui.set_max_width(col_action);
                                                let has_src = s.overlays[c].assigned.is_some()
                                                    || s.overlays[c].on;
                                                let btn = ui
                                                    .add_enabled(
                                                        has_src,
                                                        egui::Button::new(
                                                            RichText::new(tr(ui, "Clear"))
                                                                .size(11.0),
                                                        )
                                                        .min_size(Vec2::new(52.0, 22.0)),
                                                    )
                                                    .on_hover_text(tr(
                                                        ui,
                                                        "Turn off and unassign this overlay channel",
                                                    ));
                                                if btn.clicked() {
                                                    clear_idx = Some(c);
                                                }
                                            },
                                        );
                                    });
                                });
                            if c + 1 < OVERLAY_CHANNELS {
                                let (sep, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    sep,
                                    0.0,
                                    Color32::from_rgb(0x21, 0x28, 0x34),
                                );
                            }
                        }

                        if let Some(c) = clear_idx {
                            s.overlays[c].on = false;
                            s.overlays[c].level = 0.0;
                            s.overlays[c].assigned = None;
                            s.overlays[c].input = None;
                            s.overlays[c].on_preview = false;
                        }
                    });

                ui.add_space(10.0);
                crate::ui_kit::footer_divider(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if crate::ui_kit::secondary_btn(ui, tr(ui, "Reset All"))
                        .on_hover_text(tr(
                            ui,
                            "Reset all overlay channels to Fade · 500 ms",
                        ))
                        .clicked()
                    {
                        reset_all = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::ui_kit::primary_btn(ui, tr(ui, "Done")).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });

        if reset_all {
            s.push_undo("Reset Overlays");
            for ov in &mut s.overlays {
                ov.effect = Effect::Fade;
                ov.ms = 500;
            }
        }
        if !open || close_clicked {
            s.overlay_dialog = false;
        }
    }

    if !s.add_dialog.open || s.add_dialog.kind != AddKind::AudioInput {
        audio_check::stop_precheck(ctx);
    }
    categories::manage_categories_window(ctx, s);
    livedata::livedata_window(ctx, s);
    caption::caption_window(ctx, s);
}

// ---------------------------------------------------------------- widgets

/// The original's gear ("cog") setup button that sits left of Record, External, Stream,
/// MultiCorder and PlayList (frmmain cmdRecSetup, cmdExternal, cmdStreamingSetup,
/// cmdMultiCorderSetup, cmdPlayListSetup).
/// Add Input, Camera: the capture options the selected camera reports (Resolution, Frame Rate,
/// Video Format). They are read from the device on a worker thread when it is selected.
fn camera_mode_section(ui: &mut egui::Ui, d: &mut AddDialog, link: Option<String>) {
    if let Some((read_for, modes)) = d.cam_modes_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
        d.cam_modes_rx = None;
        if read_for == d.cam_modes_link {
            d.cam_modes = modes;
        }
    }
    let Some(link) = link else {
        d.cam_modes_link.clear();
        d.cam_modes.clear();
        d.cam_mode = None;
        d.cam_modes_rx = None;
        return;
    };
    if d.cam_modes_link != link {
        d.cam_modes_link.clone_from(&link);
        d.cam_modes.clear();
        d.cam_mode = None;
        // Capture cards expose their audio as a separate input that usually carries the card's
        // name; pick it when one matches, else leave audio off.
        let camera_name = d
            .devices
            .iter()
            .find(|x| x.link == link)
            .map(|x| x.name.to_lowercase())
            .unwrap_or_default();
        d.cam_audio = d
            .devices
            .iter()
            .filter(|x| x.link.starts_with("audio:"))
            .find(|x| {
                let audio = x.name.to_lowercase();
                !camera_name.is_empty()
                    && (audio.contains(&camera_name) || camera_name.contains(&audio))
            })
            .map(|x| x.link["audio:".len()..].to_owned());
        let (tx, rx) = std::sync::mpsc::channel();
        d.cam_modes_rx = Some(rx);
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let modes = media::camera_modes(&link);
            let _ = tx.send((link, modes));
            ctx.request_repaint();
        });
    }
    let reading = d.cam_modes_rx.is_some();
    egui::Grid::new("add-camera-modes")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            let text = if reading {
                "Reading the camera's formats…"
            } else {
                "The camera did not report its formats (Auto)."
            };
            sources::camera_mode_fields(ui, u32::MAX, &d.cam_modes, None, &mut d.cam_mode, text);
            let audio: Vec<media::DeviceInfo> = d
                .devices
                .iter()
                .filter(|x| x.link.starts_with("audio:"))
                .map(|x| media::DeviceInfo {
                    name: x.name.clone(),
                    link: x.link.clone(),
                    blackmagic: false,
                })
                .collect();
            sources::camera_audio_row(ui, u32::MAX, &audio, &mut d.cam_audio);
        });
}
