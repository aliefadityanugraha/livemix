//! Manage Categories dialog: labelled input category tabs with color swatches,
//! automatic Kind/Type and Name Contains filters, tooltips, reorder, and live preview.
use crate::*;

const PALETTE: &[[u8; 3]] = &[
    [0xe0, 0x52, 0x45], // red
    [0xe0, 0x7a, 0x35], // orange
    [0xe0, 0xa1, 0x2c], // amber
    [0xdc, 0xb8, 0x35], // yellow
    [0x8f, 0xc3, 0x3a], // lime
    [0x4f, 0xb8, 0x5d], // green
    [0x3c, 0xa8, 0x7b], // emerald
    [0x53, 0xac, 0x9f], // teal
    [0x50, 0xa7, 0xc2], // cyan
    [0x4a, 0x98, 0xde], // sky
    [0x4b, 0x7b, 0xec], // blue
    [0x67, 0x67, 0xe8], // indigo
    [0x8a, 0x5c, 0xe6], // violet
    [0xab, 0x56, 0xe0], // purple
    [0xc9, 0x4b, 0xd8], // magenta
    [0xd8, 0x4f, 0x89], // pink
    [0x3c, 0x48, 0x58], // slate
    [0x2f, 0x73, 0xbf], // cobalt
];

#[derive(Clone)]
struct DraftState {
    items: Vec<InputCategory>,
    selected: usize,
    hex_buf: String,
    dirty: bool,
}

