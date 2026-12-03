//! Additional film controls; the page choice is transient viewport UI state.
use super::*;
use crate::app::ui::widgets::{dropdown, named, switch, switched_section};
use crate::model::film::{CompressionFormat, GrainFormat};

const TAB: &str = "film-controls-tab";
pub(in crate::app) fn select(ctx: &egui::Context, tab: u8) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(TAB), tab.min(2)));
    ctx.request_repaint();
}
pub(in crate::app) fn selected(ctx: &egui::Context) -> u8 {
    ctx.data_mut(|data| data.get_temp::<u8>(egui::Id::new(TAB)).unwrap_or(0))
        .min(2)
}
pub(super) fn tabs(ui: &mut egui::Ui) -> (u8, bool) {
    let before = selected(ui.ctx());
    let mut tab = before;
    ui.horizontal_wrapped(|ui| {
        for (value, label) in [
            (0, "Halation / Bloom"),
            (1, "Film Grain"),
            (2, "Compression"),
        ] {
            ui.selectable_value(&mut tab, value, label);
        }
    });
    if before != tab {
        select(ui.ctx(), tab);
    }
    (tab, before != tab)
}

fn advanced_id(ctx: &egui::Context, effect: &str) -> egui::Id {
    ctx.viewport_id().0.with(("film-advanced", effect))
}
fn advanced(ui: &mut egui::Ui, effect: &str, contents: impl FnOnce(&mut egui::Ui)) {
    egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        advanced_id(ui.ctx(), effect),
        false,
    )
    .show_header(ui, |ui| {
        ui.label("Advanced");
    })
    .body(contents);
}

fn profile<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    name: &str,
    current: Option<T>,
    all: &[T],
    label: impl Fn(T) -> &'static str,
    mut apply: impl FnMut(T),
) {
    control_row(ui, "Profile", |ui| {
        let menu = dropdown(ui, "texture-profile")
            .selected_text(current.map(&label).unwrap_or("Custom"))
            .show_ui(ui, |ui| {
                for &value in all {
                    if ui
                        .selectable_label(current == Some(value), label(value))
                        .clicked()
                    {
                        apply(value);
                    }
                }
            });
        named(menu.response, name);
    });
}
pub(super) fn additional(
    ui: &mut egui::Ui,
    step: &mut StepName,
    r: &mut Recipe,
    metadata: Option<&crate::camera_data::Metadata>,
    tab: u8,
) {
    let defaults = crate::model::film::FilmEffects::default();
    ui.push_id(("film-controls", tab), |ui| match tab {
        1 => {
            film_switch(ui, step, "Film Grain", &mut r.effects.film.grain_enabled);
            ui.add_enabled_ui(r.effects.film.grain_enabled, |ui| {
                profile(
                    ui,
                    "Film grain profile",
                    r.effects.film.grain_format(),
                    &GrainFormat::ALL,
                    GrainFormat::label,
                    |p| r.effects.film.apply_grain_preset(p),
                );
                for (id, default) in [
                    (ParameterId::FilmGrainAmount, defaults.grain_amount),
                    (ParameterId::FilmGrainSize, defaults.grain_size),
                    (ParameterId::FilmGrainShadows, defaults.grain_shadows),
                    (ParameterId::FilmGrainMidtones, defaults.grain_midtones),
                    (ParameterId::FilmGrainHighlights, defaults.grain_highlights),
                    (ParameterId::FilmGrainColor, defaults.grain_color),
                    (ParameterId::FilmGrainResolution, defaults.grain_resolution),
                ] {
                    setting_control(ui, step, r, id, default, metadata);
                }
                control_row(ui, "Pattern", |ui| {
                    if ui.small_button("New Pattern").clicked() {
                        r.effects.film.grain_seed = r.effects.film.grain_seed.wrapping_add(1);
                        name_history_step(
                            step,
                            "Film Grain Pattern",
                            r.effects.film.grain_seed.to_string(),
                        );
                    }
                });
            });
        }
        2 => {
            film_switch(
                ui,
                step,
                "Film Compression",
                &mut r.effects.film.compression_enabled,
            );
            ui.add_enabled_ui(r.effects.film.compression_enabled, |ui| {
                profile(
                    ui,
                    "Film compression profile",
                    r.effects.film.compression_format(),
                    &CompressionFormat::ALL,
                    CompressionFormat::label,
                    |p| r.effects.film.apply_compression_preset(p),
                );
                for (id, default) in [
                    (
                        ParameterId::FilmCompressionImpact,
                        defaults.compression_impact,
                    ),
                    (
                        ParameterId::FilmCompressionRange,
                        defaults.compression_range,
                    ),
                    (
                        ParameterId::FilmCompressionWhitePoint,
                        defaults.compression_white_point,
                    ),
                    (
                        ParameterId::FilmCompressionColorDensity,
                        defaults.compression_color_density,
                    ),
                ] {
                    setting_control(ui, step, r, id, default, metadata);
                }
            });
        }
        _ => {}
    });
}

