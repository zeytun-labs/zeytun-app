use std::sync::Arc;

use zeytun_lib::core::{
    dto::{CreateProfileInput, SubscriptionSettings},
    events::EventBus,
    manager::CoreManager,
};

fn input(name: &str, copy_from: Option<String>) -> CreateProfileInput {
    CreateProfileInput {
        name: name.into(),
        subscription_url: None,
        skip_auto_update: None,
        update_interval_hours: None,
        icon: Some("StarIcon".into()),
        copy_from,
    }
}

#[test]
fn a_copy_has_the_same_servers_and_leaves_the_first_one_alone() {
    let dir = std::env::temp_dir().join(format!("zeytun-copy-{}", uuid::Uuid::new_v4()));
    let mut core = CoreManager::new(dir.clone(), None, Arc::new(EventBus::headless())).unwrap();
    let source = core.active_profile_id().to_string();
    core.proxy_import_link("trojan://secret@one.example.test:443#One")
        .unwrap();
    core.subscription_create(
        &source,
        SubscriptionSettings {
            name: "Personal".into(),
            url: "https://example.test/sub".into(),
            enabled: true,
            auto_update: false,
            update_interval_hours: 24,
        },
    )
    .unwrap();

    let copy = core
        .profile_create(input("Travel", Some(source.clone())))
        .unwrap();
    let empty = core.profile_create(input("Empty", None)).unwrap();

    assert_eq!((copy.name.as_str(), copy.is_active), ("Travel", false));
    assert_eq!(copy.icon.as_deref(), Some("StarIcon"));
    let counts = core.profile_counts().unwrap();
    let of = |id: &str| {
        let row = counts.iter().find(|row| row.id == id).unwrap();
        (row.servers, row.subscriptions, row.rules)
    };
    assert_eq!(of(&source), of(&copy.id));
    assert_eq!((of(&copy.id).0, of(&copy.id).1), (1, 1));
    // The rule every profile ends with is not one of the user's.
    assert_eq!(of(&empty.id), (0, 0, 0));

    // A name that is already taken still gets its own profile.
    let again = core
        .profile_create(input("Travel", Some(source.clone())))
        .unwrap();
    assert_ne!(again.id, copy.id);

    core.profile_delete(&copy.id).unwrap();
    assert_eq!(core.active_profile_id(), source);
    assert!(core
        .profile_create(input("X", Some("gone".into())))
        .is_err());
    drop(core);
    let _ = std::fs::remove_dir_all(dir);
}
