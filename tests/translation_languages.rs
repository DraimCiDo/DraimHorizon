use claim_borders_relay_client::translation::{Language, SourcePolicy, TargetLanguage};

#[test]
fn full_screen_controls_cover_each_language_and_migrate_old_targets() {
    use claim_borders::outgoing::{
        TranslationControl, TranslationField, TranslationScreen, TranslationTargets,
        translation_button,
    };
    let mut prefs = TranslationTargets::load(Some("fi"), Some("pl"), Language::English);
    assert_eq!(prefs.incoming, TargetLanguage::Finnish);
    assert_eq!(prefs.outgoing, TargetLanguage::Polish);
    assert_eq!(prefs.input, Some(TargetLanguage::English));
    assert!(prefs.common_only);
    prefs.input = Some(TargetLanguage::German);
    prefs.chat_source = Some(TargetLanguage::Finnish);
    assert_eq!(prefs.policy(false).google_source(), "fi");
    assert_eq!(prefs.policy(true).google_source(), "de");
    assert_eq!(TranslationTargets::decode(&prefs.encode()).unwrap(), prefs);
    assert!(TranslationTargets::decode(r#"{"schema":9}"#).is_err());
    assert!(translation_button([640.0, 360.0])[2] <= 39.0);
    for size in [[320.0, 180.0], [640.0, 360.0]] {
        for ui in [Language::English, Language::Russian] {
            let mut menu = TranslationScreen::new(prefs);
            for field in [
                TranslationField::Input,
                TranslationField::Output,
                TranslationField::Received,
                TranslationField::ChatSource,
            ] {
                menu.field = field;
                let mut languages = std::collections::BTreeSet::new();
                let mut auto = false;
                for page in 0..menu.pages(size) {
                    menu.page = page;
                    for w in menu.layout(size, ui) {
                        assert!(
                            w.rect[0] >= 0.0
                                && w.rect[1] >= 0.0
                                && w.rect[0] + w.rect[2] <= size[0]
                                && w.rect[1] + w.rect[3] <= size[1],
                            "{:?}",
                            w.rect
                        );
                        if let TranslationControl::Choose(language) = w.control {
                            match language {
                                Some(lang) => {
                                    languages.insert(lang);
                                }
                                None => auto = true,
                            }
                            let center = [w.rect[0] + w.rect[2] / 2.0, w.rect[1] + w.rect[3] / 2.0];
                            assert_eq!(menu.hit(size, ui, center), Some(w.control));
                        }
                    }
                }
                assert_eq!(languages.len(), 20);
                assert_eq!(auto, field.allows_auto());
            }
        }
    }
}

#[test]
fn resized_translation_picker_navigates_from_the_visible_page() {
    use TranslationControl::{Choose, Next, Previous};
    use claim_borders::outgoing::{TranslationControl, TranslationScreen, TranslationTargets};

    let small = [320.0, 180.0];
    let large = [420.0, 240.0];
    for ui in [Language::English, Language::Russian] {
        let mut menu = TranslationScreen::new(TranslationTargets::load(None, None, ui));
        let click = |menu: &mut TranslationScreen, size, control| {
            let rect = menu
                .layout(size, ui)
                .into_iter()
                .find(|w| w.control == control)
                .unwrap()
                .rect;
            let hit = menu.hit(size, ui, [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]);
            assert_eq!(hit, Some(control));
            menu.apply(hit.unwrap(), size);
        };
        let choices = |menu: &TranslationScreen| {
            menu.layout(large, ui)
                .into_iter()
                .filter_map(|w| match w.control {
                    Choose(Some(lang)) => Some(lang),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        for _ in 1..menu.pages(small) {
            click(&mut menu, small, Next);
        }
        assert_eq!(menu.page_label(small).unwrap().1, "11 / 11");
        assert_eq!(menu.page_label(large).unwrap().1, "3 / 3");
        let last = choices(&menu);
        assert_eq!(
            last,
            [
                TargetLanguage::Japanese,
                TargetLanguage::Korean,
                TargetLanguage::Chinese
            ]
        );

        click(&mut menu, large, Previous);
        assert_eq!(menu.page_label(large).unwrap().1, "2 / 3");
        assert_eq!(choices(&menu), TargetLanguage::COMMON[8..17]);
        click(&mut menu, large, Next);
        assert_eq!(menu.page_label(large).unwrap().1, "3 / 3");
        assert_eq!(choices(&menu), last);
    }
}

#[test]
fn first_run_after_update_reproduces_the_old_direction_not_auto() {
    use claim_borders::outgoing::TranslationTargets;
    for (ui, label, input, output) in [
        (
            Language::English,
            "EN>RU",
            TargetLanguage::English,
            TargetLanguage::Russian,
        ),
        (
            Language::Russian,
            "RU>EN",
            TargetLanguage::Russian,
            TargetLanguage::English,
        ),
    ] {
        let t = TranslationTargets::load(None, None, ui);
        assert_eq!(
            (t.label().as_str(), t.input, t.outgoing, t.incoming),
            (label, Some(input), output, input)
        );
        assert!(t.common_only);
    }
}

#[test]
fn atomic_preferences_preserve_invalid_files_and_previous_committed_values() {
    use claim_borders::outgoing::TranslationTargets;
    let dir = std::env::temp_dir().join(format!("dh-translation-prefs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("preferences");
    let mut prefs = TranslationTargets::load(None, None, Language::English);
    prefs.save(&path).unwrap();
    let original = std::fs::read_to_string(&path).unwrap();
    prefs.input = Some(TargetLanguage::Finnish);
    prefs.outgoing = TargetLanguage::Polish;
    prefs.save(&path).unwrap();
    assert_eq!(
        TranslationTargets::decode(&std::fs::read_to_string(&path).unwrap()).unwrap(),
        prefs
    );
    let pending = path.with_extension(format!("{}.pending", std::process::id()));
    std::fs::write(&pending, "existing pending data").unwrap();
    assert!(prefs.save(&path).is_err());
    assert_eq!(
        std::fs::read_to_string(&pending).unwrap(),
        "existing pending data"
    );
    std::fs::remove_file(pending).unwrap();
    std::fs::write(&path, "invalid existing configuration").unwrap();
    assert!(prefs.save(&path).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "invalid existing configuration"
    );
    std::fs::write(&path, original).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn archive_retains_non_ui_translation_language() {
    use claim_borders::{chat_feed::Feed, chat_preferences::Preferences};
    let mut feed = Feed::default();
    let id = feed
        .push_with("<Alex> Hello", 1, Preferences::default())
        .unwrap();
    feed.translate(id, "Hei".into(), TargetLanguage::Finnish);
    let mut restored = Feed::default();
    restored
        .restore(&feed.archive(), Preferences::default())
        .unwrap();
    assert!(restored.entries[0].has_translation(TargetLanguage::Finnish));
    assert!(!restored.entries[0].has_translation(TargetLanguage::English));
}

#[test]
fn common_language_catalog_and_source_filter_are_independent_of_ui() {
    assert_eq!(TargetLanguage::COMMON.len(), 20);
    for code in [
        "en", "ru", "fi", "pl", "de", "fr", "es", "it", "pt", "uk", "nl", "sv", "da", "cs", "tr",
        "ar", "hi", "ja", "ko", "zh-CN",
    ] {
        let target = TargetLanguage::from_code(code).unwrap();
        assert_eq!(target.code(), code);
        assert!(!target.name(Language::English).is_empty());
        assert!(!target.name(Language::Russian).is_empty());
    }
    assert!(TargetLanguage::from_code("xx").is_none());
    let common = SourcePolicy {
        source: None,
        common_only: true,
    };
    assert!(
        common.allows("This is a complete English sentence about building a house with friends.")
    );
    assert!(
        common.allows("Tämä on suomenkielinen viesti ystäville ja haluan rakentaa suuren talon.")
    );
    assert!(!common.allows("שלום לכולם, זה משפט שלם בשפה העברית שאנחנו כותבים כאן."));
    assert!(
        !common.allows("Γεια σας φίλοι, αυτή είναι μια ολόκληρη πρόταση στην ελληνική γλώσσα.")
    );
    assert!(!common.allows("123 :) !!!"));
    assert!(!common.allows("/msg Alex hello"));
    let unrestricted = SourcePolicy {
        source: None,
        common_only: false,
    };
    assert!(unrestricted.allows("Γεια σας φίλοι"));
    let explicit = SourcePolicy {
        source: Some(TargetLanguage::Finnish),
        common_only: true,
    };
    assert!(explicit.allows("hei"));
    assert_eq!(explicit.google_source(), "fi");
    assert_eq!(common.google_source(), "auto");
}

#[test]
fn chat_source_is_optional_in_saved_preferences_and_unlocks_short_words() {
    use claim_borders::outgoing::TranslationTargets;
    // A file written before the chat-source choice existed must still load as auto-detect.
    let old = r#"{"schema":1,"input":"en","output":"ru","received":"en","common_only":true}"#;
    let prefs = TranslationTargets::decode(old).unwrap();
    assert_eq!(prefs.chat_source, None);
    assert_eq!(prefs.policy(false).google_source(), "auto");
    // An explicit chat language bypasses unreliable detection of tiny messages.
    let mut prefs = prefs;
    prefs.chat_source = Some(TargetLanguage::Finnish);
    let policy = prefs.policy(false);
    assert!(policy.allows("moi"));
    assert_eq!(policy.google_source(), "fi");
    assert!(TranslationTargets::decode(&prefs.encode()).unwrap() == prefs);
    assert!(TranslationTargets::decode(r#"{"schema":1,"input":null,"output":"ru","received":"en","chat_source":"xx","common_only":true}"#).is_err());
}

#[test]
fn common_filter_never_skips_real_chat_lines_it_cannot_identify_reliably() {
    let common = SourcePolicy {
        source: None,
        common_only: true,
    };
    // Lines seen in a live chat that were left untranslated.
    for text in [
        "куда на моей территорке",
        "claim команда",
        "./claim на нужном чанке напиши в чат",
        "hi",
        "ok",
        "moi",
        "lol xd",
        "где спавн?",
    ] {
        assert!(common.allows(text), "{text}");
    }
    // A long, clearly uncommon language is still skipped.
    assert!(!common.allows("שלום לכולם, זה משפט שלם בשפה העברית שאנחנו כותבים כאן."));
}

#[test]
fn text_already_in_the_target_language_is_never_sent_or_shown_as_a_translation() {
    use claim_borders_relay_client::translation::Translation;
    let en = TargetLanguage::English;
    let ru = TargetLanguage::Russian;
    // Lines from a live chat that were wrongly rewritten when translating into English.
    for text in [
        "im at spawn",
        "so guys, in a couple of moments I'll go to bed",
        "how can I make it private?",
        "they are not tied to fantus",
        "hello",
        "lol",
    ] {
        assert!(!en.should_translate(None, text), "{text}");
    }
    // Text with foreign markers is still translated into English.
    for text in [
        "куда на моей территорке",
        "claim команда",
        "Hola amigos",
        "Cześć wszystkim",
        "こんにちは",
        "Hei, mitä kuuluu? ä",
        // Polish typed without diacritics, alone or after an English greeting.
        "siema co tam",
        "gdzie jest baza",
        "hey siema, co tam u ciebie",
    ] {
        assert!(en.should_translate(None, text), "{text}");
    }
    assert!(!TargetLanguage::Polish.should_translate(None, "siema co tam"));
    assert!(TargetLanguage::Polish.should_translate(None, "im at spawn"));
    // Russian target: Russian is skipped, English is translated.
    assert!(!ru.should_translate(None, "привет все, где спавн?"));
    assert!(ru.should_translate(None, "hello everyone"));
    assert!(ru.should_translate(None, "im at spawn"));
    // An explicit source is trusted, but never the target itself.
    assert!(en.should_translate(Some(TargetLanguage::Finnish), "hei"));
    assert!(!en.should_translate(Some(TargetLanguage::English), "hi"));
    // Commands and text without letters are never sent.
    assert!(!en.should_translate(None, "/msg Alex hola"));
    assert!(!en.should_translate(None, "123 :)"));
    // Provider output that is not a real translation is discarded.
    let same_language = Translation {
        text: "I'm at spawn".into(),
        source_language: Some("EN".into()),
    };
    assert!(same_language.is_noop("im at spawn", en));
    let recased = Translation {
        text: "Im at spawn!".into(),
        source_language: None,
    };
    assert!(recased.is_noop("im at spawn", en));
    let real = Translation {
        text: "where is the base".into(),
        source_language: Some("RU".into()),
    };
    assert!(!real.is_noop("где база", en));
}

#[test]
fn explicit_non_latin_source_leaves_text_in_other_scripts_alone() {
    let en = TargetLanguage::English;
    let ru = Some(TargetLanguage::Russian);
    // Reported live: with Chat from = Russian, "yea i know" came back as "yeah i know".
    for text in [
        "yea i know",
        "im at spawn",
        "how can I make it private?",
        "lol",
    ] {
        assert!(!en.should_translate(ru, text), "{text}");
    }
    // Russian and mixed lines are still translated.
    for text in ["куда на моей территорке", "claim команда", "где спавн?"]
    {
        assert!(en.should_translate(ru, text), "{text}");
    }
    // Latin-script sources cannot be told apart by script and stay trusted.
    assert!(en.should_translate(Some(TargetLanguage::Finnish), "hei kaikki"));
    assert!(en.should_translate(Some(TargetLanguage::Japanese), "こんにちは"));
    assert!(!en.should_translate(Some(TargetLanguage::Japanese), "hello"));
}

#[test]
fn language_popup_shows_every_choice_at_once_unless_the_gui_is_tiny() {
    use claim_borders::outgoing::{TranslationControl, TranslationScreen, TranslationTargets};
    for ui in [Language::English, Language::Russian] {
        let menu = TranslationScreen::new(TranslationTargets::load(None, None, ui));
        // A normal GUI: all 21 choices, no paging controls, and the card fits inside the screen.
        let widgets = menu.layout([640.0, 360.0], ui);
        let choices = widgets
            .iter()
            .filter(|w| matches!(w.control, TranslationControl::Choose(_)))
            .count();
        assert_eq!(choices, 21);
        assert!(!widgets.iter().any(|w| matches!(
            w.control,
            TranslationControl::Previous | TranslationControl::Next
        )));
        let chrome = menu.chrome([640.0, 360.0], ui);
        for w in &widgets {
            assert!(w.rect[0] >= chrome.panel[0] && w.rect[1] >= chrome.panel[1]);
            assert!(w.rect[0] + w.rect[2] <= chrome.panel[0] + chrome.panel[2]);
            assert!(w.rect[1] + w.rect[3] <= chrome.panel[1] + chrome.panel[3]);
        }
        // A tiny GUI pages the list instead of shrinking it.
        let tiny = menu.layout([320.0, 180.0], ui);
        assert!(tiny.iter().any(|w| w.control == TranslationControl::Next));
        assert!(menu.pages([320.0, 180.0]) > 1);
    }
}
