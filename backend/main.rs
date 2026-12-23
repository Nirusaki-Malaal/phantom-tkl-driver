use phantom_tkl::{
    device::Keyboard,
    protocol::{Effect, EffectConfig},
};

fn main() {
    let kb = Keyboard::open().expect("Device Not Found");

    let cfg = EffectConfig {
        effect: Effect::Static,
        bright: 4,
        r: 255,
        g: 32,
        b: 32,
        ..Default::default()
    };

    kb.apply(&cfg).expect("Failed to apply effect");
    let state = kb.read_state().expect("Failed to read state");
    println!("Current state: {state:?}");
}
