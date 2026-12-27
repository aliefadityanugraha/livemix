//! Input tiles, the Add Input helpers and the input settings window.
use super::*;

pub(crate) fn update_network_thumbnails(
    ctx: &egui::Context,
    dialog: &mut AddDialog,
    enabled: bool,
    active: &mut Option<NetworkThumbnail>,
    attempted: &mut std::collections::HashSet<String>,
) {
    if !enabled || !dialog.open || dialog.kind != AddKind::Desktop {
        *active = None;
        return;
    }
    if let Some(job) = active {
        match job.result.try_recv() {
            Ok(image) => {
                if let Some(image) = image {
                    let texture = ctx.load_texture(&job.link, image, egui::TextureOptions::LINEAR);
                    dialog.thumbnails.insert(job.link.clone(), texture);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) if Instant::now() < job.deadline => return,
            Err(_) => {}
        }
        *active = None;
    }
    let link = dialog
        .ndi_sources
        .iter()
        .map(|name| format!("ndi:{name}"))
        .chain(dialog.omt_sources.iter().map(|name| format!("omt:{name}")))
        .find(|link| attempted.insert(link.clone()));
    let Some(link) = link else {
        return;
    };
    let shared = Arc::new(media::Shared::default());
    let (send, result) = std::sync::mpsc::channel();
    let receiver = Arc::clone(&shared);
    let worker_link = link.clone();
    let repaint = ctx.clone();
    std::thread::spawn(move || {
        let opened = if let Some(name) = worker_link.strip_prefix("ndi:") {
            ndi::thumbnail(Arc::clone(&receiver), name)
        } else {
            omt::thumbnail(
                Arc::clone(&receiver),
                worker_link.strip_prefix("omt:").unwrap_or_default(),
            )
        };
        let frame = receiver.frame.lock().unwrap().take();
        let image = opened.ok().and(frame).and_then(|frame| {
            let image = image::RgbaImage::from_raw(frame.w as u32, frame.h as u32, frame.rgba)?;
            let image = image::imageops::thumbnail(&image, 160, 90);
            Some(egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            ))
        });
        let _ = send.send(image);
        repaint.request_repaint();
    });
    *active = Some(NetworkThumbnail {
        link,
        shared,
        result,
        deadline: Instant::now() + std::time::Duration::from_secs(2),
    });
}

pub(crate) fn network_thumbnail_grid(ui: &mut egui::Ui, dialog: &mut AddDialog) {
    if dialog.ndi_sources.is_empty() && dialog.omt_sources.is_empty() {
        return;
    }
    let rows = dialog
        .ndi_sources
        .iter()
        .map(|name| ("ndi", name))
        .chain(dialog.omt_sources.iter().map(|name| ("omt", name)));
    egui::ScrollArea::vertical()
        .id_salt("network-thumbnails")
        .max_height(175.0)
        .show(ui, |ui| {
            for (protocol, name) in rows {
                let key = format!("{protocol}:{name}");
                ui.horizontal(|ui| {
                    let clicked = if let Some(texture) = dialog.thumbnails.get(&key) {
                        ui.add(
                            egui::Image::new(texture)
                                .fit_to_exact_size(Vec2::new(96.0, 54.0))
                                .sense(Sense::click()),
                        )
                        .clicked()
                    } else {
                        ui.allocate_exact_size(Vec2::new(96.0, 54.0), Sense::hover());
                        false
                    };
                    if clicked
                        || ui
                            .selectable_label(
                                dialog.ndi_source.as_ref() == Some(&key),
                                format!("{} · {name}", protocol.to_uppercase()),
                            )
                            .clicked()
                    {
                        dialog.ndi_source = Some(key);
                    }
                });
            }
        });
}
pub(crate) fn input_preview_window(
    ctx: &egui::Context,
    s: &mut Switcher,
    t: f64,
    shared: Option<&media::Shared>,
) {
    let Some(input) = s.input_preview.and_then(|id| s.input(id)) else {
        return;
    };
    let title = format!("Input Preview · {}", input.title);
    let viewport = egui::ViewportId::from_hash_of("livemix-input-preview");
    let builder = egui::ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size([800.0, 450.0])
        .with_min_inner_size([320.0, 180.0]);
    let mut open = true;
    ctx.show_viewport_immediate(viewport, builder, |ctx, class| {
        let draw = |ui: &mut egui::Ui, bounds| {
            let out = fit_16_9(bounds);
            let painter = ui.painter_at(out);
            if input.kind.transparent() {
                checker(&painter, out);
            }
            if matches!(input.kind, Kind::Web { .. }) {
                if let Some((texture, _)) = input.tex {
                    painter.image(
                        texture,
                        out,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    if let Some(shared) = shared {
                        crate::web_input::interact(ui, out, input.id, shared);
                    }
                    return;
                }
            }
            let live = match input.kind {
                Kind::Replay { channel, .. } => s.replay_live_source(channel),
                _ => None,
            };
            if let Some(camera) = live {
                draw_replay_camera(&painter, out, s, t, camera);
            } else {
                draw_source(&painter, out, input, 1.0, t, &s.inputs);
            }
        };
        if class == egui::ViewportClass::Embedded {
            egui::Window::new(&title)
                .id(egui::Id::new("livemix-input-preview"))
                .open(&mut open)
                .collapsible(false)
                .constrain(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(640.0)
                .show(ctx, |ui| {
                    let width = ui.available_width();
                    let (bounds, _) = ui
                        .allocate_exact_size(Vec2::new(width, width * 9.0 / 16.0), Sense::hover());
                    draw(ui, bounds);
                });
        } else {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(ctx, |ui| {
                    draw(ui, ui.max_rect());
                });
            if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
        }
    });
    if !open {
        s.input_preview = None;
    }
}

pub(crate) fn inputs_panel(ctx: &egui::Context, s: &mut Switcher, t: f64) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(ctx.style().visuals.panel_fill)
                .inner_margin(egui::Margin::same(6)),
        )
        .show(ctx, |ui| {
            if s.cfg.theme != InterfaceTheme::Classic {
                let tokens = s.cfg.theme_cfg.preset.tokens();
                crate::ui::gradients::paint_subtle_backdrop(
                    ui.painter(),
                    ui.max_rect(),
                    &tokens,
                    s.cfg.theme_cfg.motion,
                );
            }
            // Category filter: "All" button + coloured category squares, followed by quick
            // input search and a compact input count indicator (primary Add Input sits in the bottom bar).
            let search_id = egui::Id::new("input-search-query");
            let mut query = ui
                .ctx()
                .data_mut(|d| d.get_temp::<String>(search_id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let cr = ui.style().visuals.widgets.inactive.corner_radius;
                let cats_snapshot = s.categories.clone();
                let tab_btn = |ui: &mut egui::Ui,
                               col: Color32,
                               label: &str,
                               is_all: bool,
                               sel: bool,
                               tip: String|
                 -> bool {
                    let font = egui::FontId::proportional(11.0);
                    let galley = ui
                        .fonts(|f| f.layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE));
                    let dot_w = if is_all { 0.0 } else { 11.0 };
                    let w = (galley.size().x + dot_w + 16.0).max(38.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let bg = if sel {
                        col
                    } else if is_all {
                        BTN
                    } else {
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150)
                    };
                    ui.painter().rect_filled(r, cr, bg);
                    let mut text_x = r.left() + 8.0;
                    if !is_all {
                        ui.painter().circle_filled(
                            egui::pos2(r.left() + 10.0, r.center().y),
                            3.5,
                            Color32::WHITE,
                        );
                        text_x = r.left() + 18.0;
                    }
                    ui.painter().text(
                        egui::pos2(text_x, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        font,
                        Color32::WHITE,
                    );
                    if sel {
                        ui.painter().rect_stroke(
                            r.shrink(1.0),
                            cr,
                            Stroke::new(2.0_f32, Color32::WHITE),
                            egui::StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_stroke(
                            r.shrink(1.0),
                            cr,
                            Stroke::new(1.0_f32, Color32::from_white_alpha(140)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    resp.on_hover_text(tip).clicked()
                };
                egui::ScrollArea::horizontal()
                    .id_salt("cat-tabs-scroll")
                    .auto_shrink([true, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for (k, cat) in cats_snapshot.iter().enumerate() {
                                let sel = if cat.is_all {
                                    s.filter.is_none()
                                } else {
                                    s.filter == Some(k as u8)
                                };
                                let count = s.category_match_count(cat, Some(k));
                                let tip = if cat.description.trim().is_empty() {
                                    format!("{} ({count})", cat.name)
                                } else {
                                    format!("{} — {} ({count})", cat.name, cat.description)
                                };
                                if tab_btn(ui, cat.color32(), &cat.name, cat.is_all, sel, tip) {
                                    s.filter = if cat.is_all { None } else { Some(k as u8) };
                                }
                            }
                            let (gr, gresp) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            let gresp = gresp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let gbg = if s.categories_dialog {
                                HOVER
                            } else if gresp.hovered() {
                                ui.visuals().widgets.hovered.bg_fill
                            } else {
                                BTN
                            };
                            ui.painter().rect_filled(gr, cr, gbg);
                            if gresp.hovered() || s.categories_dialog {
                                ui.painter().rect_stroke(
                                    gr.shrink(0.5),
                                    cr,
                                    Stroke::new(1.0_f32, Color32::from_white_alpha(140)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let icon_r =
                                egui::Rect::from_center_size(gr.center(), Vec2::splat(12.5));
                            crate::ui::icons::paint(
                                ui.painter(),
                                icon_r,
                                crate::ui::icons::Icon::Gear,
                                Color32::WHITE,
                            );
                            if gresp.on_hover_text(tr(ui, "Manage Categories")).clicked() {
                                s.categories_dialog = true;
                            }
                        });
                    });
                ui.add_space(6.0);
                let search_w = (ui.available_width() - 96.0).clamp(90.0, 180.0);
                if ui
                    .add_sized(
                        [search_w, 22.0],
                        egui::TextEdit::singleline(&mut query)
                            .hint_text(tr(ui, "Search inputs...")),
                    )
                    .changed()
                {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(search_id, query.clone()));
                }
                if !query.is_empty()
                    && ui
                        .add_sized([22.0, 22.0], egui::Button::new("×").corner_radius(cr))
                        .on_hover_text(tr(ui, "Clear search"))
                        .clicked()
                {
                    query.clear();
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(search_id, String::new()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let total = s.inputs.len();
                    let ql = query.trim().to_ascii_lowercase();
                    let shown = s
                        .inputs
                        .iter()
                        .filter(|inp| {
                            s.filter
                                .is_none_or(|c| s.input_matches_category(usize::from(c), inp))
                                && (ql.is_empty() || inp.title.to_ascii_lowercase().contains(&ql))
                        })
                        .count();
                    let count_lbl = if shown == total {
                        format!("{total} {}", tr(ui, "inputs"))
                    } else {
                        format!("{shown} / {total}")
                    };
                    ui.label(RichText::new(count_lbl).size(11.0).color(TEXT_DIM));
                });
            });
            let query_lower = query.trim().to_ascii_lowercase();
            let (line, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, EDGE);
            ui.add_space(2.0);
            // Inputs are laid out as a grid: as many tiles per row as fit the width, then a new
            // row below; the list scrolls vertically when it gets taller than the panel.
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // ms::get_g @0x12e6c4: rows are tile height + 4 apart.
                    // ms::zzzzzw @0x132d60 IL_00ad: every tile panel has Margin = Padding(2), so tiles
                    // sit 2 px in from the list edge and 2 + 2 = 4 px apart.
                    const TILE_MARGIN: f32 = 2.0;
                    const GAP: f32 = TILE_MARGIN * 2.0;
                    let (tile_w, tile_h) = tile_size(s);
                    let avail = ui.available_width() - TILE_MARGIN * 2.0;
                    // Carry the layout flags from the filter pass so reflow doesn't look up every ID.
                    let mut cells: Vec<_> = s
                        .inputs
                        .iter()
                        .enumerate()
                        .filter(|(_, i)| {
                            s.filter
                                .is_none_or(|f| s.input_matches_category(usize::from(f), i))
                                && (query_lower.is_empty()
                                    || i.title.to_ascii_lowercase().contains(&query_lower))
                        })
                        .map(|(n, input)| {
                            Some((
                                input.id,
                                n + 1,
                                input.collapsed,
                                match input.kind {
                                    Kind::Replay { channel, .. } if !input.collapsed => {
                                        Some(channel)
                                    }
                                    _ => None,
                                },
                            ))
                        })
                        .collect();
                    cells.push(None);
                    // Tiles flow in input order, left to right, then on to the next row; every tile
                    // keeps the full row height. A shrunk tile is a narrow upright strip (26 px wide),
                    // so it stays in its place and the inputs after it just move up beside it.
                    let mut placed = Vec::new();
                    let (mut x, mut y) = (TILE_MARGIN, TILE_MARGIN);
                    for (index, cell) in cells.iter().enumerate() {
                        let w = if cell.is_some_and(|(_, _, collapsed, _)| collapsed) {
                            TILE_HEADER
                        } else {
                            tile_w
                        };
                        let strip = cell.is_some_and(|(_, _, _, replay)| replay == Some(0));
                        let span = w + if strip { REPLAY_STRIP_WIDTH + GAP } else { 0.0 };
                        let next_is_replay_b = cells
                            .get(index + 1)
                            .and_then(|next| *next)
                            .is_some_and(|(_, _, _, replay)| replay == Some(1));
                        let pair = span + GAP + tile_w;
                        let row_width = if strip && next_is_replay_b && pair <= avail {
                            pair
                        } else {
                            span
                        };
                        if x > TILE_MARGIN && x + row_width > TILE_MARGIN + avail + 0.5 {
                            x = TILE_MARGIN;
                            y += tile_h + GAP;
                        }
                        placed.push((cell.map(|(id, number, _, _)| (id, number)), x, y, w, strip));
                        x += span + GAP;
                    }
                    let total_h = y + tile_h + TILE_MARGIN;
                    let (area, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), total_h.max(1.0)),
                        Sense::hover(),
                    );
                    let visible = ui.clip_rect();
                    let dragging = egui::DragAndDrop::payload::<u32>(ui.ctx()).is_some();
                    let mut rects: Vec<(u32, egui::Rect)> = Vec::new();
                    for (cell, x, y, w, strip) in placed {
                        let r = egui::Rect::from_min_size(
                            area.min + Vec2::new(x, y),
                            Vec2::new(w, tile_h),
                        );
                        if r.bottom() < visible.top() || r.top() > visible.bottom() {
                            continue;
                        }
                        match cell {
                            Some((id, number)) => {
                                let mut child = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(r)
                                        .layout(egui::Layout::top_down(egui::Align::Min))
                                        .id_salt(("tile", id)),
                                );
                                tile(&mut child, s, id, number, t);
                                if strip {
                                    let controls = egui::Rect::from_min_size(
                                        r.right_top() + Vec2::new(GAP, 0.0),
                                        Vec2::new(REPLAY_STRIP_WIDTH, tile_h),
                                    );
                                    let mut child = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(controls)
                                            .layout(egui::Layout::top_down(egui::Align::Center))
                                            .id_salt(("replay-strip", id)),
                                    );
                                    replay_strip(&mut child, s, t);
                                }
                                if dragging {
                                    rects.push((id, r));
                                }
                            }
                            None => {
                                let r = egui::Rect::from_min_size(r.min, Vec2::new(tile_w, tile_h));
                                let resp = ui
                                    .interact(r, egui::Id::new("add-input-tile"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let p = ui.painter();
                                let cr = ui.style().visuals.widgets.inactive.corner_radius;
                                if resp.hovered() {
                                    p.rect_filled(r.shrink(2.0), cr, Color32::from_white_alpha(18));
                                }
                                let stroke_col = if resp.hovered() {
                                    Color32::from_white_alpha(120)
                                } else {
                                    EDGE
                                };
                                p.rect_stroke(
                                    r.shrink(2.0),
                                    cr,
                                    Stroke::new(1.0_f32, stroke_col),
                                    egui::StrokeKind::Inside,
                                );
                                p.text(
                                    r.center() - Vec2::new(0.0, 8.0),
                                    egui::Align2::CENTER_CENTER,
                                    "+",
                                    egui::FontId::proportional(30.0),
                                    TEXT_DIM,
                                );
                                p.text(
                                    r.center() + Vec2::new(0.0, 18.0),
                                    egui::Align2::CENTER_CENTER,
                                    tr(ui, "Add Input"),
                                    egui::FontId::proportional(12.0),
                                    TEXT_DIM,
                                );
                                if resp.clicked() {
                                    s.add_dialog.open = true;
                                }
                            }
                        }
                    }
                    // Drag an input by its title bar and drop it on another input: it takes that
                    // input's place (ms::zzzzzb @0x1324bc → ms::zzzzzc @0x132560).
                    if let Some(from) = egui::DragAndDrop::payload::<u32>(ui.ctx()).map(|p| *p) {
                        if let Some(pos) = ui.ctx().pointer_latest_pos() {
                            let target = rects.iter().find(|(_, r)| r.contains(pos)).copied();
                            if let Some((to, r)) = target {
                                if to != from {
                                    ui.painter().rect_stroke(
                                        r.expand(1.0),
                                        0.0,
                                        Stroke::new(3.0_f32, CYAN),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                            }
                            let title = s
                                .input(from)
                                .map(|i| format!("{}  {}", s.number_of(i.id), i.title))
                                .unwrap_or_default();
                            let lp = ui.ctx().layer_painter(egui::LayerId::new(
                                egui::Order::Tooltip,
                                egui::Id::new("drag-ghost"),
                            ));
                            let gr = egui::Rect::from_min_size(
                                pos + Vec2::new(12.0, 8.0),
                                Vec2::new(tile_w * 0.8, TILE_HEADER),
                            );
                            lp.rect_filled(gr, 2.0, s.cfg.preview_colour.gamma_multiply(0.85));
                            lp.text(
                                gr.left_center() + Vec2::new(8.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                title,
                                egui::FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            if ui.input(|i| i.pointer.any_released()) {
                                if let Some((to, _)) = target {
                                    s.move_input(from, to);
                                }
                                egui::DragAndDrop::clear_payload(ui.ctx());
                            }
                        }
                    }
                    if s.inputs.len() == 1 && matches!(s.inputs[0].kind, Kind::Blank) {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr(
                                    ui,
                                    "Tip: Click Add Input (bottom-left) to add a camera, video, NDI source, or title.",
                                ))
                                .size(11.5)
                                .color(TEXT_DIM),
                            );
                        });
                    }
                });
        });
}

// Input tile layout of the original (ms::.cctor @0x12e000, ms::get_f @0x12e654):
// Title bar j = 26, picture = InputSize (208x156), button row k = 20.
pub(crate) const TILE_HEADER: f32 = 26.0;
pub(crate) const TILE_ROW: f32 = 20.0;
pub(crate) const BW_CLOSE: f32 = 42.0;
pub(crate) const BW_CUT: f32 = 33.0;
#[allow(dead_code)]
pub(crate) const BW_LOOP: f32 = 38.0;
#[allow(dead_code)]
pub(crate) const BW_AUDIO: f32 = 65.0;
#[allow(dead_code)]
pub(crate) const BW_ICON: f32 = 24.0;

/// (width, height) of one input tile from the InputSize setting.
pub(crate) fn tile_size(s: &Switcher) -> (f32, f32) {
    (s.cfg.input_w, TILE_HEADER + s.cfg.input_h + TILE_ROW * 2.0)
}

