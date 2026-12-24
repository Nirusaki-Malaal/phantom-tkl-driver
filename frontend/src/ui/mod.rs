use crate::{
    device::{Keyboard, Snapshot},
    model::{self, Library, Macro, MacroEvent, Profile},
};
use anyhow::Context;
use gtk::{Orientation, cairo, gdk, glib, prelude::*};
use std::{cell::RefCell, rc::Rc, sync::mpsc, time::Duration};


mod device;
mod festive;
mod keyboard;
mod keymap;
mod lighting;
mod macros;
mod profiles;

use device::device_page;
use keyboard::{keyboard_view, state_key_available};
use keymap::keymap_page;
use lighting::lighting_page;
use macros::macros_page;
use profiles::profiles_page;

struct State {
    library: Library,
    selected: Option<usize>,
    snapshot: Option<Snapshot>,
    busy: bool,
    syncing: bool,
    revision: u64,
}
type Shared = Rc<RefCell<State>>;
enum Job {
    Probe,
    ReadLighting,
    Lighting(Profile),
    Keys(Profile),
    System(Profile),
}
struct Completion {
    result: Result<Option<Snapshot>, String>,
    message: &'static str,
    read_into_profile: bool,
}
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}
fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(Orientation::Vertical, spacing)
}
fn row(spacing: i32) -> gtk::Box {
    gtk::Box::new(Orientation::Horizontal, spacing)
}
fn button(text: &str, primary: bool) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    if primary {
        b.add_css_class("primary");
    }
    b
}
fn set_svg_button(b: &gtk::Button, bytes: &'static [u8], text: &str) {
    let content = row(8);
    content.set_halign(gtk::Align::Center);
    content.append(&svg_icon(bytes, text));
    if !text.is_empty() {
        content.append(&label(text, ""));
    }
    b.set_child(Some(&content));
    b.set_tooltip_text(Some(text));
}
fn svg_button(bytes: &'static [u8], text: &str, primary: bool) -> gtk::Button {
    let b = gtk::Button::new();
    set_svg_button(&b, bytes, text);
    if primary {
        b.add_css_class("primary");
    }
    b
}
fn icon_card(bytes: &'static [u8], title: &str) -> gtk::Box {
    let c = column(12);
    c.add_css_class("card");
    c.add_css_class("card-compact");
    c.set_halign(gtk::Align::Start);
    let hdr = row(8);
    hdr.set_valign(gtk::Align::Center);
    hdr.append(&svg_icon(bytes, title));
    hdr.append(&label(title, "section-title"));
    c.append(&hdr);
    c
}

fn current(s: &Shared) -> Profile {
    let s = s.borrow();
    s.library.profiles[s.library.selected].clone()
}
fn edit(s: &Shared, f: impl FnOnce(&mut Profile)) {
    let mut s = s.borrow_mut();
    let i = s.library.selected;
    f(&mut s.library.profiles[i]);
}

fn on_profile_change(s: &Shared, widget: &impl IsA<gtk::Widget>, f: impl Fn(&Profile) + 'static) {
    let s = s.clone();
    let weak = widget.downgrade();
    let mut revision = s.borrow().revision;
    glib::timeout_add_local(Duration::from_millis(120), move || {
        if weak.upgrade().is_none() {
            return glib::ControlFlow::Break;
        }
        let next = s.borrow().revision;
        if next != revision {
            revision = next;
            let profile = current(&s);
            let prev = s.borrow().syncing;
            s.borrow_mut().syncing = true;
            f(&profile);
            s.borrow_mut().syncing = prev;
        }
        glib::ControlFlow::Continue
    });
}
fn when_connected(s: &Shared, widget: &impl IsA<gtk::Widget>) {
    let s = s.clone();
    let weak = widget.downgrade();
    widget.set_sensitive(s.borrow().snapshot.is_some());
    glib::timeout_add_local(Duration::from_millis(200), move || {
        let Some(w) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let connected = s.borrow().snapshot.is_some();
        if w.is_sensitive() != connected {
            w.set_sensitive(connected);
        }
        glib::ControlFlow::Continue
    });
}
fn status_set(status: &gtk::Label, result: anyhow::Result<()>, ok: &str) {
    match result {
        Ok(()) => status.set_text(ok),
        Err(e) => status.set_text(&format!("{e:#}")),
    }
}

