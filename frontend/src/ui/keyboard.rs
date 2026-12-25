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
                key.x / 792.0
            } else {
                1.0 - key.x / 792.0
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
            let dx = key.x + key.width / 2.0 - 396.0;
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
            let dx = key.x + key.width / 2.0 - 396.0;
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
            let dx = key.x + key.width / 2.0 - 396.0;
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
            let cx = key.x + key.width / 2.0 - 396.0;
            let cy = key.y + key.height / 2.0 - 150.0;
            let dist = (cx * cx + cy * cy).sqrt() / 420.0;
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

const KNOB_CX: f64 = 765.5;
const KNOB_CY: f64 = 21.5;
const KNOB_R: f64 = 23.0;

fn canvas_transform(w: f64, h: f64) -> (f64, f64, f64) {
    let scale = (w / 804.0).min(h / 316.0);
    let ox = (w - 792.0 * scale) / 2.0;
    let oy = (h - 300.0 * scale) / 2.0;
    (scale, ox, oy)
}

pub(super) fn is_on_knob(w: f64, h: f64, x: f64, y: f64) -> bool {
    let (scale, ox, oy) = canvas_transform(w, h);
    let kx = (x - ox) / scale;
    let ky = (y - oy) / scale;
    (kx - KNOB_CX).hypot(ky - KNOB_CY) <= KNOB_R + 3.0
}

fn system_volume(action: &str) {
    #[cfg(target_os = "linux")]
    {
        let args: &[&str] = match action {
            "up" => &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "3%+"],
            "down" => &["set-volume", "@DEFAULT_AUDIO_SINK@", "3%-"],
            _ => &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"],
        };
        if std::process::Command::new("wpctl").args(args).spawn().is_err() {
            let p_args: &[&str] = match action {
                "up" => &["set-sink-volume", "@DEFAULT_SINK@", "+3%"],
                "down" => &["set-sink-volume", "@DEFAULT_SINK@", "-3%"],
                _ => &["set-sink-mute", "@DEFAULT_SINK@", "toggle"],
            };
            let _ = std::process::Command::new("pactl").args(p_args).spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let script = match action {
            "up" => "set volume output volume ((output volume of (get volume settings)) + 4)",
            "down" => "set volume output volume ((output volume of (get volume settings)) - 4)",
            _ => "set volume output muted (not (output muted of (get volume settings)))",
        };
        let _ = std::process::Command::new("osascript")
            .args(["-e", script])
            .spawn();
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let _ = action;
}

pub(super) fn keyboard_view(state: &Shared, select: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(792);
    area.set_content_height(350);
    area.set_hexpand(true);

    let knob_angle = std::rc::Rc::new(std::cell::Cell::new(0.0f64));
    let knob_muted = std::rc::Rc::new(std::cell::Cell::new(false));
    let knob_hover = std::rc::Rc::new(std::cell::Cell::new(false));
    let pointer_pos = std::rc::Rc::new(std::cell::Cell::new((0.0f64, 0.0f64)));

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
        let knob_angle = knob_angle.clone();
        let knob_muted = knob_muted.clone();
        let knob_hover = knob_hover.clone();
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
            let (scale, ox, oy) = canvas_transform(w as f64, h as f64);
            cr.translate(ox, oy);
            cr.scale(scale, scale);

            // Subtle chassis indicator LEDs (C, W, ↓) in the exploded gap between main block and nav column
            draw_indicators(cr, connected, p.win_lock);

            // Rotary volume knob SVG artwork at top-right (above Home/Ins)
            draw_knob(
                cr,
                KNOB_CX,
                KNOB_CY,
                KNOB_R,
                connected,
                knob_angle.get(),
                knob_muted.get(),
                knob_hover.get(),
            );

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
                let alpha = if !connected {
                    0.46
                } else if available {
                    0.96
                } else {
                    0.25
                };
                draw_key_legends(cr, &key, alpha);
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
    // Hover tracking for knob cursor & highlight ring
    {
        let motion = gtk::EventControllerMotion::new();
        let (a, kh, pp) = (area.clone(), knob_hover.clone(), pointer_pos.clone());
        motion.connect_motion(move |_, x, y| {
            pp.set((x, y));
            let over = is_on_knob(a.width() as f64, a.height() as f64, x, y);
            if kh.get() != over {
                kh.set(over);
                a.set_cursor_from_name(Some(if over { "pointer" } else { "default" }));
                a.queue_draw();
            }
        });
        let (a2, kh2) = (area.clone(), knob_hover.clone());
        motion.connect_leave(move |_| {
            if kh2.get() {
                kh2.set(false);
                a2.set_cursor_from_name(Some("default"));
                a2.queue_draw();
            }
        });
        area.add_controller(motion);
    }

    // Scroll over the knob to turn volume up/down and rotate the dial
    {
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let (a, ka, km, pp) = (
            area.clone(),
            knob_angle.clone(),
            knob_muted.clone(),
            pointer_pos.clone(),
        );
        scroll.connect_scroll(move |_, _, dy| {
            let (x, y) = pp.get();
            if !is_on_knob(a.width() as f64, a.height() as f64, x, y) {
                return glib::Propagation::Proceed;
            }
            if dy < 0.0 {
                ka.set(ka.get() + 0.35);
                km.set(false);
                system_volume("up");
            } else if dy > 0.0 {
                ka.set(ka.get() - 0.35);
                system_volume("down");
            }
            a.queue_draw();
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
    }

    // Click knob to toggle mute; click keys to select (when `select` is true)
    {
        let click = gtk::GestureClick::new();
        let (s, a, km) = (state.clone(), area.clone(), knob_muted.clone());
        click.connect_pressed(move |_, _, x, y| {
            if is_on_knob(a.width() as f64, a.height() as f64, x, y) {
                km.set(!km.get());
                system_volume("mute");
                a.queue_draw();
                return;
            }
            if !select {
                return;
            }
            let (scale, ox, oy) = canvas_transform(a.width() as f64, a.height() as f64);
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

/// Indicator strip between main block (x=715) and nav column (x=744): C, W, and ↓ LEDs.
fn draw_indicators(cr: &cairo::Context, connected: bool, win_lock: bool) {
    let cx = 729.5;
    let items: [(&str, f64, bool); 3] = [
        ("C", 86.5, false),
        ("W", 134.5, connected && win_lock),
        ("↓", 182.5, connected),
    ];
    cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    // Bump default font size on indicators slightly
    cr.set_font_size(9.5);
    // Label above LED dot
    for (lbl, cy, lit) in items {
        cr.set_source_rgba(0.92, 0.92, 0.95, if connected { 0.88 } else { 0.50 });
        if lbl == "↓" {
            let _ = cr.save();
            cr.set_line_width(1.2);
            cr.move_to(cx, cy - 11.0);
            cr.line_to(cx, cy - 4.0);
            cr.move_to(cx - 2.8, cy - 6.8);
            cr.line_to(cx, cy - 4.0);
            cr.line_to(cx + 2.8, cy - 6.8);
            let _ = cr.stroke();
            let _ = cr.restore();
        } else if let Ok(e) = cr.text_extents(lbl) {
            cr.move_to(cx - e.width() / 2.0 - e.x_bearing(), cy - 4.0);
            let _ = cr.show_text(lbl);
        }
        // Soft LED halo when lit
        if lit {
            cr.set_source_rgba(0.95, 0.98, 1.0, 0.34);
            cr.new_sub_path();
            cr.arc(cx, cy + 3.4, 5.2, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
        } else {
            cr.set_source_rgba(0.32, 0.32, 0.36, 0.80);
        }
        cr.new_sub_path();
        cr.arc(cx, cy + 3.4, 2.3, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    }
}

/// Rotary volume knob matching `frontend/assets/icons/knob.svg`.
#[allow(clippy::too_many_arguments)]
fn draw_knob(
    cr: &cairo::Context,
    cx: f64,
    cy: f64,
    r: f64,
    connected: bool,
    angle: f64,
    muted: bool,
    hovered: bool,
) {
    let _ = cr.save();
    // Subtle hover/mute halo ring
    if hovered || muted {
        cr.new_sub_path();
        if muted {
            cr.set_source_rgba(0.95, 0.30, 0.30, 0.38);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.24);
        }
        cr.arc(cx, cy, r + 3.2, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    }

    // Soft outer drop shadow
    cr.new_sub_path();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
    cr.arc(cx, cy + 1.5, r + 1.0, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    // Knurled teeth around outer ring (rotate with `angle`)
    cr.new_sub_path();
    cr.set_source_rgb(0.06, 0.06, 0.07);
    cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
    let teeth = 28;
    cr.set_line_width(1.6);
    if muted {
        cr.set_source_rgba(0.92, 0.34, 0.34, 0.90);
    } else if hovered {
        cr.set_source_rgba(0.88, 0.90, 0.95, 0.95);
    } else {
        cr.set_source_rgba(0.45, 0.46, 0.50, if connected { 0.85 } else { 0.55 });
    }
    for i in 0..teeth {
        let a = (i as f64 / teeth as f64) * std::f64::consts::TAU + angle;
        cr.move_to(cx + a.cos() * (r - 2.4), cy + a.sin() * (r - 2.4));
        cr.line_to(cx + a.cos() * r, cy + a.sin() * r);
        let _ = cr.stroke();
    }

    // Metallic bevel ring
    let rim = cairo::LinearGradient::new(cx - r, cy - r, cx + r, cy + r);
    if muted {
        rim.add_color_stop_rgba(0.0, 0.92, 0.36, 0.36, 1.0);
        rim.add_color_stop_rgba(0.5, 0.40, 0.14, 0.14, 1.0);
        rim.add_color_stop_rgba(1.0, 0.78, 0.28, 0.28, 1.0);
    } else {
        rim.add_color_stop_rgba(0.0, 0.52, 0.54, 0.58, 1.0);
        rim.add_color_stop_rgba(0.45, 0.18, 0.19, 0.22, 1.0);
        rim.add_color_stop_rgba(1.0, 0.36, 0.38, 0.42, 1.0);
    }
    cr.set_line_width(2.0);
    cr.new_sub_path();
    cr.arc(cx, cy, r - 2.6, 0.0, std::f64::consts::TAU);
    let _ = cr.set_source(&rim);
    let _ = cr.stroke();

    // Brushed dark inner dial face
    let face_r = r - 4.6;
    let face = cairo::RadialGradient::new(cx - 3.5, cy - 3.5, 2.0, cx, cy, face_r);
    face.add_color_stop_rgba(0.0, 0.20, 0.21, 0.24, 1.0);
    face.add_color_stop_rgba(0.7, 0.08, 0.09, 0.10, 1.0);
    face.add_color_stop_rgba(1.0, 0.03, 0.04, 0.05, 1.0);
    cr.new_sub_path();
    cr.arc(cx, cy, face_r, 0.0, std::f64::consts::TAU);
    let _ = cr.set_source(&face);
    let _ = cr.fill();

    // Center emblem rotates with dial scroll angle
    let _ = cr.save();
    cr.translate(cx, cy);
    cr.rotate(angle);
    let s = r * 0.45;
    let alpha = if hovered {
        1.0
    } else if connected {
        0.94
    } else {
        0.60
    };
    if muted {
        cr.set_source_rgba(1.0, 0.42, 0.42, alpha);
    } else {
        cr.set_source_rgba(0.92, 0.93, 0.95, alpha);
    }
    cr.set_line_width(1.5);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.move_to(0.0, -s);
    cr.line_to(s, 0.0);
    cr.line_to(0.0, s);
    cr.line_to(-s, 0.0);
    cr.close_path();
    let _ = cr.stroke();
    cr.set_line_width(1.2);
    cr.move_to(0.0, -s);
    cr.line_to(0.0, s);
    let _ = cr.stroke();
    cr.move_to(-s * 0.62, 0.0);
    cr.line_to(0.0, -s * 0.62);
    cr.line_to(0.0, s * 0.62);
    cr.close_path();
    let _ = cr.fill();
    cr.move_to(s * 0.22, -s * 0.26);
    cr.line_to(s * 0.62, 0.0);
    cr.line_to(s * 0.22, s * 0.26);
    cr.close_path();
    let _ = cr.stroke();
    let _ = cr.restore();

    // Small notch marker at top edge rotating with volume
    let ma = -std::f64::consts::FRAC_PI_2 + angle;
    cr.new_sub_path();
    cr.set_source_rgba(
        if muted { 1.0 } else { 1.0 },
        if muted { 0.38 } else { 1.0 },
        if muted { 0.38 } else { 1.0 },
        if hovered || muted { 0.95 } else { 0.65 },
    );
    cr.arc(cx + ma.cos() * (r - 5.8), cy + ma.sin() * (r - 5.8), 1.3, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
    let _ = cr.restore();
}

/// Draws primary legend, shifted legend, and hardware sub-icons matching the physical Phantom TKL.
fn draw_key_legends(cr: &cairo::Context, key: &model::Key, alpha: f64) {
    let cx = key.x + key.width / 2.0;
    let sub_y = key.y + 30.0;
    let sub_alpha = alpha * 0.72;
    let has_sub = matches!(
        key.id,
        0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 56 | 21 | 22 | 23 | 24 | 36 | 44 | 55 | 37 | 75 | 58 | 86 | 96 | 106 | 113 | 114 | 115
    );

    cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    cr.set_source_rgba(0.94, 0.94, 0.96, alpha);

    // Special primary drawings: Space bar light strip, Backspace arrow, Arrow keys
    if key.id == 108 {
        cr.set_source_rgba(0.92, 0.92, 0.95, alpha * 0.75);
        cr.set_line_width(1.6);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.move_to(cx - 32.0, key.y + 21.0);
        cr.line_to(cx + 32.0, key.y + 21.0);
        let _ = cr.stroke();
        return;
    }
    if key.id == 34 {
        cr.set_line_width(1.4);
        cr.move_to(cx + 8.0, key.y + 20.0);
        cr.line_to(cx - 8.0, key.y + 20.0);
        cr.move_to(cx - 4.0, key.y + 16.5);
        cr.line_to(cx - 8.0, key.y + 20.0);
        cr.line_to(cx - 4.0, key.y + 23.5);
        let _ = cr.stroke();
        return;
    }
    if let Some(angle) = match key.label.as_str() {
        "↑" => Some(-90.),
        "↓" => Some(90.),
        "←" => Some(180.),
        "→" => Some(0.),
        _ => None,
    } {
        let ay = key.y + if has_sub { 14.5 } else { 20.0 };
        let _ = cr.save();
        cr.translate(cx, ay);
        cr.rotate(angle * std::f64::consts::PI / 180.);
        cr.set_line_width(1.4);
        cr.move_to(-4.5, 0.);
        cr.line_to(4.5, 0.);
        cr.move_to(1., -3.5);
        cr.line_to(4.5, 0.);
        cr.line_to(1., 3.5);
        let _ = cr.stroke();
        let _ = cr.restore();
    } else {
        // Dual legend support on number/symbol keys (shifted mark in small muted text right next to primary)
        let shifted = match key.id {
            21 => Some("~"),
            22 => Some("!"),
            23 => Some("@"),
            24 => Some("#"),
            25 => Some("$"),
            26 => Some("%"),
            27 => Some("^"),
            28 => Some("&"),
            29 => Some("*"),
            30 => Some("("),
            31 => Some(")"),
            32 => Some("_"),
            33 => Some("+"),
            53 => Some("{"),
            54 => Some("}"),
            55 => Some("|"),
            73 => Some(":"),
            74 => Some("\""),
            92 => Some("<"),
            93 => Some(">"),
            94 => Some("?"),
            _ => None,
        };
        let main_y = key.y + if has_sub { 16.5 } else { 24.0 };
        cr.set_font_size(if has_sub || key.label.len() > 3 { 9.5 } else { 11.5 });
        if let Some(sh) = shifted {
            let main_txt = key.label.as_str();
            if let Ok(e) = cr.text_extents(main_txt) {
                cr.move_to(cx - e.width() / 2.0 - 4.0 - e.x_bearing(), main_y);
                let _ = cr.show_text(main_txt);
            }
            cr.set_font_size(7.8);
            cr.set_source_rgba(0.86, 0.86, 0.90, alpha * 0.65);
            cr.move_to(cx + 3.5, main_y - 1.0);
            let _ = cr.show_text(sh);
        } else if let Ok(e) = cr.text_extents(&key.label) {
            cr.move_to(cx - e.width() / 2.0 - e.x_bearing(), main_y);
            let _ = cr.show_text(&key.label);
        }
    }

    // Sub-legends and small vector icons below the primary legend
    cr.set_source_rgba(0.88, 0.88, 0.92, sub_alpha);
    cr.set_line_width(1.0);
    match key.id {
        0 => {
            // Esc: target / concentric ring
            cr.new_sub_path();
            cr.arc(cx, sub_y, 3.8, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.arc(cx, sub_y, 1.3, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        1 => {
            // F1: music note
            cr.new_sub_path();
            cr.arc(cx - 1.8, sub_y + 2.2, 1.6, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            cr.move_to(cx - 0.3, sub_y + 2.2);
            cr.line_to(cx - 0.3, sub_y - 3.5);
            cr.line_to(cx + 3.0, sub_y - 2.2);
            let _ = cr.stroke();
        }
        2 => draw_speaker(cr, cx, sub_y, "-"),
        3 => draw_speaker(cr, cx, sub_y, "+"),
        4 => draw_speaker(cr, cx, sub_y, "x"),
        5 => {
            // F5: stop square
            cr.rectangle(cx - 2.7, sub_y - 2.7, 5.4, 5.4);
            let _ = cr.fill();
        }
        6 => {
            // F6: previous track |◄
            cr.move_to(cx - 3.2, sub_y - 3.0);
            cr.line_to(cx - 3.2, sub_y + 3.0);
            let _ = cr.stroke();
            cr.move_to(cx + 2.8, sub_y - 3.0);
            cr.line_to(cx - 2.0, sub_y);
            cr.line_to(cx + 2.8, sub_y + 3.0);
            cr.close_path();
            let _ = cr.fill();
        }
        7 => {
            // F7: play / pause ►||
            cr.move_to(cx - 4.2, sub_y - 3.0);
            cr.line_to(cx + 0.3, sub_y);
            cr.line_to(cx - 4.2, sub_y + 3.0);
            cr.close_path();
            let _ = cr.fill();
            cr.move_to(cx + 1.8, sub_y - 2.8);
            cr.line_to(cx + 1.8, sub_y + 2.8);
            cr.move_to(cx + 4.0, sub_y - 2.8);
            cr.line_to(cx + 4.0, sub_y + 2.8);
            let _ = cr.stroke();
        }
        8 => {
            // F8: next track ►|
            cr.move_to(cx - 2.8, sub_y - 3.0);
            cr.line_to(cx + 2.0, sub_y);
            cr.line_to(cx - 2.8, sub_y + 3.0);
            cr.close_path();
            let _ = cr.fill();
            cr.move_to(cx + 3.2, sub_y - 3.0);
            cr.line_to(cx + 3.2, sub_y + 3.0);
            let _ = cr.stroke();
        }
        9 => {
            // F9: mail envelope
            cr.rectangle(cx - 4.2, sub_y - 2.7, 8.4, 5.4);
            let _ = cr.stroke();
            cr.move_to(cx - 4.2, sub_y - 2.7);
            cr.line_to(cx, sub_y + 0.6);
            cr.line_to(cx + 4.2, sub_y - 2.7);
            let _ = cr.stroke();
        }
        10 => {
            // F10: browser globe
            cr.new_sub_path();
            cr.arc(cx, sub_y, 3.6, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.move_to(cx - 3.6, sub_y);
            cr.line_to(cx + 3.6, sub_y);
            cr.move_to(cx, sub_y - 3.6);
            cr.line_to(cx, sub_y + 3.6);
            let _ = cr.stroke();
        }
        11 => {
            // F11: monitor / PC
            cr.rectangle(cx - 4.0, sub_y - 3.0, 8.0, 4.8);
            let _ = cr.stroke();
            cr.move_to(cx - 2.0, sub_y + 3.0);
            cr.line_to(cx + 2.0, sub_y + 3.0);
            let _ = cr.stroke();
        }
        12 => {
            // F12: calculator
            cr.rectangle(cx - 3.0, sub_y - 3.5, 6.0, 7.0);
            let _ = cr.stroke();
            cr.move_to(cx - 3.0, sub_y - 1.0);
            cr.line_to(cx + 3.0, sub_y - 1.0);
            cr.move_to(cx, sub_y - 1.0);
            cr.line_to(cx, sub_y + 3.5);
            let _ = cr.stroke();
        }
        21 => draw_sub_text(cr, cx, sub_y + 2.0, "REC"),
        56 => draw_sub_text(cr, cx, sub_y + 2.0, "ScrLk"),
        36 => draw_sub_text(cr, cx, sub_y + 2.0, "Ins"),
        37 => draw_sub_text(cr, cx, sub_y + 2.0, "PrtSc"),
        58 => draw_sub_text(cr, cx, sub_y + 2.0, "Pause"),
        22 | 23 | 24 | 75 | 86 | 96 => draw_sun(cr, cx, sub_y, true),
        114 => draw_sun(cr, cx, sub_y, false),
        44 => {
            // W: WASD swap arrows
            cr.move_to(cx - 4.2, sub_y - 1.2);
            cr.line_to(cx + 4.2, sub_y - 1.2);
            cr.move_to(cx + 2.0, sub_y - 3.0);
            cr.line_to(cx + 4.2, sub_y - 1.2);
            cr.move_to(cx + 4.2, sub_y + 1.4);
            cr.line_to(cx - 4.2, sub_y + 1.4);
            cr.move_to(cx - 2.0, sub_y + 3.2);
            cr.line_to(cx - 4.2, sub_y + 1.4);
            let _ = cr.stroke();
        }
        55 => {
            // \: color/mode cycle infinity loop
            cr.new_sub_path();
            cr.arc(cx - 2.3, sub_y, 2.0, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.arc(cx + 2.3, sub_y, 2.0, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
        }
        106 => {
            // Win: small padlock
            cr.rectangle(cx - 3.0, sub_y - 0.8, 6.0, 4.2);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.arc(cx, sub_y - 0.8, 2.0, std::f64::consts::PI, 0.0);
            let _ = cr.stroke();
        }
        113 => {
            // ←: speed dial −
            cr.new_sub_path();
            cr.arc(cx, sub_y + 1.0, 3.6, std::f64::consts::PI, 0.0);
            let _ = cr.stroke();
            cr.move_to(cx, sub_y + 1.0);
            cr.line_to(cx - 2.2, sub_y - 1.6);
            let _ = cr.stroke();
        }
        115 => {
            // →: speed dial +
            cr.new_sub_path();
            cr.arc(cx, sub_y + 1.0, 3.6, std::f64::consts::PI, 0.0);
            let _ = cr.stroke();
            cr.move_to(cx, sub_y + 1.0);
            cr.line_to(cx + 2.2, sub_y - 1.6);
            let _ = cr.stroke();
        }
        _ => {}
    }
}

fn draw_sub_text(cr: &cairo::Context, cx: f64, y: f64, text: &str) {
    cr.set_font_size(7.0);
    if let Ok(e) = cr.text_extents(text) {
        cr.move_to(cx - e.width() / 2.0 - e.x_bearing(), y);
        let _ = cr.show_text(text);
    }
}

fn draw_sun(cr: &cairo::Context, cx: f64, cy: f64, filled: bool) {
    cr.new_sub_path();
    cr.arc(cx, cy, 2.0, 0.0, std::f64::consts::TAU);
    if filled {
        let _ = cr.fill();
    } else {
        let _ = cr.stroke();
    }
    for i in 0..8 {
        let a = i as f64 * std::f64::consts::FRAC_PI_4;
        cr.move_to(cx + a.cos() * 3.0, cy + a.sin() * 3.0);
        cr.line_to(cx + a.cos() * 4.4, cy + a.sin() * 4.4);
        let _ = cr.stroke();
    }
}

fn draw_speaker(cr: &cairo::Context, cx: f64, cy: f64, sym: &str) {
    cr.move_to(cx - 4.8, cy - 1.6);
    cr.line_to(cx - 2.6, cy - 1.6);
    cr.line_to(cx - 0.5, cy - 3.4);
    cr.line_to(cx - 0.5, cy + 3.4);
    cr.line_to(cx - 2.6, cy + 1.6);
    cr.line_to(cx - 4.8, cy + 1.6);
    cr.close_path();
    let _ = cr.fill();
    cr.new_sub_path();
    match sym {
        "-" => {
            cr.move_to(cx + 1.6, cy);
            cr.line_to(cx + 4.8, cy);
            let _ = cr.stroke();
        }
        "+" => {
            cr.move_to(cx + 1.6, cy);
            cr.line_to(cx + 4.8, cy);
            cr.move_to(cx + 3.2, cy - 1.6);
            cr.line_to(cx + 3.2, cy + 1.6);
            let _ = cr.stroke();
        }
        _ => {
            cr.move_to(cx + 1.6, cy - 1.6);
            cr.line_to(cx + 4.6, cy + 1.6);
            cr.move_to(cx + 4.6, cy - 1.6);
            cr.line_to(cx + 1.6, cy + 1.6);
            let _ = cr.stroke();
        }
    }
}

