use super::*;

#[derive(Clone)]
struct MacroEditorWidgets {
    s: Shared,
    status: gtk::Label,
    name_entry: gtk::Entry,
    text_view: gtk::TextView,
    events: Rc<RefCell<Vec<MacroEvent>>>,
    editing_index: Rc<RefCell<Option<usize>>>,
    editor_title: gtk::Label,
    save_btn: gtk::Button,
    save_as_new_btn: gtk::Button,
    seq_preview: gtk::Label,
    player: Rc<RefCell<crate::playback::Player>>,
    playback_status: gtk::Label,
    repeats: gtk::SpinButton,
    countdown: gtk::SpinButton,
    list: gtk::Box,
}

pub(super) fn macros_page(s: &Shared, status: &gtk::Label, window: &gtk::ApplicationWindow) -> gtk::Box {
    let player = Rc::new(RefCell::new(crate::playback::Player::default()));
    let bg_recorder = Rc::new(RefCell::new(
        Option::<crate::playback::BackgroundRecorder>::None,
    ));
    let in_win_rec = Rc::new(RefCell::new(Option::<std::time::Instant>::None));
    let events = Rc::new(RefCell::new(Vec::<MacroEvent>::new()));
    let editing_index = Rc::new(RefCell::new(Option::<usize>::None));

    const ICON_MACRO: &[u8] = include_bytes!("../../assets/icons/macro.svg");
    const ICON_PLUS: &[u8] = include_bytes!("../../assets/icons/plus.svg");
    const ICON_RECORD: &[u8] = include_bytes!("../../assets/icons/record.svg");
    const ICON_STOP: &[u8] = include_bytes!("../../assets/icons/stop.svg");
    const ICON_PLAY: &[u8] = include_bytes!("../../assets/icons/play.svg");
    const ICON_SAVE: &[u8] = include_bytes!("../../assets/icons/save.svg");
    const ICON_TRASH: &[u8] = include_bytes!("../../assets/icons/trash.svg");
    const ICON_COPY: &[u8] = include_bytes!("../../assets/icons/copy.svg");

    let page = column(16);

    // 1. TOP CARD: Macro Library
    let lib_card = icon_card(ICON_MACRO, "Macros");
    let list = column(6);
    list.set_width_request(520);
    lib_card.append(&list);
    page.append(&lib_card);

    // 2. MIDDLE CARD: Unified Macro Editor
    let editor_card = icon_card(include_bytes!("../../assets/icons/edit.svg"), "Editor");
    let editor_title = label("New macro", "muted");
    editor_card.append(&editor_title);

    let name_row = row(8);
    let name_entry = gtk::Entry::builder()
        .placeholder_text("Macro name")
        .text("My macro")
        .width_request(240)
        .halign(gtk::Align::Start)
        .build();
    let new_btn = svg_button(ICON_PLUS, "New", false);
    name_row.append(&name_entry);
    name_row.append(&new_btn);
    editor_card.append(&name_row);

    // Sequence preview
    let seq_preview = label("No actions yet.", "macro-keys");
    seq_preview.set_wrap(true);
    editor_card.append(&seq_preview);

    // Recording bar
    let rec_bar = row(10);
    let record_btn = svg_button(ICON_RECORD, "Record", false);
    record_btn.set_valign(gtk::Align::Center);
    let bg_switch = gtk::Switch::new();
    bg_switch.set_active(true);
    bg_switch.set_valign(gtk::Align::Center);
    let bg_label = label("Global capture", "muted");
    bg_label.set_valign(gtk::Align::Center);
    rec_bar.append(&record_btn);
    rec_bar.append(&bg_switch);
    rec_bar.append(&bg_label);
    editor_card.append(&rec_bar);

    // Recording active banner
    let rec_banner = label("Recording — click Stop when finished.", "recording-banner");
    rec_banner.set_visible(false);
    rec_banner.set_wrap(true);
    editor_card.append(&rec_banner);

    // Monospace text view
    let text_view = gtk::TextView::new();
    text_view.set_monospace(true);
    text_view.set_width_request(520);
    text_view.set_height_request(124);
    text_view.buffer().set_text("down 4 0\nup 4 100");
    editor_card.append(&text_view);

    // Text buffer live preview sync
    {
        let seq_preview = seq_preview.clone();
        text_view.buffer().connect_changed(move |buf| {
            let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
            if let Ok(evs) = parse_macro(&text) {
                seq_preview.set_text(&visual_sequence_summary(&evs));
            }
        });
    }

    // Save & Action buttons
    let save_actions = row(8);
    let save_btn = svg_button(ICON_SAVE, "Save", true);
    let save_as_new_btn = svg_button(ICON_COPY, "Save copy", false);
    save_as_new_btn.set_visible(false);
    let clear_btn = svg_button(ICON_TRASH, "Clear", false);
    save_actions.append(&save_btn);
    save_actions.append(&save_as_new_btn);
    save_actions.append(&clear_btn);
    editor_card.append(&save_actions);
    page.append(&editor_card);

    // 3. BOTTOM CARD: Playback Testing (matched to 520px width, Play/Stop stacked vertically)
    let playback_card = icon_card(ICON_PLAY, "Test");
    let test_body = row(14);
    test_body.set_width_request(520);

    let test_inputs = column(10);
    test_inputs.set_hexpand(true);
    let choices = gtk::DropDown::from_strings(&["No macros"]);
    choices.set_width_request(220);
    choices.set_halign(gtk::Align::Start);
    test_inputs.append(&choices);

    let spin_row = row(10);
    let repeats = gtk::SpinButton::with_range(1., 100., 1.);
    let countdown = gtk::SpinButton::with_range(1., 10., 1.);
    countdown.set_value(2.);
    spin_row.append(&label("Repeats", "muted"));
    spin_row.append(&repeats);
    spin_row.append(&label("Delay (s)", "muted"));
    spin_row.append(&countdown);
    test_inputs.append(&spin_row);

    let play_btns = column(8);
    play_btns.set_valign(gtk::Align::Center);
    let play_btn = svg_button(ICON_PLAY, "Play", true);
    play_btn.set_width_request(110);
    let stop_btn = svg_button(ICON_STOP, "Stop", false);
    stop_btn.set_width_request(110);
    play_btns.append(&play_btn);
    play_btns.append(&stop_btn);

    test_body.append(&test_inputs);
    test_body.append(&play_btns);
    playback_card.append(&test_body);

    let playback_status = label("", "muted");
    playback_status.set_wrap(true);
    playback_status.set_visible(false);
    playback_card.append(&playback_status);
    page.append(&playback_card);

    // Context bundle for macro operations
    let ctx = MacroEditorWidgets {
        s: s.clone(),
        status: status.clone(),
        name_entry: name_entry.clone(),
        text_view: text_view.clone(),
        events: events.clone(),
        editing_index: editing_index.clone(),
        editor_title: editor_title.clone(),
        save_btn: save_btn.clone(),
        save_as_new_btn: save_as_new_btn.clone(),
        seq_preview: seq_preview.clone(),
        player: player.clone(),
        playback_status: playback_status.clone(),
        repeats: repeats.clone(),
        countdown: countdown.clone(),
        list: list.clone(),
    };

    refresh_macros(&ctx);

    // Profile change listener
    {
        let ctx = ctx.clone();
        let choices = choices.clone();
        on_profile_change(s, &list, move |p| {
            refresh_macros(&ctx);
            let sel = choices
                .selected()
                .min(p.macros.len().saturating_sub(1) as u32);
            let names: Vec<_> = p.macros.iter().map(|m| m.name.as_str()).collect();
            choices.set_model(Some(&gtk::StringList::new(if names.is_empty() {
                &["No macros"]
            } else {
                &names
            })));
            choices.set_selected(sel);
            choices.set_sensitive(!names.is_empty());
        });
    }

    // New macro button
    {
        let ctx = ctx.clone();
        new_btn.connect_clicked(move |_| {
            reset_macro_editor(&ctx);
            ctx.status.set_text("Switched to new macro mode.");
        });
    }

    // Clear editor button
    {
        let ctx = ctx.clone();
        clear_btn.connect_clicked(move |_| {
            ctx.text_view.buffer().set_text("");
            ctx.events.borrow_mut().clear();
            ctx.seq_preview.set_text("Editor cleared.");
        });
    }

    // Save macro handler
    let save_logic = {
        let ctx = ctx.clone();
        let choices = choices.clone();
        Rc::new(move |force_new: bool| {
            let buffer = ctx.text_view.buffer();
            let input = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            let result = (|| -> anyhow::Result<String> {
                let events = parse_macro(&input)?;
                anyhow::ensure!(
                    !events.is_empty(),
                    "Macro sequence has no valid key actions"
                );
                let mut p = current(&ctx.s);
                let cur_edit = if force_new {
                    None
                } else {
                    *ctx.editing_index.borrow()
                };
                let raw_name = ctx.name_entry.text().to_string();
                let safe_name = deduplicate_macro_name(&p.macros, &raw_name, cur_edit);

                let mac = Macro {
                    name: safe_name.clone(),
                    events,
                };

                if let Some(idx) = cur_edit {
                    if idx < p.macros.len() {
                        p.macros[idx] = mac;
                    } else {
                        p.macros.push(mac);
                        *ctx.editing_index.borrow_mut() = None;
                    }
                } else {
                    p.macros.push(mac);
                    *ctx.editing_index.borrow_mut() = Some(p.macros.len() - 1);
                }

                p.validate()?;
                edit(&ctx.s, |old| *old = p);
                ctx.s.borrow().library.save()?;
                ctx.s.borrow_mut().revision += 1;
                ctx.name_entry.set_text(&safe_name);
                ctx.editor_title
                    .set_text(&format!("Editing: {safe_name}"));
                set_svg_button(&ctx.save_btn, include_bytes!("../../assets/icons/save.svg"), "Update");
                ctx.save_as_new_btn.set_visible(true);
                refresh_macros(&ctx);

                // Update choices dropdown
                let p_curr = current(&ctx.s);
                let names: Vec<_> = p_curr.macros.iter().map(|m| m.name.as_str()).collect();
                choices.set_model(Some(&gtk::StringList::new(&names)));
                if let Some(idx) = *ctx.editing_index.borrow() {
                    choices.set_selected(idx as u32);
                }
                choices.set_sensitive(true);

                Ok(safe_name)
            })();

            match result {
                Ok(name) => {
                    ctx.status
                        .set_text(&format!("Macro '{name}' saved successfully."));
                }
                Err(e) => {
                    ctx.status.set_text(&format!("Save failed: {e:#}"));
                }
            }
        })
    };

    {
        let save_logic = save_logic.clone();
        save_btn.connect_clicked(move |_| save_logic(false));
    }
    {
        let save_logic = save_logic.clone();
        save_as_new_btn.connect_clicked(move |_| save_logic(true));
    }

    // In-window key capture controller (fallback or explicit in-window mode)
    let capture = gtk::EventControllerKey::new();
    capture.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (in_win_rec, events, text_view, seq_preview) = (
            in_win_rec.clone(),
            events.clone(),
            text_view.clone(),
            seq_preview.clone(),
        );
        capture.connect_key_pressed(move |_, key, _, _| {
            let last = *in_win_rec.borrow();
            if let Some(last) = last {
                if let Some(usage) = gdk_usage(key) {
                    let delay = last.elapsed().as_millis().min(65535) as u16;
                    *in_win_rec.borrow_mut() = Some(std::time::Instant::now());
                    if !events
                        .borrow()
                        .iter()
                        .rev()
                        .find(|e| e.usage == usage)
                        .is_some_and(|e| e.down)
                    {
                        events.borrow_mut().push(MacroEvent {
                            delay_ms: delay,
                            usage,
                            down: true,
                        });
                        text_view.buffer().set_text(&macro_text(&events.borrow()));
                        seq_preview.set_text(&visual_sequence_summary(&events.borrow()));
                    }
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let (in_win_rec, events, text_view, seq_preview) = (
            in_win_rec.clone(),
            events.clone(),
            text_view.clone(),
            seq_preview.clone(),
        );
        capture.connect_key_released(move |_, key, _, _| {
            let last = *in_win_rec.borrow();
            if let Some(last) = last
                && let Some(usage) = gdk_usage(key)
            {
                let delay = last.elapsed().as_millis().min(65535) as u16;
                *in_win_rec.borrow_mut() = Some(std::time::Instant::now());
                events.borrow_mut().push(MacroEvent {
                    delay_ms: delay,
                    usage,
                    down: false,
                });
                text_view.buffer().set_text(&macro_text(&events.borrow()));
                seq_preview.set_text(&visual_sequence_summary(&events.borrow()));
            }
        });
    }

    // Record button handler
    {
        let (
            bg_recorder,
            in_win_rec,
            events,
            player,
            window,
            capture,
            record_btn,
            rec_banner,
            bg_switch,
            text_view,
            seq_preview,
            status,
        ) = (
            bg_recorder.clone(),
            in_win_rec.clone(),
            events.clone(),
            player.clone(),
            window.clone(),
            capture.clone(),
            record_btn.clone(),
            rec_banner.clone(),
            bg_switch.clone(),
            text_view.clone(),
            seq_preview.clone(),
            status.clone(),
        );
        record_btn.connect_clicked(move |b| {
            if player.borrow().is_running() {
                status.set_text("Stop playback before recording.");
                return;
            }

            let is_recording = bg_recorder.borrow().is_some() || in_win_rec.borrow().is_some();

            if is_recording {
                // Stop recording
                if let Some(mut rec) = bg_recorder.borrow_mut().take() {
                    rec.stop();
                }
                if in_win_rec.borrow().is_some() {
                    window.remove_controller(&capture);
                    *in_win_rec.borrow_mut() = None;
                }

                // Sanitize recorded sequence so no unclosed keys remain
                let fixed = model::sanitize_events(&events.borrow());
                *events.borrow_mut() = fixed;
                text_view.buffer().set_text(&macro_text(&events.borrow()));
                seq_preview.set_text(&visual_sequence_summary(&events.borrow()));

                set_svg_button(b, ICON_RECORD, "Record");
                b.remove_css_class("danger");
                rec_banner.set_visible(false);
                status.set_text(&format!(
                    "Recording stopped. {} actions captured. Review or save.",
                    events.borrow().len()
                ));
            } else {
                // Start recording
                events.borrow_mut().clear();
                text_view.buffer().set_text("");
                seq_preview.set_text("Recording in progress…");

                if bg_switch.is_active() {
                    match crate::playback::BackgroundRecorder::start() {
                        Ok((rx, rec)) => {
                            *bg_recorder.borrow_mut() = Some(rec);
                            set_svg_button(b, ICON_STOP, "Stop");
                            b.add_css_class("danger");
                            rec_banner.set_text("Global recording — switch to any app and type.");
                            rec_banner.set_visible(true);
                            status.set_text("Recording system-wide keystrokes.");

                            let bg_recorder = bg_recorder.clone();
                            let events = events.clone();
                            let text_view = text_view.clone();
                            let seq_preview = seq_preview.clone();
                            let rec_banner = rec_banner.clone();
                            glib::timeout_add_local(Duration::from_millis(30), move || {
                                while let Ok(ev) = rx.try_recv() {
                                    events.borrow_mut().push(ev);
                                    text_view.buffer().set_text(&macro_text(&events.borrow()));
                                    seq_preview.set_text(&visual_sequence_summary(&events.borrow()));
                                    rec_banner.set_text(&format!(
                                        "● Recording active (global) — {} actions captured. Click Stop when done.",
                                        events.borrow().len()
                                    ));
                                }
                                if bg_recorder.borrow().is_none() {
                                    glib::ControlFlow::Break
                                } else {
                                    glib::ControlFlow::Continue
                                }
                            });
                        }
                        Err(e) => {
                            // Fallback to in-window capture if evdev access fails
                            *in_win_rec.borrow_mut() = Some(std::time::Instant::now());
                            window.add_controller(capture.clone());
                            set_svg_button(b, ICON_STOP, "Stop");
                            b.add_css_class("danger");
                            rec_banner.set_text(&format!(
                                "Window-only recording ({e}). Click Stop when done."
                            ));
                            rec_banner.set_visible(true);
                            status.set_text("Recording in this window only.");
                        }
                    }
                } else {
                    *in_win_rec.borrow_mut() = Some(std::time::Instant::now());
                    window.add_controller(capture.clone());
                    set_svg_button(b, ICON_STOP, "Stop");
                    b.add_css_class("danger");
                    rec_banner.set_text("Window recording — click Stop when finished.");
                    rec_banner.set_visible(true);
                    status.set_text("Recording keys in this window.");
                }
            }
        });
    }

    // Window close cleanup
    {
        let (player, window, capture, in_win_rec, bg_recorder) = (
            player.clone(),
            window.clone(),
            capture.clone(),
            in_win_rec.clone(),
            bg_recorder.clone(),
        );
        let w = window.clone();
        window.connect_close_request(move |_| {
            if let Some(mut r) = bg_recorder.borrow_mut().take() {
                r.stop();
            }
            if in_win_rec.borrow().is_some() {
                w.remove_controller(&capture);
            }
            player.borrow_mut().shutdown();
            glib::Propagation::Proceed
        });
    }

    // Playback card play button
    {
        let (s, player, pb_st, repeats, countdown, choices, bg_recorder, in_win_rec) = (
            s.clone(),
            player.clone(),
            playback_status.clone(),
            repeats.clone(),
            countdown.clone(),
            choices.clone(),
            bg_recorder.clone(),
            in_win_rec.clone(),
        );
        play_btn.connect_clicked(move |_| {
            if bg_recorder.borrow().is_some() || in_win_rec.borrow().is_some() {
                pb_st.set_visible(true);
                pb_st.set_text("Stop recording before playback.");
                return;
            }
            let Some(mac) = current(&s).macros.get(choices.selected() as usize).cloned() else {
                pb_st.set_visible(true);
                pb_st.set_text("Save a macro first, then select it here.");
                return;
            };
            play_macro_sequence(
                &player,
                mac,
                repeats.value_as_int() as u32,
                countdown.value_as_int() as u32,
                &pb_st,
            );
        });
    }

    // Playback card stop button
    {
        let player = player.clone();
        stop_btn.connect_clicked(move |_| player.borrow().stop());
    }

    page
}

fn play_macro_sequence(
    player: &Rc<RefCell<crate::playback::Player>>,
    mac: Macro,
    repeats: u32,
    countdown: u32,
    playback_status: &gtk::Label,
) {
    if player.borrow().is_running() {
        player.borrow().stop();
    }
    playback_status.set_visible(true);
    match player.borrow_mut().start(mac, repeats, countdown) {
        Err(e) => playback_status.set_text(&format!("{e:#}")),
        Ok(rx) => {
            playback_status.set_text("Preparing playback…");
            let st = playback_status.clone();
            glib::timeout_add_local(Duration::from_millis(40), move || {
                loop {
                    match rx.try_recv() {
                        Ok(crate::playback::Progress::Countdown(n)) => {
                            st.set_text(&format!(
                                "Starting in {n}s — switch to your destination window now."
                            ));
                        }
                        Ok(crate::playback::Progress::Playing(n, total)) => {
                            st.set_text(&format!("Playing repeat {n} of {total}…"));
                        }
                        Ok(crate::playback::Progress::Finished(result)) => {
                            st.set_text(&match result {
                                Ok(true) => "Playback finished successfully.".into(),
                                Ok(false) => "Playback stopped. Held keys released.".into(),
                                Err(e) => e,
                            });
                            return glib::ControlFlow::Break;
                        }
                        Err(mpsc::TryRecvError::Empty) => {
                            return glib::ControlFlow::Continue;
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            return glib::ControlFlow::Break;
                        }
                    }
                }
            });
        }
    }
}

fn refresh_macros(ctx: &MacroEditorWidgets) {
    while let Some(c) = ctx.list.first_child() {
        ctx.list.remove(&c);
    }
    let p = current(&ctx.s);
    if p.macros.is_empty() {
        let empty = label("No macros saved yet.", "muted");
        empty.set_halign(gtk::Align::Start);
        ctx.list.append(&empty);
        return;
    }

    const ICON_PLAY: &[u8] = include_bytes!("../../assets/icons/play.svg");
    const ICON_EDIT: &[u8] = include_bytes!("../../assets/icons/edit.svg");
    const ICON_TRASH: &[u8] = include_bytes!("../../assets/icons/trash.svg");

    for (i, m) in p.macros.iter().enumerate() {
        let r = row(12);
        r.add_css_class("macro-row");

        let badge = label(&format!("{:02}", i + 1), "macro-badge");
        r.append(&badge);

        let info = column(2);
        info.set_hexpand(true);
        let title_lbl = label(&m.name, "section-title");
        let desc_lbl = label(&model::event_summary(&m.events), "macro-keys");
        info.append(&title_lbl);
        info.append(&desc_lbl);
        r.append(&info);

        let actions = row(6);
        let play_btn = svg_button(ICON_PLAY, "", false);
        play_btn.set_tooltip_text(Some("Play"));
        play_btn.add_css_class("action-small");
        let edit_btn = svg_button(ICON_EDIT, "", false);
        edit_btn.set_tooltip_text(Some("Edit"));
        edit_btn.add_css_class("action-small");
        let del_btn = svg_button(ICON_TRASH, "", false);
        del_btn.set_tooltip_text(Some("Delete"));
        del_btn.add_css_class("action-small");
        del_btn.add_css_class("danger");

        // Play handler
        {
            let player = ctx.player.clone();
            let pb_st = ctx.playback_status.clone();
            let mac = m.clone();
            let rep = ctx.repeats.value_as_int() as u32;
            let cd = ctx.countdown.value_as_int() as u32;
            play_btn.connect_clicked(move |_| {
                play_macro_sequence(&player, mac.clone(), rep, cd, &pb_st);
            });
        }

        // Edit handler
        {
            let ctx = ctx.clone();
            let mac = m.clone();
            edit_btn.connect_clicked(move |_| {
                *ctx.editing_index.borrow_mut() = Some(i);
                ctx.name_entry.set_text(&mac.name);
                ctx.text_view.buffer().set_text(&macro_text(&mac.events));
                *ctx.events.borrow_mut() = mac.events.clone();
                ctx.editor_title
                    .set_text(&format!("Editing: {}", mac.name));
                set_svg_button(&ctx.save_btn, include_bytes!("../../assets/icons/save.svg"), "Update");
                ctx.save_as_new_btn.set_visible(true);
                ctx.seq_preview
                    .set_text(&visual_sequence_summary(&mac.events));
                ctx.status
                    .set_text(&format!("Loaded '{}' into editor.", mac.name));
            });
        }

        // Delete handler
        {
            let ctx = ctx.clone();
            let mac_name = m.name.clone();
            del_btn.connect_clicked(move |_| {
                let mut p = current(&ctx.s);
                if i < p.macros.len() {
                    p.macros.remove(i);
                    // Remap assignments referencing macros
                    let mut keys_to_remove = Vec::new();
                    for (&id, assignment) in p.assignments.iter_mut() {
                        if assignment[0] == 0x70 {
                            let assigned = assignment[1] as usize;
                            if assigned == i {
                                keys_to_remove.push(id);
                            } else if assigned > i {
                                assignment[1] -= 1;
                            }
                        }
                    }
                    for id in keys_to_remove {
                        p.assignments.remove(&id);
                    }
                    edit(&ctx.s, |old| *old = p);
                    let _ = ctx.s.borrow().library.save();
                    ctx.s.borrow_mut().revision += 1;

                    let mut cur_edit = ctx.editing_index.borrow_mut();
                    if *cur_edit == Some(i) {
                        *cur_edit = None;
                        drop(cur_edit);
                        reset_macro_editor(&ctx);
                    } else if let Some(ref mut idx) = *cur_edit
                        && *idx > i
                    {
                        *idx -= 1;
                    }
                    ctx.status.set_text(&format!("Macro '{mac_name}' removed."));
                    refresh_macros(&ctx);
                }
            });
        }

        actions.append(&play_btn);
        actions.append(&edit_btn);
        actions.append(&del_btn);
        r.append(&actions);

        ctx.list.append(&r);
    }
}

fn reset_macro_editor(ctx: &MacroEditorWidgets) {
    *ctx.editing_index.borrow_mut() = None;
    ctx.name_entry.set_text("");
    ctx.name_entry.set_placeholder_text(Some("Macro name"));
    ctx.text_view.buffer().set_text("");
    ctx.events.borrow_mut().clear();
    ctx.editor_title.set_text("New macro");
    set_svg_button(&ctx.save_btn, include_bytes!("../../assets/icons/save.svg"), "Save");
    ctx.save_as_new_btn.set_visible(false);
    ctx.seq_preview.set_text("No actions yet.");
}

fn deduplicate_macro_name(existing: &[Macro], name: &str, exclude_idx: Option<usize>) -> String {
    let trimmed = name.trim();
    let base_name = if trimmed.is_empty() {
        "Macro".to_string()
    } else {
        trimmed.to_string()
    };

    let name_taken = |n: &str| {
        existing.iter().enumerate().any(|(i, m)| {
            if Some(i) == exclude_idx {
                false
            } else {
                m.name.eq_ignore_ascii_case(n)
            }
        })
    };

    if !name_taken(&base_name) {
        return base_name;
    }

    for counter in 2..=250 {
        let candidate = format!("{base_name} ({counter})");
        if !name_taken(&candidate) {
            return candidate;
        }
    }

    format!(
        "{base_name} ({})",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    )
}

fn visual_sequence_summary(events: &[MacroEvent]) -> String {
    if events.is_empty() {
        return "No actions recorded yet.".into();
    }
    let total_ms: u32 = events.iter().map(|e| e.delay_ms as u32).sum();
    let mut parts = Vec::new();
    for e in events.iter().take(10) {
        let name = model::usage_name(e.usage);
        let arrow = if e.down { "↓" } else { "↑" };
        parts.push(format!("{name}{arrow} ({}ms)", e.delay_ms));
    }
    if events.len() > 10 {
        parts.push(format!("… +{} more", events.len() - 10));
    }
    format!(
        "{} actions ({}ms) · {}",
        events.len(),
        total_ms,
        parts.join(" → ")
    )
}

fn macro_text(events: &[MacroEvent]) -> String {
    events
        .iter()
        .map(|e| {
            format!(
                "{} {} {}",
                if e.down { "down" } else { "up" },
                e.usage,
                e.delay_ms
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_macro(text: &str) -> anyhow::Result<Vec<MacroEvent>> {
    let mut raw_events = Vec::new();
    for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let p: Vec<_> = line.split_whitespace().collect();
        anyhow::ensure!(
            p.len() == 3 && matches!(p[0], "down" | "up"),
            "Line {}: use 'down <key> <delay>' or 'up <key> <delay>'",
            i + 1
        );
        let usage = if let Ok(u) = p[1].parse::<u8>() {
            u
        } else {
            let target = p[1].to_ascii_lowercase();
            let mut found = None;
            for u in 4..=231 {
                if model::usage_name(u).to_ascii_lowercase() == target {
                    found = Some(u);
                    break;
                }
            }
            found.ok_or_else(|| anyhow::anyhow!("Line {}: unknown key '{}'", i + 1, p[1]))?
        };
        let delay_ms: u16 = p[2]
            .parse()
            .context(format!("Line {}: invalid delay", i + 1))?;
        raw_events.push(MacroEvent {
            down: p[0] == "down",
            usage,
            delay_ms,
        });
    }
    let sanitized = model::sanitize_events(&raw_events);
    anyhow::ensure!(!sanitized.is_empty(), "Macro has no valid key actions");
    Ok(sanitized)
}

fn gdk_usage(key: gdk::Key) -> Option<u8> {
    if let Some(c) = key.to_unicode() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() {
            return Some(c as u8 - b'a' + 4);
        }
        if ('1'..='9').contains(&c) {
            return Some(c as u8 - b'1' + 0x1e);
        }
        if c == '0' {
            return Some(0x27);
        }
    }
    match key {
        gdk::Key::Return => Some(0x28),
        gdk::Key::Escape => Some(0x29),
        gdk::Key::BackSpace => Some(0x2a),
        gdk::Key::Tab => Some(0x2b),
        gdk::Key::space => Some(0x2c),
        gdk::Key::minus => Some(0x2d),
        gdk::Key::equal => Some(0x2e),
        gdk::Key::bracketleft => Some(0x2f),
        gdk::Key::bracketright => Some(0x30),
        gdk::Key::backslash => Some(0x31),
        gdk::Key::semicolon => Some(0x33),
        gdk::Key::apostrophe => Some(0x34),
        gdk::Key::grave => Some(0x35),
        gdk::Key::comma => Some(0x36),
        gdk::Key::period => Some(0x37),
        gdk::Key::slash => Some(0x38),
        gdk::Key::Caps_Lock => Some(0x39),
        gdk::Key::F1 => Some(0x3a),
        gdk::Key::F2 => Some(0x3b),
        gdk::Key::F3 => Some(0x3c),
        gdk::Key::F4 => Some(0x3d),
        gdk::Key::F5 => Some(0x3e),
        gdk::Key::F6 => Some(0x3f),
        gdk::Key::F7 => Some(0x40),
        gdk::Key::F8 => Some(0x41),
        gdk::Key::F9 => Some(0x42),
        gdk::Key::F10 => Some(0x43),
        gdk::Key::F11 => Some(0x44),
        gdk::Key::F12 => Some(0x45),
        gdk::Key::Print => Some(0x46),
        gdk::Key::Scroll_Lock => Some(0x47),
        gdk::Key::Pause => Some(0x48),
        gdk::Key::Insert => Some(0x49),
        gdk::Key::Home => Some(0x4a),
        gdk::Key::Page_Up => Some(0x4b),
        gdk::Key::Delete => Some(0x4c),
        gdk::Key::End => Some(0x4d),
        gdk::Key::Page_Down => Some(0x4e),
        gdk::Key::Right => Some(0x4f),
        gdk::Key::Left => Some(0x50),
        gdk::Key::Down => Some(0x51),
        gdk::Key::Up => Some(0x52),
        gdk::Key::Control_L => Some(0xe0),
        gdk::Key::Shift_L => Some(0xe1),
        gdk::Key::Alt_L => Some(0xe2),
        gdk::Key::Super_L => Some(0xe3),
        gdk::Key::Control_R => Some(0xe4),
        gdk::Key::Shift_R => Some(0xe5),
        gdk::Key::Alt_R => Some(0xe6),
        gdk::Key::Super_R => Some(0xe7),
        _ => None,
    }
}

