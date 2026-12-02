use mchose::profile::{KeyBinding, Profile, ProfileError};

#[test]
fn empty_profile_serializes_with_schema_version() {
    let profile = Profile::new("Default");
    let json = profile.to_json().unwrap();
    assert!(json.contains("\"schemaVersion\": 1"));
    assert!(json.contains("\"name\": \"Default\""));
}

#[test]
fn profile_rejects_an_unknown_firmware_position() {
    let mut profile = Profile::new("Default");
    profile.set_key(8, KeyBinding::from_usage(4));
    assert_eq!(profile.validate(), Err(ProfileError::UnknownPosition(8)));
}

#[test]
fn round_trip_preserves_custom_keybindings() {
    let mut profile = Profile::new("Gaming");
    profile.set_key(0, KeyBinding::from_usage(41)); // Q -> Esc
    profile.set_key(76, KeyBinding::with_modifiers(20, 0b0010)); // Space -> Ctrl+Q
    let restored = Profile::from_json(&profile.to_json().unwrap()).unwrap();
    assert_eq!(restored.name(), "Gaming");
    assert_eq!(restored.key(0), Some(&KeyBinding::from_usage(41)));
    assert_eq!(
        restored.key(76),
        Some(&KeyBinding::with_modifiers(20, 0b0010))
    );
}

#[test]
fn removing_a_binding_restores_the_default_key() {
    let mut profile = Profile::new("Default");
    profile.set_key(0, KeyBinding::from_usage(41));
    profile.clear_key(0);
    assert_eq!(profile.key(0), None);
    assert!(profile.validate().is_ok());
}
