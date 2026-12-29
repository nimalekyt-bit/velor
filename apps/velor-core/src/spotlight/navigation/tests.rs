use super::*;
fn entry(title: &str, target: EntryTarget) -> SpotEntry {
    SpotEntry {
        title: title.into(),
        subtitle: String::new(),
        kind_tag: String::new(),
        badge_color: [0.; 3],
        icon_path: None,
        target,
    }
}
#[test]
fn scoped_search_uses_real_back_row_only_once() {
    let data = [
        entry("Search everywhere", EntryTarget::Page(home::Page::Home)),
        entry("Search app", EntryTarget::Program("app".into())),
    ];
    assert_eq!(scoped_matches(&data, "Search"), [1, 0]);
    assert_eq!(scoped_matches(&data, "missing"), [0]);
    assert_eq!(scoped_matches(&data, " "), [0, 1]);
    assert_eq!(scoped_matches(&data[1..], "Search"), [0]);
    assert!(scoped_matches(&[], "x").is_empty());
}
#[test]
fn pins_keep_distinct_profiles_and_ignore_documents() {
    let mut pins = vec![];
    let app = |s: &str| entry("Editor", EntryTarget::Program(s.into()));
    for path in ["Personal.lnk", "Work.lnk", r"shell:AppsFolder\Editor!App"] {
        assert!(edit_pins(&mut pins, home::Page::Apps, &app(path)));
    }
    assert!(!edit_pins(
        &mut pins,
        home::Page::Apps,
        &app("PERSONAL.LNK")
    ));
    assert!(!edit_pins(
        &mut pins,
        home::Page::Apps,
        &entry("Doc", EntryTarget::Recent("notes.lnk".into()))
    ));
    let mut pin = app("Work.lnk");
    pin.icon_path = Some("Work.lnk".into());
    assert!(edit_pins(&mut pins, home::Page::Pins, &pin));
    assert_eq!(pins, ["Personal.lnk", r"shell:AppsFolder\Editor!App"]);
}
#[test]
fn paging_reaches_the_last_window_and_stops_at_edges() {
    assert_eq!(page_selection(0x22, 0, 10), Some(6));
    assert_eq!(page_selection(0x22, 6, 10), Some(9));
    assert_eq!(page_selection(0x21, 9, 10), Some(3));
    assert_eq!(page_selection(0x21, 3, 10), Some(0));
    assert_eq!(page_selection(0x22, 0, 0), None);
}
#[test]
fn arrows_scroll_only_when_selection_leaves_visible_rows() {
    assert_eq!(scroll_to(5, 0), 0);
    assert_eq!(scroll_to(6, 0), 1);
    assert_eq!(scroll_to(10, 1), 5);
    assert_eq!(scroll_to(6, 5), 5);
    assert_eq!(scroll_to(4, 5), 4);
}
