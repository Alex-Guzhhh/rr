use macroquad::prelude::*;

// ============================================================================
// МОДУЛЬ 1: ПРОЦЕДУРНЫЙ СИНТЕЗАТОР ЗВУКА (PCM WAV В ПАМЯТИ)
// ============================================================================
mod audio {
    use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
    use std::f32::consts::PI;

    pub struct SoundBank {
        pub rifle: Option<Sound>,
        pub shotgun: Option<Sound>,
        pub sniper: Option<Sound>,
        pub smg: Option<Sound>,
        pub hit: Option<Sound>,
        pub headshot: Option<Sound>,
        pub skill: Option<Sound>,
        pub pickup: Option<Sound>,
        pub reload: Option<Sound>,
    }

    impl SoundBank {
        pub async fn generate() -> Self {
            Self {
                rifle: load_wav(0.11, |t, rng| {
                    let env = (-t * 32.0).exp();
                    let tone = (2.0 * PI * (180.0 - t * 900.0).max(50.0) * t).sin();
                    (tone * 0.5 + rng * 0.5) * env * 0.65
                })
                .await,
                shotgun: load_wav(0.24, |t, rng| {
                    let env = (-t * 14.0).exp();
                    let boom = (2.0 * PI * (110.0 - t * 300.0).max(35.0) * t).sin();
                    (boom * 0.6 + rng * 0.7) * env * 0.85
                })
                .await,
                sniper: load_wav(0.32, |t, rng| {
                    let env = (-t * 11.0).exp();
                    let crack = (2.0 * PI * (520.0 * (-t * 15.0).exp() + 70.0) * t).sin();
                    (crack * 0.7 + rng * 0.45) * env * 0.85
                })
                .await,
                smg: load_wav(0.07, |t, rng| {
                    let env = (-t * 48.0).exp();
                    let tone = (2.0 * PI * 260.0 * t).sin();
                    (tone * 0.45 + rng * 0.55) * env * 0.5
                })
                .await,
                hit: load_wav(0.05, |t, _| {
                    let env = (-t * 70.0).exp();
                    (2.0 * PI * 1400.0 * t).sin() * env * 0.5
                })
                .await,
                headshot: load_wav(0.16, |t, _| {
                    let env = (-t * 18.0).exp();
                    let s1 = (2.0 * PI * 1850.0 * t).sin();
                    let s2 = (2.0 * PI * 2480.0 * t).sin();
                    (s1 + s2) * 0.35 * env
                })
                .await,
                skill: load_wav(0.35, |t, _| {
                    let env = (t * 20.0).min(1.0) * (-t * 7.0).exp();
                    let freq = 220.0 + t * 900.0;
                    (2.0 * PI * freq * t).sin() * env * 0.55
                })
                .await,
                pickup: load_wav(0.18, |t, _| {
                    let freq = if t < 0.08 { 660.0 } else { 990.0 };
                    let env = (-t * 14.0).exp();
                    (2.0 * PI * freq * t).sin() * env * 0.45
                })
                .await,
                reload: load_wav(0.14, |t, rng| {
                    let click = if (t - 0.02).abs() < 0.015 || (t - 0.10).abs() < 0.015 {
                        1.0
                    } else {
                        0.0
                    };
                    (rng * 0.4 + (2.0 * PI * 600.0 * t).sin() * 0.6) * click * 0.45
                })
                .await,
            }
        }

        pub fn play(snd: &Option<Sound>, volume: f32) {
            if let Some(s) = snd {
                play_sound(
                    s,
                    PlaySoundParams {
                        looped: false,
                        volume,
                    },
                );
            }
        }
    }

    async fn load_wav(duration_sec: f32, synth: impl Fn(f32, f32) -> f32) -> Option<Sound> {
        let sample_rate: u32 = 22050;
        let num_samples = (sample_rate as f32 * duration_sec) as usize;
        let data_bytes = (num_samples * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);

        // Стандартный 44-байтовый RIFF/WAV заголовок (16-bit Mono PCM)
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());

        // Простой детерминированный LCG для шума
        let mut seed: u32 = 0x1337_CAFE;
        for i in 0..num_samples {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
            let t = i as f32 / sample_rate as f32;
            let sample = synth(t, noise).clamp(-1.0, 1.0);
            let pcm = (sample * i16::MAX as f32) as i16;
            buf.extend_from_slice(&pcm.to_le_bytes());
        }
        load_sound_from_bytes(&buf).await.ok()
    }
}

// ============================================================================
// МОДУЛЬ 2: ОПЕРАТИВНИКИ, ОРУЖИЕ И 14 ROGUELIKE-МОДИФИКАЦИЙ
// ============================================================================
mod config {
    use macroquad::prelude::*;

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum OperativeId {
        Ghost,
        Valkyrie,
        Bastion,
    }

    #[derive(Clone, Copy)]
    pub struct OperativeSpec {
        pub id: OperativeId,
        pub name: &'static str,
        pub role: &'static str,
        pub max_hp: f32,
        pub max_shield: f32,
        pub speed: f32,
        pub skill_name: &'static str,
        pub skill_desc: &'static str,
        pub skill_cd: f32,
        pub passive_desc: &'static str,
        pub accent: Color,
    }

    pub const OPERATIVES: [OperativeSpec; 3] = [
        OperativeSpec {
            id: OperativeId::Ghost,
            name: "GHOST",
            role: "ASSASSIN // FLANKER",
            max_hp: 95.0,
            max_shield: 45.0,
            speed: 8.6,
            skill_name: "PHASE DASH [Q]",
            skill_desc: "Instant forward blink + 3.5s stealth & speed",
            skill_cd: 10.0,
            passive_desc: "+20% headshot dmg, +20% reload speed",
            accent: Color::new(0.15, 0.95, 1.0, 1.0),
        },
        OperativeSpec {
            id: OperativeId::Valkyrie,
            name: "VALKYRIE",
            role: "TACTICAL // MEDIC",
            max_hp: 115.0,
            max_shield: 60.0,
            speed: 7.4,
            skill_name: "NANO-PULSE [Q]",
            skill_desc: "Heals self & allies +45 HP, +25% fire rate (5s)",
            skill_cd: 13.0,
            passive_desc: "Restores +18 HP on every elimination",
            accent: Color::new(0.2, 1.0, 0.55, 1.0),
        },
        OperativeSpec {
            id: OperativeId::Bastion,
            name: "BASTION",
            role: "VANGUARD // TANK",
            max_hp: 155.0,
            max_shield: 95.0,
            speed: 6.3,
            skill_name: "AEGIS OVERDRIVE [Q]",
            skill_desc: "Refills shield + 50% damage reduction (4.5s)",
            skill_cd: 14.0,
            passive_desc: "Permanent -15% incoming damage",
            accent: Color::new(1.0, 0.72, 0.15, 1.0),
        },
    ];

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum WeaponId {
        Impulse,
        Kraken,
        Spectrum,
        Viper,
    }

    #[derive(Clone, Copy)]
    pub struct WeaponSpec {
        pub id: WeaponId,
        pub name: &'static str,
        pub kind: &'static str,
        pub damage: f32,
        pub pellets: u32,
        pub rpm: f32,
        pub mag_size: u32,
        pub reload_time: f32,
        pub spread: f32,
        pub recoil: f32,
        pub automatic: bool,
        pub can_zoom: bool,
        pub hs_mult: f32,
        pub accent: Color,
    }

    pub const WEAPONS: [WeaponSpec; 4] = [
        WeaponSpec {
            id: WeaponId::Impulse,
            name: "VX-47 IMPULSE",
            kind: "ASSAULT RIFLE",
            damage: 24.0,
            pellets: 1,
            rpm: 560.0,
            mag_size: 30,
            reload_time: 1.55,
            spread: 0.015,
            recoil: 0.022,
            automatic: true,
            can_zoom: false,
            hs_mult: 1.9,
            accent: Color::new(0.2, 0.85, 1.0, 1.0),
        },
        WeaponSpec {
            id: WeaponId::Kraken,
            name: "KRAKEN-12",
            kind: "TACTICAL SHOTGUN",
            damage: 14.5,
            pellets: 8,
            rpm: 82.0,
            mag_size: 6,
            reload_time: 2.0,
            spread: 0.068,
            recoil: 0.065,
            automatic: false,
            can_zoom: false,
            hs_mult: 1.5,
            accent: Color::new(1.0, 0.45, 0.15, 1.0),
        },
        WeaponSpec {
            id: WeaponId::Spectrum,
            name: "SPECTRUM-9",
            kind: "RAIL SNIPER [RMB ZOOM]",
            damage: 84.0,
            pellets: 1,
            rpm: 56.0,
            mag_size: 5,
            reload_time: 2.15,
            spread: 0.002,
            recoil: 0.085,
            automatic: false,
            can_zoom: true,
            hs_mult: 2.3,
            accent: Color::new(0.85, 0.3, 1.0, 1.0),
        },
        WeaponSpec {
            id: WeaponId::Viper,
            name: "VIPER-X",
            kind: "CYBER SMG",
            damage: 15.0,
            pellets: 1,
            rpm: 880.0,
            mag_size: 42,
            reload_time: 1.25,
            spread: 0.026,
            recoil: 0.014,
            automatic: true,
            can_zoom: false,
            hs_mult: 1.75,
            accent: Color::new(0.25, 1.0, 0.65, 1.0),
        },
    ];

    #[derive(Clone, Copy)]
    pub struct Perk {
        pub id: usize,
        pub name: &'static str,
        pub desc: &'static str,
        pub rarity_color: Color,
    }

    pub const PERKS: [Perk; 14] = [
        Perk { id: 0,  name: "OVERCLOCKED BARREL", desc: "+20% Weapon Damage", rarity_color: Color::new(1.0, 0.4, 0.3, 1.0) },
        Perk { id: 1,  name: "TITAN PLATING",      desc: "+35 Max HP & Full Heal", rarity_color: Color::new(0.3, 1.0, 0.5, 1.0) },
        Perk { id: 2,  name: "QUANTUM CAPACITOR",  desc: "+35 Max Shield & Faster Regen", rarity_color: Color::new(0.2, 0.85, 1.0, 1.0) },
        Perk { id: 3,  name: "CRYO-COOLANT",       desc: "+18% Fire Rate", rarity_color: Color::new(0.4, 0.9, 1.0, 1.0) },
        Perk { id: 4,  name: "QUICK-SWAP MAG",     desc: "+30% Magazine & -25% Reload", rarity_color: Color::new(1.0, 0.8, 0.25, 1.0) },
        Perk { id: 5,  name: "VAMPIRIC ROUNDS",    desc: "15% Lifesteal on Hit", rarity_color: Color::new(1.0, 0.2, 0.55, 1.0) },
        Perk { id: 6,  name: "CYBER-STRIDERS",     desc: "+16% Movement Speed", rarity_color: Color::new(0.3, 1.0, 0.8, 1.0) },
        Perk { id: 7,  name: "NEURAL TARGETING",   desc: "+35% Headshot Multiplier", rarity_color: Color::new(1.0, 0.85, 0.1, 1.0) },
        Perk { id: 8,  name: "TACTICAL OVERDRIVE", desc: "-30% Skill [Q] Cooldown", rarity_color: Color::new(0.75, 0.4, 1.0, 1.0) },
        Perk { id: 9,  name: "SQUAD UPLINK",       desc: "+22% Allied Bot HP & Damage", rarity_color: Color::new(0.35, 0.65, 1.0, 1.0) },
        Perk { id: 10, name: "PLASMA CRIT CORE",   desc: "+15% Chance for 2x Critical Hit", rarity_color: Color::new(1.0, 0.3, 0.9, 1.0) },
        Perk { id: 11, name: "REACTIVE ARMOR",     desc: "-15% Incoming Damage", rarity_color: Color::new(0.95, 0.65, 0.2, 1.0) },
        Perk { id: 12, name: "CORE RESTORATION",   desc: "+1 Integrity Core (max 3) & +25 HP", rarity_color: Color::new(0.2, 1.0, 0.9, 1.0) },
        Perk { id: 13, name: "ZERO-G STABILIZER",  desc: "-45% Recoil & Spread", rarity_color: Color::new(0.6, 0.95, 0.4, 1.0) },
    ];

