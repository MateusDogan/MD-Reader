use egui::{self, epaint, NumExt, RichText, Sense, TextStyle, Ui, Vec2};

#[inline]
pub fn rule(ui: &mut Ui, end_line: bool) {
    ui.add(egui::Separator::default().horizontal());
    // This does not add a new line, but instead ends the separator
    if end_line {
        newline(ui);
    }
}

#[inline]
pub fn soft_break(ui: &mut Ui) {
    // Leitor MD: o espaço com a mesma altura de linha do texto, para não mudar a linha.
    if crate::misc::familias_prontas() {
        let corpo = crate::misc::tamanho_corpo(ui);
        let fonte = egui::FontId::new(corpo, egui::FontFamily::Name(crate::misc::FAMILIA_TEXTO.into()));
        ui.label(RichText::new(" ").font(fonte).line_height(Some(crate::misc::altura_linha(ui))));
    } else {
        ui.label(" ");
    }
}

#[inline]
pub fn newline(ui: &mut Ui) {
    ui.label("\n");
    // Leitor MD: a linha nova começa com a altura de uma linha de texto. Sem isso, ela herdaria
    // a altura da linha anterior (um título, por exemplo) e o texto ficaria mais baixo que os
    // marcadores de lista e o código inline.
    if crate::misc::familias_prontas() {
        ui.set_row_height(crate::misc::altura_linha(ui));
    }
}

pub fn bullet_point(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    let (centro, raio) = marcador(ui, rect);
    ui.painter().circle_filled(centro, raio, ui.visuals().strong_text_color());
}

pub fn bullet_point_hollow(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    let (centro, raio) = marcador(ui, rect);
    ui.painter().circle(
        centro,
        raio,
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(1.0_f32, ui.visuals().strong_text_color()),
    );
}

/// Leitor MD: centro e raio do marcador de lista. O centro fica no meio da altura do "x"
/// (como o "•" das fontes), e não no meio da linha, que fica acima das letras minúsculas.
fn marcador(ui: &Ui, rect: egui::Rect) -> (egui::Pos2, f32) {
    if !crate::misc::familias_prontas() {
        return (rect.center(), rect.height() / 6.0);
    }
    let corpo = crate::misc::tamanho_corpo(ui);
    let base = rect.top() + rect.height() * crate::misc::linha_de_base(false);
    (egui::pos2(rect.center().x, base - corpo * 0.27), corpo * 0.18)
}

pub fn number_point(ui: &mut Ui, number: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().text(
        rect.right_center(),
        egui::Align2::RIGHT_CENTER,
        format!("{number}."),
        TextStyle::Body.resolve(ui.style()),
        ui.visuals().strong_text_color(),
    );
}

#[inline]
pub fn footnote_start(ui: &mut Ui, note: &str) {
    ui.label(RichText::new(note).raised().strong().small());
}

pub fn footnote(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width_body_space(ui) * 4.0, height_body(ui)),
        Sense::hover(),
    );
    ui.painter().text(
        rect.right_top(),
        egui::Align2::RIGHT_TOP,
        format!("{text}."),
        TextStyle::Small.resolve(ui.style()),
        ui.visuals().strong_text_color(),
    );
}

fn height_body(ui: &Ui) -> f32 {
    // Leitor MD: marcadores de lista com a mesma altura das linhas de texto (entrelinha),
    // para ficarem centralizados na linha.
    crate::misc::altura_linha(ui)
}

fn width_body_space(ui: &Ui) -> f32 {
    let id = TextStyle::Body.resolve(ui.style());
    ui.fonts(|f| f.glyph_width(&id, ' '))
}

