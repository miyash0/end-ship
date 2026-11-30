use std::io::{BufRead, IsTerminal, Write};

use es_api::admin::Preview;
use es_core::Target;
use rust_i18n::t;
use serde::Serialize;

use crate::Exit;
use crate::cli::Global;

pub fn json<T: Serialize>(v: &T) {
    println!("{}", serde_json::to_string_pretty(v).expect("serializable"));
}

pub fn target(t: &Target) -> String {
    format!("{} / {} {}", t.mc_version, t.loader, t.loader_version)
}

/// `[y/N]` で確認する。`-y` なら確かめない。対話できなければ終了コード 3。
pub fn confirm(g: &Global, question: &str) -> Result<(), Exit> {
    if g.yes {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err(Exit::Decide(t!("common.needs_confirmation").into()));
    }
    print!("{question} {} ", t!("common.yes_no"));
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    if matches!(line.trim(), "y" | "Y" | "yes") {
        Ok(())
    } else {
        Err(Exit::Fail(t!("common.aborted").into()))
    }
}

/// 1 行を入力させる（対話できなければ終了コード 3）
pub fn prompt(g: &Global, question: &str) -> Result<String, Exit> {
    let _ = g;
    if !std::io::stdin().is_terminal() {
        return Err(Exit::Decide(t!("common.needs_confirmation").into()));
    }
    print!("{question}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

pub fn preview(p: &Preview) {
    let from = p
        .from_revision
        .map(|r| r.to_string())
        .unwrap_or_else(|| "-".into());
    println!("{}", t!("server.preview.title", from = from));
    if p.target_changed {
        println!("{}", t!("server.preview.target"));
    }
    for a in &p.added {
        let mut note = String::new();
        if a.reason == es_core::InstallReason::Dependency {
            note.push_str(&t!("server.preview.dependency"));
        }
        if !a.server {
            note.push_str(&t!("server.preview.client_only"));
        }
        println!(
            "{}",
            t!(
                "server.preview.added",
                title = a.title,
                version = a.version,
                note = note
            )
        );
    }
    for u in &p.updated {
        println!(
            "{}",
            t!(
                "server.preview.updated",
                title = u.title,
                from = u.from,
                to = u.to
            )
        );
    }
    for m in &p.modified {
        println!("{}", t!("server.preview.modified", title = m.title));
    }
    for r in &p.removed {
        println!(
            "{}",
            t!(
                "server.preview.removed",
                title = r.title,
                version = r.version
            )
        );
    }
}

/// タブ区切りの行を列幅をそろえて出す
pub fn table(header: &str, rows: &[Vec<String>]) {
    let head: Vec<String> = header.split('\t').map(str::to_string).collect();
    let mut widths: Vec<usize> = head.iter().map(|h| width(h)).collect();
    for r in rows {
        for (i, c) in r.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(width(c));
            }
        }
    }
    let line = |cells: &[String]| {
        let s: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{c}{}", " ".repeat(widths[i].saturating_sub(width(c)))))
            .collect();
        println!("{}", s.join("  ").trim_end());
    };
    line(&head);
    for r in rows {
        line(r);
    }
}

/// 全角文字を幅 2 として数える
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| if (c as u32) >= 0x1100 { 2 } else { 1 })
        .sum()
}
