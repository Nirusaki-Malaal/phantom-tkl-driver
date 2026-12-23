use crate::model::{self, Profile};
use anyhow::{Result, anyhow, bail};
use phantom_tkl::{
    device::Keyboard as BackendKeyboard,
    protocol::{Effect, EffectConfig, PollingRate},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub info: Vec<u8>,
    pub settings: Vec<u8>,
    pub config: EffectConfig,
    pub keys: Vec<u8>,
    pub leds: Vec<u8>,
    #[serde(default)]
    pub custom_colors: Vec<u8>,
}

impl Snapshot {
    pub fn key_index(&self, key: &model::Key) -> Option<usize> {
        let a = key.assignment.to_be_bytes();
        self.keys
            .as_chunks::<3>()
            .0
            .iter()
            .position(|k| k == &a[1..])
    }

    pub fn led_index(&self, key: &model::Key) -> Option<usize> {
        let index = self.key_index(key)?;
        let led = *self.leds.get(index)? as usize;
        (led < 128).then_some(led)
    }

    pub fn profile(&self) -> Profile {
        let mut p = Profile {
            name: "From keyboard".into(),
            ..Profile::default()
        };
        let cfg = &self.config;
        p.lighting.mode = cfg.effect as u8;
        p.lighting.brightness = cfg.bright.min(4);
        p.lighting.speed = 4 - cfg.speed.min(4);
        p.lighting.direction = if cfg.direction { 1 } else { 0 };
        p.lighting.rainbow = cfg.rainbow;
        p.lighting.color = [cfg.r, cfg.g, cfg.b];
        p.lighting.custom_slot = cfg.custom_slot.min(9);
        p.lighting.surmount_preset = cfg.group.min(3);
        p.win_lock = cfg.super_lock;
        p.six_key_rollover = !cfg.anti_ghosting;
        p.swap_wasd = cfg.wasd_swap;
        p.polling_rate = cfg.polling_rate as u8;
        for key in model::layout() {
            if let Some(led) = self.led_index(&key)
                && let Some(rgb) = self.custom_colors.get(led * 3..led * 3 + 3)
            {
                p.colors.insert(key.id, [rgb[0], rgb[1], rgb[2]]);
            }
        }
        p
    }
}

pub struct Keyboard {
    inner: BackendKeyboard,
}

impl Keyboard {
    pub fn open() -> Result<Self> {
        let inner = BackendKeyboard::open().map_err(|e| anyhow!(e))?;
        Ok(Self { inner })
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let config = self.inner.read_state().map_err(|e| anyhow!(e))?;
        let keys = self.inner.read_keymap().map_err(|e| anyhow!(e))?.to_vec();
        let leds = self.inner.read_led_map().map_err(|e| anyhow!(e))?.to_vec();
        let custom_colors = if config.effect == Effect::Custom && config.custom_slot < 10 {
            self.inner
                .get_custom_colors(config.custom_slot)
                .map_err(|e| anyhow!(e))?
                .to_vec()
        } else {
            Vec::new()
        };

        let mut info = vec![0u8; 34];
        info[5] = 128;

        let mut settings = vec![0u8; 26];
        settings[1] = config.effect as u8;
        settings[25] = config.custom_slot;

        Ok(Snapshot {
            info,
            settings,
            config,
            keys,
            leds,
            custom_colors,
        })
    }

    pub fn apply_lighting(&self, p: &Profile) -> Result<Snapshot> {
        let cfg = profile_to_config(p)?;
        if cfg.effect == Effect::Custom {
            let slot = cfg.custom_slot.min(9);
            let before = self.snapshot()?;
            let mut rgb = self
                .inner
                .get_custom_colors(slot)
                .map_err(|e| anyhow!(e))?;
            for key in model::layout() {
                if let Some(color) = p.colors.get(&key.id)
                    && let Some(led) = before.led_index(&key)
                {
                    let idx = led * 3;
                    if idx + 2 < rgb.len() {
                        rgb[idx..idx + 3].copy_from_slice(color);
                    }
                }
            }
            self.inner
                .set_custom_colors(slot, &rgb)
                .map_err(|e| anyhow!(e))?;
        }
        self.inner.apply(&cfg).map_err(|e| anyhow!(e))?;
        self.snapshot()
    }

    pub fn apply_system(&self, p: &Profile) -> Result<Snapshot> {
        let cfg = profile_to_config(p)?;
        self.inner.apply(&cfg).map_err(|e| anyhow!(e))?;
        self.snapshot()
    }

    pub fn apply_keys(&self, _p: &Profile) -> Result<Snapshot> {
        bail!("Keymap/macro flashing is not implemented in backend yet")
    }
}

fn profile_to_config(p: &Profile) -> Result<EffectConfig> {
    let effect = Effect::try_from(p.lighting.mode).map_err(|e| anyhow!(e))?;
    let polling_rate = PollingRate::try_from(p.polling_rate).map_err(|e| anyhow!(e))?;
    Ok(EffectConfig {
        effect,
        bright: p.lighting.brightness.min(4),
        speed: 4 - p.lighting.speed.min(4),
        direction: p.lighting.direction != 0,
        rainbow: p.lighting.rainbow,
        r: p.lighting.color[0],
        g: p.lighting.color[1],
        b: p.lighting.color[2],
        group: p.lighting.surmount_preset.min(3),
        anti_ghosting: !p.six_key_rollover,
        super_lock: p.win_lock,
        wasd_swap: p.swap_wasd,
        polling_rate,
        custom_slot: p.lighting.custom_slot.min(9),
    })
}