fn start_job(state: &Shared, tx: &mpsc::Sender<Job>, status: &gtk::Label, job: Job) {
    if state.borrow().busy {
        status.set_text("A keyboard operation is already in progress.");
        return;
    }
    state.borrow_mut().busy = true;
    status.set_text("Communicating with your keyboard…");
    if tx.send(job).is_err() {
        state.borrow_mut().busy = false;
        status.set_text("Device worker stopped. Restart the app.");
    }
}

pub fn run() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("io.github.phantom.Studio")
        .build();
    app.connect_activate(build);
    app.run_with_args::<&str>(&[])
}

fn build(app: &gtk::Application) {
    app.set_accels_for_action("window.show-menu", &[]);
    let css = gtk::CssProvider::new();
    css.load_from_string(include_str!("../style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("GTK display"),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    gtk::Settings::default()
        .unwrap()
        .set_gtk_application_prefer_dark_theme(true);
    let (library, _load_error) = match Library::load() {
        Ok(l) => (l, None),
        Err(e) => (
            Library::default(),
            Some(format!(
                "Could not load saved profiles: {e}. The original file has been kept."
            )),
        ),
    };
    let state = Rc::new(RefCell::new(State {
        library,
        selected: None,
        snapshot: None,
        busy: false,
        syncing: false,
        revision: 0,
    }));
    let (job_tx, job_rx) = mpsc::channel::<Job>();
    let (done_tx, done_rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(job) = job_rx.recv() {
            let read_into_profile = matches!(job, Job::Probe | Job::ReadLighting);
            let message = match &job {
                Job::Probe => "Keyboard connected. Device information refreshed.",
                Job::ReadLighting => "Current lighting and colors read from the keyboard.",
                Job::Lighting(_) => "Lighting applied and verified by reading it back.",
                Job::Keys(_) => "Keymap sent. Test the assigned keys to verify behavior.",
                Job::System(_) => "Device settings applied and verified.",
            };
            let result = (|| -> anyhow::Result<Option<Snapshot>> {
                let k = Keyboard::open()?;
                match job {
                    Job::Probe | Job::ReadLighting => Ok(Some(k.snapshot()?)),
                    Job::Lighting(p) => Ok(Some(k.apply_lighting(&p)?)),
                    Job::Keys(p) => {
                        k.apply_keys(&p)?;
                        Ok(None)
                    }
                    Job::System(p) => Ok(Some(k.apply_system(&p)?)),
                }
            })()
            .map_err(|e| format!("{e:#}"));
            if done_tx
                .send(Completion {
                    result,
                    message,
                    read_into_profile,
                })
                .is_err()
            {
                break;
            }
        }
    });
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Phantom Studio")
        .default_width(1024)
        .default_height(640)
        .build();
    let frosted = std::fs::read(model::config_dir().join("appearance.json"))
        .ok()
        .and_then(|data| serde_json::from_slice::<bool>(&data).ok())
        .unwrap_or_else(|| {
            std::env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_lowercase()
                .contains("niri")
        });
    if frosted {
        window.add_css_class("frosted");
    }
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(true);

    let title = label("PHANTOM STUDIO", "eyebrow");
    title.set_valign(gtk::Align::Center);
    let christmas = festive::is_christmas();
    if christmas {
        let title_row = row(8);
        title_row.set_valign(gtk::Align::Center);
        title_row.append(&festive::christmas_icon(22));
        title_row.append(&title);
        header.set_title_widget(Some(&title_row));
    } else {
        header.set_title_widget(Some(&title));
    }
    window.set_titlebar(Some(&header));

    let status = label("", "");

    let root = column(0);
    let body = row(0);
    body.set_vexpand(true);

    let sidebar = column(10);
    sidebar.add_css_class("sidebar");
    sidebar.set_width_request(184);

    let brand_row = row(6);
    brand_row.set_valign(gtk::Align::Center);
    let brand_box = column(2);
    brand_box.append(&label("PHANTOM", "brand"));
    brand_box.append(&label("TKL STUDIO", "eyebrow"));
    brand_box.set_hexpand(true);
    brand_row.append(&brand_box);

    // Toggle button inside the app (minimized by default; slim centered icon rail when collapsed)
    let toggle_sidebar = gtk::ToggleButton::new();
    toggle_sidebar.add_css_class("sidebar-toggle");
    toggle_sidebar.set_halign(gtk::Align::Center);
    toggle_sidebar.set_valign(gtk::Align::Center);
    toggle_sidebar.set_child(Some(&svg_icon(
        include_bytes!("../../assets/icons/sidebar.svg"),
        "Toggle sidebar (Ctrl+B)",
    )));
    toggle_sidebar.set_tooltip_text(Some("Toggle sidebar (Ctrl+B)"));
    toggle_sidebar.set_active(false);
    brand_row.append(&toggle_sidebar);
    sidebar.append(&brand_row);

    let gap = column(0);
    gap.set_height_request(12);
    sidebar.append(&gap);

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(160);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    // Simplified SVG status indicator (green dot = connected, grey = offline)
    let status_dot = gtk::Box::new(Orientation::Horizontal, 0);
    status_dot.add_css_class("status-dot");
    status_dot.set_halign(gtk::Align::Center);
    status_dot.set_valign(gtk::Align::Center);
    let dev_status_lbl = label("Offline", "muted");
    let dev_row = row(8);
    dev_row.add_css_class("dev-status");
    dev_row.set_valign(gtk::Align::Center);
    dev_row.set_tooltip_text(Some("Disconnected"));
    dev_row.append(&svg_icon(
        include_bytes!("../../assets/icons/keyboard.svg"),
        "Keyboard connection",
    ));
    dev_row.append(&status_dot);
    dev_row.append(&dev_status_lbl);

    let keyboard = keyboard_view(&state, true);
    let mut nav_labels: Vec<gtk::Label> = Vec::new();
    let mut nav_buttons: Vec<gtk::ToggleButton> = Vec::new();
    let mut nav_contents: Vec<gtk::Box> = Vec::new();
    let mut first: Option<gtk::ToggleButton> = None;
    for (name, title, svg_bytes) in [
        ("lighting", "Lighting", include_bytes!("../../assets/icons/effect.svg").as_slice()),
        ("keymap", "Keymap", include_bytes!("../../assets/icons/keyboard.svg").as_slice()),
        ("macros", "Macros", include_bytes!("../../assets/icons/macro.svg").as_slice()),
        ("profiles", "Profiles", include_bytes!("../../assets/icons/folder.svg").as_slice()),
        ("device", "Device", include_bytes!("../../assets/icons/settings.svg").as_slice()),
    ] {
        let nav = gtk::ToggleButton::new();
        nav.add_css_class("nav");
        nav.set_tooltip_text(Some(title));
        let contents = row(12);
        contents.set_valign(gtk::Align::Center);
        contents.append(&svg_icon(svg_bytes, title));
        let lbl = label(title, "");
        nav_labels.push(lbl.clone());
        contents.append(&lbl);
        nav.set_child(Some(&contents));
        nav_buttons.push(nav.clone());
        nav_contents.push(contents);
        if let Some(first) = &first {
            nav.set_group(Some(first));
        } else {
            nav.set_active(true);
            first = Some(nav.clone());
        }
        let stack = stack.clone();
        nav.connect_toggled(move |b| {
            if b.is_active() {
                stack.set_visible_child_name(name);
            }
        });
        sidebar.append(&nav);
    }
    let spacer = column(0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);
    sidebar.append(&dev_row);

    {
        let sidebar = sidebar.clone();
        let brand_row = brand_row.clone();
        let brand_box = brand_box.clone();
        let dev_row = dev_row.clone();
        let dev_status_lbl = dev_status_lbl.clone();
        let nav_labels = nav_labels.clone();
        let nav_buttons = nav_buttons.clone();
        let nav_contents = nav_contents.clone();
        let apply_sidebar = move |open: bool| {
            brand_box.set_visible(open);
            dev_status_lbl.set_visible(open);
            for l in &nav_labels {
                l.set_visible(open);
            }
            if open {
                sidebar.set_width_request(184);
                sidebar.set_spacing(10);
                sidebar.remove_css_class("collapsed");
                brand_row.set_halign(gtk::Align::Fill);
                dev_row.set_orientation(Orientation::Horizontal);
                dev_row.set_spacing(8);
                dev_row.set_halign(gtk::Align::Start);
                for (b, c) in nav_buttons.iter().zip(nav_contents.iter()) {
                    b.set_halign(gtk::Align::Fill);
                    c.set_halign(gtk::Align::Start);
                    c.set_spacing(12);
                }
            } else {
                sidebar.set_width_request(48);
                sidebar.set_spacing(14);
                sidebar.add_css_class("collapsed");
                brand_row.set_halign(gtk::Align::Center);
                dev_row.set_orientation(Orientation::Vertical);
                dev_row.set_spacing(5);
                dev_row.set_halign(gtk::Align::Center);
                for (b, c) in nav_buttons.iter().zip(nav_contents.iter()) {
                    b.set_halign(gtk::Align::Center);
                    c.set_halign(gtk::Align::Center);
                    c.set_spacing(0);
                }
            }
        };
        apply_sidebar(false);
        toggle_sidebar.connect_toggled(move |btn| {
            apply_sidebar(btn.is_active());
        });
    }

    let key_ctrl = gtk::EventControllerKey::new();
    {
        let toggle = toggle_sidebar.clone();
        key_ctrl.connect_key_pressed(move |_, keyval, _, state| {
            if (state.contains(gdk::ModifierType::CONTROL_MASK) && keyval == gdk::Key::b)
                || keyval == gdk::Key::F9
            {
                toggle.set_active(!toggle.is_active());
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key_ctrl);

    let lighting = lighting_page(&state, &job_tx, &status, &keyboard);
    let keymap = keymap_page(&state, &job_tx, &status);
    let macros = macros_page(&state, &status, &window);
    let profiles = profiles_page(&state, &status, &window);
    let device = device_page(&state, &job_tx, &status, &window);
    for (name, page) in [
        ("lighting", lighting),
        ("keymap", keymap),
        ("macros", macros),
        ("profiles", profiles),
        ("device", device),
    ] {
        page.set_margin_top(16);
        page.set_margin_bottom(16);
        page.set_margin_start(20);
        page.set_margin_end(20);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&page)
            .build();
        stack.add_named(&scroll, Some(name));
    }
    body.append(&sidebar);
    body.append(&stack);
    if christmas {
        let overlay = gtk::Overlay::new();
        overlay.set_vexpand(true);
        overlay.set_child(Some(&body));
        let snow = festive::snow_overlay();
        overlay.add_overlay(&snow);
        overlay.set_clip_overlay(&snow, true);
        root.append(&overlay);
    } else {
        root.append(&body);
    }
    window.set_child(Some(&root));
    {
        let (s, st, status_dot, dev_status_lbl, dev_row, k) = (
            state.clone(),
            status.clone(),
            status_dot.clone(),
            dev_status_lbl.clone(),
            dev_row.clone(),
            keyboard.clone(),
        );
        glib::timeout_add_local(Duration::from_millis(80), move || {
            while let Ok(done) = done_rx.try_recv() {
                s.borrow_mut().busy = false;
                match done.result {
                    Ok(snapshot) => {
                        if let Some(snapshot) = snapshot {
                            let p = snapshot.profile();
                            if done.read_into_profile {
                                edit(&s, |old| {
                                    old.lighting = p.lighting;
                                    old.colors = p.colors;
                                    old.win_lock = p.win_lock;
                                    old.six_key_rollover = p.six_key_rollover;
                                    old.swap_wasd = p.swap_wasd;
                                    old.polling_rate = p.polling_rate;
                                });
                                s.borrow_mut().revision += 1;
                            } else {
                                edit(&s, |old| {
                                    old.win_lock = p.win_lock;
                                    old.six_key_rollover = p.six_key_rollover;
                                    old.swap_wasd = p.swap_wasd;
                                    old.polling_rate = p.polling_rate;
                                });
                                s.borrow_mut().revision += 1;
                            }
                            s.borrow_mut().snapshot = Some(snapshot);
                        }
                        status_dot.add_css_class("online");
                        dev_status_lbl.set_text("Connected");
                        dev_row.set_tooltip_text(Some("Phantom TKL · Connected (320f:505b)"));
                        st.set_text(done.message);
                    }
                    Err(e) => {
                        st.set_text(&e);
                        status_dot.remove_css_class("online");
                        dev_status_lbl.set_text("Offline");
                        dev_row.set_tooltip_text(Some("Keyboard disconnected"));
                    }
                }
            }
            k.queue_draw();
            glib::ControlFlow::Continue
        });
    }
    start_job(&state, &job_tx, &status, Job::Probe);
    if let Some(nav) = first {
        nav.grab_focus();
    }
    {
        let stack = stack.clone();
        window.add_tick_callback(move |_, _| {
            if let Some(scroll) = stack.visible_child().and_downcast::<gtk::ScrolledWindow>() {
                scroll.vadjustment().set_value(0.);
            }
            glib::ControlFlow::Break
        });
    }
    window.present();
    if let Ok(path) = std::env::var("PHANTOM_SCREENSHOT") {
        let w = window.clone();
        glib::timeout_add_local_once(Duration::from_secs(3), move || {
            let paintable = gtk::WidgetPaintable::new(Some(&w));
            let snap = gtk::Snapshot::new();
            paintable.snapshot(&snap, w.width() as f64, w.height() as f64);
            if let (Some(node), Some(renderer)) = (snap.to_node(), w.renderer()) {
                let texture = renderer.render_texture(&node, None);
                if let Err(e) = texture.save_to_png(path) {
                    eprintln!("Screenshot: {e}");
                }
            }
        });
    }
}


fn svg_icon(bytes: &'static [u8], tooltip: &str) -> gtk::Image {
    let gbytes = glib::Bytes::from_static(bytes);
    let img = match gdk::Texture::from_bytes(&gbytes) {
        Ok(tex) => gtk::Image::from_paintable(Some(&tex)),
        Err(_) => gtk::Image::new(),
    };
    img.set_pixel_size(18);
    img.set_tooltip_text(Some(tooltip));
    img
}


#[cfg(test)]
mod tests {
    use super::*;
    fn descendants(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
        out.push(w.clone());
        let mut child = w.first_child();
        while let Some(c) = child {
            descendants(&c, out);
            child = c.next_sibling();
        }
    }

    #[test]
    #[ignore = "Requires a GTK display; does not open or write to a keyboard"]
    fn lighting_editor_regression() {
        gtk::init().unwrap();
        let s = Rc::new(RefCell::new(State {
            library: Library::default(),
            selected: None,
            snapshot: Some(
                serde_json::from_str(include_str!("../../tests/fixtures/phantom-320f-505b.json"))
                    .unwrap(),
            ),
            busy: false,
            syncing: false,
            revision: 0,
        }));
        let (tx, rx) = mpsc::channel();
        let page = lighting_page(&s, &tx, &gtk::Label::new(None), &keyboard_view(&s, false));
        let mut widgets = vec![];
        descendants(page.upcast_ref(), &mut widgets);
        let find_button = |title: &str| {
            widgets
                .iter()
                .find_map(|w| {
                    w.clone()
                        .downcast::<gtk::Button>()
                        .ok()
                        .filter(|b| b.label().as_deref() == Some(title))
                })
                .unwrap()
        };
        let modes = widgets
            .iter()
            .find_map(|w| w.clone().downcast::<gtk::DropDown>().ok())
            .unwrap();
        let picker = find_button("Open color picker");
        for (i, &(mode, _)) in model::EFFECTS.iter().enumerate() {
            modes.set_selected(i as u32);
            assert_eq!(
                picker.is_sensitive(),
                !matches!(mode, 4 | 11 | 12 | 17 | 18)
            );
        }
        find_button("Paint all keys").emit_clicked();
        let p = current(&s);
        assert_eq!(p.lighting.mode, 20);
        assert_eq!(p.colors.len(), 86);
        assert!(!p.colors.contains_key(&13));
        p.validate().unwrap();
        find_button("Apply lighting  ↗").emit_clicked();
        let Job::Lighting(p) = rx.try_recv().unwrap() else {
            panic!("Expected lighting job")
        };
        assert_eq!(p.colors.len(), 86);
        s.borrow_mut().snapshot = None;
        find_button("Discard staged painting").emit_clicked();
        find_button("Paint all keys").emit_clicked();
        assert!(!current(&s).colors.contains_key(&13));
    }
}