/// A flat tile button of a fixed width (the original's button widths).
pub(crate) fn tile_btn(
    ui: &mut egui::Ui,
    text: &str,
    w: f32,
    active: bool,
    enabled: bool,
    on_col: Color32,
) -> egui::Response {
    let text = tr(ui, text);
    let col = if !enabled {
        TEXT_DIM.gamma_multiply(0.6)
    } else if active {
        Color32::BLACK
    } else {
        TEXT
    };
    let b = egui::Button::new(RichText::new(text).size(11.0).color(col))
        .fill(if active { on_col } else { BTN_DARK })
        .stroke(Stroke::NONE)
        .corner_radius(0)
        .min_size(Vec2::new(w, TILE_ROW));
    let resp = ui
        .add_enabled_ui(enabled, |ui| {
            ui.spacing_mut().button_padding.x = ui.spacing().button_padding.x.min(2.0);
            ui.spacing_mut().button_padding.y = 1.0;
            ui.add_sized([w, TILE_ROW], b)
        })
        .inner;
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

pub(crate) fn tile(ui: &mut egui::Ui, s: &mut Switcher, id: u32, number: usize, t: f64) {
    let (tile_w, tile_h) = tile_size(s);
    let (pic_w, pic_h) = (s.cfg.input_w, s.cfg.input_h);
    let show_numbers = s.cfg.input_numbers;
    let close_confirm = s.cfg.input_close_confirm;
    let Some(inp) = s.input(id) else { return };
    let is_out = s.tally_contains(s.output, id);
    let is_prev = s.tally_contains(s.preview, id);
    let border = if is_out {
        s.cfg.output_colour
    } else if is_prev {
        s.cfg.preview_colour
    } else {
        EDGE
    };
    let title = inp.title.clone();
    let cat = inp.category;
    let cat_color = cat
        .and_then(|c| s.categories.get(c as usize))
        .map(InputCategory::color32);
    let loop_on = inp.loop_on;
    let audio_on = inp.audio_on;
    let has_audio = inp.kind.has_audio();
    let playable = inp.kind.playable();
    let _ = border;
    let frame = egui::Frame::new()
        .fill(PANEL)
        .inner_margin(egui::Margin::same(0));
    frame.show(ui, |ui| { ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
        ui.spacing_mut().button_padding = Vec2::new(2.0, 1.0);
        ui.spacing_mut().interact_size.y = TILE_ROW;
        let shrunk = s.input(id).map(|i| i.collapsed).unwrap_or(false);
        // A shrunk input keeps its full height and becomes a narrow upright strip as wide as the
        // title bar is tall (26 px), so the inputs keep their rows and places.
        ui.set_width(if shrunk { TILE_HEADER } else { tile_w });
        ui.set_height(tile_h);
        // Header bar: green when on Output, orange when in Preview (as in the original).
        let hsize = if shrunk { Vec2::new(TILE_HEADER, tile_h) } else { Vec2::new(tile_w, TILE_HEADER) };
        let (hr, header) = ui.allocate_exact_size(hsize, Sense::click_and_drag());
        let header_dragged = header.dragged();
        let header = header.on_hover_cursor(if header_dragged { egui::CursorIcon::Grabbing } else { egui::CursorIcon::PointingHand });
        // Dragging the title bar carries the input (dropped on another input in inputs_panel).
        header.dnd_set_drag_payload(id);
        let hcol = if is_out { s.cfg.output_colour } else if is_prev { s.cfg.preview_colour } else { BTN };
        let close_rect = egui::Rect::from_min_size(
            if shrunk { egui::pos2(hr.left(), hr.bottom() - TILE_HEADER) }
            else { egui::pos2(hr.right() - TILE_HEADER, hr.top()) },
            Vec2::splat(TILE_HEADER),
        );
        let close = ui.interact(close_rect, ui.id().with(("input-close", id)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Close this Input");
        let p = ui.painter();
        p.rect_filled(hr, 0.0, hcol);
        if shrunk {
            if let Some(col) = cat_color {
                p.rect_filled(egui::Rect::from_min_size(hr.min, Vec2::new(hr.width(), 4.0)), 0.0, col);
            }
            let mut y = hr.top() + 8.0;
            if show_numbers {
                let g = p.layout_no_wrap(number.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
                y += g.size().y;
                p.galley(egui::pos2(hr.center().x - g.size().x / 2.0, y - g.size().y), g, Color32::WHITE);
                y += 8.0;
            }
            // Title written top to bottom, cut to the strip's height.
            let room = (close_rect.top() - y - 6.0).max(0.0);
            let mut txt = title.clone();
            let mut g = p.layout_no_wrap(txt.clone(), egui::FontId::proportional(13.0), Color32::WHITE);
            while g.size().x > room && !txt.is_empty() {
                txt.pop();
                g = p.layout_no_wrap(format!("{txt}…"), egui::FontId::proportional(13.0), Color32::WHITE);
            }
            let x = hr.center().x + g.size().y / 2.0;
            p.add(egui::epaint::TextShape::new(egui::pos2(x, y), g, Color32::WHITE).with_angle(std::f32::consts::FRAC_PI_2));
        } else {
            if let Some(col) = cat_color {
                p.rect_filled(egui::Rect::from_min_size(hr.min, Vec2::new(4.0, hr.height())), 0.0, col);
            }
            if show_numbers {
                p.text(hr.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, number.to_string(), egui::FontId::proportional(13.0), Color32::WHITE);
            }
        }
        let mut bx = close_rect.left() - 4.0;
        let mut badge = |txt: &str, col: Color32| {
            let g = p.layout_no_wrap(txt.into(), egui::FontId::proportional(9.0), Color32::BLACK);
            let r = egui::Rect::from_min_size(egui::pos2(bx - g.size().x - 6.0, hr.top() + 5.0), Vec2::new(g.size().x + 6.0, hr.height() - 10.0));
            p.rect_filled(r, 2.0, col);
            p.galley(r.min + Vec2::new(3.0, (r.height() - g.size().y) / 2.0), g, Color32::BLACK);
            bx = r.left() - 3.0;
        };
        if !shrunk {
            if let Some(Kind::Device { blackmagic: true, .. }) = s.input(id).map(|i| &i.kind) {
                badge("BMD", Color32::from_rgb(0xff, 0xb0, 0x30));
            }
            if s.input(id).map(|i| i.key.on).unwrap_or(false) {
                badge("KEY", Color32::from_rgb(0x50, 0xe0, 0x70));
            }
            let clip = egui::Rect::from_min_max(hr.min, egui::pos2(bx, hr.bottom()));
            p.with_clip_rect(clip).text(hr.left_center() + Vec2::new(if show_numbers { 32.0 } else { 10.0 }, 0.0), egui::Align2::LEFT_CENTER, &title, egui::FontId::proportional(13.0), Color32::WHITE);
        }
        if close.hovered() {
            p.rect_filled(close_rect, 0.0, Color32::from_rgb(0xc4, 0x35, 0x35));
        }
        let centre = close_rect.center();
        for slope in [-1.0, 1.0] {
            let d = Vec2::new(4.0, 4.0 * slope);
            p.line_segment([centre - d, centre + d], Stroke::new(1.5_f32, Color32::WHITE));
        }
        if close.clicked() {
            if close_confirm {
                s.confirm_close = Some(id);
                if let Some(i) = s.input_mut(id) {
                    i.collapsed = false;
                }
            } else {
                s.remove_input(id);
            }
            return;
        }
        // Title bar: click → Preview (ms::zx / ms::zy), double-click → shrink the tile to a
        // narrow upright strip (and back), right-click → menu. Double-click on the picture still
        // opens Input Settings.
        let collapsed = s.input(id).map(|i| i.collapsed).unwrap_or(false);
        if header.double_clicked() {
            if let Some(i) = s.input_mut(id) {
                i.collapsed = !i.collapsed;
            }
        } else if header.clicked() {
            s.select_preview(id);
        }
        let header = header.on_hover_text(if collapsed {
            "Click: send to Preview · Double-click: show the whole input · Drag onto another input: move it there · Right-click: menu"
        } else {
            "Click: send to Preview · Double-click: shrink to a narrow strip · Drag onto another input: move it there · Right-click: menu"
        });
        header.context_menu(|ui| {
            if s.input(id).is_some_and(|i| matches!(i.kind, Kind::GtTitle { .. })) &&
                ui.button("Title Editor…").clicked()
            {
                s.cfg.input_page = 0;
                s.settings_input = Some(id);
                ui.close_menu();
            }
            if ui.button("Input Settings…").clicked() {
                s.settings_input = Some(id);
                ui.close_menu();
            }
            if ui.button(tr(ui, "Duplicate")).clicked() {
                match s.duplicate_input(id) {
                    Ok(_) => s.notice("Input duplicated"),
                    Err(msg) => s.alert(msg),
                }
                ui.close_menu();
            }
            if ui.button(if collapsed { "Expand" } else { "Shrink" }).clicked() {
                if let Some(i) = s.input_mut(id) {
                    i.collapsed = !i.collapsed;
                }
                ui.close_menu();
            }
            ui.separator();
            if matches!(s.input(id).map(|input| &input.kind), Some(Kind::Mix { .. })) {
                let choices: Vec<_> = s.inputs.iter().filter(|input| input.id != id)
                    .map(|input| (input.id, input.title.clone())).collect();
                if let Some(input) = s.input_mut(id) {
                    let title = choices.iter().find(|(id, _)| Some(*id) == input.mix_preview)
                        .map_or("Select Mix Preview", |(_, title)| title.as_str());
                    egui::ComboBox::from_id_salt(("mix-preview", id)).selected_text(title).show_ui(ui, |ui| {
                        for (source, label) in &choices {
                            ui.selectable_value(&mut input.mix_preview, Some(*source), label);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Mix Cut").clicked() { s.take_mix(id, false, t); }
                    if ui.button("Mix Fade").clicked() { s.take_mix(id, true, t); }
                });
                ui.separator();
            }
            ui.label("Category");
            if ui.button(tr(ui, "None")).clicked() {
                s.push_undo("Change Category");
                if let Some(i) = s.input_mut(id) {
                    i.category = None;
                }
                ui.close_menu();
            }
            let cat_items: Vec<(usize, String, Color32)> = s
                .categories
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_all)
                .map(|(k, c)| (k, c.name.clone(), c.color32()))
                .collect();
            for (k, name, col) in cat_items {
                ui.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 4.5, col);
                    if ui.button(&name).clicked() {
                        s.push_undo("Change Category");
                        if let Some(i) = s.input_mut(id) {
                            i.category = Some(k as u8);
                        }
                        ui.close_menu();
                    }
                });
            }
        });
        if collapsed {
            // Shrunk: only the title bar shows.
            return;
        }
        // thumbnail
        let tw = pic_w;
        let th = pic_h;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let painter = ui.painter_at(r);
        if let Some(inp) = s.input(id) {
            if inp.kind.transparent() {
                checker(&painter, r);
            } else {
                painter.rect_filled(r, 0.0, Color32::BLACK);
            }
            let live = match inp.kind { Kind::Replay { channel, .. } => s.replay_live_source(channel), _ => None };
            if let Some(camera) = live {
                draw_replay_camera(&painter, r, s, t, camera);
            } else if s.cfg.no_input_effects {
                draw_plain(&painter, r, inp, t);
            } else {
                draw_source(&painter, r, inp, 1.0, t, &s.inputs);
            }
            if s.cfg.input_meter && inp.kind.has_audio() {
                picture_audio_meter(&painter, r, inp.level);
            }
            if inp.stale_secs > 0.0 {
                // The picture on the card is the last one received: say so, so that nobody cuts to it.
                let bar = egui::Rect::from_min_max(egui::pos2(r.left(), r.center().y - 9.0), egui::pos2(r.right(), r.center().y + 9.0));
                painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(0xc0, 0x10, 0x10, 215));
                painter.text(bar.center(), egui::Align2::CENTER_CENTER, format!("NO PICTURE {:.0} s", inp.stale_secs),
                    egui::FontId::proportional(11.0), Color32::WHITE);
            }
            if playable {
                let k = (inp.pos / inp.duration.max(0.01)).clamp(0.0, 1.0);
                let bar = egui::Rect::from_min_size(egui::pos2(r.left(), r.bottom() - 3.0), Vec2::new(r.width() * k, 3.0));
                painter.rect_filled(bar, 0.0, Color32::from_rgb(0x40, 0xa0, 0xff));
            }
        }
        // ms::zzzzzp / ms::zx @0x12f944: a click on the picture puts the input in Preview (ms::zy);
        // a double-click opens its Input Settings (ms::zzzzzi → zzzzm → CogMouseUp).
        if resp.double_clicked() {
            s.settings_input = Some(id);
        } else if resp.clicked() {
            s.select_preview(id);
        }
        resp.on_hover_text(tr(ui, "Click: send to Preview · Double-click: Input Settings"));

        // Playback, overlay assignment and audio controls use separate rows.
        if s.confirm_close == Some(id) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.label(RichText::new("Close input?").color(Color32::WHITE).size(11.0));
                if tile_btn(ui, "YES", BW_CLOSE, true, true, Color32::from_rgb(0xff, 0x18, 0x18)).clicked() {
                    s.remove_input(id);
                }
                if tile_btn(ui, "No", BW_CUT, false, true, BTN).clicked() {
                    s.confirm_close = None;
                }
            });
        } else {
            // Compact 2-row control strip aligned in matching columns:
            // Row 1: [1][2][3][4] [GO][Cut] [Play/Pause][Loop]
            // Row 2: [5][6][7][8] [  Audio  ] [Preview][Settings]
            let inner_w = (tile_w - 7.0).max(80.0);
            let ov_w = inner_w * 0.105;
            let act_w = inner_w * 0.15;
            let audio_w = act_w * 2.0 + 1.0;
            let icon_w = (inner_w - ov_w * 4.0 - act_w * 2.0) * 0.5;
            let overlay_slot = |ui: &mut egui::Ui, s: &mut Switcher, c: usize| {
                let assigned = s.overlays[c].assigned.filter(|source| source.input == id);
                let target = if assigned.is_some_and(|source| source.on_preview) {
                    "Preview"
                } else {
                    "Output"
                };
                let tip = if assigned.is_some() {
                    format!("Clear Overlay {} ({target})", c + 1)
                } else {
                    format!("Activate Overlay {} (right-click activates on Preview)", c + 1)
                };
                let r = tile_btn(ui, &(c + 1).to_string(), ov_w, assigned.is_some(), true, CYAN)
                    .on_hover_text(tip);
                if r.secondary_clicked() {
                    s.press_input_overlay(c, id, true);
                } else if r.clicked() {
                    s.press_input_overlay(c, id, false);
                }
            };
            // Row 1
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.spacing_mut().button_padding.x = 1.0;
                for c in 0..4 {
                    overlay_slot(ui, s, c);
                }
                let action = s.input(id).map(|input| input.go_action.as_str()).unwrap_or_default();
                let hint = if action.trim().is_empty() { "Quick Play" } else { action };
                if tile_btn(ui, "GO", act_w, false, true, BTN).on_hover_text(hint).clicked() {
                    s.go_input(id, t);
                }
                if tile_btn(ui, "Cut", act_w, false, true, BTN)
                    .on_hover_text("Switch this Input directly to Output")
                    .clicked()
                {
                    s.cut_direct(id);
                }
                let playing = s.input(id).map(|i| i.playing).unwrap_or(false);
                if tile_btn(
                    ui,
                    if playable {
                        if playing { "||" } else { "▶" }
                    } else {
                        ""
                    },
                    icon_w,
                    playing,
                    playable,
                    Color32::from_rgb(0x50, 0x9a, 0xe0),
                )
                .on_hover_text("Play or pause this Input")
                .clicked()
                {
                    if let Some(i) = s.input_mut(id) {
                        if !i.playing && i.duration > 0.0 && i.pos + 0.05 >= i.duration {
                            i.restart_req = true;
                        }
                        i.playing = !i.playing;
                    }
                }
                if tile_btn(
                    ui,
                    if playable { "⟲" } else { "" },
                    icon_w,
                    loop_on,
                    playable,
                    Color32::from_rgb(0x50, 0x9a, 0xe0),
                )
                .on_hover_text("Enable looping of this Input when it has finished playing")
                .clicked()
                {
                    if let Some(i) = s.input_mut(id) {
                        i.loop_on = !i.loop_on;
                    }
                }
            });
            // Row 2
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.spacing_mut().button_padding.x = 1.0;
                for c in 4..OVERLAY_CHANNELS {
                    overlay_slot(ui, s, c);
                }
                let is_slides = s.input(id).is_some_and(|i| matches!(i.kind, Kind::Presentation { .. }));
                if is_slides {
                    if let Some(input) = s.input_mut(id) {
                        let current = input
                            .seek_ms
                            .map_or(input.pos.max(0.0) as u64, |ms| ms / 1000);
                        let count = input.duration.max(0.0) as u64;
                        let slide_w = (audio_w - 1.0) * 0.5;
                        if tile_btn(ui, "‹", slide_w, false, current > 0, BTN)
                            .on_hover_text("Previous slide")
                            .clicked()
                        {
                            let next = (current - 1) * 1000;
                            input.pos = next as f32 / 1000.0;
                            input.seek_ms = Some(next);
                        }
                        if tile_btn(
                            ui,
                            "›",
                            slide_w,
                            false,
                            current + 1 < count,
                            BTN,
                        )
                        .on_hover_text("Next slide")
                        .clicked()
                        {
                            let next = (current + 1) * 1000;
                            input.pos = next as f32 / 1000.0;
                            input.seek_ms = Some(next);
                        }
                    }
                } else if tile_btn(
                    ui,
                    "Audio",
                    audio_w,
                    audio_on && has_audio,
                    has_audio,
                    Color32::from_rgb(0x4c, 0xc0, 0x50),
                )
                .on_hover_text("Turn on or off the audio on this Input")
                .clicked()
                {
                    if let Some(i) = s.input_mut(id) {
                        i.audio_on = !i.audio_on;
                    }
                }
                // Preview monitor icon button
                let pvw_active = s.input_preview == Some(id);
                let pvw_resp = tile_btn(ui, "", icon_w, pvw_active, true, s.cfg.preview_colour)
                    .on_hover_text("Open a larger preview of this input");
                {
                    let c = pvw_resp.rect.center();
                    let stroke = Stroke::new(
                        1.1_f32,
                        if pvw_active {
                            Color32::BLACK
                        } else {
                            Color32::from_gray(225)
                        },
                    );
                    let screen = egui::Rect::from_center_size(c - Vec2::new(0.0, 1.0), Vec2::new(10.0, 7.0));
                    ui.painter().rect_stroke(screen, 0.5, stroke, egui::StrokeKind::Inside);
                    ui.painter().line_segment(
                        [egui::pos2(c.x - 2.5, screen.bottom() + 2.0), egui::pos2(c.x + 2.5, screen.bottom() + 2.0)],
                        stroke,
                    );
                    ui.painter().line_segment(
                        [egui::pos2(c.x, screen.bottom()), egui::pos2(c.x, screen.bottom() + 2.0)],
                        stroke,
                    );
                }
                if pvw_resp.clicked() {
                    s.input_preview = Some(id);
                    ui.ctx().send_viewport_cmd_to(
                        egui::ViewportId::from_hash_of("livemix-input-preview"),
                        egui::ViewportCommand::Focus,
                    );
                }
                if tile_btn(
                    ui,
                    "⚙",
                    icon_w,
                    s.settings_input == Some(id),
                    true,
                    Color32::from_rgb(0x50, 0x9a, 0xe0),
                )
                .on_hover_text(tr(ui, "Input Settings"))
                .clicked()
                {
                    s.settings_input = Some(id);
                }
            });
        }
    }); });
}

// ---------------------------------------------------------------- input settings window

/// The original's Input Settings sections, in its order (frmInputSettings.tMenu.*), plus the
/// Audio is mixed in the separate Audio Mixer. In Input Settings it is
/// reachable from General > Audio Settings, so it lives here as its own section.
pub(crate) const INPUT_PAGES: [&str; 14] = [
    "General",
    "Colour Adjust",
    "Colour Key",
    "Colour Correction",
    "Audio",
    "Effects",
    "Position",
    "Layers",
    "Triggers",
    "Tally Lights",
    "PTZ",
    "Advanced",
    "Telestrator",
    "Teleprompter",
];
/// Sections built in this version (indexes into INPUT_PAGES).
pub(crate) const INPUT_PAGES_BUILT: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];

/// cboAspectRatio entries: value 0 keeps the source's own shape.
pub(crate) const ASPECTS: [(f32, &str); 9] = [
    (0.0, "Default"),
    (16.0 / 9.0, "16:9"),
    (4.0 / 3.0, "4:3"),
    (16.0 / 10.0, "16:10"),
    (21.0 / 9.0, "21:9"),
    (2.35, "2.35:1"),
    (1.85, "1.85:1"),
    (1.0, "1:1"),
    (9.0 / 16.0, "9:16"),
];

pub(crate) fn aspect_name(v: f32) -> &'static str {
    ASPECTS
        .iter()
        .find(|(a, _)| (a - v).abs() < 0.001)
        .map_or("Custom", |(_, n)| n)
}

pub(crate) fn input_ptz(ui: &mut egui::Ui, input: &mut Input) {
    use ptz::Ptz;
    let key = egui::Id::new(("ptz-result", input.id));
    let result: Arc<Mutex<Option<Result<(), String>>>> = ui.data_mut(|data| {
        data.get_temp_mut_or_insert_with(key, || Arc::new(Mutex::new(Some(Ok(())))))
            .clone()
    });
    let state = result.lock().unwrap().clone();
    ui.label("Camera IP address");
    ui.text_edit_singleline(&mut input.ptz_address);
    ui.label("VISCA over UDP uses port 52381 by default.");
    let mut preset = ui.data_mut(|data| data.get_temp::<u8>(key.with("preset")).unwrap_or(0));
    let mut command = None;
    ui.add_enabled_ui(
        state.is_some() && !input.ptz_address.trim().is_empty(),
        |ui| {
            egui::Grid::new(key.with("movement")).show(ui, |ui| {
                ui.label("");
                if ui.button("↑").clicked() {
                    command = Some(Ptz::Move { pan: 0, tilt: 1 });
                }
                ui.end_row();
                if ui.button("←").clicked() {
                    command = Some(Ptz::Move { pan: -1, tilt: 0 });
                }
                if ui.button("Home").clicked() {
                    command = Some(Ptz::Home);
                }
                if ui.button("→").clicked() {
                    command = Some(Ptz::Move { pan: 1, tilt: 0 });
                }
                ui.end_row();
                ui.label("");
                if ui.button("↓").clicked() {
                    command = Some(Ptz::Move { pan: 0, tilt: -1 });
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if ui.button("Zoom in").clicked() {
                    command = Some(Ptz::ZoomIn);
                }
                if ui.button("Zoom out").clicked() {
                    command = Some(Ptz::ZoomOut);
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut preset)
                        .range(0..=15)
                        .prefix("Preset "),
                );
                if ui.button("Recall").clicked() {
                    command = Some(Ptz::Recall(preset));
                }
                if ui.button("Store").clicked() {
                    command = Some(Ptz::Store(preset));
                }
            });
        },
    );
    ui.data_mut(|data| data.insert_temp(key.with("preset"), preset));
    if let Some(command) = command {
        *result.lock().unwrap() = None;
        let address = input.ptz_address.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            *result.lock().unwrap() = Some(ptz::send(&address, command));
            ctx.request_repaint();
        });
    }
    match state {
        None => {
            ui.label("Sending…");
        }
        Some(Err(error)) => {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        Some(Ok(())) => {}
    }
}

/// Camera capture options (grid rows): Resolution, Frame Rate and Video Format, picked from the
/// modes the camera itself offers; "Auto" takes the best one up to the Performance limit.
/// A new choice restarts the camera with that mode.
pub(crate) fn camera_mode_rows(ui: &mut egui::Ui, inp: &mut Input) {
    let (modes, cur, id) = (inp.cam_modes.clone(), inp.cam_current.clone(), inp.id);
    if camera_mode_fields(
        ui,
        id,
        &modes,
        cur.as_ref(),
        &mut inp.cam_mode,
        "Reading the camera's formats…",
    ) {
        inp.cam_current = None;
    }
    // Audio inputs are listed once per session here (listing them takes a moment).
    let key = egui::Id::new("camera-audio-devices");
    let devices: Arc<Vec<media::DeviceInfo>> = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(key, || Arc::new(audio::devices()))
            .clone()
    });
    camera_audio_row(ui, id, &devices, &mut inp.cam_audio);
}

/// Audio Device row: the audio input captured together with the camera picture. Capture cards
/// carry their audio on a separate Windows audio input, so it is picked here (None = no audio).
pub(crate) fn camera_audio_row(
    ui: &mut egui::Ui,
    id: u32,
    devices: &[media::DeviceInfo],
    chosen: &mut Option<String>,
) {
    ui.label(tr(ui, "Audio Device"));
    let name_of = |link: &str| link.strip_prefix("audio:").unwrap_or(link).to_owned();
    let selected = chosen.clone().unwrap_or_else(|| "None".into());
    egui::ComboBox::from_id_salt(("cam-audio", id))
        .width(200.0)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui.selectable_label(chosen.is_none(), "None").clicked() {
                *chosen = None;
            }
            for d in devices {
                let name = name_of(&d.link);
                if ui
                    .selectable_label(chosen.as_deref() == Some(name.as_str()), &d.name)
                    .clicked()
                {
                    *chosen = Some(name);
                }
            }
        });
    ui.end_row();
}

