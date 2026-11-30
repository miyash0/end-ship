use es_client::diff::{By, Side, hunks, is_text, merge};

const BASE: &str = "a\nsize:0\nb\nzoom:z\nc\n";
const MINE: &str = "a\nsize:0\nb\nzoom:c\nc\n";
const THEIRS: &str = "a\nsize:2\nb\nzoom:z\nc\nwaypoints:true\n";

#[test]
fn hunks_are_labelled_by_who_changed_them() {
    let h = hunks(Some(BASE), MINE, THEIRS);
    assert_eq!(h.len(), 3);
    assert_eq!(
        (h[0].line, h[0].mine.clone(), h[0].theirs.clone(), h[0].by),
        (
            2,
            vec!["size:0".to_string()],
            vec!["size:2".to_string()],
            By::Gateway
        )
    );
    assert_eq!(
        (h[1].mine.clone(), h[1].theirs.clone(), h[1].by),
        (
            vec!["zoom:c".to_string()],
            vec!["zoom:z".to_string()],
            By::Me
        )
    );
    assert_eq!(
        (h[2].mine.clone(), h[2].theirs.clone(), h[2].by),
        (vec![], vec!["waypoints:true".to_string()], By::Gateway)
    );
}

#[test]
fn merge_takes_only_the_chosen_hunks() {
    let out = merge(MINE, THEIRS, &[Side::Theirs, Side::Mine, Side::Theirs]);
    assert_eq!(out, "a\nsize:2\nb\nzoom:c\nc\nwaypoints:true\n");
    assert_eq!(
        merge(MINE, THEIRS, &[Side::Mine, Side::Mine, Side::Mine]),
        MINE
    );
    assert_eq!(
        merge(MINE, THEIRS, &[Side::Theirs, Side::Theirs, Side::Theirs]),
        THEIRS
    );
}

#[test]
fn text_detection() {
    assert!(is_text("config/a.toml", b"x = 1"));
    assert!(!is_text("config/a.toml", &[0xff, 0xfe, 0x00]));
    assert!(!is_text("resourcepacks/p.zip", b"PK"));
}
