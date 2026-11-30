use std::io::Write;

use es_core::{Env, EnvSupport, Loader};
use es_jar::{JarError, parse_jar};

fn jar(files: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (name, body) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn fabric_client_only() {
    let j = jar(&[(
        "fabric.mod.json",
        r#"{"schemaVersion":1,"id":"minimap","version":"1.2.0","environment":"client",
            "depends":{"fabricloader":">=0.15","minecraft":"1.21.1","fabric-api":"*","java":">=21"},
            "breaks":{"optifabric":"*"}}"#,
    )]);
    let m = parse_jar(&j).unwrap();
    assert_eq!(m.loader, Loader::Fabric);
    assert_eq!(m.mod_id, "minimap");
    assert_eq!(m.version, "1.2.0");
    assert_eq!(m.depends, vec!["fabric-api"]);
    assert_eq!(m.incompatible, vec!["optifabric"]);
    assert_eq!(
        m.env,
        Env {
            client: EnvSupport::Required,
            server: EnvSupport::Unsupported
        }
    );
}

#[test]
fn quilt() {
    let j = jar(&[(
        "quilt.mod.json",
        r#"{"schema_version":1,"quilt_loader":{"id":"qmod","version":"2.0",
            "depends":["quilt_loader",{"id":"qsl"},{"id":"minecraft","versions":"1.21"}]},
            "minecraft":{"environment":"dedicated_server"}}"#,
    )]);
    let m = parse_jar(&j).unwrap();
    assert_eq!(m.loader, Loader::Quilt);
    assert_eq!(m.mod_id, "qmod");
    assert_eq!(m.depends, vec!["qsl"]);
    assert_eq!(
        m.env,
        Env {
            client: EnvSupport::Unsupported,
            server: EnvSupport::Required
        }
    );
}

#[test]
fn forge_jar_version_from_manifest() {
    let j = jar(&[
        (
            "META-INF/MANIFEST.MF",
            "Manifest-Version: 1.0\r\nImplementation-Version: 3.4.5\r\n",
        ),
        (
            "META-INF/mods.toml",
            r#"modLoader="javafml"
loaderVersion="[47,)"
[[mods]]
modId="jei"
version="${file.jarVersion}"
[[dependencies.jei]]
modId="forge"
mandatory=true
[[dependencies.jei]]
modId="architectury"
mandatory=true
[[dependencies.jei]]
modId="extra"
mandatory=false
"#,
        ),
    ]);
    let m = parse_jar(&j).unwrap();
    assert_eq!(m.loader, Loader::Forge);
    assert_eq!(m.mod_id, "jei");
    assert_eq!(m.version, "3.4.5");
    assert_eq!(m.depends, vec!["architectury"]);
    assert_eq!(m.env, Env::BOTH);
}

#[test]
fn neoforge_incompatible() {
    let j = jar(&[(
        "META-INF/neoforge.mods.toml",
        r#"[[mods]]
modId="create"
version="6.0"
[[dependencies.create]]
modId="neoforge"
type="required"
[[dependencies.create]]
modId="flywheel"
type="required"
[[dependencies.create]]
modId="optifine"
type="incompatible"
"#,
    )]);
    let m = parse_jar(&j).unwrap();
    assert_eq!(m.loader, Loader::NeoForge);
    assert_eq!(m.depends, vec!["flywheel"]);
    assert_eq!(m.incompatible, vec!["optifine"]);
}

#[test]
fn no_metadata() {
    assert!(matches!(
        parse_jar(&jar(&[("a.txt", "x")])),
        Err(JarError::NoMetadata)
    ));
}

#[test]
fn broken_zip() {
    assert!(matches!(parse_jar(b"not a zip"), Err(JarError::Zip(_))));
}