/// The shared Resolution / Frame Rate / Video Format rows, used by Input Settings and the Add
/// Input dialog. `chosen` is None for Auto. Returns true when the user picked another mode.
pub(crate) fn camera_mode_fields(
    ui: &mut egui::Ui,
    id: u32,
    modes: &[media::CamMode],
    cur: Option<&media::CamMode>,
    chosen_mode: &mut Option<media::CamMode>,
    empty_text: &str,
) -> bool {
    let modes = modes.to_vec();
    let cur = cur.cloned();
    ui.label(tr(ui, "Resolution"));
    if modes.is_empty() {
        ui.label(RichText::new(empty_text).color(TEXT_DIM));
        ui.end_row();
        return false;
    }
    let chosen = chosen_mode.clone();
    // What the three lists show: the chosen mode, or (Auto) the one in use.
    let shown = chosen.clone().or(cur.clone());
    let res_name = |w: u32, h: u32| format!("{w} x {h}");
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    for m in &modes {
        if !sizes.contains(&(m.w, m.h)) {
            sizes.push((m.w, m.h));
        }
    }
    let mut pick: Option<Option<media::CamMode>> = None;
    let res_text = match &chosen {
        None => format!(
            "Auto ({})",
            cur.as_ref().map(|m| res_name(m.w, m.h)).unwrap_or_default()
        ),
        Some(m) => res_name(m.w, m.h),
    };
    egui::ComboBox::from_id_salt(("cam-res", id))
        .width(200.0)
        .selected_text(res_text)
        .show_ui(ui, |ui| {
            if ui.selectable_label(chosen.is_none(), "Auto").clicked() {
                pick = Some(None);
            }
            for (w, h) in &sizes {
                let sel = chosen.as_ref().map_or(false, |m| (m.w, m.h) == (*w, *h));
                if ui.selectable_label(sel, res_name(*w, *h)).clicked() {
                    // Highest frame rate at that size, keeping the current format when possible.
                    let fmt = shown.as_ref().map(|m| m.format.clone()).unwrap_or_default();
                    let mut c: Vec<&media::CamMode> =
                        modes.iter().filter(|m| (m.w, m.h) == (*w, *h)).collect();
                    c.sort_by(|a, b| {
                        b.fps()
                            .partial_cmp(&a.fps())
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then((b.format == fmt).cmp(&(a.format == fmt)))
                    });
                    pick = c.first().map(|m| Some((*m).clone()));
                }
            }
        });
    ui.end_row();
    if let Some(s) = &shown {
        ui.label(tr(ui, "Frame Rate"));
        let mut rates: Vec<&media::CamMode> =
            modes.iter().filter(|m| (m.w, m.h) == (s.w, s.h)).collect();
        rates.dedup_by(|a, b| (a.fps() - b.fps()).abs() < 0.001);
        let rate_name = |m: &media::CamMode| {
            let f = m.fps();
            let rate = if (f - f.round()).abs() < 0.01 {
                format!("{} fps", f.round() as i64)
            } else {
                format!("{f:.2} fps")
            };
            if m.interlaced {
                format!("{rate} interlaced")
            } else {
                rate
            }
        };
        egui::ComboBox::from_id_salt(("cam-fps", id))
            .width(200.0)
            .selected_text(rate_name(s))
            .show_ui(ui, |ui| {
                let mut seen: Vec<String> = Vec::new();
                for m in modes.iter().filter(|m| (m.w, m.h) == (s.w, s.h)) {
                    let n = rate_name(m);
                    if seen.contains(&n) {
                        continue;
                    }
                    seen.push(n.clone());
                    if ui
                        .selectable_label(chosen.is_some() && n == rate_name(s), n)
                        .clicked()
                    {
                        let same_fmt = modes.iter().find(|x| {
                            (x.w, x.h) == (s.w, s.h)
                                && (x.fps() - m.fps()).abs() < 0.001
                                && x.interlaced == m.interlaced
                                && x.format == s.format
                        });
                        pick = Some(Some(same_fmt.unwrap_or(m).clone()));
                    }
                }
            });
        let _ = rates;
        ui.end_row();
        ui.label("Video Format");
        egui::ComboBox::from_id_salt(("cam-fmt", id))
            .width(200.0)
            .selected_text(s.format.clone())
            .show_ui(ui, |ui| {
                for m in modes.iter().filter(|m| {
                    (m.w, m.h) == (s.w, s.h)
                        && (m.fps() - s.fps()).abs() < 0.001
                        && m.interlaced == s.interlaced
                }) {
                    if ui
                        .selectable_label(chosen.as_ref() == Some(m), m.format.clone())
                        .clicked()
                    {
                        pick = Some(Some(m.clone()));
                    }
                }
            });
        ui.end_row();
        // Reported by the camera for the selected mode; changing the Frame Rate picks the interlaced one.
        ui.label("");
        ui.add_enabled(
            false,
            egui::Checkbox::new(&mut { s.interlaced }, "Interlaced"),
        );
        ui.end_row();
        if cur.is_some() {
            ui.label("In use");
            ui.label(
                RichText::new(cur.as_ref().map(|m| m.label()).unwrap_or_default()).color(TEXT_DIM),
            );
            ui.end_row();
        }
    }
    if let Some(p) = pick {
        if p != *chosen_mode {
            *chosen_mode = p;
            return true;
        }
    }
    false
}

/// The picture of the slide after the one on air, so the operator sees what comes next before
/// pressing ›. Slides are the pictures the presentation was converted to.
pub(crate) fn next_slide_preview(ui: &mut egui::Ui, input: &Input) {
    let Some(folder) = input.slide_folder.clone() else {
        ui.label(
            RichText::new("Shown once the presentation is converted")
                .size(11.0)
                .color(TEXT_DIM),
        );
        return;
    };
    let current = input
        .seek_ms
        .map_or(input.pos.max(0.0) as u64, |ms| ms / 1000) as usize;
    let slides = ui.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::new(("slide-files", folder.clone())), || {
            crate::slides::slide_files(std::path::Path::new(&folder))
        })
        .clone()
    });
    let Some(path) = slides.get(current + 1).cloned() else {
        ui.label(
            RichText::new("This is the last slide")
                .size(11.0)
                .color(TEXT_DIM),
        );
        return;
    };
    let id = egui::Id::new(("slide-picture", path.clone()));
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .or_else(|| {
            let picture = image::open(&path).ok()?.thumbnail(480, 270).to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            let texture = ui.ctx().load_texture(
                path.to_string_lossy(),
                egui::ColorImage::from_rgba_unmultiplied(size, &picture),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(id, texture.clone()));
            Some(texture)
        });
    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            let scale = (240.0 / size.x).min(135.0 / size.y);
            ui.image((texture.id(), size * scale))
                .on_hover_text(format!("Slide {}", current + 2));
        }
        None => {
            ui.label(
                RichText::new("The next slide could not be read")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        }
    }
}

#[allow(dead_code)]
pub(crate) fn tile_slide_buttons(ui: &mut egui::Ui, input: &mut Input) {
    let current = input
        .seek_ms
        .map_or(input.pos.max(0.0) as u64, |ms| ms / 1000);
    let count = input.duration.max(0.0) as u64;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if tile_btn(ui, "‹", 16.0, false, current > 0, BTN_DARK)
            .on_hover_text("Previous slide")
            .clicked()
        {
            let next = (current - 1) * 1000;
            input.pos = next as f32 / 1000.0;
            input.seek_ms = Some(next);
        }
        ui.label(
            RichText::new(format!(
                "{} / {count}",
                if count == 0 { 0 } else { current + 1 }
            ))
            .size(11.0),
        );
        if tile_btn(ui, "›", 16.0, false, current + 1 < count, BTN_DARK)
            .on_hover_text("Next slide")
            .clicked()
        {
            let next = (current + 1) * 1000;
            input.pos = next as f32 / 1000.0;
            input.seek_ms = Some(next);
        }
    });
}

pub(crate) fn slide_buttons(ui: &mut egui::Ui, input: &mut Input) {
    let current = input
        .seek_ms
        .map_or(input.pos.max(0.0) as u64, |ms| ms / 1000);
    let count = input.duration.max(0.0) as u64;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if ui
            .add_enabled(current > 0, egui::Button::new("‹").small())
            .on_hover_text("Previous slide")
            .clicked()
        {
            let next = (current - 1) * 1000;
            input.pos = next as f32 / 1000.0;
            input.seek_ms = Some(next);
        }
        ui.label(format!(
            "{} / {count}",
            if count == 0 { 0 } else { current + 1 }
        ));
        if ui
            .add_enabled(current + 1 < count, egui::Button::new("›").small())
            .on_hover_text("Next slide")
            .clicked()
        {
            let next = (current + 1) * 1000;
            input.pos = next as f32 / 1000.0;
            input.seek_ms = Some(next);
        }
    });
}

pub(crate) fn input_general(
    ui: &mut egui::Ui,
    inp: &mut Input,
    others: &[(usize, u32, String)],
    page: &mut usize,
    project: ([u32; 2], f32),
    browse_relink: &mut bool,
    open_replay_setup: &mut bool,
    categories: &[InputCategory],
) {
    egui::Grid::new("in-general")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr(ui, "Name"));
            ui.text_edit_singleline(&mut inp.title);
            ui.end_row();
            ui.label("Type");
            let kind = match &inp.kind {
                Kind::Device { link, .. } if link.starts_with("ndi:") => "NDI",
                Kind::Device { link, .. } if link.starts_with("omt:") => "OMT",
                Kind::Device { link, .. }
                    if link.starts_with("srt:") && inp.sony_camera.is_some() =>
                {
                    "Sony Camera / SRT"
                }
                Kind::Device { link, .. } if link.starts_with("srt:") => "SRT",
                Kind::Device {
                    blackmagic: true, ..
                } => "Camera (Blackmagic)",
                Kind::Device { .. } => "Camera",
                Kind::VideoFile { .. } => "Video",
                Kind::VideoList { .. } => "List",
                Kind::Replay { .. } => "Instant Replay",
                Kind::ImageFile { .. } => "Image",
                Kind::Photos { .. } => "Photos",
                Kind::ImageSequence { .. } => "Image Sequence",
                Kind::Presentation { path } => {
                    if crate::slides::is_pdf(std::path::Path::new(path)) {
                        "PDF"
                    } else {
                        "PowerPoint"
                    }
                }
                Kind::Web { .. } => "Web Browser",
                Kind::VirtualSet { .. } => "Virtual Set",
                Kind::Mix { .. } => "Mix",
                Kind::VideoDelay { .. } => "Video Delay",
                Kind::Telestrator { .. } => "Telestrator",
                Kind::Teleprompter(_) => "Teleprompter",
                Kind::Desktop => "Desktop Capture",
                Kind::Colour(_) => "Colour",
                Kind::Bars => "Colour Bars",
                Kind::Blank => "Transparent",
                Kind::Title { .. } => "Title",
                Kind::GtTitle { .. } => "GT Title",
                Kind::Clock => "Production Clock",
                Kind::AudioFile { .. } => "Audio",
                Kind::Camera(_) => "Test Camera",
                Kind::Video { .. } => "Test Video",
                Kind::Image(_) => "Test Image",
            };
            ui.label(kind);
            ui.end_row();
            if matches!(&inp.kind, Kind::VideoFile { .. } | Kind::VideoList { .. }) {
                ui.label(tr(ui, "Decoder"));
                ui.label(if inp.decoder.is_empty() {
                    "—"
                } else {
                    &inp.decoder
                });
                ui.end_row();
            }
            let file = match &inp.kind {
                Kind::Replay { path, .. } => Some(path.clone()),
                Kind::Photos { folder } | Kind::ImageSequence { folder } => Some(folder.clone()),
                _ => None,
            };
            if let Some(f) = file {
                ui.label(tr(ui, "File"));
                ui.add(
                    egui::Label::new(RichText::new(&f).size(11.0).color(TEXT_DIM)).truncate(),
                )
                .on_hover_text(&f);
                ui.end_row();
            }
            if matches!(inp.kind, Kind::Replay { .. }) {
                ui.label(tr(ui, "Replay"));
                if ui
                    .button(tr(ui, "Replay Setup…"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    *open_replay_setup = true;
                }
                ui.end_row();
            }
            // Reselect source for Desktop / Window capture without deleting the input.
            if matches!(inp.kind, Kind::Desktop) {
                ui.label(tr(ui, "Source"));
                let win_cache_id = egui::Id::new(("reselect-windows", inp.id));
                let windows: Vec<crate::media_common::WindowInfo> = ui.ctx().data_mut(|d| {
                    d.get_temp_mut_or_insert_with(win_cache_id, media::list_windows)
                        .clone()
                });
                let monitors = media::monitors();
                let mut targets: Vec<(String, String)> = Vec::new();
                for (idx, m) in monitors.iter().enumerate() {
                    let t_id = crate::media_common::desktop_monitor_target(idx);
                    let w = (m[2] - m[0]).abs();
                    let h = (m[3] - m[1]).abs();
                    let label = if idx == 0 {
                        format!("Monitor 1 (Primary) · {w}×{h}")
                    } else {
                        format!("Monitor {} · {w}×{h}", idx + 1)
                    };
                    targets.push((t_id, label));
                }
                for win in &windows {
                    let t_id = crate::media_common::desktop_window_target(win);
                    targets.push((t_id, format!("Window · {}", win.title)));
                }
                let cur_found = inp.desktop_target.is_empty()
                    || targets.iter().any(|(id, _)| id == &inp.desktop_target);
                let cur_label = if inp.desktop_target.is_empty() {
                    "Monitor 1 (Primary)".to_owned()
                } else {
                    targets
                        .iter()
                        .find(|(id, _)| id == &inp.desktop_target)
                        .map(|(_, lbl)| lbl.clone())
                        .unwrap_or_else(|| crate::media_common::desktop_target_label(&inp.desktop_target))
                };
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("reselect-desktop", inp.id))
                            .width(240.0)
                            .selected_text(cur_label)
                            .show_ui(ui, |ui| {
                                for (t_id, lbl) in &targets {
                                    if ui
                                        .selectable_label(inp.desktop_target == *t_id, lbl)
                                        .clicked()
                                    {
                                        inp.desktop_target = t_id.clone();
                                        inp.restart_req = true;
                                    }
                                }
                            });
                        if ui
                            .button(tr(ui, "Refresh"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let fresh = media::list_windows();
                            ui.ctx().data_mut(|d| d.insert_temp(win_cache_id, fresh));
                        }
                    });
                    if !cur_found {
                        ui.label(
                            RichText::new("⚠ Source closed or unavailable — select another monitor/window above.")
                                .size(11.0)
                                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                        );
                    }
                });
                ui.end_row();
            }
            // Reselect device/source for Camera, NDI, OMT, SRT, or Audio capture without deleting the input.
            if let Kind::Device { link, blackmagic } = &mut inp.kind {
                let is_net = link.starts_with("ndi:")
                    || link.starts_with("omt:")
                    || link.starts_with("srt:")
                    || link.starts_with("audio:");
                if is_net {
                    ui.label(tr(ui, "Source"));
                    let draft_id = egui::Id::new(("reselect-net-link", inp.id));
                    let mut draft: String = ui
                        .ctx()
                        .data(|d| d.get_temp(draft_id))
                        .unwrap_or_else(|| link.clone());
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut draft).desired_width(220.0));
                        if ui
                            .button(tr(ui, "Apply"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let trimmed = draft.trim();
                            if !trimmed.is_empty() {
                                *link = trimmed.to_owned();
                                inp.restart_req = true;
                            }
                        }
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
                    ui.end_row();
                } else {
                    ui.label(tr(ui, "Device"));
                    let dev_cache_id = egui::Id::new(("reselect-cameras", inp.id));
                    let mut devs: Vec<crate::media_common::DeviceInfo> =
                        ui.ctx().data_mut(|d| {
                            d.get_temp_mut_or_insert_with(dev_cache_id, media::list_devices)
                                .clone()
                        });
                    let cur_found = devs.iter().any(|d| d.link == *link);
                    let cur_name = devs
                        .iter()
                        .find(|d| d.link == *link)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| format!("Disconnected ({})", inp.title));
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("reselect-camera", inp.id))
                                .width(240.0)
                                .selected_text(cur_name)
                                .show_ui(ui, |ui| {
                                    for dev in &devs {
                                        if ui
                                            .selectable_label(*link == dev.link, &dev.name)
                                            .clicked()
                                        {
                                            *link = dev.link.clone();
                                            *blackmagic = dev.blackmagic;
                                            inp.restart_req = true;
                                        }
                                    }
                                });
                            if ui
                                .button(tr(ui, "Refresh"))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                devs = media::list_devices();
                                ui.ctx()
                                    .data_mut(|d| d.insert_temp(dev_cache_id, devs));
                            }
                        });
                        if !cur_found {
                            ui.label(
                                RichText::new("⚠ Device not connected — choose another camera or capture card above.")
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                            );
                        }
                    });
                    ui.end_row();
                }
            }
            if let Some(call) = &mut inp.call {
                ui.label("Video call");
                let input = inp.id;
                ui.vertical(|ui| {
                    if video_call_fields(ui, call, false, Some(input)) && call.validate().is_ok() {
                        if let Kind::Web { url, .. } = &mut inp.kind {
                            *url = call.view_link();
                        }
                        inp.restart_req = true;
                    }
                });
                ui.end_row();
            }
            if let Kind::Web { url, transparent } = &mut inp.kind {
                ui.label("URL");
                let id = egui::Id::new(("web-url", inp.id));
                let mut draft = ui
                    .data(|data| data.get_temp::<String>(id))
                    .unwrap_or_else(|| url.clone());
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut draft);
                    if ui
                        .add_enabled(
                            web_input::valid_url(draft.trim()),
                            egui::Button::new("Open"),
                        )
                        .clicked()
                    {
                        *url = draft.trim().into();
                        inp.restart_req = true;
                    }
                });
                ui.data_mut(|data| data.insert_temp(id, draft));
                ui.end_row();
                ui.label("Background");
                setting_toggle(ui, transparent, "Transparent");
                ui.end_row();
                if !inp.status.is_empty() {
                    ui.label("Status");
                    ui.label(&inp.status);
                    ui.end_row();
                }
            }
            // Missing file check & in-place relink for file-backed inputs.
            let file_path_opt = match &inp.kind {
                Kind::VideoFile { path }
                | Kind::AudioFile { path }
                | Kind::ImageFile { path }
                | Kind::Presentation { path } => Some(path.clone()),
                Kind::GtTitle { path, .. } if !path.starts_with("builtin:") => Some(path.clone()),
                _ => None,
            };
            if let Some(cur_path) = file_path_opt {
                let exists = std::path::Path::new(&cur_path).exists();
                let draft_id = egui::Id::new(("relink-path", inp.id));
                let mut draft = ui
                    .data(|d| d.get_temp::<String>(draft_id))
                    .unwrap_or_else(|| cur_path.clone());
                ui.label(tr(ui, "File"));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let avail = ui.available_width();
                        let text_w = (avail - 140.0).clamp(160.0, 340.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut draft)
                                .desired_width(text_w)
                                .hint_text("Path to media file"),
                        )
                        .on_hover_text(&cur_path);
                        if ui
                            .button(tr(ui, "Browse…"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            *browse_relink = true;
                        }
                        let trimmed = draft.trim();
                        let new_exists =
                            !trimmed.is_empty() && std::path::Path::new(trimmed).exists();
                        if ui
                            .add_enabled(new_exists && trimmed != cur_path, egui::Button::new("Relink"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let new_path = trimmed.to_owned();
                            match &mut inp.kind {
                                Kind::VideoFile { path }
                                | Kind::AudioFile { path }
                                | Kind::ImageFile { path }
                                | Kind::Presentation { path } => {
                                    *path = new_path;
                                    inp.restart_req = true;
                                    inp.status.clear();
                                    inp.pos = 0.0;
                                }
                                Kind::GtTitle {
                                    path,
                                    document,
                                    texts,
                                } => {
                                    if let Ok(doc) =
                                        crate::gt::Document::load(std::path::Path::new(&new_path))
                                    {
                                        *texts = doc.fields.clone();
                                        *document = Some(std::sync::Arc::new(doc));
                                        *path = new_path;
                                        inp.status.clear();
                                    }
                                }
                                _ => {}
                            }
                        }
                    });
                    if !exists {
                        ui.label(
                            RichText::new(tr(
                                ui,
                                "File not found — enter a valid path and click Relink.",
                            ))
                            .size(10.5)
                            .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                        );
                    }
                });
                ui.data_mut(|d| d.insert_temp(draft_id, draft));
                ui.end_row();
            }

            // Combined A/V Sync offset row (video delay frames + audio delay ms).
            ui.label(tr(ui, "A/V Sync"));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Video").size(11.0).color(TEXT_DIM));
                let vd_changed = ui
                    .add(
                        egui::DragValue::new(&mut inp.delay_frames)
                            .range(0..=300)
                            .suffix(" f"),
                    )
                    .on_hover_text("Video delay in frames (click Apply to restart input)")
                    .changed();
                if vd_changed {
                    inp.restart_req = true;
                }
                if inp.kind.has_audio() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Audio").size(11.0).color(TEXT_DIM));
                    ui.add(
                        egui::DragValue::new(&mut inp.audio_effects.delay_ms)
                            .range(0.0..=1000.0)
                            .speed(1.0)
                            .suffix(" ms"),
                    )
                    .on_hover_text("Audio delay in milliseconds");
                }
                if (inp.delay_frames > 0
                    || (inp.kind.has_audio() && inp.audio_effects.delay_ms > 0.0))
                    && ui
                        .small_button(tr(ui, "Reset"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                {
                    if inp.delay_frames > 0 {
                        inp.delay_frames = 0;
                        inp.restart_req = true;
                    }
                    inp.audio_effects.delay_ms = 0.0;
                }
            });
            ui.end_row();

            if matches!(inp.kind, Kind::Presentation { .. }) {
                ui.label("Slides");
                slide_buttons(ui, inp);
                ui.end_row();
                ui.label("Next slide");
                next_slide_preview(ui, inp);
                ui.end_row();
            }
            if let Kind::Mix { tally } = &mut inp.kind {
                setting_toggle(ui, tally, "Tally Passthrough");
            }
            if let Kind::VirtualSet {
                camera,
                previous,
                changed_at,
            } = &mut inp.kind
            {
                ui.label("Camera");
                ui.horizontal(|ui| {
                    for (index, label) in ["Wide", "Left", "Right"].into_iter().enumerate() {
                        if ui
                            .selectable_label(usize::from(*camera) == index, label)
                            .clicked()
                            && usize::from(*camera) != index
                        {
                            *previous = *camera;
                            *camera = index as u8;
                            *changed_at = ui.input(|state| state.time);
                        }
                    }
                });
                ui.end_row();
                ui.label("Layers");
                if ui
                    .button("Assign backdrop, presenters and foreground…")
                    .clicked()
                {
                    *page = 7;
                }
                ui.end_row();
            }
            let decklink = match &inp.kind {
                Kind::Device { link, .. } => decklink::device_index(link),
                _ => None,
            };
            if let Some(device) = decklink {
                ui.label(tr(ui, "Connector"));
                decklink_connector(ui, "decklink-capture-port", &mut inp.decklink_port);
                ui.end_row();
                ui.label(tr(ui, "Video format"));
                decklink_mode_picker(
                    ui,
                    "input-decklink-mode",
                    device,
                    false,
                    &mut inp.decklink_mode,
                );
                ui.end_row();
                ui.label("Embedded audio channels");
                egui::ComboBox::from_id_salt("decklink-capture-audio-channels")
                    .selected_text(inp.decklink_audio_channels.to_string())
                    .show_ui(ui, |ui| {
                        for channels in [2, 8, 16] {
                            ui.selectable_value(
                                &mut inp.decklink_audio_channels,
                                channels,
                                channels.to_string(),
                            );
                        }
                    });
                ui.end_row();
                ui.label("Detected mode");
                ui.label(
                    inp.cam_current
                        .as_ref()
                        .map(|mode| mode.label())
                        .unwrap_or_else(|| inp.status.clone()),
                );
                ui.end_row();
            } else if let Kind::Device { link, .. } = &inp.kind {
                if let Some(name) = link
                    .strip_prefix("ndi:")
                    .or_else(|| link.strip_prefix("omt:"))
                {
                    ui.label(tr(ui, "Source"));
                    ui.label(name);
                    ui.end_row();
                    ui.label("Signal");
                    ui.label(&inp.status);
                    ui.end_row();
                } else if link.starts_with("srt:") {
                    ui.label("Signal");
                    ui.label(&inp.status);
                    ui.end_row();
                } else {
                    camera_mode_rows(ui, inp);
                }
            }
            if let Kind::Title { text, sub } = &mut inp.kind {
                ui.label("Text");
                ui.text_edit_singleline(text);
                ui.end_row();
                ui.label("Line 2");
                ui.text_edit_singleline(sub);
                ui.end_row();
            }
            if let Kind::Colour(c) = &mut inp.kind {
                ui.label(tr(ui, "Colour"));
                ui.color_edit_button_srgba(c);
                ui.end_row();
            }
            // frmInput tVideoDelay: source, buffer seconds and resolution, with the buffer state.
            if let Kind::VideoDelay {
                source,
                seconds,
                resolution,
            } = &mut inp.kind
            {
                ui.label(tr(ui, "Source"));
                let current = source
                    .and_then(|id| others.iter().find(|(_, i, _)| *i == id))
                    .map(|(n, _, title)| format!("{n} {title}"))
                    .unwrap_or_else(|| "Choose an input".into());
                egui::ComboBox::from_id_salt(("delay-src", inp.id))
                    .width(220.0)
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (number, id, title) in others {
                            ui.selectable_value(source, Some(*id), format!("{number} {title}"));
                        }
                    });
                ui.end_row();
                ui.label(tr(ui, "Seconds"));
                ui.add(
                    egui::DragValue::new(seconds)
                        .range(1.0..=120.0)
                        .suffix(" s")
                        .speed(0.1),
                );
                ui.end_row();
                ui.label(tr(ui, "Resolution"));
                let [w, h] = *resolution;
                egui::ComboBox::from_id_salt(("delay-res", inp.id))
                    .width(140.0)
                    .selected_text(format!("{w}x{h}"))
                    .show_ui(ui, |ui| {
                        for [w, h] in DELAY_RESOLUTIONS {
                            ui.selectable_value(resolution, [w, h], format!("{w}x{h}"));
                        }
                    });
                ui.end_row();
                ui.label("Buffer");
                ui.label(
                    RichText::new(format!(
                        "about {:.0} MB",
                        f64::from(w * h * 4) * f64::from(*seconds) / 1_048_576.0
                    ))
                    .color(TEXT_DIM),
                );
                ui.end_row();
                ui.label("Status");
                ui.label(if inp.status.is_empty() {
                    "Loading VideoDelay"
                } else {
                    &inp.status
                });
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    if let Some(id) = &mut inp.sony_camera {
        crate::sony_remote::show(ui, inp.id, id);
    }
    if inp.sony_camera.is_none()
        && matches!(&inp.kind, Kind::Device { link, .. } if !link.starts_with("audio:"))
    {
        crate::hyperdeck::show(
            ui,
            inp.id,
            &mut inp.hyperdeck_address,
            &mut inp.hyperdeck_playlist,
        );
    }
    if matches!(&inp.kind, Kind::GtTitle { .. }) {
        let now = ui.input(|i| i.time);
        let mut edits: Vec<(String, String)> = Vec::new();
        let mut begin_page = None;
        if let Kind::GtTitle {
            path: title_path,
            document: Some(document),
            texts,
        } = &inp.kind
        {
            let mut fields = |ui: &mut egui::Ui| {
                egui::Grid::new(("gt-fields", inp.id))
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        let field_w = (ui.available_width() - 120.0).max(180.0);
                        for (field, default) in &document.fields {
                            ui.label(RichText::new(field).size(11.5).color(TEXT_DIM));
                            let mut value = texts.get(field).unwrap_or(default).clone();
                            if ui
                                .add_sized(
                                    [field_w, 24.0],
                                    egui::TextEdit::multiline(&mut value).desired_rows(1),
                                )
                                .changed()
                            {
                                edits.push((field.clone(), value));
                            }
                            ui.end_row();
                        }
                    });
            };
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(Color32::from_rgb(0x14, 0x18, 0x20))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // A timing tower fills its fields from data, so its editor starts folded away.
                    if inp.timing.as_ref().is_some_and(|source| source.enabled) {
                        ui.collapsing(tr(ui, "Title Editor"), fields);
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(ui, "Title Editor"))
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if crate::ui_kit::secondary_btn(ui, tr(ui, "Edit Design…"))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        crate::gt::editor::open_from_source(
                                            ui.ctx(),
                                            title_path,
                                            Some(inp.id),
                                        );
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tr(
                                ui,
                                "Nama field di sebelah kiri dipakai untuk Live Data (Timer / Scoreboard / JSON / CSV).",
                            ))
                            .size(10.5)
                            .color(TEXT_DIM),
                        );
                        ui.separator();
                        ui.add_space(6.0);
                        fields(ui);
                    }
                });
            let pages = document.pages();
            if !pages.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Play page");
                    for page in pages {
                        if ui.button(format!("Page {page}")).clicked() {
                            begin_page = Some(page);
                        }
                    }
                });
            }
            if !document.unsupported.is_empty() {
                ui.collapsing(tr(ui, "This template uses unsupported GT features"), |ui| {
                    for feature in &document.unsupported {
                        ui.label(feature);
                    }
                });
            }
        }
        for (field, value) in edits {
            let _ = inp.set_gt_field(&field, value, now);
        }
        if let Some(page) = begin_page {
            let _ = inp.begin_gt_page(page, now);
        }
        crate::timing::settings(ui, inp, now);
        if !inp.status.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &inp.status);
        }
        if ui.button("Reload GT Title").clicked() {
            if let Err(error) = inp.reload_gt() {
                inp.status = error;
            }
        }
    }
    // Source information (txtSourceAspectRatio / txtSourceFrameRate / txtSourceResolution /
    // txtSourceDeinterlacing in frmInputSettings pGeneral).
    let unavailable = || "Not available".to_string();
    let (source_aspect, source_rate, source_res) = match (&inp.cam_current, inp.tex) {
        // A web page is drawn by the embedded browser at 1280 x 720 whatever the project size, and
        // sent at up to 30 pictures a second (2 when the input is not on air).
        _ if matches!(inp.kind, Kind::Web { .. }) => (
            "1.778:1".to_string(),
            "Up to 30 fps".to_string(),
            "1280 x 720".to_string(),
        ),
        (Some(mode), _) if mode.w > 0 && mode.h > 0 => (
            format!("{:.3}:1", mode.w as f32 / mode.h as f32),
            format!("{:.2} fps", mode.fps()),
            format!("{} x {}", mode.w, mode.h),
        ),
        (_, Some((_, [w, h]))) if w > 0 && h > 0 => (
            format!("{:.3}:1", w as f32 / h as f32),
            unavailable(),
            format!("{w} x {h}"),
        ),
        // Pictures the app draws itself (colour, bars, titles, test inputs) are produced at the
        // project size.
        _ => {
            let ([w, h], fps) = project;
            (
                format!("{:.3}:1", w as f32 / h.max(1) as f32),
                format!("{fps:.2} fps"),
                format!("{w} x {h}"),
            )
        }
    };
    ui.add_space(4.0);
    egui::Grid::new(("in-source-info", inp.id))
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Source Aspect Ratio").size(11.0));
            ui.label(RichText::new(source_aspect).size(11.0).color(TEXT_DIM));
            ui.end_row();
            ui.label(RichText::new(tr(ui, "Frame Rate")).size(11.0));
            ui.label(RichText::new(source_rate).size(11.0).color(TEXT_DIM));
            ui.end_row();
            ui.label(RichText::new(tr(ui, "Resolution")).size(11.0));
            ui.label(RichText::new(source_res).size(11.0).color(TEXT_DIM));
            ui.end_row();
        });
    ui.horizontal(|ui| {
        // cmdAudioSettings: opens the Audio section of this window.
        if ui
            .add_enabled(
                inp.kind.has_audio(),
                egui::Button::new(tr(ui, "Audio Settings")),
            )
            .clicked()
        {
            *page = 4;
        }
        if ui
            .add_enabled(false, egui::Button::new("Properties"))
            .on_disabled_hover_text("Source properties are provided by the capture device driver.")
            .clicked()
        {}
    });
    if !inp.status.is_empty() {
        ui.label(RichText::new(&inp.status).size(11.0).color(TEXT_DIM));
    }
    ui.separator();
    // chkMirror / chkSharpen / chkDeinterlace, the transition options and chkFlatten.
    setting_toggle(ui, &mut inp.mirror, "Mirror");
    setting_toggle(ui, &mut inp.sharpen, "Sharpen").on_hover_text("Sharpen capture inputs");
    setting_toggle(ui, &mut inp.deinterlace, "Deinterlace Blend")
        .on_hover_text("Blend fields of interlaced sources");
    if inp.kind.playable() {
        setting_toggle(ui, &mut inp.loop_on, "Loop");
    }
    setting_toggle(
        ui,
        &mut inp.play_active,
        "Automatically Play with Transition",
    );
    setting_toggle(
        ui,
        &mut inp.pause_preview,
        "Automatically Pause after Transition",
    );
    setting_toggle(
        ui,
        &mut inp.restart_active,
        "Automatically Restart with Transition",
    );
    setting_toggle(ui, &mut inp.auto_mix_audio, "Automatically mix audio");
    setting_toggle(ui, &mut inp.flatten, "Flatten Layers")
        .on_hover_text("Render the layers into one picture");
    ui.horizontal(|ui| {
        ui.label("Aspect Ratio");
        egui::ComboBox::from_id_salt(("in-aspect", inp.id))
            .width(140.0)
            .selected_text(aspect_name(inp.aspect))
            .show_ui(ui, |ui| {
                for (value, name) in ASPECTS {
                    ui.selectable_value(&mut inp.aspect, value, name);
                }
            });
        ui.label("Category");
        let cur = inp
            .category
            .and_then(|c| categories.get(c as usize))
            .map(|c| c.name.as_str())
            .unwrap_or("None");
        egui::ComboBox::from_id_salt("in-cat")
            .selected_text(cur)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut inp.category, None, tr(ui, "None"));
                for (k, cat) in categories.iter().enumerate() {
                    if !cat.is_all {
                        ui.selectable_value(&mut inp.category, Some(k as u8), &cat.name);
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Mouse Click Action");
        let names = ["Open Input Settings", "Preview", "Cut to Program"];
        egui::ComboBox::from_id_salt(("click-action", inp.id))
            .width(160.0)
            .selected_text(names[usize::from(inp.click_action).min(names.len() - 1)])
            .show_ui(ui, |ui| {
                for (value, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut inp.click_action, value as u8, *name);
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label(tr(ui, "GO action"));
        ui.add(
            egui::TextEdit::singleline(&mut inp.go_action)
                .char_limit(256)
                .hint_text("Quick Play")
                .desired_width(210.0),
        )
        .on_hover_text("Use a shortcut command, such as Preview @input or FadeDirect @input 500.");
    });
}

/// Teleprompter: the script, the reading speed and the look of the scrolling text.
pub(crate) fn input_teleprompter(
    ui: &mut egui::Ui,
    inp: &mut Input,
    inputs: &[Input],
    browse_script: &mut bool,
) {
    let Kind::Teleprompter(cfg) = &mut inp.kind else {
        ui.label(
            RichText::new("This section belongs to Teleprompter inputs. Add one from Add Input.")
                .color(TEXT_DIM),
        );
        return;
    };
    ui.horizontal(|ui| {
        if ui
            .button("Import text file…")
            .on_hover_text("Replace the script with a .txt file (UTF-8, UTF-16 or Windows text)")
            .clicked()
        {
            *browse_script = true;
        }
        ui.label(
            RichText::new(format!("{} characters", cfg.text.chars().count()))
                .size(11.0)
                .color(TEXT_DIM),
        );
    });
    ui.add(
        egui::TextEdit::multiline(&mut cfg.text)
            .desired_rows(10)
            .desired_width(f32::INFINITY)
            .hint_text("Paste the script here"),
    );
    let lines = cfg.lines();
    ui.horizontal(|ui| {
        if ui
            .button(if inp.playing { "Pause" } else { "Play" })
            .clicked()
        {
            inp.playing = !inp.playing;
        }
        if ui
            .button("Restart")
            .on_hover_text("Back to the first line")
            .clicked()
        {
            inp.pos = 0.0;
        }
        if ui.button("Back 5 lines").clicked() {
            inp.pos = (inp.pos - 5.0).max(0.0);
        }
        if ui.button("Forward 5 lines").clicked() {
            inp.pos = if lines > 0.0 {
                (inp.pos + 5.0).min(lines)
            } else {
                inp.pos + 5.0
            };
        }
        ui.label(
            RichText::new(if lines > 0.0 {
                format!("Line {:.0} of {:.0}", inp.pos.floor() + 1.0, lines)
            } else {
                "Line 1".into()
            })
            .color(TEXT_DIM),
        );
    });
    egui::Grid::new(("teleprompter", inp.id))
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Speed");
            ui.add(egui::Slider::new(&mut cfg.lines_per_min, 0.0..=240.0).suffix(" lines/min"));
            ui.end_row();
            ui.label(tr(ui, "Audio to follow"));
            let previous = cfg.audio_source;
            let label = previous.map_or_else(
                || tr(ui, "None").to_string(),
                |id| {
                    inputs
                        .iter()
                        .find(|input| input.id == id && input.kind.has_audio())
                        .map_or_else(
                            || tr(ui, "Source unavailable").to_string(),
                            |input| input.title.clone(),
                        )
                },
            );
            egui::ComboBox::from_id_salt("prompter-audio")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut cfg.audio_source, None, tr(ui, "None"));
                    for (number, input) in inputs
                        .iter()
                        .enumerate()
                        .filter(|(_, input)| input.kind.has_audio())
                    {
                        ui.selectable_value(
                            &mut cfg.audio_source,
                            Some(input.id),
                            format!("{} · {}", number + 1, input.title),
                        );
                    }
                });
            if cfg.audio_source != previous {
                cfg.last_voice = None;
            }
            ui.end_row();
            if let Some(source) = cfg.audio_source {
                ui.label(tr(ui, "Speech threshold"));
                ui.add(
                    egui::Slider::new(&mut cfg.speech_threshold_db, -60.0..=-6.0)
                        .integer()
                        .suffix(" dBFS"),
                );
                ui.end_row();
                ui.label(tr(ui, "Pause after silence"));
                ui.add(egui::Slider::new(&mut cfg.silence_hold_ms, 0..=3000).suffix(" ms"));
                ui.end_row();
                ui.label(tr(ui, "Audio level"));
                let input = inputs
                    .iter()
                    .find(|input| input.id == source && input.kind.has_audio());
                let status = if input.is_none() {
                    "Source unavailable"
                } else if !inp.playing {
                    "Paused"
                } else if cfg.speech_active(ui.input(|input| input.time)) {
                    "Scrolling"
                } else {
                    "Waiting for speech"
                };
                ui.horizontal(|ui| {
                    if let Some(input) = input {
                        let peak = input.pre_fader_level[0].max(input.pre_fader_level[1]);
                        if peak > 0.0 {
                            ui.monospace(format!("{:.0} dBFS", 20.0 * peak.log10()));
                        }
                    }
                    ui.label(tr(ui, status));
                });
                ui.end_row();
            }
            ui.label("Text size");
            let mut percent = cfg.size * 100.0;
            if ui
                .add(egui::Slider::new(&mut percent, 2.0..=25.0).suffix(" % of height"))
                .changed()
            {
                cfg.size = percent / 100.0;
            }
            ui.end_row();
            ui.label("Line spacing");
            ui.add(egui::Slider::new(&mut cfg.line_spacing, 1.0..=2.5));
            ui.end_row();
            ui.label("Side margin");
            let mut margin = cfg.margin * 100.0;
            if ui
                .add(egui::Slider::new(&mut margin, 0.0..=35.0).suffix(" %"))
                .changed()
            {
                cfg.margin = margin / 100.0;
            }
            ui.end_row();
            ui.label("Alignment");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut cfg.centre, false, "Left");
                ui.selectable_value(&mut cfg.centre, true, "Centre");
            });
            ui.end_row();
            ui.label("Text colour");
            ui.color_edit_button_srgb(&mut cfg.text_colour);
            ui.end_row();
            ui.label("Background");
            ui.color_edit_button_srgb(&mut cfg.background);
            ui.end_row();
            ui.label("Reading line");
            ui.horizontal(|ui| {
                ui.checkbox(&mut cfg.guide, "Highlight");
                let mut at = cfg.guide_pos * 100.0;
                if ui
                    .add(egui::Slider::new(&mut at, 10.0..=80.0).suffix(" % from top"))
                    .changed()
                {
                    cfg.guide_pos = at / 100.0;
                }
            });
            ui.end_row();
        });
    ui.checkbox(&mut cfg.mirror_x, "Mirror (left to right)");
    ui.checkbox(&mut cfg.flip_y, "Flip (top to bottom)");
    ui.checkbox(&mut inp.loop_on, "Loop at the end");
    ui.label(RichText::new("Show it to the presenter by choosing this input as the source of an external output window. Mirror and Flip suit a prompter glass.")
        .size(11.0).color(TEXT_DIM));
}

