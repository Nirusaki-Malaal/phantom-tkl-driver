use super::*;

const CHRISTMAS_ICON: &[u8] = include_bytes!("../../assets/icons/phantom-christmas.svg");

/// Secret festive mode: active from December 20 through January 1 (inclusive).
pub(super) fn is_christmas() -> bool {
    let Ok(now) = glib::DateTime::now_local() else {
        return false;
    };
    let month = now.month();
    let day = now.day_of_month();
    (month == 12 && day >= 20) || (month == 1 && day <= 1)
}

pub(super) fn christmas_icon(size: i32) -> gtk::Image {
    let gbytes = glib::Bytes::from_static(CHRISTMAS_ICON);
    let img = match gdk::Texture::from_bytes(&gbytes) {
        Ok(tex) => gtk::Image::from_paintable(Some(&tex)),
        Err(_) => gtk::Image::new(),
    };
    img.set_pixel_size(size);
    img.set_valign(gtk::Align::Center);
    img
}

struct Flake {
    x: f64,
    y: f64,
    radius: f64,
    speed: f64,
    sway: f64,
    phase: f64,
    alpha: f64,
}

pub(super) fn snow_overlay() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_can_target(false);
    area.set_focusable(false);

    // Deterministic spread of 42 gentle snowflakes (no extra RNG dependency).
    let mut seed: u64 = 0x5EED_CAFE_1225;
    let mut next = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    let flakes: Vec<Flake> = (0..42)
        .map(|_| Flake {
            x: next(),
            y: next(),
            radius: 1.2 + next() * 2.3,
            speed: 0.035 + next() * 0.055,
            sway: 6.0 + next() * 14.0,
            phase: next() * std::f64::consts::TAU,
            alpha: 0.22 + next() * 0.48,
        })
        .collect();

    let elapsed = Rc::new(std::cell::Cell::new(0.0f64));
    let last_frame = Rc::new(std::cell::Cell::new(None::<i64>));
    {
        let elapsed = elapsed.clone();
        let last_frame = last_frame.clone();
        area.add_tick_callback(move |a, clock| {
            let now = clock.frame_time();
            if let Some(prev) = last_frame.get() {
                let dt = ((now - prev) as f64 / 1_000_000.0).clamp(0.0, 0.1);
                elapsed.set(elapsed.get() + dt);
            }
            last_frame.set(Some(now));
            a.queue_draw();
            glib::ControlFlow::Continue
        });
    }

    let elapsed_draw = elapsed.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let (wf, hf) = (w as f64, h as f64);
        let t = elapsed_draw.get();
        for f in &flakes {
            let py = ((f.y + t * f.speed).rem_euclid(1.06) - 0.03) * hf;
            let px = (f.x * wf + (t * 0.9 + f.phase).sin() * f.sway).rem_euclid(wf.max(1.0));
            cr.set_source_rgba(1.0, 1.0, 1.0, f.alpha);
            cr.arc(px, py, f.radius, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
    });

    area
}
