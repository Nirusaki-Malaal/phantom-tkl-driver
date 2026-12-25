use super::*;

pub(super) fn keymap_page(s: &Shared, tx: &mpsc::Sender<Job>, status: &gtk::Label) -> gtk::Box {
    const ICON_KB: &[u8] = include_bytes!("../../assets/icons/keyboard.svg");
    const ICON_RESTORE: &[u8] = include_bytes!("../../assets/icons/restore.svg");
    const ICON_MACRO: &[u8] = include_bytes!("../../assets/icons/macro.svg");

    let page = column(0);
    page.set_vexpand(true);

    let kb = column(16);
    kb.add_css_class("keyboard-card");
    kb.set_vexpand(true);

    let hdr = row(12);
    hdr.set_valign(gtk::Align::Center);
    hdr.append(&svg_icon(ICON_KB, "Keymap"));
    let htitle = label("KEYMAP", "eyebrow");
    htitle.set_hexpand(true);
    hdr.append(&htitle);

    let apply = svg_button(include_bytes!("../../assets/icons/save.svg"), "Apply", true);
    when_connected(s, &apply);
    {
        let (s, tx, st) = (s.clone(), tx.clone(), status.clone());
        apply.connect_clicked(move |_| start_job(&s, &tx, &st, Job::Keys(current(&s))));
    }
    hdr.append(&apply);
    kb.append(&hdr);

    let keys = keyboard_view(s, true);
    keys.set_hexpand(true);
    keys.set_vexpand(true);
    kb.append(&keys);
    page.append(&kb);

    // Floating assignment popover anchored to the clicked key (clamped so it never overflows right)
    let popover = gtk::Popover::new();
    popover.set_parent(&keys);
    popover.set_has_arrow(true);
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Bottom);

    let pop_box = column(10);
    pop_box.add_css_class("popover-palette");
    pop_box.set_width_request(264);
    when_connected(s, &pop_box);

    let selected_lbl = label("Select a key", "section-title");
    pop_box.append(&selected_lbl);

    let choices = model::layout();
    let mut labels: Vec<String> = choices
        .iter()
        .filter(|k| k.id != 110)
        .map(|k| format!("Key · {}", k.label))
        .collect();
    let base = labels.len();
    labels.extend(
        [
            "Media · Play / pause",
            "Media · Next track",
            "Media · Previous track",
            "Media · Volume up",
            "Media · Volume down",
            "Media · Mute",
            "Disabled",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    let names: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let targets = gtk::DropDown::from_strings(&names);
    targets.set_enable_search(true);
    pop_box.append(&targets);

    let assign_row = row(8);
    let set = button("Assign", true);
    {
        let (s, st, targets, k, pop) = (
            s.clone(),
            status.clone(),
            targets.clone(),
            keys.clone(),
            popover.clone(),
        );
        set.connect_clicked(move |_| {
            let Some(id) = s.borrow().selected else {
                st.set_text("Select a key first.");
                return;
            };
            if id == 110 {
                st.set_text("Fn is reserved by the keyboard firmware.");
                return;
            }
            let n = targets.selected() as usize;
            let assignment = if n < base {
                let layout_keys: Vec<_> = model::layout()
                    .into_iter()
                    .filter(|k| k.id != 110)
                    .collect();
                let b = layout_keys[n].assignment.to_be_bytes();
                [b[1], b[2], b[3]]
            } else {
                match n - base {
                    0 => [0x30, 0xcd, 0],
                    1 => [0x30, 0xb5, 0],
                    2 => [0x30, 0xb6, 0],
                    3 => [0x30, 0xe9, 0],
                    4 => [0x30, 0xea, 0],
                    5 => [0x30, 0xe2, 0],
                    _ => [0x20, 0, 0],
                }
            };
            edit(&s, |p| {
                p.assignments.insert(id, assignment);
            });
            k.queue_draw();
            pop.popdown();
            st.set_text("Assignment staged. Click Apply.");
        });
    }
    let reset = svg_button(ICON_RESTORE, "Reset", false);
    {
        let (s, st, k, pop) = (s.clone(), status.clone(), keys.clone(), popover.clone());
        reset.connect_clicked(move |_| {
            if let Some(id) = s.borrow().selected {
                edit(&s, |p| {
                    p.assignments.remove(&id);
                });
                k.queue_draw();
                pop.popdown();
                st.set_text("Default assignment staged.");
            }
        });
    }
    assign_row.append(&set);
    assign_row.append(&reset);
    pop_box.append(&assign_row);

    let macro_dropdown = gtk::DropDown::from_strings(&["No macros"]);
    macro_dropdown.set_hexpand(true);
    let refresh_macro_dropdown = {
        let macro_dropdown = macro_dropdown.clone();
        move |p: &Profile| {
            let names: Vec<String> = p
                .macros
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{:02} · {}", i + 1, m.name))
                .collect();
            let name_slices: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            macro_dropdown.set_model(Some(&gtk::StringList::new(if name_slices.is_empty() {
                &["No macros"]
            } else {
                &name_slices
            })));
            macro_dropdown.set_sensitive(!names.is_empty());
        }
    };
    refresh_macro_dropdown(&current(s));
    on_profile_change(s, &macro_dropdown, refresh_macro_dropdown);

    let mr = row(8);
    mr.set_valign(gtk::Align::Center);
    mr.append(&svg_icon(ICON_MACRO, "Macro"));
    mr.append(&macro_dropdown);
    let assign_macro = button("Bind", false);
    {
        let (s, st, macro_dropdown, k, pop) = (
            s.clone(),
            status.clone(),
            macro_dropdown.clone(),
            keys.clone(),
            popover.clone(),
        );
        assign_macro.connect_clicked(move |_| {
            let Some(id) = s.borrow().selected else {
                st.set_text("Select a key first.");
                return;
            };
            let n = macro_dropdown.selected() as usize;
            if id == 110 || n >= current(&s).macros.len() {
                st.set_text("Choose an existing macro and a key other than Fn.");
                return;
            }
            edit(&s, |p| {
                p.assignments.insert(id, [0x70, n as u8, 1]);
            });
            k.queue_draw();
            pop.popdown();
            st.set_text("Macro assignment staged.");
        });
    }
    mr.append(&assign_macro);
    pop_box.append(&mr);

    popover.set_child(Some(&pop_box));

    {
        let (s, pop, selected_lbl, k) = (
            s.clone(),
            popover.clone(),
            selected_lbl.clone(),
            keys.clone(),
        );
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, x, y| {
            if super::keyboard::is_on_knob(k.width() as f64, k.height() as f64, x, y) {
                return;
            }
            let Some(id) = s.borrow().selected else {
                return;
            };
            let key_label = model::layout()
                .iter()
                .find(|key| key.id == id)
                .map(|key| key.label.clone())
                .unwrap_or_else(|| "Key".to_string());
            selected_lbl.set_text(&if id == 110 {
                "Fn (reserved by firmware)".to_string()
            } else {
                format!("Key: {key_label}")
            });
            // Clamp pointing_to x so the 264px popover never overflows past the right edge
            let max_x = (k.width() as f64 - 140.0).max(16.0);
            let cx = x.clamp(16.0, max_x) as i32;
            let cy = y.clamp(12.0, (k.height() as f64 - 12.0).max(12.0)) as i32;
            let rect = gdk::Rectangle::new(cx, cy, 1, 1);
            pop.set_pointing_to(Some(&rect));
            pop.popup();
        });
        keys.add_controller(click);
    }

    page
}