fn parse_hex_rgb(text: &str) -> Option<[u8; 3]> {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

fn draw_triangle(painter: &egui::Painter, center: egui::Pos2, up: bool, color: Color32) {
    let d = if up { -1.0_f32 } else { 1.0_f32 };
    let pts = vec![
        egui::pos2(center.x, center.y + 3.0 * d),
        egui::pos2(center.x - 3.8, center.y - 2.2 * d),
        egui::pos2(center.x + 3.8, center.y - 2.2 * d),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub(crate) fn manage_categories_window(ctx: &egui::Context, s: &mut Switcher) {
    if !s.categories_dialog {
        ctx.data_mut(|d| d.remove::<DraftState>(egui::Id::new("categories-draft")));
        return;
    }

    let draft_id = egui::Id::new("categories-draft");
    let mut draft = ctx
        .data_mut(|d| d.get_temp::<DraftState>(draft_id))
        .unwrap_or_else(|| {
            let items = if s.categories.is_empty() {
                default_categories()
            } else {
                s.categories.clone()
            };
            let hex_buf = items
                .first()
                .map(|c| c.hex())
                .unwrap_or_else(|| "#3c4858".into());
            DraftState {
                items,
                selected: 0,
                hex_buf,
                dirty: false,
            }
        });

    if draft.items.is_empty() {
        draft.items = default_categories();
        draft.selected = 0;
        draft.hex_buf = draft.items[0].hex();
    }
    if draft.selected >= draft.items.len() {
        draft.selected = draft.items.len() - 1;
        draft.hex_buf = draft.items[draft.selected].hex();
    }

    let screen = ctx.screen_rect();
    let win_w = (screen.width() - 48.0).clamp(640.0, 860.0);
    let body_h = (screen.height() - 150.0).clamp(380.0, 500.0);
    let left_w = 276.0_f32;
    let mut open = true;
    let mut close_clicked = false;
    let mut save_clicked = false;

    egui::Window::new(locale::text(ctx, "Manage Categories"))
        .id(egui::Id::new("Manage Categories"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([win_w, body_h + 62.0])
        .show(ctx, |ui| {
            let inner_w = (win_w - 28.0).max(580.0);
            ui.set_width(inner_w);

            let mut select_idx: Option<usize> = None;
            let mut move_op: Option<(usize, isize)> = None;
            let mut dup_idx: Option<usize> = None;
            let mut del_idx: Option<usize> = None;
            let mut add_new = false;
            let mut restore_defaults = false;

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;

                // ---- LEFT PANE: Category list ----
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, body_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(left_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({})",
                                    tr(ui, "ALL CATEGORIES"),
                                    draft.items.len()
                                ))
                                .strong()
                                .size(11.0)
                                .color(TEXT_DIM),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, "+ New"))
                                                    .strong()
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(Color32::from_rgb(0x25, 0x63, 0xeb))
                                            .corner_radius(4.0)
                                            .min_size(Vec2::new(56.0, 22.0)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        add_new = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);

                        let list_h = (body_h - 68.0).max(200.0);
                        egui::ScrollArea::vertical()
                            .id_salt("cat-list-scroll")
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .show(ui, |ui| {
                                ui.set_width(left_w - 8.0);
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for idx in 0..draft.items.len() {
                                    let cat = &draft.items[idx];
                                    let is_sel = idx == draft.selected;
                                    let count = s.category_match_count(cat, Some(idx));
                                    let bg = cat.color32();

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;

                                        // Reorder arrows (up/down)
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let can_up = idx > 0;
                                            let (ru, resp_u) = ui.allocate_exact_size(
                                                Vec2::new(16.0, 14.0),
                                                Sense::click(),
                                            );
                                            ui.painter().rect_filled(
                                                ru,
                                                2.0,
                                                Color32::from_rgb(0x1f, 0x26, 0x32),
                                            );
                                            draw_triangle(
                                                ui.painter(),
                                                ru.center(),
                                                true,
                                                if can_up {
                                                    TEXT
                                                } else {
                                                    Color32::from_rgb(0x47, 0x55, 0x69)
                                                },
                                            );
                                            if can_up
                                                && resp_u
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                            {
                                                move_op = Some((idx, -1));
                                            }

                                            let can_down = idx + 1 < draft.items.len();
                                            let (rd, resp_d) = ui.allocate_exact_size(
                                                Vec2::new(16.0, 14.0),
                                                Sense::click(),
                                            );
                                            ui.painter().rect_filled(
                                                rd,
                                                2.0,
                                                Color32::from_rgb(0x1f, 0x26, 0x32),
                                            );
                                            draw_triangle(
                                                ui.painter(),
                                                rd.center(),
                                                false,
                                                if can_down {
                                                    TEXT
                                                } else {
                                                    Color32::from_rgb(0x47, 0x55, 0x69)
                                                },
                                            );
                                            if can_down
                                                && resp_d
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                            {
                                                move_op = Some((idx, 1));
                                            }
                                        });

                                        // Main coloured category pill with name + count badge
                                        let pill_w = (left_w - 8.0 - 16.0 - 44.0 - 12.0).max(120.0);
                                        let (rp, resp_p) = ui.allocate_exact_size(
                                            Vec2::new(pill_w, 29.0),
                                            Sense::click(),
                                        );
                                        let resp_p =
                                            resp_p.on_hover_cursor(egui::CursorIcon::PointingHand);
                                        ui.painter().rect_filled(rp, 4.0, bg);
                                        if is_sel {
                                            ui.painter().rect_stroke(
                                                rp,
                                                4.0,
                                                Stroke::new(2.0_f32, Color32::WHITE),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let display = if cat.name.trim().is_empty() {
                                            "(Untitled)"
                                        } else {
                                            cat.name.as_str()
                                        };
                                        ui.painter().text(
                                            egui::pos2(rp.left() + 9.0, rp.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            display,
                                            egui::FontId::proportional(11.5),
                                            Color32::WHITE,
                                        );
                                        // Count badge circle
                                        let bc = egui::pos2(rp.right() - 14.0, rp.center().y);
                                        ui.painter().circle_filled(
                                            bc,
                                            8.5,
                                            Color32::from_black_alpha(120),
                                        );
                                        ui.painter().text(
                                            bc,
                                            egui::Align2::CENTER_CENTER,
                                            format!("{count}"),
                                            egui::FontId::proportional(10.0),
                                            Color32::WHITE,
                                        );
                                        if resp_p.clicked() {
                                            select_idx = Some(idx);
                                        }

                                        // Duplicate (+)
                                        let dup_btn = egui::Button::new(
                                            RichText::new("+").size(12.0).color(TEXT),
                                        )
                                        .fill(Color32::from_rgb(0x1f, 0x26, 0x32))
                                        .corner_radius(3.0)
                                        .min_size(Vec2::new(20.0, 29.0));
                                        if ui
                                            .add(dup_btn)
                                            .on_hover_text(tr(ui, "Duplicate category"))
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            dup_idx = Some(idx);
                                        }

                                        // Delete (×)
                                        let can_del = draft.items.len() > 1;
                                        let del_btn = egui::Button::new(
                                            RichText::new("×").size(12.0).color(if can_del {
                                                TEXT
                                            } else {
                                                TEXT_DIM
                                            }),
                                        )
                                        .fill(Color32::from_rgb(0x1f, 0x26, 0x32))
                                        .corner_radius(3.0)
                                        .min_size(Vec2::new(20.0, 29.0));
                                        if ui
                                            .add_enabled(can_del, del_btn)
                                            .on_hover_text(tr(ui, "Delete category"))
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            del_idx = Some(idx);
                                        }
                                    });
                                }
                            });

                        ui.add_space(6.0);
                        if ui
                            .add_sized(
                                [left_w - 6.0, 28.0],
                                egui::Button::new(
                                    RichText::new(tr(ui, "Restore Default Categories"))
                                        .size(11.5)
                                        .color(TEXT_DIM),
                                )
                                .fill(Color32::from_rgb(0x18, 0x1e, 0x28))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2c, 0x35, 0x45)))
                                .corner_radius(4.0),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            restore_defaults = true;
                        }
                    },
                );

                // Vertical divider
                let (vdiv, _) = ui.allocate_exact_size(Vec2::new(1.0, body_h), Sense::hover());
                ui.painter()
                    .rect_filled(vdiv, 0.0, Color32::from_rgb(0x28, 0x30, 0x3d));

                // ---- RIGHT PANE: Category editor ----
                let right_w = (inner_w - left_w - 26.0).max(300.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, body_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(right_w);
                        let cur_idx = draft.selected;
                        let cur_name_hdr = draft.items[cur_idx].name.to_uppercase();

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}: \"{}\"",
                                    tr(ui, "EDIT CATEGORY"),
                                    cur_name_hdr
                                ))
                                .strong()
                                .size(11.5)
                                .color(Color32::from_rgb(0x60, 0xa5, 0xfa)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ui, "+ Create Another"))
                                                    .size(11.0)
                                                    .color(Color32::from_rgb(0x60, 0xa5, 0xfa)),
                                            )
                                            .fill(Color32::from_rgb(0x18, 0x22, 0x32))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                Color32::from_rgb(0x2c, 0x4b, 0x7a),
                                            ))
                                            .corner_radius(4.0)
                                            .min_size(Vec2::new(108.0, 24.0)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        add_new = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(10.0);

                        let cat = &mut draft.items[cur_idx];

                        // Label / Name
                        ui.label(
                            RichText::new(tr(ui, "Category Label / Name"))
                                .size(12.0)
                                .color(TEXT),
                        );
                        ui.add_space(3.0);
                        if ui
                            .add_sized(
                                [right_w, 28.0],
                                egui::TextEdit::singleline(&mut cat.name)
                                    .hint_text(tr(ui, "e.g. CAMERAS, LOWERTHIRDS, AUDIO")),
                            )
                            .changed()
                        {
                            draft.dirty = true;
                        }
                        ui.add_space(12.0);

                        // Tab Color swatches + hex
                        ui.label(RichText::new(tr(ui, "Tab Color")).size(12.0).color(TEXT));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for &rgb in PALETTE {
                                let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let (rs, resp) =
                                    ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                                ui.painter().rect_filled(rs, 3.0, c);
                                if cat.color == rgb {
                                    ui.painter().rect_stroke(
                                        rs,
                                        3.0,
                                        Stroke::new(2.0_f32, Color32::WHITE),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    cat.color = rgb;
                                    draft.hex_buf = cat.hex();
                                    draft.dirty = true;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let (prev, _) =
                                ui.allocate_exact_size(Vec2::new(26.0, 22.0), Sense::hover());
                            ui.painter().rect_filled(prev, 3.0, cat.color32());
                            ui.painter().rect_stroke(
                                prev,
                                3.0,
                                Stroke::new(1.0_f32, Color32::from_rgb(0x47, 0x55, 0x69)),
                                egui::StrokeKind::Inside,
                            );
                            if ui
                                .add_sized(
                                    [106.0, 22.0],
                                    egui::TextEdit::singleline(&mut draft.hex_buf),
                                )
                                .changed()
                            {
                                if let Some(rgb) = parse_hex_rgb(&draft.hex_buf) {
                                    cat.color = rgb;
                                    draft.dirty = true;
                                }
                            }
                        });
                        ui.add_space(12.0);

                        // Kind / Type Filter
                        ui.label(
                            RichText::new(tr(ui, "Kind / Type Filter"))
                                .size(12.0)
                                .color(TEXT),
                        );
                        ui.add_space(3.0);
                        let sel_label = CATEGORY_KIND_FILTERS
                            .get(usize::from(cat.kind_filter))
                            .copied()
                            .unwrap_or(CATEGORY_KIND_FILTERS[0]);
                        egui::ComboBox::from_id_salt("cat-kind-filter")
                            .width(right_w)
                            .selected_text(tr(ui, sel_label))
                            .show_ui(ui, |ui| {
                                for (i, label) in CATEGORY_KIND_FILTERS.iter().enumerate() {
                                    if ui
                                        .selectable_value(
                                            &mut cat.kind_filter,
                                            i as u8,
                                            tr(ui, label),
                                        )
                                        .changed()
                                    {
                                        if i > 0 {
                                            cat.is_all = false;
                                        }
                                        draft.dirty = true;
                                    }
                                }
                            });
                        ui.add_space(12.0);

                        // Name Contains
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(ui, "Name Contains"))
                                    .size(12.0)
                                    .color(TEXT),
                            );
                            ui.label(
                                RichText::new(tr(
                                    ui,
                                    "(optional substring filter, case-insensitive)",
                                ))
                                .size(10.5)
                                .color(TEXT_DIM),
                            );
                        });
                        ui.add_space(3.0);
                        if ui
                            .add_sized(
                                [right_w, 26.0],
                                egui::TextEdit::singleline(&mut cat.name_contains)
                                    .hint_text(tr(ui, "e.g. cam, host, overlay, sermon")),
                            )
                            .changed()
                        {
                            if !cat.name_contains.trim().is_empty() {
                                cat.is_all = false;
                            }
                            draft.dirty = true;
                        }
                        ui.add_space(12.0);

                        // Description
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr(ui, "Description")).size(12.0).color(TEXT));
                            ui.label(
                                RichText::new(tr(ui, "(optional note shown in tooltip on hover)"))
                                    .size(10.5)
                                    .color(TEXT_DIM),
                            );
                        });
                        ui.add_space(3.0);
                        if ui
                            .add_sized(
                                [right_w, 26.0],
                                egui::TextEdit::singleline(&mut cat.description)
                                    .hint_text(tr(ui, "Show all inputs without filtering")),
                            )
                            .changed()
                        {
                            draft.dirty = true;
                        }
                        ui.add_space(12.0);

                        // Preview
                        ui.label(RichText::new(tr(ui, "Preview")).size(12.0).color(TEXT));
                        ui.add_space(4.0);
                        let match_count = s.category_match_count(cat, Some(cur_idx));
                        let prev_name = if cat.name.trim().is_empty() {
                            "CATEGORY"
                        } else {
                            cat.name.as_str()
                        };
                        let prev_col = cat.color32();
                        egui::Frame::new()
                            .fill(Color32::from_rgb(0x13, 0x17, 0x1f))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
                            .corner_radius(6.0)
                            .inner_margin(egui::Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    egui::Frame::new()
                                        .fill(prev_col)
                                        .corner_radius(4.0)
                                        .inner_margin(egui::Margin::symmetric(10, 4))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!("● {prev_name}"))
                                                    .strong()
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            );
                                        });
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(tr(ui, "Will match"))
                                            .size(11.5)
                                            .color(TEXT_DIM),
                                    );
                                    ui.label(
                                        RichText::new(format!("{match_count}"))
                                            .strong()
                                            .size(11.5)
                                            .color(Color32::from_rgb(0x60, 0xa5, 0xfa)),
                                    );
                                    ui.label(
                                        RichText::new(tr(ui, "inputs in current project"))
                                            .size(11.5)
                                            .color(TEXT_DIM),
                                    );
                                });
                            });
                    },
                );
            });

            // Apply list actions after layout
            if let Some(idx) = select_idx {
                draft.selected = idx;
                draft.hex_buf = draft.items[idx].hex();
            }
            if let Some((idx, dir)) = move_op {
                let target = (idx as isize + dir) as usize;
                if target < draft.items.len() {
                    draft.items.swap(idx, target);
                    if draft.selected == idx {
                        draft.selected = target;
                    } else if draft.selected == target {
                        draft.selected = idx;
                    }
                    draft.dirty = true;
                }
            }
            if let Some(idx) = dup_idx {
                if draft.items.len() < 32 {
                    let mut copy = draft.items[idx].clone();
                    copy.name = format!("{} Copy", copy.name);
                    copy.is_all = false;
                    let insert_at = idx + 1;
                    draft.items.insert(insert_at, copy);
                    draft.selected = insert_at;
                    draft.hex_buf = draft.items[insert_at].hex();
                    draft.dirty = true;
                }
            }
            if let Some(idx) = del_idx {
                if draft.items.len() > 1 {
                    draft.items.remove(idx);
                    if draft.selected >= draft.items.len() {
                        draft.selected = draft.items.len() - 1;
                    }
                    draft.hex_buf = draft.items[draft.selected].hex();
                    draft.dirty = true;
                }
            }
            if add_new && draft.items.len() < 32 {
                let col = PALETTE[draft.items.len() % PALETTE.len()];
                draft.items.push(InputCategory {
                    name: format!("CATEGORY {}", draft.items.len() + 1),
                    color: col,
                    kind_filter: 0,
                    name_contains: String::new(),
                    description: String::new(),
                    is_all: false,
                });
                draft.selected = draft.items.len() - 1;
                draft.hex_buf = draft.items[draft.selected].hex();
                draft.dirty = true;
            }
            if restore_defaults {
                draft.items = default_categories();
                draft.selected = 0;
                draft.hex_buf = draft.items[0].hex();
                draft.dirty = true;
            }

            // Footer
            ui.add_space(8.0);
            crate::ui_kit::footer_divider(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::ui_kit::primary_btn(ui, tr(ui, "Save Changes")).clicked() {
                        save_clicked = true;
                    }
                    if crate::ui_kit::secondary_btn(ui, tr(ui, "Done")).clicked() {
                        close_clicked = true;
                    }
                });
            });
        });

    if save_clicked {
        s.push_undo("Edit Categories");
        s.categories = draft.items.clone();
        if let Some(f) = s.filter {
            if usize::from(f) >= s.categories.len() {
                s.filter = None;
            }
        }
        for inp in &mut s.inputs {
            if inp
                .category
                .is_some_and(|c| usize::from(c) >= s.categories.len())
            {
                inp.category = None;
            }
        }
        s.save_settings();
        s.notice("Categories saved.");
        ctx.data_mut(|d| d.remove::<DraftState>(draft_id));
        s.categories_dialog = false;
    } else if !open || close_clicked {
        ctx.data_mut(|d| d.remove::<DraftState>(draft_id));
        s.categories_dialog = false;
    } else {
        ctx.data_mut(|d| d.insert_temp(draft_id, draft));
    }
}