    #[derive(Clone)]
    pub struct PlayerMods {
        pub dmg_mult: f32,
        pub bonus_hp: f32,
        pub bonus_shield: f32,
        pub shield_regen_mult: f32,
        pub fire_rate_mult: f32,
        pub mag_mult: f32,
        pub reload_mult: f32,
        pub lifesteal: f32,
        pub speed_mult: f32,
        pub hs_bonus: f32,
        pub cd_mult: f32,
        pub ally_buff: f32,
        pub crit_chance: f32,
        pub dmg_taken_mult: f32,
        pub recoil_mult: f32,
        pub acquired_names: Vec<&'static str>,
    }

    impl Default for PlayerMods {
        fn default() -> Self {
            Self {
                dmg_mult: 1.0,
                bonus_hp: 0.0,
                bonus_shield: 0.0,
                shield_regen_mult: 1.0,
                fire_rate_mult: 1.0,
                mag_mult: 1.0,
                reload_mult: 1.0,
                lifesteal: 0.0,
                speed_mult: 1.0,
                hs_bonus: 0.0,
                cd_mult: 1.0,
                ally_buff: 1.0,
                crit_chance: 0.0,
                dmg_taken_mult: 1.0,
                recoil_mult: 1.0,
                acquired_names: Vec::new(),
            }
        }
    }

    impl PlayerMods {
        pub fn apply(&mut self, perk_id: usize, cores: &mut i32) {
            let p = PERKS[perk_id];
            self.acquired_names.push(p.name);
            match perk_id {
                0 => self.dmg_mult *= 1.20,
                1 => self.bonus_hp += 35.0,
                2 => {
                    self.bonus_shield += 35.0;
                    self.shield_regen_mult *= 1.35;
                }
                3 => self.fire_rate_mult *= 1.18,
                4 => {
                    self.mag_mult *= 1.30;
                    self.reload_mult *= 0.75;
                }
                5 => self.lifesteal += 0.15,
                6 => self.speed_mult *= 1.16,
                7 => self.hs_bonus += 0.35,
                8 => self.cd_mult *= 0.70,
                9 => self.ally_buff *= 1.22,
                10 => self.crit_chance = (self.crit_chance + 0.15).min(0.75),
                11 => self.dmg_taken_mult *= 0.85,
                12 => {
                    *cores = (*cores + 1).min(3);
                    self.bonus_hp += 25.0;
                }
                13 => self.recoil_mult *= 0.55,
                _ => {}
            }
        }
    }
}

// ============================================================================
// МОДУЛЬ 3: ТАКТИЧЕСКАЯ АРЕНА, КОЛЛИЗИИ AABB И RAYCAST
// ============================================================================
mod map {
    use macroquad::prelude::*;

    pub const ARENA_HALF: f32 = 38.0;

    #[derive(Clone, Copy)]
    pub struct Wall {
        pub min: Vec3,
        pub max: Vec3,
        pub color: Color,
        pub trim: Color,
    }

    impl Wall {
        pub fn from_center(center: Vec3, size: Vec3, color: Color, trim: Color) -> Self {
            let h = size * 0.5;
            Self {
                min: center - h,
                max: center + h,
                color,
                trim,
            }
        }

        pub fn center(&self) -> Vec3 {
            (self.min + self.max) * 0.5
        }

        pub fn size(&self) -> Vec3 {
            self.max - self.min
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum PickupKind {
        Medkit,
        AmmoShield,
    }

    #[derive(Clone, Copy)]
    pub struct Pickup {
        pub pos: Vec3,
        pub kind: PickupKind,
        pub cooldown: f32,
    }

    pub struct Arena {
        pub walls: Vec<Wall>,
        pub pickups: Vec<Pickup>,
        pub blue_spawns: [Vec3; 5],
        pub red_spawns: [Vec3; 5],
        pub lane_waypoints: [[Vec3; 4]; 3],
    }

    impl Arena {
        pub fn build_sector_09() -> Self {
            let dark_steel = Color::new(0.11, 0.14, 0.21, 1.0);
            let mid_cover = Color::new(0.16, 0.20, 0.29, 1.0);
            let cyan_trim = Color::new(0.1, 0.9, 1.0, 1.0);
            let magenta_trim = Color::new(1.0, 0.18, 0.62, 1.0);
            let amber_trim = Color::new(1.0, 0.72, 0.15, 1.0);

            let mut walls = Vec::new();
            let h = ARENA_HALF;

            // Внешний периметр арены
            walls.push(Wall::from_center(vec3(0.0, 3.5, -h - 1.0), vec3(h * 2.0 + 4.0, 7.0, 2.0), dark_steel, magenta_trim));
            walls.push(Wall::from_center(vec3(0.0, 3.5,  h + 1.0), vec3(h * 2.0 + 4.0, 7.0, 2.0), dark_steel, cyan_trim));
            walls.push(Wall::from_center(vec3(-h - 1.0, 3.5, 0.0), vec3(2.0, 7.0, h * 2.0 + 4.0), dark_steel, cyan_trim));
            walls.push(Wall::from_center(vec3( h + 1.0, 3.5, 0.0), vec3(2.0, 7.0, h * 2.0 + 4.0), dark_steel, magenta_trim));

            // Центральный пьедестал Энергоядра
            walls.push(Wall::from_center(vec3(0.0, 1.4, 0.0), vec3(5.2, 2.8, 5.2), Color::new(0.12, 0.12, 0.24, 1.0), amber_trim));

            // 4 угловых защитных монолита вокруг центра (разделяют мид и фланги)
            for &(sx, sz) in &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let trim = if sz > 0.0 { cyan_trim } else { magenta_trim };
                // Большие разделители линий
                walls.push(Wall::from_center(
                    vec3(sx * 15.0, 2.6, sz * 12.0),
                    vec3(2.6, 5.2, 12.0),
                    dark_steel,
                    trim,
                ));
                // Тактические полуукрытия на флангах
                walls.push(Wall::from_center(
                    vec3(sx * 27.0, 1.35, sz * 9.0),
                    vec3(6.5, 2.7, 2.2),
                    mid_cover,
                    amber_trim,
                ));
                // Прикрытие баз (спавнов)
                walls.push(Wall::from_center(
                    vec3(sx * 8.5, 1.8, sz * 25.5),
                    vec3(7.0, 3.6, 2.2),
                    mid_cover,
                    trim,
                ));
            }

            // Боковые перемычки по центру флангов
            walls.push(Wall::from_center(vec3(-28.0, 2.0, 0.0), vec3(4.5, 4.0, 3.0), dark_steel, cyan_trim));
            walls.push(Wall::from_center(vec3( 28.0, 2.0, 0.0), vec3(4.5, 4.0, 3.0), dark_steel, magenta_trim));

            // Низкие центральные укрытия по миду
            walls.push(Wall::from_center(vec3(0.0, 0.95,  14.5), vec3(7.5, 1.9, 1.8), mid_cover, cyan_trim));
            walls.push(Wall::from_center(vec3(0.0, 0.95, -14.5), vec3(7.5, 1.9, 1.8), mid_cover, magenta_trim));

            let pickups = vec![
                Pickup { pos: vec3(-22.0, 0.7,  0.0), kind: PickupKind::Medkit, cooldown: 0.0 },
                Pickup { pos: vec3( 22.0, 0.7,  0.0), kind: PickupKind::Medkit, cooldown: 0.0 },
                Pickup { pos: vec3(  0.0, 0.7,  8.5), kind: PickupKind::AmmoShield, cooldown: 0.0 },
                Pickup { pos: vec3(  0.0, 0.7, -8.5), kind: PickupKind::AmmoShield, cooldown: 0.0 },
            ];

            let blue_spawns = [
                vec3(  0.0, 0.0, 32.5),
                vec3(-10.0, 0.0, 33.0),
                vec3( 10.0, 0.0, 33.0),
                vec3(-20.0, 0.0, 31.0),
                vec3( 20.0, 0.0, 31.0),
            ];
            let red_spawns = [
                vec3(  0.0, 0.0, -32.5),
                vec3(-10.0, 0.0, -33.0),
                vec3( 10.0, 0.0, -33.0),
                vec3(-20.0, 0.0, -31.0),
                vec3( 20.0, 0.0, -31.0),
            ];

            // 3 тактические линии движения (Левый фланг, Мид, Правый фланг)
            let lane_waypoints = [
                [vec3(-24.0, 0.0, 22.0), vec3(-22.0, 0.0, 0.0), vec3(-24.0, 0.0, -22.0), vec3(0.0, 0.0, -30.0)],
                [vec3( -6.5, 0.0, 19.0), vec3( -8.0, 0.0, 0.0), vec3(  8.0, 0.0, -19.0), vec3(0.0, 0.0, -28.0)],
                [vec3( 24.0, 0.0, 22.0), vec3( 22.0, 0.0, 0.0), vec3( 24.0, 0.0, -22.0), vec3(0.0, 0.0, -30.0)],
            ];

            Self {
                walls,
                pickups,
                blue_spawns,
                red_spawns,
                lane_waypoints,
            }
        }

        /// Перемещение со скольжением вдоль стен (раздельная проверка по X и Z)
        pub fn move_with_slide(&self, pos: Vec3, delta: Vec3, radius: f32) -> Vec3 {
            let mut next = pos;
            let try_x = vec3(next.x + delta.x, next.y, next.z);
            if !self.collides_circle(try_x, radius) {
                next.x = try_x.x;
            }
            let try_z = vec3(next.x, next.y, next.z + delta.z);
            if !self.collides_circle(try_z, radius) {
                next.z = try_z.z;
            }
            next.x = next.x.clamp(-ARENA_HALF + radius, ARENA_HALF - radius);
            next.z = next.z.clamp(-ARENA_HALF + radius, ARENA_HALF - radius);
            next
        }

        pub fn collides_circle(&self, pos: Vec3, radius: f32) -> bool {
            for w in &self.walls {
                if pos.y > w.max.y || pos.y + 1.8 < w.min.y {
                    continue;
                }
                let cx = pos.x.clamp(w.min.x, w.max.x);
                let cz = pos.z.clamp(w.min.z, w.max.z);
                let dx = pos.x - cx;
                let dz = pos.z - cz;
                if dx * dx + dz * dz < radius * radius {
                    return true;
                }
            }
            false
        }

        /// Ближайшее пересечение луча со стенами арены (Slab Method)
        pub fn raycast_walls(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<f32> {
            let mut best = max_dist;
            let mut hit = false;
            for w in &self.walls {
                if let Some(t) = ray_aabb(origin, dir, w.min, w.max) {
                    if t > 0.01 && t < best {
                        best = t;
                        hit = true;
                    }
                }
            }
            if hit { Some(best) } else { None }
        }

        pub fn has_line_of_sight(&self, a: Vec3, b: Vec3) -> bool {
            let diff = b - a;
            let dist = diff.length();
            if dist < 0.05 {
                return true;
            }
            let dir = diff / dist;
            self.raycast_walls(a, dir, dist - 0.1).is_none()
        }
    }

    pub fn ray_aabb(origin: Vec3, dir: Vec3, bmin: Vec3, bmax: Vec3) -> Option<f32> {
        let inv = vec3(
            if dir.x.abs() < 1e-6 { 1e9 } else { 1.0 / dir.x },
            if dir.y.abs() < 1e-6 { 1e9 } else { 1.0 / dir.y },
            if dir.z.abs() < 1e-6 { 1e9 } else { 1.0 / dir.z },
        );
        let t1 = (bmin.x - origin.x) * inv.x;
        let t2 = (bmax.x - origin.x) * inv.x;
        let t3 = (bmin.y - origin.y) * inv.y;
        let t4 = (bmax.y - origin.y) * inv.y;
        let t5 = (bmin.z - origin.z) * inv.z;
        let t6 = (bmax.z - origin.z) * inv.z;

        let tmin = t1.min(t2).max(t3.min(t4)).max(t5.min(t6));
        let tmax = t1.max(t2).min(t3.max(t4)).min(t5.max(t6));

        if tmax < 0.0 || tmin > tmax {
            None
        } else if tmin > 0.0 {
            Some(tmin)
        } else {
            Some(tmax)
        }
    }

    pub fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
        let oc = origin - center;
        let b = oc.dot(dir);
        let c = oc.dot(oc) - radius * radius;
        let disc = b * b - c;
        if disc < 0.0 {
            return None;
        }
        let t = -b - disc.sqrt();
        if t > 0.01 { Some(t) } else { None }
    }
}

// ============================================================================
// МОДУЛЬ 4: ЯДРО СИМУЛЯЦИИ, ИИ БОТОВ 5VS5 И ROGUELIKE-ПРОГРЕССИЯ
// ============================================================================
mod game {
    use crate::audio::SoundBank;
    use crate::config::*;
    use crate::map::*;
    use macroquad::prelude::*;