/// Telestrator (frmInput tTelestrator): the original only points at its web page; here the page
/// also draws directly over the Output picture.
pub(crate) fn input_telestrator(
    ui: &mut egui::Ui,
    inp: &mut Input,
    all: &[Input],
    t: f64,
    output: Option<u32>,
    web: bool,
) {
    let Kind::Telestrator { strokes } = &mut inp.kind else {
        ui.label(
            RichText::new(
                "The Telestrator section draws on a Telestrator input. Add one from Add Input.",
            )
            .color(TEXT_DIM),
        );
        return;
    };
    if web {
        ui.label(
            RichText::new(format!(
                "Web Controller: http://{}/telestrator/",
                automation::WEB_ADDRESS
            ))
            .color(Color32::from_rgb(0x40, 0xb0, 0x50)),
        );
    } else {
        ui.label(
            RichText::new("Please enable Telestrator under Settings - Web Controller first")
                .color(Color32::from_rgb(0xb0, 0x30, 0x30)),
        );
    }
    let pen = egui::Id::new(("tel-pen", inp.id));
    let mut colour = ui.data(|data| data.get_temp::<[u8; 3]>(pen).unwrap_or([255, 60, 60]));
    let mut width = ui.data(|data| data.get_temp::<f32>(pen.with("width")).unwrap_or(0.006));
    ui.horizontal(|ui| {
        ui.label(tr(ui, "Colour"));
        for c in [
            [255u8, 60, 60],
            [60, 220, 60],
            [60, 120, 255],
            [255, 220, 60],
            [255, 255, 255],
            [230, 60, 220],
        ] {
            let colour32 = Color32::from_rgb(c[0], c[1], c[2]);
            let stroke = if colour == c {
                Stroke::new(2.0_f32, Color32::WHITE)
            } else {
                Stroke::NONE
            };
            if ui
                .add(egui::Button::new("      ").fill(colour32).stroke(stroke))
                .clicked()
            {
                colour = c;
            }
        }
        ui.label("Width");
        ui.add(egui::Slider::new(&mut width, 0.001..=0.02).show_value(false));
        if ui.button("Undo").clicked() {
            strokes.pop();
        }
        if ui.button("Clear").clicked() {
            strokes.clear();
        }
    });
    ui.data_mut(|data| {
        data.insert_temp(pen, colour);
        data.insert_temp(pen.with("width"), width);
    });
    // Draw over the Output picture (the input being drawn on, before overlays).
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().clamp(1.0, 480.0), 270.0),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    if let Some(out) = output.and_then(|id| all.iter().find(|input| input.id == id)) {
        draw_source(&painter, rect, out, 1.0, t, all);
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No Output",
            egui::FontId::proportional(16.0),
            Color32::GRAY,
        );
    }
    draw_strokes(&painter, rect, strokes, 1.0);
    let normalise = |pos: egui::Pos2| {
        [
            (pos.x - rect.left()) / rect.width().max(1.0),
            (pos.y - rect.top()) / rect.height().max(1.0),
        ]
    };
    if let Some(pos) = response
        .interact_pointer_pos()
        .filter(|pos| rect.contains(*pos))
    {
        if response.drag_started() || response.clicked() {
            strokes.push(Telestroke {
                points: vec![normalise(pos)],
                colour,
                width,
            });
        } else if response.dragged() {
            if let Some(stroke) = strokes.last_mut() {
                let point = normalise(pos);
                if stroke.points.last().is_none_or(|last| {
                    (last[0] - point[0]).abs() + (last[1] - point[1]).abs() > 0.0005
                }) {
                    stroke.points.push(point);
                }
            }
        }
    }
    ui.label(RichText::new("Drag on the picture to draw. The Telestrator is a transparent layer: add it as an Overlay over Program.")
        .size(11.0).color(TEXT_DIM));
}

pub(crate) fn input_colour_key(ui: &mut egui::Ui, inp: &mut Input) {
    if inp.kind.supports_picture_fx() {
        ui.strong(tr(ui, "Luma Key"));
        setting_toggle(ui, &mut inp.colour_fx.luma.enabled, "Enable Luma Key");
        ui.add_enabled_ui(inp.colour_fx.luma.enabled, |ui| {
            ui.add(
                egui::Slider::new(&mut inp.colour_fx.luma.threshold, 0..=255)
                    .text(tr(ui, "Threshold")),
            );
            ui.add(
                egui::Slider::new(&mut inp.colour_fx.luma.softness, 0..=255)
                    .text(tr(ui, "Softness")),
            );
            setting_toggle(ui, &mut inp.colour_fx.luma.invert, "Remove bright pixels");
        });
        ui.separator();
    }
    if !inp.kind.keyable() {
        ui.label(
            RichText::new(
                "Colour keying works on cameras, video files, lists and desktop capture.",
            )
            .color(TEXT_DIM),
        );
        return;
    }
    setting_toggle(ui, &mut inp.key.on, "Chroma Key (remove this colour)");
    ui.horizontal(|ui| {
        ui.label("Key colour");
        ui.color_edit_button_srgb(&mut inp.key.colour);
        if ui.small_button("Green").clicked() {
            inp.key.colour = [0, 177, 64];
        }
        if ui.small_button("Blue").clicked() {
            inp.key.colour = [0, 71, 187];
        }
    });
    ui.horizontal(|ui| {
        ui.label("Tolerance");
        ui.add(egui::Slider::new(&mut inp.key.tolerance, 5..=150));
        if ui
            .small_button(tr(ui, "Reset"))
            .on_hover_text("Restore the default colour key settings")
            .clicked()
        {
            inp.key = Key::default();
        }
    });
    // Auto Chroma Key presets (frmInputSettings::zp / zq): key on, slider at 0.7 / 0.8 of its range.
    ui.horizontal(|ui| {
        ui.label("Auto Chroma Key Presets");
        for (n, f) in [(1, 0.7f32), (2, 0.8f32)] {
            if ui.small_button(format!("{n}")).clicked() {
                inp.key.on = true;
                inp.key.tolerance = (150.0 * f).round() as u8;
            }
        }
    });
    ui.label(
        RichText::new(
            "Tip: assign the keyed input to an Overlay (1–8) or a Layer over a background.",
        )
        .size(11.0)
        .color(TEXT_DIM),
    );
}

/// A 256-step grey ramp passed through the input's Colour Adjust/Correction settings: the
/// original's colour bars preview (pColor / pColorCorrection).
pub(crate) fn colour_ramp(ui: &mut egui::Ui, adj: ColourAdjust) {
    let mut px = vec![0u8; 256 * 4];
    for (i, chunk) in px.chunks_exact_mut(4).enumerate() {
        chunk.copy_from_slice(&[i as u8, i as u8, i as u8, 255]);
    }
    adj.apply(&mut px);
    let width = ui.available_width().min(430.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
    let p = ui.painter_at(rect);
    let slices = 128;
    for k in 0..slices {
        let x0 = rect.left() + rect.width() * k as f32 / slices as f32;
        let x1 = rect.left() + rect.width() * (k + 1) as f32 / slices as f32;
        let i = (k * 2).min(255) * 4;
        let c = Color32::from_rgb(px[i], px[i + 1], px[i + 2]);
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom())),
            0.0,
            c,
        );
    }
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0_f32, Color32::from_gray(60)),
        egui::StrokeKind::Inside,
    );
}

/// frmInputSettings Colour Adjust: Brightness, Contrast and Saturation.
pub(crate) fn input_colour_adjust(ui: &mut egui::Ui, inp: &mut Input) {
    let adj = &mut inp.colour_adjust;
    ui.add(egui::Slider::new(&mut adj.brightness, -1.0..=1.0).text("Brightness"));
    ui.add(egui::Slider::new(&mut adj.contrast, -1.0..=1.0).text("Contrast"));
    ui.add(egui::Slider::new(&mut adj.saturation, -1.0..=1.0).text("Saturation"));
    ui.add(egui::Slider::new(&mut adj.alpha, -1.0..=1.0).text("Alpha"));
    ui.horizontal(|ui| {
        if ui.button(tr(ui, "Reset")).clicked() {
            *adj = ColourAdjust::default();
        }
        ui.label(
            RichText::new("Applies to capture, video, image and list inputs.")
                .size(11.0)
                .color(TEXT_DIM),
        );
    });
    ui.add_space(6.0);
    colour_ramp(ui, *adj);
}