pub(super) fn show(
    ui: &mut egui::Ui,
    step: &mut StepName,
    r: &mut Recipe,
    metadata: Option<&crate::camera_data::Metadata>,
    view: &mut crate::develop::film::View,
) {
    let mut film_view = *view;
    let mut film_state = if r.effects.film.enabled {
        PanelState::On
    } else {
        PanelState::Off
    };
    if switched_section(ui, step, "Film Effects", &mut film_state, |ui, step| {
        let (film_tab, changed_tab) = tabs(ui);
        if changed_tab {
            film_view = crate::develop::film::View::Image;
        }
        if film_tab == 0 {
            control_row(ui, "Preview", |ui| {
                let menu = dropdown(ui, "film-preview")
                    .selected_text(film_view.label())
                    .show_ui(ui, |ui| {
                        for value in [
                            crate::develop::film::View::Image,
                            crate::develop::film::View::Halation,
                            crate::develop::film::View::Bloom,
                        ] {
                            ui.selectable_value(&mut film_view, value, value.label());
                        }
                    });
                named(menu.response, "Film effect preview");
            });
            let defaults = crate::model::film::FilmEffects::default();
            ui.push_id("halation", |ui| {
                film_switch(ui, step, "Halation", &mut r.effects.film.halation_enabled);
                ui.add_enabled_ui(r.effects.film.halation_enabled, |ui| {
                    control_row(ui, "Profile", |ui| {
                        let menu = dropdown(ui, "halation-profile")
                            .selected_text(
                                r.effects
                                    .film
                                    .halation_format()
                                    .map(|f| f.label())
                                    .unwrap_or("Custom"),
                            )
                            .show_ui(ui, |ui| {
                                for format in crate::model::film::FilmFormat::ALL {
                                    if ui
                                        .selectable_label(
                                            r.effects.film.halation_format() == Some(format),
                                            format.label(),
                                        )
                                        .clicked()
                                    {
                                        r.effects.film.apply_halation_preset(format);
                                    }
                                }
                            });
                        named(menu.response, "Halation profile");
                    });
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationSourceLimiter,
                        defaults.halation_source_limiter,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationBackgroundGain,
                        defaults.halation_background_gain,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationSmoothness,
                        defaults.halation_smoothness,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationSpread,
                        defaults.halation_spread,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationGlobalDiffusion,
                        defaults.halation_global_diffusion,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationAmplify,
                        defaults.halation_amplify,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationHue,
                        defaults.halation_hue,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationBlueCompensation,
                        defaults.halation_blue_compensation,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::HalationAmount,
                        defaults.halation_amount,
                        metadata,
                    );
                    advanced(ui, "halation", |ui| {
                        setting_control(
                            ui,
                            step,
                            r,
                            ParameterId::HalationThreshold,
                            defaults.halation_threshold,
                            metadata,
                        );
                    });
                });
            });
            ui.push_id("bloom", |ui| {
                film_switch(ui, step, "Bloom", &mut r.effects.film.bloom_enabled);
                ui.add_enabled_ui(r.effects.film.bloom_enabled, |ui| {
                    control_row(ui, "Profile", |ui| {
                        let menu = dropdown(ui, "bloom-profile")
                            .selected_text(
                                r.effects
                                    .film
                                    .bloom_format()
                                    .map(|f| f.label())
                                    .unwrap_or("Custom"),
                            )
                            .show_ui(ui, |ui| {
                                for format in crate::model::film::FilmFormat::BLOOM {
                                    if ui
                                        .selectable_label(
                                            r.effects.film.bloom_format() == Some(format),
                                            format.label(),
                                        )
                                        .clicked()
                                    {
                                        r.effects.film.apply_bloom_preset(format);
                                    }
                                }
                            });
                        named(menu.response, "Bloom profile");
                    });
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomThreshold,
                        defaults.bloom_threshold,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomSourceLimiter,
                        defaults.bloom_source_limiter,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomDetails,
                        defaults.bloom_details,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomSpread,
                        defaults.bloom_spread,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomAmplify,
                        defaults.bloom_amplify,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomProtection,
                        defaults.bloom_protection,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomSaturation,
                        defaults.bloom_saturation,
                        metadata,
                    );
                    setting_control(
                        ui,
                        step,
                        r,
                        ParameterId::BloomAmount,
                        defaults.bloom_amount,
                        metadata,
                    );
                });
            });
        } else {
            additional(ui, step, r, metadata, film_tab);
        }
    }) {
        film_view = crate::develop::film::View::Image;
        r.effects.film = Default::default();
    }
    r.effects.film.enabled = film_state == PanelState::On;

    *view = film_view;
}