    pub const PLAYER_RADIUS: f32 = 0.65;
    pub const EYE_HEIGHT: f32 = 1.62;
    pub const MAX_SECTORS: i32 = 5;

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Team {
        Blue,
        Red,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum ScreenState {
        Menu,
        Playing,
        Paused,
        PerkDraft,
        SectorDefeat,
        RunOver,
        RunVictory,
    }

    pub struct Agent {
        pub id: usize,
        pub name: String,
        pub team: Team,
        pub is_player: bool,
        pub operative: OperativeId,
        pub weapon: WeaponId,
        pub pos: Vec3,
        pub vel_y: f32,
        pub grounded: bool,
        pub yaw: f32,
        pub pitch: f32,
        pub hp: f32,
        pub max_hp: f32,
        pub shield: f32,
        pub max_shield: f32,
        pub shield_delay: f32,
        pub alive: bool,
        pub ammo: u32,
        pub max_ammo: u32,
        pub fire_cd: f32,
        pub reload_timer: f32,
        pub skill_cd: f32,
        pub skill_active: f32,
        pub stealth_timer: f32,
        pub fire_buff_timer: f32,
        pub aegis_timer: f32,
        pub revealed_timer: f32,
        // Поля для ИИ ботов
        pub lane: usize,
        pub wp_index: usize,
        pub strafe_dir: f32,
        pub strafe_timer: f32,
        pub last_pos: Vec3,
        pub stuck_timer: f32,
    }

    impl Agent {
        pub fn eye_pos(&self) -> Vec3 {
            self.pos + vec3(0.0, EYE_HEIGHT, 0.0)
        }

        pub fn head_center(&self) -> Vec3 {
            self.pos + vec3(0.0, 1.64, 0.0)
        }

        pub fn forward(&self) -> Vec3 {
            vec3(
                self.yaw.cos() * self.pitch.cos(),
                self.pitch.sin(),
                self.yaw.sin() * self.pitch.cos(),
            )
            .normalize()
        }
    }

    pub struct Tracer {
        pub start: Vec3,
        pub end: Vec3,
        pub color: Color,
        pub life: f32,
        pub max_life: f32,
    }

    pub struct Spark {
        pub pos: Vec3,
        pub vel: Vec3,
        pub color: Color,
        pub life: f32,
    }

    pub struct KillFeedEntry {
        pub text: String,
        pub color: Color,
        pub timer: f32,
    }

    pub struct GameState {
        pub screen: ScreenState,
        pub selected_op: usize,
        pub selected_wpn: usize,
        pub sector: i32,
        pub cores: i32,
        pub total_kills: u32,
        pub total_headshots: u32,
        pub mods: PlayerMods,
        pub perk_choices: [usize; 3],
        pub arena: Arena,
        pub agents: Vec<Agent>,
        pub tracers: Vec<Tracer>,
        pub sparks: Vec<Spark>,
        pub killfeed: Vec<KillFeedEntry>,
        // Эффекты камеры и HUD
        pub last_mouse: (f32, f32),
        pub cursor_locked: bool,
        pub zoom_t: f32,
        pub recoil_kick: f32,
        pub walk_bob: f32,
        pub hitmarker_timer: f32,
        pub hitmarker_hs: bool,
        pub damage_flash: f32,
        pub status_banner: String,
        pub banner_timer: f32,
        pub spec_target: usize,
        pub spec_fast_forward: bool,
        pub round_end_delay: f32,
    }

    impl GameState {
        pub fn new() -> Self {
            Self {
                screen: ScreenState::Menu,
                selected_op: 0,
                selected_wpn: 0,
                sector: 1,
                cores: 3,
                total_kills: 0,
                total_headshots: 0,
                mods: PlayerMods::default(),
                perk_choices: [0, 1, 2],
                arena: Arena::build_sector_09(),
                agents: Vec::new(),
                tracers: Vec::new(),
                sparks: Vec::new(),
                killfeed: Vec::new(),
                last_mouse: (0.0, 0.0),
                cursor_locked: false,
                zoom_t: 0.0,
                recoil_kick: 0.0,
                walk_bob: 0.0,
                hitmarker_timer: 0.0,
                hitmarker_hs: false,
                damage_flash: 0.0,
                status_banner: String::new(),
                banner_timer: 0.0,
                spec_target: 1,
                spec_fast_forward: false,
                round_end_delay: 0.0,
            }
        }

        pub fn start_new_run(&mut self) {
            self.sector = 1;
            self.cores = 3;
            self.total_kills = 0;
            self.total_headshots = 0;
            self.mods = PlayerMods::default();
            self.start_sector();
        }

        pub fn start_sector(&mut self) {
            self.arena = Arena::build_sector_09();
            self.agents.clear();
            self.tracers.clear();
            self.sparks.clear();
            self.killfeed.clear();
            self.zoom_t = 0.0;
            self.recoil_kick = 0.0;
            self.damage_flash = 0.0;
            self.round_end_delay = 0.0;
            self.spec_fast_forward = false;

            let op = OPERATIVES[self.selected_op];
            let wpn = WEAPONS[self.selected_wpn];
            let p_hp = op.max_hp + self.mods.bonus_hp;
            let p_sh = op.max_shield + self.mods.bonus_shield;
            let p_mag = ((wpn.mag_size as f32) * self.mods.mag_mult).round() as u32;

            // Игрок (индекс 0)
            self.agents.push(Agent {
                id: 0,
                name: format!("YOU [{}]", op.name),
                team: Team::Blue,
                is_player: true,
                operative: op.id,
                weapon: wpn.id,
                pos: self.arena.blue_spawns[0],
                vel_y: 0.0,
                grounded: true,
                yaw: -std::f32::consts::FRAC_PI_2, // Смотрим на север (-Z)
                pitch: 0.0,
                hp: p_hp,
                max_hp: p_hp,
                shield: p_sh,
                max_shield: p_sh,
                shield_delay: 0.0,
                alive: true,
                ammo: p_mag,
                max_ammo: p_mag,
                fire_cd: 0.0,
                reload_timer: 0.0,
                skill_cd: 0.0,
                skill_active: 0.0,
                stealth_timer: 0.0,
                fire_buff_timer: 0.0,
                aegis_timer: 0.0,
                revealed_timer: 0.0,
                lane: 1,
                wp_index: 0,
                strafe_dir: 1.0,
                strafe_timer: 0.0,
                last_pos: self.arena.blue_spawns[0],
                stuck_timer: 0.0,
            });

            // 4 союзных бота (Blue)
            let ally_names = ["APEX-1", "NOVA-2", "ECHO-3", "VOLT-4"];
            for i in 0..4 {
                let b_op = OPERATIVES[i % 3];
                let b_wpn = WEAPONS[i % 4];
                let hp = b_op.max_hp * self.mods.ally_buff;
                let sh = b_op.max_shield * self.mods.ally_buff;
                let spawn = self.arena.blue_spawns[i + 1];
                self.agents.push(Agent {
                    id: i + 1,
                    name: ally_names[i].to_string(),
                    team: Team::Blue,
                    is_player: false,
                    operative: b_op.id,
                    weapon: b_wpn.id,
                    pos: spawn,
                    vel_y: 0.0,
                    grounded: true,
                    yaw: -std::f32::consts::FRAC_PI_2,
                    pitch: 0.0,
                    hp,
                    max_hp: hp,
                    shield: sh,
                    max_shield: sh,
                    shield_delay: 0.0,
                    alive: true,
                    ammo: b_wpn.mag_size,
                    max_ammo: b_wpn.mag_size,
                    fire_cd: 0.4,
                    reload_timer: 0.0,
                    skill_cd: 0.0,
                    skill_active: 0.0,
                    stealth_timer: 0.0,
                    fire_buff_timer: 0.0,
                    aegis_timer: 0.0,
                    revealed_timer: 0.0,
                    lane: i % 3,
                    wp_index: 0,
                    strafe_dir: if i % 2 == 0 { 1.0 } else { -1.0 },
                    strafe_timer: 1.0,
                    last_pos: spawn,
                    stuck_timer: 0.0,
                });
            }

            // 5 вражеских ботов (Red), скалирование сложности по секторам
            let enemy_scale = 1.0 + (self.sector - 1) as f32 * 0.16;
            let enemy_names = ["REAPER-01", "HEX-02", "KRAKEN-03", "SYNTH-04", "OMEGA-05"];
            for i in 0..5 {
                let b_op = OPERATIVES[(i + self.sector as usize) % 3];
                let b_wpn = WEAPONS[(i + 1) % 4];
                let hp = b_op.max_hp * enemy_scale;
                let sh = b_op.max_shield * enemy_scale;
                let spawn = self.arena.red_spawns[i];
                self.agents.push(Agent {
                    id: 5 + i,
                    name: enemy_names[i].to_string(),
                    team: Team::Red,
                    is_player: false,
                    operative: b_op.id,
                    weapon: b_wpn.id,
                    pos: spawn,
                    vel_y: 0.0,
                    grounded: true,
                    yaw: std::f32::consts::FRAC_PI_2,
                    pitch: 0.0,
                    hp,
                    max_hp: hp,
                    shield: sh,
                    max_shield: sh,
                    shield_delay: 0.0,
                    alive: true,
                    ammo: b_wpn.mag_size,
                    max_ammo: b_wpn.mag_size,
                    fire_cd: 0.5,
                    reload_timer: 0.0,
                    skill_cd: 0.0,
                    skill_active: 0.0,
                    stealth_timer: 0.0,
                    fire_buff_timer: 0.0,
                    aegis_timer: 0.0,
                    revealed_timer: 0.0,
                    lane: i % 3,
                    wp_index: 3,
                    strafe_dir: if i % 2 == 0 { 1.0 } else { -1.0 },
                    strafe_timer: 1.0,
                    last_pos: spawn,
                    stuck_timer: 0.0,
                });
            }

            self.screen = ScreenState::Playing;
            self.set_banner(&format!("SECTOR 0{} // ELIMINATE HOSTILE SQUAD", self.sector), 2.8);
            self.lock_cursor(true);
        }

        pub fn lock_cursor(&mut self, lock: bool) {
            self.cursor_locked = lock;
            set_cursor_grab(lock);
            show_mouse(!lock);
            self.last_mouse = mouse_position();
        }

        pub fn set_banner(&mut self, msg: &str, duration: f32) {
            self.status_banner = msg.to_string();
            self.banner_timer = duration;
        }

        pub fn roll_perks(&mut self) {
            let mut pool: Vec<usize> = (0..PERKS.len()).collect();
            for i in 0..3 {
                let idx = rand::gen_range(0, pool.len());
                self.perk_choices[i] = pool.swap_remove(idx);
            }
        }

        pub fn update(&mut self, raw_dt: f32, sfx: &SoundBank) {
            let dt = raw_dt.min(0.05);

            // Обновление таймеров HUD
            self.hitmarker_timer = (self.hitmarker_timer - dt).max(0.0);
            self.damage_flash = (self.damage_flash - dt * 2.2).max(0.0);
            self.banner_timer = (self.banner_timer - dt).max(0.0);
            self.recoil_kick = (self.recoil_kick - dt * 6.5).max(0.0);

            for kf in &mut self.killfeed {
                kf.timer -= dt;
            }
            self.killfeed.retain(|k| k.timer > 0.0);

            if self.screen != ScreenState::Playing {
                return;
            }

            if is_key_pressed(KeyCode::Escape) {
                self.screen = ScreenState::Paused;
                self.lock_cursor(false);
                return;
            }

            // Проверка ускорения в режиме наблюдателя
            let player_alive = self.agents[0].alive;
            if !player_alive {
                if is_key_pressed(KeyCode::Space) {
                    self.spec_fast_forward = !self.spec_fast_forward;
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    self.cycle_spectator_target();
                }
            } else {
                self.spec_fast_forward = false;
            }

            let sim_dt = if !player_alive && self.spec_fast_forward {
                dt * 2.4
            } else {
                dt
            };

            // Обновление частиц и трассеров
            for t in &mut self.tracers {
                t.life -= sim_dt;
            }
            self.tracers.retain(|t| t.life > 0.0);

            for s in &mut self.sparks {
                s.pos += s.vel * sim_dt;
                s.vel.y -= 14.0 * sim_dt;
                s.life -= sim_dt;
            }
            self.sparks.retain(|s| s.life > 0.0);

            // Обновление пикапов
            for p in &mut self.arena.pickups {
                if p.cooldown > 0.0 {
                    p.cooldown = (p.cooldown - sim_dt).max(0.0);
                }
            }

            // Обновление общих таймеров агентов (щит, перезарядка, навыки)
            let shield_mult = self.mods.shield_regen_mult;
            for i in 0..self.agents.len() {
                let a = &mut self.agents[i];
                if !a.alive {
                    continue;
                }
                a.fire_cd = (a.fire_cd - sim_dt).max(0.0);
                a.skill_cd = (a.skill_cd - sim_dt).max(0.0);
                a.skill_active = (a.skill_active - sim_dt).max(0.0);
                a.stealth_timer = (a.stealth_timer - sim_dt).max(0.0);
                a.fire_buff_timer = (a.fire_buff_timer - sim_dt).max(0.0);
                a.aegis_timer = (a.aegis_timer - sim_dt).max(0.0);
                a.revealed_timer = (a.revealed_timer - sim_dt).max(0.0);

                if a.reload_timer > 0.0 {
                    a.reload_timer -= sim_dt;
                    if a.reload_timer <= 0.0 {
                        a.reload_timer = 0.0;
                        a.ammo = a.max_ammo;
                    }
                }

                if a.shield_delay > 0.0 {
                    a.shield_delay -= sim_dt;
                } else if a.shield < a.max_shield {
                    let rate = if a.is_player { 12.0 * shield_mult } else { 8.0 };
                    a.shield = (a.shield + rate * sim_dt).min(a.max_shield);
                }
            }

            // Управление игроком
            if player_alive {
                self.update_player(dt, sfx);
            } else {
                self.ensure_valid_spectator();
            }

            // ИИ всех ботов
            for i in 1..self.agents.len() {
                if self.agents[i].alive {
                    self.update_bot(i, sim_dt, sfx);
                }
            }

            // Подбор пикапов
            self.check_pickups(sfx);

            // Проверка условия победы/поражения сектора
            let blue_alive = self.agents.iter().filter(|a| a.team == Team::Blue && a.alive).count();
            let red_alive = self.agents.iter().filter(|a| a.team == Team::Red && a.alive).count();

            if red_alive == 0 || blue_alive == 0 {
                self.round_end_delay += dt;
                if self.round_end_delay >= 1.4 {
                    self.lock_cursor(false);
                    if red_alive == 0 {
                        if self.sector >= MAX_SECTORS {
                            self.screen = ScreenState::RunVictory;
                        } else {
                            self.roll_perks();
                            self.screen = ScreenState::PerkDraft;
                        }
                    } else {
                        self.cores -= 1;
                        if self.cores <= 0 {
                            self.screen = ScreenState::RunOver;
                        } else {
                            self.screen = ScreenState::SectorDefeat;
                        }
                    }
                }
            }
        }

        fn update_player(&mut self, dt: f32, sfx: &SoundBank) {
            let op = OPERATIVES[self.selected_op];
            let wpn = WEAPONS[self.selected_wpn];

            // Зум на ПКМ для снайперской винтовки
            let zooming = wpn.can_zoom && is_mouse_button_down(MouseButton::Right) && self.agents[0].reload_timer <= 0.0;
            let target_zoom = if zooming { 1.0 } else { 0.0 };
            self.zoom_t += (target_zoom - self.zoom_t) * (dt * 14.0).min(1.0);

            // Обзор мышью (+ стрелки как резерв)
            let sens = if zooming { 0.0014 } else { 0.0028 };
            let m = mouse_position();
            let dx = (m.0 - self.last_mouse.0).clamp(-110.0, 110.0);
            let dy = (m.1 - self.last_mouse.1).clamp(-110.0, 110.0);
            self.last_mouse = m;

            let p = &mut self.agents[0];
            p.yaw += dx * sens;
            p.pitch = (p.pitch - dy * sens).clamp(-1.42, 1.42);

            if is_key_down(KeyCode::Left) { p.yaw -= 2.2 * dt; }
            if is_key_down(KeyCode::Right) { p.yaw += 2.2 * dt; }
            if is_key_down(KeyCode::Up) { p.pitch = (p.pitch + 1.6 * dt).clamp(-1.42, 1.42); }
            if is_key_down(KeyCode::Down) { p.pitch = (p.pitch - 1.6 * dt).clamp(-1.42, 1.42); }

            // Движение WASD
            let fwd_flat = vec3(p.yaw.cos(), 0.0, p.yaw.sin()).normalize();
            let right_flat = fwd_flat.cross(Vec3::Y).normalize();
            let mut wish = Vec3::ZERO;
            if is_key_down(KeyCode::W) { wish += fwd_flat; }
            if is_key_down(KeyCode::S) { wish -= fwd_flat; }
            if is_key_down(KeyCode::D) { wish += right_flat; }
            if is_key_down(KeyCode::A) { wish -= right_flat; }

            let stealth_boost = if p.stealth_timer > 0.0 { 1.35 } else { 1.0 };
            let zoom_slow = if zooming { 0.65 } else { 1.0 };
            let speed = op.speed * self.mods.speed_mult * stealth_boost * zoom_slow;

            if wish.length_squared() > 0.01 {
                let delta = wish.normalize() * speed * dt;
                p.pos = self.arena.move_with_slide(p.pos, delta, PLAYER_RADIUS);
                self.walk_bob += dt * 10.5;
            } else {
                self.walk_bob = 0.0;
            }

            // Прыжок
            if is_key_pressed(KeyCode::Space) && p.grounded {
                p.vel_y = 6.2;
                p.grounded = false;
            }
            p.vel_y -= 18.0 * dt;
            p.pos.y += p.vel_y * dt;
            if p.pos.y <= 0.0 {
                p.pos.y = 0.0;
                p.vel_y = 0.0;
                p.grounded = true;
            }

            // Перезарядка [R]
            if is_key_pressed(KeyCode::R) && p.reload_timer <= 0.0 && p.ammo < p.max_ammo {
                let op_mult = if op.id == OperativeId::Ghost { 0.80 } else { 1.0 };
                p.reload_timer = wpn.reload_time * self.mods.reload_mult * op_mult;
                SoundBank::play(&sfx.reload, 0.45);
            }

            // Активный навык [Q]
            if is_key_pressed(KeyCode::Q) && p.skill_cd <= 0.0 {
                self.activate_player_skill(sfx);
            }

            // Стрельба (ЛКМ)
            let want_fire = if wpn.automatic {
                is_mouse_button_down(MouseButton::Left)
            } else {
                is_mouse_button_pressed(MouseButton::Left)
            };
            if want_fire && self.agents[0].fire_cd <= 0.0 && self.agents[0].reload_timer <= 0.0 {
                if self.agents[0].ammo > 0 {
                    let dir = self.agents[0].forward();
                    self.fire_weapon(0, dir, zooming, sfx);
                } else {
                    let op_mult = if op.id == OperativeId::Ghost { 0.80 } else { 1.0 };
                    self.agents[0].reload_timer = wpn.reload_time * self.mods.reload_mult * op_mult;
                    SoundBank::play(&sfx.reload, 0.45);
                }
            }
        }

        fn activate_player_skill(&mut self, sfx: &SoundBank) {
            let op = OPERATIVES[self.selected_op];
            SoundBank::play(&sfx.skill, 0.5);
            self.agents[0].skill_cd = op.skill_cd * self.mods.cd_mult;

            match op.id {
                OperativeId::Ghost => {
                    // Рывок вперёд + невидимость
                    let yaw = self.agents[0].yaw;
                    let dash_dir = vec3(yaw.cos(), 0.0, yaw.sin()).normalize();
                    for _ in 0..8 {
                        let next = self.arena.move_with_slide(self.agents[0].pos, dash_dir * 0.9, PLAYER_RADIUS);
                        self.agents[0].pos = next;
                    }
                    self.agents[0].stealth_timer = 3.5;
                    self.agents[0].skill_active = 3.5;
                    self.set_banner("PHASE DASH ACTIVE // STEALTH ENGAGED", 1.8);
                }
                OperativeId::Valkyrie => {
                    // Лечение себя и союзников + бафф скорострельности
                    self.agents[0].fire_buff_timer = 5.0;
                    self.agents[0].skill_active = 5.0;
                    for a in &mut self.agents {
                        if a.team == Team::Blue && a.alive {
                            a.hp = (a.hp + 45.0).min(a.max_hp);
                            a.shield = (a.shield + 20.0).min(a.max_shield);
                        }
                    }
                    self.set_banner("NANO-PULSE // SQUAD HEALED + OVERCLOCK", 1.8);
                }
                OperativeId::Bastion => {
                    // Восстановление щита + -50% урона
                    self.agents[0].shield = self.agents[0].max_shield;
                    self.agents[0].aegis_timer = 4.5;
                    self.agents[0].skill_active = 4.5;
                    self.set_banner("AEGIS OVERDRIVE // 50% DAMAGE REDUCTION", 1.8);
                }
            }
        }

        fn update_bot(&mut self, idx: usize, dt: f32, sfx: &SoundBank) {
            let my_team = self.agents[idx].team;
            let my_eye = self.agents[idx].eye_pos();
            let my_pos = self.agents[idx].pos;
            let op_spec = OPERATIVES.iter().find(|o| o.id == self.agents[idx].operative).unwrap();

            // Поиск ближайшего видимого врага
            let mut best_target: Option<(usize, f32)> = None;
            for j in 0..self.agents.len() {
                let other = &self.agents[j];
                if !other.alive || other.team == my_team || other.stealth_timer > 0.0 {
                    continue;
                }
                let dist = my_pos.distance(other.pos);
                if dist < 44.0 && self.arena.has_line_of_sight(my_eye, other.eye_pos()) {
                    if best_target.map_or(true, |(_, d)| dist < d) {
                        best_target = Some((j, dist));
                    }
                }
            }

            // Проверка застревания
            let moved = my_pos.distance(self.agents[idx].last_pos);
            if moved < 0.02 {
                self.agents[idx].stuck_timer += dt;
            } else {
                self.agents[idx].stuck_timer = 0.0;
                self.agents[idx].last_pos = my_pos;
            }

            let speed = op_spec.speed * 0.80;

            if let Some((t_idx, dist)) = best_target {
                let target_pos = self.agents[t_idx].pos;
                let target_eye = self.agents[t_idx].head_center() - vec3(0.0, 0.25, 0.0);
                let to_target = target_eye - my_eye;
                let desired_yaw = to_target.z.atan2(to_target.x);
                let horiz = (to_target.x * to_target.x + to_target.z * to_target.z).sqrt().max(0.01);
                let desired_pitch = to_target.y.atan2(horiz);

                // Плавный поворот к цели
                let bot = &mut self.agents[idx];
                bot.yaw = lerp_angle(bot.yaw, desired_yaw, (dt * 7.5).min(1.0));
                bot.pitch = bot.pitch + (desired_pitch - bot.pitch) * (dt * 7.5).min(1.0);

                // Тактический стрейф во время боя
                bot.strafe_timer -= dt;
                if bot.strafe_timer <= 0.0 || bot.stuck_timer > 0.45 {
                    bot.strafe_dir = -bot.strafe_dir;
                    bot.strafe_timer = rand::gen_range(0.65, 1.55);
                    bot.stuck_timer = 0.0;
                }

                let fwd = vec3(desired_yaw.cos(), 0.0, desired_yaw.sin());
                let right = fwd.cross(Vec3::Y).normalize();
                let mut move_dir = right * bot.strafe_dir * 0.85;
                if dist > 16.0 {
                    move_dir += fwd * 0.55;
                } else if dist < 7.0 {
                    move_dir -= fwd * 0.65;
                }
                let next_pos = self.arena.move_with_slide(bot.pos, move_dir.normalize_or_zero() * speed * dt, PLAYER_RADIUS);
                self.agents[idx].pos = next_pos;

                // Стрельба по цели
                if self.agents[idx].fire_cd <= 0.0 && self.agents[idx].reload_timer <= 0.0 {
                    if self.agents[idx].ammo > 0 {
                        let sector_acc = (0.075 - (self.sector - 1) as f32 * 0.008).max(0.032);
                        let jitter = vec3(
                            rand::gen_range(-sector_acc, sector_acc),
                            rand::gen_range(-sector_acc * 0.7, sector_acc * 0.7),
                            rand::gen_range(-sector_acc, sector_acc),
                        );
                        let aim_dir = (to_target.normalize() + jitter).normalize();
                        self.fire_weapon(idx, aim_dir, false, sfx);
                    } else {
                        let wpn = WEAPONS.iter().find(|w| w.id == self.agents[idx].weapon).unwrap();
                        self.agents[idx].reload_timer = wpn.reload_time * 1.15;
                    }
                }
            } else {
                // Навигация: если мало HP — идём к ближайшей аптечке, иначе по линии
                let low_hp = self.agents[idx].hp < self.agents[idx].max_hp * 0.42;
                let mut goal = None;
                if low_hp {
                    let mut best_d = 30.0;
                    for p in &self.arena.pickups {
                        if p.kind == PickupKind::Medkit && p.cooldown <= 0.0 {
                            let d = my_pos.distance(p.pos);
                            if d < best_d {
                                best_d = d;
                                goal = Some(p.pos);
                            }
                        }
                    }
                }

                let target_wp = if let Some(g) = goal {
                    g
                } else {
                    let lane = self.agents[idx].lane;
                    let wp_i = self.agents[idx].wp_index;
                    let wp = self.arena.lane_waypoints[lane][wp_i];
                    if my_pos.distance(wp) < 3.2 {
                        let bot = &mut self.agents[idx];
                        if bot.team == Team::Blue {
                            if bot.wp_index < 3 { bot.wp_index += 1; } else { bot.lane = (bot.lane + 1) % 3; bot.wp_index = 1; }
                        } else if bot.wp_index > 0 {
                            bot.wp_index -= 1;
                        } else {
                            bot.lane = (bot.lane + 1) % 3;
                            bot.wp_index = 2;
                        }
                    }
                    self.arena.lane_waypoints[self.agents[idx].lane][self.agents[idx].wp_index]
                };

                let mut to_wp = target_wp - my_pos;
                to_wp.y = 0.0;
                if self.agents[idx].stuck_timer > 0.45 {
                    // Объезд препятствия
                    let side = vec3(-to_wp.z, 0.0, to_wp.x).normalize_or_zero() * self.agents[idx].strafe_dir;
                    to_wp = side;
                    if self.agents[idx].stuck_timer > 1.1 {
                        self.agents[idx].strafe_dir = -self.agents[idx].strafe_dir;
                        self.agents[idx].stuck_timer = 0.0;
                    }
                }

                if to_wp.length_squared() > 0.05 {
                    let dir = to_wp.normalize();
                    let yaw = dir.z.atan2(dir.x);
                    self.agents[idx].yaw = lerp_angle(self.agents[idx].yaw, yaw, (dt * 6.0).min(1.0));
                    self.agents[idx].pitch *= 1.0 - (dt * 6.0).min(1.0);
                    let next = self.arena.move_with_slide(my_pos, dir * speed * dt, PLAYER_RADIUS);
                    self.agents[idx].pos = next;
                }
            }
        }

        fn fire_weapon(&mut self, shooter_idx: usize, base_dir: Vec3, zooming: bool, sfx: &SoundBank) {
            let wpn = *WEAPONS.iter().find(|w| w.id == self.agents[shooter_idx].weapon).unwrap();
            let is_player = self.agents[shooter_idx].is_player;
            let shooter_team = self.agents[shooter_idx].team;
            let shooter_op = self.agents[shooter_idx].operative;
            let fire_buff = if self.agents[shooter_idx].fire_buff_timer > 0.0 { 1.25 } else { 1.0 };

            let rate_mult = if is_player { self.mods.fire_rate_mult * fire_buff } else { 0.72 * fire_buff };
            self.agents[shooter_idx].fire_cd = 60.0 / (wpn.rpm * rate_mult);
            self.agents[shooter_idx].ammo = self.agents[shooter_idx].ammo.saturating_sub(1);
            self.agents[shooter_idx].revealed_timer = 2.0;
            self.agents[shooter_idx].stealth_timer = 0.0; // Выстрел снимает невидимость

            if is_player {
                let recoil = wpn.recoil * self.mods.recoil_mult;
                self.recoil_kick = (self.recoil_kick + recoil * 5.0).min(1.0);
                self.agents[0].pitch = (self.agents[0].pitch + recoil * 0.45).clamp(-1.42, 1.42);
                let snd = match wpn.id {
                    WeaponId::Impulse => &sfx.rifle,
                    WeaponId::Kraken => &sfx.shotgun,
                    WeaponId::Spectrum => &sfx.sniper,
                    WeaponId::Viper => &sfx.smg,
                };
                SoundBank::play(snd, 0.35);
            }

            let origin = self.agents[shooter_idx].eye_pos();
            let spread = wpn.spread * if is_player { self.mods.recoil_mult } else { 1.2 } * if zooming { 0.15 } else { 1.0 };

            for _ in 0..wpn.pellets {
                let dir = (base_dir
                    + vec3(
                        rand::gen_range(-spread, spread),
                        rand::gen_range(-spread, spread),
                        rand::gen_range(-spread, spread),
                    ))
                .normalize();

                let max_dist = 95.0;
                let wall_dist = self.arena.raycast_walls(origin, dir, max_dist).unwrap_or(max_dist);

                // Поиск ближайшего попадания по врагу (отдельно голова и торс)
                let mut hit_agent: Option<(usize, f32, bool)> = None;
                for j in 0..self.agents.len() {
                    if j == shooter_idx || !self.agents[j].alive || self.agents[j].team == shooter_team {
                        continue;
                    }
                    let head_c = self.agents[j].head_center();
                    if let Some(th) = ray_sphere(origin, dir, head_c, 0.27) {
                        if th < wall_dist && hit_agent.map_or(true, |(_, d, _)| th < d) {
                            hit_agent = Some((j, th, true));
                        }
                    }
                    let bmin = self.agents[j].pos + vec3(-0.38, 0.05, -0.38);
                    let bmax = self.agents[j].pos + vec3(0.38, 1.48, 0.38);
                    if let Some(tb) = ray_aabb(origin, dir, bmin, bmax) {
                        if tb < wall_dist && hit_agent.map_or(true, |(_, d, _)| tb < d) {
                            hit_agent = Some((j, tb, false));
                        }
                    }
                }

                let end_point = if let Some((victim_idx, dist, is_hs)) = hit_agent {
                    let hit_pos = origin + dir * dist;
                    self.apply_damage(shooter_idx, victim_idx, wpn.damage, wpn.hs_mult, is_hs, shooter_op, hit_pos, sfx);
                    hit_pos
                } else {
                    let hit_pos = origin + dir * wall_dist;
                    self.spawn_sparks(hit_pos, wpn.accent, 3);
                    hit_pos
                };

                let muzzle = origin + dir * 0.45 - vec3(0.0, 0.12, 0.0);
                let tr_color = if shooter_team == Team::Blue { wpn.accent } else { Color::new(1.0, 0.25, 0.3, 1.0) };
                self.tracers.push(Tracer {
                    start: muzzle,
                    end: end_point,
                    color: tr_color,
                    life: 0.09,
                    max_life: 0.09,
                });
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn apply_damage(
            &mut self,
            shooter_idx: usize,
            victim_idx: usize,
            base_dmg: f32,
            wpn_hs_mult: f32,
            is_hs: bool,
            shooter_op: OperativeId,
            hit_pos: Vec3,
            sfx: &SoundBank,
        ) {
            let shooter_is_player = self.agents[shooter_idx].is_player;
            let shooter_team = self.agents[shooter_idx].team;
            let mut dmg = base_dmg;

            if shooter_is_player {
                dmg *= self.mods.dmg_mult;
                if rand::gen_range(0.0, 1.0) < self.mods.crit_chance {
                    dmg *= 2.0;
                }
            } else if shooter_team == Team::Blue {
                dmg *= 0.62 * self.mods.ally_buff;
            } else {
                let sector_dmg = 0.48 + (self.sector - 1) as f32 * 0.09;
                dmg *= sector_dmg;
            }

            if is_hs {
                let mut hs = wpn_hs_mult;
                if shooter_is_player {
                    hs += self.mods.hs_bonus;
                    if shooter_op == OperativeId::Ghost {
                        hs += 0.20;
                    }
                }
                dmg *= hs;
            }

            // Снижение входящего урона цели
            let victim = &mut self.agents[victim_idx];
            if victim.operative == OperativeId::Bastion {
                dmg *= 0.85;
            }
            if victim.aegis_timer > 0.0 {
                dmg *= 0.50;
            }
            if victim.is_player {
                dmg *= self.mods.dmg_taken_mult;
                self.damage_flash = (self.damage_flash + 0.55).min(0.85);
            }

            victim.shield_delay = 3.8;
            if victim.shield > 0.0 {
                let absorbed = victim.shield.min(dmg);
                victim.shield -= absorbed;
                dmg -= absorbed;
            }
            victim.hp -= dmg;
            let killed = victim.hp <= 0.0;
            if killed {
                victim.hp = 0.0;
                victim.alive = false;
            }
            let victim_name = victim.name.clone();
            let victim_is_player = victim.is_player;

            // Вампиризм и фидбек игрока
            if shooter_is_player {
                if self.mods.lifesteal > 0.0 {
                    let heal = (base_dmg * self.mods.lifesteal).max(1.0);
                    self.agents[0].hp = (self.agents[0].hp + heal).min(self.agents[0].max_hp);
                }
                self.hitmarker_timer = 0.16;
                self.hitmarker_hs = is_hs;
                if is_hs {
                    SoundBank::play(&sfx.headshot, 0.45);
                } else {
                    SoundBank::play(&sfx.hit, 0.35);
                }
            }

            self.spawn_sparks(hit_pos, if is_hs { GOLD } else { RED }, if killed { 12 } else { 5 });

            if killed {
                let killer_name = self.agents[shooter_idx].name.clone();
                if shooter_is_player {
                    self.total_kills += 1;
                    if is_hs {
                        self.total_headshots += 1;
                    }
                    // Пассивка Валькирии
                    if shooter_op == OperativeId::Valkyrie {
                        self.agents[0].hp = (self.agents[0].hp + 18.0).min(self.agents[0].max_hp);
                    }
                }
                let tag = if is_hs { " [HS]" } else { "" };
                let color = if shooter_team == Team::Blue {
                    Color::new(0.3, 0.9, 1.0, 1.0)
                } else {
                    Color::new(1.0, 0.35, 0.4, 1.0)
                };
                self.killfeed.push(KillFeedEntry {
                    text: format!("{}  >  {}{}", killer_name, victim_name, tag),
                    color,
                    timer: 5.0,
                });
                if self.killfeed.len() > 5 {
                    self.killfeed.remove(0);
                }
                if victim_is_player {
                    self.set_banner("OPERATIVE DOWN // SPECTATOR MODE [SPACE: 2.5x SPEED]", 4.0);
                    self.ensure_valid_spectator();
                }
            }
        }

        fn spawn_sparks(&mut self, pos: Vec3, color: Color, count: usize) {
            for _ in 0..count {
                self.sparks.push(Spark {
                    pos,
                    vel: vec3(
                        rand::gen_range(-4.5, 4.5),
                        rand::gen_range(1.5, 6.5),
                        rand::gen_range(-4.5, 4.5),
                    ),
                    color,
                    life: rand::gen_range(0.18, 0.42),
                });
            }
        }

        fn check_pickups(&mut self, sfx: &SoundBank) {
            for p in &mut self.arena.pickups {
                if p.cooldown > 0.0 {
                    continue;
                }
                for a in &mut self.agents {
                    if !a.alive {
                        continue;
                    }
                    let d = vec2(a.pos.x - p.pos.x, a.pos.z - p.pos.z).length();
                    if d < 1.5 {
                        match p.kind {
                            PickupKind::Medkit => {
                                if a.hp < a.max_hp {
                                    a.hp = (a.hp + 45.0).min(a.max_hp);
                                    p.cooldown = 14.0;
                                    if a.is_player {
                                        SoundBank::play(&sfx.pickup, 0.45);
                                    }
                                    break;
                                }
                            }
                            PickupKind::AmmoShield => {
                                if a.shield < a.max_shield || a.ammo < a.max_ammo {
                                    a.shield = (a.shield + 35.0).min(a.max_shield);
                                    a.ammo = a.max_ammo;
                                    a.reload_timer = 0.0;
                                    p.cooldown = 12.0;
                                    if a.is_player {
                                        SoundBank::play(&sfx.pickup, 0.45);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        fn ensure_valid_spectator(&mut self) {
            if self.spec_target < self.agents.len()
                && self.agents[self.spec_target].team == Team::Blue
                && self.agents[self.spec_target].alive
            {
                return;
            }
            for i in 1..self.agents.len() {
                if self.agents[i].team == Team::Blue && self.agents[i].alive {
                    self.spec_target = i;
                    return;
                }
            }
        }

        fn cycle_spectator_target(&mut self) {
            for step in 1..self.agents.len() {
                let cand = (self.spec_target + step) % self.agents.len();
                if cand != 0 && self.agents[cand].team == Team::Blue && self.agents[cand].alive {
                    self.spec_target = cand;
                    return;
                }
            }
        }
    }

    fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
        let mut diff = (b - a + std::f32::consts::PI) % std::f32::consts::TAU - std::f32::consts::PI;
        if diff < -std::f32::consts::PI {
            diff += std::f32::consts::TAU;
        }
        a + diff * t
    }
}

// ============================================================================
// МОДУЛЬ 5: 3D-РЕНДЕРЕР, ОРУЖИЕ ОТ 1-ГО ЛИЦА, МИНИКАРТА И ИНТЕРФЕЙС
// ============================================================================
mod render {
    use crate::config::*;
    use crate::game::*;
    use crate::map::*;
    use macroquad::prelude::*;

    fn with_transform(mat: Mat4, f: impl FnOnce()) {
        unsafe {
            let gl = get_internal_gl();
            gl.quad_gl.push_model_matrix(mat);
        }
        f();
        unsafe {
            let gl = get_internal_gl();
            gl.quad_gl.pop_model_matrix();
        }
    }

    pub fn draw_frame(gs: &mut GameState) {
        clear_background(Color::new(0.03, 0.04, 0.08, 1.0));

        match gs.screen {
            ScreenState::Menu => draw_menu(gs),
            ScreenState::Playing => {
                draw_world_3d(gs);
                set_default_camera();
                draw_hud(gs);
            }
            ScreenState::Paused => {
                draw_world_3d(gs);
                set_default_camera();
                draw_hud(gs);
                draw_pause_overlay(gs);
            }
            ScreenState::PerkDraft => {
                draw_world_3d(gs);
                set_default_camera();
                draw_perk_draft(gs);
            }
            ScreenState::SectorDefeat | ScreenState::RunOver | ScreenState::RunVictory => {
                draw_world_3d(gs);
                set_default_camera();
                draw_end_overlay(gs);
            }
        }
    }

    fn draw_world_3d(gs: &GameState) {
        let t = get_time() as f32;
        let player = &gs.agents[0];

        let (cam_pos, cam_target, fov_deg) = if player.alive {
            let eye = player.eye_pos() + vec3(0.0, (gs.walk_bob * 2.0).sin() * 0.035, 0.0);
            let fwd = player.forward();
            let fov = 76.0 - gs.zoom_t * 50.0;
            (eye, eye + fwd, fov)
        } else if gs.spec_target < gs.agents.len() && gs.agents[gs.spec_target].alive {
            let target = &gs.agents[gs.spec_target];
            let fwd = vec3(target.yaw.cos(), 0.0, target.yaw.sin());
            let mut cam = target.eye_pos() - fwd * 4.2 + vec3(0.0, 2.1, 0.0);
            cam.x = cam.x.clamp(-ARENA_HALF + 1.5, ARENA_HALF - 1.5);
            cam.z = cam.z.clamp(-ARENA_HALF + 1.5, ARENA_HALF - 1.5);
            (cam, target.eye_pos() + fwd * 3.0, 74.0)
        } else {
            (vec3(26.0 * (t * 0.25).cos(), 22.0, 26.0 * (t * 0.25).sin()), vec3(0.0, 2.0, 0.0), 65.0)
        };

        set_camera(&Camera3D {
            position: cam_pos,
            target: cam_target,
            up: Vec3::Y,
            fovy: fov_deg.to_radians(),
            ..Default::default()
        });

        // Пол и неоновая сетка
        draw_plane(vec3(0.0, 0.0, 0.0), vec2(ARENA_HALF * 2.0, ARENA_HALF * 2.0), None, Color::new(0.06, 0.08, 0.13, 1.0));
        draw_grid(38, 2.0, Color::new(0.12, 0.45, 0.65, 0.5), Color::new(0.09, 0.14, 0.24, 0.55));

        // Стены и укрытия
        for w in &gs.arena.walls {
            draw_cube(w.center(), w.size(), None, w.color);
            draw_cube_wires(w.center(), w.size() + Vec3::splat(0.02), w.trim);
        }

        // Анимированное Энергоядро в центре карты
        let core_y = 4.4 + (t * 2.5).sin() * 0.35;
        let core_mat = Mat4::from_translation(vec3(0.0, core_y, 0.0))
            * Mat4::from_rotation_y(t * 1.4)
            * Mat4::from_rotation_x(t * 0.8);
        with_transform(core_mat, || {
            draw_cube(Vec3::ZERO, vec3(1.5, 1.5, 1.5), None, Color::new(0.1, 0.9, 1.0, 0.85));
            draw_cube_wires(Vec3::ZERO, vec3(1.85, 1.85, 1.85), Color::new(1.0, 0.8, 0.2, 1.0));
        });
        draw_cylinder(vec3(0.0, 0.0, 0.0), 0.35, 0.35, 14.0, None, Color::new(0.1, 0.85, 1.0, 0.18));

        // Пикапы (аптечки и боезапас)
        for p in &gs.arena.pickups {
            if p.cooldown > 0.0 {
                continue;
            }
            let bob = (t * 3.0 + p.pos.x).sin() * 0.15;
            let mat = Mat4::from_translation(p.pos + vec3(0.0, bob, 0.0)) * Mat4::from_rotation_y(t * 2.2);
            let col = match p.kind {
                PickupKind::Medkit => Color::new(0.2, 1.0, 0.45, 1.0),
                PickupKind::AmmoShield => Color::new(0.15, 0.85, 1.0, 1.0),
            };
            with_transform(mat, || {
                draw_cube(Vec3::ZERO, vec3(0.7, 0.7, 0.7), None, col);
                draw_cube_wires(Vec3::ZERO, vec3(0.85, 0.85, 0.85), WHITE);
            });
        }

        // Боты (и модель игрока в режиме наблюдателя)
        for a in &gs.agents {
            if !a.alive || (a.is_player && player.alive) {
                continue;
            }
            let body_col = if a.team == Team::Blue {
                Color::new(0.14, 0.58, 1.0, 1.0)
            } else {
                Color::new(0.95, 0.18, 0.32, 1.0)
            };
            let trim_col = if a.team == Team::Blue {
                Color::new(0.45, 0.95, 1.0, 1.0)
            } else {
                Color::new(1.0, 0.65, 0.2, 1.0)
            };

            let bot_mat = Mat4::from_translation(a.pos) * Mat4::from_rotation_y(-a.yaw + std::f32::consts::FRAC_PI_2);
            with_transform(bot_mat, || {
                // Ноги
                draw_cube(vec3(-0.16, 0.35, 0.0), vec3(0.20, 0.70, 0.24), None, Color::new(0.12, 0.15, 0.22, 1.0));
                draw_cube(vec3( 0.16, 0.35, 0.0), vec3(0.20, 0.70, 0.24), None, Color::new(0.12, 0.15, 0.22, 1.0));
                // Торс
                draw_cube(vec3(0.0, 1.02, 0.0), vec3(0.62, 0.68, 0.36), None, body_col);
                draw_cube_wires(vec3(0.0, 1.02, 0.0), vec3(0.64, 0.70, 0.38), trim_col);
                // Голова (отдельный визуальный хитбокс) + неоновый визор
                draw_cube(vec3(0.0, 1.62, 0.0), vec3(0.40, 0.40, 0.40), None, Color::new(0.18, 0.22, 0.30, 1.0));
                draw_cube(vec3(0.0, 1.65, 0.20), vec3(0.32, 0.12, 0.06), None, trim_col);
                // Оружие в руках бота
                draw_cube(vec3(0.36, 1.05, 0.32), vec3(0.12, 0.14, 0.68), None, Color::new(0.08, 0.1, 0.14, 1.0));
            });

            // Индикатор HP над головой бота
            let hp_ratio = (a.hp / a.max_hp).clamp(0.0, 1.0);
            draw_cube(a.pos + vec3(0.0, 2.15, 0.0), vec3(0.8 * hp_ratio, 0.08, 0.08), None, if a.team == Team::Blue { GREEN } else { RED });
        }

        // Лазерные трассеры и искры
        for tr in &gs.tracers {
            let alpha = (tr.life / tr.max_life).clamp(0.0, 1.0);
            let mut c = tr.color;
            c.a = alpha;
            draw_line_3d(tr.start, tr.end, c);
        }
        for sp in &gs.sparks {
            draw_cube(sp.pos, vec3(0.09, 0.09, 0.09), None, sp.color);
        }

        // 3D-модель оружия от 1-го лица (находится внутри радиуса коллизии 0.65 -> не проходит сквозь стены)
        if player.alive && gs.zoom_t < 0.65 {
            draw_viewmodel(gs, cam_pos);
        }
    }

    fn draw_viewmodel(gs: &GameState, cam_pos: Vec3) {
        let p = &gs.agents[0];
        let wpn = WEAPONS[gs.selected_wpn];
        let fwd = p.forward();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd).normalize();

        // Правосторонняя матрица базиса камеры (det = +1, -Z направлен вперёд)
        let cam_basis = Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-fwd).extend(0.0),
            cam_pos.extend(1.0),
        );

        let bob_x = gs.walk_bob.cos() * 0.012;
        let bob_y = (gs.walk_bob * 2.0).sin().abs() * 0.012;
        let reload_drop = if p.reload_timer > 0.0 {
            (p.reload_timer * 4.0).sin().abs() * 0.14 + 0.08
        } else {
            0.0
        };
        let kick_z = gs.recoil_kick * 0.065;
        let kick_pitch = gs.recoil_kick * 0.22;

        let local = Mat4::from_translation(vec3(0.20 + bob_x, -0.19 - bob_y - reload_drop, -0.34 + kick_z))
            * Mat4::from_rotation_x(kick_pitch - reload_drop * 1.4);

        let body_dark = Color::new(0.11, 0.13, 0.18, 1.0);
        let gun_metal = Color::new(0.22, 0.26, 0.33, 1.0);

        with_transform(cam_basis * local, || {
            match wpn.id {
                WeaponId::Impulse => {
                    draw_cube(vec3(0.0, 0.0, 0.0), vec3(0.065, 0.075, 0.28), None, body_dark);
                    draw_cube(vec3(0.0, 0.015, -0.18), vec3(0.025, 0.025, 0.18), None, gun_metal);
                    draw_cube(vec3(0.0, -0.06, -0.02), vec3(0.032, 0.08, 0.05), None, gun_metal);
                    draw_cube(vec3(0.0, 0.042, -0.03), vec3(0.03, 0.012, 0.22), None, wpn.accent);
                }
                WeaponId::Kraken => {
                    draw_cube(vec3(0.0, 0.0, 0.02), vec3(0.085, 0.085, 0.26), None, body_dark);
                    draw_cube(vec3(-0.018, 0.02, -0.16), vec3(0.024, 0.024, 0.18), None, gun_metal);
                    draw_cube(vec3( 0.018, 0.02, -0.16), vec3(0.024, 0.024, 0.18), None, gun_metal);
                    draw_cube(vec3(0.0, -0.02, -0.12), vec3(0.07, 0.035, 0.12), None, wpn.accent);
                }
                WeaponId::Spectrum => {
                    draw_cube(vec3(0.0, 0.0, 0.04), vec3(0.055, 0.07, 0.30), None, body_dark);
                    draw_cube(vec3(0.0, 0.01, -0.22), vec3(0.02, 0.022, 0.26), None, gun_metal);
                    draw_cube(vec3(0.0, 0.06, 0.0), vec3(0.032, 0.032, 0.14), None, gun_metal);
                    draw_cube(vec3(0.0, 0.01, -0.18), vec3(0.036, 0.008, 0.20), None, wpn.accent);
                }
                WeaponId::Viper => {
                    draw_cube(vec3(0.0, 0.0, 0.04), vec3(0.06, 0.07, 0.19), None, body_dark);
                    draw_cube(vec3(0.0, 0.01, -0.10), vec3(0.024, 0.024, 0.10), None, gun_metal);
                    draw_cube(vec3(0.0, -0.07, 0.02), vec3(0.028, 0.10, 0.035), None, gun_metal);
                    draw_cube(vec3(0.0, 0.04, 0.02), vec3(0.04, 0.012, 0.14), None, wpn.accent);
                }
            }
            if gs.recoil_kick > 0.55 {
                draw_sphere(vec3(0.0, 0.015, -0.32), 0.045, None, wpn.accent);
            }
        });
    }

    fn draw_hud(gs: &GameState) {
        let sw = screen_width();
        let sh = screen_height();
        let p = &gs.agents[0];
        let op = OPERATIVES[gs.selected_op];
        let wpn = WEAPONS[gs.selected_wpn];

        // Виньетка урона и эффект щита/стелса
        if gs.damage_flash > 0.01 {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.9, 0.05, 0.1, gs.damage_flash * 0.35));
        }
        if p.stealth_timer > 0.0 {
            draw_rectangle_lines(4.0, 4.0, sw - 8.0, sh - 8.0, 6.0, Color::new(0.15, 0.95, 1.0, 0.55));
        }
        if p.aegis_timer > 0.0 {
            draw_rectangle_lines(4.0, 4.0, sw - 8.0, sh - 8.0, 6.0, Color::new(1.0, 0.75, 0.15, 0.65));
        }

        // Оптический прицел снайперки при зуме
        if p.alive && gs.zoom_t > 0.65 {
            let cx = sw * 0.5;
            let cy = sh * 0.5;
            let r = sh * 0.36;
            draw_circle_lines(cx, cy, r, 3.0, wpn.accent);
            draw_line(cx - r, cy, cx + r, cy, 1.5, Color::new(0.85, 0.3, 1.0, 0.7));
            draw_line(cx, cy - r, cx, cy + r, 1.5, Color::new(0.85, 0.3, 1.0, 0.7));
            draw_circle(cx, cy, 3.0, RED);
        } else if p.alive {
            // Тактический прицел
            let cx = sw * 0.5;
            let cy = sh * 0.5;
            let gap = 5.0 + gs.recoil_kick * 14.0;
            let len = 8.0;
            let col = if gs.hitmarker_timer > 0.0 {
                if gs.hitmarker_hs { GOLD } else { RED }
            } else {
                Color::new(0.2, 0.95, 1.0, 0.9)
            };
            draw_line(cx - gap - len, cy, cx - gap, cy, 2.0, col);
            draw_line(cx + gap, cy, cx + gap + len, cy, 2.0, col);
            draw_line(cx, cy - gap - len, cx, cy - gap, 2.0, col);
            draw_line(cx, cy + gap, cx, cy + gap + len, 2.0, col);

            if gs.hitmarker_timer > 0.0 {
                let hm = 10.0;
                draw_line(cx - hm, cy - hm, cx - 4.0, cy - 4.0, 2.2, col);
                draw_line(cx + hm, cy - hm, cx + 4.0, cy - 4.0, 2.2, col);
                draw_line(cx - hm, cy + hm, cx - 4.0, cy + 4.0, 2.2, col);
                draw_line(cx + hm, cy + hm, cx + 4.0, cy + 4.0, 2.2, col);
            }
        }

        // Верхняя панель счёта 5vs5 и сектора
        let blue_alive = gs.agents.iter().filter(|a| a.team == Team::Blue && a.alive).count();
        let red_alive = gs.agents.iter().filter(|a| a.team == Team::Red && a.alive).count();
        let top_w = 340.0;
        let top_x = (sw - top_w) * 0.5;
        draw_rectangle(top_x, 12.0, top_w, 56.0, Color::new(0.05, 0.07, 0.12, 0.82));
        draw_rectangle_lines(top_x, 12.0, top_w, 56.0, 1.5, Color::new(0.2, 0.8, 1.0, 0.5));
        draw_text(&format!("BLUE {}", blue_alive), top_x + 18.0, 48.0, 28.0, Color::new(0.25, 0.85, 1.0, 1.0));
        draw_text(&format!("RED {}", red_alive), top_x + top_w - 88.0, 48.0, 28.0, Color::new(1.0, 0.3, 0.35, 1.0));
        draw_text(&format!("SEC {}/{}", gs.sector, MAX_SECTORS), top_x + 128.0, 34.0, 20.0, WHITE);
        draw_text(&format!("CORES: {}", gs.cores), top_x + 126.0, 56.0, 18.0, GOLD);

        // Миникарта (левый верхний угол)
        draw_minimap(gs, 16.0, 16.0, 164.0);

        // Киллфид (правый верхний угол)
        for (i, kf) in gs.killfeed.iter().enumerate() {
            let y = 28.0 + i as f32 * 24.0;
            let tw = measure_text(&kf.text, None, 18, 1.0).width;
            draw_rectangle(sw - tw - 30.0, y - 16.0, tw + 16.0, 22.0, Color::new(0.04, 0.06, 0.1, 0.72));
            draw_text(&kf.text, sw - tw - 22.0, y, 18.0, kf.color);
        }

        // Статусный баннер
        if gs.banner_timer > 0.0 {
            let bw = measure_text(&gs.status_banner, None, 24, 1.0).width + 36.0;
            draw_rectangle((sw - bw) * 0.5, 84.0, bw, 38.0, Color::new(0.05, 0.09, 0.16, 0.88));
            draw_rectangle_lines((sw - bw) * 0.5, 84.0, bw, 38.0, 1.5, op.accent);
            draw_text(&gs.status_banner, (sw - bw) * 0.5 + 18.0, 110.0, 24.0, WHITE);
        }

        // Нижняя панель игрока (HP, Щит, Навык [Q], Патроны)
        if p.alive {
            // Левый низ: Здоровье и щит
            let bx = 20.0;
            let by = sh - 108.0;
            draw_rectangle(bx, by, 270.0, 88.0, Color::new(0.05, 0.07, 0.12, 0.82));
            draw_rectangle_lines(bx, by, 270.0, 88.0, 1.5, op.accent);
            draw_text(&format!("{} // KILLS: {}", op.name, gs.total_kills), bx + 12.0, by + 22.0, 18.0, op.accent);

            let sh_w = 246.0 * (p.shield / p.max_shield).clamp(0.0, 1.0);
            draw_rectangle(bx + 12.0, by + 32.0, 246.0, 14.0, Color::new(0.1, 0.15, 0.25, 1.0));
            draw_rectangle(bx + 12.0, by + 32.0, sh_w, 14.0, Color::new(0.2, 0.85, 1.0, 1.0));
            draw_text(&format!("SHD {:.0}/{:.0}", p.shield, p.max_shield), bx + 16.0, by + 44.0, 14.0, WHITE);

            let hp_w = 246.0 * (p.hp / p.max_hp).clamp(0.0, 1.0);
            draw_rectangle(bx + 12.0, by + 54.0, 246.0, 20.0, Color::new(0.2, 0.08, 0.1, 1.0));
            draw_rectangle(bx + 12.0, by + 54.0, hp_w, 20.0, Color::new(0.2, 0.95, 0.45, 1.0));
            draw_text(&format!("HP  {:.0}/{:.0}", p.hp, p.max_hp), bx + 16.0, by + 70.0, 16.0, BLACK);

            // Центр низ: Навык [Q]
            let sx = (sw - 220.0) * 0.5;
            let sy = sh - 72.0;
            let ready = p.skill_cd <= 0.0;
            draw_rectangle(sx, sy, 220.0, 52.0, Color::new(0.05, 0.07, 0.12, 0.85));
            draw_rectangle_lines(sx, sy, 220.0, 52.0, 2.0, if ready { op.accent } else { GRAY });
            draw_text(op.skill_name, sx + 14.0, sy + 22.0, 18.0, if ready { WHITE } else { GRAY });
            let cd_txt = if p.skill_active > 0.0 {
                format!("ACTIVE {:.1}s", p.skill_active)
            } else if ready {
                "READY".to_string()
            } else {
                format!("COOLDOWN {:.1}s", p.skill_cd)
            };
            draw_text(&cd_txt, sx + 14.0, sy + 43.0, 16.0, if ready { GREEN } else { GOLD });

            // Правый низ: Оружие и боезапас
            let wx = sw - 260.0;
            let wy = sh - 108.0;
            draw_rectangle(wx, wy, 240.0, 88.0, Color::new(0.05, 0.07, 0.12, 0.82));
            draw_rectangle_lines(wx, wy, 240.0, 88.0, 1.5, wpn.accent);
            draw_text(wpn.name, wx + 14.0, wy + 24.0, 20.0, wpn.accent);
            if p.reload_timer > 0.0 {
                draw_text(&format!("RELOADING {:.1}s", p.reload_timer), wx + 14.0, wy + 66.0, 26.0, GOLD);
            } else {
                draw_text(&format!("{} / {}", p.ammo, p.max_ammo), wx + 14.0, wy + 70.0, 38.0, WHITE);
            }
        } else {
            // Панель режима наблюдателя
            let msg = if gs.spec_target < gs.agents.len() && gs.agents[gs.spec_target].alive {
                format!(
                    "SPECTATING: {}  |  [LMB] SWITCH  |  [SPACE] SPEED: {}",
                    gs.agents[gs.spec_target].name,
                    if gs.spec_fast_forward { "2.5X" } else { "1.0X" }
                )
            } else {
                "SQUAD ELIMINATED...".to_string()
            };
            let mw = measure_text(&msg, None, 22, 1.0).width + 32.0;
            draw_rectangle((sw - mw) * 0.5, sh - 66.0, mw, 44.0, Color::new(0.05, 0.07, 0.12, 0.9));
            draw_rectangle_lines((sw - mw) * 0.5, sh - 66.0, mw, 44.0, 1.5, GOLD);
            draw_text(&msg, (sw - mw) * 0.5 + 16.0, sh - 38.0, 22.0, WHITE);
        }
    }

    fn draw_minimap(gs: &GameState, x: f32, y: f32, size: f32) {
        draw_rectangle(x, y, size, size, Color::new(0.04, 0.06, 0.11, 0.84));
        draw_rectangle_lines(x, y, size, size, 1.5, Color::new(0.2, 0.85, 1.0, 0.65));

        let to_map = |wx: f32, wz: f32| -> (f32, f32) {
            let nx = (wx + ARENA_HALF) / (ARENA_HALF * 2.0);
            let nz = (wz + ARENA_HALF) / (ARENA_HALF * 2.0);
            (x + nx * size, y + nz * size)
        };

        // Стены на миникарте
        let scale = size / (ARENA_HALF * 2.0);
        for w in &gs.arena.walls {
            let (mx, mz) = to_map(w.min.x, w.min.z);
            let mw = (w.max.x - w.min.x) * scale;
            let mh = (w.max.z - w.min.z) * scale;
            draw_rectangle(mx, mz, mw.max(2.0), mh.max(2.0), Color::new(0.22, 0.3, 0.45, 0.9));
        }

        // Пикапы
        for p in &gs.arena.pickups {
            if p.cooldown <= 0.0 {
                let (px, pz) = to_map(p.pos.x, p.pos.z);
                let col = if p.kind == PickupKind::Medkit { GREEN } else { SKYBLUE };
                draw_circle(px, pz, 2.5, col);
            }
        }

        // Агенты (враги видны при прямой видимости или после выстрела)
        let p_eye = gs.agents[0].eye_pos();
        for a in &gs.agents {
            if !a.alive {
                continue;
            }
            if a.team == Team::Red && a.revealed_timer <= 0.0 && !gs.arena.has_line_of_sight(p_eye, a.eye_pos()) {
                continue;
            }
            let (ax, az) = to_map(a.pos.x, a.pos.z);
            let col = if a.is_player {
                GOLD
            } else if a.team == Team::Blue {
                Color::new(0.2, 0.8, 1.0, 1.0)
            } else {
                RED
            };
            draw_circle(ax, az, if a.is_player { 4.2 } else { 3.2 }, col);
            if a.is_player {
                let lx = ax + a.yaw.cos() * 11.0;
                let lz = az + a.yaw.sin() * 11.0;
                draw_line(ax, az, lx, lz, 1.8, GOLD);
            }
        }
    }

    fn draw_menu(gs: &mut GameState) {
        let sw = screen_width();
        let sh = screen_height();
        let (mx, my) = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);

        // Фоновая кибер-сетка
        for i in 0..24 {
            let x = i as f32 * (sw / 24.0);
            draw_line(x, 0.0, x, sh, 1.0, Color::new(0.08, 0.18, 0.28, 0.25));
        }

        draw_text("NEON VANGUARD // SECTOR 09", 48.0, 62.0, 44.0, Color::new(0.15, 0.95, 1.0, 1.0));
        draw_text("5VS5 TACTICAL FPS ROGUELIKE  |  RUST + MACROQUAD", 50.0, 90.0, 19.0, Color::new(0.65, 0.78, 0.9, 1.0));

        // Выбор оперативника
        draw_text("1. SELECT OPERATIVE", 48.0, 142.0, 22.0, WHITE);
        let card_w = ((sw - 136.0) / 3.0).min(360.0);
        for (i, op) in OPERATIVES.iter().enumerate() {
            let x = 48.0 + i as f32 * (card_w + 20.0);
            let y = 156.0;
            let h = 175.0;
            let hover = mx >= x && mx <= x + card_w && my >= y && my <= y + h;
            if hover && clicked {
                gs.selected_op = i;
            }
            let sel = gs.selected_op == i;
            draw_rectangle(x, y, card_w, h, if sel { Color::new(0.1, 0.16, 0.26, 0.95) } else { Color::new(0.06, 0.08, 0.14, 0.9) });
            draw_rectangle_lines(x, y, card_w, h, if sel { 3.0 } else { 1.2 }, if sel { op.accent } else { DARKGRAY });

            draw_text(op.name, x + 16.0, y + 32.0, 26.0, op.accent);
            draw_text(op.role, x + 16.0, y + 54.0, 15.0, LIGHTGRAY);
            draw_text(&format!("HP: {:.0}  |  SHIELD: {:.0}  |  SPD: {:.1}", op.max_hp, op.max_shield, op.speed), x + 16.0, y + 82.0, 16.0, WHITE);
            draw_text(op.skill_name, x + 16.0, y + 112.0, 16.0, GOLD);
            draw_text(op.skill_desc, x + 16.0, y + 132.0, 14.0, Color::new(0.8, 0.88, 0.95, 1.0));
            draw_text(op.passive_desc, x + 16.0, y + 156.0, 14.0, Color::new(0.45, 0.95, 0.7, 1.0));
        }

        // Выбор оружия
        draw_text("2. SELECT PRIMARY WEAPON", 48.0, 368.0, 22.0, WHITE);
        let wcard_w = ((sw - 156.0) / 4.0).min(270.0);
        for (i, wpn) in WEAPONS.iter().enumerate() {
            let x = 48.0 + i as f32 * (wcard_w + 20.0);
            let y = 382.0;
            let h = 136.0;
            let hover = mx >= x && mx <= x + wcard_w && my >= y && my <= y + h;
            if hover && clicked {
                gs.selected_wpn = i;
            }
            let sel = gs.selected_wpn == i;
            draw_rectangle(x, y, wcard_w, h, if sel { Color::new(0.1, 0.16, 0.26, 0.95) } else { Color::new(0.06, 0.08, 0.14, 0.9) });
            draw_rectangle_lines(x, y, wcard_w, h, if sel { 3.0 } else { 1.2 }, if sel { wpn.accent } else { DARKGRAY });

            draw_text(wpn.name, x + 14.0, y + 28.0, 21.0, wpn.accent);
            draw_text(wpn.kind, x + 14.0, y + 48.0, 14.0, LIGHTGRAY);
            let dmg_str = if wpn.pellets > 1 {
                format!("DMG: {:.0}x{}", wpn.damage, wpn.pellets)
            } else {
                format!("DMG: {:.0} (HS x{:.1})", wpn.damage, wpn.hs_mult)
            };
            draw_text(&dmg_str, x + 14.0, y + 78.0, 16.0, WHITE);
            draw_text(&format!("RPM: {:.0}  |  MAG: {}", wpn.rpm, wpn.mag_size), x + 14.0, y + 104.0, 16.0, WHITE);
        }

        // Кнопка запуска
        let bx = 48.0;
        let by = sh - 108.0;
        let bw = 320.0;
        let bh = 62.0;
        let hover_btn = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
        draw_rectangle(bx, by, bw, bh, if hover_btn { Color::new(0.15, 0.95, 1.0, 1.0) } else { Color::new(0.08, 0.65, 0.85, 1.0) });
        draw_text("DEPLOY TO SECTOR 01 [ENTER]", bx + 20.0, by + 39.0, 21.0, BLACK);

        draw_text("CONTROLS: WASD Move | Mouse Aim | LMB Fire | RMB Zoom | R Reload | Q Skill | Space Jump | ESC Pause", 390.0, by + 38.0, 16.0, LIGHTGRAY);

        if (hover_btn && clicked) || is_key_pressed(KeyCode::Enter) {
            gs.start_new_run();
        }
    }

    fn draw_pause_overlay(gs: &mut GameState) {
        let sw = screen_width();
        let sh = screen_height();
        let (mx, my) = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);

        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, 0.72));
        let px = sw * 0.5 - 190.0;
        let py = sh * 0.5 - 120.0;
        draw_rectangle(px, py, 380.0, 240.0, Color::new(0.06, 0.09, 0.15, 0.95));
        draw_rectangle_lines(px, py, 380.0, 240.0, 2.0, Color::new(0.2, 0.9, 1.0, 1.0));
        draw_text("MISSION PAUSED", px + 88.0, py + 48.0, 30.0, WHITE);

        let r_hover = mx >= px + 50.0 && mx <= px + 330.0 && my >= py + 84.0 && my <= py + 134.0;
        draw_rectangle(px + 50.0, py + 84.0, 280.0, 50.0, if r_hover { SKYBLUE } else { Color::new(0.12, 0.45, 0.65, 1.0) });
        draw_text("RESUME [ESC]", px + 115.0, py + 116.0, 22.0, WHITE);

        let m_hover = mx >= px + 50.0 && mx <= px + 330.0 && my >= py + 154.0 && my <= py + 204.0;
        draw_rectangle(px + 50.0, py + 154.0, 280.0, 50.0, if m_hover { RED } else { Color::new(0.5, 0.14, 0.18, 1.0) });
        draw_text("ABORT TO MENU", px + 106.0, py + 186.0, 22.0, WHITE);

        if (r_hover && clicked) || is_key_pressed(KeyCode::Escape) {
            gs.screen = ScreenState::Playing;
            gs.lock_cursor(true);
        } else if m_hover && clicked {
            gs.screen = ScreenState::Menu;
        }
    }

    fn draw_perk_draft(gs: &mut GameState) {
        let sw = screen_width();
        let sh = screen_height();
        let (mx, my) = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);

        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.04, 0.08, 0.85));
        draw_text(&format!("SECTOR 0{} CLEARED!", gs.sector), 60.0, 86.0, 42.0, Color::new(0.25, 1.0, 0.55, 1.0));
        draw_text("CHOOSE 1 CYBER-MODIFICATION FOR NEXT SECTOR (CLICK OR PRESS 1 / 2 / 3)", 60.0, 122.0, 20.0, LIGHTGRAY);