/// frmInputSettings Colour Correction: per-channel gains, black/white stretch and the
/// 0-255 / 16-235 level presets.
pub(crate) fn lut_settings(ui: &mut egui::Ui, inp: &mut Input, browse: &mut bool) {
    ui.strong("3D LUT");
    let path_id = egui::Id::new(("lut-path", inp.id));
    let error_id = path_id.with("error");
    let mut path = ui
        .data(|data| data.get_temp::<String>(path_id))
        .unwrap_or_else(|| inp.colour_fx.lut_path.clone());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut path)
                .hint_text(tr(ui, "Path to .cube or PNG LUT"))
                .desired_width(235.0),
        );
        if ui.button("Browse…").clicked() {
            *browse = true;
        }
        if ui
            .add_enabled(!path.trim().is_empty(), egui::Button::new("Load"))
            .clicked()
        {
            let result = inp
                .colour_fx
                .load(std::path::Path::new(path.trim().trim_matches('"')));
            ui.data_mut(|data| data.insert_temp(error_id, result.err().unwrap_or_default()));
        }
        if ui
            .add_enabled(
                !inp.colour_fx.lut_path.is_empty(),
                egui::Button::new("Clear"),
            )
            .clicked()
        {
            inp.colour_fx.lut = None;
            inp.colour_fx.lut_path.clear();
            path.clear();
            ui.data_mut(|data| data.insert_temp(error_id, String::new()));
        }
    });
    ui.data_mut(|data| data.insert_temp(path_id, path));
    if let Some(error) = ui
        .data(|data| data.get_temp::<String>(error_id))
        .filter(|error| !error.is_empty())
    {
        ui.colored_label(Color32::LIGHT_RED, error);
    }
    if let Some(lut) = &inp.colour_fx.lut {
        let name = std::path::Path::new(&inp.colour_fx.lut_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        ui.label(format!("{name} · {}³", lut.size));
    } else if !inp.colour_fx.lut_path.is_empty() {
        ui.label(tr(ui, "The saved LUT file is unavailable."));
    }
    ui.separator();
}

pub(crate) fn input_colour_correction(ui: &mut egui::Ui, inp: &mut Input, browse: &mut bool) {
    if inp.kind.supports_picture_fx() {
        lut_settings(ui, inp, browse);
    }
    let adj = &mut inp.colour_adjust;
    egui::Grid::new(("colour-correct", inp.id))
        .num_columns(2)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            ui.label("Red");
            ui.add(egui::Slider::new(&mut adj.red, -1.0..=1.0).show_value(true));
            ui.end_row();
            ui.label("Green");
            ui.add(egui::Slider::new(&mut adj.green, -1.0..=1.0));
            ui.end_row();
            ui.label("Blue");
            ui.add(egui::Slider::new(&mut adj.blue, -1.0..=1.0));
            ui.end_row();
            ui.label("Alpha");
            ui.add(egui::Slider::new(&mut adj.alpha, -1.0..=1.0));
            ui.end_row();
            ui.label("Saturation");
            ui.add(egui::Slider::new(&mut adj.saturation, -1.0..=1.0));
            ui.end_row();
            ui.label("Black Stretch");
            ui.add(egui::Slider::new(&mut adj.black, -0.5..=0.5));
            ui.end_row();
            ui.label("White Stretch");
            ui.add(egui::Slider::new(&mut adj.white, -0.5..=0.5));
            ui.end_row();
        });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Auto")
            .on_hover_text("Basic auto correct")
            .clicked()
        {
            *adj = ColourAdjust::default();
        }
        if ui
            .button("Auto White Balance")
            .on_hover_text("Neutralise the colour channels")
            .clicked()
        {
            adj.red = 0.0;
            adj.green = 0.0;
            adj.blue = 0.0;
        }
        if ui.button(tr(ui, "Reset")).clicked() {
            *adj = ColourAdjust::default();
        }
        if ui
            .button("0-255")
            .on_hover_text("Full range levels")
            .clicked()
        {
            adj.black = 0.0;
            adj.white = 0.0;
        }
        if ui
            .button("16-235")
            .on_hover_text("Studio range levels")
            .clicked()
        {
            adj.black = 0.125;
            adj.white = -0.157;
        }
    });
    ui.add_space(4.0);
    setting_toggle(ui, &mut inp.rec601, "Rec. 601 to 709")
        .on_hover_text("Correct SD colour space sources");
    setting_toggle(ui, &mut inp.premultiplied, "Premultiplied Alpha");
    ui.add_space(6.0);
    colour_ramp(ui, *adj);
}

/// Effects: the original's pEffects page (chkUseSourceRenderEffects, the effect list and its
/// properties). The original loads render-effect plug-ins; this version lists the render
/// effects it implements, with quick controls and links to their full pages.
pub(crate) fn input_effects(ui: &mut egui::Ui, inp: &mut Input, page: &mut usize) {
    if inp.kind.supports_picture_fx() {
        ui.add(egui::Slider::new(&mut inp.colour_fx.blur, 0..=12).text("Blur"));
        let id = ui.id().with(("alpha-mask-path", inp.id));
        let mut path = ui
            .data(|data| data.get_temp::<String>(id))
            .unwrap_or_else(|| inp.colour_fx.mask_path.clone());
        let mut error = ui
            .data(|data| data.get_temp::<String>(id.with("error")))
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label("Alpha mask");
            ui.add(
                egui::TextEdit::singleline(&mut path)
                    .hint_text("Image path")
                    .desired_width(210.0),
            );
            if ui.button("Load").clicked() {
                error = inp
                    .colour_fx
                    .load_mask(std::path::Path::new(path.trim().trim_matches('"')))
                    .err()
                    .unwrap_or_default();
            }
            if ui.button("Clear").clicked() {
                inp.colour_fx.clear_mask();
                path.clear();
                error.clear();
            }
        });
        if !error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &error);
        }
        ui.data_mut(|data| {
            data.insert_temp(id, path);
            data.insert_temp(id.with("error"), error);
        });
        ui.separator();
    }
    let sel_id = egui::Id::new(("effects-sel", inp.id));
    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0).min(5);
    setting_toggle(ui, &mut inp.effects_source, "Use Source Settings")
        .on_hover_text("Use the render effects configured on the source input.");
    if inp.effects_source {
        ui.label(
            RichText::new(
                "The input uses the source's render effects; clear the box to edit its own.",
            )
            .size(11.0)
            .color(TEXT_DIM),
        );
    }
    ui.separator();
    let names = [
        "Mirror",
        "Sharpen",
        "Deinterlace Blend",
        "Colour Correction",
        "Colour Key",
        "Position / Crop",
    ];
    ui.vertical(|ui| {
        for (k, name) in names.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(sel == k, RichText::new(*name).strong())
                    .clicked()
                {
                    sel = k;
                }
                match k {
                    0 => {
                        setting_toggle(ui, &mut inp.mirror, "On");
                    }
                    1 => {
                        setting_toggle(ui, &mut inp.sharpen, "On");
                    }
                    2 => {
                        setting_toggle(ui, &mut inp.deinterlace, "On");
                    }
                    3 => {
                        let on = inp.colour_adjust != ColourAdjust::default();
                        ui.label(
                            RichText::new(if on { "Configured" } else { "Off" })
                                .size(10.0)
                                .color(TEXT_DIM),
                        );
                    }
                    4 => {
                        setting_toggle(ui, &mut inp.key.on, "On");
                    }
                    _ => {
                        let on = inp.place != Position::default();
                        ui.label(
                            RichText::new(if on { "Configured" } else { "Default" })
                                .size(10.0)
                                .color(TEXT_DIM),
                        );
                    }
                }
            });
        }
    });
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
    ui.separator();
    ui.label(RichText::new(format!("{} properties", names[sel])).strong());
    match sel {
        0 => {
            ui.label(
                RichText::new("Mirrors the picture horizontally.")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        }
        1 => {
            ui.label(
                RichText::new("Sharpens the picture of capture inputs.")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        }
        2 => {
            ui.label(
                RichText::new("Blends the fields of interlaced sources.")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
        }
        3 => {
            ui.add(
                egui::Slider::new(&mut inp.colour_adjust.brightness, -1.0..=1.0).text("Brightness"),
            );
            ui.add(egui::Slider::new(&mut inp.colour_adjust.contrast, -1.0..=1.0).text("Contrast"));
            ui.add(
                egui::Slider::new(&mut inp.colour_adjust.saturation, -1.0..=1.0).text("Saturation"),
            );
            if ui.button("Open Colour Correction…").clicked() {
                *page = 3;
            }
        }
        4 => {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut inp.key.colour);
                ui.label("Key colour");
            });
            ui.add(egui::Slider::new(&mut inp.key.tolerance, 0..=255).text("Tolerance"));
            if ui.button("Open Colour Key…").clicked() {
                *page = 2;
            }
        }
        _ => {
            ui.label(format!(
                "Zoom {:.2}, Pan X {:.2}, Pan Y {:.2}",
                inp.place.zoom, inp.place.pan_x, inp.place.pan_y
            ));
            ui.label(
                RichText::new("Crop is edited on the Position page, together with the preview.")
                    .size(10.0)
                    .color(TEXT_DIM),
            );
            ui.horizontal(|ui| {
                if ui.button("Open Position…").clicked() {
                    *page = 6;
                }
                if ui.button("Reset position").clicked() {
                    inp.place = Position::default();
                }
            });
        }
    }
    ui.add_space(6.0);
    ui.label(RichText::new("Render-effect plug-ins from the original are not available; the effects above are the ones this version renders.")
        .size(10.0).color(TEXT_DIM));
}

/// Graphic equaliser: 10 bands, drag a node to set its gain (dsp::EQ_BANDS).
#[allow(dead_code)]
pub(crate) fn eq_graph(ui: &mut egui::Ui, eq: &mut [f32; 10]) {
    let width = ui.available_width().clamp(260.0, 460.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 132.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(0x0d, 0x10, 0x14));
    let plot = rect.shrink2(Vec2::new(10.0, 8.0));
    let y_of = |db: f32| plot.center().y - db / 18.0 * plot.height() / 2.0;
    for (db, strong) in [
        (-18.0, false),
        (-12.0, false),
        (-6.0, false),
        (0.0, true),
        (6.0, false),
        (12.0, false),
        (18.0, false),
    ] {
        let y = y_of(db);
        p.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            Stroke::new(1.0_f32, Color32::from_gray(if strong { 80 } else { 38 })),
        );
        p.text(
            egui::pos2(plot.left() + 2.0, y - 1.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{db:+.0}"),
            egui::FontId::proportional(8.0),
            Color32::from_gray(130),
        );
    }
    let n = eq.len();
    let x_of = |i: usize| plot.left() + (i as f32 + 0.5) / n as f32 * plot.width();
    for (i, gain) in eq.iter().enumerate() {
        p.line_segment(
            [
                egui::pos2(x_of(i), plot.top()),
                egui::pos2(x_of(i), plot.bottom()),
            ],
            Stroke::new(1.0_f32, Color32::from_gray(26)),
        );
        let _ = gain;
    }
    let points: Vec<egui::Pos2> = eq
        .iter()
        .enumerate()
        .map(|(i, g)| egui::pos2(x_of(i), y_of(*g)))
        .collect();
    p.add(egui::Shape::line(
        points.clone(),
        Stroke::new(2.0_f32, Color32::from_rgb(0x50, 0x9a, 0xe0)),
    ));
    for (i, g) in eq.iter().enumerate() {
        p.circle_filled(
            egui::pos2(x_of(i), y_of(*g)),
            4.0,
            Color32::from_rgb(0x9a, 0xd0, 0xff),
        );
        p.text(
            egui::pos2(x_of(i), plot.bottom() + 2.0),
            egui::Align2::CENTER_TOP,
            if *g == 0.0 {
                String::new()
            } else {
                format!("{g:+.1}")
            },
            egui::FontId::proportional(8.0),
            Color32::from_gray(150),
        );
    }
    if (resp.dragged() || resp.clicked()) && resp.interact_pointer_pos().is_some() {
        let pos = resp.interact_pointer_pos().unwrap();
        let t = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 0.999);
        let index = (t * n as f32) as usize;
        let db = ((plot.center().y - pos.y) / (plot.height() / 2.0) * 18.0).clamp(-18.0, 18.0);
        eq[index] = (db * 10.0).round() / 10.0;
    }
}

/// Noise gate and compressor transfer curve (input dBFS across, output dBFS up).
#[allow(dead_code)]
pub(crate) fn dynamics_graph(ui: &mut egui::Ui, fx: &mut crate::audio::Effects) {
    let width = ui.available_width().clamp(260.0, 460.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 118.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(0x0d, 0x10, 0x14));
    let plot = rect.shrink2(Vec2::new(10.0, 8.0));
    let x_of = |db: f32| plot.left() + (db + 60.0) / 60.0 * plot.width();
    let y_of = |db: f32| plot.top() + (-db) / 60.0 * plot.height();
    for db in [-60.0, -48.0, -36.0, -24.0, -12.0, 0.0] {
        p.line_segment(
            [
                egui::pos2(x_of(db), plot.top()),
                egui::pos2(x_of(db), plot.bottom()),
            ],
            Stroke::new(1.0_f32, Color32::from_gray(30)),
        );
        p.text(
            egui::pos2(x_of(db) + 2.0, plot.bottom() - 1.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{db:.0}"),
            egui::FontId::proportional(7.5),
            Color32::from_gray(120),
        );
    }
    for db in [-60.0, -40.0, -20.0, 0.0] {
        p.line_segment(
            [
                egui::pos2(plot.left(), y_of(db)),
                egui::pos2(plot.right(), y_of(db)),
            ],
            Stroke::new(1.0_f32, Color32::from_gray(30)),
        );
    }
    // Unity reference.
    p.line_segment(
        [
            egui::pos2(x_of(-60.0), y_of(-60.0)),
            egui::pos2(x_of(0.0), y_of(0.0)),
        ],
        Stroke::new(1.0_f32, Color32::from_gray(60)),
    );
    let gate = fx.gate_threshold;
    let threshold = fx.comp_threshold;
    let ratio = fx.comp_ratio.max(1.0);
    let gain = fx.gain_db;
    let out_db = |db: f32| {
        if db <= gate {
            return -60.0;
        }
        let mut out = db;
        if db > threshold {
            out = threshold + (db - threshold) / ratio;
        }
        (out + gain).clamp(-60.0, 0.0)
    };
    let points: Vec<egui::Pos2> = (0..=120)
        .map(|k| {
            let db = -60.0 + k as f32 * 0.5;
            egui::pos2(x_of(db), y_of(out_db(db)))
        })
        .collect();
    p.add(egui::Shape::line(
        points,
        Stroke::new(2.0_f32, Color32::from_rgb(0x4c, 0xc0, 0x60)),
    ));
    for (db, colour, label) in [
        (
            gate.clamp(-60.0, 0.0),
            Color32::from_rgb(0xd0, 0x60, 0x60),
            "Gate",
        ),
        (
            threshold.clamp(-60.0, 0.0),
            Color32::from_rgb(0xe8, 0xc8, 0x40),
            "Comp",
        ),
    ] {
        p.line_segment(
            [
                egui::pos2(x_of(db), plot.top()),
                egui::pos2(x_of(db), plot.bottom()),
            ],
            Stroke::new(1.0_f32, colour),
        );
        p.text(
            egui::pos2(x_of(db) + 2.0, plot.top() + 1.0),
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::proportional(7.5),
            colour,
        );
    }
}

pub(crate) fn input_audio_general(ui: &mut egui::Ui, inp: &mut Input) {
    if !inp.kind.has_audio() {
        ui.label(
            RichText::new(
                "This input has no audio. Video, camera, list, audio file and stream inputs do.",
            )
            .color(TEXT_DIM),
        );
        return;
    }
    let post = inp.pre_fader_level.map(|level| {
        level
            * if inp.audio_on {
                crate::audio::fader_gain(inp.volume)
            } else {
                0.0
            }
    });
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(46.0, 152.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(RichText::new("Volume").size(10.0).color(TEXT_DIM));
                ui.spacing_mut().slider_width = 112.0;
                ui.add(
                    egui::Slider::new(&mut inp.volume, 0.0..=100.0)
                        .vertical()
                        .show_value(true),
                );
            },
        );
        for (label, levels) in [("Pre", inp.pre_fader_level), ("Post", post)] {
            ui.vertical(|ui| {
                ui.label(tr(ui, label));
                ui.horizontal(|ui| {
                    for level in levels {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(10.0, 136.0), Sense::hover());
                        render::meter(ui.painter(), rect, meter_fraction(level));
                    }
                });
            });
        }
        let (scale_rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 136.0), Sense::hover());
        {
            let p = ui.painter_at(scale_rect);
            for db in [0.0f32, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
                let k = (db / 60.0 + 1.0).clamp(0.0, 1.0);
                let y = scale_rect.bottom() - k * scale_rect.height();
                p.text(
                    egui::pos2(scale_rect.left() + 2.0, y),
                    egui::Align2::LEFT_CENTER,
                    format!("{db:.0}"),
                    egui::FontId::proportional(8.0),
                    Color32::from_gray(140),
                );
            }
            p.text(
                egui::pos2(scale_rect.left() + 2.0, scale_rect.top() - 2.0),
                egui::Align2::LEFT_BOTTOM,
                "dB",
                egui::FontId::proportional(8.0),
                Color32::from_gray(100),
            );
        }
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let b = egui::Button::new(
                    RichText::new(if inp.audio_on { "Audio On" } else { "Muted" })
                        .size(11.0)
                        .color(Color32::BLACK),
                )
                .fill(if inp.audio_on {
                    Color32::from_rgb(0x4c, 0xc0, 0x50)
                } else {
                    Color32::from_rgb(0xd0, 0x40, 0x40)
                });
                if ui.add(b).clicked() {
                    inp.audio_on = !inp.audio_on;
                }
                ui.label(
                    RichText::new(format!("{:.0}", inp.volume))
                        .size(11.0)
                        .color(TEXT_DIM),
                );
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Mix").size(10.0).color(TEXT_DIM));
                for (label, value) in [
                    ("M", &mut inp.bus_m),
                    ("A", &mut inp.bus_a),
                    ("B", &mut inp.bus_b),
                ] {
                    let b = egui::Button::new(RichText::new(label).size(10.0).color(if *value {
                        Color32::BLACK
                    } else {
                        TEXT
                    }))
                    .fill(if *value {
                        Color32::from_rgb(0x50, 0x9a, 0xe0)
                    } else {
                        BTN
                    })
                    .min_size(Vec2::new(20.0, 18.0));
                    if ui.add(b).clicked() {
                        *value = !*value;
                    }
                }
            });
            let fx = &mut inp.audio_effects;
            ui.horizontal(|ui| {
                ui.label("Gain");
                ui.add(
                    egui::DragValue::new(&mut fx.gain_db)
                        .range(-24.0..=24.0)
                        .speed(0.2)
                        .suffix(" dB"),
                );
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    fx.gain_db = 0.0;
                }
                ui.label("Delay");
                ui.add(
                    egui::DragValue::new(&mut fx.delay_ms)
                        .range(0.0..=1000.0)
                        .speed(1.0)
                        .suffix(" ms"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Right trim"));
                ui.add(
                    egui::DragValue::new(&mut fx.gain_right_db)
                        .range(-24.0..=24.0)
                        .speed(0.2)
                        .suffix(" dB"),
                );
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    fx.gain_right_db = 0.0;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Pan");
                ui.add(egui::Slider::new(&mut fx.pan, -1.0..=1.0).show_value(false));
                let label = if fx.pan.abs() < 0.01 {
                    "C".to_string()
                } else if fx.pan < 0.0 {
                    format!("L{:.0}", -fx.pan * 100.0)
                } else {
                    format!("R{:.0}", fx.pan * 100.0)
                };
                ui.label(RichText::new(label).size(10.0).color(TEXT_DIM));
                if ui.small_button("Centre").clicked() {
                    fx.pan = 0.0;
                }
            });
            setting_toggle(ui, &mut inp.solo_pfl, "Solo PFL (pre-fader)");
            setting_toggle(ui, &mut fx.meter_pre_fader, "Meters Pre-Fader");
            let mut visible = !fx.hide_in_mixer;
            if setting_toggle(ui, &mut visible, "Visible in Mixer").changed() {
                fx.hide_in_mixer = !visible;
            }
        });
    });
}

const AUDIO_GREEN: Color32 = Color32::from_rgb(0x28, 0xa9, 0x6c);
const AUDIO_METER_BLUE: Color32 = Color32::from_rgb(0x0b, 0x3b, 0x99);
const AUDIO_MATRIX_BLUE: Color32 = Color32::from_rgb(0x2f, 0x56, 0x96);
const AUDIO_CARD_BORDER: Color32 = Color32::from_rgb(0x3a, 0x40, 0x4a);

fn format_db_readout(linear: f32) -> String {
    if linear <= 0.001 {
        "-inf".into()
    } else {
        format!("{:.0}", (20.0 * linear.log10()).clamp(-60.0, 0.0))
    }
}

fn audio_format_summary(input: &Input) -> String {
    let source_kind = match &input.kind {
        Kind::VideoFile { .. } | Kind::AudioFile { .. } | Kind::VideoList { .. } => "File",
        Kind::Camera(_) | Kind::Device { .. } => "Device",
        Kind::Desktop => "Desktop",
        Kind::Replay { .. } => "Replay",
        Kind::Video { .. } => "Video",
        _ => "Input",
    };
    let channels = match input.audio_channels {
        1 => "Mono".to_owned(),
        2 | 0 => "Stereo".to_owned(),
        n => format!("{n} ch"),
    };
    format!("{source_kind} · 48000 Hz · {channels}")
}

/// Horizontal studio slider with tick marks below, centered readout, and optional Reset button.
fn audio_tick_slider(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    reset_to: f32,
    slider_w: f32,
    readout: impl Fn(f32) -> String,
    delay_box_unit: Option<&str>,
) {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            let total_h = 26.0;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(slider_w, total_h), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let pad_x = 5.0;
            let track_y = rect.top() + 8.0;
            let track_l = rect.left() + pad_x;
            let track_r = rect.right() - pad_x;
            let track_w = (track_r - track_l).max(1.0);
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let t = ((pos.x - track_l) / track_w).clamp(0.0, 1.0);
                    *value = min + t * span;
                }
            }
            let p = ui.painter();
            // Track line
            p.line_segment(
                [egui::pos2(track_l, track_y), egui::pos2(track_r, track_y)],
                Stroke::new(3.0_f32, Color32::from_rgb(0x4c, 0x52, 0x5c)),
            );
            // Tick marks underneath
            let ticks = 20;
            for i in 0..=ticks {
                let x = track_l + (i as f32 / ticks as f32) * track_w;
                let h = if i % 5 == 0 { 5.0 } else { 3.5 };
                p.line_segment(
                    [
                        egui::pos2(x, track_y + 7.0),
                        egui::pos2(x, track_y + 7.0 + h),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgb(0x6b, 0x72, 0x7e)),
                );
            }
            // Rectangular white thumb
            let t = ((*value - min) / span).clamp(0.0, 1.0);
            let tx = track_l + t * track_w;
            let thumb = egui::Rect::from_center_size(egui::pos2(tx, track_y), Vec2::new(7.0, 15.0));
            p.rect_filled(thumb, 1.0, Color32::from_rgb(0xec, 0xef, 0xf4));
            p.rect_stroke(
                thumb,
                1.0,
                Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x2c, 0x33)),
                egui::StrokeKind::Inside,
            );
            let _ = id;

            // Readout row directly under the slider
            ui.add_space(4.0);
            if let Some(unit) = delay_box_unit {
                ui.horizontal(|ui| {
                    ui.add_space((slider_w * 0.25).max(8.0));
                    let mut ms = value.round();
                    if ui
                        .add_sized(
                            [68.0, 22.0],
                            egui::DragValue::new(&mut ms)
                                .range(min..=max)
                                .speed(1.0)
                                .fixed_decimals(0),
                        )
                        .changed()
                    {
                        *value = ms;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr(ui, unit)).size(11.5).color(TEXT_DIM));
                });
            } else {
                ui.allocate_ui_with_layout(
                    Vec2::new(slider_w, 16.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(readout(*value)).size(11.5).color(TEXT));
                    },
                );
            }
        });
        ui.add_space(10.0);
        if ui
            .add(
                egui::Button::new(RichText::new(tr(ui, "Reset")).size(12.0))
                    .min_size(Vec2::new(74.0, 26.0))
                    .corner_radius(3.0),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *value = reset_to;
        }
    });
}

