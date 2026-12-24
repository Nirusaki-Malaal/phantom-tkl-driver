use super::*;

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f64;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

fn calculate_key_color(
    key: &model::Key,
    p: &model::Profile,
    elapsed: f64,
    snapshot: Option<&crate::device::Snapshot>,
) -> (f64, f64, f64) {
    if p.lighting.mode == 20 {
        let color = p.colors.get(&key.id).copied().unwrap_or_else(|| {
            snapshot
                .filter(|snap| snap.settings[25] == p.lighting.custom_slot)
                .and_then(|snap| {
                    snap.led_index(key)
                        .and_then(|led| snap.custom_colors.get(led * 3..led * 3 + 3))
                })
                .map(|rgb| [rgb[0], rgb[1], rgb[2]])
                .unwrap_or([0, 0, 0])
        });
        let b = p.lighting.brightness as f64 / 4.0;
        return (
            color[0] as f64 / 255.0 * b,
            color[1] as f64 / 255.0 * b,
            color[2] as f64 / 255.0 * b,
        );
    }

    let speed_mult = match p.lighting.speed {
        0 => 0.4,
        1 => 0.7,
        2 => 1.0,
        3 => 1.5,
        _ => 2.2,
    };
    let t = elapsed * speed_mult;
    let dir = if p.lighting.direction == 0 { 1.0 } else { -1.0 };
    let brightness = (p.lighting.brightness as f64 / 4.0).clamp(0.0, 1.0);
    let base_rgb = (
        p.lighting.color[0] as f64 / 255.0,
        p.lighting.color[1] as f64 / 255.0,
        p.lighting.color[2] as f64 / 255.0,
    );

    match p.lighting.mode {
        1 => {
            let phase = key.x * 0.008 * dir - t * 2.5;
            let wave = (phase.sin() * 0.5 + 0.5).powf(1.8);
            if p.lighting.rainbow {
                let hue = (key.x * 0.0012 * dir - t * 0.4).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 0.9, 1.0);
                (
                    r * wave * brightness,
                    g * wave * brightness,
                    b * wave * brightness,
                )
            } else {
                (
                    base_rgb.0 * wave * brightness,
                    base_rgb.1 * wave * brightness,
                    base_rgb.2 * wave * brightness,
                )
            }
        }
        2 => {
            let w1 = (key.x * 0.006 * dir + key.y * 0.008 + t * 1.2).sin();
            let w2 = (key.x * 0.004 - key.y * 0.012 - t * 0.8).cos();
            let wave = ((w1 + w2) * 0.35 + 0.65).clamp(0.1, 1.0);
            if p.lighting.rainbow {
                let hue = (key.x * 0.0008 + key.y * 0.001 + t * 0.25 * dir).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 0.85, 1.0);
                (
                    r * wave * brightness,
                    g * wave * brightness,
                    b * wave * brightness,
                )
            } else {
                (
                    base_rgb.0 * wave * brightness,
                    base_rgb.1 * wave * brightness,
                    base_rgb.2 * wave * brightness,
                )
            }
        }
        3 => {
            let row = ((key.y - 10.0) / 45.0).clamp(0.0, 5.0) as i32;
            let row_norm = if (row % 2 == 0) ^ (dir < 0.0) {
                key.x / 888.0
            } else {
                1.0 - key.x / 888.0
            };
            let path_pos = row as f64 + row_norm;
            let head = (t * 3.0).rem_euclid(6.5);
            let dist = (path_pos - head).rem_euclid(6.5);
            let tail_len = 1.2;
            let intensity = if dist < tail_len {
                (1.0 - dist / tail_len).powf(1.5)
            } else {
                0.05
            };
            if p.lighting.rainbow {
                let hue = (path_pos * 0.15 + t * 0.2).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 0.95, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        4 => {
            let hue = (t * 0.25).rem_euclid(1.0);
            let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
            (r * brightness, g * brightness, b * brightness)
        }
        5 => {
            let cycle = t * 1.8;
            let wave = (cycle.sin() * 0.5 + 0.5).powf(2.0);
            let color = if p.lighting.rainbow {
                let step = (cycle / std::f64::consts::TAU).floor();
                let hue = (step * 0.16 + 0.1).rem_euclid(1.0);
                hsv_to_rgb(hue, 1.0, 1.0)
            } else {
                base_rgb
            };
            (
                color.0 * wave * brightness,
                color.1 * wave * brightness,
                color.2 * wave * brightness,
            )
        }
        6 => (
            base_rgb.0 * brightness,
            base_rgb.1 * brightness,
            base_rgb.2 * brightness,
        ),
        7 => {
            let tap_interval = 0.8;
            let cycle_idx = (t / tap_interval).floor() as u64;
            let time_in_cycle = t % tap_interval;
            let pseudo_key_id = ((cycle_idx.wrapping_mul(6364136223846793005) >> 32) % 87) as usize;
            let prev_id =
                ((cycle_idx.wrapping_sub(1).wrapping_mul(6364136223846793005) >> 32) % 87) as usize;
            let is_hit = key.id == pseudo_key_id;
            let is_prev = key.id == prev_id;
            let fade = if is_hit {
                (1.0 - time_in_cycle / tap_interval).max(0.0)
            } else if is_prev {
                (1.0 - (time_in_cycle + tap_interval) / (tap_interval * 2.0)).max(0.0)
            } else {
                0.0
            };
            let intensity = (0.08 + fade * 0.92).clamp(0.0, 1.0);
            if p.lighting.rainbow {
                let hue = (key.id as f64 * 0.08 + t * 0.2).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 0.9, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        8 => {
            let dx = key.x + key.width / 2.0 - 444.0;
            let dy = key.y + key.height / 2.0 - 150.0;
            let dist = (dx * dx + dy * dy).sqrt();
            let wave = ((dist * 0.02 - t * 4.0).sin() * 0.5 + 0.5).powf(3.0);
            let intensity = wave.clamp(0.08, 1.0);
            if p.lighting.rainbow {
                let hue = (dist * 0.002 - t * 0.5).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        9 => {
            let sweep_x = (t * 400.0).rem_euclid(988.0) - 50.0;
            let dist = (key.x + key.width / 2.0 - sweep_x).abs();
            let beam = (-dist * 0.03).exp();
            let intensity = (beam + 0.06).clamp(0.0, 1.0);
            if p.lighting.rainbow {
                let hue = (key.x * 0.001 + t * 0.2).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 0.9, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        10 => {
            let phase = ((key.id as f64 * 12.9898 + key.x * 78.233).sin() * 43758.5453).fract();
            let speed_mult = 0.8 + 1.2 * phase;
            let twinkle = ((t * 2.0 * speed_mult + phase * std::f64::consts::TAU).sin() * 0.5
                + 0.5)
                .powf(3.0);
            let intensity = twinkle.clamp(0.05, 1.0);
            if p.lighting.rainbow {
                let (r, g, b) = hsv_to_rgb(phase, 0.9, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        11 => {
            let dx = key.x + key.width / 2.0 - 444.0;
            let dy = key.y + key.height / 2.0 - 150.0;
            let angle = dy.atan2(dx);
            let dist = (dx * dx + dy * dy).sqrt();
            let petals = (angle * 4.0 + dist * 0.015 - t * 2.5).sin() * 0.5 + 0.5;
            let hue = (angle / std::f64::consts::TAU + dist * 0.001 - t * 0.2).rem_euclid(1.0);
            let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
            let intensity = petals * 0.7 + 0.3;
            (
                r * intensity * brightness,
                g * intensity * brightness,
                b * intensity * brightness,
            )
        }
        12 => {
            let hue = (key.x / 450.0 * dir - t * 0.7).rem_euclid(1.0);
            let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
            (r * brightness, g * brightness, b * brightness)
        }
        13 => {
            let hue = ((key.x + key.y * 1.6) / 520.0 - t * 0.75).rem_euclid(1.0);
            let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
            (r * brightness, g * brightness, b * brightness)
        }
        14 => {
            let block = ((key.x / 140.0).floor() - (t * 2.5).floor()).rem_euclid(5.0);
            let intensity = if block < 2.0 { 1.0 } else { 0.1 };
            if p.lighting.rainbow {
                let hue =
                    ((key.x / 140.0).floor() * 0.2 + (t * 0.5).floor() * 0.15).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        15 => {
            let col = (key.x / 55.0).floor();
            let seed = ((col * 93.17).sin() * 43758.5).fract().abs();
            let drop_y = (t * 220.0 * (0.8 + 0.4 * seed) + seed * 300.0).rem_euclid(380.0);
            let dist_y = key.y - (drop_y - 40.0);
            let intensity = if (0.0..120.0).contains(&dist_y) {
                (1.0 - dist_y / 120.0).powf(1.4)
            } else {
                0.04
            };
            if p.lighting.rainbow {
                let (r, g, b) = hsv_to_rgb(seed, 0.9, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        16 => {
            let dx = key.x + key.width / 2.0 - 444.0;
            let dy = key.y + key.height / 2.0 - 150.0;
            let angle = dy.atan2(dx).rem_euclid(std::f64::consts::TAU);
            let sweep = (t * 3.5).rem_euclid(std::f64::consts::TAU);
            let diff = (angle - sweep).rem_euclid(std::f64::consts::TAU);
            let intensity = if diff < 1.2 {
                (1.0 - diff / 1.2).powf(1.5)
            } else {
                0.06
            };
            if p.lighting.rainbow {
                let hue = (angle / std::f64::consts::TAU).rem_euclid(1.0);
                let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
                (
                    r * intensity * brightness,
                    g * intensity * brightness,
                    b * intensity * brightness,
                )
            } else {
                (
                    base_rgb.0 * intensity * brightness,
                    base_rgb.1 * intensity * brightness,
                    base_rgb.2 * intensity * brightness,
                )
            }
        }
        17 => {
            // Surmount: static full-board color that darkens as typing speed rises
            let rgb = match p.lighting.surmount_preset {
                0 => (0.2, 0.75, 1.0),
                1 => (1.0, 0.55, 0.1),
                2 => (0.2, 0.95, 0.45),
                _ => (1.0, 0.25, 0.45),
            };
            let typing_activity = ((t * 0.9).sin() * 0.5 + 0.5).powf(1.5);
            let level = 1.0 - typing_activity * 0.8;
            (
                rgb.0 * brightness * level,
                rgb.1 * brightness * level,
                rgb.2 * brightness * level,
            )
        }
        18 => {
            let cx = key.x + key.width / 2.0 - 444.0;
            let cy = key.y + key.height / 2.0 - 150.0;
            let dist = (cx * cx + cy * cy).sqrt() / 470.0;
            let wave = ((dist * 6.0 + t * 2.8 * dir).sin() * 0.5 + 0.5).powf(2.0);
            let intensity = 0.08 + 0.92 * wave;
            let rgb = if p.lighting.rainbow {
                let hue = (dist * 0.8 + t * 0.35 * dir).rem_euclid(1.0);
                hsv_to_rgb(hue, 1.0, 1.0)
            } else {
                base_rgb
            };
            (
                rgb.0 * intensity * brightness,
                rgb.1 * intensity * brightness,
                rgb.2 * intensity * brightness,
            )
        }
        _ => (
            base_rgb.0 * brightness,
            base_rgb.1 * brightness,
            base_rgb.2 * brightness,
        ),
    }
}

pub(super) fn keyboard_view(state: &Shared, select: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(888);
    area.set_content_height(360);
    area.set_hexpand(true);

    let start_time = std::time::Instant::now();
    let frame_time_micros = std::rc::Rc::new(std::cell::Cell::new(0i64));
    let base_time = std::rc::Rc::new(std::cell::Cell::new(None));
    let was_connected = std::rc::Rc::new(std::cell::Cell::new(state.borrow().snapshot.is_some()));
    {
        let state = state.clone();
        let frame_time_micros = frame_time_micros.clone();
        let base_time = base_time.clone();
        let was_connected = was_connected.clone();
        area.add_tick_callback(move |area, clock| {
            let connected = state.borrow().snapshot.is_some();
            if connected {
                let t = clock.frame_time();
                if t > 0 {
                    if base_time.get().is_none() {
                        base_time.set(Some(t));
                    }
                    frame_time_micros.set(t - base_time.get().unwrap_or(0));
                }
                area.queue_draw();
            } else if was_connected.get() {
                area.queue_draw();
            }
            was_connected.set(connected);
            glib::ControlFlow::Continue
        });
    }

    {
        let state = state.clone();
        let frame_time_micros = frame_time_micros.clone();
        area.set_draw_func(move |_, cr, w, h| {
            let elapsed = if frame_time_micros.get() > 0 {
                frame_time_micros.get() as f64 / 1_000_000.0
            } else {
                start_time.elapsed().as_secs_f64()
            };
            let s = state.borrow();
            let connected = s.snapshot.is_some();
            let p = &s.library.profiles[s.library.selected];
            let keys = model::layout();
            let scale = (w as f64 / 892.0).min(h as f64 / 306.0);
            let ox = (w as f64 - 888.0 * scale) / 2.0;
            let oy = (h as f64 - 300.0 * scale) / 2.0;
            cr.translate(ox, oy);
            cr.scale(scale, scale);
            for key in keys {
                let selected = s.selected == Some(key.id);
                let available = key.id != 13
                    && s.snapshot
                        .as_ref()
                        .is_none_or(|snap| snap.key_index(&key).is_some());
                let (r, g, b) = if connected {
                    calculate_key_color(&key, p, elapsed, s.snapshot.as_ref())
                } else {
                    (0.22, 0.22, 0.22)
                };
                rounded(cr, key.x, key.y, key.width, key.height, 6.0);
                cr.set_source_rgb(0.05, 0.05, 0.05);
                let _ = cr.fill();
                rounded(cr, key.x, key.y, key.width, key.height - 3., 6.);
                cr.set_source_rgb(
                    0.12 + if connected { r * 0.07 } else { 0.0 },
                    0.12 + if connected { g * 0.07 } else { 0.0 },
                    0.12 + if connected { b * 0.07 } else { 0.0 },
                );
                let _ = cr.fill_preserve();
                cr.set_line_width(if selected { 2.5 } else { 1. });
                cr.set_source_rgba(
                    r,
                    g,
                    b,
                    if selected {
                        1.0
                    } else if connected {
                        0.4
                    } else {
                        0.18
                    },
                );
                let _ = cr.stroke();
                if connected {
                    cr.set_source_rgba(r, g, b, 0.6 * p.lighting.brightness as f64 / 4.);
                    cr.rectangle(key.x + 8., key.y + key.height - 3., key.width - 16., 1.5);
                    let _ = cr.fill();
                }
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
                cr.set_font_size(if key.label.len() > 5 { 10. } else { 12. });
                cr.set_source_rgba(
                    0.92,
                    0.92,
                    0.92,
                    if !connected {
                        0.32
                    } else if available {
                        1.0
                    } else {
                        0.25
                    },
                );
                if let Some(angle) = match key.label.as_str() {
                    "↑" => Some(-90.),
                    "↓" => Some(90.),
                    "←" => Some(180.),
                    "→" => Some(0.),
                    _ => None,
                } {
                    let _ = cr.save();
                    cr.translate(key.x + key.width / 2., key.y + 20.);
                    cr.rotate(angle * std::f64::consts::PI / 180.);
                    cr.set_line_width(1.5);
                    cr.move_to(-5., 0.);
                    cr.line_to(5., 0.);
                    cr.move_to(1., -4.);
                    cr.line_to(5., 0.);
                    cr.line_to(1., 4.);
                    let _ = cr.stroke();
                    let _ = cr.restore();
                } else if let Ok(e) = cr.text_extents(&key.label) {
                    cr.move_to(
                        key.x + (key.width - e.width()) / 2. - e.x_bearing(),
                        key.y + 23.,
                    );
                    let _ = cr.show_text(&key.label);
                }
                if p.assignments.contains_key(&key.id) {
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                    cr.arc(
                        key.x + key.width - 7.,
                        key.y + 7.,
                        2.,
                        0.,
                        std::f64::consts::TAU,
                    );
                    let _ = cr.fill();
                }
            }
        });
    }
    if select {
        let click = gtk::GestureClick::new();
        let (s, a) = (state.clone(), area.clone());
        click.connect_pressed(move |_, _, x, y| {
            let scale = (a.width() as f64 / 892.).min(a.height() as f64 / 306.);
            let ox = (a.width() as f64 - 888. * scale) / 2.;
            let oy = (a.height() as f64 - 300. * scale) / 2.;
            let (x, y) = ((x - ox) / scale, (y - oy) / scale);
            let selected = model::layout()
                .iter()
                .find(|k| x >= k.x && x <= k.x + k.width && y >= k.y && y <= k.y + k.height)
                .map(|k| k.id);
            let available = selected.is_none_or(|id| state_key_available(&s, id));
            if available {
                s.borrow_mut().selected = selected;
            }
            a.queue_draw();
        });
        area.add_controller(click);
    }
    area
}
pub(super) fn state_key_available(s: &Shared, id: usize) -> bool {
    if id == 13 {
        return false;
    }
    let state = s.borrow();
    model::layout()
        .iter()
        .find(|k| k.id == id)
        .is_some_and(|key| {
            state
                .snapshot
                .as_ref()
                .is_none_or(|snapshot| snapshot.key_index(key).is_some())
        })
}
fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    for (cx, cy, a) in [
        (x + w - r, y + r, -90.),
        (x + w - r, y + h - r, 0.),
        (x + r, y + h - r, 90.),
        (x + r, y + r, 180.),
    ] {
        cr.arc(
            cx,
            cy,
            r,
            a * std::f64::consts::PI / 180.,
            (a + 90.) * std::f64::consts::PI / 180.,
        );
    }
    cr.close_path();
}