/// Enhanced/specialized version of egui's code blocks. This one features copy button and borders
pub fn code_block<'t>(
    ui: &mut Ui,
    max_width: f32,
    text: &str,
    layouter: &'t mut dyn FnMut(&Ui, &str, f32) -> std::sync::Arc<egui::Galley>,
) {
    let mut text = text.strip_suffix('\n').unwrap_or(text);

    // To manually add background color to the code block, we imitate what
    // TextEdit does internally
    let where_to_put_background = ui.painter().add(egui::Shape::Noop);

    // We use a `TextEdit` to make the text selectable.
    // Note that we take a `&mut` to a non-`mut` `&str`, which is
    // the how to tell `egui` that the text is not editable.
    // Leitor MD: margem interna maior (o padrão do TextEdit é 4×2 px).
    let margem = egui::Margin { left: 16, right: 40, top: 12, bottom: 12 };
    let output = egui::TextEdit::multiline(&mut text)
        .margin(margem)
        .layouter(layouter)
        .desired_width(max_width)
        // prevent trailing lines
        .desired_rows(1)
        .show(ui);

    // Background color + frame (This is lost when TextEdit it not editable)
    // Leitor MD: a resposta cobre só a área do texto; o fundo inclui a margem.
    let frame_rect = output.response.rect + margem;
    ui.painter().set(
        where_to_put_background,
        epaint::RectShape::new(
            frame_rect,
            8.0, // Leitor MD: cantos mais arredondados
            ui.visuals().extreme_bg_color,
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Outside,
        ),
    );

    // Copy icon
    let spacing = &ui.style().spacing;
    // Leitor MD: botão de copiar alinhado à primeira linha, dentro da margem.
    let _ = spacing;
    let position = egui::pos2(frame_rect.right_top().x - 20.0, frame_rect.right_top().y + 20.0);

    // Check if we should show ✔ instead of 🗐 if the text was copied and the mouse is hovered
    let persistent_id = ui.make_persistent_id(output.response.id);
    let copied_icon = ui.memory_mut(|m| *m.data.get_temp_mut_or_default::<bool>(persistent_id));

    let copy_button = ui
        .put(
            egui::Rect {
                min: position,
                max: position,
            },
            egui::Button::new(if copied_icon { "✔" } else { "🗐" })
                .small()
                .frame(false)
                .fill(egui::Color32::TRANSPARENT),
        )
        // workaround for a regression after egui 0.27 where the edit cursor was shown even when
        // hovering over the button. We try interact_cursor first to allow the cursor to be
        // overriden
        .on_hover_cursor(
            ui.visuals()
                .interact_cursor
                .unwrap_or(egui::CursorIcon::Default),
        );

    // Update icon state in persistent memory
    if copied_icon && !copy_button.hovered() {
        ui.memory_mut(|m| *m.data.get_temp_mut_or_default(persistent_id) = false);
    }
    if !copied_icon && copy_button.clicked() {
        ui.memory_mut(|m| *m.data.get_temp_mut_or_default(persistent_id) = true);
    }

    if copy_button.clicked() {
        use egui::TextBuffer as _;
        let copy_text = if let Some(cursor) = output.cursor_range {
            let selected_chars = cursor.as_sorted_char_range();
            let selected_text = text.char_range(selected_chars);
            if selected_text.is_empty() {
                text.to_owned()
            } else {
                selected_text.to_owned()
            }
        } else {
            text.to_owned()
        };
        ui.ctx().copy_text(copy_text);
    }
}

// Stripped down version of egui's Checkbox. The only difference is that this
// creates a noninteractive checkbox. ui.add_enabled could have been used instead,
// but it makes the checkbox too grey.
pub struct ImmutableCheckbox<'a> {
    checked: &'a mut bool,
}

impl<'a> ImmutableCheckbox<'a> {
    pub fn without_text(checked: &'a mut bool) -> Self {
        ImmutableCheckbox { checked }
    }
}

impl<'a> egui::Widget for ImmutableCheckbox<'a> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let ImmutableCheckbox { checked } = self;

        let spacing = &ui.spacing();
        let icon_width = spacing.icon_width;

        let mut desired_size = egui::vec2(icon_width, 0.0);
        desired_size = desired_size.at_least(Vec2::splat(spacing.interact_size.y));
        desired_size.y = desired_size.y.max(icon_width);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

        if ui.is_rect_visible(rect) {
            let visuals = ui.style().visuals.noninteractive();
            let (small_icon_rect, big_icon_rect) = ui.spacing().icon_rectangles(rect);
            ui.painter().add(epaint::RectShape::new(
                big_icon_rect.expand(visuals.expansion),
                visuals.corner_radius,
                visuals.bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            ));

            if *checked {
                // Check mark:
                ui.painter().add(egui::Shape::line(
                    vec![
                        egui::pos2(small_icon_rect.left(), small_icon_rect.center().y),
                        egui::pos2(small_icon_rect.center().x, small_icon_rect.bottom()),
                        egui::pos2(small_icon_rect.right(), small_icon_rect.top()),
                    ],
                    visuals.fg_stroke,
                ));
            }
        }

        response
    }
}

pub fn blockquote(ui: &mut Ui, accent: egui::Color32, add_contents: impl FnOnce(&mut Ui)) {
    let start = ui.painter().add(egui::Shape::Noop);
    let response = egui::Frame::new()
        // offset the frame so that we can use the space for the horizontal line and other stuff
        // By not using a separator we have better control
        .outer_margin(egui::Margin {
            left: 10,
            ..Default::default()
        })
        .show(ui, add_contents)
        .response;

    // FIXME: Add some rounding

    ui.painter().set(
        start,
        egui::epaint::Shape::line_segment(
            [
                egui::pos2(response.rect.left_top().x, response.rect.left_top().y + 5.0),
                egui::pos2(
                    response.rect.left_bottom().x,
                    response.rect.left_bottom().y - 5.0,
                ),
            ],
            egui::Stroke::new(3.0_f32, accent),
        ),
    );
}
