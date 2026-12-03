//! Write *many* mappings into one custom layer at once.
//!
//! `fn_layer_on_key` binds a trigger and writes a single probe record to prove
//! the layer is independent. A layer is a full 128-record keymap though, so one
//! held trigger serves as many chords as you want to define:
//!
//!     hold RAlt, press 1 -> Numpad 7
//!     hold RAlt, press 2 -> Numpad 8
//!     ... all independently, all onboard, no software.
//!
//! This tool takes a list of `key-usage:output-usage` pairs and writes them all
//! into the chosen free layer (12..=15), binding the trigger as MT if it is not
//! already, and seeding the layer from the base layer the first time so unset
//! keys keep their normal output.
//!
//! Usage:
//!   layer_map write  <trigger-usage> <layer> <key:out> [<key:out> ...]
//!   layer_map show   <trigger-usage> <layer>
//!   layer_map unbind <trigger-usage>
//!
//! Example — RAlt becomes a second Fn where 1/2/3 emit Numpad 7/8/9:
//!   layer_map write e6 14 1e:5f 1f:60 20:61
//!
//! Usage codes are HID usages: 1e = '1', 1f = '2', 20 = '3';
//! 5f/60/61 = Numpad 7/8/9.

use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::advanced::{MtSlot, MT_SLOT_SIZE};
use mchose::models::ace68_v2;

const MT_SLOT_COUNT: usize = 42;
const FN_KEY_INDEX: usize = 14;
const FN_KEY_LAYER: u8 = 5;

fn usage_from_arg(text: &str) -> u8 {
    u8::from_str_radix(text.trim_start_matches("0x"), 16).expect("hex usage")
}

fn index_of(usage: u8) -> usize {
    ace68_v2::by_hid_usage(usage as u16)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap_or_else(|| panic!("no key with HID usage {usage:#04x} on this model"))
}

fn name_of(usage: u8) -> &'static str {
    ace68_v2::by_hid_usage(usage as u16).map_or("?", |k| k.name)
}

/// Resolve MT chains to the key's real output so a re-run never nests them.
fn resolve_tap(mt: &[u8], record: [u8; 3]) -> [u8; 3] {
    let mut current = record;
    for _ in 0..8 {
        if current[0] != 0x92 {
            return current;
        }
        let at = current[1] as usize * MT_SLOT_SIZE;
        match mt.get(at..at + MT_SLOT_SIZE) {
            Some(slot) => current = [slot[0], slot[1], slot[2]],
            None => return current,
        }
    }
    current
}

/// MT slots whose hold points at one of the free layers — ours alone.
fn fn_layer_slots(mt: &[u8]) -> Vec<usize> {
    (1..MT_SLOT_COUNT)
        .filter(|slot| {
            let at = slot * MT_SLOT_SIZE;
            mt.get(at + 3..at + 6).is_some_and(|hold| {
                hold[0] == 0xf0 && hold[1] == 0xff && (12..=15).contains(&hold[2])
            })
        })
        .collect()
}

fn free_mt_slot(mt: &[u8]) -> usize {
    (1..MT_SLOT_COUNT)
        .find(|slot| {
            let at = slot * MT_SLOT_SIZE;
            mt.get(at..at + MT_SLOT_SIZE)
                .is_some_and(|s| s.iter().all(|b| *b == 0))
        })
        .expect("no free MT slot")
}