/// Vertical studio fader with side tick marks and crisp rectangular thumb cap (used in EQ & Channel Mixer).
fn audio_vertical_fader(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    height: f32,
    width: f32,
) -> egui::Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    let pad_y = 8.0;
    let top = rect.top() + pad_y;
    let bottom = rect.bottom() - pad_y;
    let rail_h = (bottom - top).max(1.0);
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = (1.0 - (pos.y - top) / rail_h).clamp(0.0, 1.0);
            *value = min + t * span;
        }
    }
    if resp.double_clicked() {
        *value = 0.0_f32.clamp(min, max);
    }
    let cx = rect.center().x;
    let p = ui.painter();
    // Tick marks left & right
    let ticks = 12;
    for i in 0..=ticks {
        let y = top + (i as f32 / ticks as f32) * rail_h;
        let len = if i == 0 || i == ticks || i == ticks / 2 {
            4.5
        } else {
            3.0
        };
        p.line_segment(
            [egui::pos2(cx - 10.0, y), egui::pos2(cx - 10.0 + len, y)],
            Stroke::new(1.0_f32, Color32::from_rgb(0x5b, 0x61, 0x6b)),
        );
        p.line_segment(
            [egui::pos2(cx + 10.0 - len, y), egui::pos2(cx + 10.0, y)],
            Stroke::new(1.0_f32, Color32::from_rgb(0x5b, 0x61, 0x6b)),
        );
    }
    // Vertical dark slot rail
    p.line_segment(
        [egui::pos2(cx, top), egui::pos2(cx, bottom)],
        Stroke::new(2.5_f32, Color32::from_rgb(0x4c, 0x52, 0x5c)),
    );
    // Thumb cap
    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let ty = bottom - t * rail_h;
    let thumb = egui::Rect::from_center_size(egui::pos2(cx, ty), Vec2::new(16.0, 8.0));
    p.rect_filled(thumb, 1.0, Color32::from_rgb(0xb0, 0xb6, 0xc0));
    p.rect_stroke(
        thumb,
        1.0,
        Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x2c, 0x33)),
        egui::StrokeKind::Inside,
    );
    resp
}

/// Tall Pre / Post stereo meter column matching the Audio Settings studio layout.
fn audio_stereo_meters(ui: &mut egui::Ui, pre: [f32; 2], post: [f32; 2], height: f32) {
    let meter_h = (height - 46.0).max(160.0);
    let lane_w = 24.0;
    let gap = 2.0;
    let group_gap = 6.0;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        // Blue Pre / Post headers
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = group_gap;
            for label in ["Pre", "Post"] {
                let (hr, _) =
                    ui.allocate_exact_size(Vec2::new(lane_w * 2.0 + gap, 20.0), Sense::hover());
                ui.painter().rect_filled(hr, 1.0, AUDIO_METER_BLUE);
                ui.painter().text(
                    hr.center(),
                    egui::Align2::CENTER_CENTER,
                    tr(ui, label),
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }
        });
        // Meter lanes + dBFS scale
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = group_gap;
            for levels in [pre, post] {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for level in levels {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let (lane, _) =
                                ui.allocate_exact_size(Vec2::new(lane_w, meter_h), Sense::hover());
                            ui.painter().rect_filled(
                                lane,
                                0.0,
                                Color32::from_rgb(0x05, 0x06, 0x08),
                            );
                            let inner = lane.shrink2(Vec2::new(2.0, 2.0));
                            render::meter(ui.painter(), inner, meter_fraction(level));
                            let (lbl_r, _) =
                                ui.allocate_exact_size(Vec2::new(lane_w, 16.0), Sense::hover());
                            ui.painter().rect_filled(
                                lbl_r,
                                0.0,
                                Color32::from_rgb(0x05, 0x06, 0x08),
                            );
                            ui.painter().text(
                                lbl_r.center(),
                                egui::Align2::CENTER_CENTER,
                                format_db_readout(level),
                                egui::FontId::proportional(9.5),
                                Color32::from_gray(220),
                            );
                        });
                    }
                });
            }
            // Right-edge dBFS scale
            let (scale_r, _) =
                ui.allocate_exact_size(Vec2::new(30.0, meter_h + 18.0), Sense::hover());
            let p = ui.painter();
            for db in [
                -3.0f32, -6.0, -9.0, -12.0, -18.0, -24.0, -36.0, -48.0, -60.0,
            ] {
                let k = (db / 60.0 + 1.0).clamp(0.0, 1.0);
                let y = scale_r.top() + (1.0 - k) * meter_h;
                p.text(
                    egui::pos2(scale_r.left() + 1.0, y),
                    egui::Align2::LEFT_CENTER,
                    format!("{}", (-db) as i32),
                    egui::FontId::proportional(9.0),
                    Color32::from_gray(165),
                );
            }
            p.text(
                egui::pos2(scale_r.left() + 1.0, scale_r.bottom() - 2.0),
                egui::Align2::LEFT_BOTTOM,
                "dBFS",
                egui::FontId::proportional(8.5),
                Color32::from_gray(150),
            );
        });
    });
}

/// Compact circular pan knob matching the Audio Settings footer bar.
fn audio_pan_knob(ui: &mut egui::Ui, pan: &mut f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if resp.dragged() {
        *pan = (*pan + ui.input(|i| i.pointer.delta().x - i.pointer.delta().y) * 0.015)
            .clamp(-1.0, 1.0);
    }
    if resp.double_clicked() {
        *pan = 0.0;
    }
    let center = rect.center();
    let norm = (*pan + 1.0) * 0.5;
    let angle = egui::lerp(0.75..=2.25, norm) * std::f32::consts::PI;
    let pointer = Vec2::new(angle.cos(), angle.sin());
    let p = ui.painter();
    p.circle_filled(center, 9.5, Color32::from_rgb(0x3a, 0x41, 0x4c));
    p.circle_stroke(
        center,
        9.5,
        Stroke::new(1.0_f32, Color32::from_rgb(0x5a, 0x62, 0x70)),
    );
    p.line_segment(
        [center, center + pointer * 7.0],
        Stroke::new(1.6_f32, Color32::WHITE),
    );
    let label = if pan.abs() < 0.01 {
        "Pan: Centre".to_owned()
    } else if *pan < 0.0 {
        format!("Pan: L{:.0}", -*pan * 100.0)
    } else {
        format!("Pan: R{:.0}", *pan * 100.0)
    };
    resp.on_hover_text(format!("{label} (drag to adjust, double-click to centre)"));
}

pub(crate) fn input_audio(
    ui: &mut egui::Ui,
    input: &mut Input,
    page_height: f32,
    others: &[(u32, String)],
    plugins: &mut clap::Registry,
) -> bool {
    let id = ui.make_persistent_id(("audio-settings-page", input.id));
    let mut page = ui
        .data(|data| data.get_temp::<usize>(id))
        .unwrap_or_default();
    if page > 9 {
        page = 0;
    }

    let post_levels = input.pre_fader_level.map(|level| {
        level
            * if input.audio_on {
                crate::audio::fader_gain(input.volume)
            } else {
                0.0
            }
    });

    let mut close_clicked = false;
    let nav_w = 118.0;
    let right_w = 480.0;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        // Main 3-column body: Sidebar | Pre/Post Meters | Page Content
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // 1. Dark left sidebar (must wrap in ui.vertical so items stack vertically!)
            let nav_items: [(usize, &str); 7] = [
                (0, "General"),
                (1, "EQ"),
                (2, "Compressor"),
                (3, "Noise Gate"),
                (4, "Plugins"),
                (5, "Channel Mixer"),
                (6, "Channel Matrix"),
            ];
            let extra_items: [(usize, &str); 3] = [(7, "Bus Mixer"), (8, "Dynamics"), (9, "Ducking")];
            egui::Frame::new()
                .fill(ui_kit::SIDEBAR_BG)
                .inner_margin(egui::Margin::ZERO)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(nav_w);
                        ui.set_min_height(page_height);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (index, label) in nav_items {
                            let active = page == index;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(nav_w, 30.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if active {
                                ui.painter().rect_filled(rect, 0.0, AUDIO_GREEN);
                            } else if resp.hovered() {
                                ui.painter()
                                    .rect_filled(rect, 0.0, Color32::from_rgb(0x22, 0x26, 0x30));
                            }
                            ui.painter().text(
                                egui::pos2(rect.left() + 12.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                tr(ui, label),
                                egui::FontId::proportional(12.5),
                                if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_gray(225)
                                },
                            );
                            if resp.clicked() {
                                page = index;
                            }
                        }
                        ui.add_space(6.0);
                        let (sep, _) = ui.allocate_exact_size(Vec2::new(nav_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(
                            sep.shrink2(Vec2::new(10.0, 0.0)),
                            0.0,
                            Color32::from_rgb(0x26, 0x2b, 0x34),
                        );
                        ui.add_space(6.0);
                        for (index, label) in extra_items {
                            let active = page == index;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(nav_w, 26.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if active {
                                ui.painter().rect_filled(rect, 0.0, AUDIO_GREEN);
                            } else if resp.hovered() {
                                ui.painter()
                                    .rect_filled(rect, 0.0, Color32::from_rgb(0x22, 0x26, 0x30));
                            }
                            ui.painter().text(
                                egui::pos2(rect.left() + 12.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                tr(ui, label),
                                egui::FontId::proportional(11.5),
                                if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_gray(165)
                                },
                            );
                            if resp.clicked() {
                                page = index;
                            }
                        }
                    });
                });

            // 2. Pre / Post vertical stereo meter column
            ui.add_space(8.0);
            audio_stereo_meters(ui, input.pre_fader_level, post_levels, page_height);
            ui.add_space(6.0);

            // Subtle vertical divider
            let (vd, _) = ui.allocate_exact_size(Vec2::new(1.0, page_height), Sense::hover());
            ui.painter()
                .rect_filled(vd, 0.0, ui_kit::DIVIDER_COLOR);

            // 3. Right content pane
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, page_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(right_w - 32.0);
                            egui::ScrollArea::vertical()
                                .id_salt(("audio-page-scroll", input.id, page))
                                .auto_shrink([false, false])
                                .max_height((page_height - 24.0).max(160.0))
                                .show(ui, |ui| {
                                    // Restore comfortable spacing inside the right content pane
                                    // (the outer shell zeros item_spacing for seamless dividers).
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                    ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
                                    match page {
                                0 => input_audio_page_general(ui, input),
                                1 => input_audio_page_eq(ui, input),
                                2 => input_audio_page_compressor(ui, input),
                                3 => input_audio_page_gate(ui, input),
                                4 => input_audio_plugins(ui, input, plugins),
                                5 => input_audio_page_channel_mixer(ui, input),
                                6 => input_audio_page_channel_matrix(ui, input),
                                7 => {
                                    for (name, enabled) in [
                                        ("Master", &mut input.bus_m),
                                        ("Bus A", &mut input.bus_a),
                                        ("Bus B", &mut input.bus_b),
                                    ] {
                                        setting_toggle(ui, enabled, name);
                                    }
                                    for (name, enabled) in AUDIO_BUS_NAMES[3..]
                                        .iter()
                                        .zip(&mut input.extra_buses)
                                    {
                                        setting_toggle(ui, enabled, format!("Bus {name}"));
                                    }
                                }
                                8 => {
                                    let fx = &mut input.audio_effects;
                                    setting_toggle(ui, &mut fx.agc, "Automatic Gain Control");
                                    setting_toggle(ui, &mut fx.denoise, "Noise Suppression");
                                    setting_toggle(
                                        ui,
                                        &mut fx.dereverb,
                                        "Reverb Tail Reduction",
                                    )
                                    .on_hover_text(
                                        "Attenuate decaying room tails between sounds.",
                                    );
                                    setting_toggle(ui, &mut fx.dynamics, "Enable Dynamics");
                                    ui.add_enabled_ui(fx.dynamics, |ui| {
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.dynamics_low,
                                                -80.0..=(fx.dynamics_high - 1.0).min(-12.0),
                                            )
                                            .text(tr(ui, "Low Threshold"))
                                            .suffix(" dBFS"),
                                        );
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.dynamics_high,
                                                (fx.dynamics_low + 1.0)..=0.0,
                                            )
                                            .text(tr(ui, "High Threshold"))
                                            .suffix(" dBFS"),
                                        );
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.dynamics_attack_ms,
                                                1.0..=200.0,
                                            )
                                            .text(tr(ui, "Attack"))
                                            .suffix(" ms"),
                                        );
                                    });
                                }
                                9 => {
                                    let own = input.id;
                                    let fx = &mut input.audio_effects;
                                    setting_toggle(
                                        ui,
                                        &mut fx.duck_enabled,
                                        "Duck this input while another input is loud",
                                    );
                                    ui.label(
                                        RichText::new("Lowers this input (music, for example) when the trigger input (a microphone) is above the threshold, and raises it again after the release time.")
                                            .size(11.0)
                                            .color(TEXT_DIM),
                                    );
                                    ui.add_enabled_ui(fx.duck_enabled, |ui| {
                                        let name = fx
                                            .duck_source
                                            .and_then(|id| {
                                                others.iter().find(|(other, _)| *other == id)
                                            })
                                            .map_or("None".to_owned(), |(_, title)| title.clone());
                                        ui.horizontal(|ui| {
                                            ui.label("Trigger input");
                                            egui::ComboBox::from_id_salt(("duck-source", own))
                                                .selected_text(name)
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut fx.duck_source,
                                                        None,
                                                        "None",
                                                    );
                                                    for (id, title) in
                                                        others.iter().filter(|(id, _)| *id != own)
                                                    {
                                                        ui.selectable_value(
                                                            &mut fx.duck_source,
                                                            Some(*id),
                                                            title,
                                                        );
                                                    }
                                                });
                                        });
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.duck_threshold_db,
                                                -80.0..=0.0,
                                            )
                                            .text("Threshold")
                                            .suffix(" dBFS"),
                                        );
                                        ui.add(
                                            egui::Slider::new(&mut fx.duck_depth_db, 0.0..=60.0)
                                                .text("Reduction")
                                                .suffix(" dB"),
                                        );
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.duck_attack_ms,
                                                1.0..=2000.0,
                                            )
                                            .logarithmic(true)
                                            .text("Attack")
                                            .suffix(" ms"),
                                        );
                                        ui.add(
                                            egui::Slider::new(
                                                &mut fx.duck_release_ms,
                                                10.0..=10_000.0,
                                            )
                                            .logarithmic(true)
                                            .text("Release")
                                            .suffix(" ms"),
                                        );
                                    });
                                    if input.duck_gain < 0.999 {
                                        ui.label(format!(
                                            "Reducing by {:.1} dB",
                                            -crate::master_audio::gain_to_db(input.duck_gain)
                                        ));
                                    }
                                }
                                _ => input_audio_page_general(ui, input),
                                    }
                                });
                        });
                },
            );
        });

        ui.data_mut(|data| data.insert_temp(id, page));

        // Bottom footer bar: Mute icon + Pan knob + Visible in Mixer + Solo PFL | Close
        ui_kit::divider(ui);
        ui.add_space(6.0);
        let foot_w = (nav_w + 152.0 + right_w).min(ui.available_width().max(400.0));
        ui.horizontal(|ui| {
            ui.set_width(foot_w);
            ui.spacing_mut().item_spacing.x = 12.0;

            let (mute_r, mute_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            let mute_resp = mute_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if input.audio_on { "Mute" } else { "Unmute" });
            crate::mixer::draw_mute_icon(ui.painter(), mute_r, !input.audio_on);
            if mute_resp.clicked() {
                input.audio_on = !input.audio_on;
            }

            audio_pan_knob(ui, &mut input.audio_effects.pan);

            let mut visible = !input.audio_effects.hide_in_mixer;
            if ui
                .checkbox(&mut visible, tr(ui, "Visible in Mixer"))
                .changed()
            {
                input.audio_effects.hide_in_mixer = !visible;
            }
            ui.checkbox(&mut input.solo_pfl, tr(ui, "Solo PFL"));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(tr(ui, "Close")).size(12.5).strong())
                            .min_size(Vec2::new(104.0, 26.0))
                            .corner_radius(3.0),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    close_clicked = true;
                }
            });
        });
        ui.add_space(2.0);
    });
    close_clicked
}

fn input_audio_page_general(ui: &mut egui::Ui, input: &mut Input) {
    let format_text = audio_format_summary(input);
    let slider_w = (ui.available_width() - 180.0).clamp(170.0, 260.0);
    let channels = [
        "Stereo",
        "Left to both",
        "Right to both",
        "Swap Left / Right",
        "Mono mix",
    ];
    let selected_ch = channels
        .get(input.audio_effects.channel as usize)
        .copied()
        .unwrap_or("Stereo");

    egui::Grid::new(("audio-general-grid", input.id))
        .num_columns(2)
        .spacing([14.0, 14.0])
        .show(ui, |ui| {
            // Format
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.strong(tr(ui, "Format"));
            });
            egui::Frame::new()
                .fill(Color32::from_rgb(0x11, 0x13, 0x17))
                .stroke(Stroke::new(1.0_f32, AUDIO_CARD_BORDER))
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.set_min_width((slider_w + 84.0).min(ui.available_width()));
                    ui.label(RichText::new(format_text).size(12.0).color(TEXT));
                });
            ui.end_row();

            // Channel
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.strong(tr(ui, "Channel"));
            });
            ui.vertical(|ui| {
                egui::ComboBox::from_id_salt(("audio-gen-channel", input.id))
                    .width((slider_w + 84.0).min(300.0))
                    .selected_text(tr(ui, selected_ch))
                    .show_ui(ui, |ui| {
                        for (idx, label) in channels.iter().enumerate() {
                            ui.selectable_value(
                                &mut input.audio_effects.channel,
                                idx as u8,
                                tr(ui, label),
                            );
                        }
                    });
                ui.add_space(6.0);
                let mut pad = input.audio_effects.gain_db <= -19.5;
                if ui.checkbox(&mut pad, tr(ui, "-20 dB Pad")).changed() {
                    input.audio_effects.gain_db = if pad { -20.0 } else { 0.0 };
                }
            });
            ui.end_row();

            // Gain
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.add_space(4.0);
                ui.strong(tr(ui, "Gain"));
            });
            audio_tick_slider(
                ui,
                ui.id().with(("gen-gain", input.id)),
                &mut input.audio_effects.gain_db,
                -24.0..=24.0,
                0.0,
                slider_w,
                |v| format!("{v:.0} dB"),
                None,
            );
            ui.end_row();

            // Delay
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.add_space(4.0);
                ui.strong(tr(ui, "Delay"));
            });
            audio_tick_slider(
                ui,
                ui.id().with(("gen-delay", input.id)),
                &mut input.audio_effects.delay_ms,
                0.0..=1000.0,
                0.0,
                slider_w,
                |v| format!("{v:.0} ms"),
                Some("milliseconds"),
            );
            ui.end_row();
        });
}

fn input_audio_page_eq(ui: &mut egui::Ui, input: &mut Input) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut input.audio_effects.eq_enabled, tr(ui, "Enable EQ"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(tr(ui, "Reset")).size(12.0))
                        .min_size(Vec2::new(76.0, 26.0))
                        .corner_radius(3.0),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                input.audio_effects.eq = audio::Effects::default().eq;
            }
        });
    });
    ui.add_space(12.0);
    let fader_h = 190.0;
    let labels = [
        "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
    ];
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        // Left dB scale
        ui.vertical(|ui| {
            let (sr, _) = ui.allocate_exact_size(Vec2::new(40.0, fader_h), Sense::hover());
            let p = ui.painter();
            for (frac, lbl) in [(0.04, "+12 dB"), (0.50, "0 dB"), (0.96, "-12 dB")] {
                p.text(
                    egui::pos2(sr.right() - 2.0, sr.top() + frac * sr.height()),
                    egui::Align2::RIGHT_CENTER,
                    lbl,
                    egui::FontId::proportional(10.5),
                    Color32::from_gray(200),
                );
            }
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(
                Vec2::new(40.0, 16.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.label(RichText::new("Hz").size(10.5).color(TEXT_DIM));
                },
            );
        });
        for (index, label) in labels.iter().enumerate() {
            let val = &mut input.audio_effects.eq[index];
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                audio_vertical_fader(ui, val, -12.0..=12.0, fader_h, 30.0)
                    .on_hover_text(format!("{label} Hz: {val:+.1} dB"));
                ui.allocate_ui_with_layout(
                    Vec2::new(30.0, 14.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(*label).size(10.5).color(TEXT));
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(30.0, 14.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(format!("{:.0}", *val))
                                .size(9.5)
                                .color(TEXT_DIM),
                        );
                    },
                );
            });
        }
    });
}

fn input_audio_page_compressor(ui: &mut egui::Ui, input: &mut Input) {
    let slider_w = (ui.available_width() - 180.0).clamp(170.0, 260.0);
    let defaults = audio::Effects::default();
    ui.checkbox(
        &mut input.audio_effects.compressor_enabled,
        tr(ui, "Enable Compressor"),
    );
    ui.add_space(16.0);
    egui::Grid::new(("audio-comp-grid", input.id))
        .num_columns(2)
        .spacing([14.0, 16.0])
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.add_space(4.0);
                ui.strong(tr(ui, "Ratio"));
            });
            audio_tick_slider(
                ui,
                ui.id().with(("comp-ratio", input.id)),
                &mut input.audio_effects.comp_ratio,
                1.0..=20.0,
                defaults.comp_ratio,
                slider_w,
                |v| format!("{v:.0}:1"),
                None,
            );
            ui.end_row();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.add_space(4.0);
                ui.strong(tr(ui, "Threshold"));
            });
            audio_tick_slider(
                ui,
                ui.id().with(("comp-thresh", input.id)),
                &mut input.audio_effects.comp_threshold,
                -60.0..=0.0,
                defaults.comp_threshold,
                slider_w,
                |v| format!("{v:.0} dB"),
                None,
            );
            ui.end_row();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.strong(tr(ui, "Gain Reduction"));
            });
            ui.horizontal(|ui| {
                let gr_db = if input.audio_effects.compressor_enabled {
                    let peak_db = 20.0
                        * input.pre_fader_level[0]
                            .max(input.pre_fader_level[1])
                            .max(1e-6)
                            .log10();
                    let over = (peak_db - input.audio_effects.comp_threshold).max(0.0);
                    let ratio = input.audio_effects.comp_ratio.max(1.0);
                    over * (1.0 - 1.0 / ratio)
                } else {
                    0.0
                };
                let (bar, _) = ui.allocate_exact_size(Vec2::new(slider_w, 12.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(bar, 1.0, Color32::from_rgb(0x11, 0x13, 0x17));
                p.rect_stroke(
                    bar,
                    1.0,
                    Stroke::new(1.0_f32, AUDIO_CARD_BORDER),
                    egui::StrokeKind::Inside,
                );
                let frac = (gr_db / 24.0).clamp(0.0, 1.0);
                if frac > 0.001 {
                    let fill = egui::Rect::from_min_size(
                        bar.min,
                        Vec2::new(bar.width() * frac, bar.height()),
                    );
                    p.rect_filled(fill, 1.0, Color32::from_rgb(0xf5, 0x9e, 0x0b));
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{gr_db:.0} dB"))
                        .size(11.5)
                        .color(TEXT),
                );
            });
            ui.end_row();
        });
    ui.add_space(12.0);
    ui.label(
        RichText::new(tr(
            ui,
            "Use Gain on the General tab to raise the level after compression.",
        ))
        .size(11.0)
        .color(TEXT_DIM),
    );
}

