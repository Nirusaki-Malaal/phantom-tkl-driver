use super::*;

pub(super) fn lighting_page(
    s: &Shared,
    tx: &mpsc::Sender<Job>,
    status: &gtk::Label,
    keyboard: &gtk::DrawingArea,
) -> gtk::Box {
    const ICON_BRIGHTNESS: &[u8] = include_bytes!("../../assets/icons/brightness.svg");
    const ICON_SPEED: &[u8] = include_bytes!("../../assets/icons/speed.svg");
    const ICON_EFFECT: &[u8] = include_bytes!("../../assets/icons/effect.svg");
    const ICON_DIRECTION: &[u8] = include_bytes!("../../assets/icons/direction.svg");
    const ICON_LAYERS: &[u8] = include_bytes!("../../assets/icons/layers.svg");

    // Debounced auto-flush: sends lighting updates straight to hardware as the user interacts
    let pending_flush: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let flush = {
        let (s, tx, st, pending) = (s.clone(), tx.clone(), status.clone(), pending_flush.clone());
        Rc::new(move || {
            if s.borrow().snapshot.is_none() || s.borrow().syncing {
                return;
            }
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let (s2, tx2, st2, pending2) = (s.clone(), tx.clone(), st.clone(), pending.clone());
            let id = glib::timeout_add_local(Duration::from_millis(120), move || {
                if s2.borrow().snapshot.is_none() {
                    *pending2.borrow_mut() = None;
                    return glib::ControlFlow::Break;
                }
                if s2.borrow().busy {
                    return glib::ControlFlow::Continue;
                }
                *pending2.borrow_mut() = None;
                start_job(&s2, &tx2, &st2, Job::Lighting(current(&s2)));
                glib::ControlFlow::Break
            });
            *pending.borrow_mut() = Some(id);
        })
    };

    let p = current(s);
    let page = column(0);
    page.set_vexpand(true);

    let hero = column(20);
    hero.add_css_class("keyboard-card");
    hero.set_vexpand(true);

    // --- Header bar: brand | [icon + effect] | [icon + dir/group/slot] ---
    let hr = row(16);
    hr.set_valign(gtk::Align::Center);
    let brand = label("PHANTOM TKL", "eyebrow");
    brand.set_valign(gtk::Align::Center);
    hr.append(&brand);

    let left_spacer = column(0);
    left_spacer.set_hexpand(true);
    hr.append(&left_spacer);

    // Box 1: Effect icon + dropdown
    let effect_box = row(8);
    effect_box.add_css_class("hero-icon-box");
    effect_box.set_valign(gtk::Align::Center);
    effect_box.append(&svg_icon(ICON_EFFECT, "Effect"));
    let names: Vec<&str> = model::EFFECTS.iter().map(|e| e.1).collect();
    let modes = gtk::DropDown::from_strings(&names);
    modes.set_width_request(156);
    modes.set_selected(
        model::EFFECTS
            .iter()
            .position(|e| e.0 == p.lighting.mode)
            .unwrap_or(0) as u32,
    );
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        modes.connect_selected_notify(move |d| {
            if let Some(e) = model::EFFECTS.get(d.selected() as usize) {
                edit(&s, |p| p.lighting.mode = e.0);
                k.queue_draw();
                fl();
            }
        });
    }
    {
        let w = modes.clone();
        on_profile_change(s, &modes, move |p| {
            w.set_selected(
                model::EFFECTS
                    .iter()
                    .position(|e| e.0 == p.lighting.mode)
                    .unwrap_or(0) as u32,
            )
        });
    }
    effect_box.append(&modes);
    when_connected(s, &effect_box);
    hr.append(&effect_box);

    // Box 2: Contextual second dropdown (Direction OR Surmount Palette OR Custom Slot)
    let secondary_box = row(8);
    secondary_box.add_css_class("hero-icon-box");
    secondary_box.set_valign(gtk::Align::Center);
    let secondary_icon = svg_icon(ICON_DIRECTION, "Direction / Group / Slot");
    let layers_tex = gdk::Texture::from_bytes(&glib::Bytes::from_static(ICON_LAYERS)).ok();
    let dir_tex = gdk::Texture::from_bytes(&glib::Bytes::from_static(ICON_DIRECTION)).ok();
    secondary_box.append(&secondary_icon);

    let dir = gtk::DropDown::from_strings(&["Right to left", "Left to right"]);
    dir.set_width_request(164);
    dir.set_selected(p.lighting.direction.min(1) as u32);
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        dir.connect_selected_notify(move |d| {
            if s.borrow().syncing {
                return;
            }
            if d.selected() < 2 {
                edit(&s, |p| p.lighting.direction = d.selected() as u8);
                k.queue_draw();
                fl();
            }
        });
    }
    {
        let w = dir.clone();
        on_profile_change(s, &dir, move |p| {
            w.set_selected(p.lighting.direction.min(1) as u32)
        });
    }
    secondary_box.append(&dir);

    let preset = gtk::DropDown::from_strings(&["Palette 1", "Palette 2", "Palette 3", "Palette 4"]);
    preset.set_width_request(140);
    preset.set_selected(p.lighting.surmount_preset as u32);
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        preset.connect_selected_notify(move |w| {
            if w.selected() < 4 {
                edit(&s, |p| p.lighting.surmount_preset = w.selected() as u8);
                k.queue_draw();
                fl();
            }
        });
    }
    {
        let w = preset.clone();
        on_profile_change(s, &preset, move |p| {
            w.set_selected(p.lighting.surmount_preset as u32)
        });
    }
    secondary_box.append(&preset);

    let slots = gtk::DropDown::from_strings(&[
        "Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5", "Slot 6", "Slot 7", "Slot 8", "Slot 9",
        "Slot 10",
    ]);
    slots.set_width_request(120);
    slots.set_selected(p.lighting.custom_slot as u32);
    {
        let (s, fl) = (s.clone(), flush.clone());
        slots.connect_selected_notify(move |w| {
            edit(&s, |p| p.lighting.custom_slot = w.selected() as u8);
            fl();
        });
    }
    {
        let w = slots.clone();
        on_profile_change(s, &slots, move |p| {
            w.set_selected(p.lighting.custom_slot as u32)
        });
    }
    secondary_box.append(&slots);
    when_connected(s, &secondary_box);
    hr.append(&secondary_box);

    let right_spacer = column(0);
    right_spacer.set_hexpand(true);
    hr.append(&right_spacer);
    hero.append(&hr);

    // --- Body: [Brightness slider] [Speed slider] | [Keyboard preview + click palette] ---
    let main_row = row(22);
    main_row.set_vexpand(true);

    let sliders = row(18);
    sliders.set_valign(gtk::Align::Center);
    sliders.set_margin_start(6);
    sliders.set_margin_end(6);

    // Vertical Brightness Slider
    let bright_col = column(10);
    bright_col.set_halign(gtk::Align::Center);
    bright_col.append(&svg_icon(ICON_BRIGHTNESS, "Brightness (0–100%)"));
    let bright_scale = gtk::Scale::with_range(Orientation::Vertical, 0., 4., 1.);
    bright_scale.add_css_class("vslider");
    bright_scale.set_inverted(true);
    bright_scale.set_draw_value(false);
    bright_scale.set_value(p.lighting.brightness as f64);
    bright_scale.set_tooltip_text(Some(&format!("Brightness: {}%", p.lighting.brightness * 25)));
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        bright_scale.connect_value_changed(move |v| {
            let n = v.value() as u8;
            v.set_tooltip_text(Some(&format!("Brightness: {}%", n * 25)));
            edit(&s, |p| p.lighting.brightness = n);
            k.queue_draw();
            fl();
        });
    }
    {
        let w = bright_scale.clone();
        on_profile_change(s, &bright_scale, move |p| {
            w.set_value(p.lighting.brightness as f64);
        });
    }
    bright_col.append(&bright_scale);
    sliders.append(&bright_col);

    // Vertical Speed Slider (hidden when effect has no speed control)
    let speed_col = column(10);
    speed_col.set_halign(gtk::Align::Center);
    speed_col.append(&svg_icon(ICON_SPEED, "Animation speed"));
    let speed_scale = gtk::Scale::with_range(Orientation::Vertical, 0., 4., 1.);
    speed_scale.add_css_class("vslider");
    speed_scale.set_inverted(true);
    speed_scale.set_draw_value(false);
    speed_scale.set_value(p.lighting.speed as f64);
    speed_scale.set_tooltip_text(Some(&format!("Speed: {}%", p.lighting.speed * 25)));
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        speed_scale.connect_value_changed(move |v| {
            let n = v.value() as u8;
            v.set_tooltip_text(Some(&format!("Speed: {}%", n * 25)));
            edit(&s, |p| p.lighting.speed = n);
            k.queue_draw();
            fl();
        });
    }
    {
        let w = speed_scale.clone();
        on_profile_change(s, &speed_scale, move |p| {
            w.set_value(p.lighting.speed as f64);
        });
    }
    speed_col.append(&speed_scale);
    sliders.append(&speed_col);

    when_connected(s, &sliders);
    main_row.append(&sliders);

    // Keyboard preview (expands to fill card; clicking opens Color Palette popover)
    keyboard.set_hexpand(true);
    keyboard.set_vexpand(true);
    main_row.append(keyboard);
    hero.append(&main_row);
    page.append(&hero);

    // --- Color Palette Popover (opens when clicking on the keyboard preview) ---
    let popover = gtk::Popover::new();
    popover.set_parent(keyboard);
    popover.set_has_arrow(true);
    popover.set_position(gtk::PositionType::Bottom);
    let pop_box = column(12);
    pop_box.add_css_class("popover-palette");
    pop_box.set_width_request(240);

    let rainbow_row = row(10);
    let r_lbl = label("Rainbow / Spectrum", "muted");
    r_lbl.set_hexpand(true);
    rainbow_row.append(&r_lbl);
    let rainbow_sw = gtk::Switch::new();
    rainbow_sw.set_active(p.lighting.rainbow);
    rainbow_row.append(&rainbow_sw);
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        rainbow_sw.connect_active_notify(move |w| {
            edit(&s, |p| p.lighting.rainbow = w.is_active());
            k.queue_draw();
            fl();
        });
    }
    {
        let w = rainbow_sw.clone();
        on_profile_change(s, &rainbow_sw, move |p| w.set_active(p.lighting.rainbow));
    }
    pop_box.append(&rainbow_row);

    let color_inputs = column(10);
    let swatches = row(6);
    let hex = gtk::Entry::new();
    hex.set_text(&format!(
        "#{:02X}{:02X}{:02X}",
        p.lighting.color[0], p.lighting.color[1], p.lighting.color[2]
    ));
    for c in [
        [255, 255, 255],
        [255, 65, 65],
        [255, 165, 40],
        [80, 230, 140],
        [65, 175, 255],
        [185, 110, 255],
        [255, 95, 155],
    ] {
        let b = gtk::Button::new();
        b.add_css_class("swatch");
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&format!(
            ".swatch-{}-{}-{} {{background:rgb({},{},{});}}",
            c[0], c[1], c[2], c[0], c[1], c[2]
        ));
        b.add_css_class(&format!("swatch-{}-{}-{}", c[0], c[1], c[2]));
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        }
        let (s, k, hex, fl) = (s.clone(), keyboard.clone(), hex.clone(), flush.clone());
        b.connect_clicked(move |_| {
            edit(&s, |p| {
                p.lighting.color = c;
                p.lighting.rainbow = false;
            });
            s.borrow_mut().revision += 1;
            hex.set_text(&format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
            k.queue_draw();
            fl();
        });
        swatches.append(&b);
    }
    color_inputs.append(&swatches);
    color_inputs.append(&label("HEX COLOR", "eyebrow"));
    color_inputs.append(&hex);
    {
        let w = hex.clone();
        on_profile_change(s, &hex, move |p| {
            w.set_text(&format!(
                "#{:02X}{:02X}{:02X}",
                p.lighting.color[0], p.lighting.color[1], p.lighting.color[2]
            ))
        });
    }
    {
        let (s, k, st, fl) = (s.clone(), keyboard.clone(), status.clone(), flush.clone());
        hex.connect_changed(move |e| {
            let text = e.text();
            let t = text.trim_start_matches('#');
            if t.len() == 6
                && let Ok(c) = u32::from_str_radix(t, 16)
            {
                edit(&s, |p| {
                    p.lighting.color = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
                    if p.lighting.mode != 20 {
                        p.lighting.rainbow = false;
                    }
                });
                k.queue_draw();
                st.set_text("Color updated.");
                fl();
            }
        });
    }
    let choose = button("Open color picker", false);
    {
        let (s, hex) = (s.clone(), hex.clone());
        choose.connect_clicked(move |button| {
            let dialog = gtk::ColorDialog::builder()
                .title("Choose color")
                .with_alpha(false)
                .build();
            let c = current(&s).lighting.color;
            let rgba = gdk::RGBA::new(
                c[0] as f32 / 255.,
                c[1] as f32 / 255.,
                c[2] as f32 / 255.,
                1.,
            );
            let hex = hex.clone();
            dialog.choose_rgba(
                button.root().and_downcast::<gtk::Window>().as_ref(),
                Some(&rgba),
                None::<&gtk::gio::Cancellable>,
                move |result| {
                    if let Ok(c) = result {
                        hex.set_text(&format!(
                            "#{:02X}{:02X}{:02X}",
                            (c.red() * 255.) as u8,
                            (c.green() * 255.) as u8,
                            (c.blue() * 255.) as u8
                        ));
                    }
                },
            );
        });
    }
    color_inputs.append(&choose);
    pop_box.append(&color_inputs);

    // Custom mode painting controls inside the palette popover
    let custom_actions = row(6);
    custom_actions.set_homogeneous(true);
    let paint_one = button("Paint key", false);
    paint_one.add_css_class("action-small");
    let paint_all = button("Paint all", false);
    paint_all.add_css_class("action-small");
    let clear_paint = button("Clear", false);
    clear_paint.add_css_class("action-small");
    {
        let (s, st, k, fl) = (s.clone(), status.clone(), keyboard.clone(), flush.clone());
        paint_one.connect_clicked(move |_| {
            let id = s.borrow().selected;
            if let Some(id) = id {
                edit(&s, |p| {
                    p.colors.insert(id, p.lighting.color);
                    p.lighting.mode = 20;
                });
                s.borrow_mut().revision += 1;
                k.queue_draw();
                st.set_text("Key painted.");
                fl();
            } else {
                st.set_text("Click a key first.");
            }
        });
    }
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        paint_all.connect_clicked(move |_| {
            let keys: Vec<_> = model::layout()
                .into_iter()
                .filter(|key| state_key_available(&s, key.id))
                .collect();
            edit(&s, |p| {
                for k in keys {
                    p.colors.insert(k.id, p.lighting.color);
                }
                p.lighting.mode = 20;
            });
            s.borrow_mut().revision += 1;
            k.queue_draw();
            fl();
        });
    }
    {
        let (s, k, fl) = (s.clone(), keyboard.clone(), flush.clone());
        clear_paint.connect_clicked(move |_| {
            edit(&s, |p| p.colors.clear());
            k.queue_draw();
            fl();
        });
    }
    custom_actions.append(&paint_one);
    custom_actions.append(&paint_all);
    custom_actions.append(&clear_paint);
    pop_box.append(&custom_actions);

    let palette_note = label("", "subtle");
    palette_note.set_wrap(true);
    pop_box.append(&palette_note);
    popover.set_child(Some(&pop_box));

    // Open color palette popover when clicking the keyboard preview (clamped to avoid overflow)
    {
        let (s, pop, kb) = (s.clone(), popover.clone(), keyboard.clone());
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, x, y| {
            if s.borrow().snapshot.is_none()
                || super::keyboard::is_on_knob(kb.width() as f64, kb.height() as f64, x, y)
            {
                return;
            }
            let half_w = 148.0;
            let w = kb.width() as f64;
            let h = kb.height() as f64;
            let px = x.clamp(half_w, (w - half_w).max(half_w)) as i32;
            let py = y.clamp(12.0, (h - 24.0).max(12.0)) as i32;
            let rect = gdk::Rectangle::new(px, py, 1, 1);
            pop.set_pointing_to(Some(&rect));
            pop.popup();
        });
        keyboard.add_controller(click);
    }

    // Dynamic visibility & sensitivity update based on selected effect
    {
        let (
            s_upd,
            dir,
            preset,
            slots,
            secondary_box,
            secondary_icon,
            rainbow_row,
            color_inputs,
            custom_actions,
            note,
            speed_col,
        ) = (
            s.clone(),
            dir.clone(),
            preset.clone(),
            slots.clone(),
            secondary_box.clone(),
            secondary_icon.clone(),
            rainbow_row.clone(),
            color_inputs.clone(),
            custom_actions.clone(),
            palette_note.clone(),
            speed_col.clone(),
        );
        let update = move |mode: u8| {
            let caps = model::effect_controls(mode);
            // Hide speed vertical slider completely if effect has no speed control
            speed_col.set_visible(caps.speed);

            // Second top box: Direction vs Surmount Palette vs Custom Slot vs Hidden
            let is_surmount = mode == 17;
            let is_custom = mode == 20;
            dir.set_visible(caps.direction);
            preset.set_visible(is_surmount);
            slots.set_visible(is_custom);
            secondary_box.set_visible(caps.direction || is_surmount || is_custom);
            if is_surmount || is_custom {
                if let Some(tex) = &layers_tex {
                    secondary_icon.set_paintable(Some(tex));
                }
                secondary_icon.set_tooltip_text(Some(if is_surmount {
                    "Surmount palette"
                } else {
                    "Custom slot"
                }));
            } else {
                if let Some(tex) = &dir_tex {
                    secondary_icon.set_paintable(Some(tex));
                }
                secondary_icon.set_tooltip_text(Some("Direction"));
            }

            if caps.direction {
                let directions: &[&str] = match mode {
                    3 => &["Clockwise", "Counterclockwise"],
                    12 => &["Bottom to top", "Top to bottom"],
                    18 => &["Outside to inside", "Inside to outside"],
                    _ => &["Right to left", "Left to right"],
                };
                let direction = current(&s_upd).lighting.direction.min(1) as u32;
                let prev = s_upd.borrow().syncing;
                s_upd.borrow_mut().syncing = true;
                dir.set_model(Some(&gtk::StringList::new(directions)));
                dir.set_selected(direction);
                s_upd.borrow_mut().syncing = prev;
            }

            color_inputs.set_sensitive(caps.color);
            rainbow_row.set_visible(caps.rainbow);
            custom_actions.set_visible(is_custom);
            note.set_text(if !caps.color {
                "Built-in colors for this effect."
            } else if is_custom {
                "Pick a color, then click Paint key or Paint all."
            } else {
                "Turn off Rainbow to use the selected color."
            });
        };
        update(current(s).lighting.mode);
        let update_rc = Rc::new(update);
        {
            let u = update_rc.clone();
            modes.connect_selected_notify(move |d| {
                if let Some(e) = model::EFFECTS.get(d.selected() as usize) {
                    u(e.0);
                }
            });
        }
        {
            let u = update_rc.clone();
            on_profile_change(s, &modes, move |p| u(p.lighting.mode));
        }
    }

    page
}

