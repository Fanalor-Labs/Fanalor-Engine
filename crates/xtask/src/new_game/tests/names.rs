use super::*;

#[test]
fn a_name_becomes_a_package_a_crate_a_type_and_a_title() {
    let names = Names::new("space-trader-2", None).expect("a good name");
    assert_eq!(names.krate, "space_trader_2");
    assert_eq!(names.type_name, "SpaceTrader2");
    assert_eq!(names.title, "Space Trader 2");
    let titled = Names::new("st", Some("Space \"Trader\"")).expect("titled");
    assert_eq!(titled.title, "Space \"Trader\"");
    assert_eq!(escape(&titled.title), "Space \\\"Trader\\\"");
}

#[test]
fn names_cargo_or_the_template_would_refuse_are_refused() {
    for bad in [
        "",
        "My-Game",
        "2fast",
        "a--b",
        "trailing-",
        "with space",
        "game",
        "tick",
    ] {
        assert!(Names::new(bad, None).is_err(), "{bad:?}");
    }
}
