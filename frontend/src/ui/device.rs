use super::*;

pub(super) fn device_page(
    s: &Shared,
    tx: &mpsc::Sender<Job>,
    status: &gtk::Label,
    window: &gtk::ApplicationWindow,
) -> gtk::Box {
    const ICON_KB: &[u8] = include_bytes!("../../assets/icons/keyboard.svg");
    const ICON_REFRESH: &[u8] = include_bytes!("../../assets/icons/refresh.svg");
    const ICON_SETTINGS: &[u8] = include_bytes!("../../assets/icons/settings.svg");
    const ICON_SAVE: &[u8] = include_bytes!("../../assets/icons/save.svg");
    const ICON_RESTORE: &[u8] = include_bytes!("../../assets/icons/restore.svg");
    const ICON_LAYERS: &[u8] = include_bytes!("../../assets/icons/layers.svg");

    let page = column(16);
    let c = icon_card(ICON_KB, "Phantom TKL");
    let dev_info_row = row(8);
    dev_info_row.set_valign(gtk::Align::Center);
    let wait_spinner = gtk::Spinner::new();
    wait_spinner.set_spinning(true);
    wait_spinner.set_tooltip_text(Some("Waiting for device"));
    let details = label("", "muted");
    details.set_wrap(true);
    details.set_visible(false);
    dev_info_row.append(&wait_spinner);
    dev_info_row.append(&details);
    c.append(&dev_info_row);
    {
        let (s, d, sp) = (s.clone(), details.clone(), wait_spinner.clone());
        glib::timeout_add_local(Duration::from_secs(1), move || {
            if let Some(snapshot) = &s.borrow().snapshot {
                sp.set_spinning(false);
                sp.set_visible(false);
                d.set_text(&format!(
                    "{} key slots · {}-byte HID reports",
                    snapshot.info[5], 64
                ));
                d.set_visible(true);
            } else {
                d.set_visible(false);
                sp.set_visible(true);
                sp.set_spinning(true);
            }
            glib::ControlFlow::Continue
        });
    }
    let read = svg_button(ICON_REFRESH, "Read", false);
    read.set_halign(gtk::Align::Start);
    {
        let (s, tx, st) = (s.clone(), tx.clone(), status.clone());
        read.connect_clicked(move |_| start_job(&s, &tx, &st, Job::ReadLighting));
    }
    c.append(&read);
    page.append(&c);
    let lock_tex = gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!(
        "../../assets/icons/lock.svg"
    )))
    .ok();
    let unlock_tex = gdk::Texture::from_bytes(&glib::Bytes::from_static(include_bytes!(
        "../../assets/icons/unlock.svg"
    )))
    .ok();
    let system = icon_card(ICON_SETTINGS, "Settings");
    system.set_width_request(340);
    when_connected(s, &system);
    for (title, field) in [
        ("Lock Super key", 0),
        ("6-key rollover", 1),
        ("Swap WASD & arrows", 2),
    ] {
        let r = row(10);
        let lock_img = if field == 0 {
            let img = svg_icon(include_bytes!("../../assets/icons/unlock.svg"), "Super key lock");
            img.add_css_class("lock-icon");
            if current(s).win_lock {
                if let Some(tex) = &lock_tex {
                    img.set_paintable(Some(tex));
                }
                img.add_css_class("locked");
            }
            r.append(&img);
            Some(img)
        } else {
            None
        };
        let l = label(title, "");
        l.set_hexpand(true);
        r.append(&l);
        let sw = gtk::Switch::new();
        let p = current(s);
        sw.set_active(match field {
            0 => p.win_lock,
            1 => p.six_key_rollover,
            _ => p.swap_wasd,
        });
        {
            let (s, lock_img, lock_tex, unlock_tex) =
                (s.clone(), lock_img.clone(), lock_tex.clone(), unlock_tex.clone());
            sw.connect_active_notify(move |w| {
                let active = w.is_active();
                edit(&s, |p| match field {
                    0 => p.win_lock = active,
                    1 => p.six_key_rollover = active,
                    _ => p.swap_wasd = active,
                });
                if let Some(img) = &lock_img {
                    if active {
                        if let Some(tex) = &lock_tex {
                            img.set_paintable(Some(tex));
                        }
                        img.remove_css_class("unlocked");
                        img.add_css_class("locked");
                    } else {
                        if let Some(tex) = &unlock_tex {
                            img.set_paintable(Some(tex));
                        }
                        img.remove_css_class("locked");
                        img.add_css_class("unlocked");
                    }
                }
            });
        }
        {
            let w = sw.clone();
            on_profile_change(s, &sw, move |p| {
                w.set_active(match field {
                    0 => p.win_lock,
                    1 => p.six_key_rollover,
                    _ => p.swap_wasd,
                })
            });
        }
        r.append(&sw);
        system.append(&r);
    }
    let poll_row = row(10);
    poll_row.append(&label("Polling rate", "muted"));
    let polling = gtk::DropDown::from_strings(&["1000 Hz", "500 Hz", "250 Hz", "125 Hz"]);
    polling.set_width_request(140);
    polling.set_halign(gtk::Align::Start);
    polling.set_selected(current(s).polling_rate as u32);
    {
        let s = s.clone();
        polling.connect_selected_notify(move |w| edit(&s, |p| p.polling_rate = w.selected() as u8));
    }
    {
        let w = polling.clone();
        on_profile_change(s, &polling, move |p| w.set_selected(p.polling_rate as u32));
    }
    poll_row.append(&polling);
    system.append(&poll_row);
    let apply = svg_button(ICON_SAVE, "Apply", true);
    {
        let (s, tx, st) = (s.clone(), tx.clone(), status.clone());
        apply.connect_clicked(move |_| start_job(&s, &tx, &st, Job::System(current(&s))));
    }
    let unlock_win = svg_button(ICON_RESTORE, "Unlock Super", false);
    {
        let (s, tx, st) = (s.clone(), tx.clone(), status.clone());
        unlock_win.connect_clicked(move |_| {
            edit(&s, |p| p.win_lock = false);
            s.borrow_mut().revision += 1;
            start_job(&s, &tx, &st, Job::System(current(&s)));
        });
    }
    let btn_row = row(8);
    btn_row.append(&apply);
    btn_row.append(&unlock_win);
    system.append(&btn_row);
    page.append(&system);
    let appearance = icon_card(ICON_LAYERS, "Window");
    let frost = gtk::CheckButton::with_label("Frosted background");
    frost.set_active(window.has_css_class("frosted"));
    {
        let (window, status) = (window.clone(), status.clone());
        frost.connect_toggled(move |w| {
            if w.is_active() {
                window.add_css_class("frosted");
            } else {
                window.remove_css_class("frosted");
            }
            status_set(
                &status,
                model::atomic_json(&model::config_dir().join("appearance.json"), &w.is_active()),
                "Appearance saved.",
            );
        });
    }
    appearance.append(&frost);
    page.append(&appearance);
    let ver = label(&format!("v{}", env!("CARGO_PKG_VERSION")), "subtle");
    ver.set_halign(gtk::Align::Center);
    page.append(&ver);
    page
}