        let cw = ((sw - 160.0) / 3.0).min(340.0);
        let ch = 220.0;
        let y = sh * 0.5 - ch * 0.5;

        let mut picked: Option<usize> = None;
        if is_key_pressed(KeyCode::Key1) { picked = Some(gs.perk_choices[0]); }
        if is_key_pressed(KeyCode::Key2) { picked = Some(gs.perk_choices[1]); }
        if is_key_pressed(KeyCode::Key3) { picked = Some(gs.perk_choices[2]); }

        for (slot, &perk_id) in gs.perk_choices.iter().enumerate() {
            let perk = PERKS[perk_id];
            let x = 60.0 + slot as f32 * (cw + 20.0);
            let hover = mx >= x && mx <= x + cw && my >= y && my <= y + ch;
            if hover && clicked {
                picked = Some(perk_id);
            }
            draw_rectangle(x, y, cw, ch, if hover { Color::new(0.11, 0.18, 0.28, 0.96) } else { Color::new(0.06, 0.09, 0.15, 0.94) });
            draw_rectangle_lines(x, y, cw, ch, if hover { 3.0 } else { 1.8 }, perk.rarity_color);
            draw_text(&format!("[{}]", slot + 1), x + 18.0, y + 34.0, 24.0, perk.rarity_color);
            draw_text(perk.name, x + 18.0, y + 84.0, 22.0, WHITE);
            draw_text(perk.desc, x + 18.0, y + 124.0, 18.0, Color::new(0.8, 0.92, 1.0, 1.0));
            draw_text("INSTALL MOD >>", x + 18.0, y + ch - 24.0, 17.0, perk.rarity_color);
        }

