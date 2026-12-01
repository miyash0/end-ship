use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use assert_cmd::cargo::CommandCargoExt;
use es_core::EnvSupport;
use es_modrinth::{FakeModrinth, fake};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn jar(id: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(z, r#"{{"schemaVersion":1,"id":"{id}","version":"1"}}"#).unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

struct Gateway {
    child: Child,
    data: std::path::PathBuf,
    modrinth: String,
}

impl Drop for Gateway {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn cli(g: &Gateway) -> Command {
    let mut c = Command::cargo_bin("end-ship-gateway").unwrap();
    c.arg("--data-dir")
        .arg(&g.data)
        .env("END_SHIP_MODRINTH_URL", &g.modrinth)
        .env("LC_ALL", "ja_JP.UTF-8")
        .stdin(Stdio::null());
    c
}

fn start(data: &Path, modrinth: &str) -> Gateway {
    let (p, a) = (free_port(), free_port());
    std::fs::create_dir_all(data).unwrap();
    std::fs::write(
        data.join("config.toml"),
        format!("listen = \"127.0.0.1:{p}\"\nadmin_listen = \"127.0.0.1:{a}\"\n"),
    )
    .unwrap();
    let child = Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .arg("--data-dir")
        .arg(data)
        .arg("serve")
        .env("END_SHIP_MODRINTH_URL", modrinth)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(("127.0.0.1", a)).is_err() {
        assert!(Instant::now() < deadline, "gateway did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    Gateway {
        child,
        data: data.to_path_buf(),
        modrinth: modrinth.to_string(),
    }
}

fn out(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into(),
        String::from_utf8_lossy(&o.stderr).into(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn register_add_and_list_through_the_admin_api() {
    let mut f = FakeModrinth::new();
    f.add_project(fake::project(
        "DDDD",
        "delta",
        EnvSupport::Required,
        EnvSupport::Required,
    ));
    f.add_version(
        fake::version("d1", "DDDD", "4.0.0", &["fabric"], &["1.21.1"]),
        jar("delta"),
    );
    let fake = f.start().await;
    let tmp = tempfile::tempdir().unwrap();
    let server = tmp.path().join("server");
    std::fs::create_dir_all(&server).unwrap();
    let g = start(&tmp.path().join("data"), &fake.base_url());

    let (code, stdout, stderr) = out(cli(&g)
        .args([
            "register",
            "s",
            "--name",
            "Survival",
            "--mc",
            "1.21.1",
            "--loader",
            "fabric",
            "--loader-version",
            "0.16.5",
            "-y",
            "--dir",
        ])
        .arg(&server));
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(stdout.contains("endship://127.0.0.1:"), "{stdout}");

    // 端末が無く -y も無ければ、確認できないので 3
    let (code, _, stderr) = out(cli(&g).args(["mod", "add", "s", "delta"]));
    assert_eq!(code, 3, "{stderr}");
    assert!(!server.join("mods/DDDD-4.0.0.jar").exists());

    let (code, stdout, stderr) = out(cli(&g).args(["mod", "add", "s", "delta", "-y"]));
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(stdout.contains("delta"), "{stdout}");
    assert!(server.join("mods/DDDD-4.0.0.jar").exists());

    let (code, stdout, _) = out(cli(&g).args(["list", "--json"]));
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v[0]["mod_count"], 1);
    assert_eq!(v[0]["display_name"], "Survival");

    let (code, stdout, _) = out(cli(&g).args(["mod", "list", "s"]));
    assert_eq!(code, 0);
    assert!(
        stdout.contains("delta") && stdout.contains("4.0.0"),
        "{stdout}"
    );

    let (code, stdout, stderr) =
        out(cli(&g).args(["mod", "set", "s", "delta", "--optional", "-y"]));
    assert_eq!(code, 0, "{stdout}{stderr}");
    let (_, stdout, _) = out(cli(&g).args(["mod", "list", "s", "--json"]));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).unwrap()[0]["requirement"],
        "optional"
    );

    std::fs::write(server.join("mods/hand.jar"), jar("hand")).unwrap();
    let (code, stdout, _) = out(cli(&g).args(["untracked", "list", "s", "--json"]));
    assert_eq!(code, 0);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).unwrap()["files"][0]["file"],
        "hand.jar"
    );
    // 見つからないファイルの扱いを決めなければ取り込まず 3
    let (code, _, _) = out(cli(&g).args(["untracked", "import", "s", "-y"]));
    assert_eq!(code, 3);
    let (code, _, stderr) =
        out(cli(&g).args(["untracked", "import", "s", "-y", "--as", "hand.jar=skip"]));
    assert_eq!(code, 0, "{stderr}");
    let (_, stdout, _) = out(cli(&g).args(["untracked", "list", "s", "--json"]));
    assert!(
        serde_json::from_str::<serde_json::Value>(&stdout).unwrap()["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let cfg = tmp.path().join("cfgdir");
    std::fs::create_dir_all(cfg.join("sub")).unwrap();
    std::fs::write(cfg.join("a.toml"), "a = 1\n").unwrap();
    std::fs::write(cfg.join("sub/b.json"), "{}").unwrap();
    let (code, stdout, stderr) = out(cli(&g)
        .args([
            "file",
            "add",
            "s",
            "--as",
            "config/pack",
            "--policy",
            "once",
            "-y",
        ])
        .arg(&cfg));
    assert_eq!(code, 0, "{stdout}{stderr}");
    let (_, stdout, _) = out(cli(&g).args(["file", "list", "s", "--json"]));
    let paths: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&stdout)
        .unwrap()
        .iter()
        .map(|v| v["path"].as_str().unwrap().to_string())
        .collect();
    let mut paths = paths;
    paths.sort();
    assert_eq!(paths, vec!["config/pack/a.toml", "config/pack/sub/b.json"]);
    let (code, _, _) = out(cli(&g).args([
        "file",
        "remove",
        "s",
        "config/pack/a.toml",
        "config/pack/sub/b.json",
        "-y",
    ]));
    assert_eq!(code, 0);

    let custom = tmp.path().join("My Tool.jar");
    std::fs::write(&custom, jar("mytool")).unwrap();
    let (code, stdout, stderr) = out(cli(&g).args(["mod", "upload", "s", "-y"]).arg(&custom));
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(server.join("mods/My Tool.jar").exists());

    let (code, stdout, _) = out(cli(&g).args(["gui", "--no-open", "--json"]));
    assert_eq!(code, 0);
    let url = serde_json::from_str::<serde_json::Value>(&stdout).unwrap()["url"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        url.starts_with("http://127.0.0.1:") && url.contains("/#t="),
        "{url}"
    );

    let (code, stdout, _) = out(cli(&g).args(["token", "rotate", "s", "-y"]));
    assert_eq!(code, 0);
    assert!(stdout.contains("endship://"));

    let (code, _, _) = out(cli(&g).args(["mod", "remove", "s", "delta", "mytool", "-y"]));
    assert_eq!(code, 0);
    assert!(!server.join("mods/DDDD-4.0.0.jar").exists());

    let (code, stdout, _) = out(cli(&g).args(["revision", "list", "s", "--json"]));
    assert_eq!(code, 0);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        7
    );
}

#[test]
fn cli_reports_when_gateway_is_not_running() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("config.toml"),
        format!(
            "listen = \"127.0.0.1:{}\"\nadmin_listen = \"127.0.0.1:{}\"\n",
            free_port(),
            free_port()
        ),
    )
    .unwrap();
    let mut c = Command::cargo_bin("end-ship-gateway").unwrap();
    let (code, _, stderr) = out(c
        .arg("--data-dir")
        .arg(tmp.path())
        .arg("list")
        .env("LC_ALL", "ja_JP.UTF-8"));
    assert_eq!(code, 1);
    assert!(stderr.contains("Gateway が起動していません"), "{stderr}");
}

#[test]
fn bad_arguments_exit_2() {
    let mut c = Command::cargo_bin("end-ship-gateway").unwrap();
    assert_eq!(c.arg("frobnicate").output().unwrap().status.code(), Some(2));
}