fn input_audio_page_gate(ui: &mut egui::Ui, input: &mut Input) {
    let slider_w = (ui.available_width() - 180.0).clamp(170.0, 260.0);
    let default_thresh = audio::Effects::default().gate_threshold;
    ui.checkbox(
        &mut input.audio_effects.gate_enabled,
        tr(ui, "Enable Noise Gate"),
    );
    ui.add_space(16.0);
    egui::Grid::new(("audio-gate-grid", input.id))
        .num_columns(2)
        .spacing([14.0, 16.0])
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                ui.add_space(4.0);
                ui.strong(tr(ui, "Threshold"));
            });
            audio_tick_slider(
                ui,
                ui.id().with(("gate-thresh", input.id)),
                &mut input.audio_effects.gate_threshold,
                -90.0..=0.0,
                default_thresh,
                slider_w,
                |v| format!("{v:.0} dB"),
                None,
            );
            ui.end_row();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.strong(tr(ui, "Gate"));
            });
            ui.horizontal(|ui| {
                let peak_db = 20.0
                    * input.pre_fader_level[0]
                        .max(input.pre_fader_level[1])
                        .max(1e-6)
                        .log10();
                let open = input.audio_effects.gate_enabled
                    && peak_db >= input.audio_effects.gate_threshold;
                let (sq, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                ui.painter().rect_filled(
                    sq,
                    1.0,
                    if open {
                        AUDIO_GREEN
                    } else {
                        Color32::from_rgb(0x28, 0x2c, 0x34)
                    },
                );
                ui.label(
                    RichText::new(if open { tr(ui, "Open") } else { tr(ui, "Off") })
                        .size(11.5)
                        .color(if open { TEXT } else { TEXT_DIM }),
                );
            });
            ui.end_row();
        });
    ui.add_space(12.0);
    ui.label(
        RichText::new(tr(
            ui,
            "Audio below the threshold fades out quickly. Good for microphones that pick up the room.",
        ))
        .size(11.0)
        .color(TEXT_DIM),
    );
}

fn input_audio_page_channel_mixer(ui: &mut egui::Ui, input: &mut Input) {
    let fader_h = 200.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        let fx = &mut input.audio_effects;
        for (label, val) in [("1", &mut fx.gain_db), ("2", &mut fx.gain_right_db)] {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let (hdr, _) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::hover());
                ui.painter()
                    .rect_filled(hdr, 1.0, Color32::from_rgb(0x11, 0x13, 0x17));
                ui.painter().text(
                    hdr.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.5),
                    TEXT,
                );
                audio_vertical_fader(ui, val, -24.0..=24.0, fader_h, 36.0)
                    .on_hover_text(format!("Channel {label}: {val:+.1} dB (double-click: 0 dB)"));
                ui.allocate_ui_with_layout(
                    Vec2::new(36.0, 16.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(format!("{val:.1} dB")).size(10.5).color(TEXT));
                    },
                );
            });
        }
        ui.vertical(|ui| {
            ui.add_space(28.0);
            ui.label(
                RichText::new(tr(
                    ui,
                    "Level of each source channel before the Channel Matrix. Useful when two microphones share one stereo input.",
                ))
                .size(11.5)
                .color(TEXT_DIM),
            );
        });
    });
}

fn input_audio_page_channel_matrix(ui: &mut egui::Ui, input: &mut Input) {
    let fx = &mut input.audio_effects;
    // Interactive click grid matching the screenshot
    ui.add_space(4.0);
    egui::Grid::new(("audio-matrix-boxes", input.id))
        .spacing([2.0, 2.0])
        .show(ui, |ui| {
            ui.label("");
            for ch in ["1", "2"] {
                ui.allocate_ui_with_layout(
                    Vec2::new(40.0, 20.0),
                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.strong(ch);
                    },
                );
            }
            ui.end_row();
            for (row_idx, row_label) in ["Output L", "Output R"].iter().enumerate() {
                ui.allocate_ui_with_layout(
                    Vec2::new(72.0, 40.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(tr(ui, row_label)).size(12.0));
                        ui.add_space(8.0);
                    },
                );
                for col_idx in 0..2 {
                    let gain = &mut fx.matrix[row_idx][col_idx];
                    let active = gain.abs() > 0.01;
                    let fill = if active {
                        AUDIO_MATRIX_BLUE
                    } else {
                        Color32::from_rgb(0x20, 0x24, 0x2a)
                    };
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "Input {} → {} ({:.2} ×) · Click to toggle",
                            col_idx + 1,
                            row_label,
                            *gain
                        ));
                    let p = ui.painter();
                    p.rect_filled(rect, 0.0, fill);
                    p.rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(
                            1.0_f32,
                            if resp.hovered() {
                                AUDIO_GREEN
                            } else {
                                Color32::from_rgb(0x52, 0x58, 0x62)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if resp.clicked() {
                        *gain = if active { 0.0 } else { 1.0 };
                    }
                }
                ui.end_row();
            }
        });
    ui.add_space(12.0);
    ui.label(
        RichText::new(tr(
            ui,
            "Columns are source channels, rows are outputs. Click a box to connect or disconnect it.",
        ))
        .size(11.0)
        .color(TEXT_DIM),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(tr(
            ui,
            "Example, a mono microphone on the left channel: turn 1 to Output L and 1 to Output R on.",
        ))
        .size(11.0)
        .color(TEXT_DIM),
    );
    ui.add_space(14.0);
    egui::CollapsingHeader::new(tr(ui, "Advanced routing, presets & multi-channel matrix"))
        .id_salt(("audio-matrix-adv", input.id))
        .show(ui, |ui| {
            let route_id = ui.id().with(("matrix-destination", input.id));
            let mut route = ui.data(|data| data.get_temp::<usize>(route_id)).unwrap_or(0);
            egui::ComboBox::from_id_salt("matrix-destination")
                .selected_text(if route == 0 {
                    tr(ui, "Shared stereo mix")
                } else {
                    tr(ui, audio::DIRECT_ROUTES[route - 1])
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut route, 0, tr(ui, "Shared stereo mix"));
                    for (index, name) in audio::DIRECT_ROUTES.into_iter().enumerate() {
                        ui.selectable_value(&mut route, index + 1, tr(ui, name));
                    }
                });
            ui.data_mut(|data| data.insert_temp(route_id, route));
            if route > 0 {
                let matrix = &mut fx.direct_routes[route - 1];
                let mut enabled = matrix.is_some();
                if setting_toggle(ui, &mut enabled, "Direct channel routing").changed() {
                    *matrix = enabled.then(|| {
                        let mut unity = [[0.0; 16]; 2];
                        unity[0][0] = 1.0;
                        unity[1][1] = 1.0;
                        unity
                    });
                }
                ui.label(tr(ui, "Direct routes use capture channels before input effects. Enable the corresponding bus in Bus Mixer."));
                if let Some(matrix) = matrix {
                    egui::Grid::new("direct-matrix")
                        .spacing([16.0, 5.0])
                        .show(ui, |ui| {
                            for label in ["Input", "Left", "Right"] {
                                ui.strong(tr(ui, label));
                            }
                            ui.end_row();
                            for index in 0..usize::from(input.audio_channels.clamp(8, 16)) {
                                ui.label((index + 1).to_string());
                                for row in &mut *matrix {
                                    ui.add(
                                        egui::DragValue::new(&mut row[index])
                                            .range(-2.0..=2.0)
                                            .speed(0.01)
                                            .fixed_decimals(2)
                                            .suffix(" ×"),
                                    );
                                }
                                ui.end_row();
                            }
                        });
                }
                return;
            }
            let key = ui.id().with("matrix-preset-name");
            let mut name = ui
                .data(|data| data.get_temp::<String>(key))
                .unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(ui, "Preset"));
                egui::ComboBox::from_id_salt("matrix-preset")
                    .selected_text(if name.is_empty() { "—" } else { &name })
                    .show_ui(ui, |ui| {
                        for (label, matrix) in &fx.matrix_presets {
                            if ui.selectable_label(name == *label, label).clicked() {
                                name.clone_from(label);
                                fx.matrix = *matrix;
                            }
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(115.0)
                        .char_limit(48),
                );
                let label = name.trim();
                let existing = fx.matrix_presets.iter().position(|(name, _)| name == label);
                if ui
                    .add_enabled(
                        !label.is_empty()
                            && (existing.is_some() || fx.matrix_presets.len() < 32),
                        egui::Button::new(tr(ui, "Save preset")),
                    )
                    .clicked()
                {
                    if let Some(index) = existing {
                        fx.matrix_presets[index].1 = fx.matrix;
                    } else {
                        fx.matrix_presets.push((label.to_owned(), fx.matrix));
                    }
                }
                if let Some(index) = existing {
                    if ui.button(tr(ui, "Delete")).clicked() {
                        fx.matrix_presets.remove(index);
                        name.clear();
                    }
                }
            });
            ui.data_mut(|data| data.insert_temp(key, name));
            let matrix = &mut fx.matrix;
            egui::Grid::new("input-channel-matrix")
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.strong(tr(ui, "Output"));
                    ui.strong(tr(ui, "Input Left"));
                    ui.strong(tr(ui, "Input Right"));
                    ui.end_row();
                    for (row, name) in matrix.iter_mut().zip(["Left", "Right"]) {
                        ui.label(tr(ui, name));
                        for gain in row {
                            ui.add(
                                egui::DragValue::new(gain)
                                    .range(-2.0..=2.0)
                                    .speed(0.01)
                                    .fixed_decimals(2)
                                    .suffix(" ×"),
                            );
                        }
                        ui.end_row();
                    }
                });
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr(ui, "Reset")).clicked() {
                    *matrix = audio::Effects::default().matrix;
                }
                if ui.button(tr(ui, "Swap Left / Right")).clicked() {
                    *matrix = [[0.0, 1.0], [1.0, 0.0]];
                }
                if ui.button(tr(ui, "Mono mix")).clicked() {
                    *matrix = [[0.5, 0.5]; 2];
                }
            });
            if input.audio_channels > 2 || fx.extra_channels != [[0.0; 6]; 2] {
                ui.separator();
                ui.label(tr(ui, "Additional capture channels"));
                egui::Grid::new("extra-audio-channels")
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.strong(tr(ui, "Input"));
                        ui.strong(tr(ui, "Left"));
                        ui.strong(tr(ui, "Right"));
                        ui.end_row();
                        for index in 0..6 {
                            ui.label(format!("{}", index + 3));
                            for output in &mut fx.extra_channels {
                                ui.add(
                                    egui::DragValue::new(&mut output[index])
                                        .range(-2.0..=2.0)
                                        .speed(0.01)
                                        .fixed_decimals(2)
                                        .suffix(" ×"),
                                );
                            }
                            ui.end_row();
                        }
                    });
                if ui.button(tr(ui, "Reset additional channels")).clicked() {
                    fx.extra_channels = [[0.0; 6]; 2];
                }
            }
        });
}

/// The CLAP plug-in page of an input's Audio Settings.
fn input_audio_plugins(ui: &mut egui::Ui, input: &mut Input, registry: &mut clap::Registry) {
    ui.label(RichText::new("CLAP effect plug-ins process this input after the built-in effects, in the order listed. Plug-in windows are not hosted: edit their parameters here. A plug-in that adds latency delays this input against the picture.")
        .size(11.0).color(TEXT_DIM));
    ui.horizontal(|ui| {
        let scanning = registry.scan.is_some();
        if ui
            .add_enabled(
                !scanning,
                egui::Button::new(if scanning {
                    "Scanning…"
                } else {
                    "Scan for plug-ins"
                }),
            )
            .clicked()
        {
            registry.start_scan();
        }
        ui.label(
            RichText::new(format!("{} found", registry.catalog.len()))
                .size(11.0)
                .color(TEXT_DIM),
        );
        if !registry.scan_errors.is_empty() {
            ui.label(
                RichText::new(format!("{} files skipped", registry.scan_errors.len()))
                    .size(11.0)
                    .color(TEXT_DIM),
            )
            .on_hover_text(registry.scan_errors.join("\n"));
        }
    });
    let mut add = None;
    egui::ComboBox::from_id_salt(("clap-add", input.id))
        .selected_text("Add plug-in…")
        .width(280.0)
        .show_ui(ui, |ui| {
            for info in &registry.catalog {
                let label = if info.vendor.is_empty() {
                    info.name.clone()
                } else {
                    format!("{} — {}", info.name, info.vendor)
                };
                if ui.selectable_label(false, label).clicked() {
                    add = Some(info.clone());
                }
            }
        });
    if let Some(info) = add {
        let uid = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        input.plugins.push(clap::PluginSlot {
            uid,
            path: info.path,
            id: info.id,
            name: info.name,
            enabled: true,
            ..Default::default()
        });
    }
    let id = input.id;
    let (mut remove, mut up, mut down) = (None, None, None);
    let count = input.plugins.len();
    for (index, slot) in input.plugins.iter_mut().enumerate() {
        ui.separator();
        let key = (id, slot.uid);
        ui.horizontal(|ui| {
            ui.checkbox(&mut slot.enabled, "");
            ui.strong(&slot.name);
            if let Some(hosted) = registry.hosted.get(&key) {
                if hosted.latency > 0 {
                    ui.label(
                        RichText::new(format!(
                            "{:.1} ms latency",
                            clap::latency_ms(hosted.latency)
                        ))
                        .size(10.0)
                        .color(TEXT_DIM),
                    );
                }
            }
            if ui.add_enabled(index > 0, egui::Button::new("Up")).clicked() {
                up = Some(index);
            }
            if ui
                .add_enabled(index + 1 < count, egui::Button::new("Down"))
                .clicked()
            {
                down = Some(index);
            }
            if ui.button("Remove").clicked() {
                remove = Some(index);
            }
        });
        if let Some(error) = registry.failures.get(&key).cloned() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(error)
                        .size(11.0)
                        .color(Color32::from_rgb(0xff, 0x80, 0x60)),
                );
                if ui.small_button("Retry").clicked() {
                    registry.failures.remove(&key);
                }
            });
        }
        let Some(hosted) = registry.hosted.get_mut(&key) else {
            continue;
        };
        let mut changed = Vec::new();
        egui::CollapsingHeader::new("Parameters")
            .id_salt(("clap-params", id, slot.uid))
            .show(ui, |ui| {
                if hosted.params.is_empty() {
                    ui.label("This plug-in exposes no parameters.");
                }
                for param in &mut hosted.params {
                    ui.horizontal(|ui| {
                        ui.label(&param.name);
                        let mut value = param.value;
                        let response = if param.stepped {
                            ui.add_enabled(
                                !param.read_only,
                                egui::DragValue::new(&mut value)
                                    .range(param.min..=param.max)
                                    .speed(1.0)
                                    .fixed_decimals(0),
                            )
                        } else {
                            ui.add_enabled(
                                !param.read_only,
                                egui::Slider::new(&mut value, param.min..=param.max)
                                    .show_value(false),
                            )
                        };
                        if response.changed() {
                            param.value = value;
                            changed.push((param.id, value));
                        }
                        ui.label(RichText::new(&param.text).size(10.0).color(TEXT_DIM));
                    });
                }
            });
        for (param, value) in changed {
            hosted.set_param(param, value);
            slot.params.retain(|(other, _)| *other != param);
            slot.params.push((param, value));
            hosted
                .requests
                .rescan
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    if let Some(index) = remove {
        input.plugins.remove(index);
    }
    if let Some(index) = up {
        input.plugins.swap(index, index - 1);
    }
    if let Some(index) = down {
        input.plugins.swap(index, index + 1);
    }
}

#[allow(dead_code)]
pub(crate) fn input_audio_eq(ui: &mut egui::Ui, inp: &mut Input) {
    setting_toggle(ui, &mut inp.audio_effects.eq_enabled, "Enable EQ");
    eq_graph(ui, &mut inp.audio_effects.eq);
    egui::Grid::new(("eq-bands", inp.id))
        .num_columns(4)
        .spacing([8.0, 2.0])
        .show(ui, |ui| {
            for (index, frequency) in dsp::EQ_BANDS.into_iter().enumerate() {
                ui.label(
                    RichText::new(format!("{frequency:.0}"))
                        .size(9.0)
                        .color(TEXT_DIM),
                );
                ui.add(
                    egui::DragValue::new(&mut inp.audio_effects.eq[index])
                        .range(-18.0..=18.0)
                        .speed(0.2)
                        .prefix("")
                        .suffix(" dB"),
                );
                if index % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    if ui.button("Reset EQ").clicked() {
        inp.audio_effects.eq = audio::Effects::default().eq;
    }
}

/// Tally Lights: the input's own tally colour, plus the original's notes.
pub(crate) fn input_tally(ui: &mut egui::Ui, inp: &mut Input, number: usize) {
    ui.horizontal(|ui| {
        ui.label(tr(ui, "Tally Number:"));
        let mut custom_num = inp.tally_number > 0;
        if ui.checkbox(&mut custom_num, tr(ui, "Override")).changed() {
            inp.tally_number = if custom_num {
                number.min(127) as u16
            } else {
                0
            };
        }
        if custom_num {
            let mut val = inp.tally_number.max(1);
            if ui
                .add(egui::DragValue::new(&mut val).range(1..=127))
                .changed()
            {
                inp.tally_number = val;
            }
        } else {
            ui.label(RichText::new(format!("{number} (auto)")).color(TEXT_DIM));
        }
    });
    ui.label(
        RichText::new("The tally colour is used by Tally Lights and the Web Controller.")
            .size(11.0)
            .color(TEXT_DIM),
    );
    let mut custom = inp.tally_colour.is_some();
    let mut colour = inp.tally_colour.unwrap_or([0xff, 0x9a, 0x1a]);
    if setting_toggle(ui, &mut custom, "Use a custom tally colour").changed() {
        inp.tally_colour = custom.then_some(colour);
    }
    ui.horizontal(|ui| {
        ui.add_enabled_ui(custom, |ui| {
            if ui.color_edit_button_srgb(&mut colour).changed() {
                inp.tally_colour = Some(colour);
            }
            ui.label(tr(ui, "Colour"));
        });
    });
    ui.add_space(6.0);
    ui.label(
        RichText::new(
            "For information on other Tally Light options, see the Tally Lights tab in Settings.",
        )
        .size(11.0)
        .color(TEXT_DIM),
    );
    ui.label(RichText::new("Arduino Tally Lights").strong());
    ui.label(
        RichText::new(
            "Serial tally data is sent on the COM port chosen under Settings > Tally Lights.",
        )
        .size(11.0)
        .color(TEXT_DIM),
    );
}

/// Advanced: video Delay, Flatten Layers, Mouse Click Action and the input's identity.
pub(crate) fn input_advanced(ui: &mut egui::Ui, inp: &mut Input, number: usize) {
    ui.label(RichText::new(format!("Input {number} - ID {}", inp.id)));
    ui.horizontal(|ui| {
        ui.label("Delay");
        ui.add(
            egui::DragValue::new(&mut inp.delay_frames)
                .range(0..=300)
                .suffix(" frames"),
        );
        if ui.button("Apply").clicked() {
            inp.restart_req = true;
        }
    });
    ui.label(
        RichText::new("Applied when the input restarts.")
            .size(10.0)
            .color(TEXT_DIM),
    );
    ui.separator();
    ui.label(RichText::new("Filters: None").color(TEXT_DIM));
}

/// Zoom, Pan X/Y and Crop X1/Y1/X2/Y2 with Reset buttons (frmInputSettings Position page).
pub(crate) fn position_editor(ui: &mut egui::Ui, salt: &str, p: &mut Position) {
    egui::Grid::new(("posgrid", salt))
        .num_columns(3)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            let row = |ui: &mut egui::Ui,
                       name: &str,
                       v: &mut f32,
                       range: std::ops::RangeInclusive<f32>,
                       reset: f32| {
                ui.label(name);
                ui.add(egui::Slider::new(v, range).step_by(0.01).fixed_decimals(2));
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    *v = reset;
                }
                ui.end_row();
            };
            // Zoom and Pan use the original's integer trackbars (ozzzzzq): zoom −3990…4000 with
            // /4000 below the centre and /1000 above, pan ±2000 / 1000.
            let track = |ui: &mut egui::Ui,
                         name: &str,
                         v: &mut f32,
                         range: (i32, i32),
                         to: fn(f32) -> i32,
                         from: fn(i32) -> f32,
                         reset: f32| {
                ui.label(name);
                let mut t = to(*v);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Slider::new(&mut t, range.0..=range.1).show_value(false))
                        .changed()
                    {
                        *v = from(t);
                    }
                    let mut shown = *v;
                    if ui
                        .add(
                            egui::DragValue::new(&mut shown)
                                .speed(0.01)
                                .fixed_decimals(3),
                        )
                        .changed()
                    {
                        *v = from(to(shown));
                    }
                });
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    *v = reset;
                }
                ui.end_row();
            };
            track(
                ui,
                "Zoom:",
                &mut p.zoom,
                crate::model::ZOOM_SLIDER,
                crate::model::zoom_to_slider,
                crate::model::zoom_from_slider,
                1.0,
            );
            track(
                ui,
                "Pan X:",
                &mut p.pan_x,
                crate::model::PAN_SLIDER,
                crate::model::pan_to_slider,
                crate::model::pan_from_slider,
                0.0,
            );
            track(
                ui,
                "Pan Y:",
                &mut p.pan_y,
                crate::model::PAN_SLIDER,
                crate::model::pan_to_slider,
                crate::model::pan_from_slider,
                0.0,
            );
            row(ui, "Crop X1:", &mut p.crop[0], 0.0..=1.0, 0.0);
            row(ui, "Crop Y1:", &mut p.crop[1], 0.0..=1.0, 0.0);
            row(ui, "Crop X2:", &mut p.crop[2], 0.0..=1.0, 1.0);
            row(ui, "Crop Y2:", &mut p.crop[3], 0.0..=1.0, 1.0);
        });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Quick:").size(11.0).color(TEXT_DIM));
        for (name, z, x, y) in [
            ("Full", 1.0, 0.0, 0.0),
            ("Top left", 0.5, -0.5, 0.5),
            ("Top right", 0.5, 0.5, 0.5),
            ("Bottom left", 0.5, -0.5, -0.5),
            ("Bottom right", 0.5, 0.5, -0.5),
            ("Picture-in-picture", 0.3, 0.6, -0.6),
        ] {
            if ui.small_button(name).clicked() {
                p.zoom = z;
                p.pan_x = x;
                p.pan_y = y;
            }
        }
    });
}

