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
    sway_a: f64,
    sway_b: f64,
    wind: f64,
    phase: f64,
    spin: f64,
    alpha: f64,
    depth: u8, // 0 = far dust, 1 = mid soft flake, 2 = near crystal star / bokeh
}

pub(super) fn snow_overlay() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_can_target(false);
    area.set_focusable(false);

    // Deterministic multi-layer snowfall (no extra RNG dependency).
    let mut seed: u64 = 0x5EED_CAFE_1225;
    let mut next = || -> f64 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };

    let mut flakes = Vec::with_capacity(88);
    // Layer 0: distant fine snow dust
    for _ in 0..42 {
        flakes.push(Flake {
            x: next(),
            y: next(),
            radius: 0.75 + next() * 0.9,
            speed: 0.018 + next() * 0.022,
            sway_a: 4.0 + next() * 8.0,
            sway_b: 2.0 + next() * 4.0,
            wind: 0.004 + next() * 0.006,
            phase: next() * std::f64::consts::TAU,
            spin: 0.0,
            alpha: 0.14 + next() * 0.20,
            depth: 0,
        });
    }
    // Layer 1: mid drifting snowflakes with soft glow
    for _ in 0..34 {
        flakes.push(Flake {
            x: next(),
            y: next(),
            radius: 1.8 + next() * 1.6,
            speed: 0.036 + next() * 0.032,
            sway_a: 10.0 + next() * 16.0,
            sway_b: 4.0 + next() * 7.0,
            wind: 0.009 + next() * 0.010,
            phase: next() * std::f64::consts::TAU,
            spin: (next() - 0.5) * 0.5,
            alpha: 0.30 + next() * 0.32,
            depth: 1,
        });
    }
    // Layer 2: foreground delicate 6-point crystal flakes
    for _ in 0..12 {
        flakes.push(Flake {
            x: next(),
            y: next(),
            radius: 4.2 + next() * 3.0,
            speed: 0.055 + next() * 0.035,
            sway_a: 18.0 + next() * 22.0,
            sway_b: 6.0 + next() * 10.0,
            wind: 0.014 + next() * 0.012,
            phase: next() * std::f64::consts::TAU,
            spin: (next() - 0.5) * 0.9,
            alpha: 0.32 + next() * 0.28,
            depth: 2,
        });
    }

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
        // Gentle slow breathing wind gust across the whole scene
        let gust = (t * 0.22).sin() * 0.012 + (t * 0.51).sin() * 0.005;

        for f in &flakes {
            let py = ((f.y + t * f.speed).rem_euclid(1.10) - 0.05) * hf;
            let drift = (f.wind + gust) * t * wf;
            let sway = (t * 0.72 + f.phase).sin() * f.sway_a
                + (t * 1.45 + f.phase * 1.7).cos() * f.sway_b;
            let px = (f.x * wf + drift + sway).rem_euclid(wf.max(1.0));

            match f.depth {
                0 => {
                    cr.new_sub_path();
                    cr.set_source_rgba(0.95, 0.97, 1.0, f.alpha);
                    cr.arc(px, py, f.radius, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                }
                1 => {
                    let grad = cairo::RadialGradient::new(px, py, 0.0, px, py, f.radius * 1.9);
                    grad.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, f.alpha);
                    grad.add_color_stop_rgba(0.45, 0.94, 0.97, 1.0, f.alpha * 0.48);
                    grad.add_color_stop_rgba(1.0, 0.92, 0.96, 1.0, 0.0);
                    cr.new_sub_path();
                    let _ = cr.set_source(&grad);
                    cr.arc(px, py, f.radius * 1.9, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                }
                _ => {
                    draw_crystal_flake(cr, px, py, f.radius, f.phase + t * f.spin, f.alpha);
                }
            }
        }
    });

    area
}

fn draw_crystal_flake(cr: &cairo::Context, cx: f64, cy: f64, r: f64, rot: f64, alpha: f64) {
    let _ = cr.save();
    // Soft bokeh glow behind each crystal star
    let glow = cairo::RadialGradient::new(cx, cy, 0.0, cx, cy, r * 1.6);
    glow.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, alpha * 0.32);
    glow.add_color_stop_rgba(1.0, 0.92, 0.96, 1.0, 0.0);
    cr.new_sub_path();
    let _ = cr.set_source(&glow);
    cr.arc(cx, cy, r * 1.6, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    cr.translate(cx, cy);
    cr.rotate(rot);
    cr.set_source_rgba(0.97, 0.98, 1.0, alpha * 0.95);
    cr.set_line_width(1.0);
    cr.set_line_cap(cairo::LineCap::Round);
    for i in 0..6 {
        let a = i as f64 * (std::f64::consts::PI / 3.0);
        let (dx, dy) = (a.cos(), a.sin());
        cr.move_to(0.0, 0.0);
        cr.line_to(dx * r, dy * r);
        // Side branches at 62% along each arm
        let bx = dx * r * 0.62;
        let by = dy * r * 0.62;
        let b_len = r * 0.34;
        for off in [-0.75f64, 0.75f64] {
            let ba = a + off;
            cr.move_to(bx, by);
            cr.line_to(bx + ba.cos() * b_len, by + ba.sin() * b_len);
        }
    }
    let _ = cr.stroke();
    let _ = cr.restore();
}
