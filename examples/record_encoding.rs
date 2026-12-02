//! Empirical check: which key-record type bytes does the firmware accept?
//!
//! Writes candidate records to a scratch key (layer 4, index 38 = the `5` key),
//! reads the layer back, reports what the board actually stored, then restores
//! the original record. Also probes the Fn key slot (index 85).

use mchose::ace68::{Ace68Hid, KEY_RECORD_SIZE, KeyRecord};

const LAYER: u8 = 4;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let base = hid.read_layer(LAYER).expect("read layer");
    let at = |i: usize| -> [u8; 3] {
        let o = i * KEY_RECORD_SIZE;
        [base[o], base[o + 1], base[o + 2]]
    };

    println!("index 38 original: {:02x?}", at(38));
    println!("index 85 original: {:02x?}", at(85));
    println!("index 84 original: {:02x?}", at(84));

    let candidates: &[(&str, [u8; 3])] = &[
        ("basic t=0x11 usg=0x04", [0x11, 0x04, 0x00]),
        ("basic t=0x10 usg=0x04", [0x10, 0x04, 0x00]),
        ("fn t=0x32 val=1", [0x32, 0x01, 0x00]),
        ("fn t=0x32 val=3", [0x32, 0x03, 0x00]),
        ("mouse t=0x00 btn=1", [0x00, 0x01, 0x00]),
        ("disabled t=0xf3", [0xf3, 0x00, 0x00]),
        ("switchProfile t=0x33", [0x33, 0xff, 0x00]),
        ("lightToggle t=0x31 v=519", [0x31, 0x07, 0x02]),
        ("shortcut t=0x13 v=1025", [0x13, 0x01, 0x04]),
        ("empty t=0xff", [0xff, 0x00, 0x00]),
        ("macro t=0x21 idx=0", [0x21, 0x00, 0x00]),
        ("dbclick t=0x43", [0x43, 0x04, 0x00]),
    ];

    for (label, record) in candidates {
        let original = at(38);
        match hid.remap_key(
            LAYER,
            38,
            KeyRecord {
                key_type: record[0],
                code1: record[1],
                code2: record[2],
            },
        ) {
            Ok(()) => {
                let back = hid.read_layer(LAYER).expect("reread");
                let o = 38 * KEY_RECORD_SIZE;
                println!(
                    "{label:26} accepted → stored {:02x} {:02x} {:02x}",
                    back[o],
                    back[o + 1],
                    back[o + 2]
                );
            }
            Err(error) => println!("{label:26} REJECTED {error}"),
        }
        let _ = hid.remap_key(
            LAYER,
            38,
            KeyRecord {
                key_type: original[0],
                code1: original[1],
                code2: original[2],
            },
        );
    }

    // Fn key slot: does the firmware accept an FN record there?
    let fn_original = at(85);
    for record in [[0x32u8, 0x01, 0x00], [0x32, 0x03, 0x00]] {
        match hid.remap_key(
            LAYER,
            85,
            KeyRecord {
                key_type: record[0],
                code1: record[1],
                code2: record[2],
            },
        ) {
            Ok(()) => {
                let back = hid.read_layer(LAYER).expect("reread");
                let o = 85 * KEY_RECORD_SIZE;
                println!(
                    "fn-slot write {:02x?} → stored {:02x} {:02x} {:02x}",
                    record,
                    back[o],
                    back[o + 1],
                    back[o + 2]
                );
            }
            Err(error) => println!("fn-slot write {record:02x?} REJECTED {error}"),
        }
    }
    let _ = hid.remap_key(
        LAYER,
        85,
        KeyRecord {
            key_type: fn_original[0],
            code1: fn_original[1],
            code2: fn_original[2],
        },
    );
    let final_layer = hid.read_layer(LAYER).expect("final read");
    println!(
        "restored: 38={:02x?} 85={:02x?}",
        &final_layer[38 * 3..38 * 3 + 3],
        &final_layer[85 * 3..85 * 3 + 3]
    );
}