/// The 10 layers of an input plus the Layer Designer: a live preview where the selected layer
/// can be moved (drag), scaled (corner handle or wheel), cropped (edge handles) and given a
/// border, like the original's LayerToolbar + LayerDesigner (Position / Cropping / Border).
fn draw_arrow_icon(p: &egui::Painter, rect: egui::Rect, up: bool, color: Color32) {
    let c = rect.center();
    let dx = 4.2_f32;
    let dy = 2.8_f32;
    let pts = if up {
        vec![
            egui::pos2(c.x, c.y - dy),
            egui::pos2(c.x - dx, c.y + dy),
            egui::pos2(c.x + dx, c.y + dy),
        ]
    } else {
        vec![
            egui::pos2(c.x - dx, c.y - dy),
            egui::pos2(c.x + dx, c.y - dy),
            egui::pos2(c.x, c.y + dy),
        ]
    };
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub(crate) fn layers_editor(
    ui: &mut egui::Ui,
    inp: &mut Input,
    others: &[(usize, u32, String)],
    all: &[Input],
    t: f64,
) {
    let sel_id = egui::Id::new(("layer-sel", inp.id));
    let mode_id = egui::Id::new(("layer-mode", inp.id));
    let drag_id = egui::Id::new(("layer-drag", inp.id));
    let reorder_id = egui::Id::new(("layer-reorder-src", inp.id));
    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0).min(LAYERS - 1);
    let mut mode: u8 = ui
        .data(|d| d.get_temp(mode_id))
        .or_else(|| {
            std::env::var("LIVEMIX_LAYER_MODE")
                .ok()
                .and_then(|value| value.parse().ok())
        })
        .unwrap_or(0)
        .min(2);

    let vis = ui.visuals().clone();
    let card_bg = vis.extreme_bg_color.gamma_multiply(0.85);
    let hover_bg = vis.widgets.hovered.bg_fill;
    let border = vis.widgets.noninteractive.bg_stroke.color;
    let accent = vis.selection.stroke.color;
    let accent_fill = vis.selection.bg_fill;
    let cr = vis.widgets.inactive.corner_radius;
    let green = Color32::from_rgb(0x10, 0xb9, 0x81);
    let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);

    // 1. TOP: Live Preview (left) + Position / Crop / Border inspector (right)
    let has_sel = inp.layers[sel].input.is_some() && inp.layers[sel].on;
    let total_w = ui.available_width();
    let inspector_w = 270.0_f32;
    let gap = 10.0_f32;
    let preview_w = (total_w - inspector_w - gap).clamp(240.0, 460.0);
    let preview_h = preview_w * 9.0 / 16.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(preview_w, preview_h),
            if has_sel {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        let p = ui.painter_at(rect);
        render::checker(&p, rect);
        render::draw_source(&p.with_clip_rect(rect), rect, inp, 1.0, t, all);
        p.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0_f32, Color32::from_gray(70)),
            egui::StrokeKind::Inside,
        );
        if has_sel {
            let l = inp.layers[sel];
            let lr = render::place_rect(rect, &l.place);
            let cr_rect = render::crop_rect(lr, &l.place);
            let sel_accent = Color32::from_rgb(0x50, 0x9a, 0xe0);
            p.rect_stroke(
                cr_rect,
                0.0,
                Stroke::new(1.5_f32, sel_accent),
                egui::StrokeKind::Outside,
            );
            if mode == 1 {
                for (x, y) in [
                    (cr_rect.left(), cr_rect.top()),
                    (cr_rect.right(), cr_rect.top()),
                    (cr_rect.left(), cr_rect.bottom()),
                    (cr_rect.right(), cr_rect.bottom()),
                ] {
                    p.circle_filled(egui::pos2(x, y), 3.5, sel_accent);
                }
            } else {
                let h = egui::Rect::from_center_size(cr_rect.right_bottom(), Vec2::splat(9.0));
                p.rect_filled(h, 1.0, sel_accent);
            }
            let mut drag: u8 = ui.data(|d| d.get_temp(drag_id)).unwrap_or(0);
            if resp.drag_started() {
                drag = 0;
                if let Some(pos) = resp.interact_pointer_pos() {
                    if mode == 1 {
                        let x1 = lr.left() + l.place.crop[0] * lr.width();
                        let x2 = lr.left() + l.place.crop[2] * lr.width();
                        let y1 = lr.top() + l.place.crop[1] * lr.height();
                        let y2 = lr.top() + l.place.crop[3] * lr.height();
                        let near = |a: f32, b: f32| (a - b).abs() < 12.0;
                        drag = if near(pos.x, x1) {
                            1
                        } else if near(pos.x, x2) {
                            2
                        } else if near(pos.y, y1) {
                            3
                        } else if near(pos.y, y2) {
                            4
                        } else {
                            0
                        };
                    } else if (pos - cr_rect.right_bottom()).length() < 16.0 {
                        drag = 5;
                    }
                }
                ui.data_mut(|d| d.insert_temp(drag_id, drag));
            }
            if resp.dragged() {
                let pointer = resp.interact_pointer_pos();
                let delta = resp.drag_delta();
                let l = &mut inp.layers[sel];
                if mode == 1 {
                    if let Some(pos) = pointer {
                        let nx = ((pos.x - lr.left()) / lr.width().max(1.0)).clamp(0.0, 1.0);
                        let ny = ((pos.y - lr.top()) / lr.height().max(1.0)).clamp(0.0, 1.0);
                        match drag {
                            1 => l.place.crop[0] = nx.min(l.place.crop[2]),
                            2 => l.place.crop[2] = nx.max(l.place.crop[0]),
                            3 => l.place.crop[1] = ny.min(l.place.crop[3]),
                            4 => l.place.crop[3] = ny.max(l.place.crop[1]),
                            _ => {}
                        }
                    }
                } else if drag == 5 {
                    if let Some(pos) = pointer {
                        let old = render::place_rect(rect, &l.place);
                        let dx = (pos.x - old.center().x).abs() * 2.0 / rect.width().max(1.0);
                        let dy = (pos.y - old.center().y).abs() * 2.0 / rect.height().max(1.0);
                        let zoom = dx.max(dy).clamp(0.05, 4.0);
                        let size = rect.size() * zoom;
                        let center = old.min + size / 2.0;
                        l.place.zoom = zoom;
                        l.place.pan_x = 2.0 * (center.x - rect.center().x) / rect.width().max(1.0);
                        l.place.pan_y =
                            -2.0 * (center.y - rect.center().y) / rect.height().max(1.0);
                    }
                } else {
                    l.place.pan_x =
                        (l.place.pan_x + 2.0 * delta.x / rect.width().max(1.0)).clamp(-4.0, 4.0);
                    l.place.pan_y =
                        (l.place.pan_y - 2.0 * delta.y / rect.height().max(1.0)).clamp(-4.0, 4.0);
                }
            }
            if resp.hovered() && mode != 1 {
                let scroll = ui.input_mut(|i| {
                    let scroll = i.smooth_scroll_delta.y;
                    i.smooth_scroll_delta.y = 0.0;
                    scroll
                });
                if scroll.abs() > 0.1 {
                    let l = &mut inp.layers[sel];
                    l.place.zoom = (l.place.zoom * (1.0 + scroll * 0.002)).clamp(0.05, 4.0);
                }
            }
        }
        ui.allocate_ui_with_layout(
            Vec2::new(inspector_w, preview_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(cr)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width((inspector_w - 22.0).max(200.0));
                        ui.set_height((preview_h - 22.0).max(120.0));
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("Layer {}", sel + 1)).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.selectable_value(&mut mode, 2, "Border");
                                        ui.selectable_value(&mut mode, 1, "Crop");
                                        ui.selectable_value(&mut mode, 0, tr(ui, "Position"));
                                    },
                                );
                            });
                            ui.separator();
                            if !has_sel {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "Select an active layer below to edit Position, Crop, or Border.",
                                    )
                                    .size(11.0)
                                    .color(TEXT_DIM),
                                );
                                return;
                            }
                            let l = &mut inp.layers[sel];
                            match mode {
                                1 => {
                                    egui::Grid::new(("layer-crop", inp.id, sel))
                                        .num_columns(2)
                                        .spacing([8.0, 5.0])
                                        .show(ui, |ui| {
                                            for (label, index) in [
                                                ("Left", 0usize),
                                                ("Top", 1),
                                                ("Right", 2),
                                                ("Bottom", 3),
                                            ] {
                                                ui.label(label);
                                                let mut percent = l.place.crop[index] * 100.0;
                                                if ui
                                                    .add(
                                                        egui::DragValue::new(&mut percent)
                                                            .range(0.0..=100.0)
                                                            .speed(0.2)
                                                            .suffix(" %"),
                                                    )
                                                    .changed()
                                                {
                                                    l.place.crop[index] =
                                                        (percent / 100.0).clamp(0.0, 1.0);
                                                }
                                                ui.end_row();
                                            }
                                        });
                                    ui.add_space(4.0);
                                    if ui.button("Reset crop").clicked() {
                                        l.place.crop = [0.0, 0.0, 1.0, 1.0];
                                    }
                                }
                                2 => {
                                    setting_toggle(ui, &mut l.border, "Enable Border");
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(tr(ui, "Colour"));
                                        ui.color_edit_button_srgb(&mut l.border_colour);
                                    });
                                    ui.label("Width");
                                    let mut percent = l.border_width * 100.0;
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut percent, 0.0..=15.0)
                                                .suffix(" %"),
                                        )
                                        .changed()
                                    {
                                        l.border_width = percent / 100.0;
                                    }
                                }
                                _ => {
                                    let mut x = (0.5 + l.place.pan_x / 2.0) * 1920.0;
                                    let mut y = (0.5 - l.place.pan_y / 2.0) * 1080.0;
                                    let mut w = l.place.zoom * 1920.0;
                                    let mut h = l.place.zoom * 1080.0;
                                    egui::Grid::new(("layer-pos", inp.id, sel))
                                        .num_columns(4)
                                        .spacing([6.0, 5.0])
                                        .show(ui, |ui| {
                                            ui.label("X");
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut x)
                                                        .range(-1920.0..=3840.0)
                                                        .speed(1.0)
                                                        .suffix(" px"),
                                                )
                                                .changed()
                                            {
                                                l.place.pan_x = 2.0 * x / 1920.0 - 1.0;
                                            }
                                            ui.label("Y");
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut y)
                                                        .range(-1080.0..=2160.0)
                                                        .speed(1.0)
                                                        .suffix(" px"),
                                                )
                                                .changed()
                                            {
                                                l.place.pan_y = 1.0 - 2.0 * y / 1080.0;
                                            }
                                            ui.end_row();
                                            ui.label("W");
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut w)
                                                        .range(1.0..=7680.0)
                                                        .speed(1.0)
                                                        .suffix(" px"),
                                                )
                                                .changed()
                                            {
                                                l.place.zoom = (w / 1920.0).clamp(0.05, 4.0);
                                            }
                                            ui.label("H");
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut h)
                                                        .range(1.0..=4320.0)
                                                        .speed(1.0)
                                                        .suffix(" px"),
                                                )
                                                .changed()
                                            {
                                                l.place.zoom = (h / 1920.0).clamp(0.05, 4.0);
                                            }
                                            ui.end_row();
                                        });
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("Align").size(10.0).color(TEXT_DIM));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                                        for (name, px, py) in [
                                            ("TL", -1.0f32, 1.0f32),
                                            ("T", 0.0, 1.0),
                                            ("TR", 1.0, 1.0),
                                            ("L", -1.0, 0.0),
                                            ("C", 0.0, 0.0),
                                            ("R", 1.0, 0.0),
                                            ("BL", -1.0, -1.0),
                                            ("B", 0.0, -1.0),
                                            ("BR", 1.0, -1.0),
                                        ] {
                                            if ui.small_button(name).clicked() {
                                                l.place.pan_x = px * (1.0 - l.place.zoom);
                                                l.place.pan_y = py * (1.0 - l.place.zoom);
                                            }
                                        }
                                        if ui.small_button("Full").clicked() {
                                            l.place = Position::default();
                                        }
                                    });
                                }
                            }
                        });
                    });
            },
        );
    });
    ui.data_mut(|d| d.insert_temp(mode_id, mode));
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    let active_count = inp
        .layers
        .iter()
        .filter(|l| l.input.is_some() && l.on)
        .count();
    let assigned_count = inp.layers.iter().filter(|l| l.input.is_some()).count();

    ui.horizontal(|ui| {
        ui.label(RichText::new("LAYERS").strong().size(11.0).color(TEXT_DIM));
        ui.label(
            RichText::new(format!(
                "{active_count} active · {assigned_count}/{LAYERS} used"
            ))
            .size(11.0)
            .color(TEXT_DIM),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(empty_idx) = inp.layers.iter().position(|l| l.input.is_none()) {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ Add")
                                .strong()
                                .size(11.0)
                                .color(Color32::WHITE),
                        )
                        .fill(accent_fill)
                        .stroke(Stroke::new(1.0_f32, accent))
                        .corner_radius(cr),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Select the next empty layer slot")
                    .clicked()
                {
                    sel = empty_idx;
                }
            }
        });
    });
    ui.label(
        RichText::new(
            "Top row renders in front (L10 front, L1 back). Drag the left grip or use the Up/Down arrows.",
        )
        .size(10.5)
        .color(TEXT_DIM),
    );
    ui.add_space(4.0);

    let mut dragging_src: Option<usize> = ui.data(|d| d.get_temp(reorder_id));
    let mut drop_target: Option<usize> = None;
    let mut swap_req: Option<(usize, usize)> = None;
    let pointer_y = ui.input(|i| i.pointer.interact_pos()).map(|p| p.y);
    let pointer_released = ui.input(|i| i.pointer.any_released());

    egui::ScrollArea::vertical()
        .max_height(210.0)
        .id_salt(("layer-list", inp.id))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // Render front-to-back (Layer 10 at top, Layer 1 at bottom).
            for k in (0..LAYERS).rev() {
                let is_sel = sel == k;
                let has_src = inp.layers[k].input.is_some();
                let is_on = has_src && inp.layers[k].on;
                let is_dragged = dragging_src == Some(k);
                let row_fill = if is_dragged {
                    hover_bg
                } else if is_sel {
                    accent_fill
                } else {
                    card_bg
                };
                let row_stroke = if is_sel || is_dragged {
                    Stroke::new(1.2_f32, accent)
                } else {
                    Stroke::new(1.0_f32, border)
                };
                let mut clear_clicked = false;
                let frame_resp = egui::Frame::new()
                    .fill(row_fill)
                    .stroke(row_stroke)
                    .corner_radius(cr)
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            // Drag handle
                            let (handle_r, handle_resp) = ui.allocate_exact_size(
                                Vec2::new(16.0, 22.0),
                                Sense::click_and_drag(),
                            );
                            let h_col = if handle_resp.hovered() || is_dragged {
                                Color32::WHITE
                            } else {
                                TEXT_DIM
                            };
                            for ry in [-5.0_f32, 0.0, 5.0] {
                                for rx in [-2.5_f32, 2.5] {
                                    ui.painter().circle_filled(
                                        handle_r.center() + Vec2::new(rx, ry),
                                        1.3,
                                        h_col,
                                    );
                                }
                            }
                            let handle_resp = handle_resp
                                .on_hover_cursor(if is_dragged {
                                    egui::CursorIcon::Grabbing
                                } else {
                                    egui::CursorIcon::Grab
                                })
                                .on_hover_text("Drag to reorder layer");
                            if handle_resp.drag_started() {
                                dragging_src = Some(k);
                                sel = k;
                            }

                            // Status dot
                            let (dot_r, _) =
                                ui.allocate_exact_size(Vec2::new(8.0, 22.0), Sense::hover());
                            let dot_col = if is_on {
                                green
                            } else if has_src {
                                amber
                            } else {
                                Color32::from_gray(85)
                            };
                            ui.painter().circle_filled(dot_r.center(), 3.2, dot_col);

                            // Layer number select button
                            if ui
                                .selectable_label(
                                    is_sel,
                                    RichText::new(format!("L{}", k + 1)).strong().size(11.5),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!("Edit Layer {}", k + 1))
                                .clicked()
                            {
                                sel = k;
                            }

                            // Source picker
                            let l = &mut inp.layers[k];
                            let cur = l
                                .input
                                .and_then(|id| others.iter().find(|o| o.1 == id))
                                .map(|o| format!("{} {}", o.0, o.2))
                                .unwrap_or_else(|| "Empty".into());
                            let combo_w = (ui.available_width() - 122.0).clamp(90.0, 220.0);
                            egui::ComboBox::from_id_salt(("layer-in", inp.id, k))
                                .width(combo_w)
                                .selected_text(cur)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(l.input.is_none(), "Empty").clicked() {
                                        l.input = None;
                                        l.on = false;
                                    }
                                    for (n, oid, title) in others {
                                        if ui
                                            .selectable_label(
                                                l.input == Some(*oid),
                                                format!("{n} {title}"),
                                            )
                                            .clicked()
                                        {
                                            l.input = Some(*oid);
                                            l.on = true;
                                            sel = k;
                                        }
                                    }
                                });

                            // Right-aligned action controls: On/Off, Up, Down, Clear
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if has_src
                                        && ui
                                            .add_sized(
                                                [20.0, 20.0],
                                                egui::Button::new(RichText::new("×").size(12.0))
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .on_hover_text("Clear layer")
                                            .clicked()
                                    {
                                        clear_clicked = true;
                                    }
                                    let can_down = k > 0;
                                    let down_resp = ui
                                        .add_enabled(
                                            can_down,
                                            egui::Button::new("")
                                                .min_size(Vec2::new(22.0, 20.0))
                                                .corner_radius(cr),
                                        )
                                        .on_hover_text("Move down (send backward)");
                                    draw_arrow_icon(
                                        ui.painter(),
                                        down_resp.rect,
                                        false,
                                        if can_down {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_gray(95)
                                        },
                                    );
                                    if can_down
                                        && down_resp
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                    {
                                        swap_req = Some((k, k - 1));
                                    }
                                    let can_up = k + 1 < LAYERS;
                                    let up_resp = ui
                                        .add_enabled(
                                            can_up,
                                            egui::Button::new("")
                                                .min_size(Vec2::new(22.0, 20.0))
                                                .corner_radius(cr),
                                        )
                                        .on_hover_text("Move up (bring forward)");
                                    draw_arrow_icon(
                                        ui.painter(),
                                        up_resp.rect,
                                        true,
                                        if can_up {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_gray(95)
                                        },
                                    );
                                    if can_up
                                        && up_resp
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                    {
                                        swap_req = Some((k, k + 1));
                                    }
                                    let toggle_btn = ui
                                        .add_enabled(
                                            has_src,
                                            egui::Button::new(
                                                RichText::new(if !has_src {
                                                    "-"
                                                } else if is_on {
                                                    "On"
                                                } else {
                                                    "Off"
                                                })
                                                .strong()
                                                .size(10.0)
                                                .color(if is_on {
                                                    Color32::WHITE
                                                } else {
                                                    TEXT_DIM
                                                }),
                                            )
                                            .fill(if is_on {
                                                Color32::from_rgb(0x16, 0xa3, 0x4a)
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if is_on {
                                                    Color32::from_rgb(0x4a, 0xde, 0x80)
                                                } else {
                                                    border
                                                },
                                            ))
                                            .min_size(Vec2::new(32.0, 20.0))
                                            .corner_radius(cr),
                                        )
                                        .on_hover_text(if has_src {
                                            "Toggle layer visibility"
                                        } else {
                                            "Assign a source first"
                                        });
                                    if has_src
                                        && toggle_btn
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                    {
                                        l.on = !l.on;
                                    }
                                },
                            );
                        });
                    })
                    .response;

                if clear_clicked {
                    inp.layers[k].input = None;
                    inp.layers[k].on = false;
                }

                if let (Some(src), Some(py)) = (dragging_src, pointer_y) {
                    if py >= frame_resp.rect.top() && py <= frame_resp.rect.bottom() && src != k {
                        drop_target = Some(k);
                        let line_y = if k > src {
                            frame_resp.rect.top() - 2.0
                        } else {
                            frame_resp.rect.bottom() + 2.0
                        };
                        ui.painter().line_segment(
                            [
                                egui::pos2(frame_resp.rect.left(), line_y),
                                egui::pos2(frame_resp.rect.right(), line_y),
                            ],
                            Stroke::new(2.5_f32, accent),
                        );
                    }
                }
            }
        });

    if let Some((from, to)) = swap_req {
        inp.layers.swap(from, to);
        sel = to;
    }
    if pointer_released {
        if let (Some(src), Some(dst)) = (dragging_src.take(), drop_target) {
            if src != dst && src < LAYERS && dst < LAYERS {
                let mut order: Vec<_> = inp.layers.to_vec();
                let item = order.remove(src);
                order.insert(dst, item);
                for (slot, val) in inp.layers.iter_mut().zip(order) {
                    *slot = val;
                }
                sel = dst;
            }
        }
        dragging_src = None;
    }
    ui.data_mut(|d| {
        if let Some(src) = dragging_src {
            d.insert_temp(reorder_id, src);
        } else {
            d.remove::<usize>(reorder_id);
        }
        d.insert_temp(sel_id, sel);
    });
}

pub(crate) fn file_decoder(settings: &Settings, path: &str) -> (media::Source, String) {
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str());
    let ffmpeg = cfg!(target_os = "macos")
        || settings.ffmpeg_all_files
        || extension.is_some_and(|extension| {
            settings
                .ffmpeg_extensions
                .split([',', ';', ' '])
                .any(|item| {
                    extension.eq_ignore_ascii_case(item.trim().trim_start_matches(['*', '.']))
                })
        });
    #[cfg(windows)]
    if !ffmpeg && settings.directshow.enabled {
        let config = serde_json::to_string(&settings.directshow).unwrap_or_default();
        let deinterlace = settings.decoder_deinterlace;
        return (
            media::Source::DirectShowFile(
                path.into(),
                settings.directshow.clone(),
                deinterlace,
                settings.ffmpeg_hardware,
            ),
            format!(
                "directshow:{deinterlace}:{}:{config}:{path}",
                settings.ffmpeg_hardware
            ),
        );
    }
    if ffmpeg {
        let deinterlace = settings.decoder_deinterlace;
        (
            media::Source::FfmpegFile(path.to_owned(), deinterlace, settings.ffmpeg_hardware),
            format!("ffmpeg:{deinterlace}:{}:{path}", settings.ffmpeg_hardware),
        )
    } else {
        #[cfg(windows)]
        {
            let deinterlace = settings.decoder_deinterlace;
            (
                media::Source::AutoFile(path.to_owned(), deinterlace, settings.ffmpeg_hardware),
                format!("auto:{deinterlace}:{}:{path}", settings.ffmpeg_hardware),
            )
        }
        #[cfg(not(windows))]
        (media::Source::File(path.to_owned()), path.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_tile_fits_allocated_bounds_across_all_themes() {
        for theme in InterfaceTheme::ALL {
            for (input_w, input_h) in [(160.0, 120.0), (208.0, 156.0)] {
                let mut switcher = Switcher::demo();
                switcher.cfg.theme = theme;
                switcher.cfg.input_w = input_w;
                switcher.cfg.input_h = input_h;
                let pres_id = switcher.inputs.iter().map(|i| i.id).max().unwrap_or(0) + 1;
                let mut pres = Input::new(
                    pres_id,
                    "Deck",
                    Kind::Presentation {
                        path: "deck.pdf".into(),
                    },
                );
                pres.duration = 50.0;
                switcher.inputs.push(pres);

                let ctx = egui::Context::default();
                apply_style(&ctx, theme);
                let (tile_w, tile_h) = tile_size(&switcher);
                let mut measured = Vec::new();
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1024.0, 600.0),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let ids: Vec<(u32, usize)> = switcher
                            .inputs
                            .iter()
                            .enumerate()
                            .map(|(idx, inp)| (inp.id, idx + 1))
                            .collect();
                        for (i, (id, number)) in ids.into_iter().enumerate() {
                            let r = egui::Rect::from_min_size(
                                egui::pos2(i as f32 * (tile_w + 4.0), 0.0),
                                Vec2::new(tile_w, tile_h),
                            );
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(r)
                                    .layout(egui::Layout::top_down(egui::Align::Min))
                                    .id_salt(("test-tile", theme.label(), id)),
                            );
                            tile(&mut child, &mut switcher, id, number, 0.0);
                            measured.push((id, r, child.min_rect()));
                        }
                    });
                });

                for (id, allocated, actual) in measured {
                    assert!(
                        actual.bottom() <= allocated.bottom() + 0.5,
                        "theme={} size={}x{} input={id}: tile overflowed bottom ({:.1} > {:.1})",
                        theme.label(),
                        input_w,
                        input_h,
                        actual.bottom(),
                        allocated.bottom(),
                    );
                    assert!(
                        actual.right() <= allocated.right() + 0.5,
                        "theme={} size={}x{} input={id}: tile overflowed right ({:.1} > {:.1})",
                        theme.label(),
                        input_w,
                        input_h,
                        actual.right(),
                        allocated.right(),
                    );
                }
            }
        }
    }
}