fn name_history_step(step: &mut StepName, name: impl Into<String>, value: String) {
    step.name(name.into(), value);
}

fn film_switch(ui: &mut egui::Ui, step: &mut StepName, title: &str, enabled: &mut bool) {
    ui.add_space(space::M);
    let response = ui
        .horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(text::SMALL)
                    .color(theme::palette(ui.ctx()).tone(Tone::SOFT)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                switch(ui, *enabled, title)
            })
            .inner
        })
        .inner;
    if response.clicked() {
        *enabled = !*enabled;
        step.name(
            format!("{title} Enabled"),
            if *enabled { "On" } else { "Off" }.into(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shots_film_controls() {
        use crate::app::ui::shots;
        use crate::model::film::{CompressionFormat, FilmEffects, FilmFormat, GrainFormat};
        for (name, tab, width, bypass, child, custom, view) in [
            (
                "film-halation-bypass",
                0,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-bloom-bypass",
                0,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-advanced",
                0,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-light",
                0,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-halation-diagnostic",
                0,
                320.,
                false,
                false,
                true,
                crate::develop::film::View::Halation,
            ),
            (
                "film-bloom-diagnostic",
                0,
                320.,
                false,
                true,
                false,
                crate::develop::film::View::Bloom,
            ),
            (
                "film-master-bypass",
                0,
                320.,
                true,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-grain",
                1,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-grain-bypass",
                1,
                320.,
                false,
                true,
                true,
                crate::develop::film::View::Image,
            ),
            (
                "film-compression",
                2,
                320.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-compression-bypass",
                2,
                320.,
                false,
                true,
                false,
                crate::develop::film::View::Image,
            ),
            (
                "film-narrow",
                0,
                280.,
                false,
                false,
                false,
                crate::develop::film::View::Image,
            ),
        ] {
            shots::shot(
                name,
                egui::vec2(width + 20., if tab == 0 { 1800. } else { 720. }),
                move |e, ctx| {
                    select(ctx, tab);
                    if name == "film-advanced" {
                        for effect in ["halation", "bloom"] {
                            let mut state =
                                egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ctx,
                                    advanced_id(ctx, effect),
                                    true,
                                );
                            state.set_open(true);
                            state.store(ctx);
                        }
                    }
                    e.preview.film_view = view;
                    let mut film = FilmEffects::preset(FilmFormat::Strong35);
                    film.apply_grain_preset(GrainFormat::Standard35Iso250);
                    film.apply_compression_preset(CompressionFormat::Dense);
                    film.enabled = !bypass;
                    if child {
                        film.halation_enabled = false;
                        film.bloom_enabled = false;
                        film.grain_enabled = false;
                        film.compression_enabled = false;
                    }
                    if name == "film-halation-bypass" {
                        film.halation_enabled = false;
                    }
                    if name == "film-bloom-bypass" {
                        film.bloom_enabled = false;
                    }
                    if custom {
                        film.grain_size = 0.123;
                        film.halation_amount = 0.123;
                    }
                    let mut recipe = e.document.edit.recipe().clone();
                    recipe.effects.film = film;
                    e.document.edit.replace(recipe);
                },
                move |e, ctx| {
                    let frame = e.begin_edit_frame();
                    shots::panel(ctx, width, |ui| {
                        show(
                            ui,
                            &mut e.step_name,
                            e.document.edit.recipe_mut(),
                            None,
                            &mut e.preview.film_view,
                        );
                    });
                    e.finish_edit_frame(frame, ctx);
                },
            );
        }
    }
}
