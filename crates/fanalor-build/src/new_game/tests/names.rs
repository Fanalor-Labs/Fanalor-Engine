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
fn names_cargo_would_refuse_are_refused() {
    for bad in ["", "My-Game", "2fast", "a--b", "trailing-", "with space"] {
        assert!(Names::new(bad, None).is_err(), "{bad:?}");
    }
}

/// The package whose type is `type_name` — `CameraFollow3D` from
/// `camera-follow3-d` — if a package can be: capitalised letters and
/// digits only.
fn package_for(type_name: &str) -> Option<String> {
    let usable = type_name.starts_with(|c: char| c.is_ascii_uppercase())
        && type_name.chars().all(|c| c.is_ascii_alphanumeric());
    usable.then(|| {
        let mut package = String::new();
        for (i, c) in type_name.chars().enumerate() {
            if c.is_ascii_uppercase() && i > 0 {
                package.push('-');
            }
            package.push(c.to_ascii_lowercase());
        }
        package
    })
}

#[test]
fn a_name_whose_type_the_template_uses_is_refused_in_that_dimension() {
    // What the review found and the compiler refused (E0255), and what
    // shadows the prelude the template's code reads.
    let colliding_2d = [
        "Game",
        "Tick",
        "Player",
        "App",
        "WindowConfig",
        "AssetPath",
        "Vec2",
        "Serialize",
        "Deserialize",
        "ComponentRegistry",
        "CharacterBody2D",
        "Entity",
        "Default",
        "Vec",
        "Some",
        "Ok",
        "String",
        "Result",
        "Self",
    ];
    let colliding_3d = [
        "World",
        "Entity",
        "Quat",
        "Vec3",
        "SceneId",
        "CursorGrab",
        "MouseButton",
        "CameraFollow3D",
        "CharacterBody3D",
        "MeshInstance3D",
        "Transform3D",
        "Follow3DState",
        "Game",
        "Player",
        "App",
        "Vec2",
        "Serialize",
        "Default",
        "Some",
        "Self",
    ];
    let root = scratch_workspace();
    for (dimension, colliding) in [
        (Dimension::D2, colliding_2d.as_slice()),
        (Dimension::D3, colliding_3d.as_slice()),
    ] {
        let reserved = reserved::reserved(dimension.files().map(|(_, text)| text));
        for name in colliding {
            assert!(reserved.contains(name), "{dimension:?} reserves {name}");
        }
        // Not a comment's word, nor a path's tail out of scope: `world`
        // is refused, not `metres`, `zero` or `locked`.
        for free in ["Metres", "The", "ZERO", "NEG_Z", "Locked", "Left"] {
            assert!(!reserved.contains(free), "{dimension:?} leaves {free} free");
        }
        // Every reserved name a package can spell is refused, saying why,
        // and writes nothing — by the template's code, so against no other
        // taken name: `self`, for `Self`, is a Rust keyword too.
        let mut refused = 0;
        for name in &reserved {
            let Some(package) = package_for(name) else {
                continue;
            };
            let names = Names::new(&package, None).expect("a well-formed name");
            assert_eq!(names.type_name, *name, "{package}");
            let error = create(&root, &names, dimension, &Taken::default()).expect_err(&package);
            assert!(error.contains(&format!("`{name}`")), "{error}");
            assert!(!root.join("games").join(&package).exists(), "{package}");
            refused += 1;
        }
        assert!(refused >= colliding.len(), "{dimension:?}: {refused}");
    }
    // Only where it collides: a 2D game may be called `world`.
    let world = Names::new("world", None).expect("a name");
    assert!(create(&root, &world, Dimension::D2, &Taken::always()).is_ok());
    assert!(create(
        &root,
        &Names::new("vec3", None).expect("a name"),
        Dimension::D2,
        &Taken::always()
    )
    .is_ok());
}

#[test]
fn a_title_a_template_cannot_hold_is_refused() {
    for bad in [
        "Two\nLines",
        "Tab\there",
        "Bell\u{7}",
        "{{package}}",
        "Braces }} here",
        "",
        "   ",
    ] {
        assert!(Names::new("ok", Some(bad)).is_err(), "{bad:?}");
    }
    for good in ["Space \"Trader\"", "Café: the {game}", "Ünïcödé — ok"] {
        assert_eq!(
            Names::new("ok", Some(good)).expect(good).title,
            good,
            "{good:?}"
        );
    }
}

#[test]
fn the_engine_s_prefix_is_no_game_s() {
    for name in ["fanalor-quest", "fanalor-2"] {
        let refused = Taken::always().refuses(name).expect_err(name);
        assert!(refused.contains("starts with `fanalor-`"), "{refused}");
        let names = Names::new(name, None).expect("well formed");
        let standalone = super::super::standalone::refuses(&names, Dimension::D2).expect_err(name);
        assert!(
            standalone.contains("starts with `fanalor-`"),
            "{standalone}"
        );
    }
    // Only the prefix: a name that merely contains it is a game's.
    for name in ["fanalorquest", "my-fanalor-game"] {
        assert_eq!(Taken::always().refuses(name), Ok(()), "{name}");
    }
}
