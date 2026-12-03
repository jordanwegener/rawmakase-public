use crate::app::testing::{centre, controls_frame, in_edit_frame, press_and_release};
use crate::app::*;
use crate::camera_data::Metadata;

#[cfg(windows)]
#[test]
fn windows_icon_file_contains_the_256_png() {
    let png =
        crate::app::largest_png_in_ico(include_bytes!("../../packaging/windows/rawmakase.ico"))
            .expect("icon");
    let image = image::load_from_memory(png).expect("png").into_rgba8();
    assert_eq!([image.width(), image.height()], [256, 256]);
}

#[test]
fn only_size_changes_hold_previews_gpu_work() {
    use winit::{dpi::PhysicalSize, event::WindowEvent};
    assert!(reconfigures_surface(&WindowEvent::Resized(
        PhysicalSize::new(1512, 491)
    )));
    assert!(!reconfigures_surface(&WindowEvent::RedrawRequested));
    assert!(!reconfigures_surface(&WindowEvent::Focused(true)));
}

#[cfg(target_os = "linux")]
#[test]
fn the_window_draws_on_the_gpu_the_system_lists_first() {
    use wgpu::{DeviceType::*, PowerPreference};
    // An Optimus laptop (#375): Mesa's device-select layer lists the Intel GPU,
    // which drives the display, before the render-offload-only NVIDIA GPU.
    let optimus = [
        ("Intel(R) Iris(R) Xe Graphics", IntegratedGpu),
        ("NVIDIA GeForce MX450", DiscreteGpu),
        ("llvmpipe (LLVM 20.1.8, 256 bits)", Cpu),
    ];
    assert_eq!(display_adapter(&optimus, None, None), Some(0));
    // prime-run lists the NVIDIA GPU first.
    let offloaded = [optimus[1], optimus[0], optimus[2]];
    assert_eq!(display_adapter(&offloaded, None, None), Some(0));
    // Software rendering only when no GPU can draw the window.
    assert_eq!(
        display_adapter(&[optimus[2], optimus[0]], None, None),
        Some(1)
    );
    assert_eq!(display_adapter(&[optimus[2]], None, None), Some(0));
    assert_eq!(display_adapter(&[], None, None), None);
    // WGPU_POWER_PREF and WGPU_ADAPTER_NAME still choose.
    let high = Some(PowerPreference::HighPerformance);
    assert_eq!(display_adapter(&optimus, high, None), Some(1));
    let low = Some(PowerPreference::LowPower);
    assert_eq!(display_adapter(&offloaded, low, None), Some(1));
    let none = Some(PowerPreference::None);
    assert_eq!(display_adapter(&offloaded, none, None), Some(0));
    assert_eq!(display_adapter(&optimus, None, Some("NVIDIA")), Some(1));
    assert_eq!(display_adapter(&optimus, None, Some("radeon")), Some(0));
}

#[test]
fn eframes_reason_for_giving_up_is_kept() {
    use log::Log;
    let record = |target: &str, level, message: &str| {
        EframeErrors.log(
            &log::Record::builder()
                .target(target)
                .level(level)
                .args(format_args!("{message}"))
                .build(),
        );
    };
    record(
        "wgpu_core",
        log::Level::Error,
        "Exiting because of error: other",
    );
    record(
        "eframe::native::run",
        log::Level::Warn,
        "Exiting because of error: warn",
    );
    assert_eq!(EframeErrors::take(), None);
    record(
        "eframe::native::run",
        log::Level::Error,
        "Exiting because of error: No suitable GPU adapter",
    );
    assert_eq!(
        EframeErrors::take().as_deref(),
        Some("No suitable GPU adapter")
    );
    assert_eq!(EframeErrors::take(), None);

    // wgpu only logs the driver call behind "Parent device is lost" (#768).
    record(
        "wgpu_hal::dx12",
        log::Level::Error,
        "Queue creation failed: E_INVALIDARG",
    );
    record(
        "eframe::native::run",
        log::Level::Error,
        "Exiting because of error: WGPU error: Parent device is lost",
    );
    assert_eq!(
        EframeErrors::take().as_deref(),
        Some("WGPU error: Parent device is lost\n\nQueue creation failed: E_INVALIDARG")
    );
}

/// Linux draws with the bundled Inter, not fontconfig's `system-ui`, which
/// stock Omarchy answers with Liberation Sans; macOS and Windows use their own.
#[test]
fn the_interface_face_is_inter_on_linux_and_the_systems_elsewhere() {
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(INTERFACE_FACE, fastframe_fonts::Primary::Inter);
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    assert_eq!(INTERFACE_FACE, fastframe_fonts::Primary::System);
}

