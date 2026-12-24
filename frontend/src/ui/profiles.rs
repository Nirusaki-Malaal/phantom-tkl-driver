use super::*;

pub(super) fn profiles_page(s: &Shared, status: &gtk::Label, window: &gtk::ApplicationWindow) -> gtk::Box {
    const ICON_FOLDER: &[u8] = include_bytes!("../../assets/icons/folder.svg");
    const ICON_SAVE: &[u8] = include_bytes!("../../assets/icons/save.svg");
    const ICON_COPY: &[u8] = include_bytes!("../../assets/icons/copy.svg");
    const ICON_TRASH: &[u8] = include_bytes!("../../assets/icons/trash.svg");
    const ICON_DOWNLOAD: &[u8] = include_bytes!("../../assets/icons/download.svg");
    const ICON_UPLOAD: &[u8] = include_bytes!("../../assets/icons/upload.svg");

    let page = column(16);
    let c = icon_card(ICON_FOLDER, "Profiles");
    let names = gtk::StringList::new(
        &s.borrow()
            .library
            .profiles
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
    );
    let fields = row(10);
    let select = gtk::DropDown::new(Some(names.clone()), None::<gtk::Expression>);
    select.set_selected(s.borrow().library.selected as u32);
    select.set_width_request(240);
    select.set_halign(gtk::Align::Start);
    let entry = gtk::Entry::new();
    entry.set_text(&current(s).name);
    entry.set_width_request(240);
    entry.set_halign(gtk::Align::Start);
    fields.append(&select);
    fields.append(&entry);
    c.append(&fields);
    {
        let (s, entry, st) = (s.clone(), entry.clone(), status.clone());
        select.connect_selected_notify(move |d| {
            let i = d.selected() as usize;
            if i < s.borrow().library.profiles.len() {
                {
                    let mut state = s.borrow_mut();
                    state.library.selected = i;
                    state.revision += 1;
                }
                entry.set_text(&current(&s).name);
                st.set_text("Profile selected. Editors updated.");
            }
        });
    }
    let actions = row(8);
    for (title, icon) in [
        ("Save", ICON_SAVE),
        ("Duplicate", ICON_COPY),
        ("Delete", ICON_TRASH),
    ] {
        let b = svg_button(icon, title, title == "Save");
        if title == "Delete" {
            b.add_css_class("danger");
        }
        let (s, names, entry, select, st) = (
            s.clone(),
            names.clone(),
            entry.clone(),
            select.clone(),
            status.clone(),
        );
        b.connect_clicked(move |_| {
            let result = (|| -> anyhow::Result<()> {
                match title {
                    "Save" => {
                        let name = entry.text().to_string();
                        anyhow::ensure!(
                            !name.trim().is_empty() && name.len() <= 80,
                            "Use a name of 1–80 characters"
                        );
                        edit(&s, |p| p.name = name);
                    }
                    "Duplicate" => {
                        let mut p = current(&s);
                        p.name = format!("{} copy", p.name);
                        let mut state = s.borrow_mut();
                        state.library.profiles.push(p);
                        state.library.selected = state.library.profiles.len() - 1;
                    }
                    _ => {
                        anyhow::ensure!(
                            s.borrow().library.profiles.len() > 1,
                            "Keep at least one profile"
                        );
                        let mut state = s.borrow_mut();
                        let i = state.library.selected;
                        state.library.profiles.remove(i);
                        state.library.selected = 0;
                    }
                }
                let lib = s.borrow().library.clone();
                let labels: Vec<&str> = lib.profiles.iter().map(|p| p.name.as_str()).collect();
                names.splice(0, names.n_items(), &labels);
                select.set_selected(lib.selected as u32);
                entry.set_text(&lib.profiles[lib.selected].name);
                lib.save()
            })();
            status_set(&st, result, "Profile library saved.");
        });
        actions.append(&b);
    }
    c.append(&actions);
    page.append(&c);
    let share = icon_card(ICON_UPLOAD, "JSON");
    let actions = row(8);
    for importing in [true, false] {
        let b = svg_button(
            if importing { ICON_DOWNLOAD } else { ICON_UPLOAD },
            if importing { "Import" } else { "Export" },
            false,
        );
        let (s, st, w, names) = (s.clone(), status.clone(), window.clone(), names.clone());
        b.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder()
                .title(if importing {
                    "Import profile"
                } else {
                    "Export profile"
                })
                .initial_name("phantom-profile.json")
                .build();
            let (s, st, names) = (s.clone(), st.clone(), names.clone());
            let done = move |file: Result<gtk::gio::File, glib::Error>| {
                if let Ok(file) = file
                    && let Some(path) = file.path()
                {
                    let result = (|| -> anyhow::Result<()> {
                        if importing {
                            let p = model::import_profile(&path)?;
                            names.append(&p.name);
                            s.borrow_mut().library.profiles.push(p);
                            s.borrow().library.save()?;
                        } else {
                            model::atomic_json(&path, &current(&s))?;
                        }
                        Ok(())
                    })();
                    status_set(&st, result, "Profile file saved / imported.");
                }
            };
            if importing {
                dialog.open(Some(&w), None::<&gtk::gio::Cancellable>, done);
            } else {
                dialog.save(Some(&w), None::<&gtk::gio::Cancellable>, done);
            }
        });
        actions.append(&b);
    }
    share.append(&actions);
    page.append(&share);
    page
}