/// Seed the layer from the base layer only if it does not already look like a
/// seeded copy. Re-seeding every run would wipe mappings added earlier.
fn seed_if_needed(hid: &Ace68Hid, layer: u8, base: &[u8]) {
    let current = hid.read_layer(layer).expect("read layer");
    let non_empty = (0..128)
        .filter(|i| current[i * 3..i * 3 + 3] != [0, 0, 0])
        .count();
    if non_empty > 8 {
        println!("  layer {layer} already populated ({non_empty} records); not reseeding");
        return;
    }
    let mut new_layer = base.to_vec();
    // Point the physical Fn key at the stock Fn layer so Fn+key still works
    // while this layer is held, and so the layer never self-references.
    new_layer[FN_KEY_INDEX * 3..FN_KEY_INDEX * 3 + 3]
        .copy_from_slice(&[0xf0, 0xff, FN_KEY_LAYER]);
    hid.write_layer(layer, &new_layer).expect("seed layer");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let seeded = hid.read_layer(layer).expect("verify seeded layer");
    let bad = (0..128)
        .filter(|i| seeded[i * 3..i * 3 + 3] != new_layer[i * 3..i * 3 + 3])
        .count();
    println!("  layer {layer} seeded from base; {bad} records differ after read-back");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("write");

    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    let base_idx = profile * 4;
    let mut mt = hid.read_mt(profile).expect("read MT area");
    let base = hid.read_layer(base_idx).expect("read base layer");

    if mode == "unbind" {
        let trigger = usage_from_arg(&args[1]);
        let ti = index_of(trigger);
        let raw = [base[ti * 3], base[ti * 3 + 1], base[ti * 3 + 2]];
        let real = resolve_tap(&mt, raw);
        let cleared = fn_layer_slots(&mt);
        for slot in &cleared {
            let at = slot * MT_SLOT_SIZE;
            mt[at..at + MT_SLOT_SIZE].fill(0);
        }
        if !cleared.is_empty() {
            hid.write_mt(profile, &mt).expect("clear MT slots");
        }
        hid.remap_key(
            base_idx,
            ti,
            KeyRecord {
                key_type: real[0],
                code1: real[1],
                code2: real[2],
            },
        )
        .expect("restore trigger");
        println!(
            "  {} restored to {:02x?}; cleared MT slots {cleared:?}",
            name_of(trigger),
            real
        );
        return;
    }

    let trigger = usage_from_arg(&args[1]);
    let layer: u8 = args[2].parse().expect("layer index");
    assert!((12..=15).contains(&layer), "use one of the free layers 12..=15");
    let ti = index_of(trigger);

    if mode == "show" {
        let l = hid.read_layer(layer).expect("read layer");
        let raw = [base[ti * 3], base[ti * 3 + 1], base[ti * 3 + 2]];
        println!(
            "profile {profile}; {} idx {ti} base record {:02x?}",
            name_of(trigger),
            raw
        );
        let changed = (0..128)
            .filter(|i| l[i * 3..i * 3 + 3] != base[i * 3..i * 3 + 3] && i != &FN_KEY_INDEX)
            .count();
        println!("  layer {layer}: {changed} records differ from base");
        for i in 0..128 {
            let rec = &l[i * 3..i * 3 + 3];
            if rec == &base[i * 3..i * 3 + 3] || i == FN_KEY_INDEX {
                continue;
            }
            println!(
                "    idx {i:>3}  {:02x?} -> {:02x?}{}",
                &base[i * 3..i * 3 + 3],
                rec,
                if rec[0] == 0x10 {
                    format!("  ({})", name_of(rec[2]))
                } else {
                    String::new()
                }
            );
        }
        return;
    }

    // ---- bind the trigger as MT(tap = itself, hold = this layer) -----------
    let raw = [base[ti * 3], base[ti * 3 + 1], base[ti * 3 + 2]];
    let real = resolve_tap(&mt, raw);
    let already = raw[0] == 0x92
        && mt
            .get(raw[1] as usize * MT_SLOT_SIZE + 3..raw[1] as usize * MT_SLOT_SIZE + 6)
            .is_some_and(|h| h == [0xf0, 0xff, layer]);
    if already {
        println!(
            "  {} already holds layer {layer} (MT slot {})",
            name_of(trigger),
            raw[1]
        );
    } else {
        for slot in fn_layer_slots(&mt) {
            let at = slot * MT_SLOT_SIZE;
            mt[at..at + MT_SLOT_SIZE].fill(0);
        }
        let slot = free_mt_slot(&mt);
        let at = slot * MT_SLOT_SIZE;
        let mt_slot = MtSlot {
            click: KeyRecord {
                key_type: real[0],
                code1: real[1],
                code2: real[2],
            },
            down: KeyRecord {
                key_type: 0xf0,
                code1: 0xff,
                code2: layer,
            },
            delay_ms: 0,
        };
        mt[at..at + MT_SLOT_SIZE].copy_from_slice(&mt_slot.encode());
        hid.write_mt(profile, &mt).expect("write MT area");
        std::thread::sleep(std::time::Duration::from_millis(200));
        hid.remap_key(
            base_idx,
            ti,
            KeyRecord {
                key_type: 0x92,
                code1: slot as u8,
                code2: 15,
            },
        )
        .expect("bind trigger");
        println!(
            "  {} -> MT slot {slot} (tap {:02x?}, hold layer {layer})",
            name_of(trigger),
            real
        );
    }

    // ---- seed, then write every requested mapping -------------------------
    seed_if_needed(&hid, layer, &base);

    let mut written = 0usize;
    for spec in &args[3..] {
        let (k, o) = spec
            .split_once(':')
            .unwrap_or_else(|| panic!("expected key:out, got {spec}"));
        let key = usage_from_arg(k);
        let out = usage_from_arg(o);
        let ki = index_of(key);
        hid.remap_key(layer, ki, KeyRecord::basic(out, 0))
            .unwrap_or_else(|e| panic!("write {key:02x}->{out:02x}: {e}"));
        println!(
            "  {} held + {:<10} -> usage {out:02x} ({})",
            name_of(trigger),
            name_of(key),
            name_of(out)
        );
        written += 1;
    }

    // ---- verify every mapping independently -------------------------------
    let final_layer = hid.read_layer(layer).expect("verify layer");
    let final_mt = hid.read_mt(profile).expect("verify MT");
    let final_base = hid.read_layer(base_idx).expect("verify base");
    println!("\n=== verified on the board ===");
    println!(
        "  {} base record {:02x?}  (hold layer {layer})",
        name_of(trigger),
        &final_base[ti * 3..ti * 3 + 3]
    );
    let slot = final_base[ti * 3 + 1] as usize;
    println!(
        "  MT {slot}: {:02x?}",
        &final_mt[slot * MT_SLOT_SIZE..slot * MT_SLOT_SIZE + MT_SLOT_SIZE]
    );
    for spec in &args[3..] {
        let (k, o) = spec.split_once(':').unwrap();
        let ki = index_of(usage_from_arg(k));
        let rec = &final_layer[ki * 3..ki * 3 + 3];
        let want = KeyRecord::basic(usage_from_arg(o), 0).to_bytes();
        println!(
            "  idx {ki:>3} {:02x?} {}",
            rec,
            if rec == want { "OK" } else { "MISMATCH" }
        );
    }
    println!("\n{written} mapping(s) live; software can be closed.");
}
