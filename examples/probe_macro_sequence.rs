//! Focused macro-write experiment: bind, rewrite, rebind, and report which
//! operation makes the body readable. Restores the key and macro area even if
//! an intermediate check fails (guard Drop), then verifies the restore.
use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::macros::{self, MacroAction, MacroKind};
use mchose::models::ace68_v2;

struct Guard<'a> {
    hid: &'a Ace68Hid,
    layer: u8,
    key: usize,
    original_key: KeyRecord,
    original_macros: Vec<u8>,
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let _ = self.hid.remap_key(self.layer, self.key, self.original_key);
        let _ = self.hid.write_macros(
            self.hid.active_profile().unwrap_or(0),
            &self.original_macros,
        );
    }
}

fn body(hid: &Ace68Hid, profile: u8) -> Vec<u8> {
    hid.read_region(0x0c, profile as u16 * 2048 + 56, 40)
        .expect("body read")
}

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let layer = profile * 4;
    let key = ace68_v2::by_hid_usage(18)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap();
    let base = hid.read_layer(layer).unwrap();
    let original_key = KeyRecord {
        key_type: base[key * 3],
        code1: base[key * 3 + 1],
        code2: base[key * 3 + 2],
    };
    let original_macros = hid.read_macros(profile).unwrap();
    let _guard = Guard {
        hid: &hid,
        layer,
        key,
        original_key,
        original_macros: original_macros.clone(),
    };
    let mut slots = macros::parse_area(&original_macros).unwrap();
    let free = slots.iter().position(|s| s.is_empty()).unwrap();
    slots[free].kind = MacroKind::OneShot;
    slots[free].actions = vec![
        MacroAction::Key {
            usage: 0x1e,
            modifiers: 0,
            down: true,
        },
        MacroAction::Delay(20),
        MacroAction::Key {
            usage: 0x1e,
            modifiers: 0,
            down: false,
        },
    ];
    let patched = macros::pack_area(&slots).unwrap();
    println!("slot {free}; expected body {:?}", &patched[64..80]);

    for (stage, bind, rewrite, extra_rebind) in [
        ("bind -> write", true, true, false),
        ("write -> bind", false, true, true),
        ("write -> rebind", false, false, true),
        ("write again", false, true, false),
    ] {
        if bind || extra_rebind {
            hid.remap_key(
                layer,
                key,
                KeyRecord {
                    key_type: 0x21,
                    code1: free as u8,
                    code2: 0,
                },
            )
            .unwrap();
        }
        if rewrite {
            hid.write_region(0x0d, profile as u16 * 2048, &patched)
                .unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
        println!("{stage:20}: {:?}", body(&hid, profile));
    }

    hid.remap_key(layer, key, original_key).unwrap();
    hid.write_macros(profile, &original_macros).unwrap();
    assert_eq!(hid.read_layer(layer).unwrap(), base);
    assert_eq!(hid.read_macros(profile).unwrap(), original_macros);
    println!("restored byte-for-byte");
    std::mem::forget(_guard);
}
