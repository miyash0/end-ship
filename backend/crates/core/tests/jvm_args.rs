use es_core::jvm_args::*;

#[test]
fn tokens_keep_quoted_spaces() {
    assert_eq!(
        tokens("-Xmx4G -Dfoo=\"a b\"\n-XX:+UseG1GC"),
        vec!["-Xmx4G", "-Dfoo=\"a b\"", "-XX:+UseG1GC"]
    );
}

#[test]
fn tokens_survive_unclosed_quote() {
    assert_eq!(tokens("-A -Dx=\"a b c"), vec!["-A", "-Dx=\"a b c"]);
    assert_eq!(tokens("'"), vec!["'"]);
    assert!(tokens("  \n ").is_empty());
}

#[test]
fn from_file_skips_comments() {
    assert_eq!(
        from_file("# memo\n-Xmx4G\n  # x\n-Xms1G"),
        Some("-Xmx4G -Xms1G".to_string())
    );
    assert_eq!(from_file("# only"), None);
    assert_eq!(from_file("  \n"), None);
    assert_eq!(from_file(""), None);
}

#[test]
fn normalize_joins_with_one_space() {
    assert_eq!(normalize("  -A \n -B   -Dx=\"a  b\""), "-A -B -Dx=\"a  b\"");
}

#[test]
fn memory_reads_last_value() {
    assert_eq!(
        memory("-Xms512M -Xmx4g -Xmx6G"),
        Memory {
            min_mb: Some(512),
            max_mb: Some(6144)
        }
    );
    assert_eq!(
        memory("-Xmx"),
        Memory {
            min_mb: None,
            max_mb: None
        }
    );
    assert_eq!(
        memory("-Xmxabc -Xms2048k"),
        Memory {
            min_mb: Some(2),
            max_mb: None
        }
    );
    assert_eq!(
        memory("-Xmx1048576"),
        Memory {
            min_mb: None,
            max_mb: Some(1)
        }
    );
    assert_eq!(
        memory("-Xmx6G -Xmxbad"),
        Memory {
            min_mb: None,
            max_mb: Some(6144)
        }
    );
}

#[test]
fn diff_orders_by_original() {
    assert_eq!(
        diff("-Xmx4G -A", "-Xmx6G -A"),
        vec![
            Edit::Removed("-Xmx4G".into()),
            Edit::Added("-Xmx6G".into()),
            Edit::Same("-A".into()),
        ]
    );
    assert_eq!(diff("", ""), vec![]);
    assert_eq!(diff("-A", ""), vec![Edit::Removed("-A".into())]);
}