        if let Some(pid) = picked {
            gs.mods.apply(pid, &mut gs.cores);
            gs.sector += 1;
            gs.start_sector();
        }
    }

    fn draw_end_overlay(gs: &mut GameState) {
        let sw = screen_width();
        let sh = screen_height();
        let (mx, my) = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);

        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.07, 0.85));
        let (title, col, btn_txt) = match gs.screen {
            ScreenState::SectorDefeat => (
                format!("SQUAD LOST // CORES REMAINING: {}", gs.cores),
                GOLD,
                "RETRY SECTOR [ENTER]",
            ),
            ScreenState::RunOver => (
                "INTEGRITY DEPLETED // RUN TERMINATED".to_string(),
                RED,
                "RETURN TO MENU [ENTER]",
            ),
            ScreenState::RunVictory => (
                "SECTOR 09 SECURED // VICTORY!".to_string(),
                Color::new(0.2, 1.0, 0.55, 1.0),
                "NEW RUN [ENTER]",
            ),
            _ => (String::new(), WHITE, ""),
        };

        draw_text(&title, 80.0, sh * 0.35, 38.0, col);
        draw_text(
            &format!("SECTOR REACHED: {}/{}  |  KILLS: {}  |  HEADSHOTS: {}  |  MODS: {}",
                gs.sector, MAX_SECTORS, gs.total_kills, gs.total_headshots, gs.mods.acquired_names.len()),
            80.0,
            sh * 0.35 + 48.0,
            22.0,
            WHITE,
        );

        let bx = 80.0;
        let by = sh * 0.35 + 96.0;
        let bw = 320.0;
        let bh = 58.0;
        let hover = mx >= bx && mx <= bx + bw && my >= by && my <= by + bh;
        draw_rectangle(bx, by, bw, bh, if hover { col } else { Color::new(0.14, 0.2, 0.3, 1.0) });
        draw_rectangle_lines(bx, by, bw, bh, 2.0, col);
        draw_text(btn_txt, bx + 28.0, by + 37.0, 22.0, if hover { BLACK } else { WHITE });

        if (hover && clicked) || is_key_pressed(KeyCode::Enter) {
            match gs.screen {
                ScreenState::SectorDefeat => gs.start_sector(),
                _ => gs.screen = ScreenState::Menu,
            }
        }
    }
}

// ============================================================================
// ТОЧКА ВХОДА
// ============================================================================
fn window_conf() -> Conf {
    Conf {
        window_title: "NEON VANGUARD: SECTOR 09 (Rust)".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
    let sfx = audio::SoundBank::generate().await;
    let mut game = game::GameState::new();

    loop {
        let dt = get_frame_time();
        game.update(dt, &sfx);
        render::draw_frame(&mut game);
        next_frame().await;
    }
}