#[test]
fn additional_film_pages_are_visible_and_their_switches_and_patterns_record_edits() {
    use egui::accesskit::Role;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|s| s.animation_time = 0.);
    let mut editor = Editor::with_context(
        &ctx,
        None,
        crate::app::preferences::session::Session::default(),
        None,
    );
    editor.module = Module::Develop;
    editor.document.metadata = Some(Metadata {
        width: 160,
        height: 96,
        ..Default::default()
    });
    let collapsed: std::collections::BTreeSet<String> = [
        "Basic",
        "Tone Curve",
        "Color Mixer",
        "Color Grading",
        "Detail",
        "Lens Corrections",
        "Transform",
        "Effects",
        "Calibration",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    ctx.data_mut(|d| d.insert_temp(crate::app::ui::widgets::collapsed_sections_id(), collapsed));
    controls_frame(&ctx, &mut editor, vec![]);
    let node = |tree: &egui::accesskit::TreeUpdate, label: &str, role: Option<Role>| {
        tree.nodes
            .iter()
            .map(|(_, n)| n)
            .find(|n| n.label().or(n.value()) == Some(label) && role.is_none_or(|r| n.role() == r))
            .cloned()
            .unwrap_or_else(|| panic!("missing {label} {role:?}"))
    };
    for (tab, label, switch, count) in [
        (1, "Film Grain", "Film Grain", 7),
        (2, "Compression", "Film Compression", 4),
    ] {
        // A visible page selector must work without changing the recipe or history.
        let before = editor.document.edit.recipe().clone();
        let history = editor.document.edit.history().id();
        let tree = controls_frame(&ctx, &mut editor, vec![]);
        let [down, up] = press_and_release(centre(&node(&tree, label, None)));
        controls_frame(&ctx, &mut editor, down);
        let tree = controls_frame(&ctx, &mut editor, up);
        assert_eq!(
            crate::app::develop::panels::inspector::film_controls::selected(&ctx),
            tab
        );
        assert_eq!(*editor.document.edit.recipe(), before);
        assert_eq!(editor.document.edit.history().id(), history);
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::SpinButton)
                .count(),
            count
        );
        let numbers: Vec<_> = tree
            .nodes
            .iter()
            .map(|(_, n)| n)
            .filter(|n| n.role() == Role::SpinButton)
            .collect();
        if tab == 2 {
            assert!(numbers.iter().any(|n| {
                n.min_numeric_value()
                    .is_some_and(|v| (v - 50.).abs() < 1e-4)
                    && n.max_numeric_value()
                        .is_some_and(|v| (v - 120.).abs() < 1e-4)
            }));
        }
        let label = node(&tree, switch, Some(Role::Label));
        let toggle = node(&tree, switch, Some(Role::CheckBox));
        assert!(
            label.bounds().unwrap().x1 + 4. <= toggle.bounds().unwrap().x0,
            "film switch must leave space after its label"
        );
        assert!(
            (centre(&label).y - centre(&toggle).y).abs() < 1.,
            "film switch and label must align"
        );
        let [down, up] = press_and_release(centre(&node(&tree, switch, Some(Role::CheckBox))));
        controls_frame(&ctx, &mut editor, down);
        controls_frame(&ctx, &mut editor, up);
        let changed = editor.document.edit.recipe().clone();
        assert_ne!(changed, before);
        in_edit_frame(&ctx, &mut editor, |e| e.undo());
        assert_eq!(*editor.document.edit.recipe(), before);
        in_edit_frame(&ctx, &mut editor, |e| e.redo());
        assert_eq!(*editor.document.edit.recipe(), changed);
        in_edit_frame(&ctx, &mut editor, |e| e.undo());
    }
    crate::app::develop::panels::inspector::film_controls::select(&ctx, 1);
    let before = editor.document.edit.recipe().clone();
    let tree = controls_frame(&ctx, &mut editor, vec![]);
    let [down, up] = press_and_release(centre(&node(&tree, "New Pattern", None)));
    controls_frame(&ctx, &mut editor, down);
    controls_frame(&ctx, &mut editor, up);
    assert_eq!(
        editor.document.edit.recipe().effects.film.grain_seed,
        before.effects.film.grain_seed + 1
    );
    in_edit_frame(&ctx, &mut editor, |e| e.undo());
    assert_eq!(*editor.document.edit.recipe(), before);
    let tree = controls_frame(&ctx, &mut editor, vec![]);
    let profile = tree
        .nodes
        .iter()
        .map(|(_, n)| n)
        .find(|n| n.role() == Role::ComboBox && n.value() == Some("Custom"))
        .expect("grain profile");
    let [down, up] = press_and_release(centre(profile));
    controls_frame(&ctx, &mut editor, down);
    controls_frame(&ctx, &mut editor, up);
    let menu = controls_frame(&ctx, &mut editor, vec![]);
    let [down, up] = press_and_release(centre(&node(&menu, "8 mm / ISO 50", None)));
    controls_frame(&ctx, &mut editor, down);
    controls_frame(&ctx, &mut editor, up);
    let mut chosen = editor.document.edit.recipe().effects.film;
    assert_eq!(
        chosen.grain_format(),
        Some(crate::model::film::GrainFormat::Small8Iso50)
    );
    chosen.copy_grain_from(before.effects.film);
    assert_eq!(
        chosen, before.effects.film,
        "grain profile must preserve every sibling effect"
    );
    in_edit_frame(&ctx, &mut editor, |e| e.undo());
    assert_eq!(*editor.document.edit.recipe(), before);
}
